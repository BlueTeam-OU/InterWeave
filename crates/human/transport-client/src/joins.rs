// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//
//! The channels an identity's session holds: the configuration's, the
//! identity's rows, and the joins and leaves on their way (`STATE.md`,
//! "An identity's joined channels", A 2026-12-03 and A 2026-12-03 (ii)).
//!
//! The rows themselves are the store's and the caller's: this facade is
//! told them at its start ([`TransportClient::joining`]) and after each
//! act ([`TransportClient::join_committed`], [`TransportClient::leave`]),
//! and holds the set they make so that every open, the first or one after
//! the daemon came back, joins the rows as they stand then. The shape is
//! the one agreed with the client lane by message (`01a23a49-8a7e`,
//! `01a23a4a-b33e`, `01a23a4c-8458`).
//!
//! [`TransportClient::joining`]: crate::TransportClient::joining
//! [`TransportClient::join_committed`]: crate::TransportClient::join_committed
//! [`TransportClient::leave`]: crate::TransportClient::leave

use std::collections::{BTreeMap, BTreeSet};
use std::future::Future;
use std::pin::Pin;

use futures::FutureExt as _;
use interweave_transport_api::{ChannelId, TransportError};

use crate::client::OPEN_WAIT_MS;
use crate::problem::ends_session;

/// How long a Join's session join, or a leave the client asks, waits for
/// the session's answer. Past it the join is the client's to end: it is
/// answered [`JoinRefusal::Lost`] and a leave is asked, so that no
/// session holds a join no row stands for
/// (`a_join_never_answered_is_lost_and_left_at_its_bound`). The open's
/// bound, as each is one command on the same session.
pub const JOIN_WAIT_MS: u64 = OPEN_WAIT_MS;

/// What [`TransportClient::join`](crate::TransportClient::join) and
/// [`TransportClient::join_again`](crate::TransportClient::join_again)
/// answer at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JoinStarted {
    /// The configuration names the channel: joined already, whatever the
    /// identity's count of rows; no row is to be written, and the answer
    /// says the channel is the configuration's.
    Configured,
    /// A row of the identity, or a Join on its way, holds the channel
    /// already: joined, and no row is to be written.
    Held,
    /// The session is asked; the answer comes from
    /// [`TransportClient::take_join_answers`](crate::TransportClient::take_join_answers),
    /// one per channel asked. A Try again pressed while one is on its way
    /// asks nothing new: its answer is that one's.
    Asked,
}

/// Why [`TransportClient::join`](crate::TransportClient::join) or
/// [`TransportClient::join_again`](crate::TransportClient::join_again)
/// refused before asking the session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JoinError {
    /// The identity holds no ready session.
    NoSession,
    /// Only `join_again`: no row of the identity holds the channel, so
    /// there is nothing to join again; the person's Join is `join`.
    NotARow,
}

/// Why a Join the session was asked for holds no join.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JoinRefusal {
    /// The session said no. It names no cause: the runtime answers a full
    /// subscription table and load alike.
    Refused,
    /// No answer within [`JOIN_WAIT_MS`], an answer that could mean the
    /// join was made, or the session ended under it; or a Try again
    /// joined after its row was left meanwhile. The client has already
    /// asked the session to leave the channel, or the session's end ended
    /// its joins. A post of the channel the session took before then and
    /// had not handed over is no longer the Join's: it is dropped
    /// uncommitted and counted, as any post no row holds
    /// ([`TransportClient::dropped_not_joined`](crate::TransportClient::dropped_not_joined)).
    Lost,
}

/// Why [`TransportClient::leave`](crate::TransportClient::leave) refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeaveError {
    /// The configuration names the channel: no Leave is offered for it.
    Configured,
    /// No row holds the channel. A Join on its way does not count: its
    /// row is not the facade's until
    /// [`TransportClient::join_committed`](crate::TransportClient::join_committed),
    /// and one that does not commit is settled by
    /// [`TransportClient::join_not_committed`](crate::TransportClient::join_not_committed)
    /// (`a_leave_of_a_channel_only_a_join_holds_is_not_held`).
    NotHeld,
}

/// One membership command on the session, shared with it.
pub(crate) type Membership = Pin<Box<dyn Future<Output = Result<(), TransportError>> + Send>>;

/// Who asked a join, which decides where its answer goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Why {
    /// The person's Join: answered by [`Channels::take_answers`].
    Person,
    /// A row a session was opened without (its row committed while the
    /// open was on its way): a refusal of it is the open's, kept in
    /// [`Channels::refused`].
    Row,
    /// The person's Try again of a refused row: answered by
    /// [`Channels::take_answers`], and joined it leaves
    /// [`Channels::refused`]. The row is committed already, so no commit
    /// is owed.
    Again,
    /// A Try again whose row the caller deleted while it was on its way:
    /// it holds the channel for nothing -- no post of it is committed, a
    /// person's Join does not see it -- and a join it made is left.
    Orphaned,
}

enum Joining {
    Asked {
        since: u64,
        why: Why,
        join: Membership,
    },
    /// Joined, waiting for the caller to say whether its row committed.
    /// `ended`: the session that made the join has ended since, and its
    /// join with it; no open since asked the channel, which no row held,
    /// so a commit owes it a join and a failed commit owes no leave.
    Answered { ended: bool },
}

/// The facade's channel bookkeeping.
pub(crate) struct Channels {
    configured: BTreeSet<ChannelId>,
    rows: BTreeSet<ChannelId>,
    joining: BTreeMap<ChannelId, Joining>,
    leaving: Vec<(u64, Membership)>,
    refused: BTreeSet<ChannelId>,
    answers: Vec<(ChannelId, Result<(), JoinRefusal>)>,
    dropped_not_joined: u64,
}

/// What a tick's poll of the membership commands found.
pub(crate) struct Polled {
    /// Channels whose join is to be ended by a leave.
    pub(crate) to_leave: Vec<ChannelId>,
    /// A join answered that the session ended.
    pub(crate) session_ended: bool,
}

impl Channels {
    pub(crate) fn new(configured: &[ChannelId]) -> Self {
        Self {
            configured: configured.iter().cloned().collect(),
            rows: BTreeSet::new(),
            joining: BTreeMap::new(),
            leaving: Vec::new(),
            refused: BTreeSet::new(),
            answers: Vec::new(),
            dropped_not_joined: 0,
        }
    }

    pub(crate) fn set_rows(&mut self, rows: impl IntoIterator<Item = ChannelId>) {
        self.rows = rows.into_iter().collect();
    }

    /// Whether a broadcast may be sent to `channel`: the configuration's
    /// or a row's.
    pub(crate) fn may_send(&self, channel: &ChannelId) -> bool {
        self.configured.contains(channel) || self.rows.contains(channel)
    }

    /// Whether a broadcast of `channel` reaching the session is committed:
    /// the configuration's, a row's, or a Join's on its way, which counts
    /// as its row from its asking until the caller says its row committed
    /// or did not. Anything else -- a channel left, its leave queued
    /// behind posts or failed -- is dropped uncommitted.
    pub(crate) fn admits(&mut self, channel: &ChannelId) -> bool {
        let admitted = self.configured.contains(channel)
            || self.rows.contains(channel)
            || self.holds_join(channel);
        if !admitted {
            self.dropped_not_joined = self.dropped_not_joined.saturating_add(1);
        }
        admitted
    }

    pub(crate) const fn dropped_not_joined(&self) -> u64 {
        self.dropped_not_joined
    }

    pub(crate) const fn refused(&self) -> &BTreeSet<ChannelId> {
        &self.refused
    }

    pub(crate) fn take_answers(&mut self) -> Vec<(ChannelId, Result<(), JoinRefusal>)> {
        std::mem::take(&mut self.answers)
    }

    /// What an open joins, in order: the configuration's channels, whose
    /// refusal fails the open as it always did, then every row the
    /// configuration does not name, each joined once.
    pub(crate) fn to_open(&self) -> (Vec<ChannelId>, Vec<ChannelId>) {
        let configured = self.configured.iter().cloned().collect();
        let rows = self
            .rows
            .iter()
            .filter(|c| !self.configured.contains(*c))
            .cloned()
            .collect();
        (configured, rows)
    }

    /// Whether the person's Join of `channel` needs the session: neither
    /// the configuration, a row nor a Join on its way holds it.
    pub(crate) fn held(&self, channel: &ChannelId) -> Option<JoinStarted> {
        if self.configured.contains(channel) {
            return Some(JoinStarted::Configured);
        }
        if self.rows.contains(channel) || self.holds_join(channel) {
            return Some(JoinStarted::Held);
        }
        None
    }

    /// Whether a join on its way, or answered and waiting for its commit,
    /// holds `channel`: every one but a Try again orphaned by a Leave.
    fn holds_join(&self, channel: &ChannelId) -> bool {
        match self.joining.get(channel) {
            None
            | Some(Joining::Asked {
                why: Why::Orphaned, ..
            }) => false,
            Some(_) => true,
        }
    }

    /// What the person's Try again of `channel` needs: `None` when the
    /// session is to be asked -- a row whose join was refused, with no
    /// Try again on its way.
    pub(crate) fn again(&self, channel: &ChannelId) -> Result<Option<JoinStarted>, JoinError> {
        if self.configured.contains(channel) {
            return Ok(Some(JoinStarted::Configured));
        }
        if !self.rows.contains(channel) {
            return Err(JoinError::NotARow);
        }
        if !self.refused.contains(channel) {
            // Joined since it was refused, by a later open.
            return Ok(Some(JoinStarted::Held));
        }
        if self.joining.contains_key(channel) {
            // A refused row is joined by nothing but a Try again: this
            // one's answer is the one on its way.
            return Ok(Some(JoinStarted::Asked));
        }
        Ok(None)
    }

    pub(crate) fn ask_again(&mut self, channel: ChannelId, join: Membership, now: u64) {
        self.joining.insert(
            channel,
            Joining::Asked {
                since: now,
                why: Why::Again,
                join,
            },
        );
    }

    pub(crate) fn ask(&mut self, channel: ChannelId, join: Membership, now: u64) {
        self.joining.insert(
            channel,
            Joining::Asked {
                since: now,
                why: Why::Person,
                join,
            },
        );
    }

    fn ask_row(&mut self, channel: ChannelId, join: Membership, now: u64) {
        self.joining.insert(
            channel,
            Joining::Asked {
                since: now,
                why: Why::Row,
                join,
            },
        );
    }

    pub(crate) fn leave_asked(&mut self, leave: Membership, now: u64) {
        self.leaving.push((now, leave));
    }

    /// The caller's row for an answered Join committed: it is a row now.
    /// Answers whether the held session is to be asked to join it: the
    /// session that made the join ended before the commit
    /// (`a_join_committed_after_a_reopen_is_joined_by_the_new_session`).
    pub(crate) fn committed(&mut self, channel: &ChannelId) -> bool {
        if let Some(Joining::Answered { ended }) = self.joining.get(channel) {
            let ended = *ended;
            self.joining.remove(channel);
            self.rows.insert(channel.clone());
            return ended;
        }
        false
    }

    /// The caller's row for an answered Join did not commit: forgotten,
    /// and the answer says whether its join is to be ended -- not when
    /// its session's end ended it
    /// (`a_join_not_committed_after_a_reopen_asks_no_leave`).
    pub(crate) fn not_committed(&mut self, channel: &ChannelId) -> bool {
        if let Some(Joining::Answered { ended }) = self.joining.get(channel) {
            let ended = *ended;
            self.joining.remove(channel);
            return !ended;
        }
        false
    }

    /// The caller deleted `channel`'s row: dropped from the set at once,
    /// so a post of it reaching the session from now on is not committed.
    pub(crate) fn remove_row(&mut self, channel: &ChannelId) -> Result<(), LeaveError> {
        if self.configured.contains(channel) {
            return Err(LeaveError::Configured);
        }
        if !self.rows.remove(channel) {
            return Err(LeaveError::NotHeld);
        }
        self.refused.remove(channel);
        if let Some(Joining::Asked { why, .. }) = self.joining.get_mut(channel)
            && *why == Why::Again
        {
            *why = Why::Orphaned;
        }
        Ok(())
    }

    /// A session opened: its refused rows replace the last open's, and
    /// the set's changes while it was on its way are made on it. Answers
    /// the channels to leave -- joined by the open, no longer held -- and
    /// to join -- rows the open did not ask.
    pub(crate) fn opened(
        &mut self,
        joined: &BTreeSet<ChannelId>,
        refused: BTreeSet<ChannelId>,
    ) -> (Vec<ChannelId>, Vec<ChannelId>) {
        self.refused = refused
            .into_iter()
            .filter(|c| self.rows.contains(c))
            .collect();
        let to_leave = joined
            .iter()
            .filter(|c| {
                !self.configured.contains(*c) && !self.rows.contains(*c) && !self.holds_join(c)
            })
            .cloned()
            .collect();
        let to_join = self
            .rows
            .iter()
            .filter(|c| {
                !self.configured.contains(*c)
                    && !joined.contains(*c)
                    && !self.refused.contains(*c)
                    && !self.joining.contains_key(*c)
            })
            .cloned()
            .collect();
        (to_leave, to_join)
    }

    pub(crate) fn ask_rows(
        &mut self,
        rows: Vec<ChannelId>,
        mut join: impl FnMut(ChannelId) -> Membership,
        now: u64,
    ) {
        for channel in rows {
            let membership = join(channel.clone());
            self.ask_row(channel, membership, now);
        }
    }

    /// Poll every command on its way once, at `now`.
    pub(crate) fn poll(&mut self, now: u64) -> Polled {
        let mut polled = Polled {
            to_leave: Vec::new(),
            session_ended: false,
        };
        let asked: Vec<ChannelId> = self
            .joining
            .iter()
            .filter(|(_, j)| matches!(j, Joining::Asked { .. }))
            .map(|(c, _)| c.clone())
            .collect();
        for channel in asked {
            let Some(Joining::Asked { since, why, join }) = self.joining.get_mut(&channel) else {
                continue;
            };
            let (since, why) = (*since, *why);
            let answer = match join.as_mut().now_or_never() {
                Some(answer) => answer,
                // THE CLIENT ENDS A JOIN IT HAS NO ANSWER FOR: dropped at
                // its bound and left, so no subscription stays without a
                // row (`a_join_never_answered_is_lost_and_left_at_its_bound`).
                None if now.saturating_sub(since) >= JOIN_WAIT_MS => Err(TransportError::Timeout),
                None => continue,
            };
            match answer {
                Ok(()) => match why {
                    Why::Person => {
                        self.joining
                            .insert(channel.clone(), Joining::Answered { ended: false });
                        self.answers.push((channel, Ok(())));
                    }
                    Why::Row => {
                        self.joining.remove(&channel);
                    }
                    Why::Again => {
                        self.joining.remove(&channel);
                        self.refused.remove(&channel);
                        self.answers.push((channel, Ok(())));
                    }
                    Why::Orphaned => {
                        self.joining.remove(&channel);
                        polled.to_leave.push(channel.clone());
                        self.answers.push((channel, Err(JoinRefusal::Lost)));
                    }
                },
                Err(e) => {
                    self.joining.remove(&channel);
                    let ended = ends_session(e);
                    // A join that may have been made -- unanswered, or
                    // answered `Timeout` -- is left; one the session's
                    // end ended needs no leave.
                    let lost = ended || e == TransportError::Timeout;
                    if lost && !ended {
                        polled.to_leave.push(channel.clone());
                    }
                    polled.session_ended |= ended;
                    match why {
                        // A refused Try again leaves its row refused, as
                        // it was.
                        Why::Person | Why::Again | Why::Orphaned => {
                            let refusal = if lost {
                                JoinRefusal::Lost
                            } else {
                                JoinRefusal::Refused
                            };
                            self.answers.push((channel, Err(refusal)));
                        }
                        Why::Row => {
                            if self.rows.contains(&channel) {
                                self.refused.insert(channel);
                            }
                        }
                    }
                }
            }
        }
        self.leaving.retain_mut(|(since, leave)| {
            leave.as_mut().now_or_never().is_none() && now.saturating_sub(*since) < JOIN_WAIT_MS
        });
        polled
    }

    /// The session ended: every command on its way is dropped with it,
    /// its joins ended by its end. A person's Join it held is answered
    /// [`JoinRefusal::Lost`]; one answered and waiting for its row's
    /// commit stays, for the caller to settle, marked ended: its join
    /// ended too, and the commit asks the next session's.
    pub(crate) fn session_ended(&mut self) {
        self.leaving.clear();
        let mut asked: Vec<(ChannelId, Why)> = Vec::new();
        for (channel, joining) in &mut self.joining {
            match joining {
                Joining::Asked { why, .. } => asked.push((channel.clone(), *why)),
                Joining::Answered { ended } => *ended = true,
            }
        }
        for (channel, why) in asked {
            self.joining.remove(&channel);
            if why != Why::Row {
                self.answers.push((channel, Err(JoinRefusal::Lost)));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ch(name: &str) -> ChannelId {
        ChannelId::parse(name).expect("valid")
    }

    #[test]
    fn an_open_joins_a_row_the_configuration_names_once() {
        let mut channels = Channels::new(&[ch("room")]);
        channels.set_rows([ch("room"), ch("other")]);
        let (configured, rows) = channels.to_open();
        assert_eq!(configured, vec![ch("room")]);
        assert_eq!(rows, vec![ch("other")]);
    }

    #[test]
    fn an_open_made_before_a_leave_leaves_and_one_before_a_commit_joins() {
        let mut channels = Channels::new(&[]);
        channels.set_rows([ch("kept"), ch("new")]);
        // The open asked `kept` and `gone`; `gone` was left and `new`
        // committed while it was on its way.
        let joined = BTreeSet::from([ch("kept"), ch("gone")]);
        let (to_leave, to_join) = channels.opened(&joined, BTreeSet::new());
        assert_eq!(to_leave, vec![ch("gone")]);
        assert_eq!(to_join, vec![ch("new")]);
    }
}
