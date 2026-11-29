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

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::time::Duration;

use interweave_human_ui_model::{
    IdentityFocus, IdentityIntent, IdentityKey, RuntimeHost, Said, SendControl, TryAgainControl,
    UiModel, UiText, cluster, placeholder_en,
};
use slint::{Model as _, ModelRc, SharedString, VecModel};

use crate::generated::{
    AppWindow, IdComposer, IdListRow, IdListView, IdRow, IdSwitch, IdSwitcherView,
};
use crate::{Input, Shared, View, enqueue};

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
    /// The switch's snackbar whose time runs, by id.
    snack_timed: Option<u64>,
    /// The switch's snackbar last announced, by id.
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
}

/// What [`IdentityViews::render`] asks of the view: what to announce,
/// focus on a control already drawn, and focus on one the render that
/// asks may make -- Your identities' title, a row, the limit's line.
#[derive(Debug, Default)]
pub(crate) struct Rendered {
    pub(crate) said: Option<String>,
    pub(crate) focus: Option<&'static str>,
    pub(crate) page_focus: Option<String>,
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

/// A text as a screen reader is given it (app.slint's `Drawn.spoken`).
fn spoken(text: &str) -> String {
    cluster::spoken(text, placeholder_en::text(UiText::ReplacedCharacter)).into_owned()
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
        let (p, s) = (Rc::clone(&presses), Rc::clone(shared));
        window.on_id_snack_pressed(move |id| {
            if let Ok(id) = u64::try_from(id) {
                press(&p, &s, IdentityIntent::SwitchBack(id));
            }
        });
        let (p, s) = (Rc::clone(&presses), Rc::clone(shared));
        window.on_id_snack_closed(move |id| {
            if let Ok(id) = u64::try_from(id) {
                press(&p, &s, IdentityIntent::SnackbarClosed(id));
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
        window.on_id_add_another(on(IdentityIntent::AddAnother));
        Self {
            presses,
            rows,
            composer,
            focus_seen: None,
            snack_timed: None,
            snack_announced: None,
            model_snack_seen: None,
            send_held: false,
            switcher_rows: Rc::new(VecModel::default()),
            switcher_set: false,
            list_keys,
            list_rows: Rc::new(VecModel::default()),
            list_set: false,
        }
    }

    /// Queue `intent` as a press would: how a card page the identities'
    /// model shows says it was left by the page's own Back.
    pub(crate) fn queue(&self, shared: &RefCell<Shared>, intent: IdentityIntent) {
        press(&self.presses, shared, intent);
    }

    /// Draw Your identities (cards §5.1, identities §6.1) and the app
    /// options' item that opens it, and the card editor's overflow.
    fn render_list(&self, window: &AppWindow, model: &UiModel, host: RuntimeHost) {
        let ids = model.identities();
        window.set_id_listed(ids.shows_identity());
        // The card editor's overflow and its one item (cards §5.2, F28).
        window.set_own_overflow(
            ids.editor_overflow()
                .map_or("", placeholder_en::text)
                .into(),
        );
        window.set_own_overflow_disabled(ids.editor_overflow_disabled());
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
            && drawn.add_shown == view.add_shown
            && drawn.add == view.add
            && drawn.add_enabled == view.add_enabled
            && drawn.add_reason == view.add_reason
            && drawn.limit == view.limit;
        if !same {
            window.set_id_list(view);
        }
    }

    /// Where the model's focus request for Your identities puts focus:
    /// its title (F4), the row Done named (F6, F9), the limit (F8).
    fn list_focus(&self, model: &UiModel, to: IdentityFocus) -> Option<String> {
        let ids = model.identities();
        // A page over the list -- the add form -- keeps its own focus.
        if ids.add_form().is_some() {
            return None;
        }
        match to {
            IdentityFocus::IdentitiesTitle if ids.identities_open() => {
                Some(LIST_TITLE_FOCUS.to_owned())
            }
            IdentityFocus::Row => {
                let row = ids.focus_row()?;
                let at = self.list_keys.borrow().iter().position(|k| k == row)?;
                Some(format!("identities-row:{at}"))
            }
            IdentityFocus::Limit if ids.identities_open() => Some(LIMIT_FOCUS.to_owned()),
            _ => None,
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
    ) -> Rendered {
        let ids = model.identities();
        let mut focus = None;
        let mut page_focus = None;
        self.render_list(window, model, host);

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
        // The name does not depend on the state; a disabled control adds
        // the state's text as its description (identities §5.2).
        let (send_name, send_description, held) = match line.as_ref().map(|l| &l.send) {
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
        // Send held back while it has focus: focus to the composer's field,
        // which stays (identities §5.2, F21).
        if held && !self.send_held && window.get_focus_id() == SEND_FOCUS {
            focus = Some(COMPOSER_FOCUS);
        }
        self.send_held = held;

        // The switch's snackbar: one at a time with the model's own. A
        // switch closes the one up before it (cards §5.7.3), and a later
        // one of the model's takes its place.
        let model_snack = model.snackbar().map(|s| s.id);
        let model_snack_new = model_snack.is_some() && model_snack != self.model_snack_seen;
        self.model_snack_seen = model_snack;
        // Done's ConfirmIdentityAdded takes the same place, with no
        // action; the model holds one of the two at a time.
        let mut snack = ids
            .switch_snackbar()
            .map(|s| {
                (
                    s.id,
                    s.snackbar.said.english(),
                    placeholder_en::text(s.snackbar.action),
                )
            })
            .or_else(|| {
                ids.added_snackbar()
                    .map(|(id, said)| (id, said.english(), ""))
            });
        let snack_new = snack
            .as_ref()
            .is_some_and(|s| self.snack_announced != Some(s.0));
        if let Some(s) = &snack
            && model_snack_new
            && !snack_new
        {
            press(&self.presses, shared, IdentityIntent::SnackbarClosed(s.0));
            snack = None;
        }
        let mut said = None;
        if let Some((id, text, _)) = &snack {
            let id = *id;
            if snack_new {
                // Announced once, as it opens (identities §6.2 step 4).
                self.snack_announced = Some(id);
                said = Some(text.clone());
                if let Some(id) = model_snack {
                    enqueue(shared, Input::SnackClosed(id));
                }
            }
            if self.snack_timed != Some(id) {
                self.snack_timed = Some(id);
                let (presses, shared) = (Rc::clone(&self.presses), Rc::clone(shared));
                let ms = shared.borrow().touch.snackbar_ms;
                slint::Timer::single_shot(Duration::from_millis(ms), move || {
                    press(&presses, &shared, IdentityIntent::SnackbarClosed(id));
                });
            }
        }
        window.set_id_snack_shown(snack.is_some());
        if let Some((id, text, action)) = snack {
            window.set_id_snack_id(i32::try_from(id).unwrap_or(i32::MAX));
            window.set_id_snack_text(text.into());
            window.set_id_snack_action(action.into());
        }

        // The model's focus request, once: the switcher's title takes focus
        // as it opens on its own (F1), so it is not asked here.
        if let Some((seq, to)) = ids.focus_request()
            && self.focus_seen != Some(seq)
        {
            self.focus_seen = Some(seq);
            if to == IdentityFocus::Switch && switch.is_some() {
                focus = Some(SWITCH_FOCUS);
            }
            page_focus = self.list_focus(model, to);
        }
        Rendered {
            said,
            focus,
            page_focus,
        }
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
