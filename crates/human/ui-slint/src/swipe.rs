// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The view's half of a row's swipe (`design/2026-10-16-message-swipe.md`):
//! the rows a swipe can move as rendered, the pointer callbacks that
//! drive [`Gesture`], and the texts a swipe and a snackbar show.
//!
//! A committed swipe is recorded as the same input a row button makes --
//! the item and the action as rendered -- so the model judges both alike,
//! at take time (§8's re-check at commit).

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::OnceLock;
use std::time::Instant;

use interweave_human_ui_model::{
    Confirmation, ConversationKey, Intent, ItemKey, RowAction, SwipeOffer, UiText, placeholder_en,
};
use slint::ComponentHandle as _;

use crate::generated::{AppWindow, SwipeKind};
use crate::gesture::{Gesture, Side};
use crate::{By, Input, Shared, enqueue};

/// What a rendered row's swipe does, by the row's swipe key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Swipeable {
    /// A message row and its offer.
    Item(ItemKey, SwipeOffer),
    /// A conversation row that may be hidden.
    Conversation(ConversationKey),
    /// A card proposal (contact-cards design section 5.4.4): the model's
    /// Accept and Decline for its row as drawn, each `None` where its
    /// case withholds that way.
    Proposal {
        accept: Option<Intent>,
        decline: Option<Intent>,
    },
}

/// What a committed swipe does.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Swiped {
    /// A row action, on a message or a conversation.
    Row(RowAction),
    /// A proposal's Accept.
    Accept(Intent),
    /// A proposal's Decline, which takes its row away.
    Decline(Intent),
}

impl Swipeable {
    /// What a swipe toward `side` of the screen does, if anything.
    fn toward(&self, side: Side, rtl: bool) -> Option<Swiped> {
        // Toward the end of a line is right, left to right (§3).
        let toward_end = (side == Side::Right) != rtl;
        match self {
            Self::Item(_, offer) => if toward_end {
                offer.toward_end
            } else {
                offer.toward_start
            }
            .map(Swiped::Row),
            Self::Conversation(_) => (!toward_end).then_some(Swiped::Row(RowAction::Hide)),
            Self::Proposal { accept, decline } => {
                if toward_end {
                    accept.clone().map(Swiped::Accept)
                } else {
                    decline.clone().map(Swiped::Decline)
                }
            }
        }
    }
}

/// The swipe in progress: its row's key and the gesture.
pub(crate) struct Tracked {
    key: String,
    gesture: Gesture,
    width: f32,
}

/// A committed swipe whose action takes its row away: the row is held
/// slid out until the render that removes it, or springs back if the row
/// is still there once the model has answered (a refused Cancel, §8).
#[derive(Debug, Clone)]
pub(crate) struct Committed {
    pub(crate) key: String,
    /// The model's outcome id when it was committed: a newer one is the
    /// answer.
    pub(crate) outcome: Option<u64>,
    pub(crate) at: Instant,
}

/// Milliseconds on a monotonic clock, for a gesture's samples.
pub(crate) fn now_ms() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    let start = *START.get_or_init(Instant::now);
    u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX)
}

/// The window's lengths are logical pixels, which a gesture reads as is.
#[allow(clippy::too_many_arguments)]
pub(crate) fn moved(
    shared: &Rc<RefCell<Shared>>,
    window: &slint::Weak<AppWindow>,
    key: &str,
    pressed: (f32, f32),
    current: (f32, f32),
    width: f32,
    window_width: f32,
) {
    let now = now_ms();
    let step = {
        let mut s = shared.borrow_mut();
        let Some(target) = s.swipes.get(key).cloned() else {
            return;
        };
        let rtl = s.touch.rtl;
        let fresh = s.tracked.as_ref().is_none_or(|t| t.key != key);
        if fresh {
            let left = target.toward(Side::Left, rtl).is_some();
            let right = target.toward(Side::Right, rtl).is_some();
            let gesture = Gesture::press(&s.touch, window_width, pressed, width, left, right);
            s.tracked = Some(Tracked {
                key: key.to_owned(),
                gesture,
                width,
            });
        }
        let Some(tracked) = s.tracked.as_mut() else {
            return;
        };
        let step = tracked.gesture.moved(current, now);
        let tracking = tracked.gesture.tracking();
        (step, tracking, s.haptic.clone())
    };
    let (step, tracking, haptic) = step;
    let Some(window) = window.upgrade() else {
        return;
    };
    if step.started {
        // A new swipe takes over from a row still held slid out.
        shared.borrow_mut().committed = None;
        window.set_swipe_key(key.into());
        window.set_swipe_tracking(true);
    }
    if tracking {
        window.set_swipe_offset(step.offset);
        window.set_swipe_armed(step.armed);
    }
    if step.tick
        && let Some(haptic) = haptic
    {
        haptic();
    }
}

/// The finger lifted on `key`'s row: commit or spring back.
pub(crate) fn ended(shared: &Rc<RefCell<Shared>>, window: &slint::Weak<AppWindow>, key: &str) {
    let now = now_ms();
    let (tracked, target, rtl) = {
        let mut s = shared.borrow_mut();
        let Some(tracked) = s.tracked.take_if(|t| t.key == key) else {
            return;
        };
        let target = s.swipes.get(key).cloned();
        (tracked, target, s.touch.rtl)
    };
    let Some(window) = window.upgrade() else {
        return;
    };
    if !tracked.gesture.tracking() {
        return;
    }
    window.set_swipe_tracking(false);
    window.set_swipe_armed(false);
    let side = tracked.gesture.release(now);
    let action = side.and_then(|side| target.as_ref()?.toward(side, rtl).map(|a| (side, a)));
    let Some(((side, action), target)) = action.zip(target) else {
        window.set_swipe_offset(0.0);
        return;
    };
    // Hide, Cancel and a proposal's Decline take the row away: it carries
    // on out and is held there until the render that removes it.
    // Everything else slides back to rest as its result arrives (§5); an
    // Accept's row stays, as its confirmation (design section 5.4.2).
    if matches!(
        action,
        Swiped::Row(RowAction::Hide | RowAction::Cancel) | Swiped::Decline(_)
    ) {
        let out = if side == Side::Right {
            tracked.width
        } else {
            -tracked.width
        };
        window.set_swipe_offset(out);
        shared.borrow_mut().committed = Some(Committed {
            key: key.to_owned(),
            outcome: None,
            at: Instant::now(),
        });
        // Its bound passes with nothing else to turn the root: wake it, so
        // a render springs the row back if the model never took it away.
        let s = Rc::clone(shared);
        slint::Timer::single_shot(crate::COMMIT_HOLD + crate::LEAVING, move || {
            let wake = s.borrow().wake.clone();
            if let Some(wake) = wake {
                wake();
            }
        });
    } else {
        window.set_swipe_offset(0.0);
    }
    let input = match (target, action) {
        (Swipeable::Item(item, _), Swiped::Row(action)) => Input::Action(item, action, By::Swipe),
        (Swipeable::Conversation(conversation), _) => Input::HideConversation(conversation),
        (_, Swiped::Accept(intent) | Swiped::Decline(intent)) => {
            Input::Cards(crate::cards::CardsInput::Swiped(intent))
        }
        (Swipeable::Proposal { .. }, Swiped::Row(_)) => return,
    };
    enqueue(shared, input);
}

/// The touch on `key`'s row was taken away -- the list scrolled it, the
/// system cancelled it: the row springs back and nothing happens.
pub(crate) fn cancelled(shared: &Rc<RefCell<Shared>>, window: &slint::Weak<AppWindow>, key: &str) {
    let was = shared.borrow_mut().tracked.take_if(|t| t.key == key);
    if let (Some(tracked), Some(window)) = (was, window.upgrade())
        && tracked.gesture.tracking()
    {
        window.set_swipe_tracking(false);
        window.set_swipe_armed(false);
        window.set_swipe_offset(0.0);
    }
}

/// The rows were drawn again under a touch: a direction its row no
/// longer offers is withdrawn from the gesture (contact-cards design
/// 5.4.4: the same-name warning appearing during a right drag on a
/// proposal). A row moved toward it springs back to rest, as after a
/// release short of the threshold, and nothing is done for that touch;
/// a row gone takes every direction with it.
pub(crate) fn reoffered(shared: &Rc<RefCell<Shared>>, window: &AppWindow) {
    let cancelled = {
        let mut s = shared.borrow_mut();
        let rtl = s.touch.rtl;
        let Some(key) = s.tracked.as_ref().map(|t| t.key.clone()) else {
            return;
        };
        let target = s.swipes.get(&key).cloned();
        let offers = |side| {
            target
                .as_ref()
                .is_some_and(|t| t.toward(side, rtl).is_some())
        };
        let (left, right) = (offers(Side::Left), offers(Side::Right));
        s.tracked
            .as_mut()
            .is_some_and(|t| t.gesture.withdraw(left, right))
    };
    if cancelled {
        window.set_swipe_tracking(false);
        window.set_swipe_armed(false);
        window.set_swipe_offset(0.0);
    }
}

/// The kind a direction's action is drawn as.
pub(crate) const fn kind(action: Option<RowAction>) -> SwipeKind {
    match action {
        None => SwipeKind::None,
        Some(RowAction::Keep) => SwipeKind::Keep,
        Some(RowAction::Hide) => SwipeKind::Hide,
        Some(RowAction::Unkeep) => SwipeKind::Unkeep,
        Some(RowAction::Retry) => SwipeKind::Retry,
        Some(RowAction::Cancel) => SwipeKind::Cancel,
    }
}

/// A row action's text: its button's, and the label beside its icon.
pub(crate) const fn action_text(action: RowAction) -> &'static str {
    placeholder_en::text(match action {
        RowAction::Keep => UiText::Keep,
        RowAction::Hide => UiText::Dismiss,
        RowAction::Unkeep => UiText::Unkeep,
        RowAction::Retry => UiText::Retry,
        RowAction::Cancel => UiText::Cancel,
    })
}

/// What a snackbar says, and its announcement: what just happened, a
/// cancel saying whether an attempt may have reached the peer, or the
/// channel for a post to one (§8, §9). A
/// snackbar that names what it acted on carries its words, filled as it
/// opened ([`interweave_human_ui_model::Snackbar::said`]): those are said.
pub(crate) fn confirmation_text(
    confirms: Confirmation,
    said: Option<&interweave_human_ui_model::Said>,
) -> String {
    if let Some(said) = said {
        return said.english();
    }
    confirmation_words(confirms).to_owned()
}

fn confirmation_words(confirms: Confirmation) -> &'static str {
    match confirms {
        Confirmation::Kept => placeholder_en::text(UiText::ConfirmKept),
        Confirmation::Hidden => placeholder_en::text(UiText::ConfirmDismissed),
        Confirmation::Unkept => placeholder_en::text(UiText::ConfirmUnkept),
        Confirmation::ConversationHidden => placeholder_en::text(UiText::ConfirmConversationHidden),
        Confirmation::Cancelled {
            may_have_reached: false,
            ..
        } => placeholder_en::text(UiText::ConfirmSendingCanceled),
        Confirmation::Cancelled {
            may_have_reached: true,
            channel: false,
        } => placeholder_en::text(UiText::ConfirmSendingCanceledMayHaveReached),
        Confirmation::Cancelled {
            may_have_reached: true,
            channel: true,
        } => placeholder_en::text(UiText::ConfirmSendingCanceledMayHaveReachedChannel),
        Confirmation::IdentifierCopied { channel: false } => {
            placeholder_en::text(UiText::PeerIdCopied)
        }
        Confirmation::IdentifierCopied { channel: true } => {
            placeholder_en::text(UiText::ChannelIdCopied)
        }
        Confirmation::MessageCopied => placeholder_en::text(UiText::MessageCopied),
        Confirmation::CancelRefusedTooMany => placeholder_en::text(UiText::CancelRefusedTooMany),
        Confirmation::ContactSaved => placeholder_en::text(UiText::ConfirmContactSaved),
        Confirmation::ContactUpdated => placeholder_en::text(UiText::ConfirmContactUpdated),
        Confirmation::CardDeclined => placeholder_en::text(UiText::ConfirmCardDeclined),
        Confirmation::ContactDeleted => placeholder_en::text(UiText::ConfirmContactDeleted),
        Confirmation::PhotoRemoved => placeholder_en::text(UiText::ConfirmPhotoRemoved),
        // Its words are its snackbar's, filled as it opened; a route's
        // removal opened without them names no contact.
        Confirmation::RouteRemoved { .. } => placeholder_en::text(UiText::RemoveRoute),
        // The same for a Move's, which names its target.
        Confirmation::RouteMoved => placeholder_en::text(UiText::MoveRoute),
        Confirmation::RouteNotMoved => placeholder_en::text(UiText::MoveRouteNotMoved),
    }
}

/// Whether a snackbar confirms a card's Accept: the one whose span starts
/// at its confirmation row rather than at the control focus was on
/// (contact-cards design section 5.4.2, #416).
pub(crate) const fn is_accept(confirms: Confirmation) -> bool {
    matches!(
        confirms,
        Confirmation::ContactSaved | Confirmation::ContactUpdated
    )
}

/// The conversation's rows as drawn, for the reading order a snackbar's
/// span is judged in (`crate::snack_wait`): its messages'
/// handles in order, the message each card row follows (-1 before them
/// all), by the card row's handle, and where each window mark a person can
/// focus stands, by its focus key: its place (0 the top, 1 above a
/// message, 2 above a card row, 3 the end) and that row's handle.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct Order {
    pub(crate) messages: Vec<i32>,
    pub(crate) card_after: Vec<i32>,
    pub(crate) marks: std::collections::HashMap<String, (i32, i32)>,
    /// The Chats list's conversations' handles in the order drawn.
    pub(crate) list: Vec<i32>,
    /// Peers' address rows' handles in the order drawn.
    pub(crate) peer_rows: Vec<i32>,
    /// Peers' trust blocks' handles in the order drawn.
    pub(crate) peer_blocks: Vec<i32>,
}

/// Keep `window` reachable from a callback without keeping it alive.
pub(crate) fn weak(window: &AppWindow) -> slint::Weak<AppWindow> {
    window.as_weak()
}
