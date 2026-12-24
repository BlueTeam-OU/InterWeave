// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The time a snackbar with an action waits for the person on their way
//! to it (`design/2026-10-16-message-swipe.md` section 6, "Its time waits
//! while the person is on their way to its action"; acceptance 24;
//! `design/2026-12-03-channel-join-leave.md` acceptance 9f).
//!
//! A snackbar's *span* is the stretch of reading order between its
//! *anchor* control and its action, both included, whichever of the two
//! comes first (message-swipe section 6, ux-designer's ruling). Reading
//! order is where Tab and a screen reader reach a control, which is its
//! place in the Slint focus chain -- declaration order in app.slint --
//! never where it is drawn, so each page places its snackbar's action at
//! the snackbar instance's declaration place ([`Ranking::action`]) and a
//! control declared after the snackbar stands after the action. Its
//! timeout runs only while focus is outside the span and the pointer is
//! off the snackbar, and starts again in full each time both become true.
//! Whatever focus and pointer do, it closes [`gesture::SNACKBAR_MAX_MS`]
//! after it appeared -- unless its action is held.
//!
//! Peers' snackbar adds a third condition (`design/2026-10-22-add-a-peer.md`
//! section 5.2): while a change of the address list awaits its answer, its
//! Undo or Try again is held, and its time does not run at all, the two
//! minutes included. When the wait ends with it still shown, its time
//! starts again from its full length and its two minutes count from then
//! ([`SnackWait::hold`]; `a_peers_snackbar_held_by_its_own_change_stays_until_the_answer`
//! and `a_peers_snackbar_held_by_another_change_starts_its_time_again_in_full`
//! in `tests/peers.rs`). Nothing else holds an action, so the other kinds'
//! clocks run as above.
//!
//! Focus on an item of an open menu is focus on the control that opened it
//! ([`Ranking::opener`]). An anchor that leaves the page is replaced at
//! once, by the control focus goes to or by its nearest neighbour toward
//! the action, and is the anchor again if it returns ([`in_span`]); a
//! control scrolled out of view is still ranked, from the model's rows,
//! and has not left.
//!
//! The decisions here are plain functions of a focus key and a [`Ranking`]
//! of the page's keys, independent of Slint; `lib.rs` polls them.
//! A snackbar with no action is not here: its fixed timer is untouched.
//!
//! The window losing the system's focus changes nothing: the window's
//! `focus-id` is written only as a control gains focus, so what is read
//! here is where focus was left (`a_deactivated_window_starts_no_clock`).

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use slint::ComponentHandle as _;

use crate::generated::AppWindow;
use crate::swipe::Order;
use crate::{Input, Shared, enqueue, gesture};

/// How often a running clock looks at focus and the pointer.
const POLL: Duration = Duration::from_millis(100);

/// Where a control stands in the reading order of a page: its band (the
/// page's regions in order), its place in the band, and its place at that
/// place. A bigger rank is later.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Rank(u8, u32, u32);

/// An action declared after every control of its page: Contact, Chats'
/// list and Peers declare their snackbars last. A page whose snackbar is
/// declared earlier overrides [`Ranking::action`].
const LAST: Rank = Rank(u8::MAX, 0, 0);

/// The focus keys of the snackbar actions with a clock: the
/// conversation's Undo, the channel snackbar's action, an identity
/// change's Undo and a switch's Switch back, and Peers' Undo or Try again.
fn is_action(key: &str) -> bool {
    matches!(
        key,
        "undo"
            | "channel-snack-action"
            | "identity-change-undo"
            | "identity-switch-back"
            | "peers-snack-action"
    )
}

/// The order a page's controls are read in.
pub(crate) trait Ranking {
    /// Where the control `key` stands on this page; `None` when it is not
    /// on it (another page's, or one that has left the screen).
    fn rank(&self, key: &str) -> Option<Rank>;
    /// Where this page's snackbar action stands: the snackbar instance's
    /// declaration place among the page's controls, which is after the
    /// controls declared before it and before those declared after it.
    fn action(&self) -> Rank {
        LAST
    }
    /// The key of the control whose menu holds the item `key`, `None` for
    /// a key that is no menu item. Focus on an item counts as focus on
    /// that control, in or out of a span by where it stands and an anchor
    /// when it is the first focus (message-swipe section 6, "a menu opened
    /// from a control in the span is in the span"). A key rather than a
    /// rank so that the control can be asked [`Ranking::row`] too.
    fn opener(&self, key: &str) -> Option<String>;
    /// The row `key` is a control of, a menu item of that row's included,
    /// as a label that is the same for each of the row's controls: what
    /// tells that a control left with an anchor that left (`None` for a
    /// control that is no row's).
    fn row(&self, key: &str) -> Option<String>;
    /// Keys of the page's controls that can neighbour an anchor, in no
    /// order: a row stands for each of its controls, whose ranks tie. The
    /// action is not listed.
    fn controls(&self) -> Vec<String>;
    /// Where the card row at `handle` stands, for an Accept's snackbar.
    fn card_row(&self, handle: i32) -> Option<Rank>;
}

/// The control a span starts at, with what was seen of it at the last look.
///
/// Why a list of keys and no rank: a rank is a place among the rows as they
/// are drawn, so it moves when a row is removed (`message_place` is an
/// index) and says nothing about which control now stands there. When an
/// anchor leaves, the control that replaces it has to be found among the
/// page as it stood with the anchor in it, so each look keeps the keys of
/// the controls from the anchor to the action, nearest the anchor first,
/// and the row the anchor belongs to, to tell what left with it.
#[derive(Debug, Clone)]
pub(crate) struct Held {
    key: String,
    row: Option<String>,
    /// Strictly between the anchor and the action at the last look, on the
    /// action's side, nearest the anchor first.
    toward: Vec<String>,
}

impl From<&str> for Held {
    fn from(key: &str) -> Self {
        Self {
            key: key.to_owned(),
            row: None,
            toward: Vec::new(),
        }
    }
}

/// Equal by the control alone: the rest is what the last look saw.
impl PartialEq for Held {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
    }
}

impl Eq for Held {}

impl Held {
    /// Note the row and the controls toward the action as the page has
    /// them now, the anchor being on it.
    fn look(&mut self, page: &dyn Ranking) {
        self.row = page.row(&self.key);
        self.toward.clear();
        let Some(at) = page.rank(&self.key) else {
            return;
        };
        let action = page.action();
        let (low, high) = (at.min(action), at.max(action));
        let mut between: Vec<(Rank, String)> = page
            .controls()
            .into_iter()
            .filter_map(|key| Some((page.rank(&key)?, key)))
            .filter(|(rank, _)| low < *rank && *rank < high)
            .collect();
        between.sort();
        if action < at {
            between.reverse();
        }
        self.toward = between.into_iter().map(|(_, key)| key).collect();
    }
}

/// What a snackbar's span starts at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Anchor {
    /// Not yet taken: the control focus is on when the clock first looks,
    /// once the render's focus request has been applied by the event loop.
    Untaken,
    /// The control with this focus key.
    Key(Held),
    /// Nothing held focus as it appeared: the action alone.
    Alone,
    /// An Accept's confirmation row, by its handle as last drawn
    /// (contact-cards design section 5.4.2); `None` while it is not drawn.
    Row(Option<i32>),
}

/// Whether focus `focus` is in the span between `anchor` and the page's
/// action, both included whichever comes first, taking the anchor from
/// `focus` when it is not taken.
///
/// Focus on a menu item is judged as focus on its opener
/// ([`Ranking::opener`]), as the first focus too: the opener is then the
/// anchor. Only a menu item whose opener is gone is neither in nor out,
/// as the first focus: the menu that chose the action is closing, and the
/// control focus goes to is not known yet, so the clock holds (to its
/// cap) until focus is on a control.
///
/// An anchor whose control has left the page (it no longer ranks) is
/// replaced at once, whatever the time: where focus was on a control that
/// left with it the anchor is untaken, and the control focus goes to takes
/// it; anywhere else it is the nearest control on the action's side that
/// is still there, or the action alone when none is, so that the leaving
/// moves no focus in or out of the span. `origin` keeps the control that
/// left, which is the anchor again where it ranks again.
pub(crate) fn in_span(
    anchor: &mut Anchor,
    origin: &mut Option<String>,
    focus: &str,
    page: &dyn Ranking,
) -> bool {
    let opener = page.opener(focus);
    let seen = opener.as_deref().unwrap_or(focus);
    if let Some(key) = origin.take_if(|key| page.rank(key).is_some()) {
        *anchor = Anchor::Key(Held::from(key.as_str()));
    }
    if let Anchor::Key(held) = &*anchor
        && page.rank(&held.key).is_none()
    {
        let left_with = page.rank(seen).is_none()
            && (seen == held.key || (held.row.is_some() && page.row(seen) == held.row));
        let replacement = if left_with {
            Anchor::Untaken
        } else {
            held.toward
                .iter()
                .find(|key| page.rank(key).is_some())
                .map_or(Anchor::Alone, |key| Anchor::Key(Held::from(key.as_str())))
        };
        origin.get_or_insert_with(|| held.key.clone());
        *anchor = replacement;
    }
    if *anchor == Anchor::Untaken {
        if focus.is_empty() {
            *anchor = Anchor::Alone;
        } else if page.rank(seen).is_some() {
            *anchor = Anchor::Key(Held::from(seen));
        } else {
            // A menu item whose opener is gone is held: the menu that
            // chose the action is closing.
            return opener.is_some();
        }
    }
    let at = page.rank(seen);
    let from = match anchor {
        Anchor::Key(held) => page.rank(&held.key),
        Anchor::Row(Some(row)) => page.card_row(*row),
        Anchor::Alone | Anchor::Row(None) | Anchor::Untaken => Some(page.action()),
    };
    if let Anchor::Key(held) = anchor {
        held.look(page);
    }
    match (at, from) {
        (Some(at), Some(from)) => {
            let action = page.action();
            from.min(action) <= at && at <= from.max(action)
        }
        _ => false,
    }
}

/// One snackbar's clock.
#[derive(Debug)]
pub(crate) struct SnackWait {
    pub(crate) id: u64,
    /// The time up, from the platform's setting.
    ms: u64,
    /// Two minutes after it appeared (message-swipe section 6's cap), or
    /// after its action was last released ([`SnackWait::hold`]).
    cap: Instant,
    /// When its timeout ends, while focus is outside the span, the
    /// pointer is off it and its action is not held.
    deadline: Option<Instant>,
    /// Its action is held while a change awaits its answer: no time runs
    /// (add-a-peer section 5.2).
    held: bool,
    anchor: Anchor,
    /// The anchor's control while it is off the page, for as long as this
    /// snackbar shows: the anchor again where it returns.
    origin: Option<String>,
}

impl SnackWait {
    pub(crate) fn new(id: u64, ms: u64, appeared: Instant, anchor: Anchor) -> Self {
        Self {
            id,
            ms,
            cap: appeared + Duration::from_millis(gesture::SNACKBAR_MAX_MS),
            deadline: None,
            held: false,
            anchor,
            origin: None,
        }
    }

    /// Whether its action is held at `now`: Peers' Undo or Try again while
    /// a change of the address list awaits its answer, the snackbar's own
    /// or another (add-a-peer section 5.2). While held, neither its timeout
    /// nor its two minutes runs. Released, its time starts again from its
    /// full length and its two minutes count from `now`, which differs from
    /// focus or the pointer leaving the span: those restart the timeout
    /// alone and leave the two minutes counted from its appearing
    /// (`the_held_time_starts_again_in_full_with_its_two_minutes`).
    pub(crate) fn hold(&mut self, held: bool, now: Instant) {
        if self.held && !held {
            self.cap = now + Duration::from_millis(gesture::SNACKBAR_MAX_MS);
            self.deadline = Some(now + Duration::from_millis(self.ms));
        }
        self.held = held;
    }

    /// An Accept's confirmation row as drawn now.
    pub(crate) fn set_row(&mut self, handle: Option<i32>) {
        if let Anchor::Row(row) = &mut self.anchor {
            *row = handle;
        }
    }

    /// Look at focus and the pointer at `now`: whether the snackbar is due.
    pub(crate) fn poll(
        &mut self,
        now: Instant,
        focus: &str,
        pointer_on: bool,
        page: &dyn Ranking,
    ) -> bool {
        // The span is judged while held too: the anchor is taken and
        // followed as it would be.
        let on_its_way = in_span(&mut self.anchor, &mut self.origin, focus, page) || pointer_on;
        if self.held {
            return false;
        }
        if on_its_way {
            self.deadline = None;
        } else if self.deadline.is_none() {
            self.deadline = Some(now + Duration::from_millis(self.ms));
        }
        now >= self.cap || self.deadline.is_some_and(|d| now >= d)
    }
}

/// The page a snackbar is drawn on, which decides the reading order its
/// span is judged in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Surface {
    /// An open conversation, a channel's included.
    Conversation,
    /// The Chats list.
    ChatList,
    /// A contact's page.
    Contact,
    /// An identity snackbar's page: an identity's own page where its
    /// snackbar is drawn on a card page (`id-snack-on-cards`), else
    /// Chats' pane.
    Identity,
    /// The Peers page.
    Peers,
}

/// A snackbar's clock with the page it runs on.
#[derive(Debug)]
pub(crate) struct Running {
    pub(crate) wait: SnackWait,
    pub(crate) surface: Surface,
}

/// The snackbar kinds with a clock, each its own poll.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    /// The model's snackbar: a conversation's, a contact page's, the list's.
    Model,
    /// A channel's, with Try again.
    Channel,
    /// An identity's, with Switch back or an Undo.
    Identity,
    /// Peers', with Undo or Try again.
    Peers,
}

/// The clocks running, one per kind.
#[derive(Debug, Default)]
pub(crate) struct Waits {
    pub(crate) model: Option<Running>,
    pub(crate) channel: Option<Running>,
    pub(crate) identity: Option<Running>,
    pub(crate) peers: Option<Running>,
}

impl Waits {
    pub(crate) fn of(&mut self, kind: Kind) -> &mut Option<Running> {
        match kind {
            Kind::Model => &mut self.model,
            Kind::Channel => &mut self.channel,
            Kind::Identity => &mut self.identity,
            Kind::Peers => &mut self.peers,
        }
    }
}

/// How a due snackbar is closed, by its id: each kind's own path.
pub(crate) type Closer = Box<dyn Fn(u64)>;

/// A closer that queues `input` for the snackbar's id on the view's input
/// queue: every kind but the identity's, which closes by its press queue.
pub(crate) fn enqueue_closer(shared: &Rc<RefCell<Shared>>, input: fn(u64) -> Input) -> Closer {
    let shared = Rc::clone(shared);
    Box::new(move |id| enqueue(&shared, input(id)))
}

/// The least time up of a snackbar with no action, three sentences long
/// with nothing to keep it on screen (add-a-peer §5.7, swipe design §8):
/// the platform's longer timeout still wins.
pub(crate) const NO_ACTION_MIN_MS: u64 = 10_000;

/// How soon a snackbar held by the pointer is looked at again.
const HELD_RECHECK: Duration = Duration::from_secs(1);

/// What a surface's snackbar says to the window, for a snackbar that has
/// no control, so only the pointer can be on it.
#[derive(Clone, Copy)]
pub(crate) struct NoActionSnack {
    /// Whether the surface's snackbar is drawn.
    pub(crate) shown: fn(&AppWindow) -> bool,
    /// The drawn snackbar's id.
    pub(crate) id: fn(&AppWindow) -> i32,
    /// Whether the pointer is on it.
    pub(crate) pointer_on: fn(&AppWindow) -> bool,
}

impl NoActionSnack {
    /// The main snackbar: the model's, on the list, in a conversation or on
    /// the card pages.
    pub(crate) const MODEL: Self = Self {
        shown: AppWindow::get_snack_shown,
        id: AppWindow::get_snack_id,
        pointer_on: AppWindow::get_snack_pointer_on,
    };
    /// Peers' snackbar.
    pub(crate) const PEERS: Self = Self {
        shown: AppWindow::get_peers_snack_shown,
        id: AppWindow::get_peers_snack_id,
        pointer_on: AppWindow::get_peers_snack_pointer_on,
    };
}

/// Close snackbar `id` once `after` has passed and the pointer is not on
/// it, looking again each [`HELD_RECHECK`] while it is, and closing it
/// when [`gesture::SNACKBAR_MAX_MS`] have passed from its appearing
/// whatever the pointer does (add-a-peer §5.7; swipe design §8). It has no
/// control, so keyboard focus cannot be on it.
pub(crate) fn close_when_free(
    window: slint::Weak<AppWindow>,
    shared: Rc<RefCell<Shared>>,
    snack: NoActionSnack,
    closer: fn(u64) -> Input,
    id: u64,
    after: Duration,
) {
    let cap = Duration::from_millis(gesture::SNACKBAR_MAX_MS).saturating_sub(after);
    close_when_free_within(window, shared, snack, closer, id, after, cap);
}

/// [`close_when_free`] with `left` of its two minutes still to run once
/// `after` has passed.
fn close_when_free_within(
    window: slint::Weak<AppWindow>,
    shared: Rc<RefCell<Shared>>,
    snack: NoActionSnack,
    closer: fn(u64) -> Input,
    id: u64,
    after: Duration,
    left: Duration,
) {
    slint::Timer::single_shot(after, move || {
        let held = window.upgrade().is_some_and(|w| {
            (snack.shown)(&w)
                && i64::from((snack.id)(&w)) == i64::try_from(id).unwrap_or(-1)
                && (snack.pointer_on)(&w)
        });
        if held && !left.is_zero() {
            let step = HELD_RECHECK.min(left);
            close_when_free_within(
                window,
                shared,
                snack,
                closer,
                id,
                step,
                left.saturating_sub(step),
            );
        } else {
            enqueue(&shared, closer(id));
        }
    });
}

/// Keep `kind`'s clock to snackbar `current`: the clock of another
/// snackbar, or of none, is dropped and its poll stopped. A clock for
/// `current` is handed to `refresh`, to follow what was drawn.
pub(crate) fn follow(
    shared: &Rc<RefCell<Shared>>,
    timer: &slint::Timer,
    kind: Kind,
    current: Option<u64>,
    refresh: impl FnOnce(&mut SnackWait),
) {
    let stale = {
        let mut held = shared.borrow_mut();
        match held.waits.of(kind) {
            Some(r) if Some(r.wait.id) == current => {
                refresh(&mut r.wait);
                false
            }
            // Closed by its own clock, or never started: no poll runs
            // with nothing to time (#414 F5).
            slot => {
                *slot = None;
                true
            }
        }
    };
    if stale {
        timer.stop();
    }
}

/// Run `running`'s clock: a poll of `timer` that closes the snackbar as
/// by its timeout, through `close`, once [`SnackWait::poll`] says it is due.
pub(crate) fn start(
    shared: &Rc<RefCell<Shared>>,
    window: &AppWindow,
    timer: &slint::Timer,
    monotonic: &Rc<dyn Fn() -> Instant>,
    kind: Kind,
    running: Running,
    close: Closer,
) {
    *shared.borrow_mut().waits.of(kind) = Some(running);
    let (shared, window, monotonic) = (Rc::clone(shared), window.as_weak(), Rc::clone(monotonic));
    timer.start(slint::TimerMode::Repeated, POLL, move || {
        let Some(window) = window.upgrade() else {
            return;
        };
        let focus = window.get_focus_id();
        let pointer_on = match kind {
            Kind::Model => window.get_snack_pointer_on(),
            Kind::Channel => window.get_chan_snack_pointer_on(),
            Kind::Identity => window.get_id_snack_pointer_on(),
            Kind::Peers => window.get_peers_snack_pointer_on(),
        };
        // Where an identity's snackbar is drawn now, which may move.
        let on_cards = window.get_id_snack_on_cards();
        // What the focus chain depends on besides the data: the reader
        // is another set of controls with its own snackbar instance. The
        // bars' order is the same in both directions
        // (the `bar_tab_order_*` tests), so the direction is not read.
        let reader_open = window.get_reader_open();
        let now = monotonic();
        let closes = {
            let mut held = shared.borrow_mut();
            let s = &mut *held;
            let Some(r) = s.waits.of(kind).as_mut() else {
                return;
            };
            let due = match r.surface {
                Surface::Conversation => r.wait.poll(
                    now,
                    focus.as_str(),
                    pointer_on,
                    &ConversationPage {
                        order: &s.order,
                        reader_open,
                        channel: kind == Kind::Channel,
                    },
                ),
                Surface::Contact => r.wait.poll(now, focus.as_str(), pointer_on, &ContactPage),
                Surface::Identity if on_cards => {
                    r.wait.poll(now, focus.as_str(), pointer_on, &OwnPage)
                }
                // An identity's snackbar off the card pages is Chats' pane's.
                Surface::ChatList | Surface::Identity => {
                    r.wait
                        .poll(now, focus.as_str(), pointer_on, &ChatsList(&s.order))
                }
                Surface::Peers => r.wait.poll(
                    now,
                    focus.as_str(),
                    pointer_on,
                    &PeersPage { order: &s.order },
                ),
            };
            let id = r.wait.id;
            if due {
                *s.waits.of(kind) = None;
            }
            due.then_some(id)
        };
        if let Some(id) = closes {
            close(id);
        }
    });
}

/// A key's handle: the first number after its prefix (a link's adds its
/// place after it).
fn handle_after(key: &str, prefixes: &[&str]) -> Option<i32> {
    prefixes
        .iter()
        .find_map(|prefix| key.strip_prefix(prefix))
        .and_then(|rest| rest.split(':').next()?.parse::<i32>().ok())
}

/// The prefixes of a card row's controls, a card menu's items included.
const CARD_KEYS: &[&str] = &[
    "answer:",
    "proposal-copy:",
    "proposal-contact:",
    "proposal-decline:",
    "proposal-accept:",
    "card-menu-accept:",
    "card-menu-decline:",
    "card-menu-copy:",
];

/// The prefixes of a message's controls: its item, a link in it, and its
/// menu's items.
const MESSAGE_KEYS: &[&str] = &[
    "item:",
    "link:",
    "action:",
    "read-item:",
    "copy-item:",
    "source:",
];

/// The regions of a page, in reading order: the app bar, the page's head,
/// its rows, what reads after them.
const PANE: u8 = 0;
const HEADER: u8 = 1;
const ROWS: u8 = 2;
const BELOW: u8 = 3;

/// An open conversation's own regions stand after the Chats pane's
/// ([`ChatsList`]'s bands 1 to 3), which a wide layout declares before the
/// conversation pane.
const CONV_HEADER: u8 = 4;
const CONV_ROWS: u8 = 5;
const CONV_BELOW: u8 = 6;
/// The reader's controls: declared after the conversation pane, in the
/// same cell, with a snackbar instance of its own at their end.
const CONV_READER: u8 = 7;

/// An open conversation, in the order app.slint declares it: the Chats
/// pane (a wide layout's, as [`ChatsList`] places it), the header, the
/// notices, the rows as [`Order`] has them drawn, the model's and the
/// channel's snackbar -- declared after the rows and before the line and
/// composer, so the action stands there -- then the line or the composer
/// and Send. With the reader open its bar, links and its own snackbar
/// instance stand in their place. The overflow menu's items stand where
/// the overflow button does.
pub(crate) struct ConversationPage<'a> {
    pub(crate) order: &'a Order,
    /// The reader is over the conversation.
    pub(crate) reader_open: bool,
    /// The channel's snackbar, whose one instance is drawn only while
    /// the reader is closed: for it the reader is not there, so its
    /// action stays below the rows and the reader's keys rank nowhere.
    pub(crate) channel: bool,
}

impl ConversationPage<'_> {
    fn reader_shows(&self) -> bool {
        self.reader_open && !self.channel
    }

    /// Where the message at `handle` stands among the rows.
    fn message_place(&self, handle: i32) -> Option<u32> {
        let at = self.order.messages.iter().position(|&m| m == handle)?;
        Some(u32::try_from(at).ok()? * 2 + 2)
    }

    /// Where the card row at `handle` stands among the rows: after the
    /// message it follows, or before them all.
    fn card_place(&self, handle: i32) -> Option<u32> {
        let follows = *self.order.card_after.get(usize::try_from(handle).ok()?)?;
        if follows < 0 {
            return Some(1);
        }
        Some(self.message_place(follows)? + 1)
    }

    /// A card's controls stand after the marks above it.
    fn card_sub(handle: i32) -> Option<u32> {
        Some(u32::try_from(handle).ok()? * 2 + 2)
    }
}

impl Ranking for ConversationPage<'_> {
    fn rank(&self, key: &str) -> Option<Rank> {
        if is_action(key) {
            return Some(self.action());
        }
        if let Some(&(place, handle)) = self.order.marks.get(key) {
            return match place {
                0 => Some(Rank(CONV_ROWS, 0, 0)),
                1 => Some(Rank(CONV_ROWS, self.message_place(handle)?, 0)),
                2 => Some(Rank(
                    CONV_ROWS,
                    self.card_place(handle)?,
                    Self::card_sub(handle)? - 1,
                )),
                _ => Some(Rank(CONV_BELOW, 0, 0)),
            };
        }
        if let Some(handle) = handle_after(key, CARD_KEYS) {
            return Some(Rank(
                CONV_ROWS,
                self.card_place(handle)?,
                Self::card_sub(handle)?,
            ));
        }
        if let Some(handle) = handle_after(key, MESSAGE_KEYS) {
            return Some(Rank(CONV_ROWS, self.message_place(handle)?, 1));
        }
        if self.channel && key.starts_with("reader-") {
            return None;
        }
        if let Some(rest) = key.strip_prefix("reader-link:") {
            return Some(Rank(CONV_READER, 1, rest.parse().ok()?));
        }
        Some(match key {
            "reader-back" => Rank(CONV_READER, 0, 0),
            "reader-source" => Rank(CONV_READER, 0, 1),
            "reader-copy" => Rank(CONV_READER, 0, 2),
            "back-to-list" => Rank(CONV_HEADER, 0, 0),
            "header-title" => Rank(CONV_HEADER, 1, 0),
            "more-options" | "hide-conversation" | "share-card" | "details" | "leave-channel" => {
                Rank(CONV_HEADER, 2, 0)
            }
            // The notice cards, one slot each, below the header.
            "notice" => Rank(CONV_HEADER, 3, 0),
            "migrated-details" => Rank(CONV_HEADER, 4, 0),
            "unlock-details" => Rank(CONV_HEADER, 5, 0),
            // The empty conversation's offer (contact-cards section 5.3),
            // declared after the list and before the snackbar; it stands
            // only while the list draws nothing, the end marks included.
            // Not among `controls`: the order does not say whether it is
            // drawn, and listed it would stand in for the last row leaving
            // (`a_message_row_that_leaves_a_conversation_is_replaced_by_the_next_row`).
            "share-offer" => Rank(CONV_BELOW, 0, 0),
            "channel-line" => Rank(CONV_BELOW, 1, 0),
            "channel-line-button" => Rank(CONV_BELOW, 2, 0),
            "identity-composer-try-again" => Rank(CONV_BELOW, 3, 0),
            "composer" => Rank(CONV_BELOW, 4, 0),
            "send" => Rank(CONV_BELOW, 5, 0),
            _ if is_pane(key) => return ChatsList(self.order).place(key),
            _ => return None,
        })
    }

    /// The snackbar instance's declaration place: over the reader, after
    /// the reader's links; else after the rows and the end marks and
    /// before the channel line and the composer.
    fn action(&self) -> Rank {
        if self.reader_shows() {
            Rank(CONV_READER, 2, 0)
        } else {
            Rank(CONV_BELOW, 0, 1)
        }
    }

    fn opener(&self, key: &str) -> Option<String> {
        if let Some(handle) = handle_after(key, &["action:", "read-item:", "copy-item:", "source:"])
        {
            return Some(format!("item:{handle}"));
        }
        // A card's controls all stand at its place.
        if let Some(handle) = handle_after(key, &CARD_KEYS[5..]) {
            return Some(format!("proposal-copy:{handle}"));
        }
        if matches!(
            key,
            "hide-conversation" | "share-card" | "details" | "leave-channel"
        ) {
            return Some("more-options".to_owned());
        }
        ChatsList(self.order).opener(key)
    }

    fn row(&self, key: &str) -> Option<String> {
        if let Some(handle) = handle_after(key, MESSAGE_KEYS) {
            return Some(format!("message:{handle}"));
        }
        if let Some(handle) = handle_after(key, CARD_KEYS) {
            return Some(format!("card:{handle}"));
        }
        ChatsList(self.order).row(key)
    }

    fn controls(&self) -> Vec<String> {
        let mut keys = ChatsList(self.order).controls();
        keys.extend(
            [
                "back-to-list",
                "header-title",
                "more-options",
                "channel-line",
                "channel-line-button",
                "identity-composer-try-again",
                "composer",
                "send",
            ]
            .map(str::to_owned),
        );
        if self.reader_shows() {
            keys.extend(["reader-back", "reader-source", "reader-copy"].map(str::to_owned));
        }
        keys.extend(self.order.marks.keys().cloned());
        keys.extend(self.order.messages.iter().map(|h| format!("item:{h}")));
        // A card row stands for its controls, which all rank alike.
        keys.extend((0..self.order.card_after.len()).map(|h| format!("proposal-copy:{h}")));
        keys
    }

    fn card_row(&self, handle: i32) -> Option<Rank> {
        Some(Rank(
            CONV_ROWS,
            self.card_place(handle)?,
            Self::card_sub(handle)?,
        ))
    }
}

/// A control of the Chats pane or the app bar beside it, which a wide
/// layout declares before the conversation.
fn is_pane(key: &str) -> bool {
    matches!(
        key,
        "conversations-heading" | "identity-switch" | "no-reach-peers" | "rows-not-shown"
    ) || key.starts_with("app-")
        || key.starts_with("conversation:")
}

/// The Chats list: its heading, identity switch and app menu button, what
/// reads after them, the conversations as drawn, and the snackbars, which
/// are declared last.
pub(crate) struct ChatsList<'a>(pub(crate) &'a Order);

impl ChatsList<'_> {
    /// Where a control of the pane stands, the action aside: the pane is
    /// ranked the same beside an open conversation as on its own.
    fn place(&self, key: &str) -> Option<Rank> {
        if let Some(handle) = handle_after(key, &["conversation:"]) {
            let at = self.0.list.iter().position(|&h| h == handle)?;
            return Some(Rank(ROWS, u32::try_from(at).ok()?, 0));
        }
        match key {
            "conversations-heading" => Some(Rank(HEADER, 0, 0)),
            // Between the title and the app's options (cards 5.7.1).
            "identity-switch" => Some(Rank(HEADER, 0, 1)),
            _ if key.starts_with("app-") => Some(Rank(HEADER, 1, 0)),
            "no-reach-peers" => Some(Rank(HEADER, 2, 0)),
            // The narrow list's notices, in the order they are declared.
            "notice" => Some(Rank(HEADER, 2, 1)),
            "migrated-details" => Some(Rank(HEADER, 2, 2)),
            "unlock-details" => Some(Rank(HEADER, 2, 3)),
            "rows-not-shown" => Some(Rank(BELOW, 0, 0)),
            _ => None,
        }
    }
}

impl Ranking for ChatsList<'_> {
    fn rank(&self, key: &str) -> Option<Rank> {
        if is_action(key) {
            return Some(self.action());
        }
        self.place(key)
    }

    fn opener(&self, key: &str) -> Option<String> {
        (key.starts_with("app-") && key != "app-options").then(|| "app-options".to_owned())
    }

    fn row(&self, key: &str) -> Option<String> {
        handle_after(key, &["conversation:"]).map(|handle| format!("conversation:{handle}"))
    }

    fn controls(&self) -> Vec<String> {
        let mut keys: Vec<String> = [
            "conversations-heading",
            "identity-switch",
            "app-options",
            "no-reach-peers",
            "notice",
            "migrated-details",
            "unlock-details",
            "rows-not-shown",
        ]
        .map(str::to_owned)
        .into();
        keys.extend(self.0.list.iter().map(|h| format!("conversation:{h}")));
        keys
    }

    fn card_row(&self, _: i32) -> Option<Rank> {
        None
    }
}

/// A contact's page, in the order app.slint declares it: its bar (Back,
/// the title and the overflow button, in both directions), the photo, name
/// and save, then the routes, then the snackbar, declared last on the card
/// pages.
pub(crate) struct ContactPage;

impl Ranking for ContactPage {
    fn rank(&self, key: &str) -> Option<Rank> {
        if is_action(key) {
            return Some(self.action());
        }
        let route = |prefix: &str, sub: u32| {
            handle_after(key, &[prefix])
                .and_then(|h| u32::try_from(h).ok())
                .map(|h| Rank(ROWS, h, sub))
        };
        match key {
            "close-cards" => Some(Rank(PANE, 0, 0)),
            "cards-title" => Some(Rank(PANE, 1, 0)),
            "contact-options" | "contact-delete" => Some(Rank(PANE, 2, 0)),
            "contact-remove-photo" => Some(Rank(HEADER, 0, 0)),
            "contact-name" => Some(Rank(HEADER, 1, 0)),
            "contact-save" => Some(Rank(HEADER, 2, 0)),
            _ => route("route-open:", 0)
                .or_else(|| route("route-menu:", 1))
                .or_else(|| route("route-move:", 2))
                .or_else(|| route("route-remove:", 3)),
        }
    }

    fn opener(&self, key: &str) -> Option<String> {
        if key == "contact-delete" {
            return Some("contact-options".to_owned());
        }
        handle_after(key, &["route-move:", "route-remove:"])
            .map(|handle| format!("route-menu:{handle}"))
    }

    // A route's keys rank by their handle whether it is drawn or not, so
    // none of them leaves the page, and the page's other controls are
    // fixed: no row to name, and no route among the neighbours.
    fn row(&self, _: &str) -> Option<String> {
        None
    }

    fn controls(&self) -> Vec<String> {
        [
            "close-cards",
            "cards-title",
            "contact-options",
            "contact-remove-photo",
            "contact-name",
            "contact-save",
        ]
        .map(str::to_owned)
        .into()
    }

    fn card_row(&self, _: i32) -> Option<Rank> {
        None
    }
}

/// An identity's own page, in the order app.slint declares it: the app
/// bar's Back and title, the page's photo, name, key, share and alias
/// controls, the identity snackbar, and last the overflow button -- drawn
/// in the bar but declared after the page and the snackbar, so Tab and a
/// screen reader reach it after the alias's Copy and the Undo
/// (identities section 11). A dialog over the page is not on it.
pub(crate) struct OwnPage;

/// What the page declares after its snackbar: the overflow button and
/// its menu's items.
const OWN_AFTER_BAND: u8 = 2;

impl Ranking for OwnPage {
    /// Declared after the alias's Copy and before the overflow button.
    fn action(&self) -> Rank {
        Rank(HEADER, u32::MAX, 0)
    }

    fn rank(&self, key: &str) -> Option<Rank> {
        if is_action(key) {
            return Some(self.action());
        }
        let numbered = |prefix: &str, place: u32| {
            handle_after(key, &[prefix])
                .and_then(|i| u32::try_from(i).ok())
                .map(|i| Rank(HEADER, place, i))
        };
        match key {
            "close-cards" => Some(Rank(PANE, 0, 0)),
            "cards-title" => Some(Rank(PANE, 1, 0)),
            "own-options" => Some(Rank(OWN_AFTER_BAND, 0, 0)),
            "own-add-another" | "own-make-default" | "own-turn-off" | "own-turn-on"
            | "own-remove" => Some(Rank(OWN_AFTER_BAND, 0, 1)),
            "page-not-in-front" => Some(Rank(HEADER, 0, 0)),
            "page-key-missing" => Some(Rank(HEADER, 1, 0)),
            "own-choose-photo" => Some(Rank(HEADER, 2, 0)),
            "own-remove-photo" => Some(Rank(HEADER, 3, 0)),
            "own-given" => Some(Rank(HEADER, 4, 0)),
            "own-surname" => Some(Rank(HEADER, 5, 0)),
            // The line above Save after a Save that wrote nothing.
            "own-not-saved" => Some(Rank(HEADER, 5, 1)),
            "own-save" => Some(Rank(HEADER, 6, 0)),
            "own-key-fingerprint" => Some(Rank(HEADER, 7, 0)),
            "own-key-replaced" => Some(Rank(HEADER, 8, 0)),
            "own-key-path" => Some(Rank(HEADER, 9, 0)),
            "own-key-try" => Some(Rank(HEADER, 11, 0)),
            "own-key-replace" => Some(Rank(HEADER, 12, 0)),
            "own-key-progress" => Some(Rank(HEADER, 13, 0)),
            "own-key-failure" => Some(Rank(HEADER, 14, 0)),
            "own-key-refused" => Some(Rank(HEADER, 15, 0)),
            "own-key-after" => Some(Rank(HEADER, 16, 0)),
            "own-share-done" => Some(Rank(HEADER, 18, 0)),
            "page-alias-line" => Some(Rank(HEADER, 19, 0)),
            "page-alias-copy" => Some(Rank(HEADER, 20, 0)),
            _ => numbered("own-key-before:", 10).or_else(|| numbered("own-share-row:", 17)),
        }
    }

    fn opener(&self, key: &str) -> Option<String> {
        matches!(
            key,
            "own-add-another" | "own-make-default" | "own-turn-off" | "own-turn-on" | "own-remove"
        )
        .then(|| "own-options".to_owned())
    }

    // The page's keys rank whether their control is drawn or not (a
    // numbered one by its number), so none leaves it.
    fn row(&self, _: &str) -> Option<String> {
        None
    }

    fn controls(&self) -> Vec<String> {
        [
            "close-cards",
            "cards-title",
            "page-not-in-front",
            "page-key-missing",
            "own-choose-photo",
            "own-remove-photo",
            "own-given",
            "own-surname",
            "own-not-saved",
            "own-save",
            "own-key-fingerprint",
            "own-key-replaced",
            "own-key-path",
            "own-key-try",
            "own-key-replace",
            "own-key-progress",
            "own-key-failure",
            "own-key-refused",
            "own-key-after",
            "own-share-done",
            "page-alias-line",
            "page-alias-copy",
            "own-options",
        ]
        .map(str::to_owned)
        .into()
    }

    fn card_row(&self, _: i32) -> Option<Rank> {
        None
    }
}

/// The Peers page, in the order app.slint declares it: its bar, Show and
/// the list's lines, the address rows as drawn, the add page, the trust
/// blocks as drawn, Done, and the snackbar's action, declared last.
pub(crate) struct PeersPage<'a> {
    pub(crate) order: &'a Order,
}

/// The regions of Peers after the bar.
const PEERS_LIST: u8 = 2;
const PEERS_ADD: u8 = 3;
const PEERS_BLOCKS: u8 = 4;
const PEERS_DONE: u8 = 5;

/// The prefixes of an address row's controls, in the order Tab reaches them:
/// the row itself first, which is where Remove leaves focus on the row that
/// remains (`PeersFocus::Row`); a row left out of this list is a control the
/// page does not rank, and focus on it reads as outside every span.
const PEERS_ROW_KEYS: &[&str] = &[
    "row:",
    "row-trust:",
    "row-menu:",
    "row-copy:",
    "row-remove:",
];

/// The prefixes of a trust block's controls, in the order Tab reaches them.
const PEERS_BLOCK_KEYS: &[&str] = &[
    "block:",
    "block-copy:",
    "block-trust:",
    "block-later:",
    "block-problem:",
    "block-state:",
];

impl Ranking for PeersPage<'_> {
    fn rank(&self, key: &str) -> Option<Rank> {
        if is_action(key) {
            return Some(self.action());
        }
        let among = |order: &[i32], prefixes: &[&str], band: u8, width: u32| {
            let (prefix, sub) = prefixes
                .iter()
                .zip(0u32..)
                .find(|(p, _)| key.starts_with(**p))?;
            let handle = handle_after(key, &[*prefix])?;
            let at = u32::try_from(order.iter().position(|&h| h == handle)?).ok()?;
            Some(Rank(band, at * width + sub, 0))
        };
        match key {
            "close-peers" => Some(Rank(PANE, 0, 0)),
            "peers-title" => Some(Rank(PANE, 1, 0)),
            "show-my-address" => Some(Rank(HEADER, 0, 0)),
            "show-warning" => Some(Rank(HEADER, 1, 0)),
            "show-copy" => Some(Rank(HEADER, 2, 0)),
            "show-copy-peer" => Some(Rank(HEADER, 3, 0)),
            "show-problem" => Some(Rank(HEADER, 4, 0)),
            "show-retry" => Some(Rank(HEADER, 5, 0)),
            "peers-problem" => Some(Rank(HEADER, 6, 0)),
            "peers-retry" => Some(Rank(HEADER, 7, 0)),
            "add-address" => Some(Rank(HEADER, 8, 0)),
            "add-address-note" => Some(Rank(HEADER, 9, 0)),
            "trust-line" => Some(Rank(HEADER, 10, 0)),
            "trust-retry" => Some(Rank(HEADER, 11, 0)),
            "address-field" => Some(Rank(PEERS_ADD, 0, 0)),
            "scan-code" => Some(Rank(PEERS_ADD, 1, 0)),
            "open-image" => Some(Rank(PEERS_ADD, 2, 0)),
            "paste-image" => Some(Rank(PEERS_ADD, 3, 0)),
            "add-page-note" => Some(Rank(PEERS_ADD, 4, 0)),
            "open-settings" => Some(Rank(PEERS_ADD, 5, 0)),
            "add-action" => Some(Rank(PEERS_ADD, 6, 0)),
            "add-note" => Some(Rank(PEERS_ADD, 7, 0)),
            "peers-done" => Some(Rank(PEERS_DONE, 0, 0)),
            _ => among(&self.order.peer_rows, PEERS_ROW_KEYS, PEERS_LIST, 5)
                .or_else(|| among(&self.order.peer_blocks, PEERS_BLOCK_KEYS, PEERS_BLOCKS, 6)),
        }
    }

    fn opener(&self, key: &str) -> Option<String> {
        handle_after(key, &["row-copy:", "row-remove:"]).map(|handle| format!("row-menu:{handle}"))
    }

    fn row(&self, key: &str) -> Option<String> {
        if let Some(handle) = handle_after(key, PEERS_ROW_KEYS) {
            return Some(format!("row:{handle}"));
        }
        handle_after(key, PEERS_BLOCK_KEYS).map(|handle| format!("block:{handle}"))
    }

    fn controls(&self) -> Vec<String> {
        let mut keys: Vec<String> = [
            "close-peers",
            "peers-title",
            "show-my-address",
            "show-warning",
            "show-copy",
            "show-copy-peer",
            "show-problem",
            "show-retry",
            "peers-problem",
            "peers-retry",
            "add-address",
            "add-address-note",
            "trust-line",
            "trust-retry",
            "address-field",
            "scan-code",
            "open-image",
            "paste-image",
            "add-page-note",
            "open-settings",
            "add-action",
            "add-note",
            "peers-done",
        ]
        .map(str::to_owned)
        .into();
        keys.extend(
            self.order
                .peer_rows
                .iter()
                .map(|h| format!("row-trust:{h}")),
        );
        keys.extend(self.order.peer_blocks.iter().map(|h| format!("block:{h}")));
        keys
    }

    fn card_row(&self, _: i32) -> Option<Rank> {
        None
    }
}

/// For test builds (the `ui-trace` feature, which
/// `tools/checks/check_shipped_test_hooks.sh` keeps out of shipped
/// builds): the pages' rankings held against the focus keys a window's Tab
/// really visits, which a test of another crate's tree cannot reach
/// through `pub(crate)` types. The ranking claims to be "the order
/// app.slint declares", which is the order Tab walks; this is how the
/// tests hold it to that, in either direction of the window.
#[cfg(feature = "ui-trace")]
pub mod probe {
    use super::{ContactPage, ConversationPage, Order, PeersPage, Rank, Ranking as _, is_action};

    /// The page a ranking is asked of.
    #[derive(Debug, Clone, Copy)]
    pub enum Page {
        /// An open conversation, the reader over it or not.
        Conversation {
            /// Whether the reader is over the conversation.
            reader_open: bool,
        },
        /// A contact's page.
        Contact,
        /// The Peers page.
        Peers,
    }

    /// The keys of `walked`, the focus keys Tab visited on a populated
    /// Peers page, that its ranking places nowhere: the drawn rows and
    /// blocks are taken from the walk itself, handle by handle in the order
    /// first met. A key here is a control focus can be on that the span
    /// reads as outside every span, whatever the snackbar's anchor.
    #[must_use]
    pub fn unranked_on_peers<'a>(walked: &[&'a str]) -> Vec<&'a str> {
        let handles = |prefixes: &[&str]| -> Vec<i32> {
            let mut seen = Vec::new();
            for key in walked {
                if let Some(handle) = super::handle_after(key, prefixes)
                    && !seen.contains(&handle)
                {
                    seen.push(handle);
                }
            }
            seen
        };
        let order = Order {
            peer_rows: handles(super::PEERS_ROW_KEYS),
            peer_blocks: handles(super::PEERS_BLOCK_KEYS),
            ..Order::default()
        };
        walked
            .iter()
            .copied()
            .filter(|key| PeersPage { order: &order }.rank(key).is_none())
            .collect()
    }

    /// Whether `walked`, focus keys in the order Tab visited them, rank
    /// strictly ascending on `page`; a key the page does not rank is left
    /// out, and an empty answer for every key is an error. `Err` names the
    /// first two keys that stand the wrong way round.
    ///
    /// # Errors
    /// The keys that rank out of order, or that nothing ranks.
    pub fn ascends(page: Page, walked: &[&str]) -> Result<(), String> {
        let order = Order::default();
        let rank = |key: &str| -> Option<Rank> {
            if is_action(key) {
                return None;
            }
            match page {
                Page::Conversation { reader_open } => ConversationPage {
                    order: &order,
                    reader_open,
                    channel: false,
                }
                .rank(key),
                Page::Contact => ContactPage.rank(key),
                Page::Peers => PeersPage { order: &order }.rank(key),
            }
        };
        let ranked: Vec<(&str, Rank)> = walked
            .iter()
            .filter_map(|key| rank(key).map(|r| (*key, r)))
            .collect();
        if ranked.len() < 2 {
            return Err(format!("{page:?} ranks fewer than two of {walked:?}"));
        }
        for pair in ranked.windows(2) {
            if pair[0].1 >= pair[1].1 {
                return Err(format!(
                    "{page:?}: {} ({:?}) is walked before {} ({:?})",
                    pair[0].0, pair[0].1, pair[1].0, pair[1].1
                ));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// [`in_span`] with no memory of an anchor that left, which a test of
    /// one look does not need.
    fn span(anchor: &mut Anchor, focus: &str, page: &dyn Ranking) -> bool {
        in_span(anchor, &mut None, focus, page)
    }

    /// Menu items with the control that opens each.
    type Items<'a> = &'a [(&'a str, &'a str)];

    /// A page whose controls are ranked by a table: the controls with
    /// their places, the menu items with the control that opens each (a
    /// menu item has no place of its own), the controls that are one row's,
    /// and where its snackbar's action is declared.
    struct Table {
        controls: &'static [(&'static str, u32)],
        menus: &'static [(&'static str, &'static str)],
        rows: &'static [(&'static str, &'static str)],
        action: Rank,
    }

    impl Ranking for Table {
        fn rank(&self, key: &str) -> Option<Rank> {
            if is_action(key) {
                return Some(self.action());
            }
            self.controls
                .iter()
                .find(|(k, _)| *k == key)
                .map(|(_, at)| Rank(ROWS, *at, 0))
        }
        fn action(&self) -> Rank {
            self.action
        }
        fn opener(&self, key: &str) -> Option<String> {
            let (_, opener) = self.menus.iter().find(|(item, _)| *item == key)?;
            Some((*opener).to_owned())
        }
        fn row(&self, key: &str) -> Option<String> {
            let (_, row) = self.rows.iter().find(|(k, _)| *k == key)?;
            Some((*row).to_owned())
        }
        fn controls(&self) -> Vec<String> {
            self.controls.iter().map(|(k, _)| (*k).to_owned()).collect()
        }
        fn card_row(&self, _: i32) -> Option<Rank> {
            None
        }
    }

    const MENUS: &[(&str, &str)] = &[
        ("menu", "c"),
        ("menu-a", "a"),
        ("menu-b", "b"),
        ("menu-gone", "ghost"),
    ];

    /// `b` and its link are one row, whose menu holds `menu-b`.
    const ROW_B: &[(&str, &str)] = &[("b", "row-b"), ("b-link", "row-b")];

    const PAGE: Table = Table {
        controls: &[("a", 1), ("b", 2), ("b-link", 2), ("c", 3), ("d", 4)],
        menus: MENUS,
        rows: ROW_B,
        action: LAST,
    };

    /// [`PAGE`] with `b`'s row removed.
    const PAGE_NO_B: Table = Table {
        controls: &[("a", 1), ("c", 3), ("d", 4)],
        menus: MENUS,
        rows: ROW_B,
        action: LAST,
    };

    /// The same page with its snackbar declared between `b` and `c`.
    const MIDDLE: Table = Table {
        controls: PAGE.controls,
        menus: MENUS,
        rows: ROW_B,
        action: Rank(ROWS, 2, 1),
    };

    /// A page whose snackbar is declared early, with two controls between
    /// it and the last one, `d`.
    const LATE: Table = Table {
        controls: &[("a", 1), ("b", 2), ("c", 3), ("e", 4), ("d", 5)],
        menus: &[],
        rows: &[],
        action: Rank(ROWS, 2, 1),
    };

    /// [`LATE`] with `d` removed.
    const LATE_NO_D: Table = Table {
        controls: &[("a", 1), ("b", 2), ("c", 3), ("e", 4)],
        menus: &[],
        rows: &[],
        action: Rank(ROWS, 2, 1),
    };

    /// [`MIDDLE`] with `b`'s row removed.
    const MIDDLE_NO_B: Table = Table {
        controls: PAGE_NO_B.controls,
        menus: MENUS,
        rows: ROW_B,
        action: Rank(ROWS, 2, 1),
    };

    /// The span is the stretch between the anchor and the action, both
    /// included, whichever comes first: an anchor before the action spans
    /// forward to it, one after it spans back to it, and a control beyond
    /// the anchor on the far side is outside. Mutations: the old
    /// `at >= from` rule (fails the anchor-after case and the far side);
    /// the span's ends excluded.
    #[test]
    fn the_span_is_between_the_anchor_and_the_action_whichever_is_first() {
        let spans = |anchor: &str| {
            let mut taken = Anchor::Key(anchor.into());
            ["a", "b", "undo", "c", "d"]
                .into_iter()
                .filter(|k| span(&mut taken, k, &MIDDLE))
                .collect::<Vec<_>>()
        };
        assert_eq!(spans("a"), ["a", "b", "undo"], "anchor before the action");
        assert_eq!(spans("b"), ["b", "undo"], "the control just before it");
        assert_eq!(spans("c"), ["undo", "c"], "anchor after the action");
        assert_eq!(spans("d"), ["undo", "c", "d"], "further after it");
        // The action itself as the anchor: the action alone.
        assert_eq!(spans("undo"), ["undo"]);
    }

    /// Nothing focused as the snackbar appears, on a page whose action is
    /// declared in the middle: the action alone, neither side's controls.
    /// Mutation: an empty focus anchored at the page's start or end.
    #[test]
    fn nothing_focused_is_the_action_alone_in_the_middle_of_a_page() {
        let mut anchor = Anchor::Untaken;
        assert!(!span(&mut anchor, "", &MIDDLE));
        assert_eq!(anchor, Anchor::Alone);
        assert!(!span(&mut anchor, "b", &MIDDLE));
        assert!(!span(&mut anchor, "c", &MIDDLE));
        assert!(span(&mut anchor, "undo", &MIDDLE));
    }

    fn secs(n: u64) -> Duration {
        Duration::from_secs(n)
    }

    /// The anchor is the control focus is on when first looked at; the
    /// span runs from it to the action, so a later control is inside and
    /// an earlier one outside. Mutation: every control ranked inside.
    #[test]
    fn the_span_runs_from_the_anchor_to_the_action() {
        let mut anchor = Anchor::Untaken;
        assert!(span(&mut anchor, "b", &PAGE));
        assert_eq!(anchor, Anchor::Key("b".into()));
        assert!(span(&mut anchor, "c", &PAGE));
        assert!(span(&mut anchor, "b", &PAGE), "the anchor itself");
        assert!(span(&mut anchor, "undo", &PAGE), "the action");
        assert!(!span(&mut anchor, "a", &PAGE), "before the anchor");
        assert!(!span(&mut anchor, "elsewhere", &PAGE), "off the page");
        assert!(!span(&mut anchor, "", &PAGE), "nothing focused");
    }

    /// Nothing focused as it appears: the action alone. Mutation: an
    /// empty focus taken as the span's start.
    #[test]
    fn nothing_focused_makes_the_action_the_span() {
        let mut anchor = Anchor::Untaken;
        assert!(!span(&mut anchor, "", &PAGE));
        assert_eq!(anchor, Anchor::Alone);
        assert!(!span(&mut anchor, "d", &PAGE));
        assert!(span(&mut anchor, "channel-snack-action", &PAGE));
    }

    /// Rule 1a, an anchor that leaves the page with focus on a control
    /// that left with it: the anchor itself, another control of its row, or
    /// an item of a menu opened from either. It is taken again from the
    /// next focus that ranks (`d`, not the control nearest to it, `c`).
    /// Mutations: the anchor replaced by its neighbour whatever focus is
    /// on; the row not remembered (fails `b-link`); the menu item not seen
    /// through its opener (fails `menu-b`).
    #[test]
    fn focus_that_left_with_the_anchor_leaves_it_to_be_taken_from_the_next_focus() {
        for gone in ["b", "b-link", "menu-b"] {
            let mut anchor = Anchor::Key("b".into());
            assert!(span(&mut anchor, "b", &PAGE), "control: {gone}");
            span(&mut anchor, gone, &PAGE_NO_B);
            assert_eq!(anchor, Anchor::Untaken, "{gone}");
            assert!(span(&mut anchor, "d", &PAGE_NO_B), "{gone}");
            assert_eq!(anchor, Anchor::Key("d".into()), "{gone}");
        }
    }

    /// Rule 1b, with focus anywhere else or nowhere: the anchor is the
    /// nearest control on the action's side that is still there, and the
    /// leaving by itself puts no focus in or out of the span. Mutations:
    /// the anchor taken again from focus (the old rule: fails `a`, which
    /// would become the anchor); the replacement the action alone (fails
    /// `c`); the replacement the far end of the page.
    #[test]
    fn an_anchor_that_left_is_replaced_by_the_nearest_control_toward_the_action() {
        for focus in ["a", "c", "d", "undo", "menu", "menu-a", "", "elsewhere"] {
            let mut anchor = Anchor::Key("b".into());
            let mut origin = None;
            let was = in_span(&mut anchor, &mut origin, focus, &PAGE);
            let now = in_span(&mut anchor, &mut origin, focus, &PAGE_NO_B);
            assert_eq!(anchor, Anchor::Key("c".into()), "focus on {focus:?}");
            assert_eq!(was, now, "focus on {focus:?}: neither in nor out");
        }
        // After the action, the nearest toward it is the one before.
        let mut anchor = Anchor::Key("d".into());
        let mut origin = None;
        assert!(span(&mut anchor, "d", &LATE));
        assert!(!in_span(&mut anchor, &mut origin, "b", &LATE_NO_D));
        assert_eq!(anchor, Anchor::Key("e".into()), "not c, which is further");
    }

    /// The anchor that was the last control before the action leaves: the
    /// span is the snackbar alone. Mutation: the anchor untaken.
    #[test]
    fn the_last_control_before_the_action_leaving_leaves_the_action_alone() {
        let mut anchor = Anchor::Key("b".into());
        let mut origin = None;
        assert!(in_span(&mut anchor, &mut origin, "b", &MIDDLE));
        assert!(!in_span(&mut anchor, &mut origin, "c", &MIDDLE_NO_B));
        assert_eq!(anchor, Anchor::Alone);
        assert!(!in_span(&mut anchor, &mut origin, "a", &MIDDLE_NO_B));
        assert!(in_span(&mut anchor, &mut origin, "undo", &MIDDLE_NO_B));
    }

    /// The time: the leaving of the anchor neither starts nor stops it. A
    /// deadline running with focus outside goes on from where it was (not
    /// restarted by the replacement), and focus inside holds as long as it
    /// did. Mutations: the anchor taken again from focus (focus on `a`
    /// would become the span and clear the deadline); the deadline reset
    /// as the anchor is replaced.
    #[test]
    fn the_anchor_leaving_neither_starts_nor_stops_the_time() {
        let t0 = Instant::now();
        let mut wait = SnackWait::new(1, 6_000, t0, Anchor::Key("b".into()));
        assert!(!wait.poll(t0, "a", false, &PAGE), "outside from the start");
        assert!(!wait.poll(t0 + secs(3), "a", false, &PAGE_NO_B));
        assert!(!wait.poll(t0 + secs(5), "a", false, &PAGE_NO_B));
        assert!(
            wait.poll(t0 + secs(6), "a", false, &PAGE_NO_B),
            "6 s in all"
        );

        let mut wait = SnackWait::new(1, 6_000, t0, Anchor::Key("b".into()));
        assert!(!wait.poll(t0, "c", false, &PAGE), "inside");
        assert!(!wait.poll(t0 + secs(40), "c", false, &PAGE_NO_B), "still");
        assert!(!wait.poll(t0 + secs(41), "a", false, &PAGE_NO_B), "out now");
        assert!(
            wait.poll(t0 + secs(47), "a", false, &PAGE_NO_B),
            "6 s later"
        );
    }

    /// Rule 2: an anchor that comes back while the snackbar shows is the
    /// anchor again, from where it was replaced by either rule, and `c`
    /// (the replacement) after it is then in the span as `b` is. Focus
    /// is on `c`, then `a`, as `b` comes back, so only the remembered key
    /// can make `b` the anchor again: under rule 1a `c` took the anchor
    /// from focus, and `a` is outside the span.
    /// Mutations: the original key not remembered; remembered only after
    /// rule 1b.
    #[test]
    fn an_anchor_that_comes_back_is_the_anchor_again() {
        for (focus, rule) in [("a", "1b"), ("b-link", "1a")] {
            let mut anchor = Anchor::Key("b".into());
            let mut origin = None;
            in_span(&mut anchor, &mut origin, "a", &PAGE);
            in_span(&mut anchor, &mut origin, focus, &PAGE_NO_B);
            assert_ne!(anchor, Anchor::Key("b".into()), "control: left, {rule}");
            assert!(in_span(&mut anchor, &mut origin, "c", &PAGE_NO_B), "{rule}");
            assert_eq!(anchor, Anchor::Key("c".into()), "control: c, {rule}");
            assert!(
                !in_span(&mut anchor, &mut origin, "a", &PAGE),
                "back, focus outside, {rule}"
            );
            assert_eq!(anchor, Anchor::Key("b".into()), "back, {rule}");
            assert!(in_span(&mut anchor, &mut origin, "b", &PAGE), "{rule}");
            assert!(!in_span(&mut anchor, &mut origin, "a", &PAGE), "{rule}");
            assert_eq!(origin, None, "{rule}: kept no longer");
        }
    }

    /// Rule 3: focus on a menu item is focus on the control that opened
    /// its menu, in or out of the span by where that control stands, and
    /// the opener as the first focus is the anchor. An item whose opener
    /// is gone is held, taking no anchor, as the menu that chose the
    /// action closes. Mutations: the item judged by its own key; the item
    /// taken as the anchor; the hold dropped.
    #[test]
    fn a_menu_item_counts_as_focus_on_the_control_that_opened_its_menu() {
        let mut anchor = Anchor::Key("b".into());
        assert!(span(&mut anchor, "menu-b", &PAGE), "opened from the anchor");
        assert!(span(&mut anchor, "menu", &PAGE), "opened after it");
        assert!(!span(&mut anchor, "menu-a", &PAGE), "opened before it");

        let mut anchor = Anchor::Untaken;
        assert!(span(&mut anchor, "menu", &PAGE));
        assert_eq!(anchor, Anchor::Key("c".into()), "the opener");

        let mut anchor = Anchor::Untaken;
        assert!(span(&mut anchor, "menu-gone", &PAGE), "held");
        assert_eq!(anchor, Anchor::Untaken);
        assert!(span(&mut anchor, "c", &PAGE));
        assert_eq!(anchor, Anchor::Key("c".into()));
    }

    /// A message row that leaves a conversation, through the page's own
    /// ranking: messages 10 to 13, `item:11` the anchor. Focus on the
    /// composer (after the Undo), a row further down or the header: the
    /// next row is the anchor, and the span keeps its place. Focus on the
    /// row's controls or its menu: untaken. The last row before the Undo
    /// leaving: the Undo alone. Mutation: the row's keys not mapped to
    /// the row (fails `link:11:0`). A message menu's item ranks as its
    /// row does, so its opener is held by
    /// `every_menu_item_maps_to_the_control_that_opens_its_menu`, not here.
    #[test]
    fn a_message_row_that_leaves_a_conversation_is_replaced_by_the_next_row() {
        let with = Order {
            messages: vec![10, 11, 12, 13],
            ..Order::default()
        };
        let without = Order {
            messages: vec![10, 12, 13],
            ..Order::default()
        };
        let start = |focus: &str| {
            let mut anchor = Anchor::Key("item:11".into());
            let mut origin = None;
            in_span(&mut anchor, &mut origin, focus, &conversation_page(&with));
            (anchor, origin)
        };
        let after = |focus: &str| {
            let (mut anchor, mut origin) = start("item:11");
            let inside = in_span(
                &mut anchor,
                &mut origin,
                focus,
                &conversation_page(&without),
            );
            (anchor, inside)
        };
        // Focus on the composer, a row further down, a header control.
        for (focus, inside) in [
            ("composer", false),
            ("item:13", true),
            ("header-title", false),
        ] {
            let (anchor, now) = after(focus);
            assert_eq!(anchor, Anchor::Key("item:12".into()), "{focus}");
            assert_eq!(now, inside, "{focus}");
        }
        // Focus on the row's link, or on its menu: taken from the next focus.
        for focus in ["item:11", "link:11:0", "action:11:1", "source:11"] {
            assert_eq!(after(focus).0, Anchor::Untaken, "{focus}");
        }
        // The row's menu opened from another row is that row's.
        assert_eq!(after("action:13:1").0, Anchor::Key("item:12".into()));
        assert!(after("action:13:1").1);
        // The last row before the Undo, leaving: the Undo alone.
        let last = Order {
            messages: vec![10, 11],
            ..Order::default()
        };
        let gone = Order {
            messages: vec![10],
            ..Order::default()
        };
        let mut anchor = Anchor::Key("item:11".into());
        let mut origin = None;
        in_span(
            &mut anchor,
            &mut origin,
            "composer",
            &conversation_page(&last),
        );
        in_span(
            &mut anchor,
            &mut origin,
            "composer",
            &conversation_page(&gone),
        );
        assert_eq!(anchor, Anchor::Alone);
    }

    /// Rows that leave together, the anchor's and the one after it (a
    /// trim of the held window takes several): the replacement is the
    /// nearest control that is still there. Mutation: the nearest one
    /// taken whether it ranks or not.
    #[test]
    fn rows_that_leave_together_are_skipped_for_the_nearest_that_is_left() {
        let with = Order {
            messages: vec![10, 11, 12, 13],
            ..Order::default()
        };
        let trimmed = Order {
            messages: vec![10, 13],
            ..Order::default()
        };
        let mut anchor = Anchor::Key("item:11".into());
        let mut origin = None;
        for (focus, order) in [("item:13", &with), ("item:13", &trimmed)] {
            assert!(in_span(
                &mut anchor,
                &mut origin,
                focus,
                &conversation_page(order)
            ));
        }
        assert_eq!(anchor, Anchor::Key("item:13".into()));
    }

    /// The clock: outside the span the full time runs from the moment
    /// focus left it and starts again in full on the next exit; the
    /// pointer on the snackbar holds it; two minutes close it whatever
    /// focus and the pointer do. Mutations: the deadline never cleared; the pointer
    /// ignored; the cap dropped.
    #[test]
    fn the_time_runs_outside_the_span_and_starts_again_in_full() {
        let t0 = Instant::now();
        let mut wait = SnackWait::new(1, 6_000, t0, Anchor::Key("c".into()));
        assert!(!wait.poll(t0, "c", false, &PAGE));
        assert!(!wait.poll(t0 + secs(30), "d", false, &PAGE), "in the span");
        // Out at 30 s; back in at 34 s; out again at 40 s.
        assert!(!wait.poll(t0 + secs(30), "a", false, &PAGE));
        assert!(!wait.poll(t0 + secs(34), "c", false, &PAGE));
        assert!(!wait.poll(t0 + secs(40), "a", false, &PAGE));
        assert!(!wait.poll(t0 + secs(45), "a", false, &PAGE), "5 s of 6");
        assert!(wait.poll(t0 + secs(46), "a", false, &PAGE), "6 s");

        let mut wait = SnackWait::new(1, 6_000, t0, Anchor::Key("c".into()));
        assert!(!wait.poll(t0, "a", true, &PAGE));
        assert!(!wait.poll(t0 + secs(60), "a", true, &PAGE), "pointer held");
        assert!(!wait.poll(t0 + secs(61), "a", false, &PAGE), "left at 61");
        assert!(!wait.poll(t0 + secs(66), "a", false, &PAGE));
        assert!(wait.poll(t0 + secs(67), "a", false, &PAGE));

        let mut wait = SnackWait::new(1, 6_000, t0, Anchor::Key("c".into()));
        assert!(!wait.poll(t0 + secs(119), "a", true, &PAGE));
        assert!(wait.poll(t0 + secs(120), "c", true, &PAGE), "the cap");
    }

    /// Peers' held action (add-a-peer section 5.2): held, nothing closes
    /// it by time, its timeout already running and its two minutes passed
    /// included; released, the timeout runs in full from the release and
    /// the two minutes count from it. Mutations: the hold ignored; the cap
    /// left counted from its appearing; the timeout resumed with what was
    /// left of it.
    #[test]
    fn the_held_time_starts_again_in_full_with_its_two_minutes() {
        let t0 = Instant::now();
        let mut wait = SnackWait::new(1, 6_000, t0, Anchor::Key("c".into()));
        assert!(!wait.poll(t0, "c", false, &PAGE));
        // Out of the span at 1 s: 3 s of its 6 run, then it is held.
        assert!(!wait.poll(t0 + secs(1), "a", false, &PAGE));
        assert!(!wait.poll(t0 + secs(4), "a", false, &PAGE));
        wait.hold(true, t0 + secs(4));
        assert!(!wait.poll(t0 + secs(8), "a", false, &PAGE), "past 6 s");
        assert!(!wait.poll(t0 + secs(130), "a", false, &PAGE), "past 2 min");
        let free = t0 + secs(130);
        wait.hold(false, free);
        assert!(!wait.poll(free + secs(5), "a", false, &PAGE), "5 s of 6");
        assert!(wait.poll(free + secs(6), "a", false, &PAGE), "6 s");

        let mut wait = SnackWait::new(1, 6_000, t0, Anchor::Key("c".into()));
        wait.hold(true, t0 + secs(100));
        wait.hold(false, t0 + secs(130));
        assert!(!wait.poll(t0 + secs(130), "c", false, &PAGE), "in the span");
        assert!(
            !wait.poll(t0 + secs(249), "c", false, &PAGE),
            "119 s from the release"
        );
        assert!(
            wait.poll(t0 + secs(250), "c", false, &PAGE),
            "two minutes from the release"
        );
    }

    /// An Accept's row anchor: the card rows' own ranking decides.
    #[test]
    fn a_row_anchor_with_no_row_drawn_is_the_action_alone() {
        let mut anchor = Anchor::Row(None);
        assert!(!span(&mut anchor, "c", &PAGE));
        assert!(span(&mut anchor, "undo", &PAGE));
    }

    fn conversation_page(order: &Order) -> ConversationPage<'_> {
        ConversationPage {
            order,
            reader_open: false,
            channel: false,
        }
    }

    fn conversation() -> Order {
        Order {
            messages: vec![10, 11, 12, 13],
            card_after: vec![-1, 11, 11],
            ..Order::default()
        }
    }

    /// The old Accept span, through the new ranking: whether `focus` is
    /// at or after the card row `row`.
    fn after_row(focus: &str, row: Option<i32>, order: &Order) -> bool {
        span(&mut Anchor::Row(row), focus, &conversation_page(order))
    }

    /// Contact-cards design 5.4.2: the span runs from the confirmation row
    /// through every card row after it, a proposal's "Open your contact"
    /// link included, whose key carries its note's place after the
    /// handle. Mutation: the link's prefix missing, or its handle read
    /// with the note's place attached.
    #[test]
    fn a_proposal_link_after_the_confirmation_row_is_in_its_span() {
        let order = Order {
            card_after: vec![-1, -1, -1, -1],
            ..Order::default()
        };
        assert!(after_row("proposal-contact:3:1", Some(2), &order));
        assert!(after_row("proposal-contact:2:0", Some(2), &order));
        assert!(
            !after_row("proposal-contact:1:0", Some(2), &order),
            "before it"
        );
        assert!(after_row("proposal-copy:3", Some(2), &order), "control");
        assert!(!after_row("proposal-contact:3:1", None, &order));
        // A card's menu items are the card's controls.
        assert!(after_row("card-menu-accept:3", Some(2), &order), "its menu");
        assert!(after_row("card-menu-copy:2", Some(2), &order));
        assert!(
            !after_row("card-menu-decline:1", Some(2), &order),
            "before it"
        );
    }

    /// The span's "any message ... after it": the confirmation row drawn
    /// after message 11, a message after it -- its item, a link in it, its
    /// source -- is in the span, and one at or before 11 is not; a row
    /// before every message has them all after it. Mutations: messages
    /// never in the span; every message in it.
    #[test]
    fn a_message_after_the_confirmation_row_is_in_its_span() {
        let order = conversation();
        assert!(after_row("item:12", Some(1), &order));
        assert!(after_row("link:13:0", Some(1), &order));
        assert!(after_row("source:12", Some(1), &order));
        // Its menu's actions too, as its Show source is.
        assert!(after_row("action:12:0", Some(1), &order), "a menu action");
        assert!(!after_row("action:11:0", Some(1), &order), "one before it");
        assert!(!after_row("item:11", Some(1), &order), "the one before it");
        assert!(!after_row("item:10", Some(1), &order));
        assert!(
            after_row("item:10", Some(0), &order),
            "all after a row before them"
        );
        assert!(!after_row("item:12", None, &order));
    }

    /// A window mark after the confirmation row is in the Accept
    /// snackbar's span, one before it is not: a line above a later
    /// message, a gap's Try again above a later card, a mark at the end;
    /// not the top's marks, a mark above the row itself, or one above an
    /// earlier message (contact-cards 5.4.2 as ux-designer's REPLY
    /// 01a18cfd reads it). Mutation: marks never in the span.
    #[test]
    fn a_window_mark_after_the_confirmation_row_is_in_its_span() {
        let marks = [
            ("earlier-unread:l1", (1, 12)),
            ("mark-action:u2", (2, 2)),
            ("read-not-shown:3:-1", (3, -1)),
            ("earlier-unread:t", (0, -1)),
            ("mark-action:l3", (2, 1)),
            ("read-not-shown:1:11", (1, 11)),
        ];
        let order = Order {
            card_after: vec![-1, 11, 11],
            marks: marks.iter().map(|(k, at)| ((*k).to_owned(), *at)).collect(),
            ..conversation()
        };
        assert!(after_row("earlier-unread:l1", Some(1), &order));
        assert!(after_row("mark-action:u2", Some(1), &order));
        assert!(after_row("read-not-shown:3:-1", Some(1), &order));
        assert!(!after_row("earlier-unread:t", Some(1), &order), "the top");
        assert!(
            !after_row("mark-action:l3", Some(1), &order),
            "above the row itself"
        );
        assert!(
            !after_row("read-not-shown:1:11", Some(1), &order),
            "above an earlier message"
        );
    }

    /// A conversation's reading order, region by region, in app.slint's
    /// declaration order: the Chats pane, the header's controls, the
    /// notices, the rows, the snackbar's action (declared after the rows
    /// and before the line and the composer), the line and composer.
    /// Mutations: two regions swapped; the action ranked after Send.
    #[test]
    fn a_conversation_is_ranked_in_its_reading_order() {
        let order = Order {
            list: vec![4],
            marks: [("read-not-shown:3:-1".to_owned(), (3, -1))].into(),
            ..conversation()
        };
        let page = conversation_page(&order);
        let keys = [
            "conversations-heading",
            "identity-switch",
            "app-options",
            "no-reach-peers",
            "conversation:4",
            "back-to-list",
            "header-title",
            "more-options",
            "notice",
            "migrated-details",
            "unlock-details",
            "item:10",
            "item:11",
            "proposal-accept:1",
            "item:12",
            "read-not-shown:3:-1",
            "undo",
            "channel-line",
            "composer",
            "send",
        ];
        ascending(&page, &keys);
        // The empty conversation's offer, after the rows and before the
        // snackbar's action (it never stands beside an end mark).
        ascending(&page, &["item:12", "share-offer", "undo", "composer"]);
        assert_eq!(page.rank("channel-snack-action"), page.rank("undo"));
        assert_eq!(page.rank("item:99"), None, "a row no longer drawn");
        // The notice card reports "notice" (NoticeCard's default
        // action-key), never the focus target's name.
        assert_eq!(page.rank("pane-notice"), None);
        assert_eq!(ChatsList(&order).rank("pane-notice"), None);
        assert_eq!(page.rank("conversation:9"), None, "a row not on the list");
        assert_eq!(page.rank("peers-title"), None, "another page's");
        assert_eq!(page.opener("app-peers").as_deref(), Some("app-options"));
        assert_eq!(page.opener("app-options"), None);
    }

    /// The header's and the reader's bars are declared once, Back, the
    /// title, the overflow; Back, Show source, Copy, in both directions
    /// (the `bar_tab_order_*` tests walk the real window's Tab in each and
    /// hold `probe::ascends` to it). The
    /// reader's controls and its own snackbar instance stand in the
    /// conversation's place while it is open. Mutations: the bars' order
    /// swapped; the reader's action ranked as the conversation's.
    #[test]
    fn a_conversations_header_and_reader_follow_the_tree() {
        let order = conversation();
        let page = |reader_open| ConversationPage {
            order: &order,
            reader_open,
            channel: false,
        };
        let header = ["back-to-list", "header-title", "more-options"];
        ascending(&page(false), &header);
        let reader = [
            "reader-back",
            "reader-source",
            "reader-copy",
            "reader-link:0",
            "reader-link:1",
            "undo",
        ];
        ascending(&page(true), &reader);
        assert_eq!(
            page(true).rank("reader-copy").map(|r| r.0),
            Some(CONV_READER)
        );
        assert!(
            page(true).rank("undo") > page(true).rank("reader-link:9"),
            "the reader's action is after its links"
        );
        assert!(
            page(false).rank("undo") < page(false).rank("composer"),
            "the conversation's is before the composer"
        );
    }

    /// The channel's snackbar has no instance over the reader, so with
    /// the reader open focus in it is outside the span and the time runs.
    /// Mutation: the channel's page ranked as the model's, with the
    /// reader's action.
    #[test]
    fn a_channel_snackbar_does_not_wait_on_focus_in_the_reader() {
        let order = conversation();
        let page = ConversationPage {
            order: &order,
            reader_open: true,
            channel: true,
        };
        let mut anchor = Anchor::Key("more-options".into());
        assert!(span(&mut anchor, "more-options", &page));
        assert!(!span(&mut anchor, "reader-back", &page));
        assert_eq!(page.action(), Rank(CONV_BELOW, 0, 1));
    }

    /// A channel snackbar that appears while the reader is open takes no
    /// anchor there: the reader's keys rank nowhere for it, so its time
    /// runs and the anchor waits for a control of the conversation.
    /// Mutation: the channel page's `reader-*` keys ranked as the reader's
    /// (the anchor taken at `reader-back`, which would hold the hidden
    /// snackbar and, once the reader closes, the composer and Send too).
    #[test]
    fn a_channel_snackbar_first_seen_in_the_reader_takes_no_anchor_there() {
        let order = conversation();
        let page = ConversationPage {
            order: &order,
            reader_open: true,
            channel: true,
        };
        let mut anchor = Anchor::Untaken;
        assert!(!span(&mut anchor, "reader-back", &page));
        assert_eq!(anchor, Anchor::Untaken);
    }

    /// The Chats list and a contact's page, each in its drawn order.
    #[test]
    fn the_list_and_a_contact_page_are_ranked_in_their_order() {
        let order = Order {
            list: vec![7, 3, 9],
            ..Order::default()
        };
        let list = ChatsList(&order);
        let keys = [
            "conversations-heading",
            "app-options",
            "conversation:7",
            "conversation:3",
            "conversation:9",
            "rows-not-shown",
            "undo",
        ];
        let ranks: Vec<_> = keys.iter().map(|k| list.rank(k)).collect();
        assert!(ranks.iter().all(Option::is_some), "{ranks:?}");
        assert!(ranks.windows(2).all(|w| w[0] < w[1]), "{ranks:?}");
        // The narrow list's notices, between the network line and the rows.
        ascending(
            &list,
            &[
                "no-reach-peers",
                "notice",
                "migrated-details",
                "unlock-details",
                "conversation:7",
            ],
        );
        let keys = [
            "close-cards",
            "cards-title",
            "contact-options",
            "contact-remove-photo",
            "contact-name",
            "contact-save",
            "route-open:0",
            "route-menu:0",
            "route-open:1",
            "undo",
        ];
        ascending(&ContactPage, &keys);
    }

    /// Whether `keys` are ranked, each later than the one before.
    fn ascending(page: &dyn Ranking, keys: &[&str]) {
        let ranks: Vec<_> = keys.iter().map(|k| page.rank(k)).collect();
        assert!(ranks.iter().all(Option::is_some), "{ranks:?}");
        assert!(ranks.windows(2).all(|w| w[0] < w[1]), "{ranks:?}");
    }

    /// An identity's own page in app.slint's declaration order: the bar's
    /// Back and title, the page, the identity snackbar's action, then the
    /// overflow button and its menu's items, which are declared after the
    /// snackbar though drawn in the bar; a dialog's controls and another
    /// page's are not on it; Chats' pane has the switch between the title
    /// and the options. Mutations: own-options ranked in the bar; the
    /// action ranked last; the dialog's keys ranked; two regions swapped.
    #[test]
    fn an_identitys_own_page_and_chats_pane_are_ranked_in_their_order() {
        let own = OwnPage;
        ascending(
            &own,
            &[
                "close-cards",
                "cards-title",
                "own-choose-photo",
                "own-given",
                "own-not-saved",
                "own-save",
                "own-key-fingerprint",
                "own-key-before:0",
                "own-key-before:1",
                "own-key-try",
                "own-share-row:0",
                "own-share-done",
                "page-alias-copy",
                "identity-change-undo",
                "own-options",
                "own-turn-off",
            ],
        );
        for off in [
            "id-remove-confirm",
            "identity-dialog-keep",
            "item:3",
            "undo",
        ] {
            let rank = own.rank(off);
            assert_eq!(rank.is_some(), off == "undo", "{off}");
        }
        assert_eq!(own.opener("own-remove").as_deref(), Some("own-options"));
        assert_eq!(own.opener("own-options"), None);
        let order = Order {
            list: vec![5, 2],
            ..Order::default()
        };
        ascending(
            &ChatsList(&order),
            &[
                "conversations-heading",
                "identity-switch",
                "app-options",
                "no-reach-peers",
                "conversation:5",
                "conversation:2",
                "rows-not-shown",
                "identity-switch-back",
            ],
        );
    }

    /// Peers in app.slint's order, its rows and blocks as drawn, a row's
    /// Trust, menu, then the menu's items; a handle no longer drawn, a
    /// dialog's control and another page's keys are not on it.
    /// Mutations: rows ranked by handle instead of drawn place; the
    /// blocks before the add page.
    #[test]
    fn peers_is_ranked_in_its_order_with_rows_and_blocks_as_drawn() {
        let order = Order {
            peer_rows: vec![9, 4],
            peer_blocks: vec![7, 3],
            ..Order::default()
        };
        let page = PeersPage { order: &order };
        ascending(
            &page,
            &[
                "close-peers",
                "peers-title",
                "show-my-address",
                "peers-retry",
                "add-address",
                "row:9",
                "row-trust:9",
                "row-menu:9",
                "row-copy:9",
                "row-remove:9",
                "row:4",
                "row-trust:4",
                "row-menu:4",
                "address-field",
                "add-action",
                "add-note",
                "block:7",
                "block-trust:7",
                "block-later:7",
                "block-state:7",
                "block:3",
                "peers-done",
                "peers-snack-action",
            ],
        );
        for off in ["row-menu:1", "block:1", "conversation:4", "identity-switch"] {
            assert_eq!(page.rank(off), None, "{off}");
        }
        assert_eq!(page.opener("row-remove:4").as_deref(), Some("row-menu:4"));
        assert_eq!(page.opener("row-menu:4"), None);
    }

    /// Every menu of app.slint, item by item: the control that opens it,
    /// which is a control of the page, and where an item that ranks stands
    /// as that control does. The app menu's items stand at its button, the
    /// header's at "More options", a row's at its row, a card's at its
    /// card, the identity's, the contact's and Peers' at their buttons.
    /// Mutations: an item left out (its opener is `None`); an item mapped
    /// to another page's opener.
    #[test]
    fn every_menu_item_maps_to_the_control_that_opens_its_menu() {
        let order = Order {
            messages: vec![10, 11],
            card_after: vec![-1, 11, 11],
            list: vec![4],
            peer_rows: vec![4],
            ..Order::default()
        };
        let conversation = conversation_page(&order);
        let chats = ChatsList(&order);
        let peers = PeersPage { order: &order };
        let pages: [(&dyn Ranking, Items<'_>); 5] = [
            (
                &conversation,
                &[
                    ("action:11:0", "item:11"),
                    ("action:11:3", "item:11"),
                    ("read-item:11", "item:11"),
                    ("copy-item:11", "item:11"),
                    ("source:11", "item:11"),
                    ("card-menu-accept:1", "proposal-copy:1"),
                    ("card-menu-decline:1", "proposal-copy:1"),
                    ("card-menu-copy:2", "proposal-copy:2"),
                    ("hide-conversation", "more-options"),
                    ("share-card", "more-options"),
                    ("details", "more-options"),
                    ("leave-channel", "more-options"),
                    ("app-join", "app-options"),
                    ("app-trust", "app-options"),
                    ("app-peers", "app-options"),
                    ("app-contacts", "app-options"),
                    ("app-own-card", "app-options"),
                ],
            ),
            (&chats, &[("app-peers", "app-options")]),
            (
                &ContactPage,
                &[
                    ("contact-delete", "contact-options"),
                    ("route-move:2", "route-menu:2"),
                    ("route-remove:2", "route-menu:2"),
                ],
            ),
            (
                &OwnPage,
                &[
                    ("own-add-another", "own-options"),
                    ("own-make-default", "own-options"),
                    ("own-turn-off", "own-options"),
                    ("own-turn-on", "own-options"),
                    ("own-remove", "own-options"),
                ],
            ),
            (
                &peers,
                &[("row-copy:4", "row-menu:4"), ("row-remove:4", "row-menu:4")],
            ),
        ];
        for (page, items) in pages {
            for (item, opener) in items {
                assert_eq!(page.opener(item).as_deref(), Some(*opener), "{item}");
                let at = page.rank(opener);
                assert!(at.is_some(), "{opener} is a control of its page");
                // Where an item ranks at all, it ranks where its opener does,
                // but for the items of an identity's, a route's or a peer's
                // menu, which are declared after their button.
                if let Some(own) = page.rank(item)
                    && !["own-", "row-", "route-"]
                        .iter()
                        .any(|prefix| item.starts_with(prefix))
                {
                    assert_eq!(Some(own), at, "{item}");
                }
            }
        }
        // Controls that open nothing.
        for key in [
            "item:11",
            "more-options",
            "app-options",
            "composer",
            "link:11:0",
        ] {
            assert_eq!(conversation.opener(key), None, "{key}");
        }
    }
}
