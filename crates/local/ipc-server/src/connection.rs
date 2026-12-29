// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! One connection, from `hello` to its end (`LOCAL-IPC.md` §Message
//! classes, §Cancellation mapping and request concurrency, §Push events and
//! overload, §Disconnect/reconnect; plan §16 (5), (8)).
//!
//! After `hello` the client may send `request`, `cancel` and `pong`; any
//! other class, or a body that is not a frame, closes with
//! `ProtocolViolation`. An error that has a request id is a
//! `response{ok: false}` on a connection that stays.
//!
//! Requests: at most [`MAX_IN_FLIGHT`] handed to the port at once, at
//! most [`MAX_PENDING`] more waiting, and past that `Overloaded`. A
//! `cancel` for a waiting request answers `CancelledBeforeDispatch` and
//! drops it; for one already handed over, `CancellationRaced`, and its
//! outcome is discarded when it arrives -- one response per request.
//! Every request has a deadline (`deadline_ms`, else the profile's
//! default, clamped into 1..60 s); when it passes the answer is `Timeout`,
//! with the same two cases as a cancel (architect-cto's ruling, relay seq
//! 9621).
//!
//! Events: the session is drained only while the connection's event lane
//! has room, so a slow client leaves its messages in the binding's own
//! bounded queue, where overflow is the binding's rule (plan §16 (8)).
//!
//! The end, however it comes -- the client gone, a close, the server
//! stopping, the client leaving -- aborts what is in flight and closes the
//! session: its lease and its joins are released before anything more is
//! written. A stop first HANDS OVER what the session's queue holds
//! (`LOCAL-IPC.md`'s shutdown order, A 2026-11-17): the queue is written
//! out and the writer has taken every event before the `close`, until the
//! queue is empty or the stop's grace ends, and what the client did not
//! take by then is counted as dropped
//! ([`Counters::events_dropped_at_stop`]). A client that LEAVES -- a clean
//! end of stream between frames, its write half shut -- is handed what
//! its session's close returned, written after the release and before
//! the stream ends, under the same bounds, and what it did not take is
//! counted apart ([`Counters::events_dropped_at_close`]; `LOCAL-IPC.md`
//! §Disconnect/reconnect, A 2026-11-28): a hand-over its bounds cut short
//! ends with `close{Timeout}`, a complete one with no `close` at all, and
//! one whose session close FAILED -- what that close had been handed is
//! written all the same -- with a `close` carrying the code the close
//! failed with (`BackendUnavailable` when the runtime is gone). A
//! connection lost any other way
//! -- a stream cut inside a frame, a read error, a violation, a stall --
//! is handed nothing.

use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use std::time::{Duration, Instant};

use interweave_ipc_protocol::{
    Admission, AuthorityDomain, Close, Event, Frame, IpcVersion, Refusal, Request, RequestFrame,
    RequestId, ResponseFrame, ServerState, available_to,
};
use interweave_local_client_api::{
    AdminBinding, AdminPort, DataCapability, DataSessionBinding, DataSessionPort, SessionEvent,
};
use interweave_transport_api::TransportError;
use tokio::io::{AsyncRead, AsyncWriteExt as _};
use tokio::net::UnixStream;
use tokio::sync::{mpsc, watch};
use tokio::task::JoinSet;

use crate::admission::{Place, Releasing, Slot};
use crate::counters::Counters;
use crate::frames::{FrameReader, Lanes, ReadError, spawn_writer};
use crate::hello::{Established, ServerConfig, hello};
use crate::keepalive::{Action, Keepalive};
use crate::{MAX_IN_FLIGHT, MAX_PENDING, dispatch};

/// How often a data connection asks its session for events. The pump
/// drains `events()` on this timer and does not wait in the port's
/// `ready()`, so this is the latency a message waits at worst before it
/// is written.
pub(crate) const EVENT_POLL: Duration = Duration::from_millis(20);

/// How long a connection's writer has to flush its last frames after the
/// connection ends, before it is aborted.
///
/// Public because it is half of the bound a client's close waits out: a
/// leaving client's stream ends within the shutdown grace from its end of
/// stream plus this, and `ipc-client`'s `CLOSE_WAIT` must outlast both
/// (`the_clients_close_wait_outlasts_the_servers_bound`,
/// `tests/local-client-conformance`).
pub const CLOSE_GRACE: Duration = Duration::from_secs(1);

/// The outbox's backstop: everything that can be owed while reading is
/// paused -- an answer for each request in flight or waiting, a probe per
/// tolerated miss -- with room to spare. A close never joins it: it
/// goes out on a control slot reserved before anything owed is sent,
/// when the lane has one; with the lane full, no close is sent
/// (`the_close_keeps_its_slot_ahead_of_the_answers`). Past it the invariant
/// that bounds the outbox is broken, and the connection is closed rather
/// than grown.
const OUTBOX_LIMIT: usize = MAX_IN_FLIGHT + MAX_PENDING + 16;

/// What every connection shares with the server.
pub(crate) struct Shared {
    pub(crate) config: ServerConfig,
    pub(crate) counters: Arc<Counters>,
    pub(crate) state: watch::Receiver<Option<ServerState>>,
}

enum Port<S, A> {
    Data(Arc<S>),
    Admin(Arc<A>),
}

/// Why the running phase ended.
enum End {
    /// The client's stream broke -- cut inside a frame, or a read error --
    /// or its writer gave up: nothing more to write.
    Gone,
    /// The client left: a clean end of stream between frames, its write
    /// half shut. The session is closed first, then what its close
    /// returned is written, and the stream ends with no `close` frame --
    /// or with `close{Timeout}` when the hand-over's bounds cut it short,
    /// or with `close` carrying the session close's own code when that
    /// close failed (written what it had been handed, all the same).
    Left,
    /// Close with this code.
    Close(TransportError),
    /// Close with `ProtocolViolation`, saying what was wrong.
    Violation(String),
    /// The client stopped reading: its writer's lane is full, so nothing
    /// more can be queued for it, a `close` included.
    Stalled,
    /// The server is stopping: hand the session's queue over, then close
    /// with `ShuttingDown`.
    Stop,
}

/// Serve one admitted connection to its end. `slot` goes into the
/// connection's [`Place`], shared with its write half ([`Releasing`]): released once
/// the connection has ended and its writer is done, before the second of
/// the two reaches the stream (`LOCAL-IPC.md` §Multiple clients,
/// A 2026-12-02).
pub(crate) async fn run<B>(
    stream: UnixStream,
    domain: AuthorityDomain,
    binding: B,
    shared: Arc<Shared>,
    stop: watch::Receiver<Option<tokio::time::Instant>>,
    slot: Slot,
) where
    B: DataSessionBinding + AdminBinding + Send + Sync + 'static,
    B::Session: Send + Sync + 'static,
    B::Admin: Send + Sync + 'static,
{
    let (read, write) = stream.into_split();
    let place = Place::new(slot);
    let mut write = Releasing::new(write, Arc::clone(&place));
    let mut reader = FrameReader::new(read);
    let (established, reply) = hello(&mut reader, domain, &binding, &shared.config).await;
    if let Some(bytes) = reply.and_then(|frame| frame.encode().ok()) {
        let _ = write.write_all(&bytes).await;
    }
    let Some(established) = established else {
        // Refused at `hello`: nothing was served.
        place.ended();
        let _ = write.shutdown().await;
        return;
    };
    let (port, version, keepalive, lane) = match established {
        Established::Data {
            session,
            version,
            keepalive,
        } => {
            let lane = session.session().event_queue();
            (Port::Data(Arc::new(session)), version, keepalive, lane)
        }
        Established::Admin {
            port,
            version,
            keepalive,
        } => (Port::Admin(Arc::new(port)), version, keepalive, 1),
    };
    // A data connection's writer reads the server's view itself, so at
    // most one `server_state` is ever pending for it -- one holding
    // `events`, the only kind whose session can read it, as `ServerState`
    // through `events` (`a_data_client_without_events_is_sent_no_view`).
    let state = match &port {
        Port::Data(session) if session.session().holds(DataCapability::Events) => {
            Some(shared.state.clone())
        }
        _ => None,
    };
    let (lanes, mut writer) = spawn_writer(write, lane, state, shared.config.write_stall);
    let policy = shared.config.keepalive;
    let mut connection = Connection {
        lanes,
        shared,
        port,
        version,
        in_flight: JoinSet::new(),
        outbox: VecDeque::new(),
        tasks: HashMap::new(),
        flight: HashMap::new(),
        pending: VecDeque::new(),
        keepalive: keepalive.then(|| Keepalive::new(policy, Instant::now())),
        sequence: 0,
    };
    let until = stop.clone();
    // Read when the writer is aborted: what its event lane still held.
    let events_lane = connection.lanes.events.clone();
    let mut end = connection.serve(&mut reader, stop).await;
    // A client's close is bounded by the stop's grace, measured from its
    // end of stream.
    let left_until = tokio::time::Instant::now() + connection.shared.config.shutdown_grace;
    let stopping = matches!(end, End::Stop);
    let leaving = matches!(end, End::Left);
    if stopping {
        // The deadline the server sent with the stop: the stop's grace
        // from the moment it began, the same for every connection.
        let until = (*until.borrow()).unwrap_or_else(tokio::time::Instant::now);
        end = connection
            .hand_over(until)
            .await
            .unwrap_or(End::Close(TransportError::ShuttingDown));
    }
    let counters = Arc::clone(&connection.shared.counters);
    // `end` marks the place ended once nothing of the connection is
    // served: it goes as the writer finishes, or then if the writer gave
    // up first (`a_stalled_connection_keeps_its_place_until_its_session_closed`).
    let held = connection.end(end, left_until, &place).await;
    // The writer may be blocked on a client that no longer reads: it gets
    // CLOSE_GRACE to flush the close, and is aborted after, so the slot is
    // always released (#151 review, F1) -- by its place, before the
    // abort's drop ends the stream. What it never wrote is a stop's
    // dropped events: its own count when it ended, the lane's when it was
    // aborted -- less the frame it was part-way through, which nothing
    // counts (`LOCAL-IPC.md`'s shutdown order).
    let (ended, in_lane) = if let Ok(ended) = tokio::time::timeout(CLOSE_GRACE, &mut writer).await {
        (ended, 0)
    } else {
        // Read BEFORE the abort, since a cancelled writer drops its
        // lane and that empties it. Nothing leaves the lane between
        // the reading and the abort: `end` took every other sender
        // with the connection, so the control lane the writer reads
        // first answers it a frame or its end, and it takes no event
        // after that.
        let in_lane = events_lane
            .max_capacity()
            .saturating_sub(events_lane.capacity());
        writer.abort();
        // A writer that ended before the abort is not cancelled by
        // it, and its own count is the exact one.
        ((&mut writer).await, in_lane)
    };
    drop(events_lane);
    let unwritten = left_unwritten(ended, in_lane);
    if stopping {
        counters.dropped_at_stop(u64::try_from(unwritten).unwrap_or(u64::MAX));
    }
    if leaving {
        counters.dropped_at_close(u64::try_from(unwritten + held).unwrap_or(u64::MAX));
    }
}

/// The frame `event` is written as on a connection at `version`,
/// numbered from `sequence`; `None` for one it does not write. Versions
/// are additive: a type introduced after the negotiated version is not
/// this client's to see, so it is skipped without a number -- a gap
/// would read as a loss (#151 re-review, 2) -- judged BEFORE the shape,
/// so a refused one of such a type leaves no gap either (#184 review
/// F4). The runtime's state is not numbered: it is the connection's
/// `server_state` frame, sent from the server's own view. One the
/// protocol refuses takes a number, so it leaves a gap the client can see
/// rather than vanishing (#151 review, F6).
fn numbered(sequence: &mut u64, version: IpcVersion, event: SessionEvent) -> Option<Frame> {
    if !available_to(&event, version) {
        return None;
    }
    let event = match Event::from_session(event) {
        Ok(Some(event)) => event,
        Ok(None) => return None,
        Err(_) => {
            *sequence = sequence.wrapping_add(1);
            return None;
        }
    };
    let at = *sequence;
    *sequence = sequence.wrapping_add(1);
    Some(Frame::Event(event.into_frame(at)))
}

/// How a client's close handed its remainder over ([`hand_remainder`]).
struct Handed {
    /// The events the connection would have written and never put in the
    /// lane: `run` counts them with what the writer left in it.
    left: usize,
    /// Whether the writer took every event within the bounds. One that
    /// did not is told so with `close{Timeout}`, unless the session's
    /// close failed, whose code it is told instead ([`Connection::end`]).
    complete: bool,
}

/// A client's close (`LOCAL-IPC.md` §Disconnect/reconnect, A 2026-11-28):
/// `remainder`, what the session's close returned, written into the event
/// lane numbered as the pump numbers events, a slot at a time, and then
/// waited on until the writer has taken every event, so the stream the
/// writer ends after carries all of it. Bounded by `until`, the grace from
/// the end of stream, and by the writer, which closes the lane when it
/// gives up on a client that does not read (`write_stall`). Pinned by
/// `a_clients_close_is_written_what_the_session_held_before_the_stream_ends`,
/// `a_clients_close_counts_what_a_client_that_does_not_read_left` and
/// `a_clients_close_cut_short_ends_with_a_timeout_close`.
///
/// What it answers as `left` is only what the connection would have
/// WRITTEN: an event `numbered` skips -- the runtime's state, which the
/// connection's own `server_state` frame carries, or a type the
/// negotiated version does not have -- is no loss to this client, so it
/// is not counted when the bounds cut the hand-over short. The state does
/// ride a close's remainder (the session's owed notices lead with it), so
/// counting the remainder's length would overcount
/// (`a_clients_close_counts_what_a_client_that_does_not_read_left`, whose
/// queue ends in states).
async fn hand_remainder(
    lanes: &Lanes,
    sequence: &mut u64,
    version: IpcVersion,
    remainder: Vec<SessionEvent>,
    until: tokio::time::Instant,
) -> Handed {
    let mut events = remainder.into_iter();
    while let Some(event) = events.next() {
        let Some(frame) = numbered(sequence, version, event) else {
            // Not this client's to read: nothing to hand over.
            continue;
        };
        let Ok(Ok(permit)) = tokio::time::timeout_at(until, lanes.events.reserve()).await else {
            // Out of time, or the writer gave up: this one, and every later
            // one the connection would have written. The numbers drawn here
            // are never sent.
            let mut unsent = *sequence;
            let later = events
                .filter_map(|event| numbered(&mut unsent, version, event))
                .count();
            return Handed {
                left: 1 + later,
                complete: false,
            };
        };
        permit.send(frame);
    }
    // Every slot free again means the writer has taken every event.
    let all = lanes.events.max_capacity();
    let complete = matches!(
        tokio::time::timeout_at(until, lanes.events.reserve_many(all)).await,
        Ok(Ok(_))
    );
    Handed { left: 0, complete }
}

/// The events a stop counts for its connection's writer, once every
/// sender of its event lane is gone: the writer's own count if it ended,
/// or `in_lane`, the lane read before the abort, if the abort cancelled
/// it. A writer that panicked took its lane with it, uncounted.
fn left_unwritten(
    ended: Result<crate::frames::Unwritten, tokio::task::JoinError>,
    in_lane: usize,
) -> usize {
    match ended {
        Ok(unwritten) => unwritten.count(),
        Err(cancelled) if cancelled.is_cancelled() => in_lane,
        Err(_) => 0,
    }
}

struct Connection<S, A> {
    lanes: Lanes,
    shared: Arc<Shared>,
    port: Port<S, A>,
    version: IpcVersion,
    /// Handed to the port, answered when they finish.
    in_flight: JoinSet<ResponseFrame>,
    /// Frames owed to the client that the full control lane could not
    /// take yet, in order. Bounded by construction: while it holds
    /// anything the client's frames are not read, so only what was
    /// already owed can join it -- an answer per request in flight or
    /// waiting, a probe ([`OUTBOX_LIMIT`] backs that up).
    outbox: VecDeque<Frame>,
    /// Which request each task in flight answers: a task that panics
    /// reports only its id, and its request must still be answered.
    tasks: HashMap<tokio::task::Id, RequestId>,
    /// Each request in flight: whether a cancel or its deadline already
    /// answered it, and that deadline.
    flight: HashMap<RequestId, InFlight>,
    /// Waiting for a slot in flight, each with its deadline.
    pending: VecDeque<(RequestId, Request, Instant)>,
    keepalive: Option<Keepalive>,
    /// The next event's sequence number, per connection.
    sequence: u64,
}

impl<S, A> Connection<S, A>
where
    S: DataSessionPort + Send + Sync + 'static,
    A: AdminPort + Send + Sync + 'static,
{
    /// The running phase. NOTHING IN THIS LOOP WAITS ON THE CLIENT (#151
    /// review, F1-F2): a frame the full control lane cannot take waits in
    /// the outbox, and while anything waits there the client's own frames
    /// are not read -- backpressure, as a socket applies it -- so a client
    /// that pipelines is slowed, never closed. One that has stopped
    /// reading stalls the writer, which gives up after `write_stall` and
    /// closes the lanes; keepalive and `stop` are polled
    /// throughout.
    ///
    /// No arm is guarded by a lane's room: a guard is read only when the
    /// loop wakes, so one waiting for a lane to drain would stay shut on a
    /// connection with no timer of its own -- an admin one, or a data one
    /// without `events` or keepalive (#151 re-review, 1).
    async fn serve<R: AsyncRead + Unpin>(
        &mut self,
        reader: &mut FrameReader<R>,
        mut stop: watch::Receiver<Option<tokio::time::Instant>>,
    ) -> End {
        let pumps_events = match &self.port {
            Port::Data(session) => session.session().holds(DataCapability::Events),
            Port::Admin(_) => false,
        };
        let mut poll = tokio::time::interval(EVENT_POLL);
        poll.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            let wake = self
                .keepalive
                .as_ref()
                .map(|k| tokio::time::Instant::from_std(k.next_wake()));
            let due = self.next_deadline().map(tokio::time::Instant::from_std);
            // Not the lane's room: a full lane moves the next frame into
            // the outbox, which is what pauses reading and arms its wake.
            let reading = self.outbox.is_empty();
            let outcome = tokio::select! {
                permit = self.lanes.control.clone().reserve_owned(), if !self.outbox.is_empty() => match permit {
                    Ok(permit) => {
                        if let Some(frame) = self.outbox.pop_front() {
                            let _ = permit.send(frame);
                        }
                        None
                    }
                    Err(_) => Some(End::Gone),
                },
                read = reader.next(), if reading => match read {
                    Ok(Some(body)) => self.frame(&body),
                    // Only a CLEAN end is a client leaving
                    // (`a_connection_cut_inside_a_frame_is_handed_nothing`).
                    Ok(None) => Some(End::Left),
                    Err(ReadError::Truncated | ReadError::Io) => Some(End::Gone),
                    Err(ReadError::Frame(error)) => Some(End::Violation(format!("{error:?}"))),
                },
                Some(done) = self.in_flight.join_next_with_id(), if !self.in_flight.is_empty() => {
                    let answered = self.finished(done);
                    self.promote();
                    answered
                }
                () = sleep_until(due), if due.is_some() => self.expire(Instant::now()),
                () = sleep_until(wake), if wake.is_some() => match self.keepalive.as_mut().map(|k| k.wake(Instant::now())) {
                    Some(Action::Probe(ping)) => self.push(Frame::Ping(ping)),
                    Some(Action::Close) => Some(End::Close(TransportError::Timeout)),
                    Some(Action::Nothing) | None => None,
                },
                // Unguarded by the lane's room: a select guard is read only
                // when the loop wakes, so one false while the lane was full
                // would stay false after the writer freed it, and events
                // would wait for the next request or keepalive. The pump
                // reads the room on every tick instead.
                _ = poll.tick(), if pumps_events => self.pump().await,
                // The writer gave up on a client that stopped reading;
                // seen here even when nothing else would wake the loop.
                () = self.lanes.control.closed() => Some(End::Gone),
                _ = stop.changed() => Some(End::Stop),
            };
            if let Some(end) = outcome {
                return end;
            }
        }
    }

    /// Hand `frame` to the writer without waiting: into the lane if it
    /// has room and nothing is ahead of it, else into the outbox.
    fn push(&mut self, frame: Frame) -> Option<End> {
        if self.outbox.is_empty() {
            match self.lanes.control.try_send(frame) {
                Ok(()) => return None,
                Err(mpsc::error::TrySendError::Closed(_)) => return Some(End::Gone),
                Err(mpsc::error::TrySendError::Full(frame)) => self.outbox.push_back(frame),
            }
        } else {
            self.outbox.push_back(frame);
        }
        (self.outbox.len() > OUTBOX_LIMIT).then_some(End::Stalled)
    }

    fn respond(&mut self, response: ResponseFrame) -> Option<End> {
        self.push(Frame::Response(response))
    }

    /// A task in flight finished. Its answer goes out unless a cancel or
    /// the deadline already answered the request; a task that panicked is
    /// answered `Internal`, and its bookkeeping released either way.
    fn finished(
        &mut self,
        done: Result<(tokio::task::Id, ResponseFrame), tokio::task::JoinError>,
    ) -> Option<End> {
        let (task, response) = match done {
            Ok((task, response)) => (task, Some(response)),
            Err(error) => (error.id(), None),
        };
        let id = self.tasks.remove(&task)?;
        let held = self.flight.remove(&id)?;
        if held.answered {
            return None;
        }
        self.respond(
            response.unwrap_or_else(|| ResponseFrame::failure(id, TransportError::Internal)),
        )
    }

    /// Handle one frame from the client; `Some` ends the connection.
    fn frame(&mut self, body: &str) -> Option<End> {
        match Frame::parse(body) {
            Ok(Frame::Request(request)) => self.request(&request),
            Ok(Frame::Cancel(cancel)) => self.cancel(cancel.id),
            Ok(Frame::Pong(pong)) => {
                if let Some(keepalive) = self.keepalive.as_mut() {
                    keepalive.pong(&pong);
                }
                None
            }
            // `hello` again, a server-only class, or not a frame.
            Ok(_) | Err(_) => Some(End::Close(TransportError::ProtocolViolation)),
        }
    }

    fn request(&mut self, frame: &RequestFrame) -> Option<End> {
        let id = frame.id.clone();
        // Ids are unique per connection (LOCAL-IPC, architect-cto's ruling
        // of relay seq 9709): one reused while the first still awaits its
        // response is a protocol violation, and the connection closes --
        // no response bearing that id could be told from the first's, so
        // answering it is not an option.
        let awaiting = self.flight.get(&id).is_some_and(|flight| !flight.answered)
            || self.pending.iter().any(|(p, _, _)| *p == id);
        if awaiting {
            return Some(End::Violation(
                "a request id reused while outstanding".to_owned(),
            ));
        }
        // One whose response the client already has -- a cancel or its
        // deadline answered it -- is outstanding only to this server,
        // whose task has not finished: refused, and the refusal can only
        // be read as the new request's answer.
        if self.flight.contains_key(&id) {
            return self.respond(ResponseFrame::failure(id, TransportError::InvalidArgument));
        }
        let (domain, granted_data, granted_admin) = match &self.port {
            Port::Data(session) => (
                AuthorityDomain::Data,
                session.session().capabilities().clone(),
                std::collections::BTreeSet::default(),
            ),
            Port::Admin(port) => (
                AuthorityDomain::Admin,
                std::collections::BTreeSet::default(),
                // The port's set whole: a list of the capabilities that
                // existed when it was written once refused `admin.peers`
                // to a connection that held it.
                port.port().capabilities().clone(),
            ),
        };
        let admitted = frame.admit(&Admission {
            domain,
            version: self.version,
            granted_data: &granted_data,
            granted_admin: &granted_admin,
        });
        let request = match admitted {
            Ok(request) => request,
            Err(refusal) => {
                if refusal == Refusal::CrossDomain {
                    self.shared.counters.cross_domain_denied();
                }
                return self.respond(ResponseFrame::failure(id, refusal.code()));
            }
        };
        let deadline = Instant::now() + command_deadline(frame.deadline_ms, &self.shared.config);
        if self.in_flight.len() < MAX_IN_FLIGHT {
            self.dispatch(id, request, deadline);
            None
        } else if self.pending.len() < MAX_PENDING {
            self.pending.push_back((id, request, deadline));
            None
        } else {
            self.respond(ResponseFrame::failure(id, TransportError::Overloaded))
        }
    }

    fn cancel(&mut self, id: RequestId) -> Option<End> {
        if let Some(at) = self.pending.iter().position(|(p, _, _)| *p == id) {
            self.pending.remove(at);
            return self.respond(ResponseFrame::failure(
                id,
                TransportError::CancelledBeforeDispatch,
            ));
        }
        match self.flight.get_mut(&id) {
            Some(held) if !held.answered => {
                held.answered = true;
                self.respond(ResponseFrame::failure(
                    id,
                    TransportError::CancellationRaced,
                ))
            }
            // Already answered, or not a request this connection holds:
            // cancel is advisory, and says nothing back.
            Some(_) | None => None,
        }
    }

    fn dispatch(&mut self, id: RequestId, request: Request, deadline: Instant) {
        self.flight.insert(
            id.clone(),
            InFlight {
                answered: false,
                deadline,
            },
        );
        let task = match &self.port {
            Port::Data(session) => {
                let session = Arc::clone(session);
                let answer = id.clone();
                self.in_flight
                    .spawn(async move { dispatch::data(&*session, answer, request).await })
            }
            Port::Admin(port) => {
                let port = Arc::clone(port);
                let counters = Arc::clone(&self.shared.counters);
                let grace = self.shared.config.shutdown_grace;
                let version = self.version;
                let answer = id.clone();
                self.in_flight.spawn(async move {
                    dispatch::admin(&*port, &counters, grace, version, answer, request).await
                })
            }
        };
        self.tasks.insert(task.id(), id);
    }

    /// The earliest deadline of a request not yet answered.
    fn next_deadline(&self) -> Option<Instant> {
        let waiting = self.pending.iter().map(|(_, _, deadline)| *deadline);
        let handed = self
            .flight
            .values()
            .filter(|held| !held.answered)
            .map(|held| held.deadline);
        waiting.chain(handed).min()
    }

    /// Answer `Timeout` for every request whose deadline has passed: one
    /// still waiting is dropped, one handed over has its later outcome
    /// discarded (the port carries no deadline, so the server can only
    /// stop waiting -- which is all TRANSPORT.md promises).
    fn expire(&mut self, now: Instant) -> Option<End> {
        let mut timed_out = Vec::new();
        self.pending.retain(|(id, _, deadline)| {
            let keep = *deadline > now;
            if !keep {
                timed_out.push(id.clone());
            }
            keep
        });
        for (id, held) in &mut self.flight {
            if !held.answered && held.deadline <= now {
                held.answered = true;
                timed_out.push(id.clone());
            }
        }
        for id in timed_out {
            if let Some(end) = self.respond(ResponseFrame::failure(id, TransportError::Timeout)) {
                return Some(end);
            }
        }
        None
    }

    /// Move waiting requests into flight while there is room.
    fn promote(&mut self) {
        while self.in_flight.len() < MAX_IN_FLIGHT {
            let Some((id, request, deadline)) = self.pending.pop_front() else {
                return;
            };
            self.dispatch(id, request, deadline);
        }
    }

    /// The stop's hand-over (`LOCAL-IPC.md`'s shutdown order, A 2026-11-17):
    /// the session is drained into the event lane until it holds nothing
    /// more, and the writer is waited for until it has taken every event,
    /// so the `close` -- which goes on the control lane, ahead of any
    /// event still queued -- is written after them. Bounded by `until`,
    /// the stop's grace: a client that does not read is closed when it
    /// ends (or sooner, when its writer gives up on it after
    /// `write_stall`), and what it had not taken -- the events still in the lane and
    /// what the session still holds -- is counted as dropped. The runtime
    /// is already draining when this runs (the daemon's stop order), so
    /// the queue only shrinks: nothing new is admitted to it.
    ///
    /// `None` when the hand-over ran to its end or ran out of time; the
    /// connection then closes `ShuttingDown`. Pinned between real daemons
    /// by `tests/automated-client`'s
    /// `a_message_admitted_before_the_stop_is_read_before_the_close`, and
    /// here by `a_stop_writes_what_the_session_held_before_the_close`,
    /// `a_stop_counts_what_a_client_that_does_not_read_left` and
    /// `a_stop_counts_what_a_writer_that_gave_up_left`.
    async fn hand_over(&mut self, until: tokio::time::Instant) -> Option<End> {
        let handing = match &self.port {
            Port::Data(session) => session.session().holds(DataCapability::Events),
            Port::Admin(_) => false,
        };
        if !handing {
            return None;
        }
        let gone = loop {
            // One free slot, or the grace is over.
            match tokio::time::timeout_at(until, self.lanes.events.reserve()).await {
                Err(_) => break false,
                Ok(Err(_)) => break true,
                Ok(Ok(permit)) => drop(permit),
            }
            let room = self.lanes.events.capacity();
            let taken = match self.pump_taking().await {
                Ok(taken) => taken,
                Err(End::Gone) => break true,
                Err(end) => return Some(end),
            };
            if taken >= room {
                // The lane took all it had room for: the session may hold more.
                continue;
            }
            // The session held no more. Every slot free again means the
            // writer has taken every event, so the close cannot pass one.
            let all = self.lanes.events.max_capacity();
            match tokio::time::timeout_at(until, self.lanes.events.reserve_many(all)).await {
                Ok(Ok(permits)) => {
                    drop(permits);
                    return None;
                }
                Ok(Err(_)) => break true,
                Err(_) => break false,
            }
        };
        self.count_held().await;
        gone.then_some(End::Gone)
    }

    /// What a stopped client's session still holds, taken out here to be
    /// counted -- the session's close would return it, and a stop's end
    /// drops what the close returns uncounted. What its
    /// lane still holds is the writer's to count, since the `close`
    /// overtakes it there or the writer closes it giving up (`run`).
    async fn count_held(&self) {
        let Port::Data(session) = &self.port else {
            return;
        };
        let held = session
            .events(usize::MAX)
            .await
            .map_or(0, |events| events.len());
        self.shared
            .counters
            .dropped_at_stop(u64::try_from(held).unwrap_or(u64::MAX));
    }

    /// Drain the session into the event lane; `Some` ends the connection.
    async fn pump(&mut self) -> Option<End> {
        self.pump_taking().await.err()
    }

    /// [`pump`](Self::pump), answering how many events the session
    /// handed over -- those skipped or refused included, since each left
    /// the session's queue -- so the hand-over can tell a drained session
    /// from a full lane.
    async fn pump_taking(&mut self) -> Result<usize, End> {
        let Port::Data(session) = &self.port else {
            return Ok(0);
        };
        // The lane's free slots are reserved before the session is asked,
        // and the session is asked for no more than that: what does not
        // fit stays queued in the binding under its bound, and nothing
        // taken is ever dropped here (#151 review, F3; relay seq 9709).
        let room = self.lanes.events.capacity();
        if room == 0 {
            return Ok(0);
        }
        let mut permits = match self.lanes.events.try_reserve_many(room) {
            Ok(permits) => permits,
            Err(mpsc::error::TrySendError::Closed(())) => return Err(End::Gone),
            Err(mpsc::error::TrySendError::Full(())) => return Ok(0),
        };
        let reserved = permits.len();
        let Ok(events) = session.events(reserved).await else {
            return Ok(0);
        };
        let taken = events.len();
        // The port returns at most what it was asked for; a binding that
        // broke that would have its excess dropped below, so the tests
        // catch it here.
        debug_assert!(events.len() <= reserved, "the port returned more than max");
        for event in events {
            let Some(frame) = numbered(&mut self.sequence, self.version, event) else {
                continue;
            };
            let Some(permit) = permits.next() else {
                break;
            };
            permit.send(frame);
        }
        Ok(taken)
    }

    /// End the connection: abort what is in flight, answering only what
    /// had already finished, close the session -- releasing its lease and
    /// joins BEFORE the client is told, so a client that reconnects on the
    /// `close` finds the lease free -- then queue the `close` in the slot
    /// it reserved before any answer, if the lane had one: an answer that
    /// finds no room left is dropped and its request ended by the `close`.
    ///
    /// A client that LEFT is written what the session's close returned,
    /// after the release and until `until` ([`hand_remainder`]). When the
    /// writer took all of it, the client is sent no `close`: a clean end
    /// of stream is its signal that the remainder is complete. When the
    /// bounds cut the hand-over short, the client is sent `close{Timeout}`
    /// in the slot reserved for it, on the control lane the writer reads
    /// first, so it overtakes any event still in the event lane, which the
    /// writer then counts as unwritten -- unless the writer is stuck on a
    /// client that does not read, which then reads no `close` either
    /// (`a_clients_close_cut_short_ends_with_a_timeout_close`, and
    /// `a_clients_close_is_written_what_the_session_held_before_the_stream_ends`
    /// for the complete one). When the session's close FAILED, the client
    /// is written what that close had been handed, under the same bounds,
    /// and then sent `close` with the code it failed with, whether or not
    /// the hand-over was complete, in place of the clean end or the
    /// `Timeout` (#791 review, F5:
    /// `a_clients_failed_close_is_written_its_remainder_then_closed_with_its_code`).
    /// Answers how many of the remainder were
    /// never put in the lane, for `run` to count. Any other end drops what
    /// the close returned, as before A 2026-11-28; a stop has handed it
    /// over first.
    ///
    /// A finished answer is not dropped for losing a race with `stop`:
    /// `admin.shutdown` is what MAKES the server stop, so its task is done
    /// before `stop` changes, and the loop's select picks either arm. An
    /// abort leaves a finished task's output in place
    /// (`an_admin_shutdown_is_answered_before_the_close`), a task that
    /// panicked is answered `Internal` as the loop answers it, and an
    /// aborted one still running is answered only by the `close`
    /// (`a_request_id_reused_while_outstanding_closes_the_connection`).
    async fn end(mut self, end: End, until: tokio::time::Instant, place: &Place) -> usize {
        let leaving = matches!(end, End::Left);
        let close = match end {
            End::Gone | End::Stalled => None,
            // Sent only if the hand-over is cut short, below; a failed
            // session close sends its own code in this slot instead.
            End::Left => {
                Some(Close::new(TransportError::Timeout).with_message("hand-over cut short"))
            }
            End::Close(code) => Some(Close::new(code)),
            End::Stop => Some(Close::new(TransportError::ShuttingDown)),
            End::Violation(detail) => {
                Some(Close::new(TransportError::ProtocolViolation).with_message(&detail))
            }
        };
        // The close's slot is taken FIRST, while the lane has any room, so
        // the answers below cannot spend it (#190's bot thread); a permit
        // takes its place in the lane when it sends, so the close still
        // goes after them (`the_close_keeps_its_slot_ahead_of_the_answers`).
        let reserved = close.and_then(|close| {
            let permit = self.lanes.control.clone().try_reserve_owned().ok()?;
            Some((permit, close))
        });
        self.in_flight.abort_all();
        while let Some(done) = self.in_flight.join_next_with_id().await {
            if done.as_ref().is_ok() || done.as_ref().is_err_and(tokio::task::JoinError::is_panic) {
                let _ = self.finished(done);
            }
        }
        let mut remainder = Vec::new();
        // The code the session's close failed with, if it did: a leaving
        // client is told it in place of the clean end, since the close
        // that failed may not have been handed all the session held
        // (`a_clients_failed_close_is_written_its_remainder_then_closed_with_its_code`).
        let mut failed = None;
        if let Port::Data(session) = self.port
            && let Ok(session) = Arc::try_unwrap(session)
        {
            // Read before the close consumes it: a session without
            // `events` is handed nothing (`hand_over` does the same).
            let reads = session.session().holds(DataCapability::Events);
            // A failed close keeps what it had been handed: it is the
            // client's as an Ok remainder is.
            let taken = match session.close().await {
                Ok(taken) => taken,
                Err(error) => {
                    failed = Some(error.code);
                    error.remainder
                }
            };
            if reads {
                remainder = taken;
            }
        }
        // Its calls aborted and its session closed, the connection is no
        // longer served: the place is marked so HERE, before the hand-over,
        // the owed frames, the close and the lanes' drop, any of which may
        // let the writer finish and end the stream -- marked after `end`
        // returned, a writer on another worker could shut first and the
        // client be refused its next open (#817 round 2, F3;
        // `the_place_is_ended_before_the_writer_is_let_finish`).
        place.ended();
        let handed = if leaving {
            hand_remainder(
                &self.lanes,
                &mut self.sequence,
                self.version,
                remainder,
                until,
            )
            .await
        } else {
            Handed {
                left: 0,
                complete: false,
            }
        };
        // What is owed goes first, as far as the lane takes it now -- the
        // writer is not waited for here -- then the close.
        for frame in self.outbox.drain(..) {
            if self.lanes.control.try_send(frame).is_err() {
                break;
            }
        }
        // A leaving client's close is decided only now, after the hand-over
        // has given the writer its events: the control lane overtakes the
        // event lane, so a close queued earlier would end the stream ahead
        // of them. A session close that failed is told with its own code,
        // whether or not the hand-over was complete -- and it wins over a
        // cut-short hand-over's `Timeout`, which says only that the bounds
        // ended it (`a_clients_failed_close_cut_short_ends_with_the_failures_code`);
        // `handed.left` still counts what was not written. A
        // complete hand-over of a close that succeeded ends with no
        // `close`: its permit is dropped.
        let close = match (leaving, failed) {
            (true, Some(code)) => reserved.map(|(permit, _)| {
                (
                    permit,
                    Close::new(code).with_message("session close failed"),
                )
            }),
            (true, None) if handed.complete => None,
            _ => reserved,
        };
        if let Some((permit, close)) = close {
            permit.send(Frame::Close(close));
        }
        handed.left
    }
}

/// A request handed to the port.
struct InFlight {
    /// A cancel or the deadline answered it; its outcome is discarded.
    answered: bool,
    deadline: Instant,
}

/// The shortest and longest command deadline a request may ask for
/// (TRANSPORT.md §send(destination, payload, options?): configurable
/// 1..60 s, adopted for every IPC request by LOCAL-IPC.md). A value outside is
/// clamped, not refused.
pub(crate) const MIN_DEADLINE: Duration = Duration::from_secs(1);
/// See [`MIN_DEADLINE`].
pub(crate) const MAX_DEADLINE: Duration = Duration::from_secs(60);

/// A request's deadline: its own `deadline_ms`, else the profile's
/// command-deadline default, clamped into 1..60 s.
fn command_deadline(deadline_ms: Option<u64>, config: &ServerConfig) -> Duration {
    deadline_ms
        .map_or(config.command_deadline, Duration::from_millis)
        .clamp(MIN_DEADLINE, MAX_DEADLINE)
}

async fn sleep_until(at: Option<tokio::time::Instant>) {
    match at {
        Some(at) => tokio::time::sleep_until(at).await,
        None => std::future::pending().await,
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::panic)]
    use super::*;
    use crate::admission::{Limits, Slots};
    use crate::fake::{Fake, FakeAdmin, FakeSession, peer};
    use crate::hello::{KeepalivePolicy, WRITE_STALL};
    use interweave_local_client_api::{AdminCapability, SessionRequest};

    fn answer(id: &str) -> ResponseFrame {
        ResponseFrame::failure(RequestId::new(id).expect("an id"), TransportError::Internal)
    }

    fn shared(state: watch::Receiver<Option<ServerState>>) -> Arc<Shared> {
        Arc::new(Shared {
            config: ServerConfig {
                peer: peer(),
                limits: Limits::default(),
                keepalive: KeepalivePolicy::default(),
                shutdown_grace: Duration::from_secs(5),
                command_deadline: Duration::from_secs(10),
                write_stall: WRITE_STALL,
            },
            counters: Arc::default(),
            state,
        })
    }

    /// An admin connection over a control lane of `capacity`, `filled`
    /// of it already taken, with one task that has FINISHED its answer.
    async fn ending(
        capacity: usize,
        filled: usize,
    ) -> (Connection<FakeSession, FakeAdmin>, mpsc::Receiver<Frame>) {
        let (control, rx) = mpsc::channel(capacity);
        let (events, _) = mpsc::channel(1);
        for n in 0..filled {
            control
                .try_send(Frame::Response(answer(&format!("f{n}"))))
                .expect("room");
        }
        let (_, state) = watch::channel(None);
        let admin = Fake::default()
            .admin([AdminCapability::Shutdown].into())
            .await
            .expect("an admin port");
        let mut connection = Connection {
            lanes: Lanes { control, events },
            shared: shared(state),
            port: Port::Admin(Arc::new(admin)),
            version: IpcVersion { major: 3, minor: 0 },
            in_flight: JoinSet::new(),
            outbox: VecDeque::new(),
            tasks: HashMap::new(),
            flight: HashMap::new(),
            pending: VecDeque::new(),
            keepalive: None,
            sequence: 0,
        };
        let id = RequestId::new("a").expect("an id");
        let task = connection.in_flight.spawn(async { answer("a") });
        connection.tasks.insert(task.id(), id.clone());
        connection.flight.insert(
            id,
            InFlight {
                answered: false,
                deadline: Instant::now() + Duration::from_secs(10),
            },
        );
        while !task.is_finished() {
            tokio::task::yield_now().await;
        }
        (connection, rx)
    }

    /// A place whose slot nothing else is counted against.
    fn unbounded_place() -> Arc<Place> {
        let slots = Slots::new(Limits::default(), Arc::default());
        Place::new(
            slots
                .admit(Some(0), 0, AuthorityDomain::Admin)
                .expect("a slot"),
        )
    }

    /// An admin place at a limit of one whose writer is already done (its
    /// half dropped): the slot goes the moment the place is marked ended.
    fn written_place() -> (Arc<Slots>, Arc<Place>) {
        let slots = Slots::new(
            Limits {
                max_clients: 16,
                max_admin_clients: 1,
            },
            Arc::default(),
        );
        let place = Place::new(
            slots
                .admit(Some(0), 0, AuthorityDomain::Admin)
                .expect("the one admin slot"),
        );
        drop(Releasing::new(tokio::io::sink(), Arc::clone(&place)));
        assert!(
            slots.admit(Some(0), 0, AuthorityDomain::Admin).is_err(),
            "the control: held until the connection has ended"
        );
        (slots, place)
    }

    /// `end` marks the connection's place ended before the hand-over --
    /// and so before the owed frames, the
    /// close and the lanes' drop, which come after it and may let the
    /// writer finish and end the stream. A leaving data connection whose
    /// event lane the writer has not emptied waits in its hand-over (the
    /// control: `end` is still running), and the place is already free
    /// while it waits. Mutation: the mark moved after the hand-over, or
    /// after `end` returned (#817 round 2, F3; round 3, F4). That the mark
    /// comes only after the session's close is not this test's: the fake
    /// closes at once here, and the order is pinned by
    /// `a_stalled_connection_keeps_its_place_until_its_session_closed`.
    #[tokio::test]
    async fn the_place_is_ended_before_the_writer_is_let_finish() {
        let (slots, place) = written_place();
        let fake = Fake::default();
        let session = fake
            .open(SessionRequest::new("diag", None, [DataCapability::Commands]).expect("request"))
            .await
            .expect("a session");
        let (control, _control) = mpsc::channel(4);
        let (events, _events) = mpsc::channel(1);
        events
            .try_send(Frame::Response(answer("unread")))
            .expect("room");
        let (_, state) = watch::channel(None);
        let connection = Connection::<FakeSession, FakeAdmin> {
            lanes: Lanes { control, events },
            shared: shared(state),
            port: Port::Data(Arc::new(session)),
            version: IpcVersion { major: 3, minor: 0 },
            in_flight: JoinSet::new(),
            outbox: VecDeque::new(),
            tasks: HashMap::new(),
            flight: HashMap::new(),
            pending: VecDeque::new(),
            keepalive: None,
            sequence: 0,
        };
        let marked = Arc::clone(&place);
        let ending = tokio::spawn(async move {
            connection
                .end(
                    End::Left,
                    tokio::time::Instant::now() + Duration::from_secs(30),
                    &marked,
                )
                .await
        });
        let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
        while slots.admit(Some(0), 0, AuthorityDomain::Admin).is_err() {
            assert!(
                tokio::time::Instant::now() < deadline,
                "the place was not freed while the hand-over waited"
            );
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert!(
            !ending.is_finished(),
            "the control: the hand-over still waits"
        );
        assert_eq!(fake.script().closed, 1, "the session was closed");
        ending.abort();
    }

    /// With nothing to hand over, the place is free once `end` returns,
    /// and the close still goes after the owed answer.
    #[tokio::test]
    async fn an_admin_end_frees_a_written_place() {
        let (slots, place) = written_place();
        let (connection, rx) = ending(3, 0).await;
        connection
            .end(
                End::Close(TransportError::ShuttingDown),
                tokio::time::Instant::now(),
                &place,
            )
            .await;
        assert!(slots.admit(Some(0), 0, AuthorityDomain::Admin).is_ok());
        assert_eq!(drained(rx), ["a", "close ShuttingDown"]);
    }

    fn drained(mut rx: mpsc::Receiver<Frame>) -> Vec<String> {
        std::iter::from_fn(|| rx.try_recv().ok())
            .map(|frame| match frame {
                Frame::Response(r) => r.id.as_str().to_owned(),
                Frame::Close(close) => format!("close {:?}", close.code),
                other => panic!("an unexpected frame: {other:?}"),
            })
            .collect()
    }

    /// One slot left and a finished answer: the close takes the slot and
    /// the answer is dropped -- its request ended by the close -- rather
    /// than the answer taking it and the client reading EOF with no
    /// reason. With room for both, both go, the answer first. With no
    /// room at all, neither: the close is never queued behind the lane.
    #[tokio::test]
    async fn the_close_keeps_its_slot_ahead_of_the_answers() {
        let (connection, rx) = ending(3, 2).await;
        connection
            .end(
                End::Close(TransportError::ShuttingDown),
                tokio::time::Instant::now(),
                &unbounded_place(),
            )
            .await;
        assert_eq!(drained(rx), ["f0", "f1", "close ShuttingDown"]);

        let (connection, rx) = ending(4, 2).await;
        connection
            .end(
                End::Close(TransportError::ShuttingDown),
                tokio::time::Instant::now(),
                &unbounded_place(),
            )
            .await;
        assert_eq!(drained(rx), ["f0", "f1", "a", "close ShuttingDown"]);

        let (connection, rx) = ending(2, 2).await;
        tokio::time::timeout(
            Duration::from_secs(5),
            connection.end(
                End::Close(TransportError::ShuttingDown),
                tokio::time::Instant::now(),
                &unbounded_place(),
            ),
        )
        .await
        .expect("the end waits for no slot");
        assert_eq!(drained(rx), ["f0", "f1"]);
    }

    /// A stop counts a writer that ended by its own count, even one the
    /// stop aborted after it had ended, and the reading taken before the
    /// abort only for one the abort cancelled. As the gap was found, a
    /// writer that ended on another worker between the grace and the
    /// reading had dropped its lane, and the reading counted none of it
    /// (j183, from #724's review).
    #[tokio::test]
    async fn a_stop_takes_the_writers_own_count_unless_the_abort_cancelled_it() {
        let event = || {
            Frame::parse(
                r#"{"type":"event","sequence":0,"event_type":"endpoint.lease_changed","data":{"endpoint":"12D3KooWK26ch85cLfzj6U4MegkVaGjpTcecHrnDX1zeFV3DCycr","revoked_epoch":"AAAAAAAAAAAAAAAAAAAAAQ"}}"#,
            )
            .expect("an event")
        };
        // A socket too small for one frame, never read: the writer gives
        // up on the first event, the second still queued.
        let (_client, server) = tokio::io::duplex(8);
        let stall = Duration::from_millis(20);
        let (lanes, mut writer) = spawn_writer(server, 4, None, stall);
        lanes.events.send(event()).await.expect("queued");
        lanes.events.send(event()).await.expect("queued");
        while !writer.is_finished() {
            tokio::time::sleep(stall).await;
        }
        writer.abort();
        drop(lanes);
        assert_eq!(
            left_unwritten((&mut writer).await, 0),
            2,
            "an ended writer's own count, not the reading"
        );
        let cancelled = tokio::spawn(std::future::pending::<crate::frames::Unwritten>());
        cancelled.abort();
        assert_eq!(left_unwritten(cancelled.await, 7), 7, "the reading");
        let panicked = tokio::spawn(async {
            panic!("the writer");
            #[allow(unreachable_code)]
            std::future::pending::<crate::frames::Unwritten>().await
        });
        assert_eq!(left_unwritten(panicked.await, 7), 0, "nothing to count");
    }

    /// `numbered`'s order, which no server test reaches while every type
    /// is a 3.0 one: a type above the connection's version is skipped
    /// WITHOUT a number, a refused one of such a type too (#184 review
    /// F4), while at a version that has the type a refused one takes its
    /// number and a written one the next.
    #[test]
    fn a_type_above_the_version_takes_no_number_even_refused() {
        use interweave_local_client_api::LocalSessionEvent;
        let event = |reason_class: &str| {
            SessionEvent::Local(LocalSessionEvent::PeerDisconnected {
                peer: crate::fake::peer(),
                reason_class: reason_class.into(),
            })
        };
        let below = IpcVersion {
            major: 2,
            minor: 13,
        };
        let has_it = IpcVersion { major: 3, minor: 0 };
        let mut sequence = 7;
        assert!(numbered(&mut sequence, below, event("policy")).is_none());
        assert!(numbered(&mut sequence, below, event("")).is_none());
        assert_eq!(sequence, 7, "neither skipped event took a number");
        // The control: at 3.0 the refused one takes 7, the written one 8.
        assert!(numbered(&mut sequence, has_it, event("")).is_none());
        assert_eq!(
            sequence, 8,
            "a refused event the version has leaves its gap"
        );
        match numbered(&mut sequence, has_it, event("policy")) {
            Some(Frame::Event(frame)) => assert_eq!(frame.sequence, 8),
            other => panic!("written as an event: {other:?}"),
        }
        assert_eq!(sequence, 9);
    }
}
