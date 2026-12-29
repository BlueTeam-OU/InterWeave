// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The trust settings' state (`human-client-ui.md` §8): the trusted peers
//! of the identity in front -- its own set, never the operator's list --
//! as the daemon last said, the `PeerId` being typed, and a change waiting for
//! the person's confirmation. Pure: the root carries the intents out and
//! feeds back what the daemon answered.
//!
//! A change is never made from a proposal. The person proposes -- the
//! typed `PeerId`, or a listed peer's removal -- the view shows the exact
//! `PeerId` and the scope, and only [`TrustSettings::confirm`] of the
//! change shown yields the intent that reaches the daemon. Nothing a message carries reaches
//! here: the inputs are the settings view's alone.

#[cfg(test)]
use interweave_human_client_api::TrustRow;
use interweave_human_client_api::{TrustList, TrustProblem, TrustSetFailure};
use interweave_transport_api::TransportIdentity;

use crate::model::Intent;

/// One trust change: allow `peer`, or revoke it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TrustChange {
    /// The exact `PeerId`.
    pub peer: TransportIdentity,
    /// Allow it (`true`) or revoke it (`false`).
    pub allowed: bool,
}

/// Why a typed `PeerId` was not proposed: the person can correct it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EntryProblem {
    /// Not a `PeerId` in canonical form.
    NotAPeerId,
    /// This profile's own identity, never a peer to trust.
    OwnIdentity,
    /// Already among the identity's trusted peers.
    AlreadyTrusted,
}

/// What the last action came to, for the view to say once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrustOutcome {
    /// The daemon made the change.
    Changed(TrustChange),
    /// The daemon did not confirm the change, which may have been made;
    /// the list is read again.
    Unconfirmed(TrustChange),
    /// Reading or changing did nothing.
    Problem(TrustProblem),
    /// The daemon refused the change: a later change of the same peer
    /// from another admin connection stands (IPC 2.10, `superseded`).
    /// Nothing was written; the list is read again to show that
    /// change, and nothing is retried.
    Superseded(TrustChange),
    /// The list a change left to read again could not be read: it may
    /// not show that change. Never "nothing was changed", which may be
    /// false here.
    NotReadAgain(TrustProblem),
    /// The typed `PeerId` was not proposed.
    Entry(EntryProblem),
}

/// Where the latest outcome came from, which decides where it is said:
/// a trust step's outcome is its block's to say, never the settings'
/// (add-a-peer §5.3, §5.7).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum OutcomeFrom {
    /// A change confirmed in the trust settings, or a field's refusal.
    #[default]
    Settings,
    /// A change a trust step on Peers made.
    TrustStep,
    /// A read of the list, wherever it was asked.
    Read,
}

/// What a person did in the trust settings, as a view hands it to the
/// root ([`crate::ViewEvent::Trust`]); the root applies it with
/// [`TrustSettings::input`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrustInput {
    /// The settings opened.
    Opened,
    /// The `PeerId` field now reads this.
    EntryChanged(String),
    /// Propose trusting the typed `PeerId`.
    ProposeAllow,
    /// Propose removing trust from a listed peer.
    ProposeRevoke(TransportIdentity),
    /// Carry out the change on show, named as it was shown: it is made
    /// only while it is still the change waiting, so a press can never
    /// confirm a proposal that replaced the one on screen.
    Confirm(TrustChange),
    /// Drop the change on show.
    Cancel,
    /// A contact's page opened: its route rows say their trust from the
    /// list, so it is read when it is not the daemon's word
    /// ([`TrustSettings::contact_page_opened`]). Unlike `Opened`, it is
    /// not the settings opening.
    ContactPageOpened,
}

/// The trust settings, as a view renders them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TrustSettings {
    list: Option<TrustList>,
    reading: bool,
    entry: String,
    pending: Option<TrustChange>,
    in_flight: Option<TrustChange>,
    outcome: Option<TrustOutcome>,
    /// A new mark at every outcome, so the same outcome twice is still
    /// news ([`crate::mark::next_mark`]).
    outcomes: u64,
    /// The list shown may not be the daemon's: a change was made, or may
    /// have been, and its list was not read back.
    reread: bool,
    /// The read on its way is that owed re-read.
    rereading: bool,
    /// Whether the list kept is the daemon's word: not after a failed
    /// read, nor after a change that may have been made, until a read
    /// started after it succeeds, or its own read-back comes
    /// ([`Self::confirmed_list`]).
    held: Held,
    /// Each peer whose change's answer was lost, with the count of
    /// changes sent when it was: "pending" until a read that started
    /// after it was sent succeeds (add-a-peer §5.3). At most one per peer.
    lost: Vec<(TransportIdentity, u64)>,
    /// Changes sent so far, and how many were sent when the read on its
    /// way started: a read ends only what was sent before it.
    sent: u64,
    read_from: u64,
    /// The change on its way whose waiting block went with its page: its
    /// answer, when it comes, is no one's to show, so one saying nothing
    /// was written still leaves the list to read ([`Self::answer_lost`]).
    unanswered: Option<TrustChange>,
    /// The change on its way, when a trust step sent it.
    step_change: Option<TrustChange>,
    /// Where the latest outcome came from.
    outcome_from: OutcomeFrom,
    /// Peers a trust step's allow was answered as made for, while the
    /// list is not the daemon's word: their rows read Trusted (add-a-peer
    /// §5.2) until a confirmed list speaks for them. Decided as each
    /// answer lands: any later change of the peer that may have been
    /// written drops it, as does its answer lost or a new session
    /// (`a_trust_made_here_is_dropped_by_any_later_change_of_its_peer`).
    made_here: Vec<(TransportIdentity, u64)>,
    /// How many changes were sent when the read that gave the kept list
    /// started -- a change's own read-back counting that change: a read
    /// that started earlier never replaces it
    /// (`a_read_speaks_only_for_what_was_sent_before_it_started`).
    list_from: u64,
    /// The latest change that may have been written with no list read
    /// back since -- made but not read back, unconfirmed, or lost with
    /// its page -- by its count: a read started before it is not the
    /// daemon's word.
    unread_write: u64,
}

/// Whether a list kept is the daemon's word.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Held {
    /// As the last read answered.
    #[default]
    AsRead,
    /// A read failed, or a change may have reached the daemon, since
    /// the list was last read.
    MayHaveChanged,
}

impl TrustSettings {
    /// Apply what the person did: the intent it asks for, if any -- a
    /// read on opening, a change only on confirmation.
    pub fn input(&mut self, input: TrustInput) -> Option<Intent> {
        match input {
            TrustInput::Opened => self.opened(),
            TrustInput::EntryChanged(text) => {
                self.entry_changed(text);
                None
            }
            TrustInput::ProposeAllow => {
                self.propose_allow();
                None
            }
            TrustInput::ProposeRevoke(peer) => {
                self.propose_revoke(&peer);
                None
            }
            TrustInput::Confirm(shown) => self.confirm(&shown),
            TrustInput::Cancel => {
                self.cancel();
                None
            }
            TrustInput::ContactPageOpened => self.contact_page_opened(),
        }
    }

    /// A contact's page opened (identities design section 5.1): the list
    /// is read when it is not the daemon's word -- not read yet, its read
    /// failed, or a change may have altered it -- so the route rows can
    /// say their trust; nothing while it is, or while a read or a change
    /// is on its way
    /// (`a_route_rows_trust_is_said_only_from_a_list_the_daemon_gave`).
    pub fn contact_page_opened(&mut self) -> Option<Intent> {
        if self.confirmed_list().is_some() {
            return None;
        }
        self.opened()
    }

    /// The view opened: read the identity's trusted peers, unless a read
    /// or a change is already on its way.
    pub fn opened(&mut self) -> Option<Intent> {
        if self.reading || self.in_flight.is_some() {
            return None;
        }
        self.reading = true;
        self.read_from = self.sent;
        Some(Intent::ReadTrust)
    }

    /// The `PeerId` field now reads `text`.
    pub fn entry_changed(&mut self, text: String) {
        self.entry = text;
    }

    /// Propose trusting the typed `PeerId`: a confirmation to show, or why
    /// not. Whitespace around it is ignored, since a pasted `PeerId` often
    /// carries a newline; anything else must be the canonical form.
    pub fn propose_allow(&mut self) {
        let typed = self.entry.trim();
        let Ok(peer) = TransportIdentity::parse(typed) else {
            self.say(
                TrustOutcome::Entry(EntryProblem::NotAPeerId),
                OutcomeFrom::Settings,
            );
            return;
        };
        // Only against a list read, as a removal is: before it, neither
        // check below can be made (`an_allow_is_proposed_only_against_a_list_read`).
        let Some(list) = self.list.as_ref() else {
            return;
        };
        if let Some(why) = entry_problem(list, &peer) {
            self.say(TrustOutcome::Entry(why), OutcomeFrom::Settings);
            return;
        }
        self.pending = Some(TrustChange {
            peer,
            allowed: true,
        });
    }

    /// Propose trusting `peer`, named by a view that shows it in full as
    /// its own confirmation (the add page's step two): the change to
    /// confirm, unless `peer` is this profile's own identity or the list,
    /// on the daemon's word ([`Self::confirmed_list`]), already allows it.
    /// With the list unread or unconfirmed it is proposed still: the step
    /// offers a block for every peer then, and the daemon refuses this
    /// profile's own identity itself. Nothing is sent until
    /// [`Self::confirm`].
    pub fn propose_allow_of(&mut self, peer: &TransportIdentity) -> Option<TrustChange> {
        // This profile's own identity from the kept list: should it be
        // stale, the daemon still refuses its own identity itself. But
        // "already trusted" only on the daemon's word, or a Trust offered
        // while trust is unread would go nowhere.
        let own = self
            .list
            .as_ref()
            .is_some_and(|l| l.local_peer.as_ref() == Some(peer));
        if own || self.confirmed_list().is_some_and(|l| l.allows(peer)) {
            return None;
        }
        let change = TrustChange {
            peer: peer.clone(),
            allowed: true,
        };
        self.pending = Some(change.clone());
        Some(change)
    }

    /// Propose removing trust from `peer`, which must be listed: a
    /// confirmation to show.
    pub fn propose_revoke(&mut self, peer: &TransportIdentity) {
        if self.list.as_ref().is_some_and(|l| l.allows(peer)) {
            self.pending = Some(TrustChange {
                peer: peer.clone(),
                allowed: false,
            });
        }
    }

    /// The person confirmed `shown`, the change on screen: the intent that
    /// makes it, if it is still the one waiting. The only way to one.
    pub fn confirm(&mut self, shown: &TrustChange) -> Option<Intent> {
        if self.in_flight.is_some() || self.pending.as_ref() != Some(shown) {
            return None;
        }
        let change = self.pending.take()?;
        self.in_flight = Some(change.clone());
        self.sent = self.sent.wrapping_add(1);
        Some(Intent::SetTrust(change))
    }

    /// The person declined the change on show.
    pub fn cancel(&mut self) {
        self.pending = None;
    }

    /// The daemon's answer to a read. A re-read a change left owed that
    /// fails says the list may be stale, never that nothing changed. A
    /// waiting change the new list makes moot -- an allow of a peer now
    /// listed or of this profile -- is dropped.
    pub fn read(&mut self, answer: Result<TrustList, TrustProblem>) {
        self.reading = false;
        let rereading = std::mem::take(&mut self.rereading);
        match answer {
            // Older than the list kept -- a change's read-back came after
            // it started: it says nothing the kept list does not.
            Ok(_) if self.read_from < self.list_from => {}
            Ok(list) => {
                if self
                    .pending
                    .as_ref()
                    .is_some_and(|c| c.allowed && entry_problem(&list, &c.peer).is_some())
                {
                    self.pending = None;
                }
                self.list = Some(list);
                // A read ends what was sent before it started, never a
                // change sent while it was on its way: one lost since
                // keeps the list from being the daemon's word (§5.3).
                let from = self.read_from;
                self.list_from = from;
                self.lost.retain(|(_, sent)| *sent > from);
                self.made_here.retain(|(_, sent)| *sent > from);
                self.held = if self.unread_write > from {
                    Held::MayHaveChanged
                } else {
                    Held::AsRead
                };
            }
            Err(problem) => {
                // The list as last read stays on show, but it is no
                // longer the daemon's word on what it holds.
                self.held = Held::MayHaveChanged;
                if rereading {
                    // A read, whoever's change left it owed: said where it
                    // lands, by the trust line on Peers -- a step's block
                    // has already said its own answer.
                    self.say(TrustOutcome::NotReadAgain(problem), OutcomeFrom::Read);
                } else {
                    self.say(TrustOutcome::Problem(problem), OutcomeFrom::Read);
                }
            }
        }
    }

    /// The daemon's answer to `change`: the list read back, or why
    /// not -- and whether the change was made, which is what the person is
    /// told: "nothing was changed" only when nothing was. A change made or
    /// possibly made whose list was not read back is read again
    /// ([`Self::take_reread`]). The typed `PeerId` is cleared once it is
    /// trusted.
    pub fn set(&mut self, change: TrustChange, answer: Result<TrustList, TrustSetFailure>) {
        if self.in_flight.as_ref() == Some(&change) {
            self.in_flight = None;
        }
        let from = if self.step_change.take_if(|c| *c == change).is_some() {
            OutcomeFrom::TrustStep
        } else {
            OutcomeFrom::Settings
        };
        // Lost when its page closed: the rows went unknown then, and an
        // answer that wrote nothing has them read again rather than left
        // so (`a_trust_awaited_when_its_page_closes_is_pending`).
        if self.unanswered.as_ref() == Some(&change) {
            self.unanswered = None;
            if matches!(answer, Err(TrustSetFailure::NotMade(_))) {
                self.reread = true;
            }
        }
        // A later change of the peer that may have been written: what an
        // earlier allow made here said of it no longer stands.
        if !matches!(answer, Err(TrustSetFailure::NotMade(_))) {
            self.made_here.retain(|(p, _)| p != &change.peer);
        }
        // Answered as made: what a lost change of this peer left pending
        // is known now. Unconfirmed sets it pending again below.
        if matches!(answer, Ok(_) | Err(TrustSetFailure::MadeNotReadBack(_))) {
            self.lost.retain(|(peer, _)| peer != &change.peer);
        }
        match answer {
            // The list read back is the daemon's, and another local
            // administrator may have changed the same peer in between: a
            // list that says otherwise is not reported as the change made.
            Ok(list) if list.allows(&change.peer) != change.allowed => {
                self.read_back(list);
                self.reread = true;
                self.say(TrustOutcome::Unconfirmed(change), from);
            }
            Ok(list) => {
                self.made(&change);
                self.read_back(list);
                self.say(TrustOutcome::Changed(change), from);
            }
            Err(TrustSetFailure::MadeNotReadBack(_)) => {
                self.made(&change);
                self.unread_write = self.sent;
                if change.allowed && from == OutcomeFrom::TrustStep {
                    self.made_here.push((change.peer.clone(), self.sent));
                }
                self.held = Held::MayHaveChanged;
                self.reread = true;
                self.say(TrustOutcome::Changed(change), from);
            }
            Err(TrustSetFailure::Unconfirmed(_)) => {
                self.unread_write = self.sent;
                self.lost.retain(|(peer, _)| peer != &change.peer);
                self.lost.push((change.peer.clone(), self.sent));
                self.held = Held::MayHaveChanged;
                self.reread = true;
                self.say(TrustOutcome::Unconfirmed(change), from);
            }
            Err(TrustSetFailure::NotMade(problem)) => {
                self.say(TrustOutcome::Problem(problem), from);
            }
            // Written by nobody here, and perhaps by the later connection:
            // the list on show is not the daemon's now, and a read started
            // before the refusal does not make it so -- one started after
            // does (add-a-peer §5.3). It ends a lost change of the peer
            // too: that change was sent on an older connection than this
            // one, which the contract never applies after this refusal's
            // cause (`a_superseded_change_is_not_made_and_reads_the_list_again`).
            Err(TrustSetFailure::Superseded) => {
                self.lost.retain(|(peer, _)| peer != &change.peer);
                self.unread_write = self.sent;
                self.held = Held::MayHaveChanged;
                self.reread = true;
                self.say(TrustOutcome::Superseded(change), from);
            }
        }
    }

    /// A change's list read back: a read started after that change and
    /// every one before it was sent -- changes go one at a time -- so it
    /// ends every lost one and is the daemon's word (§5.3, "any read").
    fn read_back(&mut self, list: TrustList) {
        self.list = Some(list);
        self.list_from = self.sent;
        self.lost.clear();
        self.made_here.clear();
        self.held = Held::AsRead;
    }

    fn made(&mut self, change: &TrustChange) {
        if change.allowed && self.entry.trim() == change.peer.as_str() {
            self.entry.clear();
        }
    }

    /// The read a change's answer left owed, once nothing else is on its
    /// way: the root asks after applying the daemon's answers.
    pub fn take_reread(&mut self) -> Option<Intent> {
        if !self.reread || self.reading || self.in_flight.is_some() {
            return None;
        }
        self.reread = false;
        self.reading = true;
        self.rereading = true;
        self.read_from = self.sent;
        Some(Intent::ReadTrust)
    }

    fn say(&mut self, outcome: TrustOutcome, from: OutcomeFrom) {
        self.outcome = Some(outcome);
        self.outcome_from = from;
        self.outcomes = crate::mark::next_mark();
    }

    /// Carry out `shown` for a trust step on Peers, as [`Self::confirm`]
    /// does: its outcome is the step's ([`Self::outcome_from`]).
    pub fn confirm_in_step(&mut self, shown: &TrustChange) -> Option<Intent> {
        let intent = self.confirm(shown)?;
        self.step_change = Some(shown.clone());
        Some(intent)
    }

    /// The change of `peer`'s trust on its way lost its waiting block --
    /// the page closed (add-a-peer §5.3): its answer counts as lost, so
    /// `peer` is pending and the list kept is not the daemon's word until
    /// a read started after it was sent succeeds or its answer says it
    /// was made.
    pub fn answer_lost(&mut self, peer: &TransportIdentity) {
        let Some(change) = self.in_flight.clone().filter(|c| &c.peer == peer) else {
            return;
        };
        self.lost.retain(|(p, _)| p != peer);
        self.lost.push((peer.clone(), self.sent));
        self.unread_write = self.sent;
        self.held = Held::MayHaveChanged;
        self.made_here.retain(|(p, _)| p != peer);
        self.unanswered = Some(change);
    }

    /// A session became ready: the runtime may be another, so what an
    /// allow made on the last one said no longer stands.
    pub fn session_ready(&mut self) {
        self.made_here.clear();
    }

    /// Whether a trust step's allow of `peer` was answered as made and
    /// no later change of it may have been written since, while the list
    /// is not the daemon's word.
    #[must_use]
    pub fn trusted_here(&self, peer: &TransportIdentity) -> bool {
        self.made_here.iter().any(|(p, _)| p == peer)
    }

    /// Whether a change of `peer`'s trust is pending: its answer lost,
    /// and no read started after it was sent has succeeded since.
    #[must_use]
    pub fn is_pending(&self, peer: &TransportIdentity) -> bool {
        self.lost.iter().any(|(p, _)| p == peer)
    }

    /// The identity's trusted peers as last read, or `None` before the
    /// first read.
    #[must_use]
    pub const fn list(&self) -> Option<&TrustList> {
        self.list.as_ref()
    }

    /// The list only while it is the daemon's word: `None` before
    /// the first read, after a read that failed, and after a change that
    /// may have been made until a read started after it succeeds, or its
    /// own read-back comes (`a_read_speaks_only_for_what_was_sent_before_it_started`).
    /// What holds the list as a fact (decision 8's notice, a row's trust
    /// state) reads this.
    #[must_use]
    pub const fn confirmed_list(&self) -> Option<&TrustList> {
        match self.held {
            Held::AsRead => self.list.as_ref(),
            Held::MayHaveChanged => None,
        }
    }

    /// Whether the list's read has answered: `Some(true)` while the list
    /// is the daemon's word, `Some(false)` once a read failed or a change
    /// may have altered it, `None` while no read has answered or one is on
    /// its way.
    #[must_use]
    pub(crate) fn read_answered(&self) -> Option<bool> {
        if self.reading || self.in_flight.is_some() {
            return None;
        }
        match (self.held, &self.list) {
            (Held::AsRead, Some(_)) => Some(true),
            (Held::AsRead, None) => None,
            (Held::MayHaveChanged, _) => Some(false),
        }
    }

    /// Whether a read is on its way.
    #[must_use]
    pub const fn reading(&self) -> bool {
        self.reading
    }

    /// Whether a change's answer left the list to read again and the
    /// read has not been asked yet ([`Self::take_reread`]).
    #[must_use]
    pub const fn reread_owed(&self) -> bool {
        self.reread
    }

    /// The `PeerId` field's text.
    #[must_use]
    pub fn entry(&self) -> &str {
        &self.entry
    }

    /// The change waiting for the person's confirmation.
    #[must_use]
    pub const fn pending(&self) -> Option<&TrustChange> {
        self.pending.as_ref()
    }

    /// The change sent and not answered yet.
    #[must_use]
    pub const fn in_flight(&self) -> Option<&TrustChange> {
        self.in_flight.as_ref()
    }

    /// The last outcome, and a mark that rises with each, so a view
    /// announces one only when its mark is above the last it announced.
    #[must_use]
    pub const fn outcome(&self) -> (Option<&TrustOutcome>, u64) {
        (self.outcome.as_ref(), self.outcomes)
    }

    /// Where the latest outcome came from.
    #[must_use]
    pub const fn outcome_from(&self) -> OutcomeFrom {
        self.outcome_from
    }
}

/// Why `peer` is not one to allow against `list`, if it is not.
fn entry_problem(list: &TrustList, peer: &TransportIdentity) -> Option<EntryProblem> {
    if list.local_peer.as_ref() == Some(peer) {
        Some(EntryProblem::OwnIdentity)
    } else if list.allows(peer) {
        Some(EntryProblem::AlreadyTrusted)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]
    use super::*;
    use interweave_profile_identity::ProfileIdentity;

    fn peer() -> TransportIdentity {
        ProfileIdentity::generate()
            .transport_identity()
            .expect("a peer")
    }

    fn read(me: &TransportIdentity, allowed: &[TransportIdentity]) -> TrustSettings {
        let mut s = TrustSettings::default();
        assert_eq!(s.opened(), Some(Intent::ReadTrust));
        assert_eq!(s.opened(), None, "one read at a time");
        s.read(Ok(TrustList {
            local_peer: Some(me.clone()),
            allowed: allowed.iter().cloned().map(TrustRow::added_here).collect(),
        }));
        s
    }

    #[test]
    fn a_typed_peer_is_trusted_only_through_its_confirmation() {
        let (me, them) = (peer(), peer());
        let mut s = read(&me, &[]);
        s.entry_changed(format!("  {}\n", them.as_str()));
        s.propose_allow();
        let change = TrustChange {
            peer: them.clone(),
            allowed: true,
        };
        assert_eq!(s.pending(), Some(&change), "shown for confirmation");
        assert_eq!(s.confirm(&change), Some(Intent::SetTrust(change.clone())));
        assert_eq!(s.confirm(&change), None, "one change, once");
        s.set(
            change.clone(),
            Ok(TrustList {
                local_peer: Some(me),
                allowed: vec![TrustRow::added_here(them)],
            }),
        );
        assert_eq!(s.outcome().0, Some(&TrustOutcome::Changed(change)));
        assert_eq!(s.take_reread(), None, "read back: nothing owed");
        assert_eq!(s.entry(), "", "the trusted PeerId leaves the field");
        assert_eq!(s.in_flight(), None);
    }

    #[test]
    fn of_every_input_only_opening_and_confirming_ask_for_anything() {
        let (me, them) = (peer(), peer());
        let mut s = TrustSettings::default();
        let mut asked = Vec::new();
        for input in [
            TrustInput::Opened,
            TrustInput::EntryChanged(them.as_str().to_owned()),
            TrustInput::ProposeAllow,
            TrustInput::Cancel,
            TrustInput::ProposeAllow,
            TrustInput::ProposeRevoke(them.clone()),
            TrustInput::Confirm(TrustChange {
                peer: them.clone(),
                allowed: true,
            }),
        ] {
            if matches!(input, TrustInput::EntryChanged(_)) {
                s.read(Ok(TrustList {
                    local_peer: Some(me.clone()),
                    allowed: Vec::new(),
                }));
            }
            asked.extend(s.input(input));
        }
        assert_eq!(
            asked,
            [
                Intent::ReadTrust,
                Intent::SetTrust(TrustChange {
                    peer: them,
                    allowed: true
                })
            ],
            "a revoke of an unlisted peer proposes nothing, so the allow stands"
        );
    }

    #[test]
    fn a_cancelled_proposal_changes_nothing() {
        let (me, them) = (peer(), peer());
        let mut s = read(&me, std::slice::from_ref(&them));
        s.propose_revoke(&them);
        assert!(s.pending().is_some());
        s.cancel();
        assert_eq!(s.pending(), None);
        let shown = TrustChange {
            peer: them,
            allowed: false,
        };
        assert_eq!(s.confirm(&shown), None, "nothing left to confirm");
    }

    #[test]
    fn a_typed_value_that_is_not_a_trustable_peer_is_not_proposed() {
        let (me, them) = (peer(), peer());
        let mut s = read(&me, std::slice::from_ref(&them));
        for (typed, why) in [
            ("alice".to_owned(), EntryProblem::NotAPeerId),
            (me.as_str().to_owned(), EntryProblem::OwnIdentity),
            (them.as_str().to_owned(), EntryProblem::AlreadyTrusted),
        ] {
            s.entry_changed(typed);
            s.propose_allow();
            assert_eq!(s.pending(), None);
            assert_eq!(s.outcome().0, Some(&TrustOutcome::Entry(why)));
        }
    }

    #[test]
    fn only_a_listed_peer_can_be_proposed_for_removal() {
        let (me, them) = (peer(), peer());
        let mut s = read(&me, &[]);
        s.propose_revoke(&them);
        assert_eq!(s.pending(), None);
    }

    #[test]
    fn a_refused_change_keeps_the_list_and_says_why() {
        let (me, them) = (peer(), peer());
        let mut s = read(&me, &[]);
        s.entry_changed(them.as_str().to_owned());
        s.propose_allow();
        let shown = s.pending().cloned().expect("proposed");
        let Some(Intent::SetTrust(change)) = s.confirm(&shown) else {
            panic!("a change");
        };
        let (_, before) = s.outcome();
        s.set(
            change,
            Err(TrustSetFailure::NotMade(TrustProblem::Unavailable)),
        );
        let (outcome, after) = s.outcome();
        assert_eq!(
            outcome,
            Some(&TrustOutcome::Problem(TrustProblem::Unavailable))
        );
        assert!(after > before, "a new outcome is a new mark");
        assert_eq!(s.list().map(|l| l.allowed.len()), Some(0));
        assert_eq!(s.entry(), them.as_str(), "the field keeps what was typed");
    }

    #[test]
    fn a_confirmation_makes_only_the_change_it_was_shown() {
        let (me, x, y) = (peer(), peer(), peer());
        let mut s = read(&me, &[x.clone(), y.clone()]);
        s.propose_revoke(&x);
        let shown = s.pending().cloned().expect("x shown");
        // A removal of y pressed before the screen showed it, then the
        // confirmation of what the screen asked: x.
        s.propose_revoke(&y);
        assert_eq!(s.confirm(&shown), None, "x is no longer the change waiting");
        assert_eq!(
            s.pending().map(|c| &c.peer),
            Some(&y),
            "y waits, for its own confirmation"
        );
    }

    #[test]
    fn a_failed_change_says_nothing_changed_only_when_nothing_did() {
        let (me, them) = (peer(), peer());
        for (failure, said, reread) in [
            (
                TrustSetFailure::NotMade(TrustProblem::Unavailable),
                "problem",
                false,
            ),
            (
                TrustSetFailure::Unconfirmed(TrustProblem::Unavailable),
                "unconfirmed",
                true,
            ),
            (
                TrustSetFailure::MadeNotReadBack(TrustProblem::Unavailable),
                "changed",
                true,
            ),
        ] {
            let mut s = read(&me, &[]);
            s.entry_changed(them.as_str().to_owned());
            s.propose_allow();
            let shown = s.pending().cloned().expect("proposed");
            let Some(Intent::SetTrust(change)) = s.confirm(&shown) else {
                panic!("a change");
            };
            s.set(change.clone(), Err(failure));
            let got = match s.outcome().0 {
                Some(TrustOutcome::Problem(_)) => "problem",
                Some(TrustOutcome::Unconfirmed(c)) if *c == change => "unconfirmed",
                Some(TrustOutcome::Changed(c)) if *c == change => "changed",
                other => panic!("{other:?}"),
            };
            assert_eq!(got, said, "{failure:?}");
            assert_eq!(
                s.take_reread(),
                reread.then_some(Intent::ReadTrust),
                "{failure:?}: the list read again when it may be stale"
            );
        }
    }

    #[test]
    fn a_failed_reread_never_says_nothing_changed() {
        let (me, them) = (peer(), peer());
        for failure in [
            TrustSetFailure::MadeNotReadBack(TrustProblem::Unavailable),
            TrustSetFailure::Unconfirmed(TrustProblem::Unavailable),
        ] {
            let mut s = read(&me, std::slice::from_ref(&them));
            s.propose_revoke(&them);
            let shown = s.pending().cloned().expect("proposed");
            let Some(Intent::SetTrust(change)) = s.confirm(&shown) else {
                panic!("a change");
            };
            s.set(change, Err(failure));
            assert_eq!(s.take_reread(), Some(Intent::ReadTrust));
            s.read(Err(TrustProblem::Unavailable));
            assert_eq!(
                s.outcome().0,
                Some(&TrustOutcome::NotReadAgain(TrustProblem::Unavailable)),
                "{failure:?}: the list may be stale, and nothing says it was not changed"
            );
        }
    }

    #[test]
    fn an_allow_is_proposed_only_against_a_list_read() {
        let (me, them) = (peer(), peer());
        let mut s = TrustSettings::default();
        s.entry_changed(me.as_str().to_owned());
        s.propose_allow();
        assert_eq!(s.pending(), None, "nothing to check it against yet");
        // A waiting allow the list then makes moot is dropped.
        let mut s = read(&me, &[]);
        s.entry_changed(them.as_str().to_owned());
        s.propose_allow();
        assert!(s.pending().is_some());
        s.read(Ok(TrustList {
            local_peer: Some(me),
            allowed: vec![TrustRow::added_here(them)],
        }));
        assert_eq!(s.pending(), None, "already trusted now");
    }

    #[test]
    fn a_read_back_that_says_otherwise_is_not_reported_as_the_change() {
        let (me, them) = (peer(), peer());
        let mut s = read(&me, std::slice::from_ref(&them));
        s.propose_revoke(&them);
        let shown = s.pending().cloned().expect("proposed");
        let Some(Intent::SetTrust(change)) = s.confirm(&shown) else {
            panic!("a change");
        };
        // Another administrator allowed it again between the set and the
        // read-back.
        s.set(
            change.clone(),
            Ok(TrustList {
                local_peer: Some(me),
                allowed: vec![TrustRow::added_here(them)],
            }),
        );
        assert_eq!(s.outcome().0, Some(&TrustOutcome::Unconfirmed(change)));
        assert_eq!(s.take_reread(), Some(Intent::ReadTrust));
    }

    /// A change refused because another admin connection's later change
    /// of the peer stands was not made: said so, the typed `PeerId` kept,
    /// and the list read again -- once, with no change sent again.
    #[test]
    fn a_superseded_change_is_not_made_and_reads_the_list_again() {
        let (me, them) = (peer(), peer());
        let mut s = read(&me, &[]);
        s.entry_changed(them.as_str().to_owned());
        s.propose_allow();
        let shown = s.pending().cloned().expect("proposed");
        let Some(Intent::SetTrust(change)) = s.confirm(&shown) else {
            panic!("a change");
        };
        s.set(change.clone(), Err(TrustSetFailure::Superseded));
        assert_eq!(s.outcome().0, Some(&TrustOutcome::Superseded(change)));
        assert_eq!(s.entry(), them.as_str(), "not made: the entry is kept");
        assert_eq!(s.take_reread(), Some(Intent::ReadTrust));
        assert_eq!(s.take_reread(), None, "read once");
    }

    /// A superseded change ends a lost change of its peer, which went on
    /// an older connection (add-a-peer §5.3), and a read started before
    /// the refusal does not make the kept list the daemon's word.
    #[test]
    fn a_superseded_change_ends_pending_and_an_earlier_read_confirms_nothing() {
        let me = peer();
        let them = peer();
        let mut s = read(&me, &[]);
        let change = TrustChange {
            peer: them.clone(),
            allowed: true,
        };
        let _ = s.propose_allow_of(&them);
        let _ = s.confirm(&change);
        s.set(
            change.clone(),
            Err(TrustSetFailure::Unconfirmed(TrustProblem::Unavailable)),
        );
        assert!(s.is_pending(&them));

        // A read on its way while the next Trust is sent and refused.
        assert_eq!(s.take_reread(), Some(Intent::ReadTrust));
        let _ = s.propose_allow_of(&them);
        let _ = s.confirm(&change);
        s.set(change, Err(TrustSetFailure::Superseded));
        assert!(!s.is_pending(&them), "the refusal ends it");
        s.read(Ok(TrustList {
            local_peer: Some(me),
            allowed: Vec::new(),
        }));
        assert_eq!(
            s.confirmed_list(),
            None,
            "started before the refusal: not the daemon's word"
        );
        assert_eq!(s.take_reread(), Some(Intent::ReadTrust), "read again");
    }
}
