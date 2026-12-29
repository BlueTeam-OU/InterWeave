// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The identity switch, the switcher, the "As" line above Send and Your
//! identities (plan §30 step 1; `ui/identities.slint`): the model's
//! [`interweave_human_ui_model::Identities`] drawn, and the person's acts
//! on them queued as [`IdentityIntent`]s, which the root takes with
//! [`View::take_identity_intents`] and applies with `Identities::act`.
//!
//! With fewer than two identities held the model answers `None` for
//! every part, so nothing here is drawn and nothing can be pressed
//! (ADR-0061 d. 3; `tests/identities.rs`,
//! `with_one_identity_nothing_of_the_switch_is_shown`).
//!
//! A press names a row by its place in the switcher as last drawn, and
//! is turned back into the identity drawn there: the rows a render drew
//! are the ones a press can name.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;
use std::time::{Duration, Instant};

use interweave_human_ui_model::{
    IdentityFocus, IdentityIntent, IdentityKey, PageItem, RuntimeHost, Said, SendControl,
    TryAgainControl, UiModel, UiText, fill, placeholder_en,
};
use slint::{Model as _, ModelRc, SharedString, VecModel};

use crate::generated::{
    AppWindow, IdComposer, IdListRow, IdListView, IdRow, IdSwitch, IdSwitcherView, IdTransition,
    RemoveDialogShown, ReplaceDialogShown,
};
use crate::{Input, Shared, View, enqueue, snack_wait};

/// The overflow's item keys (app.slint's `OverflowEntry.key`), also the
/// item's focus key after "own-".
pub(crate) const ADD_ANOTHER_ITEM: &str = "add-another";
const MAKE_DEFAULT_ITEM: &str = "make-default";
const TURN_OFF_ITEM: &str = "turn-off";
const TURN_ON_ITEM: &str = "turn-on";
const REMOVE_ITEM: &str = "remove";

/// The key an overflow item of `item` names.
pub(crate) const fn item_key(item: PageItem) -> &'static str {
    match item {
        PageItem::MakeDefault => MAKE_DEFAULT_ITEM,
        PageItem::TurnOff => TURN_OFF_ITEM,
        PageItem::TurnOn => TURN_ON_ITEM,
        PageItem::Remove => REMOVE_ITEM,
    }
}

/// The overflow button of the card editor and of an identity's page.
pub(crate) const OVERFLOW_FOCUS: &str = "own-options";
/// An identity change's snackbar's Undo, on the card page in front.
const CHANGE_UNDO_FOCUS: &str = "identity-change-undo";

/// The Remove dialog's Cancel, its first focus (F10).
const REMOVE_CANCEL_FOCUS: &str = "id-remove-cancel";

/// The Replace and Finish dialogs' Cancel, their first focus
/// (identity-key §8).
const REPLACE_CANCEL_FOCUS: &str = "id-replace-cancel";

/// The key block's focus key a replacement's focus request names
/// (app.slint's `own-key-*` keys).
fn replace_focus_key(to: IdentityFocus) -> Option<String> {
    Some(match to {
        IdentityFocus::ReplaceAction => "own-key-replace".to_owned(),
        IdentityFocus::ReplaceProgress => "own-key-progress".to_owned(),
        IdentityFocus::ReplaceBefore(at) => format!("own-key-before:{at}"),
        IdentityFocus::ReplaceAfter => "own-key-after".to_owned(),
        IdentityFocus::ReplaceRefused => "own-key-refused".to_owned(),
        IdentityFocus::KeyReplaced => "own-key-replaced".to_owned(),
        _ => return None,
    })
}

/// The transition's layer (app.slint's `focus-target` for it): it takes
/// focus as it appears and keeps it until it leaves.
const TRANSITION_FOCUS: &str = "id-transition";

/// Chats' title (app.slint's `focus-target` for it).
const CHATS_TITLE_FOCUS: &str = "heading";

/// Your identities' title, where the list puts focus as it opens (F4):
/// the card pages' heading, which the list is drawn under.
const LIST_TITLE_FOCUS: &str = crate::cards::CARDS_TITLE_FOCUS;

/// `IdentityLimit` under Your identities' Add (F8).
const LIMIT_FOCUS: &str = "identities-limit";

/// The most presses held between two takes: as many as the view's own
/// input queue ([`crate::INPUT_CAP`]); a press past it is refused
/// (`presses_past_the_cap_are_refused`).
pub(crate) const PRESS_CAP: usize = crate::INPUT_CAP;

/// The focus key of the switch, which a switch and a closed switcher
/// send focus to (identities §11, F2 and F3).
pub(crate) const SWITCH_FOCUS: &str = "identity-switch";

/// The focus key of the switch's snackbar's action, Switch back
/// (app.slint's `action-key`).
const SWITCH_BACK_FOCUS: &str = "identity-switch-back";

/// The send control's focus key and the composer field's (app.slint).
const SEND_FOCUS: &str = "send";
const COMPOSER_FOCUS: &str = "composer";

/// The presses waiting for the root.
#[derive(Debug, Default)]
pub(crate) struct Presses {
    queue: VecDeque<IdentityIntent>,
    refused: u64,
}

impl Presses {
    /// Queue `intent`, or refuse it at [`PRESS_CAP`].
    fn push(&mut self, intent: IdentityIntent) -> bool {
        if self.queue.len() >= PRESS_CAP {
            self.refused = self.refused.saturating_add(1);
            return false;
        }
        self.queue.push_back(intent);
        true
    }
}

/// What the identity views drew, and what their presses name.
pub(crate) struct IdentityViews {
    presses: Rc<RefCell<Presses>>,
    /// The switcher's rows as last drawn, by place.
    rows: Rc<RefCell<Vec<IdentityKey>>>,
    /// The identity whose composer line was last drawn, for its Try again.
    composer: Rc<RefCell<Option<IdentityKey>>>,
    /// The model's focus request last carried out.
    focus_seen: Option<u64>,
    /// The newest going of a change's Undo acted on
    /// (`Identities::undo_went`).
    undo_went_seen: Option<u64>,
    /// The newest leaving by the rule acted on
    /// (`Identities::row_left`).
    row_left_seen: Option<u64>,
    /// The switch's snackbar whose time runs, by id.
    snack_timed: Option<u64>,
    /// Polls the clock of an identity snackbar with an action
    /// (`snack_wait`).
    pub(crate) wait_timer: slint::Timer,
    /// The highest switch snackbar announced, by its mark: one is
    /// announced when it is above this, so a kept model's older snackbar,
    /// shown again after a newer model's, is not said again (test
    /// `a_kept_models_older_switch_snackbar_is_not_announced_again`).
    snack_announced: Option<u64>,
    /// The model's own snackbar as last seen, by id.
    model_snack_seen: Option<u64>,
    /// Send was held back by the identity's state at the last render.
    send_held: bool,
    /// The switcher's rows, one model for the view's life.
    switcher_rows: Rc<VecModel<IdRow>>,
    /// The switcher's view was set once, its rows model with it.
    switcher_set: bool,
    /// Your identities' rows as last drawn, by place: what a press names.
    list_keys: Rc<RefCell<Vec<IdentityKey>>>,
    /// Your identities' rows, one model for the view's life, updated in
    /// place as the switcher's are.
    list_rows: Rc<VecModel<IdListRow>>,
    /// Your identities' view was set once, its rows model with it.
    list_set: bool,
    /// Whose overflow the card page draws -- the identity's page shown,
    /// else the identity in front, whose page the card editor is -- as
    /// last drawn: what Make default and Remove in it name.
    overflow_key: Rc<RefCell<Option<IdentityKey>>>,
    /// The identity snackbar drawn is a change's, whose action is Undo:
    /// what a press of the action asks.
    snack_is_change: Rc<Cell<bool>>,
    /// The switch's snackbar drawn, by id: what Chats left closes
    /// ([`IdentityIntent::SnackbarLeft`]).
    switch_drawn: Rc<Cell<Option<u64>>>,
    /// The newest going of the switch's snackbar acted on
    /// (`Identities::switch_went`).
    switch_went_seen: Option<u64>,
    /// The identity whose transition was last announced, while it shows.
    transition_announced: Option<IdentityKey>,
}

/// What [`IdentityViews::render`] asks of the view: what to announce,
/// focus on a control already drawn, and focus on one the render that
/// asks may make -- Your identities' title, a row, the limit's line.
#[derive(Debug, Default)]
pub(crate) struct Rendered {
    pub(crate) said: Option<String>,
    pub(crate) focus: Option<&'static str>,
    pub(crate) page_focus: Option<String>,
    /// That control may be made by this render on a page already shown --
    /// the Remove dialog's Cancel, the overflow button back with a change
    /// -- so its request is retried until it lands
    /// (`View::focus_new_control`).
    pub(crate) appears: bool,
}

/// The identities Your identities' rows and the switcher's held, by place,
/// as a render found them drawn: where focus was before a row left.
#[derive(Debug, Default)]
struct Drawn {
    list: Vec<IdentityKey>,
    switcher: Vec<IdentityKey>,
}

/// Queue `intent` from a window callback and wake the root, after the
/// borrows are released, as the view's own presses do.
fn press(presses: &RefCell<Presses>, shared: &RefCell<Shared>, intent: IdentityIntent) {
    let queued = presses.borrow_mut().push(intent);
    let wake = shared.borrow().wake.clone();
    if queued && let Some(wake) = wake {
        wake();
    }
}

/// A text as a screen reader is given it: the crate's one rule, which
/// app.slint's `Drawn.spoken` is too.
fn spoken(text: &str) -> String {
    crate::spoken(text)
}

/// Sentences read one after another as one name: each ends in a full
/// stop unless it has its own.
fn sentences(parts: impl IntoIterator<Item = String>) -> String {
    let mut out = String::new();
    for part in parts {
        if !out.is_empty() {
            if !out.ends_with(['.', '!', '?']) {
                out.push('.');
            }
            out.push(' ');
        }
        out.push_str(&part);
    }
    out
}

fn try_again_parts(control: Option<TryAgainControl>) -> (SharedString, bool, bool) {
    control.map_or_else(
        || (SharedString::new(), false, false),
        |t| (placeholder_en::text(t.text).into(), t.enabled, t.progress),
    )
}

impl IdentityViews {
    /// Wire the identity views' callbacks on `window`.
    pub(crate) fn wire(window: &AppWindow, shared: &Rc<RefCell<Shared>>) -> Self {
        let presses = Rc::new(RefCell::new(Presses::default()));
        let rows: Rc<RefCell<Vec<IdentityKey>>> = Rc::new(RefCell::new(Vec::new()));
        let composer: Rc<RefCell<Option<IdentityKey>>> = Rc::new(RefCell::new(None));
        let on = |intent: IdentityIntent| {
            let (p, s) = (Rc::clone(&presses), Rc::clone(shared));
            move || press(&p, &s, intent.clone())
        };
        window.on_id_switch_pressed(on(IdentityIntent::OpenSwitcher));
        window.on_id_switcher_closed(on(IdentityIntent::CloseSwitcher));
        window.on_id_your_identities(on(IdentityIntent::OpenIdentities));
        let (p, s, r) = (Rc::clone(&presses), Rc::clone(shared), Rc::clone(&rows));
        window.on_id_row_chosen(move |at| {
            let key = usize::try_from(at)
                .ok()
                .and_then(|at| r.borrow().get(at).cloned());
            if let Some(key) = key {
                press(&p, &s, IdentityIntent::Choose(key));
            }
        });
        // A row's Try again by its place; the composer's line's at -1.
        let (p, s, r, c) = (
            Rc::clone(&presses),
            Rc::clone(shared),
            Rc::clone(&rows),
            Rc::clone(&composer),
        );
        window.on_id_try_again(move |at| {
            let key = if at < 0 {
                c.borrow().clone()
            } else {
                usize::try_from(at)
                    .ok()
                    .and_then(|at| r.borrow().get(at).cloned())
            };
            if let Some(key) = key {
                press(&p, &s, IdentityIntent::TryAgain(key));
            }
        });
        // The action of the identity snackbar shown: Switch back on a
        // switch's, Undo on a change's.
        let snack_is_change = Rc::new(Cell::new(false));
        let (p, s, change) = (
            Rc::clone(&presses),
            Rc::clone(shared),
            Rc::clone(&snack_is_change),
        );
        window.on_id_snack_pressed(move |id| {
            if let Ok(id) = u64::try_from(id) {
                let intent = if change.get() {
                    IdentityIntent::UndoChange(id)
                } else {
                    IdentityIntent::SwitchBack(id)
                };
                press(&p, &s, intent);
            }
        });
        let (p, s) = (Rc::clone(&presses), Rc::clone(shared));
        window.on_id_discard_answered(move |close| {
            let intent = if close {
                IdentityIntent::DiscardChanges
            } else {
                IdentityIntent::KeepEditing
            };
            press(&p, &s, intent);
        });
        let (p, s) = (Rc::clone(&presses), Rc::clone(shared));
        window.on_id_snack_closed(move |id| {
            if let Ok(id) = u64::try_from(id) {
                press(&p, &s, IdentityIntent::SnackbarClosed(id));
            }
        });
        // Chats stopped being shown: the switch's snackbar drawn closes,
        // and leaves the window now, so that Chats shown again before the
        // root takes the close does not show it (cards §5.7.3;
        // `chats_covered_on_a_narrow_window_closes_the_switch_snackbar`).
        // Done's and a change's are not the switch's, and stay.
        let switch_drawn: Rc<Cell<Option<u64>>> = Rc::new(Cell::new(None));
        let (p, s, drawn, weak) = (
            Rc::clone(&presses),
            Rc::clone(shared),
            Rc::clone(&switch_drawn),
            slint::ComponentHandle::as_weak(window),
        );
        window.on_id_chats_left(move || {
            if let Some(id) = drawn.take() {
                if let Some(window) = weak.upgrade() {
                    window.set_id_snack_shown(false);
                }
                press(&p, &s, IdentityIntent::SnackbarLeft(id));
            }
        });
        // Your identities: a row and its Try again by their place as last
        // drawn, Add on its own.
        let list_keys: Rc<RefCell<Vec<IdentityKey>>> = Rc::new(RefCell::new(Vec::new()));
        let at = |keys: &RefCell<Vec<IdentityKey>>, at: i32| {
            usize::try_from(at)
                .ok()
                .and_then(|at| keys.borrow().get(at).cloned())
        };
        let (p, s, listed) = (
            Rc::clone(&presses),
            Rc::clone(shared),
            Rc::clone(&list_keys),
        );
        window.on_id_list_chosen(move |place| {
            if let Some(key) = at(&listed, place) {
                press(&p, &s, IdentityIntent::OpenRow(key));
            }
        });
        let (p, s, listed) = (
            Rc::clone(&presses),
            Rc::clone(shared),
            Rc::clone(&list_keys),
        );
        window.on_id_list_try_again(move |place| {
            if let Some(key) = at(&listed, place) {
                press(&p, &s, IdentityIntent::TryAgain(key));
            }
        });
        window.on_id_list_add(on(IdentityIntent::Add));
        // The overflow's items by their key, naming the identity whose
        // overflow was drawn.
        let overflow_key: Rc<RefCell<Option<IdentityKey>>> = Rc::new(RefCell::new(None));
        let (p, s, whose) = (
            Rc::clone(&presses),
            Rc::clone(shared),
            Rc::clone(&overflow_key),
        );
        window.on_own_overflow_chosen(move |item| {
            let named = || whose.borrow().clone();
            let intent = match item.as_str() {
                ADD_ANOTHER_ITEM => Some(IdentityIntent::AddAnother),
                MAKE_DEFAULT_ITEM => named().map(IdentityIntent::MakeDefault),
                TURN_OFF_ITEM => named().map(IdentityIntent::TurnOff),
                TURN_ON_ITEM => named().map(IdentityIntent::TurnOn),
                REMOVE_ITEM => named().map(IdentityIntent::Remove),
                _ => None,
            };
            if let Some(intent) = intent {
                press(&p, &s, intent);
            }
        });
        window.on_id_remove_cancel(on(IdentityIntent::RemoveCancel));
        window.on_id_remove_confirm(on(IdentityIntent::RemoveConfirm));
        window.on_id_replace_cancel(on(IdentityIntent::ReplaceCancel));
        window.on_id_replace_confirm(on(IdentityIntent::ReplaceConfirm));
        Self {
            presses,
            rows,
            composer,
            focus_seen: None,
            undo_went_seen: None,
            row_left_seen: None,
            snack_timed: None,
            wait_timer: slint::Timer::default(),
            snack_announced: None,
            model_snack_seen: None,
            send_held: false,
            switcher_rows: Rc::new(VecModel::default()),
            switcher_set: false,
            list_keys,
            list_rows: Rc::new(VecModel::default()),
            list_set: false,
            overflow_key,
            snack_is_change,
            switch_drawn,
            switch_went_seen: None,
            transition_announced: None,
        }
    }

    /// The identity whose overflow the card page draws, which its Make
    /// default and Remove name.
    pub(crate) fn set_overflow_key(&self, key: Option<IdentityKey>) {
        *self.overflow_key.borrow_mut() = key;
    }

    /// Queue `intent` as a press would: how a card page the identities'
    /// model shows says it was left by the page's own Back.
    pub(crate) fn queue(&self, shared: &RefCell<Shared>, intent: IdentityIntent) {
        press(&self.presses, shared, intent);
    }

    /// Draw Your identities (cards §5.1, identities §6.1) and the app
    /// options' item that opens it. The card editor's overflow is the
    /// card page's (`View::render_page_extras`).
    fn render_list(&self, window: &AppWindow, model: &UiModel, host: RuntimeHost) {
        let ids = model.identities();
        window.set_id_listed(ids.shows_identity());
        window.set_identity_options_label(placeholder_en::text(UiText::IdentityOptions).into());
        window.set_identities_title(placeholder_en::text(UiText::IdentitiesTitle).into());
        let page = ids.your_identities();
        *self.list_keys.borrow_mut() = page
            .as_ref()
            .map(|p| p.rows.iter().map(|r| r.key.clone()).collect())
            .unwrap_or_default();
        let rows: Vec<IdListRow> = page.as_ref().map_or_else(Vec::new, |p| {
            p.rows
                .iter()
                .map(|r| {
                    let (try_again, try_enabled, try_progress) = try_again_parts(r.try_again);
                    let state = r.state.as_ref().map(Said::english).unwrap_or_default();
                    let text_of = |t: Option<UiText>| t.map_or("", placeholder_en::text);
                    let description = sentences(
                        [
                            Some(r.second_line_label.english()),
                            r.key_line.map(|t| placeholder_en::text(t).to_owned()),
                            r.default.map(|t| placeholder_en::text(t).to_owned()),
                            r.description.map(|t| placeholder_en::text(t).to_owned()),
                            (!state.is_empty()).then(|| state.clone()),
                            r.card_not_saved.map(|t| placeholder_en::text(t).to_owned()),
                        ]
                        .into_iter()
                        .flatten(),
                    );
                    IdListRow {
                        name: r.name.as_str().into(),
                        name_said: spoken(&r.name).into(),
                        second_line: r.second_line.as_str().into(),
                        key_line: text_of(r.key_line).into(),
                        description: spoken(&description).into(),
                        default: text_of(r.default).into(),
                        in_front: r.in_front,
                        state: state.into(),
                        card_not_saved: text_of(r.card_not_saved).into(),
                        try_again,
                        try_enabled,
                        try_progress,
                    }
                })
                .collect()
        });
        // In place, row by row: a row made again loses the focus it holds.
        let model_rows = &self.list_rows;
        for (at, row) in rows.iter().enumerate() {
            if at < model_rows.row_count() {
                if model_rows.row_data(at).as_ref() != Some(row) {
                    model_rows.set_row_data(at, row.clone());
                }
            } else {
                model_rows.push(row.clone());
            }
        }
        while model_rows.row_count() > rows.len() {
            model_rows.remove(model_rows.row_count() - 1);
        }
        let add = page.as_ref().and_then(|p| p.add);
        let view = IdListView {
            statement: page.as_ref().map_or_else(SharedString::new, |p| {
                placeholder_en::host_text(host, p.statement).into()
            }),
            unlisted: page.as_ref().map_or_else(SharedString::new, |p| {
                placeholder_en::text(p.unlisted).into()
            }),
            no_default: page
                .as_ref()
                .and_then(|p| p.no_default)
                .map_or("", placeholder_en::text)
                .into(),
            rows: ModelRc::from(Rc::clone(&self.list_rows)),
            add_shown: add.is_some(),
            add: add.map_or("", |a| placeholder_en::text(a.text)).into(),
            add_enabled: add.is_some_and(|a| a.disabled.is_none()),
            add_reason: add
                .and_then(|a| a.disabled)
                .map_or("", placeholder_en::text)
                .into(),
            limit: add
                .and_then(|a| a.limit)
                .map_or("", placeholder_en::text)
                .into(),
        };
        // Set again only when what it holds besides the rows changed: the
        // rows model never compares equal to itself.
        let drawn = window.get_id_list();
        let same = self.list_set
            && drawn.statement == view.statement
            && drawn.unlisted == view.unlisted
            && drawn.no_default == view.no_default
            && drawn.add_shown == view.add_shown
            && drawn.add == view.add
            && drawn.add_enabled == view.add_enabled
            && drawn.add_reason == view.add_reason
            && drawn.limit == view.limit;
        if !same {
            window.set_id_list(view);
        }
    }

    /// Where focus goes from the change's Undo that went, by anything but
    /// its press, since the last render: from `placed`, this render's page
    /// focus and whether its control is new, kept when it names one or a
    /// switch focus was `taken`; else, on an identity's page, the page's
    /// button while it is drawn, else the title; on any other card page
    /// -- the Contacts list, a contact's page, Your identities, the add
    /// form -- the title of the page shown, as identities F16 gives for
    /// an Undo withdrawn while focused (cards §5.2, "When a snackbar goes
    /// while its Undo has focus";
    /// `an_undo_going_on_another_card_page_gives_focus_to_its_title`). On
    /// Chats, which has no card page, nothing: a change's snackbar there
    /// is Chats' pane's, and moving focus from it is not this rule's.
    /// Read before the draw drops the Undo, so its key is still the focus
    /// id.
    fn went_to(
        &mut self,
        window: &AppWindow,
        model: &UiModel,
        placed: (Option<String>, bool),
        taken: bool,
    ) -> (Option<String>, bool) {
        let went = model.identities().undo_went();
        if went.is_none_or(|w| self.undo_went_seen.is_some_and(|seen| w <= seen)) {
            return placed;
        }
        self.undo_went_seen = went;
        if placed.0.is_some() || taken || window.get_focus_id() != CHANGE_UNDO_FOCUS {
            return placed;
        }
        match window.get_cards_page() {
            crate::generated::CardsPage::None => return placed,
            crate::generated::CardsPage::OwnCard => {}
            _ => return (Some(LIST_TITLE_FOCUS.to_owned()), false),
        }
        if window.get_own_overflow_shown() {
            (Some(OVERFLOW_FOCUS.to_owned()), true)
        } else {
            (Some(LIST_TITLE_FOCUS.to_owned()), false)
        }
    }

    /// Where the model's focus request for a page puts focus, and whether
    /// the control may be one this render makes: Your identities' title
    /// (F4), the row Done or a Remove named (F6, F9, F11), the limit (F8);
    /// the Remove dialog's Cancel (F10); the overflow button (F29, F31's
    /// Undo); the page's title once the button is gone under focus (F31);
    /// from an Undo, held or not, whose snackbar a change's end replaced,
    /// the new Undo, the button or the title (cards §5.2);
    /// Chats' title (F11, F22). The row in place of one that left by the
    /// rule is [`Self::row_left_focus`]'s, not a request's.
    fn page_focus(
        &self,
        window: &AppWindow,
        model: &UiModel,
        to: IdentityFocus,
    ) -> Option<(String, bool)> {
        let ids = model.identities();
        // A page over the list -- the add form -- keeps its own focus.
        if ids.add_form().is_some() {
            return None;
        }
        let on = window.get_focus_id();
        match to {
            IdentityFocus::IdentitiesTitle if ids.identities_open() => {
                Some((LIST_TITLE_FOCUS.to_owned(), false))
            }
            IdentityFocus::Row => {
                let row = ids.focus_row()?;
                let at = self.list_keys.borrow().iter().position(|k| k == row)?;
                Some((format!("identities-row:{at}"), false))
            }
            IdentityFocus::Limit if ids.identities_open() => Some((LIMIT_FOCUS.to_owned(), false)),
            IdentityFocus::RemoveCancel if ids.remove_dialog().is_some() => {
                Some((REMOVE_CANCEL_FOCUS.to_owned(), true))
            }
            IdentityFocus::OverflowButton
                if window.get_cards_page() == crate::generated::CardsPage::OwnCard =>
            {
                Some((OVERFLOW_FOCUS.to_owned(), true))
            }
            // Moves focus from the button or its open menu, on the page the
            // change ran on (the menu closing), and from a held Undo the end's snackbar replaced, on
            // whichever identity's page is in front; focus anywhere else
            // stays (cards §5.2, "While a change runs";
            // `a_held_undo_is_named_waiting_and_its_focus_goes_to_the_button_at_the_end`,
            // `a_held_undo_on_another_page_gives_focus_to_the_new_undo`,
            // `focus_on_another_pages_button_stays_when_a_change_ends`).
            IdentityFocus::ChangeEnded { button_left, undo }
                if window.get_cards_page() == crate::generated::CardsPage::OwnCard =>
            {
                let on_changed = ids.changed_page().is_some()
                    && self.overflow_key.borrow().as_ref() == ids.changed_page();
                // `button_left` is the changed page's; another page's
                // button is as this render's cards pass set it, which
                // runs before this one.
                let button = if on_changed {
                    button_left
                } else {
                    window.get_own_overflow_shown()
                };
                let menu_open = window.get_own_menu_open();
                // Focus on the button, or on an item of its open menu
                // (`own-` and the item's key): the menu may be opened
                // while the change runs.
                let on_button_or_menu =
                    on == OVERFLOW_FOCUS || (menu_open && on.starts_with("own-"));
                match on.as_str() {
                    // The end changes what the menu offers, so an open one
                    // closes though its button stays: a press on an item
                    // not read would act on what is no longer offered.
                    // `app.slint`'s F28 handler closes it too when the
                    // button goes, and puts focus on the same title.
                    _ if on_changed && on_button_or_menu && (menu_open || !button_left) => {
                        window.set_own_menu_open(false);
                        if button_left {
                            Some((OVERFLOW_FOCUS.to_owned(), true))
                        } else {
                            Some((LIST_TITLE_FOCUS.to_owned(), false))
                        }
                    }
                    CHANGE_UNDO_FOCUS if undo => Some((CHANGE_UNDO_FOCUS.to_owned(), true)),
                    CHANGE_UNDO_FOCUS if button => Some((OVERFLOW_FOCUS.to_owned(), true)),
                    CHANGE_UNDO_FOCUS => Some((LIST_TITLE_FOCUS.to_owned(), false)),
                    _ => None,
                }
            }
            IdentityFocus::ChatsTitle => Some((CHATS_TITLE_FOCUS.to_owned(), true)),
            // Replace with a new identity (identity-key §8): the dialog's
            // Cancel, and on the card page the key block's controls and
            // lines, each made by the render that asks for it.
            IdentityFocus::ReplaceCancel if ids.replace_dialog().is_some() => {
                Some((REPLACE_CANCEL_FOCUS.to_owned(), true))
            }
            IdentityFocus::ReplaceAction
            | IdentityFocus::ReplaceProgress
            | IdentityFocus::ReplaceBefore(_)
            | IdentityFocus::ReplaceAfter
            | IdentityFocus::ReplaceRefused
            | IdentityFocus::KeyReplaced
                if Self::replace_page_shown(window, model) =>
            {
                Some((replace_focus_key(to)?, true))
            }
            // A run ended offered on a block that draws no stop: the page's
            // title, where §4.1's page opens focus.
            IdentityFocus::ReplaceTitle if Self::replace_page_shown(window, model) => {
                Some((crate::cards::CARDS_TITLE_FOCUS.to_owned(), false))
            }
            // A list held the new identity of a record kept
            // `ReplacedByUnknown`: focus on Replace, `KeyReplacedByUnknown`
            // or `KeyReplaceRefused`, which the render takes away, goes to
            // `KeyReplacedBy`; anywhere else, or on another page, it stays
            // (identity-key §8;
            // `a_list_holding_the_new_identity_focuses_replaced_by_from_the_block_alone`).
            IdentityFocus::ReplacedByIfOnBlock
                if Self::replace_page_shown(window, model)
                    && [
                        IdentityFocus::ReplaceAction,
                        IdentityFocus::ReplaceAfter,
                        IdentityFocus::ReplaceRefused,
                    ]
                    .into_iter()
                    .filter_map(replace_focus_key)
                    .any(|k| k == on.as_str()) =>
            {
                Some((replace_focus_key(IdentityFocus::ReplaceBefore(0))?, true))
            }
            _ => None,
        }
    }

    /// Where an identity's leaving by the rule (F22,
    /// [`interweave_human_ui_model::Identities::row_left`]) puts focus:
    /// the row in place of the one that left, when focus was on that row
    /// in Your identities or the switcher (the switcher's rows take it
    /// from within, so `None` is returned for them); anywhere else it
    /// stays. Apart from [`Self::page_focus`]: the slot's request of the
    /// same render -- a change's end -- acts only on a card page, never on
    /// a row, so each acts where the other does not
    /// (`a_leaving_and_a_change_end_in_one_render_each_move_their_focus`).
    fn row_left_focus(
        &self,
        window: &AppWindow,
        model: &UiModel,
        drawn: &Drawn,
    ) -> Option<(String, bool)> {
        let ids = model.identities();
        if ids.add_form().is_some() {
            return None;
        }
        let on = window.get_focus_id();
        let (left, row) = (ids.focus_from()?, ids.focus_row()?);
        let was = |place: Option<&str>, keys: &[IdentityKey]| {
            place
                .and_then(|at| at.parse::<usize>().ok())
                .and_then(|at| keys.get(at))
                == Some(left)
        };
        if was(on.strip_prefix("identities-row:"), &drawn.list) {
            let at = self.list_keys.borrow().iter().position(|k| k == row)?;
            return Some((format!("identities-row:{at}"), true));
        }
        if was(on.strip_prefix("identity-row:"), &drawn.switcher) {
            let at = self.rows.borrow().iter().position(|k| k == row)?;
            window.set_id_switcher_focus(format!("row:{at}").into());
            window.set_id_switcher_focus_seq(window.get_id_switcher_focus_seq().wrapping_add(1));
        }
        None
    }

    /// Where focus on a row, or on its Try again, goes when its identity's
    /// row moved since the last render (one held again above it, the held
    /// order changed): to the same control of the row its identity is
    /// drawn on now -- its row, or its Try again while it still offers one,
    /// else its row -- in Your identities, or in the switcher, which takes
    /// it from within (so `None` is returned for it). Both are drawn in
    /// place by index, so either left alone would sit on another
    /// identity's control. Focus on a row whose identity stays where it
    /// was, or left, or anywhere else, is not this rule's
    /// (`a_row_held_again_above_the_focused_one_keeps_focus_on_its_identity`,
    /// `a_try_again_held_again_below_another_keeps_focus_on_its_identity`).
    fn row_moved_focus(
        &self,
        window: &AppWindow,
        model: &UiModel,
        drawn: &Drawn,
    ) -> Option<String> {
        let ids = model.identities();
        if ids.add_form().is_some() {
            return None;
        }
        let on = window.get_focus_id();
        let moved = |place: Option<&str>, before: &[IdentityKey], now: &[IdentityKey]| {
            let at = place?.parse::<usize>().ok()?;
            let key = before.get(at)?;
            let to = now.iter().position(|k| k == key)?;
            (to != at).then_some(to)
        };
        let list = self.list_keys.borrow();
        if let Some(to) = moved(on.strip_prefix("identities-row:"), &drawn.list, &list) {
            return Some(format!("identities-row:{to}"));
        }
        if let Some(to) = moved(on.strip_prefix("identities-try-again:"), &drawn.list, &list) {
            let offers = ids
                .your_identities()
                .and_then(|p| p.rows.into_iter().nth(to))
                .is_some_and(|r| r.try_again.is_some());
            let control = if offers { "try-again" } else { "row" };
            return Some(format!("identities-{control}:{to}"));
        }
        let rows = self.rows.borrow();
        let switcher_to = moved(on.strip_prefix("identity-row:"), &drawn.switcher, &rows)
            .map(|to| format!("row:{to}"))
            .or_else(|| {
                let to = moved(
                    on.strip_prefix("identity-try-again:"),
                    &drawn.switcher,
                    &rows,
                )?;
                let offers = ids
                    .switcher()
                    .and_then(|s| s.rows.into_iter().nth(to))
                    .is_some_and(|r| r.try_again.is_some());
                Some(if offers {
                    format!("try-again:{to}")
                } else {
                    format!("row:{to}")
                })
            });
        if let Some(to) = switcher_to {
            window.set_id_switcher_focus(to.into());
            window.set_id_switcher_focus_seq(window.get_id_switcher_focus_seq().wrapping_add(1));
        }
        None
    }

    /// Whether the card page shown is the one a replacement's focus
    /// request is about ([`interweave_human_ui_model::Identities::replace_focus_page`]):
    /// the page of the identity opened over Your identities, else the
    /// card of the identity in front, as the card page draws it. Another
    /// identity's page keeps focus where it is, though its key block draws
    /// the same controls -- a line left by an earlier run of its own
    /// (identity-key §8;
    /// `another_identitys_run_ending_leaves_focus_on_the_page_shown`).
    fn replace_page_shown(window: &AppWindow, model: &UiModel) -> bool {
        if window.get_cards_page() != crate::generated::CardsPage::OwnCard {
            return false;
        }
        let ids = model.identities();
        let Some(about) = ids.replace_focus_page() else {
            return false;
        };
        let shown = ids
            .identity_page()
            .map(|p| p.key)
            .or_else(|| ids.front().cloned());
        shown.as_ref() == Some(about)
    }

    /// Draw the Remove dialog (identities §7) while the model holds it.
    fn render_remove_dialog(window: &AppWindow, model: &UiModel) {
        let dialog = model.identities().remove_dialog();
        let shown = dialog.map_or_else(RemoveDialogShown::default, |d| {
            let loses: Vec<SharedString> = d.loses.iter().map(|s| s.english().into()).collect();
            RemoveDialogShown {
                open: true,
                title: d.title.english().into(),
                loses: ModelRc::from(Rc::new(VecModel::from(loses))),
                may_have_reached: d
                    .may_have_reached
                    .as_ref()
                    .map(Said::english)
                    .unwrap_or_default()
                    .into(),
                others_keep: d.others_keep.english().into(),
                cancel: placeholder_en::text(d.cancel.text).into(),
                remove: placeholder_en::text(d.remove.text).into(),
                remove_name: d
                    .remove
                    .running_name
                    .as_ref()
                    .map(Said::english)
                    .unwrap_or_default()
                    .into(),
                running: d.remove.progress,
            }
        });
        // Set again only when what it says changed: the lines' model never
        // compares equal to itself, and a dialog made again loses the focus
        // it holds.
        let drawn = window.get_id_remove();
        let lines_same = drawn.loses.row_count() == shown.loses.row_count()
            && (0..drawn.loses.row_count())
                .all(|i| drawn.loses.row_data(i) == shown.loses.row_data(i));
        let same = drawn.open == shown.open
            && lines_same
            && drawn.title == shown.title
            && drawn.may_have_reached == shown.may_have_reached
            && drawn.others_keep == shown.others_keep
            && drawn.cancel == shown.cancel
            && drawn.remove == shown.remove
            && drawn.remove_name == shown.remove_name
            && drawn.running == shown.running;
        if !same {
            window.set_id_remove(shown);
        }
    }

    /// Draw the Replace or Finish dialog (identity-key §5.2, §5.3) while
    /// the model holds one with its count told.
    fn render_replace_dialog(window: &AppWindow, model: &UiModel) {
        let shown =
            model
                .identities()
                .replace_dialog()
                .map_or_else(ReplaceDialogShown::default, |d| {
                    let lines: Vec<SharedString> =
                        d.lines.iter().map(|s| s.english().into()).collect();
                    ReplaceDialogShown {
                        open: true,
                        title: d.title.english().into(),
                        lines: ModelRc::from(Rc::new(VecModel::from(lines))),
                        cancel: placeholder_en::text(d.cancel).into(),
                        confirm: placeholder_en::text(d.confirm).into(),
                        danger: d.danger,
                    }
                });
        // Set again only when what it says changed: a dialog made again
        // loses the focus it holds.
        let drawn = window.get_id_replace();
        let lines_same = drawn.lines.row_count() == shown.lines.row_count()
            && (0..drawn.lines.row_count())
                .all(|i| drawn.lines.row_data(i) == shown.lines.row_data(i));
        let same = drawn.open == shown.open
            && lines_same
            && drawn.title == shown.title
            && drawn.cancel == shown.cancel
            && drawn.confirm == shown.confirm
            && drawn.danger == shown.danger;
        if !same {
            window.set_id_replace(shown);
        }
    }

    /// Draw the model's identities: the switch, the switcher, the switch's
    /// snackbar, the composer's line and Your identities. Returns what to
    /// announce -- the switch's snackbar as it opens -- and where to move
    /// focus.
    pub(crate) fn render(
        &mut self,
        window: &AppWindow,
        model: &UiModel,
        shared: &Rc<RefCell<Shared>>,
        host: RuntimeHost,
        monotonic: &Rc<dyn Fn() -> Instant>,
    ) -> Rendered {
        let ids = model.identities();
        let mut page_focus = None;
        let before = Drawn {
            list: self.list_keys.borrow().clone(),
            switcher: self.rows.borrow().clone(),
        };
        self.render_list(window, model, host);
        Self::render_remove_dialog(window, model);
        Self::render_replace_dialog(window, model);
        // CardDiscardChanges is open while the model holds a switch, and
        // only then: whatever closed it in the window -- its page closed
        // under it, its answer refused at the press bound -- it opens
        // again while the hold stands, and it closes once the model drops
        // the hold. Its answer closes it in the window before the root
        // takes it, so while that answer waits in the queue nothing is
        // opened or closed: it is the model's to take
        // (`the_switch_dialog_is_open_while_the_model_holds_the_switch`
        // in tests/identities.rs).
        let answer_waits = self.presses.borrow().queue.iter().any(|i| {
            matches!(
                i,
                IdentityIntent::DiscardChanges | IdentityIntent::KeepEditing
            )
        });
        if !answer_waits {
            if !ids.discard_asked() {
                window.invoke_switch_ask_dropped();
            } else if !window.get_own_discard_open() {
                window.invoke_ask_for_switch();
            }
        }

        let switch = ids.switch_view();
        window.set_id_switch(switch.as_ref().map_or_else(IdSwitch::default, |v| {
            IdSwitch {
                shown: true,
                name: v.name.as_str().into(),
                least: v.least.as_str().into(),
                leasts: v.leasts.join("\n").into(),
                accessible: spoken(&sentences(v.accessible.iter().map(Said::english))).into(),
                badge: v.badge.is_some(),
                count: v
                    .badge
                    .filter(|b| b.unread > 0)
                    .map(|b| b.unread.to_string())
                    .unwrap_or_default()
                    .into(),
            }
        }));

        let switcher = ids.switcher().filter(|_| ids.switcher_open());
        *self.rows.borrow_mut() = switcher
            .as_ref()
            .map(|s| s.rows.iter().map(|r| r.key.clone()).collect())
            .unwrap_or_default();
        let rows: Vec<IdRow> = switcher.as_ref().map_or_else(Vec::new, |s| {
            s.rows
                .iter()
                .map(|r| {
                    let (try_again, try_enabled, try_progress) = try_again_parts(r.try_again);
                    let not_sent = r.not_sent.map(placeholder_en::text).unwrap_or_default();
                    let state = r.state.as_ref().map(Said::english).unwrap_or_default();
                    let description = sentences(
                        [
                            Some(r.second_line_label.english()),
                            r.unread_said.as_ref().map(Said::english),
                            (!not_sent.is_empty()).then(|| not_sent.to_owned()),
                            (!state.is_empty()).then(|| state.clone()),
                        ]
                        .into_iter()
                        .flatten(),
                    );
                    IdRow {
                        name: r.name.as_str().into(),
                        name_said: spoken(&r.name).into(),
                        second_line: r.second_line.as_str().into(),
                        description: spoken(&description).into(),
                        unread: if r.unread == 0 {
                            SharedString::new()
                        } else {
                            r.unread.to_string().into()
                        },
                        not_sent: not_sent.into(),
                        state: state.into(),
                        try_again,
                        try_enabled,
                        try_progress,
                        chosen: r.chosen,
                    }
                })
                .collect()
        });
        // In place, row by row: a row made again loses the focus it holds,
        // and a render while the switcher is open must not take it
        // (`tab_reaches_the_switch_and_every_stop_of_the_switcher`, whose
        // arrows render between their presses).
        let model_rows = &self.switcher_rows;
        for (at, row) in rows.iter().enumerate() {
            if at < model_rows.row_count() {
                if model_rows.row_data(at).as_ref() != Some(row) {
                    model_rows.set_row_data(at, row.clone());
                }
            } else {
                model_rows.push(row.clone());
            }
        }
        while model_rows.row_count() > rows.len() {
            model_rows.remove(model_rows.row_count() - 1);
        }
        let (open, title, identities) = switcher.as_ref().map_or_else(
            || (false, SharedString::new(), SharedString::new()),
            |s| {
                (
                    true,
                    placeholder_en::text(s.title).into(),
                    placeholder_en::text(s.identities).into(),
                )
            },
        );
        let drawn = window.get_id_switcher();
        if !self.switcher_set
            || drawn.open != open
            || drawn.title != title
            || drawn.identities != identities
        {
            self.switcher_set = true;
            window.set_id_switcher(IdSwitcherView {
                open,
                title,
                rows: ModelRc::from(Rc::clone(&self.switcher_rows)),
                identities,
            });
        }

        // The line above Send names the conversation's identity, which is
        // the one in front: only its conversations are shown (cards
        // §5.7.2).
        let line = ids.front().and_then(|k| ids.composer(k));
        *self.composer.borrow_mut() = line.as_ref().and(ids.front().cloned());
        let shown_line = line.as_ref().filter(|l| l.line.is_some());
        window.set_id_composer(shown_line.map_or_else(IdComposer::default, |l| {
            let text = l.line.as_ref().map(Said::english).unwrap_or_default();
            let (try_again, try_enabled, try_progress) = try_again_parts(l.try_again);
            IdComposer {
                shown: true,
                line_said: spoken(&text).into(),
                line: text.into(),
                try_again,
                try_enabled,
                try_progress,
            }
        }));
        let mut focus = self.render_send(window, line.as_ref());

        let mut said = self.render_snack(window, model, shared, monotonic);

        // A notification of another identity opening: its transition over
        // the window, said once as it appears (identities §12, WCAG
        // 4.1.3), before anything else this render says.
        let transition = ids.transition();
        let drawn_text = transition.as_ref().map(|t| t.said.english());
        window.set_id_transition(IdTransition {
            shown: transition.is_some(),
            said: drawn_text.as_deref().map(spoken).unwrap_or_default().into(),
            text: drawn_text.clone().unwrap_or_default().into(),
        });
        let appeared = transition.as_ref().map(|t| &t.to);
        if appeared != self.transition_announced.as_ref() {
            self.transition_announced = appeared.cloned();
            // The layer is made by this render and takes the focus.
            if appeared.is_some() {
                page_focus = Some(TRANSITION_FOCUS.to_owned());
            }
            if let Some(text) = drawn_text {
                said = Some(said.map_or_else(
                    || text.clone(),
                    |snack| {
                        fill(
                            placeholder_en::text(UiText::AnnounceBoth),
                            &[("first", &text), ("rest", &snack)],
                        )
                    },
                ));
            }
        }

        // The model's focus request, once: the switcher's title takes focus
        // as it opens on its own (F1), so it is not asked here.
        let mut appears = page_focus.is_some();
        if let Some((seq, to)) = ids.focus_request()
            && self.focus_seen.is_none_or(|seen| seq > seen)
        {
            self.focus_seen = Some(seq);
            if to == IdentityFocus::Switch && switch.is_some() {
                focus = Some(SWITCH_FOCUS);
            }
            if let Some((target, made)) = self.page_focus(window, model, to) {
                page_focus = Some(target);
                appears = made;
            }
        }
        // The leaving's own mark, in the same render as the request: each
        // moves focus only from a place the other does not act on, so
        // where the request placed nothing the row's is taken
        // (a_leaving_and_a_change_end_in_one_render_each_move_their_focus).
        if let Some(mark) = ids.row_left()
            && self.row_left_seen.is_none_or(|seen| mark > seen)
        {
            self.row_left_seen = Some(mark);
            if let Some((target, made)) = self.row_left_focus(window, model, &before)
                && page_focus.is_none()
            {
                page_focus = Some(target);
                appears = made;
            }
        }
        // Rows are drawn in place by index, so a row held again above the
        // focused one -- or any reorder -- would leave focus on the index,
        // another identity's row or Try again, with nothing asked. Every
        // render, with nothing else placing focus, it follows its
        // identity; the leaving row above has already moved it, and finds
        // its identity gone here (`a_row_held_again_above_the_focused_one_keeps_focus_on_its_identity`).
        if page_focus.is_none()
            && let Some(target) = self.row_moved_focus(window, model, &before)
        {
            page_focus = Some(target);
            appears = true;
        }
        (page_focus, appears) = self.went_to(window, model, (page_focus, appears), focus.is_some());
        let taken = focus.is_some() || page_focus.is_some() || switch.is_none();
        focus = self.switch_back_went(window, model, taken).or(focus);
        Rendered {
            said,
            focus,
            page_focus,
            appears,
        }
    }

    /// Draw Send by the composer's `line`: the name does not depend on
    /// the state; a disabled control adds the state's text as its
    /// description (identities §5.2). Returns the composer's field as the
    /// focus when Send is held back while it has focus, which stays
    /// there (F21).
    fn render_send(
        &mut self,
        window: &AppWindow,
        line: Option<&interweave_human_ui_model::ComposerLine>,
    ) -> Option<&'static str> {
        let (send_name, send_description, held) = match line.map(|l| &l.send) {
            Some(SendControl::Enabled { name }) => (name.as_ref().map(Said::english), None, false),
            Some(SendControl::Disabled { name, reason }) => (
                name.as_ref().map(Said::english),
                reason.as_ref().map(Said::english),
                true,
            ),
            None => (None, None, false),
        };
        window.set_send_description(send_description.unwrap_or_default().into());
        window.set_send_label(
            send_name
                .unwrap_or_else(|| placeholder_en::text(UiText::Send).to_owned())
                .into(),
        );
        window.set_id_send_held(held);
        let focus = (held && !self.send_held && window.get_focus_id() == SEND_FOCUS)
            .then_some(COMPOSER_FOCUS);
        self.send_held = held;
        focus
    }

    /// The switch, when the switch's snackbar went, by anything but Switch
    /// back, a switch or Chats left, since the last render, with focus on
    /// Switch back: the switch is on every screen that snackbar shows on
    /// (cards §5.2, "When a snackbar goes while its Undo has focus";
    /// `switch_back_gone_at_its_time_gives_focus_to_the_switch`). Nothing
    /// when focus was `taken` by the act's own request, or the switch is
    /// not drawn. Read before the draw drops Switch back, so its key is
    /// still the focus id. Each going is taken once, whether or not focus
    /// moves, or it would move focus later from a newer snackbar's Switch
    /// back.
    fn switch_back_went(
        &mut self,
        window: &AppWindow,
        model: &UiModel,
        taken: bool,
    ) -> Option<&'static str> {
        let went = model.identities().switch_went();
        if went.is_none_or(|w| self.switch_went_seen.is_some_and(|seen| w <= seen)) {
            return None;
        }
        self.switch_went_seen = went;
        (!taken && window.get_focus_id() == SWITCH_BACK_FOCUS).then_some(SWITCH_FOCUS)
    }

    /// Draw the identity snackbar -- a switch's, Done's, or a change's --
    /// and return what to announce as it opens.
    fn render_snack(
        &mut self,
        window: &AppWindow,
        model: &UiModel,
        shared: &Rc<RefCell<Shared>>,
        monotonic: &Rc<dyn Fn() -> Instant>,
    ) -> Option<String> {
        let ids = model.identities();
        // The switch's snackbar: one at a time with the model's own. A
        // switch closes the one up before it (cards §5.7.3), and a later
        // one of the model's takes its place.
        let model_snack = model.snackbar().map(|s| s.id);
        let model_snack_new = model_snack.is_some() && model_snack != self.model_snack_seen;
        self.model_snack_seen = model_snack;
        // Done's ConfirmIdentityAdded takes the same place, with no
        // action, and so does a change's -- a Remove's end, Make default's
        // with its Undo (cards §5.2); the model holds one at a time.
        let change = ids.change_snackbar().map(|(id, said)| {
            let undo = ids.change_undo();
            (
                id,
                said.english(),
                undo.map_or("", |u| placeholder_en::text(u.text)),
                undo.is_none_or(|u| u.enabled),
            )
        });
        let is_change = change.is_some();
        // The switch's shows only on Chats (cards §5.7.3, "Where the
        // switch's snackbar shows, and when it closes"): one up while Chats
        // is not shown is closed, as `chats-shown` going false closes it,
        // and one whose close waits for the root is not drawn again
        // (`a_switch_snackbar_up_while_chats_is_covered_is_closed_not_drawn`).
        let switch = ids.switch_snackbar().filter(|s| {
            let left = IdentityIntent::SnackbarLeft(s.id);
            if self.presses.borrow().queue.contains(&left) {
                return false;
            }
            if !window.get_chats_shown() {
                press(&self.presses, shared, left);
                return false;
            }
            true
        });
        self.switch_drawn.set(switch.map(|s| s.id));
        let mut snack = switch
            .map(|s| {
                (
                    s.id,
                    s.snackbar.said.english(),
                    placeholder_en::text(s.snackbar.action),
                    true,
                )
            })
            .or_else(|| {
                ids.added_snackbar()
                    .map(|(id, said)| (id, said.english(), "", true))
            })
            .or(change);
        let is_change = is_change && switch.is_none() && ids.added_snackbar().is_none();
        self.snack_is_change.set(is_change);
        // A change's snackbar shows on the card page in front, where its
        // page was; on Chats it is Chats' pane's.
        window.set_id_snack_on_cards(
            is_change && window.get_cards_page() != crate::generated::CardsPage::None,
        );
        let snack_new = snack
            .as_ref()
            .is_some_and(|s| self.snack_announced.is_none_or(|seen| s.0 > seen));
        if let Some(s) = &snack
            && model_snack_new
            && !snack_new
        {
            press(&self.presses, shared, IdentityIntent::SnackbarClosed(s.0));
            snack = None;
        }
        let mut said = None;
        if let Some((id, text, action, _)) = &snack {
            let id = *id;
            if snack_new {
                // Announced once, as it opens (identities §6.2 step 4).
                self.snack_announced = self.snack_announced.max(Some(id));
                said = Some(text.clone());
                if let Some(id) = model_snack {
                    enqueue(shared, Input::SnackClosed(id));
                }
            }
            if self.snack_timed != Some(id) {
                self.snack_timed = Some(id);
                let (presses, shared) = (Rc::clone(&self.presses), Rc::clone(shared));
                let ms = shared.borrow().touch.snackbar_ms;
                if action.is_empty() {
                    // No action to be on the way to: the fixed time.
                    slint::Timer::single_shot(Duration::from_millis(ms), move || {
                        press(&presses, &shared, IdentityIntent::SnackbarClosed(id));
                    });
                } else {
                    // Its time waits while focus is between the control it
                    // was left on and its action (message-swipe section 6,
                    // `snack_wait`); the pointer's report stands as it is,
                    // for the instance it is on may be the one it was on.
                    let wait = snack_wait::SnackWait::new(
                        id,
                        ms,
                        monotonic(),
                        snack_wait::Anchor::Untaken,
                    );
                    let closing = Rc::clone(&shared);
                    snack_wait::start(
                        &shared,
                        window,
                        &self.wait_timer,
                        monotonic,
                        snack_wait::Kind::Identity,
                        snack_wait::Running {
                            wait,
                            surface: snack_wait::Surface::Identity,
                        },
                        // Closed through the identity press queue, as the
                        // window's own close is.
                        Box::new(move |id| {
                            press(&presses, &closing, IdentityIntent::SnackbarClosed(id));
                        }),
                    );
                }
            }
        }
        // The clock follows its snackbar: another or none dropped, and the
        // pointer's report goes with the snackbar it was on.
        snack_wait::follow(
            shared,
            &self.wait_timer,
            snack_wait::Kind::Identity,
            snack.as_ref().map(|s| s.0),
            |_| {},
        );
        if snack.is_none() {
            window.set_id_snack_pointer_on(false);
        }
        window.set_id_snack_shown(snack.is_some());
        if let Some((id, text, action, enabled)) = snack {
            window.set_id_snack_id(i32::try_from(id).unwrap_or(i32::MAX));
            window.set_id_snack_text(text.into());
            window.set_id_snack_action(action.into());
            window.set_id_snack_action_enabled(enabled);
            // Disabled only while a change holds it: its name says why,
            // its label stays (cards §5.2, "While a change runs";
            // `a_held_undo_is_named_waiting_and_its_focus_goes_to_the_button_at_the_end`).
            window.set_id_snack_action_name(if enabled {
                SharedString::new()
            } else {
                placeholder_en::text(UiText::IdentityUndoWaiting).into()
            });
        }
        said
    }
}

impl View {
    /// The person's acts on the identity switch, the switcher, its
    /// snackbar and the composer's Try again since the last take, in
    /// order, for the root to apply (`Identities::act`) before the next
    /// render.
    pub fn take_identity_intents(&mut self) -> Vec<IdentityIntent> {
        self.identities
            .presses
            .borrow_mut()
            .queue
            .drain(..)
            .collect()
    }

    /// How many identity presses were refused at the cap since the view
    /// was made.
    #[must_use]
    pub fn refused_identity_intents(&self) -> u64 {
        self.identities.presses.borrow().refused
    }

    /// Whether the card editor or an identity's page shows with an
    /// unsaved change: the `unsaved_edit` a switch is decided with
    /// (`Identities::act`), so that `CardDiscardChanges` is asked first
    /// (cards §5.2, §5.7.3). The window's own test, the one every other
    /// way off the editor asks (app.slint's `editor-unsaved`).
    #[must_use]
    pub fn unsaved_edit(&self) -> bool {
        self.window.invoke_editor_unsaved()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presses_past_the_cap_are_refused() {
        let mut presses = Presses::default();
        for _ in 0..PRESS_CAP {
            assert!(presses.push(IdentityIntent::OpenSwitcher));
        }
        assert!(!presses.push(IdentityIntent::CloseSwitcher));
        assert_eq!(presses.queue.len(), PRESS_CAP);
        assert_eq!(presses.refused, 1);
        assert_eq!(
            presses.queue.back(),
            Some(&IdentityIntent::OpenSwitcher),
            "the refused press is not queued"
        );
    }

    #[test]
    fn sentences_are_joined_with_one_full_stop() {
        assert_eq!(
            sentences([
                "Identity: A. Switch identity".to_owned(),
                "2 unread".to_owned()
            ]),
            "Identity: A. Switch identity. 2 unread"
        );
        assert_eq!(sentences(["One.".to_owned(), "Two".to_owned()]), "One. Two");
        assert_eq!(sentences(["Alone".to_owned()]), "Alone");
    }
}
