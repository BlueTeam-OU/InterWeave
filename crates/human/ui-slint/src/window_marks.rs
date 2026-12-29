// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The open conversation's window marks as drawn
//! (design/2026-10-27-start-window.md sections 5 to 8): the progress row,
//! shown once a page has taken 250 ms; the failure row and its Try again,
//! announced once as the edge fails; the limit row and its Show more
//! messages; the `EarlierUnread` and `ReadNotShown` lines. Each stands
//! where the model places it -- above everything, above a message or a
//! card row, or below everything -- and a press of a row's button leaves
//! as the window report it is. A pressed row stays, inert, until the
//! progress row or the page replaces it (section 5, "A pressed row").
//!
//! The view also reports what the person reaches: the conversation opened
//! and closed as it is shown and no longer shown (section 7.1's U5 rule),
//! the person's place -- the focused item and the items in view, which
//! the held-row ceiling keeps -- and each edge reached or left by
//! scrolling it into view or by moving focus onto it. Focus the app places
//! reaches nothing. In the listed mode nothing is reported.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::{Duration, Instant};

use interweave_human_ui_model::{
    Anchor, ConversationKey, Edge, MarkKind, MarkPlace, UiModel, UiText, WindowEvent, WindowInput,
    WindowMark, by_count, fill, placeholder_en,
};
use slint::{Model as _, ModelRc, VecModel};

use crate::generated::{MarkKindRow, MarkRow, MessageRow};
use crate::{AppWindow, INPUT_CAP, ItemKey, Page, Shared, View};

/// How long a page is on its way before its progress row shows (section
/// 5): a quick page shows none, so nothing flashes.
pub(crate) const LOADING_SHOWN_AFTER: Duration = Duration::from_millis(250);

/// The marks' state between renders.
#[derive(Default)]
pub(crate) struct Marks {
    /// The marks this render draws: the model's, less a progress row whose
    /// page has not yet taken [`LOADING_SHOWN_AFTER`].
    pub(crate) now: Vec<WindowMark>,
    /// When each edge's page was first seen on its way.
    loading_since: HashMap<Edge, Instant>,
    /// The edges the model shows failed: a failure is announced as its
    /// edge enters this set, so a repeat after Try again is too.
    failed: HashSet<Edge>,
    /// Each edge whose failure or limit row was pressed, with that row,
    /// drawn inert in place of a progress row not shown yet.
    pressed: HashMap<Edge, MarkKind>,
    /// A failure to announce this render.
    announce: bool,
    /// The rows drawn, and the model the window reads them from.
    rows: Rc<VecModel<MarkRow>>,
    bound: bool,
    /// The model reads its rows a window at a time.
    windowed: bool,
    /// Where each edge a page can still be asked for stands.
    edges: Vec<(Edge, MarkPlace)>,
    /// The conversation reported opened.
    opened: Option<ConversationKey>,
    /// The edges reported reached and not yet left.
    reached: HashSet<Edge>,
    /// The person's place as last reported.
    place: Option<(Option<ItemKey>, Vec<ItemKey>)>,
    /// The focus the app last placed: focus there is not the person's.
    app_focus: RefCell<Option<String>>,
    /// That focus has landed: a request applies after the next draw, so
    /// until then focus elsewhere is not yet the person's move away.
    app_landed: std::cell::Cell<bool>,
    /// The contacts last reported shown.
    avatars: HashSet<String>,
    /// Where the person's focus last stood among the rows, a message or a
    /// mark, kept while focus is elsewhere.
    focused: Option<FocusAt>,
    /// For each mark a person can focus, the focus target of what stands
    /// just below it as last drawn: the next mark at its place, else the
    /// row the marks stand above (section 7's focus table).
    below: HashMap<String, String>,
}

impl Marks {
    /// The app placed focus on `target`.
    pub(crate) fn app_placed(&self, target: &str) {
        *self.app_focus.borrow_mut() = Some(target.to_owned());
        self.app_landed.set(false);
    }

    /// Whether focus at `id` is where the app placed it. A message's
    /// target is `m:` and its handle, its focus id `item:` and the same.
    fn by_app(&self, id: &str) -> bool {
        self.app_focus.borrow().as_deref().is_some_and(|target| {
            target == id
                || target
                    .strip_prefix("m:")
                    .is_some_and(|h| id.strip_prefix("item:") == Some(h))
        })
    }
}

/// Where focus stands in the conversation's reading order: a mark at the
/// top, a mark above a message, a message, a mark above a card row, a card
/// row (by its handle), a mark below everything.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FocusAt {
    Top,
    Above(ItemKey),
    Item(ItemKey),
    AboveCard(i32),
    Card(i32),
    End,
}

/// What the window says between takes of its reports.
#[derive(Default)]
pub(crate) struct WindowReports {
    /// Contacts' Try again was pressed.
    pub(crate) contacts_try_again: bool,
    /// The Contacts rows in view, by handle, as their rows last said.
    pub(crate) contact_rows: HashSet<i32>,
    in_view: HashSet<i32>,
    at_top: bool,
    /// Which way it last moved: true toward older rows.
    moved_up: Option<bool>,
    /// The rows at an edge: one coming into view or leaving it wakes the
    /// root, so the edge is reported at once; any other waits for the
    /// next turn.
    edge_handles: HashSet<i32>,
}

fn wake(shared: &Rc<RefCell<Shared>>) {
    let wake = shared.borrow().wake.clone();
    if let Some(wake) = wake {
        wake();
    }
}

/// The marks' buttons, each press queued by edge, and the list's reports;
/// what can change an edge wakes the root.
pub(crate) fn wire(window: &AppWindow, shared: &Rc<RefCell<Shared>>) {
    let s = Rc::clone(shared);
    window.on_row_in_view(move |handle, shown| {
        let at_edge = {
            let mut shared = s.borrow_mut();
            let view = &mut shared.window_view;
            if shown {
                view.in_view.insert(handle);
            } else {
                view.in_view.remove(&handle);
            }
            view.edge_handles.contains(&handle)
        };
        if at_edge {
            wake(&s);
        }
    });
    let s = Rc::clone(shared);
    window.on_list_at_top(move |top| {
        s.borrow_mut().window_view.at_top = top;
        wake(&s);
    });
    let s = Rc::clone(shared);
    window.on_list_moved(move |up| {
        s.borrow_mut().window_view.moved_up = Some(up);
    });
    let s = Rc::clone(shared);
    window.on_focus_moved(move || wake(&s));
    let s = Rc::clone(shared);
    window.on_window_mark_pressed(move |edge| {
        let mut shared = s.borrow_mut();
        // As many as the inputs' cap: a held key repeats.
        if shared.window_presses.len() < INPUT_CAP {
            shared.window_presses.push(edge.to_string());
        }
        let wake = shared.wake.clone();
        drop(shared);
        if let Some(wake) = wake {
            wake();
        }
    });
}

/// The card row a focus id names, by its handle: any control of a
/// proposal or of the confirmation row an Accept left.
fn card_focus(id: &str) -> Option<i32> {
    [
        "answer:",
        "proposal-copy:",
        "proposal-contact:",
        "proposal-decline:",
        "proposal-accept:",
    ]
    .iter()
    .find_map(|prefix| id.strip_prefix(prefix))
    .and_then(|rest| rest.split(':').next()?.parse().ok())
}

/// An edge as the view hands it to the window and back.
pub(crate) fn edge_id(edge: Edge) -> String {
    match edge {
        Edge::Top => "t".to_owned(),
        Edge::GapUpper(id) => format!("u{id}"),
        Edge::GapLower(id) => format!("l{id}"),
    }
}

fn edge_of(id: &str) -> Option<Edge> {
    match id.split_at_checked(1)? {
        ("t", "") => Some(Edge::Top),
        ("u", n) => n.parse().ok().map(Edge::GapUpper),
        ("l", n) => n.parse().ok().map(Edge::GapLower),
        _ => None,
    }
}

const fn edge_of_kind(kind: MarkKind) -> Option<Edge> {
    match kind {
        MarkKind::Loading(edge)
        | MarkKind::Failed(edge)
        | MarkKind::AtLimit(edge)
        | MarkKind::EarlierUnread { edge, .. } => Some(edge),
        MarkKind::ReadNotShown { .. } => None,
    }
}

impl View {
    /// The marks the shown conversation draws this render, the progress
    /// row held back until its page has taken [`LOADING_SHOWN_AFTER`] --
    /// the root woken then -- and each message's count of the marks above
    /// it. Before the rows are set, so each row says it has marks.
    fn visible_marks(&mut self, model: &UiModel) -> Vec<WindowMark> {
        let marks = self
            .shown
            .as_ref()
            .map_or_else(Vec::new, |key| model.window_marks(key));
        let now = (self.monotonic)();
        let loading: HashSet<Edge> = marks
            .iter()
            .filter_map(|m| match m.kind {
                MarkKind::Loading(edge) => Some(edge),
                _ => None,
            })
            .collect();
        self.marks.loading_since.retain(|e, _| loading.contains(e));
        // A progress row shows once its page has taken 250 ms. Until then a
        // pressed failure or limit row stays, inert, in the progress row's
        // own place -- before the line, as section 8 reads it -- and its
        // focus with it; the progress row, the page or another answer (the
        // limit, a failure) ends it
        // (`a_pressed_try_again_stays_inert_until_the_progress_row_and_a_repeat_failure_is_announced`).
        let mut due: Option<Duration> = None;
        let mut shown = Vec::with_capacity(marks.len());
        let mut still_pressed = HashSet::new();
        for mark in marks {
            let MarkKind::Loading(edge) = mark.kind else {
                shown.push(mark);
                continue;
            };
            let since = *self.marks.loading_since.entry(edge).or_insert(now);
            let waited = now.saturating_duration_since(since);
            if waited >= LOADING_SHOWN_AFTER {
                shown.push(mark);
                continue;
            }
            let left = LOADING_SHOWN_AFTER.saturating_sub(waited);
            due = Some(due.map_or(left, |d| d.min(left)));
            if let Some(kind) = self.marks.pressed.get(&edge) {
                shown.push(WindowMark {
                    place: mark.place,
                    kind: *kind,
                });
                still_pressed.insert(edge);
            }
        }
        if let Some(due) = due {
            self.wake_after(due);
        }
        self.marks
            .pressed
            .retain(|edge, _| still_pressed.contains(edge));
        let failed: HashSet<Edge> = shown
            .iter()
            .filter_map(|m| match m.kind {
                MarkKind::Failed(edge) if !self.marks.pressed.contains_key(&edge) => Some(edge),
                _ => None,
            })
            .collect();
        self.marks.announce |= failed.iter().any(|e| !self.marks.failed.contains(e));
        self.marks.failed = failed;
        self.marks.now.clone_from(&shown);
        self.marks.windowed = model.windowed();
        if self.window.get_windowed() != self.marks.windowed {
            self.window.set_windowed(self.marks.windowed);
        }
        self.marks.edges = self
            .shown
            .as_ref()
            .map_or_else(Vec::new, |key| model.window_edges(key));
        shown
    }

    /// The marks as the window draws them, once the message and card rows
    /// have their handles; the announcement of an edge that failed since
    /// the last render, said once while it stays failed.
    pub(crate) fn render_window(&mut self) -> Option<String> {
        let marks = self.marks.now.clone();
        let rows: Vec<MarkRow> = marks.iter().map(|mark| self.mark_row(mark)).collect();
        self.focus_below_a_mark_gone(&rows);
        // Where each focusable mark stands, for a snackbar's span
        // (`snack_wait::ConversationPage`).
        self.shared.borrow_mut().order.marks = rows
            .iter()
            .filter(|r| !r.focus_key.is_empty())
            .map(|r| (r.focus_key.to_string(), (r.place, r.handle)))
            .collect();
        let model = &self.marks.rows;
        if model.row_count() == rows.len() {
            // Row by row: a reset would drop a touch held in the list.
            for (i, row) in rows.iter().enumerate() {
                if model.row_data(i).as_ref() != Some(row) {
                    model.set_row_data(i, row.clone());
                }
            }
        } else {
            model.set_vec(rows);
        }
        let edge_handles: HashSet<i32> = self
            .marks
            .edges
            .clone()
            .into_iter()
            .filter_map(|(_, place)| self.row_of(place))
            .collect();
        self.shared.borrow_mut().window_view.edge_handles = edge_handles;
        if !self.marks.bound {
            self.marks.bound = true;
            self.window
                .set_window_marks(ModelRc::from(Rc::clone(&self.marks.rows)));
        }
        std::mem::take(&mut self.marks.announce)
            .then(|| placeholder_en::text(UiText::EarlierLoadFailed).to_owned())
    }

    /// Section 7: focus on a mark that goes -- the line whose count reached
    /// zero, a pressed row the progress row or its page replaced -- moves
    /// to what stood just below it, as app-placed focus, which reaches no
    /// edge; past that too, if it went in the same render. A limit row
    /// becoming the failure row keeps its button's focus key, and so its
    /// focus.
    ///
    /// Focus handed on and not yet landed is where it is going, not where
    /// it was: renders can follow one another before a draw lands the
    /// request, and the mark it went to can go in the next of them, by
    /// which time the mark focus left is no longer in `below`
    /// (`focus_on_a_pressed_try_again_goes_below_once_the_page_arrives`:
    /// the progress row replaces the button in one render, the page the
    /// line in the next).
    fn focus_below_a_mark_gone(&mut self, rows: &[MarkRow]) {
        let drawn: HashSet<String> = rows
            .iter()
            .map(|r| r.focus_key.to_string())
            .filter(|k| !k.is_empty())
            .collect();
        let pending = self.window.get_focus_pending().to_string();
        // Live as app.slint's `pending` counts it: no focus move since.
        let focus = if !pending.is_empty()
            && self.window.get_focus_moves() == self.window.get_focus_pending_at()
        {
            pending
        } else {
            self.window.get_focus_id().to_string()
        };
        if !drawn.contains(&focus)
            && let Some(mut target) = self.marks.below.get(&focus).cloned()
        {
            for _ in 0..self.marks.below.len() {
                match self.marks.below.get(&target) {
                    Some(next) if !drawn.contains(&target) => target.clone_from(next),
                    _ => break,
                }
            }
            // The rows are replaced whole when one went, so the target is a
            // control this render makes ([`View::focus_new_control`]).
            self.focus_new_control(target, true);
        }
        let mut below = HashMap::new();
        for (i, row) in rows.iter().enumerate() {
            if row.focus_key.is_empty() {
                continue;
            }
            let next = rows[i + 1..]
                .iter()
                .take_while(|r| r.place == row.place && r.handle == row.handle)
                .find(|r| !r.focus_key.is_empty())
                .map(|r| r.focus_key.to_string())
                .or_else(|| self.anchor_target(row.place, row.handle));
            if let Some(next) = next {
                below.insert(row.focus_key.to_string(), next);
            }
        }
        self.marks.below = below;
    }

    /// The focus target of what marks at `place` stand above: the message
    /// `handle`, the card row `handle`'s first control, or at the top the
    /// first thing drawn; nothing at the end.
    fn anchor_target(&self, place: i32, handle: i32) -> Option<String> {
        let card = |handle: i32| {
            self.cards
                .drawn_rows
                .values()
                .find(|(h, _)| *h == handle)
                .map(|(h, answered)| {
                    if *answered {
                        format!("answer:{h}")
                    } else {
                        format!("proposal-copy:{h}")
                    }
                })
        };
        match place {
            1 => Some(format!("m:{handle}")),
            2 => card(handle),
            0 => {
                let leading = self
                    .shared
                    .borrow()
                    .order
                    .card_after
                    .iter()
                    .position(|after| *after < 0)
                    .and_then(|i| i32::try_from(i).ok());
                leading.and_then(card).or_else(|| {
                    self.message_keys
                        .first()
                        .and_then(|k| self.item_handles.handle_of(k))
                        .map(|h| format!("m:{h}"))
                })
            }
            _ => None,
        }
    }

    fn mark_row(&mut self, mark: &WindowMark) -> MarkRow {
        let (place, handle) = match mark.place {
            MarkPlace::Top => (0, -1),
            MarkPlace::Above(Anchor::Item(key)) => self
                .message_handle(key)
                .map_or((3, -1), |handle| (1, handle)),
            MarkPlace::Above(Anchor::Card(row)) => self
                .cards
                .drawn_rows
                .get(&row)
                .map_or((3, -1), |(handle, _)| (2, *handle)),
            MarkPlace::End => (3, -1),
        };
        let edge = edge_of_kind(mark.kind).map(edge_id).unwrap_or_default();
        let text = |t| placeholder_en::text(t).to_owned();
        let (kind, said, action, focus_key) = match mark.kind {
            MarkKind::Loading(_) => (
                MarkKindRow::Loading,
                text(UiText::EarlierLoading),
                String::new(),
                String::new(),
            ),
            MarkKind::Failed(_) => (
                MarkKindRow::Failed,
                text(UiText::EarlierLoadFailed),
                text(UiText::TryAgain),
                format!("mark-action:{edge}"),
            ),
            MarkKind::AtLimit(_) => (
                MarkKindRow::AtLimit,
                text(UiText::EarlierAtLimit),
                text(UiText::EarlierShowAnyway),
                format!("mark-action:{edge}"),
            ),
            MarkKind::EarlierUnread { count, .. } => (
                MarkKindRow::Line,
                fill(
                    placeholder_en::text(UiText::EarlierUnread),
                    &[("count", &count.to_string())],
                ),
                String::new(),
                format!("earlier-unread:{edge}"),
            ),
            MarkKind::ReadNotShown { count } => (
                MarkKindRow::Line,
                fill(
                    placeholder_en::text(by_count(
                        count,
                        UiText::ReadNotShownOne,
                        UiText::ReadNotShown,
                    )),
                    &[("count", &count.to_string())],
                ),
                String::new(),
                // Where it stands, so focus stays on it while its count
                // changes (section 7).
                format!("read-not-shown:{place}:{handle}"),
            ),
        };
        MarkRow {
            place,
            handle,
            kind,
            text: said.into(),
            action: action.into(),
            edge: edge.into(),
            focus_key: focus_key.into(),
        }
    }

    /// The message row whose coming into view reaches `place`: the message
    /// it stands above, or for a card row the message the card follows;
    /// `None` at the top, at the end, or before every message.
    fn row_of(&mut self, place: MarkPlace) -> Option<i32> {
        match place {
            MarkPlace::Above(Anchor::Item(key)) => self.message_handle(key),
            MarkPlace::Above(Anchor::Card(row)) => {
                let (handle, _) = *self.cards.drawn_rows.get(&row)?;
                let after = self
                    .shared
                    .borrow()
                    .order
                    .card_after
                    .get(usize::try_from(handle).ok()?)
                    .copied()?;
                (after >= 0).then_some(after)
            }
            MarkPlace::Top | MarkPlace::End => None,
        }
    }

    /// Whether `place` is in the list's view: the top while it shows its
    /// top, a row's place while the row is in view; a card before every
    /// message at the top.
    fn place_in_view(&mut self, place: MarkPlace) -> bool {
        let (at_top, in_view) = {
            let shared = self.shared.borrow();
            (
                shared.window_view.at_top,
                shared.window_view.in_view.clone(),
            )
        };
        match (place, self.row_of(place)) {
            (MarkPlace::Top, _) | (MarkPlace::Above(Anchor::Card(_)), None) => at_top,
            (_, Some(handle)) => in_view.contains(&handle),
            _ => false,
        }
    }

    /// The conversation whose window is open: the one shown while it is
    /// shown -- its Details and a contact page one of its proposals
    /// opened included -- and none in Chats on a narrow window, or with
    /// Trust, Peers, Connect (and the Peers pages it opens) or a card page
    /// in its place (section 7.1's U5; ux-designer's REPLY 01a18cfd:
    /// `connect_in_the_conversations_place_closes_its_window`).
    fn window_conversation(&self) -> Option<ConversationKey> {
        if !self.marks.windowed {
            return None;
        }
        let shown = self.shown.clone()?;
        if self.window.get_narrow() && self.window.get_list_shown() {
            return None;
        }
        match self.page {
            Page::Conversation => Some(shown),
            Page::Cards
                if self
                    .cards
                    .return_to_link
                    .as_ref()
                    .is_some_and(|(key, ..)| *key == shown) =>
            {
                Some(shown)
            }
            Page::Cards | Page::Trust | Page::Peers | Page::Connect => None,
        }
    }

    /// The avatars shown and hidden since the last call, in the windowed
    /// mode: the difference between what the pages show now and what was
    /// reported, so an avatar whose page went is hidden whatever became of
    /// its row (`leaving_contacts_hides_the_avatars_it_showed`).
    fn avatar_events(&mut self) -> Vec<WindowEvent> {
        let now = if self.marks.windowed {
            self.avatars_shown()
        } else {
            HashSet::new()
        };
        let mut hidden: Vec<String> = self.marks.avatars.difference(&now).cloned().collect();
        let mut shown: Vec<String> = now.difference(&self.marks.avatars).cloned().collect();
        hidden.sort();
        shown.sort();
        self.marks.avatars = now;
        hidden
            .into_iter()
            .map(WindowEvent::PhotoHidden)
            .chain(shown.into_iter().map(WindowEvent::PhotoShown))
            .collect()
    }

    /// The opening and closing since the last call.
    fn open_events(&mut self) -> Vec<WindowEvent> {
        let want = self.window_conversation();
        if want == self.marks.opened {
            return Vec::new();
        }
        let mut events = Vec::new();
        if let Some(before) = self.marks.opened.take() {
            events.push(WindowEvent::Input(WindowInput::Closed(before)));
        }
        if let Some(now) = want.clone() {
            events.push(WindowEvent::Input(WindowInput::Opened(now)));
        }
        self.marks.opened = want;
        self.marks.focused = None;
        self.marks.reached.clear();
        self.marks.place = None;
        self.shared.borrow_mut().window_view.moved_up = None;
        // Another conversation's rows: none of the last one's is in view.
        self.shared.borrow_mut().window_view.in_view.clear();
        events
    }

    /// The person's place, when it changed, and each edge reached or left
    /// since the last call: by the list's view, or by the person moving
    /// focus onto the edge's row or one of its marks. Of a gap's two sides
    /// reached together, the one the person came from first: moving down
    /// the upper, otherwise the lower (ux-designer's U3), since the model
    /// asks the first and holds the second until the first page is in.
    fn reach_events(&mut self, conversation: &ConversationKey) -> Vec<WindowEvent> {
        let mut events = Vec::new();
        let focus_id = self.window.get_focus_id().to_string();
        let focused = focus_id
            .strip_prefix("item:")
            .and_then(|h| h.parse::<i32>().ok())
            .and_then(|h| self.item_handles.key_of(h).copied());
        // The message open in the reader is the person's place while it is
        // open, which the session's bound passes over as it does a focused
        // item (design/2026-11-04-long-message.md section 5.4).
        let focused = self.reader.as_ref().map(|open| open.key).or(focused);
        // Handles of rows no longer drawn are dropped: a row that goes
        // says nothing as it goes.
        let drawn: HashSet<i32> = self
            .message_keys
            .iter()
            .filter_map(|k| self.item_handles.handle_of(k))
            .collect();
        self.shared
            .borrow_mut()
            .window_view
            .in_view
            .retain(|h| drawn.contains(h));
        // The direction of the person's scroll since the last take, taken:
        // with none, a gap's lower side goes first (section 5.1).
        let (in_view, moved_up) = {
            let mut shared = self.shared.borrow_mut();
            (
                shared.window_view.in_view.clone(),
                shared.window_view.moved_up.take(),
            )
        };
        let mut items: Vec<ItemKey> = in_view
            .iter()
            .filter_map(|h| self.item_handles.key_of(*h).copied())
            .collect();
        items.sort_unstable();
        let place = (focused, items);
        if self.marks.place.as_ref() != Some(&place) {
            events.push(WindowEvent::Input(WindowInput::Place {
                conversation: conversation.clone(),
                focused: place.0,
                in_view: place.1.clone(),
            }));
            self.marks.place = Some(place);
        }
        let by_person = !self.marks.by_app(&focus_id);
        // Focus the app placed is the app's only until it moves: once the
        // person takes it elsewhere, coming back to the same place is the
        // person's (`focus_the_app_placed_is_the_persons_once_it_moved`).
        if !by_person {
            self.marks.app_landed.set(true);
        } else if self.marks.app_landed.get() {
            self.marks.app_focus.borrow_mut().take();
        }
        // Focus the person moved from one place to another moves the way
        // the two stand: section 5.1 counts focus as it counts a scroll,
        // and the toolkit bringing a focused row into view says no
        // direction of its own. A mark stands where its row does, a card
        // row where it is drawn among the messages and the cards beside it
        // (`focus_moving_down_onto_a_gaps_line_fetches_its_upper_side_first`).
        let focus_at = focused
            .map(FocusAt::Item)
            .or_else(|| self.mark_focus(&focus_id))
            .or_else(|| card_focus(&focus_id).map(FocusAt::Card));
        let before = self.marks.focused;
        if focus_at.is_some() {
            self.marks.focused = focus_at;
        }
        let moved_up = moved_up.or_else(|| {
            let (was, now) = (before?, focus_at?);
            if !by_person || was == now {
                return None;
            }
            Some(self.focus_order(now)? < self.focus_order(was)?)
        });
        let mut now = HashSet::new();
        for (edge, at) in self.marks.edges.clone() {
            let id = edge_id(edge);
            let focus_on = by_person
                && (focus_id == format!("earlier-unread:{id}")
                    || focus_id == format!("mark-action:{id}")
                    || matches!(at, MarkPlace::Above(Anchor::Item(k)) if focused == Some(k)));
            if focus_on || self.place_in_view(at) {
                now.insert(edge);
            }
        }
        let mut left: Vec<Edge> = self.marks.reached.difference(&now).copied().collect();
        let mut reached: Vec<Edge> = now.difference(&self.marks.reached).copied().collect();
        let upper_first = moved_up == Some(false);
        let order = |edge: &Edge| match edge {
            Edge::Top => (0, 0),
            Edge::GapUpper(id) => (*id + 1, u64::from(!upper_first)),
            Edge::GapLower(id) => (*id + 1, u64::from(upper_first)),
        };
        left.sort_by_key(order);
        reached.sort_by_key(order);
        events.extend(left.into_iter().map(|edge| {
            WindowEvent::Input(WindowInput::Left {
                conversation: conversation.clone(),
                edge,
            })
        }));
        events.extend(reached.into_iter().map(|edge| {
            WindowEvent::Input(WindowInput::Reached {
                conversation: conversation.clone(),
                edge,
            })
        }));
        self.marks.reached = now;
        events
    }

    /// Each message row's count of the window marks standing above it, so
    /// it draws them; before the rows are set.
    pub(crate) fn mark_rows(&mut self, model: &UiModel, keys: &[ItemKey], rows: &mut [MessageRow]) {
        let marks = self.visible_marks(model);
        for (row, key) in rows.iter_mut().zip(keys) {
            let above = marks
                .iter()
                .filter(|m| m.place == MarkPlace::Above(Anchor::Item(*key)))
                .count();
            row.marks_above = i32::try_from(above).unwrap_or(i32::MAX);
        }
    }

    /// The message rows set, the person's place kept: the anchor row named,
    /// and a render that adds rows above it told to the list, which keeps
    /// that row where it stands on screen while they are laid out.
    pub(crate) fn set_messages_keeping_place(&mut self, keys: &[ItemKey], rows: &[MessageRow]) {
        let anchor = self.place_anchor();
        let follow = self.rows_added_above(anchor, keys);
        crate::update_by_key(&*self.messages, &mut self.message_keys, keys, rows);
        if self.window.get_anchor_handle() != anchor {
            self.window.set_anchor_handle(anchor);
        }
        let seq = self.window.get_render_seq().wrapping_add(1);
        self.window.set_render_seq(seq);
        if follow {
            self.window.set_follow_seq(seq);
        }
    }

    /// The handle of the message row that holds the person's place, of
    /// those drawn before this render: the focused one, else the first in
    /// view; -1 for none, and in the listed mode. The list keeps that row
    /// where it is on screen as rows are added above it.
    fn place_anchor(&self) -> i32 {
        if !self.marks.windowed {
            return -1;
        }
        let before = &self.message_keys;
        let focus_id = self.window.get_focus_id();
        let in_view = self.shared.borrow().window_view.in_view.clone();
        let anchor = focus_id
            .strip_prefix("item:")
            .and_then(|h| h.parse::<i32>().ok())
            .and_then(|h| self.item_handles.key_of(h).copied())
            .filter(|k| before.contains(k))
            .or_else(|| {
                before.iter().copied().find(|k| {
                    self.item_handles
                        .handle_of(k)
                        .is_some_and(|h| in_view.contains(&h))
                })
            });
        anchor
            .and_then(|k| self.item_handles.handle_of(&k))
            .unwrap_or(-1)
    }

    /// Whether the rows about to be drawn, `keys`, add rows above the
    /// anchor row and none after the last row drawn: a page of older rows,
    /// or a gap's rows above the person's place. A message arriving at the
    /// end is not, and behaves as today (section 5).
    fn rows_added_above(&self, anchor: i32, keys: &[ItemKey]) -> bool {
        let Some(anchor) = self.item_handles.key_of(anchor) else {
            return false;
        };
        let before = &self.message_keys;
        match (
            before.iter().position(|k| k == anchor),
            keys.iter().position(|k| k == anchor),
        ) {
            (Some(was), Some(now)) => now > was && before.last() == keys.last(),
            _ => false,
        }
    }

    /// Where the window mark whose focus key is `id` stands, if one does.
    fn mark_focus(&self, id: &str) -> Option<FocusAt> {
        let row = self.marks.rows.iter().find(|r| r.focus_key == id)?;
        match row.place {
            0 => Some(FocusAt::Top),
            1 => self
                .item_handles
                .key_of(row.handle)
                .copied()
                .map(FocusAt::Above),
            2 => Some(FocusAt::AboveCard(row.handle)),
            3 => Some(FocusAt::End),
            _ => None,
        }
    }

    /// `at`'s place in the reading order, for comparing two: the message it
    /// stands at or after, then a mark above the message, the message, and
    /// the cards following it in their own order, each with the marks
    /// above it just before it; a card before every message as if after
    /// index -1, the top's marks before it.
    fn focus_order(&self, at: FocusAt) -> Option<(i64, i64, i64)> {
        let index = |k: ItemKey| {
            self.message_keys
                .iter()
                .position(|m| *m == k)
                .and_then(|i| i64::try_from(i).ok())
        };
        // The message a card follows, by the card's handle; -1 for none.
        let follows = |card: i32| -> Option<i64> {
            let after = self
                .shared
                .borrow()
                .order
                .card_after
                .get(usize::try_from(card).ok()?)
                .copied()?;
            if after < 0 {
                return Some(-1);
            }
            let key = self.item_handles.key_of(after).copied()?;
            index(key)
        };
        let card = |c: i32| i64::from(c) * 2;
        match at {
            FocusAt::Top => Some((-2, 0, 0)),
            FocusAt::Above(k) => Some((index(k)?, 0, 0)),
            FocusAt::Item(k) => Some((index(k)?, 1, 0)),
            FocusAt::AboveCard(c) => Some((follows(c)?, 2, card(c))),
            FocusAt::Card(c) => Some((follows(c)?, 2, card(c) + 1)),
            FocusAt::End => Some((i64::MAX, 0, 0)),
        }
    }

    /// The handle of a message drawn now, `None` for one that is not.
    fn message_handle(&mut self, key: ItemKey) -> Option<i32> {
        self.message_keys
            .contains(&key)
            .then(|| self.item_handles.of(&key))
    }

    /// A fresh model now reads this view -- Android makes one at each
    /// change of the service's running state and at each attach: what was
    /// reported to the last one is forgotten, so the next
    /// [`Self::take_window_events`] reports the conversation shown as
    /// opened and every avatar in view as shown again, with no place, edge,
    /// press or failure carried over from a model that no longer reads
    /// them (`a_fresh_model_is_told_the_open_conversation_and_avatars_again`).
    pub fn forget_window_reports(&mut self) {
        self.marks.opened = None;
        self.marks.avatars.clear();
        self.marks.reached.clear();
        self.marks.place = None;
        self.marks.focused = None;
        self.marks.pressed.clear();
        self.marks.failed.clear();
        self.marks.loading_since.clear();
        let mut shared = self.shared.borrow_mut();
        shared.window_presses.clear();
        shared.window_view.moved_up = None;
        shared.window_view.in_view.clear();
    }

    /// The window reports since the last call, for the root to apply: the
    /// conversation opened or closed, the person's place and the edges
    /// reached or left, and the presses of a failure row's Try again and a
    /// limit row's Show more messages. A press on a row no longer drawn,
    /// or on one already pressed whose read is on its way, reports nothing.
    pub fn take_window_events(&mut self) -> Vec<WindowEvent> {
        let mut events = self.open_events();
        // Contacts' Try again: every contact read again; its row goes, and
        // focus goes to the page as app-placed focus (section 7's table).
        if std::mem::take(&mut self.shared.borrow_mut().window_view.contacts_try_again) {
            events.push(WindowEvent::ContactsTryAgain);
            self.focus_key(crate::cards::CARDS_TITLE_FOCUS.to_owned());
        }
        events.extend(self.avatar_events());
        let presses = std::mem::take(&mut self.shared.borrow_mut().window_presses);
        let Some(conversation) = self.marks.opened.clone() else {
            return events;
        };
        events.extend(self.reach_events(&conversation));
        for id in presses {
            let Some(edge) = edge_of(&id) else { continue };
            if self.marks.pressed.contains_key(&edge) {
                continue;
            }
            let Some(kind) =
                self.marks.now.iter().map(|m| m.kind).find(
                    |k| matches!(k, MarkKind::Failed(e) | MarkKind::AtLimit(e) if *e == edge),
                )
            else {
                continue;
            };
            let conversation = conversation.clone();
            events.push(WindowEvent::Input(match kind {
                MarkKind::Failed(_) => WindowInput::TryAgain { conversation, edge },
                _ => WindowInput::ShowAnyway { conversation, edge },
            }));
            self.marks.pressed.insert(edge, kind);
        }
        events
    }
}

#[cfg(test)]
mod tests {
    use super::{Edge, edge_id, edge_of};
    use interweave_test_support::endpoint_keys::endpoint_id;

    /// A direction is the person's since the last take: taking the
    /// reports takes it, so a later gap reached with no move goes lower
    /// side first (section 5.1). Mutation: the direction left in place.
    #[test]
    fn taking_the_reports_takes_the_direction() {
        use interweave_human_ui_model::ConversationKey;
        use interweave_transport_api::TransportIdentity;
        i_slint_backend_testing::init_no_event_loop();
        let mut view =
            crate::View::new(interweave_human_ui_model::RuntimeHost::Daemon).expect("a window");
        let key = ConversationKey::Direct {
            peer: TransportIdentity::parse("12D3KooWDpJ7As7BWAwRMfu1VU2WCqNjvq387JEYKDBj4kx6nXTN")
                .expect("a PeerId"),
            endpoint: Some(endpoint_id("human")),
        };
        view.shared.borrow_mut().window_view.moved_up = Some(false);
        let _ = view.reach_events(&key);
        assert_eq!(view.shared.borrow().window_view.moved_up, None);
    }

    /// Focus the person moves down onto the row below a gap, or onto the
    /// gap's line standing in that row, reaches both sides with the upper
    /// side first, as moving down does (section 5.1); the toolkit's scroll
    /// to the focused row says no direction. Mutations: no direction from
    /// focus; a mark given no place.
    #[test]
    fn focus_moving_down_onto_a_gaps_line_fetches_its_upper_side_first() {
        use interweave_human_core::RowId;
        use interweave_human_ui_model::{
            Anchor, ConversationKey, ItemKey, MarkPlace, WindowEvent, WindowInput,
        };
        use interweave_transport_api::TransportIdentity;
        i_slint_backend_testing::init_no_event_loop();
        let mut view =
            crate::View::new(interweave_human_ui_model::RuntimeHost::Daemon).expect("a window");
        let key = ConversationKey::Direct {
            peer: TransportIdentity::parse("12D3KooWDpJ7As7BWAwRMfu1VU2WCqNjvq387JEYKDBj4kx6nXTN")
                .expect("a PeerId"),
            endpoint: Some(endpoint_id("human")),
        };
        let mut model = interweave_human_ui_model::UiModel::new();
        for n in [1_i64, 9] {
            model.received(interweave_human_client_api::Received {
                row: RowId::from_stored(n),
                origin: interweave_human_client_api::Origin::Direct {
                    peer: TransportIdentity::parse(
                        "12D3KooWDpJ7As7BWAwRMfu1VU2WCqNjvq387JEYKDBj4kx6nXTN",
                    )
                    .expect("a PeerId"),
                    endpoint: endpoint_id("human"),
                },
                envelope: interweave_human_chat_protocol::HumanChatV2 {
                    v: 2,
                    kind: interweave_human_chat_protocol::MessageKind::Text,
                    app_message_id: format!("{n:032x}"),
                    text: format!("message {n}"),
                    reply_to: None,
                    sent_at_ms: None,
                    from_endpoint: None,
                },
                received_at: u64::try_from(n).expect("small"),
            });
        }
        let keys: Vec<ItemKey> = model.messages(&key).into_iter().map(|m| m.key).collect();
        let (above, below) = (keys[0], keys[1]);
        view.message_keys = vec![above, below];
        let _ = view.item_handles.of(&above);
        let handle = view.item_handles.of(&below);
        let at = MarkPlace::Above(Anchor::Item(below));
        view.marks.edges = vec![(Edge::GapUpper(1), at), (Edge::GapLower(1), at)];
        view.marks.focused = Some(super::FocusAt::Item(above));
        view.window.set_focus_id(format!("item:{handle}").into());
        let reached: Vec<Edge> = view
            .reach_events(&key)
            .into_iter()
            .filter_map(|e| match e {
                WindowEvent::Input(WindowInput::Reached { edge, .. }) => Some(edge),
                _ => None,
            })
            .collect();
        assert_eq!(reached, [Edge::GapUpper(1), Edge::GapLower(1)]);

        // The same move onto the gap's line, which stands in the row below
        // and is the first stop down: a move down, the upper side first
        // (`focus_moving_down_onto_a_gaps_line_fetches_its_upper_side_first`).
        view.marks.reached.clear();
        view.marks.focused = Some(super::FocusAt::Item(above));
        view.marks.rows.push(crate::generated::MarkRow {
            place: 1,
            handle,
            focus_key: "earlier-unread:l1".into(),
            ..Default::default()
        });
        view.window.set_focus_id("earlier-unread:l1".into());
        // Focus on the line brings its row into view, as the toolkit does.
        view.shared.borrow_mut().window_view.in_view.insert(handle);
        let reached: Vec<Edge> = view
            .reach_events(&key)
            .into_iter()
            .filter_map(|e| match e {
                WindowEvent::Input(WindowInput::Reached { edge, .. }) => Some(edge),
                _ => None,
            })
            .collect();
        assert_eq!(
            reached,
            [Edge::GapUpper(1), Edge::GapLower(1)],
            "onto the line"
        );

        // The same onto a gap's line standing above a card row that follows
        // the row above: the card is drawn after that row, so it is a move
        // down too.
        let card = RowId::from_stored(50);
        let above_handle = view.item_handles.of(&above);
        view.cards.drawn_rows.insert(card, (0, false));
        view.shared.borrow_mut().order.card_after = vec![above_handle];
        let at = MarkPlace::Above(Anchor::Card(card));
        view.marks.edges = vec![(Edge::GapUpper(1), at), (Edge::GapLower(1), at)];
        view.marks.reached.clear();
        view.marks.focused = Some(super::FocusAt::Item(above));
        view.marks.rows.set_vec(vec![crate::generated::MarkRow {
            place: 2,
            handle: 0,
            focus_key: "earlier-unread:l1".into(),
            ..Default::default()
        }]);
        view.shared
            .borrow_mut()
            .window_view
            .in_view
            .insert(above_handle);
        let reached: Vec<Edge> = view
            .reach_events(&key)
            .into_iter()
            .filter_map(|e| match e {
                WindowEvent::Input(WindowInput::Reached { edge, .. }) => Some(edge),
                _ => None,
            })
            .collect();
        assert_eq!(
            reached,
            [Edge::GapUpper(1), Edge::GapLower(1)],
            "onto a line above a card"
        );
        // Two cards after the same message: focus moving down from the first
        // card's own control onto a gap's line above the second is a move
        // down, the cards in their own order.
        view.cards
            .drawn_rows
            .insert(RowId::from_stored(51), (1, false));
        view.shared.borrow_mut().order.card_after = vec![above_handle, above_handle];
        let at = MarkPlace::Above(Anchor::Card(RowId::from_stored(51)));
        view.marks.edges = vec![(Edge::GapUpper(1), at), (Edge::GapLower(1), at)];
        view.marks.reached.clear();
        view.window.set_focus_id("proposal-copy:0".into());
        let _ = view.reach_events(&key);
        assert_eq!(
            view.marks.focused,
            Some(super::FocusAt::Card(0)),
            "a card's control"
        );
        view.marks.reached.clear();
        view.marks.rows.set_vec(vec![crate::generated::MarkRow {
            place: 2,
            handle: 1,
            focus_key: "earlier-unread:l1".into(),
            ..Default::default()
        }]);
        view.window.set_focus_id("earlier-unread:l1".into());
        let reached: Vec<Edge> = view
            .reach_events(&key)
            .into_iter()
            .filter_map(|e| match e {
                WindowEvent::Input(WindowInput::Reached { edge, .. }) => Some(edge),
                _ => None,
            })
            .collect();
        assert_eq!(
            reached,
            [Edge::GapUpper(1), Edge::GapLower(1)],
            "from one card onto a line above the next"
        );
        // The reading order the comparison rests on.
        let order = |at| view.focus_order(at).expect("placed");
        assert!(order(super::FocusAt::Top) < order(super::FocusAt::Above(above)));
        assert!(order(super::FocusAt::Above(above)) < order(super::FocusAt::Item(above)));
        assert!(order(super::FocusAt::Item(above)) < order(super::FocusAt::AboveCard(0)));
        assert!(order(super::FocusAt::AboveCard(0)) < order(super::FocusAt::Card(0)));
        assert!(order(super::FocusAt::Card(0)) < order(super::FocusAt::AboveCard(1)));
        assert!(order(super::FocusAt::AboveCard(1)) < order(super::FocusAt::Card(1)));
        assert!(order(super::FocusAt::Card(1)) < order(super::FocusAt::Above(below)));
    }

    /// Focus the app placed reaches no edge while it stays there; once the
    /// person moved it away, the same place is theirs when they come back.
    /// Mutation: the app's mark of its focus never cleared -- the person's
    /// return read as the app's.
    #[test]
    fn focus_the_app_placed_is_the_persons_once_it_moved() {
        use interweave_human_ui_model::ConversationKey;
        use interweave_transport_api::TransportIdentity;
        i_slint_backend_testing::init_no_event_loop();
        let mut view =
            crate::View::new(interweave_human_ui_model::RuntimeHost::Daemon).expect("a window");
        let key = ConversationKey::Direct {
            peer: TransportIdentity::parse("12D3KooWDpJ7As7BWAwRMfu1VU2WCqNjvq387JEYKDBj4kx6nXTN")
                .expect("a PeerId"),
            endpoint: Some(endpoint_id("human")),
        };
        view.marks.app_placed("earlier-unread:t");
        // Before the request lands focus is still where it was: not yet a
        // move away.
        view.window.set_focus_id("item:3".into());
        let _ = view.reach_events(&key);
        view.window.set_focus_id("earlier-unread:t".into());
        let _ = view.reach_events(&key);
        assert!(
            view.marks.by_app("earlier-unread:t"),
            "the app's, while it stays"
        );
        view.window.set_focus_id("item:3".into());
        let _ = view.reach_events(&key);
        view.window.set_focus_id("earlier-unread:t".into());
        let _ = view.reach_events(&key);
        assert!(
            !view.marks.by_app("earlier-unread:t"),
            "the person's, once moved"
        );
    }

    /// Connect drawn in a conversation's place closes its window, as
    /// Trust or Peers there does; back in the conversation it opens
    /// again. Mutation: Connect keeping the window open.
    #[test]
    fn connect_in_the_conversations_place_closes_its_window() {
        use interweave_human_ui_model::{ConversationKey, WindowEvent, WindowInput};
        use interweave_transport_api::TransportIdentity;
        i_slint_backend_testing::init_no_event_loop();
        let mut view =
            crate::View::new(interweave_human_ui_model::RuntimeHost::Daemon).expect("a window");
        let key = ConversationKey::Direct {
            peer: TransportIdentity::parse("12D3KooWDpJ7As7BWAwRMfu1VU2WCqNjvq387JEYKDBj4kx6nXTN")
                .expect("a PeerId"),
            endpoint: Some(endpoint_id("human")),
        };
        view.marks.windowed = true;
        view.shown = Some(key.clone());
        view.window.set_list_shown(false);
        assert_eq!(
            view.open_events(),
            [WindowEvent::Input(WindowInput::Opened(key.clone()))]
        );
        view.page = crate::Page::Connect;
        assert_eq!(
            view.open_events(),
            [WindowEvent::Input(WindowInput::Closed(key.clone()))]
        );
        view.page = crate::Page::Conversation;
        assert_eq!(
            view.open_events(),
            [WindowEvent::Input(WindowInput::Opened(key))]
        );
    }

    #[test]
    fn an_edge_comes_back_as_it_was_handed_over() {
        for edge in [Edge::Top, Edge::GapUpper(7), Edge::GapLower(0)] {
            assert_eq!(edge_of(&edge_id(edge)), Some(edge));
        }
        assert_eq!(edge_of("x1"), None);
        assert_eq!(edge_of("t1"), None);
    }
}
