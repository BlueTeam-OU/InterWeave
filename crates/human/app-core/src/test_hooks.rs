// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! TEST/DEBUG BUILDS ONLY (`check_shipped_test_hooks.sh`) (the
//! `test-hooks` feature): faults a test lays on the facade's windowed reads --
//! a page or the contacts failing or held, a photo slowed or unreadable -- and
//! on four store reads and writes whose failure the desktop logs by class (the
//! start's listing, the unread listing, the own card rows' read, a share's
//! record), so the desktop's headless tests drive
//! design/2026-10-27-start-window.md section 10's failure paths through the
//! real facade thread and a real store; on a row's read or decline, so the
//! command line's tests drive a store that refuses one after its page was read;
//! and on the own view's read, so a Try again whose page cannot be told is
//! driven
//! (`a_try_again_whose_view_cannot_be_read_moves_the_row_with_the_next_turn`);
//! and on the commit of a Join's stored join, so a Join the session made whose
//! row does not commit is driven
//! (`a_join_whose_row_does_not_commit_is_left_and_told_failed`); and on a
//! Leave's counts and its delete
//! (`counts_that_cannot_be_read_refuse_the_leave`,
//! `a_leave_the_store_refuses_changes_nothing`). It also holds a replacement's
//! cut ([`REPLACE_CUT_VARIABLE`]): the process ends after a named point of the
//! act, so a test reads what the next start finds. And a Leave dialog's race
//! ([`LEAVE_RACE_VARIABLE`], [`SEND_HOLD_FILE_VARIABLE`]): a post committed, or
//! an attempt recorded, once the dialog's counts are read, and the attempts
//! held while a file exists, for design/2026-12-03-channel-join-leave.md
//! acceptance 9d's runs, which no command line can drive while the graphical
//! client holds the store. A client that cannot set the environment -- the
//! debug APK, an app process forked from zygote -- arms the same races and
//! names the same file through [`arm_leave_race`], [`arm_move_race`] and
//! [`name_send_hold_file`]. And the own card editor's waits
//! ([`OWN_PHOTO_HOLD_FILE_VARIABLE`], [`OWN_SAVE_HOLD_FILE_VARIABLE`]): a
//! photo's preparation held and released usable or not, and a Save held
//! from starting its write, for design/2026-10-21-contact-cards.md
//! acceptance 28's desktop runs; and the share sheet's
//! ([`SHARE_START_HOLD_FILE_VARIABLE`], [`SHARE_HOLD_FILE_VARIABLE`],
//! [`PAYLOAD_LIMIT_FILE_VARIABLE`]): a Share held from starting, a started
//! one held and released as made or as sending nothing, and the payload
//! limit lowered under an open sheet, for its acceptance 31. And the
//! address list's changes ([`PEERS_ANSWER_HOLD_FILE_VARIABLE`]): an add's or
//! a remove's answer held while a file exists, for
//! design/2026-10-22-add-a-peer.md section 8's windows of a change awaiting
//! its answer. Nothing that
//! ships builds this module
//! (architect-cto's A1 for j68).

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
    move_race: Option<MoveRace>,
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

    /// What races the next Move dialog, once: the first moment of its
    /// kind takes it, and the environment's ([`MOVE_RACE_VARIABLE`]) is not
    /// read for that one.
    pub fn set_move_race(&self, race: MoveRace) {
        self.set(|f| f.move_race = Some(race));
    }

    /// The race [`Self::set_move_race`] laid, taken at a moment of its
    /// kind: none after.
    pub(crate) fn take_move_race(&self, moment: &MoveMoment) -> Option<MoveRace> {
        self.faults
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .move_race
            .take_if(|race| race.acts_at(moment))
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
/// nothing is held. Read once, when the identity's facade is built;
/// a file [`name_send_hold_file`] named is used in its place.
pub const SEND_HOLD_FILE_VARIABLE: &str = "INTERWEAVE_TEST_SEND_HOLD_FILE";

/// The variable naming a file whose existence holds the answer of the
/// address list's changes (`Command::AddAddresses`,
/// `Command::RemoveAddress`), for design/2026-10-22-add-a-peer.md section 8
/// items 1 and 10: the write is sent and reaches the daemon as always, and
/// once its act has an answer, while a file exists at that path the answer
/// and the command's `Done` are not handed over -- the window keeps the
/// change awaiting its answer -- and the turns do all else they do. Removed
/// the file, or [`PEERS_ANSWER_HOLD_LIMIT`] passed since the answer came, the
/// next turn hands both over as without the hook. The answer is held after
/// the act ended, not before it sends: an act queued or polled late meets
/// `ADD_WAIT_MS` and is answered not sent, a different state. A held change
/// is the front of the queue, so the acts behind it wait as behind any
/// running act (one change at a time, as in the real client), and one
/// still waiting `ADD_WAIT_MS` after it was asked is answered not sent. Reads are never
/// held. Unset or empty, nothing is held. Read once, when the identity's
/// facade is built; a test of the facade side lays one with
/// `FacadeSide::hold_peers_answers_while`; a read is never held
/// (`tests/silent_settings.rs`,
/// `a_read_is_answered_at_once_with_the_hold_file_there`).
pub const PEERS_ANSWER_HOLD_FILE_VARIABLE: &str = "INTERWEAVE_TEST_PEERS_ANSWER_HOLD_FILE";

/// The longest a held answer waits, from when it came: longer than a
/// test's window checks, bounded so a test that forgets the file does not
/// wedge the client for good
/// (`a_held_answer_is_released_past_the_limit_with_the_file_still_there`
/// in `tests/silent_settings.rs`).
pub const PEERS_ANSWER_HOLD_LIMIT: Duration = Duration::from_secs(120);

/// The variable naming a file whose existence holds the ANSWER of an
/// identity change from the window, for contact-cards design section 5.2
/// "While a change runs" and section 9 item 1's held-Undo row: the change
/// (Make default, Turn off and Turn on, `IdentityAct::SetEnabled`) is sent
/// and answered by the daemon as always, and once its ending is known,
/// while a file exists at that path its told (`IdentityTold::DefaultEnded`,
/// `IdentityTold::EnabledEnded`) is not handed over -- the window keeps the
/// change running, so a snackbar's Undo reached meanwhile reads
/// `IdentityUndoWaiting`. Removed the file, or
/// [`IDENTITY_CHANGE_HOLD_LIMIT`] passed since the ending came, the next
/// turn hands the tolds over, in the order the endings came.
///
/// What the roster itself does while a told is parked: it has seen the
/// answer and acts on it as without the hook (the default or the
/// identity's `on` is the new one, the end is a list moment, the facts of
/// a Turn are told as always); only the ending's told, which the window
/// reads as "the change is over", is kept back. The hook makes the roster
/// refuse and queue nothing it did not before: a change asked while one is
/// parked meets the roster's own rules as without the hook, and its own
/// ending, if known, is parked behind the first. Nothing else is held:
/// reads, Remove, Replace, Leave and the adds are told at once. Unset or
/// empty, nothing is held. Read once, when the roster is built; a test lays
/// one with `Roster::hold_identity_changes_while`
/// (`tests/identity_change_hold.rs`).
pub const IDENTITY_CHANGE_HOLD_FILE_VARIABLE: &str = "INTERWEAVE_TEST_IDENTITY_CHANGE_HOLD_FILE";

/// The longest a parked ending waits, from when it came: bounded so a test
/// that forgets the file does not keep the window's change running for good
/// (`a_parked_ending_is_told_past_the_limit_with_the_file_still_there` in
/// `tests/identity_change_hold.rs`).
pub const IDENTITY_CHANGE_HOLD_LIMIT: Duration = Duration::from_secs(120);

/// The variable naming a file that holds the own card's photo
/// preparations, for contact-cards design acceptance 28 (b) to (d2): a
/// preparation that ends while a file exists at that path holds its
/// answer -- the circle shows progress and a Save waits for it -- until
/// the file holds `usable` (the answer as prepared), `unusable` (answered
/// as a picture that cannot be used, whatever was prepared), or is
/// removed (as prepared), or [`OWN_PHOTO_HOLD_LIMIT`] passes (as
/// prepared). Anything else in it holds on. Unset or empty, nothing is
/// held. Read once, when the identity's facade is built; a test of the
/// facade side lays one with `FacadeSide::hold_own_photos_while`
/// (`a_held_photo_is_released_as_the_file_says`).
pub const OWN_PHOTO_HOLD_FILE_VARIABLE: &str = "INTERWEAVE_TEST_OWN_PHOTO_HOLD_FILE";

/// The longest a held preparation waits: past the 30 s a Save waits for
/// its photo ([`crate::OWN_PHOTO_WAIT_MS`]), so acceptance 28 (d2) can
/// hold one beyond it.
pub const OWN_PHOTO_HOLD_LIMIT: Duration = Duration::from_secs(120);

/// The variable naming a file that holds the own card's Saves from
/// starting their write, for contact-cards design acceptance 28 (d3):
/// while a file exists at that path, a Save whose photo is ready stays in
/// the facade's queue, unwritten, and the turns still judge its 5 s bound
/// ([`crate::CHANGE_QUEUE_WAIT_MS`]), so it is dropped at the first turn
/// at or past it; removed, the Saves still queued are written. Unset or
/// empty, nothing is held. Read once, when the identity's facade is
/// built; a test of the facade side lays one with
/// `FacadeSide::hold_own_saves_while`
/// (`a_held_save_is_dropped_at_its_bound_and_never_written`).
pub const OWN_SAVE_HOLD_FILE_VARIABLE: &str = "INTERWEAVE_TEST_OWN_SAVE_HOLD_FILE";

/// The variable naming a file that holds the share sheet's Shares from
/// starting, for contact-cards design acceptance 31 (f): while a file
/// exists at that path, a Share stays in the facade's queue, nothing
/// written, and the turns still judge its 5 s bound
/// ([`crate::CHANGE_QUEUE_WAIT_MS`]), so it is dropped at the first turn
/// at or past it and ends as a Share that sent nothing; removed, the
/// Shares still queued start. Unset or empty, nothing is held. Read once,
/// when the identity's facade is built; a test of the facade side lays
/// one with `FacadeSide::hold_share_starts_while`
/// (`a_share_held_from_starting_is_dropped_at_its_bound_and_never_written`).
pub const SHARE_START_HOLD_FILE_VARIABLE: &str = "INTERWEAVE_TEST_SHARE_START_HOLD_FILE";

/// The variable naming a file that holds a started Share's work, for
/// contact-cards design acceptance 31 (b) and (c): a Share that starts
/// while a file exists at that path writes nothing until the file holds
/// `made` or is removed (its work runs, and makes its row as it would),
/// or holds `nothing` (it ends as a Share that sent nothing, nothing
/// written), or [`SHARE_HOLD_LIMIT_MS`] passes from its start (its work
/// runs). Anything else in it holds on. Its bound no longer applies once
/// it started. Unset or empty, nothing is held. Read once, when the
/// identity's facade is built; a test of the facade side lays one with
/// `FacadeSide::hold_shares_while`
/// (`a_held_share_ends_as_its_file_says_and_writes_nothing_while_held`).
pub const SHARE_HOLD_FILE_VARIABLE: &str = "INTERWEAVE_TEST_SHARE_HOLD_FILE";

/// The longest a started Share is held: a test that never releases one
/// fails on its own assertions rather than holding the sheet forever.
pub const SHARE_HOLD_LIMIT_MS: u64 = 120_000;

/// The variable naming a file that lowers the profile's effective payload
/// limit, for contact-cards design acceptance 31 (d): read at every turn
/// of the facade and at every command it executes, so a Share taken up
/// before the next turn is measured under it too, a file holding a whole
/// number of bytes makes that the
/// limit the client sends and measures under, where it is lower than the
/// configured one; no file, or one holding anything else, lifts it. The
/// card's fit is not measured again for it, so an open sheet keeps the
/// form it shows until a Share measures it. Unset or empty, nothing is
/// lowered. Read once, when the identity's facade is built; a test of
/// the facade side lays one with `FacadeSide::limit_payload_from`
/// (tests/cards.rs `a_share_that_sends_nothing_is_told_its_fit_before_its_failure`,
/// `a_share_executed_before_a_turn_is_measured_under_the_limit_written_since`).
pub const PAYLOAD_LIMIT_FILE_VARIABLE: &str = "INTERWEAVE_TEST_PAYLOAD_LIMIT_FILE";

/// The Shares' start hold file, from [`SHARE_START_HOLD_FILE_VARIABLE`].
pub(crate) fn env_share_start_hold_file() -> Option<PathBuf> {
    env_file(SHARE_START_HOLD_FILE_VARIABLE)
}

/// A started Share's hold file, from [`SHARE_HOLD_FILE_VARIABLE`].
pub(crate) fn env_share_hold_file() -> Option<PathBuf> {
    env_file(SHARE_HOLD_FILE_VARIABLE)
}

/// The payload limit's file, from [`PAYLOAD_LIMIT_FILE_VARIABLE`].
pub(crate) fn env_payload_limit_file() -> Option<PathBuf> {
    env_file(PAYLOAD_LIMIT_FILE_VARIABLE)
}

/// What the hold `file` ([`SHARE_HOLD_FILE_VARIABLE`]) says of a Share
/// started `held_ms` ago: run with no file named or none there, with
/// `made` in it, or past [`SHARE_HOLD_LIMIT_MS`]; end having sent
/// nothing with `nothing` in it; else wait.
pub(crate) fn share_released(
    file: Option<&std::path::Path>,
    held_ms: u64,
) -> crate::facade::ShareWork {
    use crate::facade::ShareWork;
    let Some(file) = file else {
        return ShareWork::Run;
    };
    if held_ms >= SHARE_HOLD_LIMIT_MS {
        return ShareWork::Run;
    }
    match std::fs::read_to_string(file) {
        Err(_) => ShareWork::Run,
        Ok(said) => match said.trim() {
            "made" => ShareWork::Run,
            "nothing" => ShareWork::Nothing,
            _ => ShareWork::Held,
        },
    }
}

/// The payload limit the file `file` ([`PAYLOAD_LIMIT_FILE_VARIABLE`])
/// names: its whole number of bytes, else none.
pub(crate) fn payload_limit(file: Option<&std::path::Path>) -> Option<usize> {
    std::fs::read_to_string(file?).ok()?.trim().parse().ok()
}

/// The file `variable` names, if set and not empty.
fn env_file(variable: &str) -> Option<PathBuf> {
    std::env::var_os(variable)
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
}

/// The address changes' hold file, from [`PEERS_ANSWER_HOLD_FILE_VARIABLE`].
pub(crate) fn env_peers_answer_hold_file() -> Option<PathBuf> {
    env_file(PEERS_ANSWER_HOLD_FILE_VARIABLE)
}

/// Whether an address change's answer that came `waited_ms` ago is still
/// held under `file`: a file named and there, and [`PEERS_ANSWER_HOLD_LIMIT`]
/// not yet passed. `waited_ms` is the caller's clock, not the wall's.
pub(crate) fn peers_answer_held(file: Option<&std::path::Path>, waited_ms: u64) -> bool {
    file.is_some_and(std::path::Path::exists)
        && u128::from(waited_ms) < PEERS_ANSWER_HOLD_LIMIT.as_millis()
}

/// The identity changes' hold file, from [`IDENTITY_CHANGE_HOLD_FILE_VARIABLE`].
pub(crate) fn env_identity_change_hold_file() -> Option<PathBuf> {
    env_file(IDENTITY_CHANGE_HOLD_FILE_VARIABLE)
}

/// Whether an identity change's ending that came `waited_ms` ago is still
/// held under `file`: a file named and there, and
/// [`IDENTITY_CHANGE_HOLD_LIMIT`] not yet passed. `waited_ms` is the
/// caller's clock, not the wall's.
pub(crate) fn identity_change_held(file: Option<&std::path::Path>, waited_ms: u64) -> bool {
    file.is_some_and(std::path::Path::exists)
        && u128::from(waited_ms) < IDENTITY_CHANGE_HOLD_LIMIT.as_millis()
}

/// The own photo's hold file, from [`OWN_PHOTO_HOLD_FILE_VARIABLE`].
pub(crate) fn env_own_photo_hold_file() -> Option<PathBuf> {
    env_file(OWN_PHOTO_HOLD_FILE_VARIABLE)
}

/// The own card's Save hold file, from [`OWN_SAVE_HOLD_FILE_VARIABLE`].
pub(crate) fn env_own_save_hold_file() -> Option<PathBuf> {
    env_file(OWN_SAVE_HOLD_FILE_VARIABLE)
}

/// What a preparation that came to `prepared` answers under the hold
/// `file` ([`OWN_PHOTO_HOLD_FILE_VARIABLE`]): at once with no file named
/// or none there; else once the file says how, or goes, or the limit
/// passes. Called on the preparation's own thread, so the wait holds no
/// facade turn.
pub(crate) fn own_photo_released(
    file: Option<&std::path::Path>,
    prepared: Option<Vec<u8>>,
) -> Option<Vec<u8>> {
    let Some(file) = file else {
        return prepared;
    };
    let until = std::time::Instant::now() + OWN_PHOTO_HOLD_LIMIT;
    while std::time::Instant::now() < until {
        match std::fs::read_to_string(file) {
            Err(_) => return prepared,
            Ok(said) => match said.trim() {
                "usable" => return prepared,
                "unusable" => return None,
                _ => std::thread::sleep(Duration::from_millis(20)),
            },
        }
    }
    prepared
}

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

/// The process's Leave race: what [`LEAVE_RACE_VARIABLE`] names, read
/// at the first use, until [`arm_leave_race`] replaces it.
fn leave_race_slot() -> &'static Mutex<Option<LeaveRace>> {
    static RACE: OnceLock<Mutex<Option<LeaveRace>>> = OnceLock::new();
    RACE.get_or_init(|| {
        Mutex::new(
            std::env::var(LEAVE_RACE_VARIABLE)
                .ok()
                .as_deref()
                .and_then(LeaveRace::parse),
        )
    })
}

/// The race [`LEAVE_RACE_VARIABLE`] names, or the one [`arm_leave_race`]
/// laid, handed out once: the first dialog whose counts are read takes
/// it, and every later one, under any identity, finds none until another
/// is armed.
pub(crate) fn take_env_leave_race() -> Option<LeaveRace> {
    leave_race_slot()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take()
}

/// Arm `race` for the next Leave dialog in the process, in place of
/// whatever waits -- the environment's, or one armed before -- for a
/// client that cannot set [`LEAVE_RACE_VARIABLE`] (the debug APK, which
/// arms it from adb). Taken once, as the environment's is
/// (`tests/leave_race_armed.rs`).
pub fn arm_leave_race(race: LeaveRace) {
    *leave_race_slot()
        .lock()
        .unwrap_or_else(PoisonError::into_inner) = Some(race);
}

/// The variable naming what changes a contact or a route while Move's
/// picker or its confirmation shows (design/2026-11-04-identities.md
/// section 11, F33, and acceptance 18): one of [`MoveRace`]'s six values
/// as [`MoveRace::parse`] reads them. It acts once in the process, at the
/// first moment of its kind -- a picker's opening for
/// `delete-only-target` and `route-to-listed`, a confirmation's showing
/// for the other four -- through the store's own calls, as the command
/// line's `contacts` would. Unset, or naming no value, nothing races
/// (`a_move_race_is_read_from_its_six_values_alone`).
pub const MOVE_RACE_VARIABLE: &str = "INTERWEAVE_TEST_MOVE_RACE";

/// What changes a contact or a route while Move's dialog shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveRace {
    /// `delete-only-target`: as the picker opens, the one contact it lists
    /// is deleted; with any other number listed, nothing.
    DeleteOnlyTarget,
    /// `route-to-listed`: as the picker opens, a contact it left out,
    /// holding another route of the route's `PeerId`, has that route moved
    /// under the first contact it lists; with no such contact, nothing.
    RouteToListed,
    /// `delete-chosen`: as the confirmation shows, the chosen contact is
    /// deleted.
    DeleteChosen,
    /// `remove-route`: as the confirmation shows, the route is removed
    /// from its contact; on a contact's only route, which no Remove
    /// takes, nothing.
    RemoveRoute,
    /// `remove-other-route`: as a confirmation without `MoveRouteLast`
    /// shows, the contact's other route is removed; with `MoveRouteLast`,
    /// nothing.
    RemoveOtherRoute,
    /// `move-other-route-in`: as a confirmation with `MoveRouteLast`
    /// shows, a route of a contact other than the chosen one, on another
    /// `PeerId`, is moved under the route's contact; without
    /// `MoveRouteLast`, or with no such route, nothing.
    MoveOtherRouteIn,
}

impl MoveRace {
    /// The race `value` names, exactly one of its six values
    /// (`a_move_race_is_read_from_its_six_values_alone`).
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "delete-only-target" => Some(Self::DeleteOnlyTarget),
            "route-to-listed" => Some(Self::RouteToListed),
            "delete-chosen" => Some(Self::DeleteChosen),
            "remove-route" => Some(Self::RemoveRoute),
            "remove-other-route" => Some(Self::RemoveOtherRoute),
            "move-other-route-in" => Some(Self::MoveOtherRouteIn),
            _ => None,
        }
    }

    /// Its value, as the variable names it.
    #[must_use]
    pub const fn value(self) -> &'static str {
        match self {
            Self::DeleteOnlyTarget => "delete-only-target",
            Self::RouteToListed => "route-to-listed",
            Self::DeleteChosen => "delete-chosen",
            Self::RemoveRoute => "remove-route",
            Self::RemoveOtherRoute => "remove-other-route",
            Self::MoveOtherRouteIn => "move-other-route-in",
        }
    }

    /// Whether it acts as the picker opens, rather than as the
    /// confirmation shows.
    #[must_use]
    pub const fn at_picker(self) -> bool {
        matches!(self, Self::DeleteOnlyTarget | Self::RouteToListed)
    }

    /// Whether it acts at `moment`'s kind.
    #[must_use]
    pub const fn acts_at(self, moment: &MoveMoment) -> bool {
        self.at_picker() == matches!(moment, MoveMoment::PickerOpened { .. })
    }
}

/// A moment of Move's dialog, as the window saw it: what a race acts at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MoveMoment {
    /// The picker opened, listing `listed`.
    PickerOpened {
        /// The contact the route is under.
        source: String,
        /// The route's `PeerId`.
        peer: interweave_transport_api::TransportIdentity,
        /// The route's `EndpointId`.
        endpoint: interweave_transport_api::EndpointId,
        /// The contacts it lists, by id, in order.
        listed: Vec<String>,
    },
    /// The confirmation showed, on `chosen`.
    ConfirmationShown {
        /// The contact the route is under.
        source: String,
        /// The route's `PeerId`.
        peer: interweave_transport_api::TransportIdentity,
        /// The route's `EndpointId`.
        endpoint: interweave_transport_api::EndpointId,
        /// The chosen contact's id.
        chosen: String,
        /// Whether it said `MoveRouteLast`.
        last: bool,
    },
}

impl MoveMoment {
    /// The moment `dialog` stands at: its picker, or its confirmation.
    #[must_use]
    pub fn of(dialog: &interweave_human_ui_model::MoveDialog) -> Self {
        let (source, peer, endpoint) = (
            dialog.source.clone(),
            dialog.peer.clone(),
            dialog.endpoint.clone(),
        );
        match &dialog.confirmation {
            None => Self::PickerOpened {
                source,
                peer,
                endpoint,
                listed: dialog
                    .rows
                    .iter()
                    .map(|r| r.contact.contact_id.clone())
                    .collect(),
            },
            Some(c) => Self::ConfirmationShown {
                source,
                peer,
                endpoint,
                chosen: dialog
                    .rows
                    .get(c.target)
                    .map(|r| r.contact.contact_id.clone())
                    .unwrap_or_default(),
                last: c.last.is_some(),
            },
        }
    }

    /// Which dialog and which of its two stages: a window sends a moment
    /// once per key.
    #[must_use]
    pub fn key(dialog: &interweave_human_ui_model::MoveDialog) -> (u64, bool) {
        (dialog.id, dialog.confirmation.is_some())
    }
}

/// The process's Move race: what [`MOVE_RACE_VARIABLE`] names, read at
/// the first use, until [`arm_move_race`] replaces it.
fn move_race_slot() -> &'static Mutex<Option<MoveRace>> {
    static RACE: OnceLock<Mutex<Option<MoveRace>>> = OnceLock::new();
    RACE.get_or_init(|| {
        Mutex::new(
            std::env::var(MOVE_RACE_VARIABLE)
                .ok()
                .as_deref()
                .and_then(MoveRace::parse),
        )
    })
}

/// The race [`MOVE_RACE_VARIABLE`] names, or the one [`arm_move_race`]
/// laid, handed out once, at the first moment of its kind: every later
/// moment, under any identity, finds none until another is armed
/// (`tests/move_race_env.rs`, `tests/move_race_armed.rs`).
pub(crate) fn take_env_move_race(moment: &MoveMoment) -> Option<MoveRace> {
    move_race_slot()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take_if(|race| race.acts_at(moment))
}

/// Arm `race` for the next moment of its kind of a Move dialog in the
/// process, in place of whatever waits -- the environment's, or one armed
/// before -- for a client that cannot set [`MOVE_RACE_VARIABLE`] (the
/// debug APK, which arms it from adb). Taken once, as the environment's
/// is (`tests/move_race_armed.rs`).
pub fn arm_move_race(race: MoveRace) {
    *move_race_slot()
        .lock()
        .unwrap_or_else(PoisonError::into_inner) = Some(race);
}

/// The hold file [`name_send_hold_file`] named.
static NAMED_SEND_HOLD_FILE: Mutex<Option<PathBuf>> = Mutex::new(None);

/// Name `file` as the hold file of every facade side built from now on in
/// the process, in place of what [`SEND_HOLD_FILE_VARIABLE`] names: for a
/// client that cannot set the variable (the debug APK, whose adb hook
/// makes and removes the file). `None` gives the environment's back. A
/// side built before keeps the file it was built with
/// (`tests/leave_race_armed.rs`).
pub fn name_send_hold_file(file: Option<PathBuf>) {
    *NAMED_SEND_HOLD_FILE
        .lock()
        .unwrap_or_else(PoisonError::into_inner) = file;
}

/// The hold file [`name_send_hold_file`] named, else the one
/// [`SEND_HOLD_FILE_VARIABLE`] names, if any.
pub(crate) fn env_send_hold_file() -> Option<PathBuf> {
    NAMED_SEND_HOLD_FILE
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
        .or_else(|| {
            std::env::var_os(SEND_HOLD_FILE_VARIABLE)
                .filter(|path| !path.is_empty())
                .map(PathBuf::from)
        })
}

#[cfg(test)]
mod tests {
    use super::LeaveRace;

    /// The own photo's hold answers at once with no file named or none
    /// there, holds while the file holds anything else, and answers as
    /// the file then says: `usable` as prepared, `unusable` as nothing,
    /// the file removed as prepared. Mutations: `unusable` answered as
    /// prepared; an empty file answering at once.
    #[test]
    fn a_held_photo_is_released_as_the_file_says() {
        use super::own_photo_released;
        use std::time::{Duration, Instant};
        let bytes = || Some(vec![1_u8, 2, 3]);
        assert_eq!(own_photo_released(None, bytes()), bytes(), "no file named");
        let dir = tempfile::tempdir().expect("dir");
        let file = dir.path().join("hold");
        assert_eq!(
            own_photo_released(Some(&file), bytes()),
            bytes(),
            "no file there"
        );
        for (said, answer) in [
            (Some("usable"), bytes()),
            (Some("unusable\n"), None),
            (None, bytes()),
        ] {
            std::fs::write(&file, "").expect("held");
            let releaser = {
                let file = file.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis(200));
                    match said {
                        Some(said) => std::fs::write(&file, said).expect("said"),
                        None => std::fs::remove_file(&file).expect("removed"),
                    }
                })
            };
            let started = Instant::now();
            assert_eq!(own_photo_released(Some(&file), bytes()), answer, "{said:?}");
            assert!(
                started.elapsed() >= Duration::from_millis(200),
                "held until the file said: {said:?}"
            );
            releaser.join().expect("released");
            let _ = std::fs::remove_file(&file);
        }
    }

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

    /// Move's race is read from its six values exactly, each the race
    /// that names it back, and anything else races nothing. Mutation:
    /// `remove-other-route` read as `remove-route`.
    #[test]
    fn a_move_race_is_read_from_its_six_values_alone() {
        use super::MoveRace;
        let all = [
            MoveRace::DeleteOnlyTarget,
            MoveRace::RouteToListed,
            MoveRace::DeleteChosen,
            MoveRace::RemoveRoute,
            MoveRace::RemoveOtherRoute,
            MoveRace::MoveOtherRouteIn,
        ];
        let values = [
            "delete-only-target",
            "route-to-listed",
            "delete-chosen",
            "remove-route",
            "remove-other-route",
            "move-other-route-in",
        ];
        for (race, value) in all.into_iter().zip(values) {
            assert_eq!(MoveRace::parse(value), Some(race), "{value}");
            assert_eq!(race.value(), value);
        }
        for none in [
            "",
            "delete",
            "remove-routes",
            " delete-chosen",
            "Delete-chosen",
        ] {
            assert_eq!(MoveRace::parse(none), None, "{none:?}");
        }
    }
}
