// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! An identity's channels, drawn (design/2026-12-03-channel-join-leave.md):
//! the Join page the Chats menu's first item opens, a channel's words on
//! its Chats row, the line in its composer's place, its empty state and
//! its Details' line, Leave channel and its dialog, the channel snackbars,
//! and the focus each case asks,
//! from `ui-model`'s channel views. Every
//! word is a label's; every press goes back through the queue as a
//! [`ChannelsInput`], judged by the model when it is taken.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use interweave_human_ui_model::{
    ChannelFocus, ChannelFocusAsk, ChannelLineView, ChannelStanding, ChannelsInput,
    ConversationKey, ConversationSummary, JoinControl, JoinPageView, LeaveDialogView, Said,
    UiModel, UiText, fill, placeholder_en,
};
use slint::{Model as _, ModelRc, SharedString, VecModel};

use crate::generated::{AppWindow, ChannelLineShown, JoinPageShown, LeaveDialogShown};
use crate::{Input, Shared, View, enqueue, snack_wait};

fn text(t: UiText) -> &'static str {
    placeholder_en::text(t)
}

/// The Join page's field (app.slint's `join-field`), its first focus (F1)
/// and where a refusal puts focus (F2).
pub(crate) const FIELD_FOCUS: &str = "join-field";
/// The Join page's title, focused when `JoinLimit` stands in Join's place
/// (F1).
pub(crate) const TITLE_FOCUS: &str = "join-title";
/// The Join page's Join.
pub(crate) const ACTION_FOCUS: &str = "join-action";
/// The composer's field (app.slint's `composer`), focused once a Join is
/// done (F4).
const COMPOSER_FOCUS: &str = "composer";
/// The button at the end of a channel's line (F7, F9, F14).
const LINE_BUTTON_FOCUS: &str = "channel-line-button";
/// The Leave dialog's Cancel, its first focus (F6).
const LEAVE_CANCEL_FOCUS: &str = "leave-cancel";
/// The conversation's header title: app.slint's `FocusHeading` that takes
/// focus when `focus-target` is "h" and reports itself as "header-title".
/// Focused while a Leave from a snackbar's Try again runs (F10).
pub(crate) const HEADER_FOCUS: &str = "h";

/// The Join page's callbacks and the channel snackbar's: each becomes an
/// input, taken as the others are.
pub(crate) fn wire(window: &AppWindow, shared: &Rc<RefCell<Shared>>) {
    window.set_join_channel_label(text(UiText::JoinChannelTitle).into());
    let on = |s: &Rc<RefCell<Shared>>, input: ChannelsInput| {
        let s = Rc::clone(s);
        move || enqueue(&s, Input::Channels(input.clone()))
    };
    window.on_join_open(on(shared, ChannelsInput::OpenJoin));
    window.on_join_close(on(shared, ChannelsInput::CloseJoin));
    window.on_join_pressed(on(shared, ChannelsInput::Join));
    window.set_leave_label(text(UiText::LeaveChannel).into());
    // Leave channel names the channel shown, as rendered.
    let s = Rc::clone(shared);
    window.on_leave_open(move || {
        let selected = s.borrow().selected.clone();
        if let Some(ConversationKey::Channel(channel)) = selected {
            enqueue(&s, Input::Channels(ChannelsInput::OpenLeave(channel)));
        }
    });
    window.on_leave_cancel(on(shared, ChannelsInput::CancelLeave));
    window.on_leave_confirm(on(shared, ChannelsInput::ConfirmLeave));
    let s = Rc::clone(shared);
    window.on_join_edited(move |typed| {
        enqueue(&s, Input::Channels(ChannelsInput::Field(typed.to_string())));
    });
    let s = Rc::clone(shared);
    window.on_chan_snack_pressed(move |id| {
        if let Ok(id) = u64::try_from(id) {
            enqueue(&s, Input::Channels(ChannelsInput::SnackbarTryAgain(id)));
        }
    });
    // The line's button names the channel shown, as rendered.
    let s = Rc::clone(shared);
    window.on_chan_line_pressed(move || {
        let selected = s.borrow().selected.clone();
        if let Some(ConversationKey::Channel(channel)) = selected {
            enqueue(&s, Input::Channels(ChannelsInput::LineAction(channel)));
        }
    });
    let s = Rc::clone(shared);
    window.on_chan_snack_closed(move |id| {
        if let Ok(id) = u64::try_from(id) {
            enqueue(&s, Input::Channels(ChannelsInput::SnackbarClosed(id)));
        }
    });
}

/// What of the channel views the window last drew and carried out.
#[derive(Default)]
pub(crate) struct ChannelViews {
    /// The model's focus request last carried out, by its id.
    focus_seen: Option<u64>,
    /// The model's open request last carried out, by its id.
    open_seen: Option<u64>,
    /// The channel snackbar whose timeout runs, by its id.
    snack_timed: Option<u64>,
    /// Polls the clock of a channel snackbar with Try again
    /// (`snack_wait`).
    pub(crate) wait_timer: slint::Timer,
    /// The highest channel snackbar announced, by its mark: one is
    /// announced when it is above this, so a kept model's older snackbar,
    /// shown again after a newer model's, is not said again (test
    /// `a_kept_models_older_channel_snackbar_is_not_announced_again`).
    snack_announced: Option<u64>,
    /// Join could be chosen at the last render: one disabled under focus
    /// sends focus to the field (F5).
    join_enabled: bool,
    /// A focus request in a conversation not drawn yet: its key and the
    /// control.
    focus_waits: Option<(ConversationKey, &'static str)>,
}

/// The line in a channel's composer's place as the window draws it; none
/// for `None`.
fn line_shown(line: Option<&ChannelLineView>) -> ChannelLineShown {
    let Some(line) = line else {
        return ChannelLineShown::default();
    };
    // `ChannelNotJoinedLine` nests its reason, which the view fills.
    let words = match &line.reason {
        Some(reason) => {
            let reason = reason.english();
            let mut values: Vec<(&str, &str)> = line
                .text
                .values
                .iter()
                .map(|(n, v)| (*n, v.as_str()))
                .collect();
            values.push(("reason", &reason));
            fill(text(line.text.text), &values)
        }
        None => line.text.english(),
    };
    let lead = line.lead.map(text).unwrap_or_default();
    ChannelLineShown {
        shown: true,
        said: if lead.is_empty() {
            words.clone()
        } else {
            format!("{lead} {words}")
        }
        .into(),
        lead: lead.into(),
        text: words.into(),
        button: text(line.button).into(),
        button_name: line
            .running
            .as_ref()
            .map(Said::english)
            .unwrap_or_default()
            .into(),
        running: line.running.is_some(),
    }
}

/// The Leave dialog as the window draws it; closed for `None`.
fn dialog_shown(dialog: Option<&LeaveDialogView>) -> LeaveDialogShown {
    let Some(d) = dialog else {
        return LeaveDialogShown::default();
    };
    let lines: Vec<SharedString> = d.lines.iter().map(|s| s.english().into()).collect();
    LeaveDialogShown {
        open: true,
        title: d.title.english().into(),
        lines: ModelRc::from(Rc::new(VecModel::from(lines))),
        cancel: text(d.cancel.text).into(),
        leave: text(d.leave.text).into(),
        leave_name: d
            .leave
            .running_name
            .as_ref()
            .map(Said::english)
            .unwrap_or_default()
            .into(),
        running: d.leave.progress,
    }
}

/// Whether two drawn dialogs say the same, their lines compared line by
/// line: two models of the same lines are not equal as models.
fn same_dialog(a: &LeaveDialogShown, b: &LeaveDialogShown) -> bool {
    a.lines.row_count() == b.lines.row_count()
        && (0..a.lines.row_count()).all(|i| a.lines.row_data(i) == b.lines.row_data(i))
        && a.open == b.open
        && a.title == b.title
        && a.cancel == b.cancel
        && a.leave == b.leave
        && a.leave_name == b.leave_name
        && a.running == b.running
}

/// The Join page as the window draws it; closed for `None`.
fn page_shown(page: Option<&JoinPageView>) -> JoinPageShown {
    let Some(page) = page else {
        return JoinPageShown::default();
    };
    let said = |s: &Said| SharedString::from(s.english());
    let mut shown = JoinPageShown {
        open: true,
        title: text(page.title).into(),
        close: text(page.close).into(),
        as_line: page.as_line.as_ref().map(said).unwrap_or_default(),
        field_label: text(page.field_label).into(),
        read_only: page.read_only,
        help: text(page.help).into(),
        join: text(UiText::JoinAction).into(),
        join_enabled: matches!(page.join, JoinControl::Enabled),
        closes: page.closes,
        ..JoinPageShown::default()
    };
    match &page.join {
        JoinControl::Running { name } => {
            shown.running = true;
            shown.join_name = said(name);
        }
        JoinControl::Limit(limit) => shown.limit = said(limit),
        JoinControl::Enabled | JoinControl::Disabled => {}
    }
    if let Some(refusal) = &page.refusal {
        let reason = refusal.reason.english();
        match (refusal.lead, &refusal.id) {
            (Some(lead), Some(id)) => {
                let lead = text(lead);
                // The id as typed, an isolated left-to-right run in any
                // layout (design §3), in the code font the window draws
                // it in.
                shown.lead = lead.into();
                shown.id = format!("\u{2066}{id}\u{2069}").into();
                shown.refusal = format!("{lead} {id} {reason}").into();
                shown.reason = reason.into();
            }
            (Some(lead), None) => {
                shown.lead = text(lead).into();
                shown.refusal = format!("{} {reason}", text(lead)).into();
                shown.reason = reason.into();
            }
            (None, _) => shown.needed = reason.into(),
        }
    }
    shown
}

impl View {
    /// Draw the channel views from `model`: the Join page, the channel
    /// snackbar, and the conversation and focus the model asks for. What
    /// to announce is returned: a snackbar as it opens, and a refusal's
    /// reason with the focus it moves (F2, F9).
    pub(crate) fn render_channels(&mut self, model: &UiModel) -> Option<String> {
        self.channel_focus_waiting();
        let page = model.join_page();
        let shown = page_shown(page.as_ref());
        // Compared first, as the identity dialogs are: a render that changes
        // nothing sets nothing.
        if self.window.get_join_page() != shown {
            self.window.set_join_page(shown);
        }
        if let Some(page) = &page {
            // Never over typing the model has not had yet
            // (`a_join_reads_what_was_typed_before_it`).
            let typing = self
                .shared
                .borrow()
                .inputs
                .iter()
                .any(|i| matches!(i, Input::Channels(ChannelsInput::Field(_))));
            if !typing && self.window.get_join_field().as_str() != page.field {
                self.window.set_join_field(page.field.as_str().into());
            }
            self.window
                .set_join_caret(i32::try_from(page.field.len()).unwrap_or(i32::MAX));
        }
        // F5: Join disabled under focus sends focus to the field, which
        // stays editable
        // (`with_no_session_join_is_disabled_and_a_press_hands_nothing_over`).
        let enabled = page
            .as_ref()
            .is_some_and(|p| matches!(p.join, JoinControl::Enabled));
        let was = std::mem::replace(&mut self.channels.join_enabled, enabled);
        if page.is_some()
            && was
            && !enabled
            && page
                .as_ref()
                .is_some_and(|p| !matches!(p.join, JoinControl::Running { .. }))
            && self.window.get_focus_id() == ACTION_FOCUS
        {
            self.focus_key_after_draw(FIELD_FOCUS.to_owned());
        }

        if self.channel_open(model) {
            let wake = self.shared.borrow().wake.clone();
            if let Some(wake) = wake {
                wake();
            }
        }

        // Compared first, as the identity Remove dialog is: a render that
        // changes nothing sets nothing.
        let dialog = dialog_shown(model.leave_dialog().as_ref());
        if !same_dialog(&self.window.get_leave_dialog(), &dialog) {
            self.window.set_leave_dialog(dialog);
        }

        let said = self.render_channel_snack(model);
        let announce = self.channel_focus(model);
        match (said, announce) {
            (Some(first), Some(rest)) => Some(fill(
                text(UiText::AnnounceBoth),
                &[("first", &first), ("rest", &rest)],
            )),
            (said, announce) => said.or(announce),
        }
    }

    /// The conversation a Join from the page opens (§5.3), once by the
    /// request's id: queued as a pick of it from the list is, shown in the
    /// pane or full screen. Asked by a render and by a take, whichever
    /// comes first after the root told the model, so its snackbar is never
    /// judged off screen before the conversation is shown
    /// (`join_reads_as_joining_while_it_runs`, whose root takes before it
    /// renders). True when it queued the pick.
    pub(crate) fn channel_open(&mut self, model: &UiModel) -> bool {
        let Some((id, key)) = model.channel_open_request() else {
            return false;
        };
        if self.channels.open_seen.is_some_and(|seen| id <= seen) {
            return false;
        }
        self.channels.open_seen = Some(id);
        self.window.set_list_shown(false);
        let _ = self.shared.borrow_mut().push(Input::Select(key.clone()));
        true
    }

    /// The channel snackbar, drawn while its conversation is the one on
    /// screen, and its timeout: its text once, as it opens.
    fn render_channel_snack(&mut self, model: &UiModel) -> Option<String> {
        let snack = model.channel_snackbar();
        let closing = snack.as_ref().is_some_and(|s| {
            self.shared
                .borrow()
                .inputs
                .iter()
                .any(|i| *i == Input::Channels(ChannelsInput::SnackbarClosed(s.id)))
        });
        let on_screen = snack
            .as_ref()
            .is_some_and(|s| self.shown.as_ref() == Some(&s.conversation));
        let window = &self.window;
        let shown = snack.is_some() && on_screen && !closing;
        window.set_chan_snack_shown(shown);
        // The pointer's report goes with the snackbar it was on, and only
        // then: a replacement may reuse the same Slint instance, whose
        // hover does not change, so a newly created instance syncs the
        // report in its `init` (app.slint).
        if !shown {
            window.set_chan_snack_pointer_on(false);
        }
        snack_wait::follow(
            &self.shared,
            &self.channels.wait_timer,
            snack_wait::Kind::Channel,
            snack.as_ref().map(|s| s.id),
            |_| {},
        );
        let snack = snack?;
        window.set_chan_snack_id(i32::try_from(snack.id).unwrap_or(i32::MAX));
        window.set_chan_snack_text(snack.said.english().into());
        window.set_chan_snack_action(
            if snack.try_again {
                text(UiText::TryAgain)
            } else {
                ""
            }
            .into(),
        );
        if self.channels.snack_timed != Some(snack.id) {
            self.channels.snack_timed = Some(snack.id);
            let (shared, id) = (Rc::clone(&self.shared), snack.id);
            let ms = self.shared.borrow().touch.snackbar_ms;
            if snack.try_again {
                // Its time waits while focus is between the control the
                // failure left it on and Try again (channel join-leave
                // acceptance 9f); the pointer's report stands as it is, for
                // the instance it is on may be the one it was on.
                let wait = snack_wait::SnackWait::new(
                    id,
                    ms,
                    (self.monotonic)(),
                    snack_wait::Anchor::Untaken,
                );
                snack_wait::start(
                    &self.shared,
                    window,
                    &self.channels.wait_timer,
                    &self.monotonic,
                    snack_wait::Kind::Channel,
                    snack_wait::Running {
                        wait,
                        surface: snack_wait::Surface::Conversation,
                    },
                    snack_wait::enqueue_closer(&self.shared, |id| {
                        Input::Channels(ChannelsInput::SnackbarClosed(id))
                    }),
                );
            } else {
                slint::Timer::single_shot(Duration::from_millis(ms), move || {
                    enqueue(&shared, Input::Channels(ChannelsInput::SnackbarClosed(id)));
                });
            }
        }
        if self
            .channels
            .snack_announced
            .is_some_and(|seen| snack.id <= seen)
        {
            return None;
        }
        self.channels.snack_announced = Some(snack.id);
        Some(snack.said.english())
    }

    /// The model's focus request, once by its id: what it announces with
    /// it is returned.
    fn channel_focus(&mut self, model: &UiModel) -> Option<String> {
        let ChannelFocusAsk {
            id,
            target,
            announce,
        } = model.channel_focus()?.clone();
        if self.channels.focus_seen.is_some_and(|seen| id <= seen) {
            return None;
        }
        self.channels.focus_seen = Some(id);
        match target {
            ChannelFocus::Field => self.focus_new_control(FIELD_FOCUS.to_owned(), true),
            ChannelFocus::PageTitle => self.focus_new_control(TITLE_FOCUS.to_owned(), true),
            ChannelFocus::Composer(key) => self.focus_in(&key, COMPOSER_FOCUS),
            ChannelFocus::AppOptions => self.window.invoke_focus_app_options(),
            ChannelFocus::LineButton(key) => self.focus_in(&key, LINE_BUTTON_FOCUS),
            // The Leave dialog's Cancel, drawn by app.slint's Leave dialog
            // under that focus key
            // (`the_leave_dialog_focuses_cancel_and_draws_leave_in_the_error_role`).
            ChannelFocus::LeaveCancel => {
                self.focus_new_control(LEAVE_CANCEL_FOCUS.to_owned(), true);
            }
            // The button is the open conversation's: another one shown
            // has none of this one's to focus.
            ChannelFocus::Overflow(key) => {
                if self.shown.as_ref() == Some(&key) {
                    self.window.invoke_focus_overflow();
                }
            }
            // The title is drawn with every conversation, in both layouts;
            // focus_in drops the request once another one is shown
            // (`a_try_again_leave_focuses_the_header_title_saying_leaving`).
            ChannelFocus::HeaderTitle(key) => self.focus_in(&key, HEADER_FOCUS),
        }
        announce.map(|a| a.english())
    }

    /// A Chats row's second line: the preview, or for a channel the words
    /// in its place -- `ChannelNotJoinedNow` for a stored join the session
    /// refused (§8), `ChannelNoPostsYet` with no post (§5.3) -- and a left
    /// or not-joined channel's tag to end it (§6.4, §7.3).
    pub(crate) fn channel_preview(
        &mut self,
        summary: &ConversationSummary,
    ) -> (String, Option<String>) {
        let standing = summary.channel;
        let tag = standing
            .and_then(ChannelStanding::row_tag)
            .map(|t| text(t).to_owned());
        let preview = match standing.and_then(ChannelStanding::in_preview_place) {
            Some(words) => text(words).to_owned(),
            None if summary.last.is_none() => text(UiText::ChannelNoPostsYet).to_owned(),
            None => self.preview(summary),
        };
        (preview, tag)
    }

    /// What an open channel shows in place of what it cannot do: the line
    /// in the composer's place (§6.4, §7.3, §8), its empty state with no
    /// post (§5.3), and its Details' line when the configuration joins it
    /// (§7.1); and whether its overflow ends with Leave channel. True when
    /// the line stands in the composer's place.
    pub(crate) fn render_channel_place(
        &self,
        model: &UiModel,
        key: Option<&ConversationKey>,
    ) -> bool {
        let window = &self.window;
        window.set_leave_offered(key.is_some_and(|k| model.leave_offered(k)));
        let line = key.and_then(|k| model.channel_line(k));
        let shown = line_shown(line.as_ref());
        if window.get_chan_line() != shown {
            window.set_chan_line(shown);
        }
        let empty = key.is_some_and(|k| {
            matches!(k, ConversationKey::Channel(_))
                && model
                    .conversations()
                    .iter()
                    .any(|s| &s.key == k && s.last.is_none())
        });
        window.set_empty_text(
            if empty {
                text(UiText::ChannelNoPostsYet)
            } else {
                ""
            }
            .into(),
        );
        window.set_details_channel(
            key.and_then(|k| model.channel_details(k))
                .map(|s| s.english())
                .unwrap_or_default()
                .into(),
        );
        line.is_some()
    }

    /// Focus `target` in conversation `key`, which a take may still be
    /// opening: the request waits for the render that draws it there,
    /// and is dropped once another conversation is shown.
    fn focus_in(&mut self, key: &ConversationKey, target: &'static str) {
        self.channels.focus_waits = Some((key.clone(), target));
        self.channel_focus_waiting();
    }

    /// The focus request waiting for its conversation, asked once it is
    /// the one drawn.
    fn channel_focus_waiting(&mut self) {
        let Some((key, target)) = self.channels.focus_waits.clone() else {
            return;
        };
        let opening = self
            .shared
            .borrow()
            .inputs
            .iter()
            .any(|i| *i == Input::Select(key.clone()));
        if opening || self.selection_unrendered {
            return;
        }
        self.channels.focus_waits = None;
        if self.shown.as_ref() == Some(&key) {
            self.focus_new_control(target.to_owned(), true);
        }
    }
}
