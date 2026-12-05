// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! What the platform is asked to tell a person while no window of the
//! app has their focus: that messages arrived, how many for each
//! identity, and never what they say (human-client-android.md,
//! "Notifications": a message is committed unread first, then a local
//! notification MAY be posted; identities §9 for several identities).
//!
//! A count per identity, not a list: a notice carries no content, no
//! sender and no conversation, so no message, sender or conversation
//! lives on in it -- a notification must not become a shadow archive. A
//! count stays until identities §9 clears it. Previews, which a person may
//! opt into, are a later step.

use std::sync::{Condvar, Mutex, PoisonError};
use std::time::Duration;

use interweave_human_ui_model::{IDENTITY_CAP, IdentityKey, NotificationOpened};

/// The identities with a count, as the platform reads them: the identity's
/// key as the hub holds it, and the messages no window has read.
pub type Counts = Vec<(String, u32)>;

#[derive(Debug, Default)]
struct State {
    /// In the order of the first arrival; never more than
    /// [`IDENTITY_CAP`] entries, the most identities a roster holds
    /// (`counts_are_bounded_by_the_identity_cap`).
    counts: Counts,
    /// The counts changed since the platform last asked.
    changed: bool,
    /// A message was counted since the platform last asked: the only
    /// change a person is to be alerted of.
    arrived: bool,
    /// The number of the relay that is the platform's current one
    /// ([`Notices::begin_relay`]); 0 before any.
    relay: u64,
}

/// The notification a person opened, as the Activity hands it over
/// (identities §9): one identity's, or one that names no one identity,
/// with the identities that had news when it was posted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoticeOpened {
    /// The identity the notification was of; `None` for a group's summary
    /// or the lock screen's entry.
    pub identity: Option<String>,
    /// The identities with news when it was posted, at most
    /// [`IDENTITY_CAP`].
    pub with_news: Vec<String>,
}

impl NoticeOpened {
    /// What the Activity said of an open: an empty `identity` is the
    /// summary's or the lock screen's entry, and `news` the keys the
    /// Service joined with a unit separator (`NoticePlan::encode`).
    #[must_use]
    pub fn from_wire(identity: &str, news: &str) -> Self {
        Self {
            identity: (!identity.is_empty()).then(|| identity.to_owned()),
            with_news: news
                .split('\u{1f}')
                .filter(|key| !key.is_empty())
                .map(str::to_owned)
                .collect(),
        }
    }

    /// What the model is asked to open: one identity's notification, or
    /// the one that names no one identity with the identities that had
    /// news.
    #[must_use]
    pub fn to_model(&self) -> NotificationOpened {
        match &self.identity {
            Some(identity) => NotificationOpened::Identity(IdentityKey::new(identity.as_str())),
            None => NotificationOpened::NoOneIdentity(
                self.with_news
                    .iter()
                    .map(|key| IdentityKey::new(key.as_str()))
                    .collect(),
            ),
        }
    }
}

/// The messages waiting for a person's notice, by identity, and the
/// notification the person opened last, until the window takes it.
#[derive(Debug, Default)]
pub struct Notices {
    state: Mutex<State>,
    changed: Condvar,
    opened: Mutex<Option<NoticeOpened>>,
}

impl Notices {
    /// A message of `identity` was committed unread, and no window reads
    /// it. An identity past [`IDENTITY_CAP`] is not counted: a roster
    /// holds no more.
    pub fn received(&self, identity: &str) {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((_, count)) = state.counts.iter_mut().find(|(key, _)| key == identity) {
            *count = count.saturating_add(1);
        } else if state.counts.len() < IDENTITY_CAP {
            state.counts.push((identity.to_owned(), 1));
        } else {
            return;
        }
        state.changed = true;
        state.arrived = true;
        self.changed.notify_all();
    }

    /// `identity`'s waiting messages are read in a window now, and the
    /// platform withdraws its notice; the others' stay.
    pub fn clear_identity(&self, identity: &str) {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let before = state.counts.len();
        state.counts.retain(|(key, _)| key != identity);
        if state.counts.len() != before {
            state.changed = true;
            self.changed.notify_all();
        }
    }

    /// The roster holds `held` now: the counts of any other identity are
    /// dropped, since an identity that is not held has no notice to keep
    /// (identities §9). The counts follow the held list, not the
    /// variants of what the roster told of an act
    /// (`counts_are_dropped_for_an_identity_not_held`).
    pub fn retain_held<'a>(&self, held: impl IntoIterator<Item = &'a str>) {
        let held: Vec<&str> = held.into_iter().collect();
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let before = state.counts.len();
        state.counts.retain(|(key, _)| held.contains(&key.as_str()));
        if state.counts.len() != before {
            state.changed = true;
            self.changed.notify_all();
        }
    }

    /// What the notices say changed without a count (the identities'
    /// names): asks the platform again while anything waits.
    pub fn refresh(&self) {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if !state.counts.is_empty() {
            state.changed = true;
            self.changed.notify_all();
        }
    }

    /// Wait at most `timeout` for the counts to change, and answer them --
    /// none meaning "withdraw every notice" -- or `None` when they did
    /// not. Several changes in between are one answer, the latest.
    #[must_use]
    pub fn wait_change(&self, timeout: Duration) -> Option<Counts> {
        self.wait_change_arrival(timeout).map(|(counts, _)| counts)
    }

    /// As [`Self::wait_change`], with whether a message was counted since
    /// the last answer: a clear, a refresh and a removal are changes with
    /// none (`only_an_arrival_is_said_to_have_arrived`).
    #[must_use]
    pub fn wait_change_arrival(&self, timeout: Duration) -> Option<(Counts, bool)> {
        self.wait(None, timeout)
    }

    /// A relay starts, the platform's loop that posts what the counts
    /// say: it is the current one from now, and one before it is not. The
    /// answer is the number its waits carry ([`Self::wait_relay`]). The
    /// change flags stay as they are, so a change not yet taken is the
    /// new relay's first wait.
    pub fn begin_relay(&self) -> u64 {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.relay += 1;
        // An older relay waiting wakes, finds itself superseded and leaves.
        self.changed.notify_all();
        state.relay
    }

    /// Whether `relay` is the one [`Self::begin_relay`] last started.
    #[must_use]
    pub fn relay_current(&self, relay: u64) -> bool {
        self.state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .relay
            == relay
    }

    /// The counts as they are now, whether or not they changed since the
    /// platform last asked: what a relay's first answer is made of.
    #[must_use]
    pub fn counts_now(&self) -> Counts {
        self.state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .counts
            .clone()
    }

    /// As [`Self::wait_change_arrival`] for relay `relay`: the take is
    /// refused to a relay that is not the current one at the moment of the
    /// take, so a change taken stays with the relay that was current then
    /// (`a_superseded_relay_takes_no_change`). A relay that waits first
    /// ([`Self::wait_pending`]) and takes after is therefore refused, and
    /// the change stays, if a newer relay began in between.
    #[must_use]
    pub fn wait_relay(&self, relay: u64, timeout: Duration) -> Option<(Counts, bool)> {
        self.wait(Some(relay), timeout)
    }

    /// Wait at most `timeout` until a change is pending for `relay`, and
    /// say whether one is, without taking it: the answer is true while
    /// `relay` is the current one and the counts changed. The change
    /// stays for [`Self::wait_relay`], which the caller makes under the
    /// exclusion that decides who the current relay is
    /// (`a_pending_change_is_not_taken_by_waiting_for_it`).
    #[must_use]
    pub fn wait_pending(&self, relay: u64, timeout: Duration) -> bool {
        let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let (state, _) = self
            .changed
            .wait_timeout_while(state, timeout, |state| {
                !state.changed && relay == state.relay
            })
            .unwrap_or_else(PoisonError::into_inner);
        state.changed && relay == state.relay
    }

    fn wait(&self, relay: Option<u64>, timeout: Duration) -> Option<(Counts, bool)> {
        let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let (mut state, _) = self
            .changed
            .wait_timeout_while(state, timeout, |state| {
                !state.changed && relay.is_none_or(|relay| relay == state.relay)
            })
            .unwrap_or_else(PoisonError::into_inner);
        if !state.changed || relay.is_some_and(|relay| relay != state.relay) {
            return None;
        }
        state.changed = false;
        let arrived = std::mem::take(&mut state.arrived);
        Some((state.counts.clone(), arrived))
    }

    /// A notification was opened. Only the latest open matters: one still
    /// waiting for the window is replaced
    /// (`only_the_latest_open_is_kept_until_it_is_taken`).
    pub fn opened(&self, mut opened: NoticeOpened) {
        opened.with_news.truncate(IDENTITY_CAP);
        *self.opened.lock().unwrap_or_else(PoisonError::into_inner) = Some(opened);
    }

    /// The open the window has not yet applied, once
    /// (`an_open_is_taken_once`).
    #[must_use]
    pub fn take_opened(&self) -> Option<NoticeOpened> {
        self.opened
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
    }

    /// Whether an open waits for the window.
    #[must_use]
    pub fn open_waits(&self) -> bool {
        self.opened
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_some()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;

    const NOW: Duration = Duration::ZERO;

    fn counts(of: &[(&str, u32)]) -> Counts {
        of.iter().map(|(k, n)| ((*k).to_owned(), *n)).collect()
    }

    #[test]
    fn arrivals_are_counted_by_identity_and_answered_once_as_the_latest() {
        let notices = Notices::default();
        assert_eq!(notices.wait_change(NOW), None, "nothing changed yet");
        notices.received("a");
        notices.received("b");
        notices.received("a");
        assert_eq!(
            notices.wait_change(NOW),
            Some(counts(&[("a", 2), ("b", 1)]))
        );
        assert_eq!(notices.wait_change(NOW), None, "answered");
    }

    /// Mutation: `clear_identity` clearing every identity fails it.
    #[test]
    fn clearing_one_identity_leaves_the_others_waiting() {
        let notices = Notices::default();
        notices.received("a");
        notices.received("b");
        let _ = notices.wait_change(NOW);
        notices.clear_identity("a");
        assert_eq!(notices.wait_change(NOW), Some(counts(&[("b", 1)])));
        notices.clear_identity("a");
        assert_eq!(notices.wait_change(NOW), None, "nothing of a to withdraw");
    }

    /// The counts follow the held list: an identity not in it loses its
    /// count, the others keep theirs, and a list that drops none says
    /// nothing. Mutations: `retain_held` keeping every count fails the
    /// dropped assert; keeping none fails the kept one; setting `changed`
    /// unconditionally fails "nothing to drop".
    #[test]
    fn counts_are_dropped_for_an_identity_not_held() {
        let notices = Notices::default();
        notices.retain_held(["a"]);
        assert_eq!(notices.wait_change(NOW), None, "nothing counted");
        notices.received("a");
        notices.received("b");
        let _ = notices.wait_change(NOW);
        notices.retain_held(["a", "b"]);
        assert_eq!(notices.wait_change(NOW), None, "nothing to drop");
        notices.retain_held(["a"]);
        assert_eq!(notices.wait_change(NOW), Some(counts(&[("a", 1)])));
    }

    /// Mutation: dropping the bound's `else` branch (pushing every new
    /// identity) fails it.
    #[test]
    fn counts_are_bounded_by_the_identity_cap() {
        let notices = Notices::default();
        for n in 0..IDENTITY_CAP + 5 {
            notices.received(&format!("identity-{n}"));
        }
        notices.received("identity-0");
        let held = notices.wait_change(NOW).expect("changed");
        assert_eq!(
            held.len(),
            IDENTITY_CAP,
            "no more identities than a roster holds"
        );
        assert_eq!(
            held[0],
            ("identity-0".to_owned(), 2),
            "a counted one still counts"
        );
        assert!(
            !held
                .iter()
                .any(|(k, _)| k == &format!("identity-{IDENTITY_CAP}"))
        );
    }

    /// Only a counted message is an arrival: a refresh, the clear of one
    /// identity while another waits, and a clear of the last say none, and
    /// an arrival said is not said again. Mutation: `arrived` set in
    /// `refresh` or `clear_identity` fails the matching assert; never
    /// taken in the wait fails "said once".
    #[test]
    fn only_an_arrival_is_said_to_have_arrived() {
        let notices = Notices::default();
        notices.received("a");
        notices.received("b");
        assert_eq!(
            notices.wait_change_arrival(NOW),
            Some((counts(&[("a", 1), ("b", 1)]), true))
        );
        notices.refresh();
        assert_eq!(
            notices.wait_change_arrival(NOW),
            Some((counts(&[("a", 1), ("b", 1)]), false)),
            "a refresh"
        );
        notices.clear_identity("a");
        assert_eq!(
            notices.wait_change_arrival(NOW),
            Some((counts(&[("b", 1)]), false)),
            "one cleared while another waits"
        );
        notices.received("b");
        let _ = notices.wait_change_arrival(NOW);
        notices.clear_identity("b");
        assert_eq!(
            notices.wait_change_arrival(NOW),
            Some((Vec::new(), false)),
            "arrival said once"
        );
    }

    /// A relay that has been superseded takes no change: it is left for
    /// the current relay, however the old one wakes. Mutation: `wait`
    /// ignoring the relay number lets the old relay take it and fails the
    /// third assert ("the old one is refused"). The wake in `begin_relay`
    /// is pinned by `a_new_relay_wakes_the_old_one_at_once`.
    #[test]
    fn a_superseded_relay_takes_no_change() {
        let notices = Notices::default();
        let old = notices.begin_relay();
        let new = notices.begin_relay();
        assert!(!notices.relay_current(old));
        assert!(notices.relay_current(new));
        notices.received("a");
        assert_eq!(notices.wait_relay(old, NOW), None, "the old one is refused");
        assert_eq!(
            notices.wait_relay(new, NOW),
            Some((counts(&[("a", 1)]), true)),
            "the change waits for the current relay"
        );
    }

    /// Waiting for a change takes none, so a relay superseded between the
    /// wait and the take leaves the arrival, alert and all, to the newer
    /// relay. Mutations, both run: `wait_pending` clearing `changed` fails
    /// "waiting took nothing"; clearing `arrived` fails the last assert
    /// (the new relay is told of no arrival).
    #[test]
    fn a_pending_change_is_not_taken_by_waiting_for_it() {
        let notices = Notices::default();
        let old = notices.begin_relay();
        assert!(!notices.wait_pending(old, NOW), "nothing is pending");
        notices.received("a");
        assert!(notices.wait_pending(old, NOW));
        assert!(notices.wait_pending(old, NOW), "waiting took nothing");
        let new = notices.begin_relay();
        assert!(
            !notices.wait_pending(old, NOW),
            "not pending for a superseded relay"
        );
        assert_eq!(notices.wait_relay(old, NOW), None);
        assert_eq!(
            notices.wait_relay(new, NOW),
            Some((counts(&[("a", 1)]), true)),
            "the arrival and its alert are the new relay's"
        );
    }

    /// A relay blocked in its wait is woken by the next relay's start and
    /// leaves at once, not when its own timeout runs out. Mutation:
    /// removing the `notify_all` in `begin_relay` fails the bound on the
    /// wait's duration (the old relay answers only after its 10 s). The
    /// bound is wall-clock and generous (5 s against 10 s): the wake is
    /// immediate, the failure is a whole timeout.
    #[test]
    fn a_new_relay_wakes_the_old_one_at_once() {
        let notices = Arc::new(Notices::default());
        let old = notices.begin_relay();
        let waiting = Arc::clone(&notices);
        let (started_tx, started) = std::sync::mpsc::channel();
        let thread = std::thread::spawn(move || {
            started_tx.send(()).expect("told");
            let from = std::time::Instant::now();
            let answer = waiting.wait_relay(old, Duration::from_secs(10));
            (answer, from.elapsed())
        });
        started.recv().expect("the waiter started");
        // Let the waiter reach its wait; a begin_relay before it only makes
        // the waiter return at once for a different reason (the predicate
        // is false), which the missing wake cannot be told from -- the
        // sleep makes the blocked case the common one.
        std::thread::sleep(Duration::from_millis(300));
        let _new = notices.begin_relay();
        let (answer, took) = thread.join().expect("the waiter ended");
        assert_eq!(answer, None, "the old relay takes nothing");
        assert!(
            took < Duration::from_secs(5),
            "woken, not timed out: {took:?}"
        );
    }

    /// The counts now are answered whether or not they changed since the
    /// platform last asked, and asking changes nothing else. Mutation:
    /// `counts_now` taking the change flag fails the last assert.
    #[test]
    fn the_counts_now_are_answered_with_no_change() {
        let notices = Notices::default();
        assert_eq!(notices.counts_now(), Vec::new(), "none counted");
        notices.received("a");
        let _ = notices.wait_change(NOW);
        assert_eq!(notices.counts_now(), counts(&[("a", 1)]), "no change");
        assert_eq!(notices.wait_change(NOW), None);
        notices.received("b");
        assert_eq!(notices.counts_now(), counts(&[("a", 1), ("b", 1)]));
        assert!(notices.wait_change(NOW).is_some(), "the change is kept");
    }

    #[test]
    fn a_refresh_asks_again_only_while_something_waits() {
        let notices = Notices::default();
        notices.refresh();
        assert_eq!(notices.wait_change(NOW), None, "nothing waits");
        notices.received("a");
        let _ = notices.wait_change(NOW);
        notices.refresh();
        assert_eq!(notices.wait_change(NOW), Some(counts(&[("a", 1)])));
    }

    #[test]
    fn a_waiter_is_woken_by_an_arrival_from_another_thread() {
        let notices = std::sync::Arc::new(Notices::default());
        let other = std::sync::Arc::clone(&notices);
        let arrival = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(50));
            other.received("a");
        });
        assert_eq!(
            notices.wait_change(Duration::from_secs(10)),
            Some(counts(&[("a", 1)]))
        );
        arrival.join().expect("joined");
    }

    fn opened(identity: Option<&str>, news: &[&str]) -> NoticeOpened {
        NoticeOpened {
            identity: identity.map(str::to_owned),
            with_news: news.iter().map(|k| (*k).to_owned()).collect(),
        }
    }

    /// The wire form the Service's intent carries. Mutation: splitting
    /// on a comma fails it; an empty identity read as `Some("")` fails
    /// the first assert.
    #[test]
    fn an_open_is_read_from_the_wire_form() {
        assert_eq!(
            NoticeOpened::from_wire("", "a\u{1f}b"),
            opened(None, &["a", "b"])
        );
        assert_eq!(NoticeOpened::from_wire("b", ""), opened(Some("b"), &[]));
    }

    /// Mutation: `take_opened` cloning instead of taking fails it.
    #[test]
    fn an_open_is_taken_once() {
        let notices = Notices::default();
        assert!(!notices.open_waits());
        notices.opened(opened(Some("b"), &["b"]));
        assert!(notices.open_waits());
        assert_eq!(notices.take_opened(), Some(opened(Some("b"), &["b"])));
        assert_eq!(notices.take_opened(), None, "applied once");
        assert!(!notices.open_waits());
    }

    /// Mutation: `opened` keeping the first open fails it.
    #[test]
    fn only_the_latest_open_is_kept_until_it_is_taken() {
        let notices = Notices::default();
        notices.opened(opened(Some("a"), &["a"]));
        notices.opened(opened(None, &["a", "b"]));
        assert_eq!(notices.take_opened(), Some(opened(None, &["a", "b"])));
    }

    /// Mutation: removing the truncate fails it.
    #[test]
    fn an_opens_news_are_bounded_by_the_identity_cap() {
        let notices = Notices::default();
        let many: Vec<String> = (0..IDENTITY_CAP * 2).map(|n| n.to_string()).collect();
        notices.opened(NoticeOpened {
            identity: None,
            with_news: many,
        });
        let taken = notices.take_opened().expect("kept");
        assert_eq!(taken.with_news.len(), IDENTITY_CAP);
    }
}
