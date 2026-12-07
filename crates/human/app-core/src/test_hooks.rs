// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! TEST BUILDS ONLY (the `test-hooks` feature): faults a test lays on the
//! facade's windowed reads -- a page or the contacts failing or held, a
//! photo slowed or unreadable -- and on four store reads and writes whose
//! failure the desktop logs by class (the start's listing, the unread
//! listing, the own card rows' read, a share's record), so the desktop's
//! headless tests drive design/2026-10-27-start-window.md section 10's
//! failure paths through the real facade thread and a real store; on a
//! row's read or decline, so the command line's tests drive a store that
//! refuses one after its page was read; and on the own view's read, so a
//! Try again whose page cannot be told is driven
//! (`a_try_again_whose_view_cannot_be_read_moves_the_row_with_the_next_turn`);
//! and on the commit of a Join's stored join, so a Join the session made
//! whose row does not commit is driven
//! (`a_join_whose_row_does_not_commit_is_left_and_told_failed`); and on a
//! Leave's counts and its delete
//! (`counts_that_cannot_be_read_refuse_the_leave`,
//! `a_leave_the_store_refuses_changes_nothing`).
//! It also holds a replacement's cut ([`REPLACE_CUT_VARIABLE`]): the
//! process ends after a named point of the act, so a test reads what the
//! next start finds. And a Leave dialog's race ([`LEAVE_RACE_VARIABLE`],
//! [`SEND_HOLD_FILE_VARIABLE`]): a post committed, or an attempt
//! recorded, once the dialog's counts are read, and the attempts held
//! while a file exists, for design/2026-12-03-channel-join-leave.md
//! acceptance 9d's runs, which no command line can drive while the
//! graphical client holds the store.
//! Nothing that ships builds this module (architect-cto's A1 for j68).

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Condvar, Mutex, OnceLock, PoisonError};
use std::time::Duration;

use interweave_human_store::RowId;

/// What a hooked read does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Fault {
    /// It reads as it would.
    #[default]
    Pass,
    /// It fails as a store that cannot be read does.
    Fail,
    /// It waits until the test sets another fault, or [`HOLD_LIMIT`]
    /// passes, then does what that says.
    Hold,
}

/// The longest a held read waits: a test that never releases one fails on
/// its own assertions rather than hanging the suite.
pub const HOLD_LIMIT: Duration = Duration::from_secs(20);

#[derive(Debug, Default)]
struct Faults {
    pages: Fault,
    contacts: Fault,
    start_listing: Fault,
    unread_listing: Fault,
    cards_read: Fault,
    share_record: Fault,
    own_view: Fault,
    join_commit: Fault,
    leave_counts: Fault,
    leave_delete: Fault,
    photo_delay: Duration,
    unreadable_photos: HashSet<String>,
    refused_rows: HashSet<RowId>,
    leave_race: Option<LeaveRace>,
}

/// The faults one facade's reads consult, shared with the test that sets
/// them.
#[derive(Debug, Default)]
pub struct StoreFaults {
    faults: Mutex<Faults>,
    changed: Condvar,
}

/// Which read a fault is for.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Read {
    Page,
    Contacts,
    StartListing,
    UnreadListing,
    OwnCards,
    ShareRecord,
    OwnView,
    JoinCommit,
    LeaveCounts,
    LeaveDelete,
}

impl StoreFaults {
    /// What page reads do from now.
    pub fn set_pages(&self, fault: Fault) {
        self.set(|f| f.pages = fault);
    }

    /// What reads of every contact do from now, the start's included.
    pub fn set_contacts(&self, fault: Fault) {
        self.set(|f| f.contacts = fault);
    }

    /// What [`FacadeSide::start`](crate::FacadeSide::start) does from now:
    /// `Fail` is a store that cannot be listed.
    pub fn set_start_listing(&self, fault: Fault) {
        self.set(|f| f.start_listing = fault);
    }

    /// What the reads that list unread content again do from now (a
    /// received card's proposal, the summaries after `UnreadInStore`).
    pub fn set_unread_listing(&self, fault: Fault) {
        self.set(|f| f.unread_listing = fault);
    }

    /// What the read of the own card rows pending in the store does from
    /// now, each turn.
    pub fn set_cards_read(&self, fault: Fault) {
        self.set(|f| f.cards_read = fault);
    }

    /// What recording a share (the write once an own card is accepted)
    /// does from now.
    pub fn set_share_record(&self, fault: Fault) {
        self.set(|f| f.share_record = fault);
    }

    /// What the read of the identity's own view (its card and key, as its
    /// page shows them) does from now.
    pub fn set_own_view(&self, fault: Fault) {
        self.set(|f| f.own_view = fault);
    }

    /// What the commit of a Join's stored join, once the session answered
    /// joined, does from now: `Fail` is a store that refuses the write.
    pub fn set_join_commit(&self, fault: Fault) {
        self.set(|f| f.join_commit = fault);
    }

    /// What the read of a Leave dialog's counts does from now: `Fail` is
    /// a store that cannot count them.
    pub fn set_leave_counts(&self, fault: Fault) {
        self.set(|f| f.leave_counts = fault);
    }

    /// What a Leave's delete of the stored join and the pending posts
    /// does from now: `Fail` is a store that refuses the transaction.
    pub fn set_leave_delete(&self, fault: Fault) {
        self.set(|f| f.leave_delete = fault);
    }

    /// How long each photo read takes from now.
    pub fn set_photo_delay(&self, delay: Duration) {
        self.set(|f| f.photo_delay = delay);
    }

    /// `contact_id`'s photo reads as one that cannot be decoded.
    pub fn set_unreadable_photo(&self, contact_id: &str) {
        self.set(|f| {
            f.unreadable_photos.insert(contact_id.to_owned());
        });
    }

    /// The store refuses to read or decline unread `row` from now, as a
    /// store that cannot be written refuses: its unread copy stays.
    pub fn refuse_row(&self, row: RowId) {
        self.set(|f| {
            f.refused_rows.insert(row);
        });
    }

    /// What the next Leave dialog's counts race, once: the first dialog
    /// whose counts are read takes it, and the environment's
    /// ([`LEAVE_RACE_VARIABLE`]) is not read for that one.
    pub fn set_leave_race(&self, race: LeaveRace) {
        self.set(|f| f.leave_race = Some(race));
    }

    /// The race [`Self::set_leave_race`] laid, taken: none after.
    pub(crate) fn take_leave_race(&self) -> Option<LeaveRace> {
        self.faults
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .leave_race
            .take()
    }

    /// Whether a read or a decline of `row` is refused.
    pub(crate) fn refuses(&self, row: RowId) -> bool {
        self.faults
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .refused_rows
            .contains(&row)
    }

    fn set(&self, change: impl FnOnce(&mut Faults)) {
        change(&mut self.faults.lock().unwrap_or_else(PoisonError::into_inner));
        self.changed.notify_all();
    }

    /// Whether `read` may go on: false when it is to fail. A held read
    /// waits here for the test, at most [`HOLD_LIMIT`].
    pub(crate) fn admits(&self, read: Read) -> bool {
        let fault = |f: &Faults| match read {
            Read::Page => f.pages,
            Read::Contacts => f.contacts,
            Read::StartListing => f.start_listing,
            Read::UnreadListing => f.unread_listing,
            Read::OwnCards => f.cards_read,
            Read::ShareRecord => f.share_record,
            Read::OwnView => f.own_view,
            Read::JoinCommit => f.join_commit,
            Read::LeaveCounts => f.leave_counts,
            Read::LeaveDelete => f.leave_delete,
        };
        let guard = self.faults.lock().unwrap_or_else(PoisonError::into_inner);
        let (guard, _) = self
            .changed
            .wait_timeout_while(guard, HOLD_LIMIT, |f| fault(f) == Fault::Hold)
            .unwrap_or_else(PoisonError::into_inner);
        fault(&guard) != Fault::Fail
    }

    /// How long a photo read takes, and whether `contact_id`'s reads as
    /// unreadable.
    pub(crate) fn photo(&self, contact_id: &str) -> (Duration, bool) {
        let f = self.faults.lock().unwrap_or_else(PoisonError::into_inner);
        (f.photo_delay, f.unreadable_photos.contains(contact_id))
    }
}

/// The variable naming the point of a replacement after which the process
/// ends, as a kill there would end it (`design/2026-10-24-identity-key.md`
/// §9 item 24): a [`crate::ReplacePoint`] as `{:?}` writes it, such as
/// `Recorded` or `TrustPeer(2)`. Unset, or naming no point passed,
/// nothing ends.
pub const REPLACE_CUT_VARIABLE: &str = "INTERWEAVE_REPLACE_CUT_AFTER";

/// The exit status a replacement's cut ends the process with: the store's
/// crash points' own.
pub const REPLACE_CUT_STATUS: i32 = 86;

/// End the process here when [`REPLACE_CUT_VARIABLE`] names `point`, with
/// no destructor run and nothing more written
/// (`a_cut_after_each_point_leaves_what_the_next_start_reads`).
pub(crate) fn replace_reached(point: crate::ReplacePoint) {
    if std::env::var(REPLACE_CUT_VARIABLE).is_ok_and(|at| at == format!("{point:?}")) {
        std::process::exit(REPLACE_CUT_STATUS);
    }
}

/// The variable naming what races a Leave dialog
/// (design/2026-12-03-channel-join-leave.md acceptance 9d): one of
/// [`LeaveRace`]'s values as [`LeaveRace::parse`] reads them, `post`,
/// `attempt` or `post-held`. It acts once in the process, right after the
/// first Leave dialog's counts are read under any identity, so the dialog
/// shows the counts from before it. Unset, or naming no value, nothing
/// races (`a_leave_race_is_read_from_its_three_values_alone`).
pub const LEAVE_RACE_VARIABLE: &str = "INTERWEAVE_TEST_LEAVE_RACE";

/// The variable naming a file whose existence holds every attempt of a
/// pending post: while a file exists at that path, the facade's turns
/// attempt none -- neither a first attempt nor a retry -- and do all
/// else they do; an attempt already on the wire still lands. A test
/// makes and removes the file at the moments it chooses. Unset or empty,
/// nothing is held. Read once, when the identity's facade is built.
pub const SEND_HOLD_FILE_VARIABLE: &str = "INTERWEAVE_TEST_SEND_HOLD_FILE";

/// What races a Leave dialog, acting once its counts are read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeaveRace {
    /// `post`: one pending post of the dialog's identity to the channel
    /// is committed, as a Send commits one, and held by the facade as
    /// any sent post is: attempted and cancelled like the others, and
    /// shown by the next turn.
    Post,
    /// `attempt`: an attempt is recorded in the store on the oldest
    /// pending post of the identity to the channel that holds none, as an
    /// attempt's first step records it; with none such, nothing.
    Attempt,
    /// `post-held`: as `Post`, committed at the first moment the attempts
    /// are held ([`SEND_HOLD_FILE_VARIABLE`]) after the counts are read:
    /// then, if the file exists already, else at the first turn that
    /// finds it. So the counted post may be attempted and sent while the
    /// dialog is open, and only then the hold and the post begin, the
    /// post never attempted while the hold lasts
    /// (`a_held_race_posts_once_the_hold_begins_and_never_attempts_it`).
    /// Without a hold file named, nothing is committed
    /// (`a_held_race_with_no_hold_file_named_posts_nothing`).
    PostHeld,
}

impl LeaveRace {
    /// The race `value` names: `post`, `attempt` or `post-held`, exactly.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "post" => Some(Self::Post),
            "attempt" => Some(Self::Attempt),
            "post-held" => Some(Self::PostHeld),
            _ => None,
        }
    }
}

/// The race [`LEAVE_RACE_VARIABLE`] names, handed out once in the
/// process: the first dialog whose counts are read takes it, and every
/// later one, under any identity, finds none.
pub(crate) fn take_env_leave_race() -> Option<LeaveRace> {
    static RACE: OnceLock<Mutex<Option<LeaveRace>>> = OnceLock::new();
    RACE.get_or_init(|| {
        Mutex::new(
            std::env::var(LEAVE_RACE_VARIABLE)
                .ok()
                .as_deref()
                .and_then(LeaveRace::parse),
        )
    })
    .lock()
    .unwrap_or_else(PoisonError::into_inner)
    .take()
}

/// The hold file [`SEND_HOLD_FILE_VARIABLE`] names, if any.
pub(crate) fn env_send_hold_file() -> Option<PathBuf> {
    std::env::var_os(SEND_HOLD_FILE_VARIABLE)
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
}

#[cfg(test)]
mod tests {
    use super::LeaveRace;

    /// The race's variable is read from its three values exactly, and
    /// anything else races nothing. Mutation: `post-held` read as `post`
    /// -- the third fails.
    #[test]
    fn a_leave_race_is_read_from_its_three_values_alone() {
        assert_eq!(LeaveRace::parse("post"), Some(LeaveRace::Post));
        assert_eq!(LeaveRace::parse("attempt"), Some(LeaveRace::Attempt));
        assert_eq!(LeaveRace::parse("post-held"), Some(LeaveRace::PostHeld));
        for none in ["", "Post", "posts", " post", "post-held ", "held"] {
            assert_eq!(LeaveRace::parse(none), None, "{none:?}");
        }
    }
}
