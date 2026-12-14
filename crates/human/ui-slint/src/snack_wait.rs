// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The time a snackbar with an action waits for the person on their way
//! to it (`design/2026-10-16-message-swipe.md` section 6, "Its time waits
//! while the person is on their way to its action"; acceptance 24;
//! `design/2026-12-03-channel-join-leave.md` acceptance 9f).
//!
//! A snackbar's *span* is the reading order from its *anchor* control,
//! through the snackbar, to its action. Its timeout runs only while focus
//! is outside the span and the pointer is off the snackbar, and starts
//! again in full each time both become true. Whatever focus and pointer
//! do, it closes [`gesture::SNACKBAR_MAX_MS`] after it appeared.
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

/// The snackbar's own action: later than every control of any page.
pub(crate) const ACTION: Rank = Rank(u8::MAX, 0, 0);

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
    /// A control of a menu, which stands where its menu was opened but is
    /// gone as the menu closes: focus on one is never taken as an anchor,
    /// for a menu item that chose the action is still named by focus as the
    /// menu closes (`an_anchor_taken_as_a_menu_closes_waits_for_focus`).
    fn is_menu_item(&self, key: &str) -> bool;
    /// Where the card row at `handle` stands, for an Accept's snackbar.
    fn card_row(&self, handle: i32) -> Option<Rank>;
}

/// What a snackbar's span starts at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Anchor {
    /// Not yet taken: the control focus is on when the clock first looks,
    /// once the render's focus request has been applied by the event loop.
    Untaken,
    /// The control with this focus key.
    Key(String),
    /// Nothing held focus as it appeared: the action alone.
    Alone,
    /// An Accept's confirmation row, by its handle as last drawn
    /// (contact-cards design section 5.4.2); `None` while it is not drawn.
    Row(Option<i32>),
}

/// Whether focus `focus` is in the span from `anchor`, taking the anchor
/// from `focus` when it is not taken or its control has left the page.
///
/// A menu item's key as the first focus is neither in nor out: the menu
/// that chose the action is closing, and the control focus goes to is not
/// known yet, so the clock holds (to its cap) until focus is on a control.
pub(crate) fn in_span(anchor: &mut Anchor, focus: &str, page: &dyn Ranking) -> bool {
    if let Anchor::Key(key) = anchor
        && page.rank(key).is_none()
    {
        *anchor = Anchor::Untaken;
    }
    if *anchor == Anchor::Untaken {
        if focus.is_empty() {
            *anchor = Anchor::Alone;
        } else if page.is_menu_item(focus) {
            return true;
        } else if page.rank(focus).is_some() {
            *anchor = Anchor::Key(focus.to_owned());
        } else {
            return false;
        }
    }
    let at = page.rank(focus);
    let from = match anchor {
        Anchor::Key(key) => page.rank(key),
        Anchor::Row(Some(row)) => page.card_row(*row),
        Anchor::Alone | Anchor::Row(None) | Anchor::Untaken => Some(ACTION),
    };
    match (at, from) {
        (Some(at), Some(from)) => at >= from,
        _ => false,
    }
}

/// One snackbar's clock.
#[derive(Debug)]
pub(crate) struct SnackWait {
    pub(crate) id: u64,
    /// The time up, from the platform's setting.
    ms: u64,
    /// Two minutes after it appeared (message-swipe section 6's cap).
    cap: Instant,
    /// When its timeout ends, while focus is outside the span and the
    /// pointer is off it.
    deadline: Option<Instant>,
    anchor: Anchor,
}

impl SnackWait {
    pub(crate) fn new(id: u64, ms: u64, appeared: Instant, anchor: Anchor) -> Self {
        Self {
            id,
            ms,
            cap: appeared + Duration::from_millis(gesture::SNACKBAR_MAX_MS),
            deadline: None,
            anchor,
        }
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
        if in_span(&mut self.anchor, focus, page) || pointer_on {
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
        let now = monotonic();
        let closes = {
            let mut held = shared.borrow_mut();
            let s = &mut *held;
            let Some(r) = s.waits.of(kind).as_mut() else {
                return;
            };
            let due = match r.surface {
                Surface::Conversation => {
                    r.wait
                        .poll(now, focus.as_str(), pointer_on, &ConversationPage(&s.order))
                }
                Surface::Contact => r.wait.poll(now, focus.as_str(), pointer_on, &ContactPage),
                Surface::Identity if on_cards => {
                    r.wait.poll(now, focus.as_str(), pointer_on, &OwnPage)
                }
                // An identity's snackbar off the card pages is Chats' pane's.
                Surface::ChatList | Surface::Identity => {
                    r.wait
                        .poll(now, focus.as_str(), pointer_on, &ChatsList(&s.order))
                }
                Surface::Peers => {
                    r.wait
                        .poll(now, focus.as_str(), pointer_on, &PeersPage(&s.order))
                }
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

/// The regions of a conversation, in reading order.
const PANE: u8 = 0;
const HEADER: u8 = 1;
const ROWS: u8 = 2;
const BELOW: u8 = 3;

/// An open conversation: the Chats pane and app bar (a wide layout's),
/// the header, the rows as [`Order`] has them drawn, the line or the
/// composer, and the action. The overflow menu's items stand where the
/// overflow button does.
pub(crate) struct ConversationPage<'a>(pub(crate) &'a Order);

impl ConversationPage<'_> {
    /// Where the message at `handle` stands among the rows.
    fn message_place(&self, handle: i32) -> Option<u32> {
        let at = self.0.messages.iter().position(|&m| m == handle)?;
        Some(u32::try_from(at).ok()? * 2 + 2)
    }

    /// Where the card row at `handle` stands among the rows: after the
    /// message it follows, or before them all.
    fn card_place(&self, handle: i32) -> Option<u32> {
        let follows = *self.0.card_after.get(usize::try_from(handle).ok()?)?;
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
            return Some(ACTION);
        }
        if let Some(&(place, handle)) = self.0.marks.get(key) {
            return match place {
                0 => Some(Rank(ROWS, 0, 0)),
                1 => Some(Rank(ROWS, self.message_place(handle)?, 0)),
                2 => Some(Rank(
                    ROWS,
                    self.card_place(handle)?,
                    Self::card_sub(handle)? - 1,
                )),
                _ => Some(Rank(BELOW, 0, 0)),
            };
        }
        if let Some(handle) = handle_after(key, CARD_KEYS) {
            return Some(Rank(
                ROWS,
                self.card_place(handle)?,
                Self::card_sub(handle)?,
            ));
        }
        if let Some(handle) = handle_after(key, MESSAGE_KEYS) {
            return Some(Rank(ROWS, self.message_place(handle)?, 1));
        }
        Some(match key {
            "back-to-list" => Rank(HEADER, 0, 0),
            "header-title" => Rank(HEADER, 1, 0),
            "more-options" | "hide-conversation" | "share-card" | "details" | "leave-channel" => {
                Rank(HEADER, 2, 0)
            }
            "pane-notice" | "migrated-details" | "unlock-details" => Rank(HEADER, 3, 0),
            "channel-line" => Rank(BELOW, 1, 0),
            "channel-line-button" => Rank(BELOW, 2, 0),
            "identity-composer-try-again" => Rank(BELOW, 3, 0),
            "composer" => Rank(BELOW, 4, 0),
            "send" => Rank(BELOW, 5, 0),
            _ if is_pane(key) => Rank(PANE, 0, 0),
            _ => return None,
        })
    }

    fn is_menu_item(&self, key: &str) -> bool {
        handle_after(key, &["action:", "read-item:", "copy-item:", "source:"]).is_some()
            || handle_after(key, &CARD_KEYS[5..]).is_some()
            || matches!(
                key,
                "hide-conversation" | "share-card" | "details" | "leave-channel"
            )
    }

    fn card_row(&self, handle: i32) -> Option<Rank> {
        Some(Rank(
            ROWS,
            self.card_place(handle)?,
            Self::card_sub(handle)?,
        ))
    }
}

/// A control of the Chats pane or the app bar beside it.
fn is_pane(key: &str) -> bool {
    key == "conversations-heading"
        || key == "rows-not-shown"
        || key.starts_with("app-")
        || key.starts_with("conversation:")
}

/// The Chats list: its heading and app menu button, the conversations as
/// drawn, what reads after them, and the action.
pub(crate) struct ChatsList<'a>(pub(crate) &'a Order);

impl Ranking for ChatsList<'_> {
    fn rank(&self, key: &str) -> Option<Rank> {
        if is_action(key) {
            return Some(ACTION);
        }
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
            "rows-not-shown" => Some(Rank(BELOW, 0, 0)),
            _ => None,
        }
    }

    fn is_menu_item(&self, key: &str) -> bool {
        key.starts_with("app-") && key != "app-options"
    }

    fn card_row(&self, _: i32) -> Option<Rank> {
        None
    }
}

/// A contact's page, in the order app.slint lays it out: its bar, the
/// photo, name and save, then the routes.
pub(crate) struct ContactPage;

impl Ranking for ContactPage {
    fn rank(&self, key: &str) -> Option<Rank> {
        if is_action(key) {
            return Some(ACTION);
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

    fn is_menu_item(&self, key: &str) -> bool {
        key == "contact-delete"
            || key.starts_with("route-move:")
            || key.starts_with("route-remove:")
    }

    fn card_row(&self, _: i32) -> Option<Rank> {
        None
    }
}

/// An identity's own page, in the order app.slint lays it out: the app
/// bar with its title and overflow button (the button is declared after
/// the page but stands in the bar, as a contact's options button does),
/// then the page's photo, name, key, share and alias controls. A dialog
/// over the page is not on it.
pub(crate) struct OwnPage;

impl Ranking for OwnPage {
    fn rank(&self, key: &str) -> Option<Rank> {
        if is_action(key) {
            return Some(ACTION);
        }
        let numbered = |prefix: &str, place: u32| {
            handle_after(key, &[prefix])
                .and_then(|i| u32::try_from(i).ok())
                .map(|i| Rank(HEADER, place, i))
        };
        match key {
            "close-cards" => Some(Rank(PANE, 0, 0)),
            "cards-title" => Some(Rank(PANE, 1, 0)),
            "own-options" => Some(Rank(PANE, 2, 0)),
            "own-add-another" | "own-make-default" | "own-turn-off" | "own-turn-on"
            | "own-remove" => Some(Rank(PANE, 2, 1)),
            "page-not-in-front" => Some(Rank(HEADER, 0, 0)),
            "page-key-missing" => Some(Rank(HEADER, 1, 0)),
            "own-choose-photo" => Some(Rank(HEADER, 2, 0)),
            "own-remove-photo" => Some(Rank(HEADER, 3, 0)),
            "own-given" => Some(Rank(HEADER, 4, 0)),
            "own-surname" => Some(Rank(HEADER, 5, 0)),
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

    fn is_menu_item(&self, key: &str) -> bool {
        matches!(
            key,
            "own-add-another" | "own-make-default" | "own-turn-off" | "own-turn-on" | "own-remove"
        )
    }

    fn card_row(&self, _: i32) -> Option<Rank> {
        None
    }
}

/// The Peers page, in the order app.slint lays it out: its bar, Show and
/// the list's lines, the address rows as drawn, the add page, the trust
/// blocks as drawn, Done, and the snackbar's action.
pub(crate) struct PeersPage<'a>(pub(crate) &'a Order);

/// The regions of Peers after the bar.
const PEERS_LIST: u8 = 2;
const PEERS_ADD: u8 = 3;
const PEERS_BLOCKS: u8 = 4;
const PEERS_DONE: u8 = 5;

impl Ranking for PeersPage<'_> {
    fn rank(&self, key: &str) -> Option<Rank> {
        if is_action(key) {
            return Some(ACTION);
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
            _ => among(
                &self.0.peer_rows,
                &["row-trust:", "row-menu:", "row-copy:", "row-remove:"],
                PEERS_LIST,
                4,
            )
            .or_else(|| {
                among(
                    &self.0.peer_blocks,
                    &[
                        "block:",
                        "block-copy:",
                        "block-trust:",
                        "block-later:",
                        "block-problem:",
                        "block-state:",
                    ],
                    PEERS_BLOCKS,
                    6,
                )
            }),
        }
    }

    fn is_menu_item(&self, key: &str) -> bool {
        key.starts_with("row-copy:") || key.starts_with("row-remove:")
    }

    fn card_row(&self, _: i32) -> Option<Rank> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A page whose controls are ranked by a table.
    struct Table(&'static [(&'static str, u32)], &'static [&'static str]);

    impl Ranking for Table {
        fn rank(&self, key: &str) -> Option<Rank> {
            if is_action(key) {
                return Some(ACTION);
            }
            self.0
                .iter()
                .find(|(k, _)| *k == key)
                .map(|(_, at)| Rank(ROWS, *at, 0))
        }
        fn is_menu_item(&self, key: &str) -> bool {
            self.1.contains(&key)
        }
        fn card_row(&self, _: i32) -> Option<Rank> {
            None
        }
    }

    const PAGE: Table = Table(&[("a", 1), ("b", 2), ("c", 3), ("d", 4)], &["menu"]);

    fn secs(n: u64) -> Duration {
        Duration::from_secs(n)
    }

    /// The anchor is the control focus is on when first looked at; the
    /// span runs from it to the action, so a later control is inside and
    /// an earlier one outside. Mutation: every control ranked inside.
    #[test]
    fn the_span_runs_from_the_anchor_to_the_action() {
        let mut anchor = Anchor::Untaken;
        assert!(in_span(&mut anchor, "b", &PAGE));
        assert_eq!(anchor, Anchor::Key("b".into()));
        assert!(in_span(&mut anchor, "c", &PAGE));
        assert!(in_span(&mut anchor, "b", &PAGE), "the anchor itself");
        assert!(in_span(&mut anchor, "undo", &PAGE), "the action");
        assert!(!in_span(&mut anchor, "a", &PAGE), "before the anchor");
        assert!(!in_span(&mut anchor, "elsewhere", &PAGE), "off the page");
        assert!(!in_span(&mut anchor, "", &PAGE), "nothing focused");
    }

    /// Nothing focused as it appears: the action alone. Mutation: an
    /// empty focus taken as the span's start.
    #[test]
    fn nothing_focused_makes_the_action_the_span() {
        let mut anchor = Anchor::Untaken;
        assert!(!in_span(&mut anchor, "", &PAGE));
        assert_eq!(anchor, Anchor::Alone);
        assert!(!in_span(&mut anchor, "d", &PAGE));
        assert!(in_span(&mut anchor, "channel-snack-action", &PAGE));
    }

    /// An anchor whose control left the page is taken again from the
    /// control focus is on. Mutation: the old key kept.
    #[test]
    fn an_anchor_that_left_the_page_is_taken_again() {
        let mut anchor = Anchor::Key("gone".into());
        assert!(in_span(&mut anchor, "d", &PAGE));
        assert_eq!(anchor, Anchor::Key("d".into()));
        assert!(!in_span(&mut anchor, "c", &PAGE), "now before it");
        // Focus on nothing the page has: not taken, and outside.
        let mut anchor = Anchor::Key("gone".into());
        assert!(!in_span(&mut anchor, "elsewhere", &PAGE));
        assert_eq!(anchor, Anchor::Untaken);
    }

    /// A menu's item is never the anchor: held until focus is on a
    /// control. Mutation: a menu item taken as the anchor.
    #[test]
    fn an_anchor_taken_as_a_menu_closes_waits_for_focus() {
        let mut anchor = Anchor::Untaken;
        assert!(in_span(&mut anchor, "menu", &PAGE), "held");
        assert_eq!(anchor, Anchor::Untaken);
        assert!(in_span(&mut anchor, "c", &PAGE));
        assert_eq!(anchor, Anchor::Key("c".into()));
    }

    /// The clock: outside the span the full time runs from the moment
    /// focus left it and starts again in full on the next exit; the
    /// pointer on the snackbar holds it; two minutes close it whatever
    /// happens. Mutations: the deadline never cleared; the pointer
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

    /// An Accept's row anchor: the card rows' own ranking decides.
    #[test]
    fn a_row_anchor_with_no_row_drawn_is_the_action_alone() {
        let mut anchor = Anchor::Row(None);
        assert!(!in_span(&mut anchor, "c", &PAGE));
        assert!(in_span(&mut anchor, "undo", &PAGE));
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
        in_span(&mut Anchor::Row(row), focus, &ConversationPage(order))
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

    /// A conversation's reading order, region by region: the pane, the
    /// header's controls, the rows, the line and composer, the action.
    /// Mutation: two regions swapped.
    #[test]
    fn a_conversation_is_ranked_in_its_reading_order() {
        let order = conversation();
        let page = ConversationPage(&order);
        let keys = [
            "conversation:4",
            "back-to-list",
            "header-title",
            "more-options",
            "item:10",
            "item:11",
            "proposal-accept:1",
            "item:12",
            "channel-line",
            "composer",
            "send",
            "undo",
        ];
        let ranks: Vec<_> = keys.iter().map(|k| page.rank(k)).collect();
        assert!(ranks.iter().all(Option::is_some), "{ranks:?}");
        assert!(ranks.windows(2).all(|w| w[0] < w[1]), "{ranks:?}");
        assert_eq!(page.rank("item:99"), None, "a row no longer drawn");
        assert_eq!(page.rank("peers-title"), None, "another page's");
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
        let ranks: Vec<_> = keys.iter().map(|k| ContactPage.rank(k)).collect();
        assert!(ranks.iter().all(Option::is_some), "{ranks:?}");
        assert!(ranks.windows(2).all(|w| w[0] < w[1]), "{ranks:?}");
    }

    /// Whether `keys` are ranked, each later than the one before.
    fn ascending(page: &dyn Ranking, keys: &[&str]) {
        let ranks: Vec<_> = keys.iter().map(|k| page.rank(k)).collect();
        assert!(ranks.iter().all(Option::is_some), "{ranks:?}");
        assert!(ranks.windows(2).all(|w| w[0] < w[1]), "{ranks:?}");
    }

    /// An identity's own page in app.slint's order, the overflow button
    /// in its bar; a dialog's controls and another page's are not on it;
    /// Chats' pane has the switch between the title and the options.
    /// Mutations: the dialog's keys ranked; two regions swapped.
    #[test]
    fn an_identitys_own_page_and_chats_pane_are_ranked_in_their_order() {
        ascending(
            &OwnPage,
            &[
                "close-cards",
                "cards-title",
                "own-options",
                "own-turn-off",
                "own-choose-photo",
                "own-given",
                "own-save",
                "own-key-fingerprint",
                "own-key-before:0",
                "own-key-before:1",
                "own-key-try",
                "own-share-row:0",
                "own-share-done",
                "page-alias-copy",
                "identity-change-undo",
            ],
        );
        for off in [
            "id-remove-confirm",
            "identity-dialog-keep",
            "item:3",
            "undo",
        ] {
            let rank = OwnPage.rank(off);
            assert_eq!(rank.is_some(), off == "undo", "{off}");
        }
        assert!(OwnPage.is_menu_item("own-remove"));
        assert!(!OwnPage.is_menu_item("own-options"));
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
        let page = PeersPage(&order);
        ascending(
            &page,
            &[
                "close-peers",
                "peers-title",
                "show-my-address",
                "peers-retry",
                "add-address",
                "row-trust:9",
                "row-menu:9",
                "row-copy:9",
                "row-remove:9",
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
        assert!(page.is_menu_item("row-remove:4"));
        assert!(!page.is_menu_item("row-menu:4"));
    }
}
