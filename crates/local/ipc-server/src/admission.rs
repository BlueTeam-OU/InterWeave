// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! Who may connect, and how many (`LOCAL-IPC.md` §Multiple clients; plan
//! §16 (6)).
//!
//! Two checks, both before `hello`:
//!
//! - the PEER CREDENTIAL: the connecting process's uid must be the run
//!   directory's owner, a MUST on Unix. A mismatch is closed without a
//!   word -- nothing is written to a process of another uid -- and
//!   counted;
//! - the SLOTS: at most `max_clients` connections across both sockets, of
//!   which at most `max_admin_clients` on the admin socket. The limit
//!   counts connections, not applications.

use std::io;
use std::pin::Pin;
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Context, Poll};

use interweave_ipc_protocol::AuthorityDomain;
use tokio::io::AsyncWrite;

use crate::counters::Counters;

/// The client ceilings (`ipc.max_clients`, `ipc.max_admin_clients`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// Connections across both sockets (profile default 16).
    pub max_clients: usize,
    /// Of those, admin-socket connections (profile default 4).
    pub max_admin_clients: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_clients: 16,
            max_admin_clients: 4,
        }
    }
}

/// Why a connection was turned away before `hello`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Refusal {
    /// Another uid, or no credential at all: closed without a word.
    PeerCredential,
    /// Every slot of its kind is held: answered `close{Overloaded}`.
    Full,
}

/// The slots every connection draws from.
#[derive(Debug)]
pub(crate) struct Slots {
    limits: Limits,
    held: Mutex<(usize, usize)>,
    counters: Arc<Counters>,
}

/// One held slot: released, and the open-connection count lowered, when
/// it is dropped -- however the connection ends. It travels with the
/// connection's write half ([`Releasing`]), so it is dropped before the
/// server's half of the stream ends.
#[derive(Debug)]
pub(crate) struct Slot {
    slots: Arc<Slots>,
    domain: AuthorityDomain,
}

impl Slots {
    pub(crate) fn new(limits: Limits, counters: Arc<Counters>) -> Arc<Self> {
        Arc::new(Self {
            limits,
            held: Mutex::new((0, 0)),
            counters,
        })
    }

    /// Admit a connection whose peer has `peer_uid` (`None` when the socket
    /// could not report one), on `domain`, for a run directory owned by
    /// `owner_uid`.
    pub(crate) fn admit(
        self: &Arc<Self>,
        peer_uid: Option<u32>,
        owner_uid: u32,
        domain: AuthorityDomain,
    ) -> Result<Slot, Refusal> {
        if peer_uid != Some(owner_uid) {
            self.counters.peer_credential_refused();
            return Err(Refusal::PeerCredential);
        }
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        let (total, admin) = &mut *held;
        let admin_full =
            domain == AuthorityDomain::Admin && *admin >= self.limits.max_admin_clients;
        if *total >= self.limits.max_clients || admin_full {
            return Err(Refusal::Full);
        }
        *total += 1;
        if domain == AuthorityDomain::Admin {
            *admin += 1;
        }
        self.counters.opened(domain);
        Ok(Slot {
            slots: Arc::clone(self),
            domain,
        })
    }
}

/// A connection's write half holding the connection's [`Slot`]: the slot
/// is released BEFORE the server's half of the stream ends, at the
/// writer's `shutdown` and at its drop alike (`LOCAL-IPC.md` §Multiple
/// clients, A 2026-12-02). A client that read the server's end of stream
/// after its orderly close may therefore open again and is not refused
/// `Overloaded` for the connection it closed, which the admin port's
/// awaited close rests on (`LOCAL-CLIENT.md` §5).
///
/// Both ends go through here, so no path frees the place after the
/// stream's end: the writer's own `shutdown` when it ends, its drop when
/// it is aborted at `CLOSE_GRACE` (the write half then ends only as it is
/// dropped, after the slot), and `hello`'s refusal, which shuts the same
/// wrapper. Pinned by `the_slot_is_released_before_the_stream_is_shut` and
/// `the_slot_is_released_before_the_stream_is_dropped`, and over a socket
/// by `item_16_an_admin_close_frees_its_place_before_the_stream_ends`
/// (`tests/local-client-conformance`). As the gap was found, the slot was
/// dropped at the end of the connection's task, after the writer had
/// ended the stream, so a client that read to the end could still be
/// refused its next open.
///
/// Freeing the place before a writer that is still flushing ends costs
/// nothing at the limits: a write half is shut only once the writer is
/// done, and dropped only at the end of its bound.
pub(crate) struct Releasing<W> {
    slot: Option<Slot>,
    inner: W,
}

impl<W> Releasing<W> {
    pub(crate) const fn new(inner: W, slot: Slot) -> Self {
        Self {
            slot: Some(slot),
            inner,
        }
    }
}

impl<W: AsyncWrite + Unpin> AsyncWrite for Releasing<W> {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.inner).poll_write(cx, buf)
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        // The place first: the client may read the end of stream the
        // moment the shutdown is made.
        drop(self.slot.take());
        Pin::new(&mut self.inner).poll_shutdown(cx)
    }
}

impl<W> Drop for Releasing<W> {
    /// Runs before `inner` is dropped, which ends the stream when nothing
    /// shut it first.
    fn drop(&mut self) {
        drop(self.slot.take());
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        let mut held = self
            .slots
            .held
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let (total, admin) = &mut *held;
        *total = total.saturating_sub(1);
        if self.domain == AuthorityDomain::Admin {
            *admin = admin.saturating_sub(1);
        }
        self.slots.counters.closed(self.domain);
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]
    use super::*;

    const OWNER: u32 = 1000;

    fn slots(max_clients: usize, max_admin_clients: usize) -> (Arc<Slots>, Arc<Counters>) {
        let counters = Arc::new(Counters::default());
        let limits = Limits {
            max_clients,
            max_admin_clients,
        };
        (Slots::new(limits, Arc::clone(&counters)), counters)
    }

    /// A foreign uid cannot be made unprivileged, so it is injected: the
    /// owner's uid is admitted, one other is refused and counted, and so
    /// is a peer whose credential could not be read.
    #[test]
    fn only_the_run_directorys_owner_is_admitted() {
        let (slots, counters) = slots(16, 4);
        let _ok = slots
            .admit(Some(OWNER), OWNER, AuthorityDomain::Data)
            .expect("the owner");
        assert_eq!(
            slots
                .admit(Some(OWNER + 1), OWNER, AuthorityDomain::Data)
                .err(),
            Some(Refusal::PeerCredential)
        );
        assert_eq!(
            slots.admit(None, OWNER, AuthorityDomain::Admin).err(),
            Some(Refusal::PeerCredential)
        );
        let snapshot = counters.snapshot();
        assert_eq!(snapshot.peer_credential_refused_total, 2);
        assert_eq!(snapshot.data_connections, 1, "a refusal holds no slot");
    }

    #[test]
    fn the_total_counts_both_sockets_and_the_admin_sublimit_counts_its_own() {
        let (slots, counters) = slots(3, 1);
        let admin = slots
            .admit(Some(OWNER), OWNER, AuthorityDomain::Admin)
            .expect("one admin");
        assert_eq!(
            slots
                .admit(Some(OWNER), OWNER, AuthorityDomain::Admin)
                .err(),
            Some(Refusal::Full),
            "the admin sublimit"
        );
        let data = [
            slots
                .admit(Some(OWNER), OWNER, AuthorityDomain::Data)
                .expect("data 1"),
            slots
                .admit(Some(OWNER), OWNER, AuthorityDomain::Data)
                .expect("data 2"),
        ];
        assert_eq!(
            slots.admit(Some(OWNER), OWNER, AuthorityDomain::Data).err(),
            Some(Refusal::Full),
            "the total counts the admin connection too"
        );
        assert_eq!(
            (
                counters.snapshot().data_connections,
                counters.snapshot().admin_connections
            ),
            (2, 1)
        );
        drop(admin);
        let _again = slots
            .admit(Some(OWNER), OWNER, AuthorityDomain::Admin)
            .expect("a released slot is free again");
        drop(data);
        assert_eq!(counters.snapshot().data_connections, 0);
        assert_eq!(counters.snapshot().admin_connections, 1);
    }

    /// A write half that records how many connections the slots held at
    /// the moment it was shut, and at the moment it was dropped -- the two
    /// ways the server's half of a stream ends.
    struct Watched {
        slots: Arc<Slots>,
        shut: Arc<Mutex<Option<usize>>>,
        dropped: Arc<Mutex<Option<usize>>>,
    }

    fn held(slots: &Slots) -> usize {
        slots.held.lock().unwrap_or_else(PoisonError::into_inner).0
    }

    fn record(at: &Mutex<Option<usize>>, slots: &Slots) {
        *at.lock().unwrap_or_else(PoisonError::into_inner) = Some(held(slots));
    }

    impl AsyncWrite for Watched {
        fn poll_write(
            self: Pin<&mut Self>,
            _: &mut Context<'_>,
            buf: &[u8],
        ) -> Poll<io::Result<usize>> {
            Poll::Ready(Ok(buf.len()))
        }

        fn poll_flush(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
            Poll::Ready(Ok(()))
        }

        fn poll_shutdown(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
            record(&self.shut, &self.slots);
            Poll::Ready(Ok(()))
        }
    }

    impl Drop for Watched {
        fn drop(&mut self) {
            record(&self.dropped, &self.slots);
        }
    }

    type Records = (Arc<Mutex<Option<usize>>>, Arc<Mutex<Option<usize>>>);

    /// An admin connection's write half holding its slot, at a limit of
    /// one, with what it records.
    fn watched() -> (Arc<Slots>, Releasing<Watched>, Records) {
        let (slots, _) = slots(16, 1);
        let slot = slots
            .admit(Some(OWNER), OWNER, AuthorityDomain::Admin)
            .expect("the one admin slot");
        let records: Records = Default::default();
        let write = Releasing::new(
            Watched {
                slots: Arc::clone(&slots),
                shut: Arc::clone(&records.0),
                dropped: Arc::clone(&records.1),
            },
            slot,
        );
        (slots, write, records)
    }

    /// The server's half of the stream is shut only after the place is
    /// freed (`LOCAL-IPC.md` §Multiple clients, A 2026-12-02): the slots
    /// held none when the write half was shut, and the next admin open is
    /// admitted at a limit of one. The control: before the shutdown the
    /// slot is held and an open is refused.
    #[tokio::test]
    async fn the_slot_is_released_before_the_stream_is_shut() {
        use tokio::io::AsyncWriteExt as _;
        let (slots, mut write, (shut, _)) = watched();
        assert_eq!(
            held(&slots),
            1,
            "the control: held while the stream is open"
        );
        assert_eq!(
            slots
                .admit(Some(OWNER), OWNER, AuthorityDomain::Admin)
                .err(),
            Some(Refusal::Full)
        );
        write.shutdown().await.expect("shut");
        assert_eq!(
            *shut.lock().unwrap_or_else(PoisonError::into_inner),
            Some(0),
            "freed before the shutdown reached the stream"
        );
        assert!(
            slots
                .admit(Some(OWNER), OWNER, AuthorityDomain::Admin)
                .is_ok()
        );
    }

    /// A write half dropped unshut -- the writer aborted at its bound --
    /// frees the place before the drop ends the stream.
    #[test]
    fn the_slot_is_released_before_the_stream_is_dropped() {
        let (slots, write, (_, dropped)) = watched();
        assert_eq!(
            held(&slots),
            1,
            "the control: held while the stream is open"
        );
        drop(write);
        assert_eq!(
            *dropped.lock().unwrap_or_else(PoisonError::into_inner),
            Some(0),
            "freed before the drop reached the stream"
        );
    }
}
