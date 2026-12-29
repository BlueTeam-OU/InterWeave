// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! Onboarding's Connect, drawn (`design/2026-10-22-add-a-peer.md` §5.1):
//! from `ui-model`'s [`Connect`], over the panes until the person leaves
//! it. The add page and Show it opens are Peers' own, drawn in Peers'
//! place while they are up, and Connect comes back when they close.

use std::cell::RefCell;
use std::rc::Rc;

use interweave_human_ui_model::{
    Connect, ConnectFocus, ConnectInput, ConnectLine, UiModel, UiText, placeholder_en,
};
use slint::SharedString;

use crate::generated::AppWindow;
use crate::{Input, Page, Shared, View, enqueue};

/// Connect's presses: each becomes an input, taken as the others are.
pub(crate) fn wire(window: &AppWindow, shared: &Rc<RefCell<Shared>>) {
    let set = |t| SharedString::from(placeholder_en::text(t));
    window.set_connect_title(set(UiText::ConnectTitle));
    window.set_connect_body(set(UiText::ConnectBody));
    window.set_continue_label(set(UiText::IdContinue));
    let on = |s: &Rc<RefCell<Shared>>, input: ConnectInput| {
        let s = Rc::clone(s);
        move || enqueue(&s, Input::Connect(input))
    };
    window.on_connect_add(on(shared, ConnectInput::Add));
    window.on_connect_show(on(shared, ConnectInput::Show));
    window.on_connect_trust(on(shared, ConnectInput::Trust));
    window.on_connect_leave(on(shared, ConnectInput::Leave));
}

/// What of Connect the window last drew.
#[derive(Default)]
pub(crate) struct ConnectDrawn {
    /// The newest focus request carried out, by its mark: a request is
    /// carried out when its mark is above this.
    focus_seen: u64,
    /// The newest mark of the line said, as last said: said again when
    /// the model's is above it.
    said_seen: u64,
}

const fn line_text(line: ConnectLine) -> UiText {
    match line {
        ConnectLine::NeedsTrust => UiText::ConnectDoneNeedsTrust,
        ConnectLine::TrustUnknown => UiText::ConnectDoneTrustUnknown,
        ConnectLine::Trusted => UiText::ConnectDoneTrusted,
        ConnectLine::Shown => UiText::ConnectDoneShown,
    }
}

/// The window's `focus-key` for each of Connect's controls.
pub(crate) const fn focus_key(focus: ConnectFocus) -> &'static str {
    match focus {
        ConnectFocus::Title => "connect-title",
        ConnectFocus::Add => "connect-add",
        ConnectFocus::Show => "connect-show",
        ConnectFocus::Trust => "connect-trust",
        ConnectFocus::Continue => "connect-continue",
    }
}

/// The line's own `focus-key`: nothing asks focus there, the person's
/// Tab or pointer puts it there.
const LINE: &str = "connect-line";

/// Where focus goes once Connect is left: Chats' title (§8).
const CHATS_TITLE: &str = "heading";

/// Whether a page Connect opened is up: the add page or Show.
pub(crate) fn page_up(model: &UiModel) -> bool {
    model.peers().add_open() || model.peers().show().is_some()
}

impl View {
    /// Connect, or nothing once it is left: its page set before Peers is
    /// drawn, since Peers draws the pages Connect opened. Each time the
    /// model says the line ([`Connect::said`]) it is returned for the
    /// render's one announcement: on a return from a page that did
    /// something §5.1 counts -- the same words again included, since focus
    /// goes back to the control that opened the page and the line would
    /// otherwise go unheard -- or under which the line changed, and when a
    /// late read changes it with no page up. Nothing while a page is up;
    /// and nothing for a late read with focus on the line itself, whose
    /// new words are read there as its one announcement
    /// (`design/2026-10-22-add-a-peer.md` §5.1, §8).
    pub(crate) fn render_connect(&mut self, model: &UiModel) -> Option<String> {
        let Some(connect) = model.connect() else {
            if self.page == Page::Connect {
                self.page = Page::Conversation;
                self.window.set_connect_open(false);
                self.window.set_list_shown(true);
                self.focus_key_after_draw(CHATS_TITLE.to_owned());
            }
            return None;
        };
        if self.page != Page::Connect {
            self.page = Page::Connect;
            self.peer_lists.connect = ConnectDrawn {
                said_seen: connect.said(),
                ..ConnectDrawn::default()
            };
            // The pages Connect opens are drawn in the pane, which a
            // narrow window shows only off the list; Connect covers both.
            self.window.set_list_shown(false);
        }
        self.window.set_connect_open(true);
        let line = connect.line();
        self.window.set_connect_line(
            line.map_or("", |l| placeholder_en::text(line_text(l)))
                .into(),
        );
        let offers = line.is_some_and(ConnectLine::offers_trust);
        // The line's Trust taken away under focus -- a late answer read its
        // peer trusted -- would leave focus on nothing: it goes to
        // Continue, which the line keeps.
        if !offers
            && self.window.get_connect_line_trust()
            && self.window.get_focus_id() == focus_key(ConnectFocus::Trust)
        {
            self.focus_key_after_draw(focus_key(ConnectFocus::Continue).to_owned());
        }
        self.window.set_connect_line_trust(offers);
        // Nothing of Connect's is on screen while a page it opened is:
        // its requests and its line wait for that page to close.
        if page_up(model) {
            return None;
        }
        self.connect_focus(connect);
        // The mark only rises: a model whose line was said before the
        // newest one is not said again
        // (`a_kept_models_older_line_does_not_lower_what_the_view_has_said`).
        let said_new = connect.said() > self.peer_lists.connect.said_seen;
        self.peer_lists.connect.said_seen = self.peer_lists.connect.said_seen.max(connect.said());
        // A return finds focus inside the page it closes, never here
        // (`a_line_changed_under_add_is_said_on_the_return`,
        // `a_line_changed_under_show_is_said_on_the_return`).
        let read_in_place = self.window.get_focus_id() == LINE;
        line.filter(|_| said_new && !read_in_place)
            .map(|l| placeholder_en::text(line_text(l)).to_owned())
    }

    fn connect_focus(&mut self, connect: &Connect) {
        let (focus, focuses) = connect.focus();
        // Carried out when above the last carried out: a model that never
        // asked (zero), or one older than the last carried out, moves no
        // focus.
        if focuses <= self.peer_lists.connect.focus_seen {
            return;
        }
        self.peer_lists.connect.focus_seen = focuses;
        if let Some(focus) = focus {
            // Most land on a control this same render draws again, or the
            // page it opens: asked until focus moves
            // ([`View::focus_new_control`]).
            self.focus_new_control(focus_key(focus).to_owned(), true);
        }
    }
}
