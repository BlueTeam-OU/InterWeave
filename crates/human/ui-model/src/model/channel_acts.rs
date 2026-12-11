// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! What the person does with an identity's channels, and what the root
//! tells back (design/2026-12-03-channel-join-leave.md §5, §6, §8, §10):
//! the Join page, the Join at the end of a channel's line, the channel
//! snackbars and the focus each case asks.

use interweave_transport_api::ChannelId;

use super::{ConversationKey, Direction, Table, UiModel};
use crate::channels::{
    ChannelAct, ChannelFocusAsk, ChannelSnackbar, ChannelsInput, JoinOutcome, JoinPageView,
    LeaveCounts, LeaveDialogView, LeaveEnding,
};

impl UiModel {
    /// The person acted on the Join page, a channel's line or a channel
    /// snackbar: the acts returned are the root's to carry out, each told
    /// back by its own call ([`Self::join_ended`]).
    pub fn channels_input(&mut self, input: ChannelsInput) -> Vec<ChannelAct> {
        let ctx = self.channel_ctx();
        let acts = self.channels.input(&ctx, input);
        self.channels_settle();
        acts
    }

    /// How a [`ChannelAct::Join`] or [`ChannelAct::JoinAgain`] of
    /// `channel` ended. A Joined outcome lists the channel at once; the
    /// root's next listing ([`Self::channels_listed`]) says the same.
    pub fn join_ended(&mut self, channel: &ChannelId, outcome: JoinOutcome) {
        let ctx = self.channel_ctx();
        self.channels.ended(&ctx, channel, outcome);
        self.channels_settle();
    }

    /// The Join page, while it is open.
    #[must_use]
    pub fn join_page(&self) -> Option<JoinPageView> {
        self.channels.page(&self.channel_ctx())
    }

    /// A channel's snackbar, while it is up: the one snackbar, so
    /// [`Self::snackbar`] is `None` beside it.
    #[must_use]
    pub fn channel_snackbar(&self) -> Option<ChannelSnackbar> {
        self.channels.snack().cloned()
    }

    /// The latest focus request of the channel screens, for the view to
    /// act on once by its id.
    #[must_use]
    pub const fn channel_focus(&self) -> Option<&ChannelFocusAsk> {
        self.channels.focus()
    }

    /// The conversation a Join from the page opens, for the view to open
    /// once by the request's id: in the pane on a wide layout, full screen
    /// on a narrow one (§5.3).
    #[must_use]
    pub fn channel_open_request(&self) -> Option<(u64, &ConversationKey)> {
        self.channels.open_request()
    }

    /// The counts of a [`ChannelAct::CountLeave`], or `None` where they
    /// could not be read: no dialog then opens, and `LeaveFailed` shows
    /// with nothing changed. Whether the conversation shows read, not kept
    /// posts is the model's own count.
    pub fn leave_counted(&mut self, channel: &ChannelId, counts: Option<LeaveCounts>) {
        let key = ConversationKey::Channel(channel.clone());
        let read_shown = self.items.values().any(|i| {
            i.conversation == key
                && !i.hidden
                && i.direction == Direction::Inbound
                && i.rows.is_empty()
        });
        self.channels.counted(channel, counts, read_shown);
        self.channels_settle();
    }

    /// How a [`ChannelAct::Leave`] of `channel` ended. Done: every post it
    /// cancelled is gone from the conversation now, one that may have
    /// reached the channel too, as a single Cancel's row is hidden at once;
    /// no row shows a cancelled status (design §7.3, acceptance 9e). The
    /// dialog said "may have reached" before the act, and the snackbar
    /// does not hold the post.
    pub fn leave_ended(&mut self, channel: &ChannelId, ending: &LeaveEnding) {
        if let LeaveEnding::Done { cancelled } = ending {
            let mut gone = Vec::new();
            for post in cancelled {
                let Some(key) = self.by_row.get(&(Table::Pending, post.row)).copied() else {
                    continue;
                };
                gone.push(key);
                self.release(Table::Pending, post.row);
            }
            self.drop_items(&gone);
        }
        self.channels.leave_ended(channel, ending);
        self.channels_settle();
    }

    /// The Leave dialog, while it is open.
    #[must_use]
    pub fn leave_dialog(&self) -> Option<LeaveDialogView> {
        self.channels.dialog(&self.channel_ctx())
    }

    /// A channel snackbar that opened closes the model's other one.
    fn channels_settle(&mut self) {
        if self.channels.take_snack_opened()
            && let Some(id) = self.snackbar().map(|s| s.id)
        {
            self.snackbar_closed(id);
        }
    }

    /// The model's other snackbar opened: a channel's closes.
    pub(super) fn channel_snack_closed(&mut self) {
        self.channels.close_snack();
    }
}

#[cfg(test)]
mod tests {
    use interweave_human_client_api::Destination;
    use interweave_human_core::RowId;

    use crate::channels::{
        CancelledPost, ChannelAct, ChannelFocus, ChannelStanding, ChannelsInput, JOIN_CAP,
        JoinControl, JoinOutcome, JoinRefusalView, LEFT_CAP, LeaveCounts, LeaveEnding, LeaveTold,
    };
    use crate::identities::{IdentityKey, IdentityState, Said};
    use crate::labels::{LabelKey, UiText};
    use crate::model::UiModel;
    use crate::model::channel_list::tests::{channel, envelope, held, id, post, two_held};
    use crate::model::window::WindowInput;

    fn input(model: &mut UiModel, input: ChannelsInput) -> Vec<ChannelAct> {
        model.channels_input(input)
    }

    /// The page opened, `text` typed and Join pressed.
    fn typed_and_pressed(model: &mut UiModel, text: &str) -> Vec<ChannelAct> {
        input(model, ChannelsInput::OpenJoin);
        input(model, ChannelsInput::Field(text.to_owned()));
        input(model, ChannelsInput::Join)
    }

    fn focus(model: &UiModel) -> (u64, ChannelFocus, Option<String>) {
        let ask = model.channel_focus().expect("a focus request");
        (
            ask.id,
            ask.target.clone(),
            ask.announce.as_ref().map(Said::english),
        )
    }

    fn joins(n: usize) -> Vec<(interweave_transport_api::ChannelId, u64)> {
        (0..n).map(|i| (id(&format!("c{i}")), 1)).collect()
    }

    /// A one-identity model whose identity cannot send: `Starting`.
    fn starting() -> UiModel {
        let mut model = UiModel::new();
        let mut a = held("a", true);
        a.state = IdentityState::Starting {
            after_try_again: false,
        };
        let ids = model.identities_mut();
        ids.held_changed(vec![a]).expect("held");
        ids.start(Some(IdentityKey::new("a")));
        model
    }

    /// Design §5 and identities §4: `JoinAs` names the identity only with
    /// two or more held. Mutation: `JoinAs` shown with one held.
    #[test]
    fn the_page_names_the_identity_only_with_two_held() {
        let mut one = UiModel::new();
        one.channels_listed(Vec::new(), Vec::new());
        input(&mut one, ChannelsInput::OpenJoin);
        let page = one.join_page().unwrap();
        assert_eq!(page.as_line, None);
        assert_eq!(page.title, UiText::JoinChannelTitle);
        assert_eq!(page.close, UiText::JoinClose);
        assert_eq!(page.field_label, UiText::ChannelIdField);
        assert_eq!(page.help, UiText::ChannelIdHelp);
        assert_eq!(page.join, JoinControl::Enabled);
        assert!(page.closes && !page.read_only);
        let mut two = two_held("b");
        two.channels_listed(Vec::new(), Vec::new());
        input(&mut two, ChannelsInput::OpenJoin);
        assert_eq!(
            two.join_page().unwrap().as_line.unwrap().english(),
            "You are joining as \u{2068}Ann b\u{2069}."
        );
    }

    /// Design §6.2: at 64 stored joins the page opens with `JoinLimit` in
    /// Join's place, the field and helper still shown, focus on the title
    /// (F1); the configuration's channels do not count; a 65th a race lets
    /// through is the same text under the field. Mutation: the limit
    /// taken at 65 -- the page opens with Join.
    #[test]
    fn at_64_joins_the_page_opens_with_the_limit_in_joins_place() {
        let configured: Vec<_> = (0..5).map(|i| id(&format!("room{i}"))).collect();
        let mut model = UiModel::new();
        model.channels_listed(joins(JOIN_CAP - 1), configured.clone());
        input(&mut model, ChannelsInput::OpenJoin);
        assert_eq!(model.join_page().unwrap().join, JoinControl::Enabled);
        assert_eq!(focus(&model).1, ChannelFocus::Field);
        input(&mut model, ChannelsInput::CloseJoin);

        model.channels_listed(joins(JOIN_CAP), configured);
        input(&mut model, ChannelsInput::OpenJoin);
        let page = model.join_page().unwrap();
        assert_eq!(
            page.join,
            JoinControl::Limit(Said::of(UiText::JoinLimit)),
            "no number in it"
        );
        assert_eq!(focus(&model).1, ChannelFocus::PageTitle);
        input(&mut model, ChannelsInput::Field("x".to_owned()));
        assert_eq!(
            model.join_page().unwrap().field,
            "x",
            "the field still edits"
        );
        assert!(input(&mut model, ChannelsInput::Join).is_empty());

        // A race: the page opened at 63, a join elsewhere made 64.
        let mut raced = two_held("b");
        raced.channels_listed(joins(JOIN_CAP - 1), Vec::new());
        let acts = typed_and_pressed(&mut raced, "late");
        assert_eq!(acts, vec![ChannelAct::Join(id("late"))]);
        raced.join_ended(&id("late"), JoinOutcome::Limit);
        let refusal = raced.join_page().unwrap().refusal.unwrap();
        assert_eq!(refusal.lead, Some(UiText::JoinRefusedLead));
        assert_eq!(refusal.id.as_deref(), Some("late"));
        assert_eq!(
            refusal.reason.english(),
            "\u{2068}Ann b\u{2069} has joined as many channels as one identity can join. Leave one to join another."
        );
    }

    /// Design §6.1: with no session the state's line stands in `JoinAs`'s
    /// place, Join is disabled and does nothing, the field still edits;
    /// when the state ends, Join is enabled. Mutation: Join enabled with
    /// no session.
    #[test]
    fn with_no_session_join_is_disabled_under_the_states_line() {
        let mut model = starting();
        model.channels_listed(Vec::new(), Vec::new());
        input(&mut model, ChannelsInput::OpenJoin);
        input(&mut model, ChannelsInput::Field("x".to_owned()));
        let page = model.join_page().unwrap();
        assert_eq!(page.join, JoinControl::Disabled);
        assert_eq!(page.as_line, Some(Said::of(UiText::IdentityStartingOne)));
        assert_eq!(page.field, "x");
        assert!(input(&mut model, ChannelsInput::Join).is_empty());
        assert_eq!(model.join_page().unwrap().refusal, None);
        model
            .identities_mut()
            .held_changed(vec![held("a", true)])
            .expect("held");
        let page = model.join_page().unwrap();
        assert_eq!(page.join, JoinControl::Enabled);
        assert_eq!(page.as_line, None);
        assert_eq!(
            input(&mut model, ChannelsInput::Join),
            vec![ChannelAct::Join(id("x"))]
        );
    }

    /// Design §5.2: while the page's Join runs, Join is inert and named
    /// `Joining`, the field read-only, and Escape, Back and the back arrow
    /// do nothing (F3: no focus asked). Mutations: a second press sent;
    /// the page closed while it runs.
    #[test]
    fn a_second_press_and_a_close_do_nothing_while_a_join_runs() {
        let mut model = UiModel::new();
        model.channels_listed(Vec::new(), Vec::new());
        assert_eq!(
            typed_and_pressed(&mut model, "x"),
            vec![ChannelAct::Join(id("x"))]
        );
        let asked = focus(&model).0;
        let page = model.join_page().unwrap();
        assert_eq!(
            page.join,
            JoinControl::Running {
                name: Said::of(UiText::Joining).with("channel", "\u{2066}#x\u{2069}".to_owned())
            }
        );
        assert!(page.read_only && !page.closes);
        assert!(input(&mut model, ChannelsInput::Join).is_empty());
        input(&mut model, ChannelsInput::CloseJoin);
        input(&mut model, ChannelsInput::Field("y".to_owned()));
        let page = model.join_page().expect("still open");
        assert_eq!(page.field, "x");
        assert_eq!(focus(&model).0, asked, "focus stays on Join");
        // A line's Join waits for it too.
        assert!(input(&mut model, ChannelsInput::LineAction(id("other"))).is_empty());
    }

    /// Design §5.1 step 3, §6: a refused id shows the lead, the id as
    /// typed after the trim, and the reason; an empty field its line
    /// alone; focus on the field, the reason announced once (F2). Nothing
    /// is sent.
    #[test]
    fn a_refused_id_shows_its_lead_the_id_and_the_reason() {
        let mut model = UiModel::new();
        assert!(typed_and_pressed(&mut model, " #Test One ").is_empty());
        let page = model.join_page().unwrap();
        assert_eq!(
            page.refusal,
            Some(JoinRefusalView {
                lead: Some(UiText::JoinRefusedLead),
                id: Some("Test One".to_owned()),
                reason: Said::of(UiText::ChannelIdSpace).with("position", "5".to_owned()),
            })
        );
        assert_eq!(page.field, " #Test One ", "the field keeps its text");
        let (_, target, announce) = focus(&model);
        assert_eq!(target, ChannelFocus::Field);
        assert_eq!(
            announce.as_deref(),
            Some("A space at position 5 is not allowed in a channel ID.")
        );
        input(&mut model, ChannelsInput::Field("  ".to_owned()));
        assert!(input(&mut model, ChannelsInput::Join).is_empty());
        assert_eq!(
            model.join_page().unwrap().refusal,
            Some(JoinRefusalView {
                lead: None,
                id: None,
                reason: Said::of(UiText::ChannelIdNeeded),
            })
        );
    }

    /// Design §6.1, §6.2, §6.3, §6.4: each refusal the root tells shows
    /// its own reason under the field, the field keeping its text and Join
    /// enabled again; a session's refusal and a lost answer or failed
    /// commit are never one text (D1). Mutation: Refused shown as
    /// `JoinFailed`.
    #[test]
    fn each_outcome_shows_its_own_text_and_keeps_the_field() {
        let cases = [
            (JoinOutcome::Refused, UiText::JoinRefusedSession),
            (JoinOutcome::Failed, UiText::JoinFailed),
            (JoinOutcome::NoSession, UiText::JoinNoSession),
            (JoinOutcome::Limit, UiText::JoinLimit),
        ];
        for (outcome, text) in cases {
            let mut model = UiModel::new();
            model.channels_listed(Vec::new(), Vec::new());
            typed_and_pressed(&mut model, "#x");
            model.join_ended(&id("x"), outcome);
            let page = model.join_page().expect("the page stays");
            let refusal = page.refusal.expect("a refusal");
            assert_eq!(refusal.reason, Said::of(text), "{outcome:?}");
            assert_eq!(refusal.lead, Some(UiText::JoinRefusedLead));
            assert_eq!(refusal.id.as_deref(), Some("x"));
            assert_eq!(page.field, "#x");
            assert_eq!(page.join, JoinControl::Enabled, "{outcome:?}");
            assert_eq!(model.channel_snackbar(), None);
            assert_eq!(
                model.channel_standing(&id("x")),
                Some(ChannelStanding::NotHeld)
            );
            assert_eq!(focus(&model).1, ChannelFocus::Field);
        }
        assert_ne!(
            Said::of(UiText::JoinRefusedSession).english(),
            Said::of(UiText::JoinFailed).english()
        );
    }

    /// Design §5.3: Join done closes the page, opens the conversation,
    /// confirms `ConfirmJoined`, focus on its composer (F4); the channel
    /// is a row at once, with no post, at the join's time. Mutation: the
    /// joined channel not listed until the root lists it again.
    #[test]
    fn joined_closes_the_page_opens_the_conversation_and_confirms() {
        let mut model = UiModel::new();
        model.channels_listed(Vec::new(), Vec::new());
        typed_and_pressed(&mut model, "x");
        model.join_ended(&id("x"), JoinOutcome::Joined { at: 40 });
        assert_eq!(model.join_page(), None);
        let (_, opened) = model.channel_open_request().unwrap();
        assert_eq!(opened, &channel("x"));
        let snack = model.channel_snackbar().unwrap();
        assert_eq!(snack.said.english(), "Joined \u{2066}#x\u{2069}");
        assert_eq!(snack.conversation, channel("x"));
        assert_eq!(focus(&model).1, ChannelFocus::Composer(channel("x")));
        let row = model
            .conversations()
            .into_iter()
            .find(|s| s.key == channel("x"))
            .expect("listed");
        assert_eq!((row.last, row.last_activity), (None, 40));
        assert_eq!(model.channel_line(&channel("x")), None, "it composes");
        // The snackbar closes by its id, and an older id does nothing.
        input(&mut model, ChannelsInput::SnackbarClosed(snack.id - 1));
        assert!(model.channel_snackbar().is_some());
        input(&mut model, ChannelsInput::SnackbarClosed(snack.id));
        assert_eq!(model.channel_snackbar(), None);
    }

    /// Design §5.1 step 4: a channel already joined is answered here, with
    /// nothing sent: a stored join says `AlreadyJoined`(`As`), the first
    /// identity's configuration `AlreadyJoinedSettings`(`As`), whose the
    /// join is. Mutation: the configuration's channel said as a stored
    /// join.
    #[test]
    fn an_already_joined_channel_says_whose_the_join_is() {
        let mut model = two_held("a");
        model.channels_listed(vec![(id("x"), 5)], vec![id("room")]);
        assert!(typed_and_pressed(&mut model, "x").is_empty());
        assert_eq!(model.join_page(), None);
        assert_eq!(
            model.channel_snackbar().unwrap().said.english(),
            "\u{2068}Ann a\u{2069} has already joined \u{2066}#x\u{2069}."
        );
        assert_eq!(model.channel_open_request().unwrap().1, &channel("x"));
        assert!(typed_and_pressed(&mut model, "room").is_empty());
        assert_eq!(
            model.channel_snackbar().unwrap().said.english(),
            "\u{2066}#room\u{2069} is already joined for \u{2068}Ann a\u{2069} automatically, by this device's settings."
        );
        let mut one = UiModel::new();
        one.channels_listed(vec![(id("x"), 5)], Vec::new());
        typed_and_pressed(&mut one, "x");
        assert_eq!(
            one.channel_snackbar().unwrap().said,
            Said::of(UiText::AlreadyJoined).with("channel", "\u{2066}#x\u{2069}".to_owned())
        );
    }

    /// Design §5.1 step 4, F14: a stored join the session does not hold
    /// is answered with nothing sent: the conversation opens on its line,
    /// Try again focused, and no snackbar. Mutation: `AlreadyJoined`
    /// shown for it.
    #[test]
    fn a_stored_join_not_joined_now_opens_its_conversation_with_no_snackbar() {
        let mut model = UiModel::new();
        model.channels_listed(vec![(id("x"), 5)], Vec::new());
        model.channels_refused(vec![id("x")]);
        assert!(typed_and_pressed(&mut model, "x").is_empty());
        assert_eq!(model.join_page(), None);
        assert_eq!(model.channel_open_request().unwrap().1, &channel("x"));
        assert_eq!(model.channel_snackbar(), None);
        assert_eq!(focus(&model).1, ChannelFocus::LineButton(channel("x")));
        assert_eq!(
            model.channel_line(&channel("x")).unwrap().button,
            UiText::TryAgain
        );
    }

    /// Design §8: Try again asks the session again and writes no row:
    /// done, the composer comes back with `ConfirmJoined` (F8) and the
    /// join keeps its time; refused again, the line stays and its own
    /// reason is read again (F9), with no "Not joined:" in it. Mutations:
    /// a Joined outcome writing its time over the stored one; the
    /// refusal shown in the not-joined-now line.
    #[test]
    fn try_again_of_a_refused_join_asks_again_and_keeps_its_time() {
        let mut model = UiModel::new();
        model.channels_listed(vec![(id("x"), 5)], Vec::new());
        model.channels_refused(vec![id("x")]);
        assert_eq!(
            input(&mut model, ChannelsInput::LineAction(id("x"))),
            vec![ChannelAct::JoinAgain(id("x"))]
        );
        let line = model.channel_line(&channel("x")).unwrap();
        assert_eq!(
            line.running,
            Some(Said::of(UiText::Joining).with("channel", "\u{2066}#x\u{2069}".to_owned()))
        );
        model.join_ended(&id("x"), JoinOutcome::Refused);
        let line = model.channel_line(&channel("x")).unwrap();
        assert_eq!(line.lead, None);
        assert_eq!(line.text, Said::of(UiText::ChannelNotJoinedLine));
        assert_eq!(line.running, None);
        let (_, target, announce) = focus(&model);
        assert_eq!(target, ChannelFocus::LineButton(channel("x")));
        assert_eq!(
            announce,
            Some(Said::of(UiText::ChannelNotJoinedReason).english())
        );

        input(&mut model, ChannelsInput::LineAction(id("x")));
        model.join_ended(&id("x"), JoinOutcome::Joined { at: 999 });
        assert_eq!(model.channel_line(&channel("x")), None);
        assert_eq!(
            model.channel_snackbar().unwrap().said.text,
            UiText::ConfirmJoined
        );
        assert_eq!(focus(&model).1, ChannelFocus::Composer(channel("x")));
        let row = model
            .conversations()
            .into_iter()
            .find(|s| s.key == channel("x"))
            .unwrap();
        assert_eq!(row.last_activity, 5, "the stored join's own time");
    }

    /// Design §6.4: a not-joined channel's Join runs §5.1 from step 4;
    /// its refusal shows in the line as "Not joined:" and the reason, no
    /// id between them, `JoinFailed` unchanged since the line's button is
    /// Join; focus stays on the button, the reason read once (F9).
    /// Mutation: the id put in the line.
    #[test]
    fn a_lines_join_shows_its_refusal_in_the_line_with_no_id() {
        let mut model = UiModel::new();
        model.received(crate::model::channel_list::tests::post(1, "gone", 10));
        model.channels_listed(Vec::new(), Vec::new());
        assert_eq!(
            input(&mut model, ChannelsInput::LineAction(id("gone"))),
            vec![ChannelAct::Join(id("gone"))]
        );
        model.join_ended(&id("gone"), JoinOutcome::Failed);
        let line = model.channel_line(&channel("gone")).unwrap();
        assert_eq!(line.lead, Some(UiText::JoinRefusedLead));
        assert_eq!(line.text, Said::of(UiText::JoinFailed));
        assert!(!line.text.english().contains("gone"));
        assert_eq!(line.button, UiText::JoinAction);
        let (_, target, announce) = focus(&model);
        assert_eq!(target, ChannelFocus::LineButton(channel("gone")));
        assert_eq!(announce, Some(Said::of(UiText::JoinFailed).english()));
        // No session: refused before the call, in the line.
        let mut idle = starting();
        idle.received(crate::model::channel_list::tests::post(1, "gone", 10));
        idle.channels_listed(Vec::new(), Vec::new());
        assert!(input(&mut idle, ChannelsInput::LineAction(id("gone"))).is_empty());
        assert_eq!(
            idle.channel_line(&channel("gone")).unwrap().text,
            Said::of(UiText::JoinNoSession)
        );
    }

    /// Design §10's focus table, the Join rows: each case asks focus once,
    /// with a new id, where the table says; an input that moves nothing
    /// asks nothing. Mutation: Close sending focus to the field.
    #[test]
    fn each_row_of_the_focus_table_is_asked_once() {
        let mut model = UiModel::new();
        model.channels_listed(vec![(id("r"), 1)], Vec::new());
        let mut seen = Vec::new();
        input(&mut model, ChannelsInput::OpenJoin);
        asked(&model, &mut seen, &ChannelFocus::Field); // F1
        input(&mut model, ChannelsInput::Field("x y".to_owned()));
        input(&mut model, ChannelsInput::Join);
        asked(&model, &mut seen, &ChannelFocus::Field); // F2
        input(&mut model, ChannelsInput::Field("x".to_owned()));
        input(&mut model, ChannelsInput::Join);
        assert_eq!(focus(&model).0, seen[1], "F3: Join keeps focus");
        model.join_ended(&id("x"), JoinOutcome::Joined { at: 2 });
        asked(&model, &mut seen, &ChannelFocus::Composer(channel("x"))); // F4
        input(&mut model, ChannelsInput::OpenJoin);
        asked(&model, &mut seen, &ChannelFocus::Field);
        input(&mut model, ChannelsInput::CloseJoin);
        asked(&model, &mut seen, &ChannelFocus::AppOptions); // F11
        input(&mut model, ChannelsInput::CloseJoin);
        assert_eq!(focus(&model).0, seen[seen.len() - 1], "closed: nothing");
        model.channels_refused(vec![id("r")]);
        input(&mut model, ChannelsInput::OpenJoin);
        asked(&model, &mut seen, &ChannelFocus::Field);
        input(&mut model, ChannelsInput::Field("r".to_owned()));
        input(&mut model, ChannelsInput::Join);
        asked(&model, &mut seen, &ChannelFocus::LineButton(channel("r"))); // F14
        input(&mut model, ChannelsInput::LineAction(id("r")));
        model.join_ended(&id("r"), JoinOutcome::Failed);
        asked(&model, &mut seen, &ChannelFocus::LineButton(channel("r"))); // F9
        input(&mut model, ChannelsInput::LineAction(id("r")));
        model.join_ended(&id("r"), JoinOutcome::Joined { at: 1 });
        asked(&model, &mut seen, &ChannelFocus::Composer(channel("r"))); // F8
    }

    /// The latest focus request is `want`, under an id not seen before.
    fn asked(model: &UiModel, seen: &mut Vec<u64>, want: &ChannelFocus) {
        let (n, target, _) = focus(model);
        assert_eq!(&target, want);
        assert!(!seen.contains(&n), "a new request");
        seen.push(n);
    }

    /// `c` joined, its Leave counted with `counts` and confirmed.
    fn confirmed(model: &mut UiModel, c: &str, counts: LeaveCounts) -> Vec<ChannelAct> {
        assert_eq!(
            input(model, ChannelsInput::OpenLeave(id(c))),
            vec![ChannelAct::CountLeave(id(c))]
        );
        model.leave_counted(&id(c), Some(counts));
        input(model, ChannelsInput::ConfirmLeave)
    }

    /// `c` left, nothing pending.
    fn left(model: &mut UiModel, c: &str) {
        confirmed(model, c, LeaveCounts::default());
        model.leave_ended(
            &id(c),
            &LeaveEnding::Done {
                cancelled: Vec::new(),
            },
        );
    }

    fn dialog_lines(model: &UiModel) -> Vec<Said> {
        model.leave_dialog().expect("the dialog").lines
    }

    fn counted(text: UiText, n: u64) -> Said {
        Said::of(text).with("n", n.to_string())
    }

    /// A pending post of channel `c`, row `row`.
    fn pending(model: &mut UiModel, row: i64, c: &str) {
        model.sent(
            RowId::from_stored(row),
            &Destination::Broadcast(id(c)),
            envelope(u32::try_from(row).expect("small"), "waiting"),
            row.unsigned_abs(),
        );
    }

    /// Design §7.2: each count line shows only when its count is not
    /// zero, a pending post that may have reached the channel on a line of
    /// its own that never calls it unsent, and `LeaveOthers` only with two
    /// or more held. Mutation: every pending post counted as unsent.
    #[test]
    fn each_count_line_shows_only_when_not_zero() {
        let mut model = two_held("b");
        model.channels_listed(vec![(id("x"), 1)], Vec::new());
        input(&mut model, ChannelsInput::OpenLeave(id("x")));
        model.leave_counted(&id("x"), Some(LeaveCounts::default()));
        let view = model.leave_dialog().unwrap();
        assert_eq!(view.title.english(), "Leave \u{2066}#x\u{2069}?");
        assert_eq!(
            view.lines,
            vec![
                Said::of(UiText::LeaveBodyAs).with("identity", "\u{2068}Ann b\u{2069}".to_owned()),
                Said::of(UiText::LeaveOthers),
            ]
        );
        input(&mut model, ChannelsInput::CancelLeave);
        input(&mut model, ChannelsInput::OpenLeave(id("x")));
        model.leave_counted(
            &id("x"),
            Some(LeaveCounts {
                unread: 1,
                kept: 2,
                pending: 3,
                may_have_reached: 1,
            }),
        );
        assert_eq!(
            dialog_lines(&model)[1..],
            [
                counted(UiText::LeaveKeepsUnreadOne, 1),
                counted(UiText::LeaveKeepsKeptOther, 2),
                counted(UiText::LeavePendingOther, 2),
                counted(UiText::LeavePendingMayHaveReachedOne, 1),
                Said::of(UiText::LeaveOthers),
            ]
        );
        let mut one = UiModel::new();
        one.channels_listed(vec![(id("x"), 1)], Vec::new());
        input(&mut one, ChannelsInput::OpenLeave(id("x")));
        one.leave_counted(
            &id("x"),
            Some(LeaveCounts {
                pending: 1,
                ..LeaveCounts::default()
            }),
        );
        assert_eq!(
            dialog_lines(&one),
            vec![
                Said::of(UiText::LeaveBody),
                counted(UiText::LeavePendingOne, 1)
            ]
        );
    }

    /// Design §7.2: with read, not kept posts shown, exactly one of
    /// `LeaveReadGo` (nothing unread or kept held) and `LeaveReadGoLater`;
    /// with none shown, neither. Mutation: both pushed.
    #[test]
    fn read_go_and_read_go_later_are_never_both() {
        let mut model = UiModel::new();
        model.channels_listed(vec![(id("x"), 1)], Vec::new());
        let reads = |model: &UiModel| {
            dialog_lines(model)
                .into_iter()
                .filter(|s| matches!(s.text, UiText::LeaveReadGo | UiText::LeaveReadGoLater))
                .map(|s| s.text)
                .collect::<Vec<_>>()
        };
        input(&mut model, ChannelsInput::OpenLeave(id("x")));
        model.leave_counted(&id("x"), Some(LeaveCounts::default()));
        assert!(reads(&model).is_empty(), "no read post shown");
        input(&mut model, ChannelsInput::CancelLeave);
        model.received(post(1, "x", 10));
        model.read(RowId::from_stored(1));
        input(&mut model, ChannelsInput::OpenLeave(id("x")));
        model.leave_counted(&id("x"), Some(LeaveCounts::default()));
        assert_eq!(reads(&model), [UiText::LeaveReadGo]);
        input(&mut model, ChannelsInput::CancelLeave);
        input(&mut model, ChannelsInput::OpenLeave(id("x")));
        model.leave_counted(
            &id("x"),
            Some(LeaveCounts {
                kept: 1,
                ..LeaveCounts::default()
            }),
        );
        assert_eq!(reads(&model), [UiText::LeaveReadGoLater]);
    }

    /// Design §7.2, F12: the confirm carries the two pending counts the
    /// person was told; while Leave runs, Leave is named `Leaving` with its
    /// progress, Cancel is disabled and out of the tab order, and nothing
    /// closes the dialog or starts a second Leave. Mutation: Cancel
    /// closing a running dialog.
    #[test]
    fn while_leave_runs_cancel_is_disabled_and_nothing_closes_it() {
        let mut model = UiModel::new();
        model.channels_listed(vec![(id("x"), 1)], Vec::new());
        let counts = LeaveCounts {
            pending: 2,
            may_have_reached: 1,
            ..LeaveCounts::default()
        };
        assert_eq!(
            confirmed(&mut model, "x", counts),
            vec![ChannelAct::Leave {
                channel: id("x"),
                told: LeaveTold {
                    pending: 2,
                    may_have_reached: 1
                }
            }]
        );
        let asked = focus(&model).0;
        let view = model.leave_dialog().unwrap();
        assert!(!view.cancel.enabled && !view.cancel.in_tab_order && !view.closes);
        assert!(view.leave.progress);
        assert_eq!(
            view.leave.running_name.unwrap().english(),
            "Leaving \u{2066}#x\u{2069}"
        );
        input(&mut model, ChannelsInput::CancelLeave);
        assert!(input(&mut model, ChannelsInput::ConfirmLeave).is_empty());
        assert!(input(&mut model, ChannelsInput::OpenLeave(id("x"))).is_empty());
        assert!(model.leave_dialog().is_some(), "still open");
        assert_eq!(focus(&model).0, asked, "focus stays on Leave");
    }

    /// Design §7.3, STATE.md A 2026-12-05: Done closes the dialog and
    /// confirms; every cancelled post is gone at once, one that may have
    /// reached the channel too, and no row shows a cancelled status
    /// (acceptance 9e); the conversation shows `ChannelLeftLine` with Join
    /// again, focused (F7), and no Leave. Mutation: the may-have-reached
    /// post kept shown as cancelled -- one row is left, reading
    /// `CancelledMayHaveReachedChannel`.
    #[test]
    fn leave_done_drops_the_pending_posts_and_shows_the_left_line() {
        let mut model = UiModel::new();
        model.channels_listed(vec![(id("x"), 1)], Vec::new());
        pending(&mut model, 7, "x");
        pending(&mut model, 8, "x");
        assert_eq!(model.messages(&channel("x")).len(), 2);
        confirmed(
            &mut model,
            "x",
            LeaveCounts {
                pending: 2,
                may_have_reached: 1,
                ..LeaveCounts::default()
            },
        );
        model.leave_ended(
            &id("x"),
            &LeaveEnding::Done {
                cancelled: vec![
                    CancelledPost {
                        row: RowId::from_stored(7),
                        may_have_reached: false,
                    },
                    CancelledPost {
                        row: RowId::from_stored(8),
                        may_have_reached: true,
                    },
                ],
            },
        );
        assert_eq!(model.leave_dialog(), None);
        let shown = model.messages(&channel("x"));
        assert!(
            !shown.iter().any(|m| matches!(
                m.label,
                LabelKey::Cancelled
                    | LabelKey::CancelledMayHaveBeenReceived
                    | LabelKey::CancelledMayHaveReachedChannel
            )),
            "no row shows a cancelled status"
        );
        assert!(shown.is_empty(), "both posts gone at once");
        let snack = model.channel_snackbar().unwrap();
        assert_eq!(snack.said.english(), "Left \u{2066}#x\u{2069}");
        assert!(!snack.try_again);
        assert_eq!(
            model.channel_standing(&id("x")),
            Some(ChannelStanding::Left)
        );
        let line = model.channel_line(&channel("x")).unwrap();
        assert_eq!(line.text, Said::of(UiText::ChannelLeftLine));
        assert_eq!(line.button, UiText::JoinAgain);
        assert_eq!(focus(&model).1, ChannelFocus::LineButton(channel("x")));
        assert!(!model.leave_offered(&channel("x")));
        input(&mut model, ChannelsInput::SnackbarClosed(snack.id));
        assert!(
            model.messages(&channel("x")).is_empty(),
            "nothing comes back"
        );
    }

    /// Design §7.3, F10: the Try again of a store refusal's `LeaveFailed`
    /// sends focus to the conversation's header title while its Leave
    /// runs, `Leaving` announced once with it; refused again, focus goes
    /// to the overflow button (F13); done, to Join again (F7). Mutation:
    /// no focus asked on Try again -- the overflow's request stands, and
    /// nothing says `Leaving`.
    #[test]
    fn try_again_after_a_store_refusal_focuses_the_header_title_saying_leaving() {
        let mut model = UiModel::new();
        model.channels_listed(vec![(id("x"), 1)], Vec::new());
        confirmed(&mut model, "x", LeaveCounts::default());
        let mut seen = Vec::new();
        for ending in [LeaveEnding::Failed, LeaveEnding::Failed] {
            model.leave_ended(&id("x"), &ending);
            asked(&model, &mut seen, &ChannelFocus::Overflow(channel("x"))); // F13
            let snack = model.channel_snackbar().unwrap();
            assert_eq!(
                input(&mut model, ChannelsInput::SnackbarTryAgain(snack.id)),
                vec![ChannelAct::Leave {
                    channel: id("x"),
                    told: LeaveTold::default()
                }]
            );
            asked(&model, &mut seen, &ChannelFocus::HeaderTitle(channel("x"))); // F10
            assert_eq!(
                focus(&model).2.as_deref(),
                Some("Leaving \u{2066}#x\u{2069}"),
                "announced once, with the focus"
            );
        }
        model.leave_ended(
            &id("x"),
            &LeaveEnding::Done {
                cancelled: Vec::new(),
            },
        );
        asked(&model, &mut seen, &ChannelFocus::LineButton(channel("x"))); // F7
        assert_eq!(focus(&model).2, None);
    }

    /// Design §7.3, F13, F10: a Leave the root refused closes the dialog
    /// and changes nothing; `LeaveFailed`'s Try again runs Leave again
    /// with the counts the person was told and no second dialog; done, it
    /// lands as from the dialog. A closed snackbar's Try again does
    /// nothing. Mutation: Try again opening the dialog again.
    #[test]
    fn leave_failed_offers_try_again_with_no_second_dialog() {
        let mut model = UiModel::new();
        model.channels_listed(vec![(id("x"), 1)], Vec::new());
        let counts = LeaveCounts {
            pending: 2,
            may_have_reached: 1,
            ..LeaveCounts::default()
        };
        confirmed(&mut model, "x", counts);
        model.leave_ended(&id("x"), &LeaveEnding::Failed);
        assert_eq!(model.leave_dialog(), None);
        let snack = model.channel_snackbar().unwrap();
        assert!(snack.try_again);
        assert_eq!(
            snack.said.english(),
            "Could not leave \u{2066}#x\u{2069}. Nothing was changed."
        );
        assert_eq!(focus(&model).1, ChannelFocus::Overflow(channel("x")));
        assert_eq!(
            model.channel_standing(&id("x")),
            Some(ChannelStanding::Joined)
        );
        assert!(model.leave_offered(&channel("x")));
        assert_eq!(
            input(&mut model, ChannelsInput::SnackbarTryAgain(snack.id)),
            vec![ChannelAct::Leave {
                channel: id("x"),
                told: LeaveTold {
                    pending: 2,
                    may_have_reached: 1
                }
            }],
            "both told counts resent"
        );
        assert_eq!(model.leave_dialog(), None, "no second dialog");
        assert_eq!(model.channel_snackbar(), None);
        model.leave_ended(
            &id("x"),
            &LeaveEnding::Done {
                cancelled: Vec::new(),
            },
        );
        assert_eq!(focus(&model).1, ChannelFocus::LineButton(channel("x")));

        let mut closed = UiModel::new();
        closed.channels_listed(vec![(id("x"), 1)], Vec::new());
        confirmed(&mut closed, "x", counts);
        closed.leave_ended(&id("x"), &LeaveEnding::Failed);
        let id_closed = closed.channel_snackbar().unwrap().id;
        input(&mut closed, ChannelsInput::SnackbarClosed(id_closed));
        assert!(input(&mut closed, ChannelsInput::SnackbarTryAgain(id_closed)).is_empty());
    }

    /// STATE.md A 2026-12-05, A 2026-12-07: a Leave refused because more
    /// posts were pending, or more held an attempt, than the person was
    /// told of changes nothing, says so with `LeaveFailedMorePending`
    /// (§7.3: why the dialog comes back), and its Try again counts again
    /// rather than resending the stale counts; the new counts open the
    /// dialog, Cancel focused (F6). Mutations: `MorePending` mapped as
    /// `Failed` -- `LeaveFailed` shows and Try again resends the told
    /// counts `2` and `1`; `LeaveFailed` shown with Try again counting
    /// again -- the text fails.
    #[test]
    fn a_leave_refused_for_more_pending_counts_again_on_try_again() {
        let mut model = UiModel::new();
        model.channels_listed(vec![(id("x"), 1)], Vec::new());
        let counts = LeaveCounts {
            pending: 2,
            may_have_reached: 1,
            ..LeaveCounts::default()
        };
        confirmed(&mut model, "x", counts);
        model.leave_ended(&id("x"), &LeaveEnding::MorePending);
        assert_eq!(model.leave_dialog(), None);
        let snack = model.channel_snackbar().unwrap();
        assert_eq!(snack.said.text, UiText::LeaveFailedMorePending);
        assert_eq!(
            snack.said.english(),
            "Could not leave \u{2066}#x\u{2069}, because the posts waiting to be sent \
             are no longer what you were shown. Nothing was changed."
        );
        assert!(snack.try_again);
        assert_eq!(focus(&model).1, ChannelFocus::Overflow(channel("x")));
        assert_eq!(
            model.channel_standing(&id("x")),
            Some(ChannelStanding::Joined)
        );
        assert_eq!(
            input(&mut model, ChannelsInput::SnackbarTryAgain(snack.id)),
            vec![ChannelAct::CountLeave(id("x"))]
        );
        model.leave_counted(
            &id("x"),
            Some(LeaveCounts {
                pending: 2,
                may_have_reached: 2,
                ..LeaveCounts::default()
            }),
        );
        assert!(model.leave_dialog().is_some());
        assert_eq!(focus(&model).1, ChannelFocus::LeaveCancel, "F6");
        assert_eq!(
            input(&mut model, ChannelsInput::ConfirmLeave),
            vec![ChannelAct::Leave {
                channel: id("x"),
                told: LeaveTold {
                    pending: 2,
                    may_have_reached: 2
                }
            }],
            "the recounted two, the total unchanged"
        );
    }

    /// STATE.md A 2026-12-07: the Leave carries the two counts exactly as
    /// the dialog's two pending lines say them -- the posts not sent and,
    /// apart, those that may have reached -- a `may_have_reached` above
    /// the total told as the total, as the line renders it. Mutations: the
    /// second count carried as `0` -- the first case carries 0 of 1; as
    /// `pending` -- the first carries 3 of 1; `may_have_reached` carried
    /// unclamped -- the second carries 5 of 2.
    #[test]
    fn the_leave_carries_the_two_counts_the_dialog_tells() {
        for (counts, lines, told) in [
            (
                LeaveCounts {
                    pending: 3,
                    may_have_reached: 1,
                    ..LeaveCounts::default()
                },
                vec![
                    counted(UiText::LeavePendingOther, 2),
                    counted(UiText::LeavePendingMayHaveReachedOne, 1),
                ],
                LeaveTold {
                    pending: 3,
                    may_have_reached: 1,
                },
            ),
            (
                LeaveCounts {
                    pending: 2,
                    may_have_reached: 5,
                    ..LeaveCounts::default()
                },
                vec![counted(UiText::LeavePendingMayHaveReachedOther, 2)],
                LeaveTold {
                    pending: 2,
                    may_have_reached: 2,
                },
            ),
        ] {
            let mut model = UiModel::new();
            model.channels_listed(vec![(id("x"), 1)], Vec::new());
            input(&mut model, ChannelsInput::OpenLeave(id("x")));
            model.leave_counted(&id("x"), Some(counts));
            assert_eq!(dialog_lines(&model)[1..], lines, "{counts:?}");
            assert_eq!(
                input(&mut model, ChannelsInput::ConfirmLeave),
                vec![ChannelAct::Leave {
                    channel: id("x"),
                    told
                }],
                "{counts:?}"
            );
        }
    }

    /// STATE.md A 2026-12-05: counts that cannot be read open no dialog;
    /// the Leave is refused with `LeaveFailed` and nothing changed, and its
    /// Try again counts again. Mutation: an unread count passing as the
    /// counts of nothing -- no refusal shows.
    #[test]
    fn counts_that_cannot_be_read_open_no_dialog_and_refuse_the_leave() {
        let mut model = UiModel::new();
        model.channels_listed(vec![(id("x"), 1)], Vec::new());
        input(&mut model, ChannelsInput::OpenLeave(id("x")));
        model.leave_counted(&id("x"), None);
        assert_eq!(model.leave_dialog(), None);
        let snack = model.channel_snackbar().unwrap();
        assert_eq!(snack.said.text, UiText::LeaveFailed);
        assert_eq!(
            model.channel_standing(&id("x")),
            Some(ChannelStanding::Joined)
        );
        assert_eq!(
            input(&mut model, ChannelsInput::SnackbarTryAgain(snack.id)),
            vec![ChannelAct::CountLeave(id("x"))]
        );
        model.leave_counted(&id("x"), Some(LeaveCounts::default()));
        assert!(model.leave_dialog().is_some());
    }

    /// Design §7.1: Leave is absent while a Leave of the channel runs,
    /// from the dialog and from a snackbar's Try again, and offered again
    /// once it is refused; another channel's Leave stays offered. Mutation:
    /// `leave_offered` not asking about the running Leave -- it is offered
    /// while the dialog's Leave runs.
    #[test]
    fn leave_is_absent_while_a_leave_of_the_channel_runs() {
        let mut model = UiModel::new();
        model.channels_listed(vec![(id("x"), 1), (id("y"), 2)], Vec::new());
        assert!(model.leave_offered(&channel("x")), "the premise");
        confirmed(&mut model, "x", LeaveCounts::default());
        assert!(!model.leave_offered(&channel("x")), "the dialog's runs");
        assert!(model.leave_offered(&channel("y")), "another channel's");
        model.leave_ended(&id("x"), &LeaveEnding::Failed);
        assert!(model.leave_offered(&channel("x")), "refused: offered");
        let snack = model.channel_snackbar().unwrap();
        input(&mut model, ChannelsInput::SnackbarTryAgain(snack.id));
        assert!(!model.leave_offered(&channel("x")), "Try again's runs");
        model.leave_ended(&id("x"), &LeaveEnding::Failed);
        assert!(model.leave_offered(&channel("x")), "refused again");
    }

    /// Design §7.1: Leave is absent for the first identity's configured
    /// channel, also with a stored join of it, for a channel left, and for
    /// one never held; asking for it there asks nothing. Mutation: Leave
    /// offered on a left channel.
    #[test]
    fn leave_is_absent_for_a_configurations_a_left_and_a_never_held_channel() {
        let mut model = UiModel::new();
        model.received(post(1, "never", 10));
        model.channels_listed(vec![(id("room"), 1), (id("x"), 2)], vec![id("room")]);
        left(&mut model, "x");
        for c in ["room", "x", "never"] {
            assert!(!model.leave_offered(&channel(c)), "{c}");
            assert!(
                input(&mut model, ChannelsInput::OpenLeave(id(c))).is_empty(),
                "{c}"
            );
        }
    }

    /// STATE.md: a left channel stays listed while it holds an unread or
    /// kept post and no longer, its row's second line ending
    /// `ChannelLeftTag`. Mutation: a left channel listed as a joined one.
    #[test]
    fn a_left_channel_is_listed_only_while_it_holds_unread_or_kept() {
        let mut model = UiModel::new();
        model.channels_listed(vec![(id("x"), 1)], Vec::new());
        model.received(post(1, "x", 10));
        left(&mut model, "x");
        let row = model
            .conversations()
            .into_iter()
            .find(|s| s.key == channel("x"))
            .expect("unread: listed");
        assert_eq!(
            row.channel.and_then(ChannelStanding::row_tag),
            Some(UiText::ChannelLeftTag)
        );
        model.read(RowId::from_stored(1));
        assert!(!model.conversations().iter().any(|s| s.key == channel("x")));
    }

    /// Design §7.3: the open conversation of a left channel stays as it
    /// was, read posts included, until the person closes it; then it
    /// leaves the list, its read posts go with it, and it is no longer
    /// remembered as left. Mutation: the open conversation not excepted.
    #[test]
    fn an_open_left_conversation_stays_until_closed_and_its_read_posts_go_with_it() {
        let mut model = UiModel::new();
        model.started(Vec::new(), Vec::new(), None);
        model.channels_listed(vec![(id("x"), 1)], Vec::new());
        model.window_input(WindowInput::Opened(channel("x")));
        model.received(post(1, "x", 10));
        model.read(RowId::from_stored(1));
        left(&mut model, "x");
        assert!(model.conversations().iter().any(|s| s.key == channel("x")));
        assert_eq!(model.messages(&channel("x")).len(), 1);
        model.window_input(WindowInput::Closed(channel("x")));
        assert!(!model.conversations().iter().any(|s| s.key == channel("x")));
        assert!(model.messages(&channel("x")).is_empty());
        assert_eq!(
            model.channel_standing(&id("x")),
            Some(ChannelStanding::NotHeld)
        );
    }

    /// Design §7.3: Join again runs §5.1 from step 4; its refusals show in
    /// the line after "Not joined:" with no id, `JoinAgainFailed` in
    /// `JoinFailed`'s place; done, the composer comes back. Mutation:
    /// `JoinFailed` shown in a left channel's line.
    #[test]
    fn join_again_shows_its_refusal_in_the_line_with_no_id_and_its_own_failed_text() {
        let mut model = UiModel::new();
        model.channels_listed(vec![(id("x"), 1)], Vec::new());
        left(&mut model, "x");
        assert_eq!(
            input(&mut model, ChannelsInput::LineAction(id("x"))),
            vec![ChannelAct::Join(id("x"))]
        );
        model.join_ended(&id("x"), JoinOutcome::Failed);
        let line = model.channel_line(&channel("x")).unwrap();
        assert_eq!(line.lead, Some(UiText::JoinRefusedLead));
        assert_eq!(line.text, Said::of(UiText::JoinAgainFailed));
        assert_eq!(line.button, UiText::JoinAgain);
        input(&mut model, ChannelsInput::LineAction(id("x")));
        model.join_ended(&id("x"), JoinOutcome::Refused);
        assert_eq!(
            model.channel_line(&channel("x")).unwrap().text,
            Said::of(UiText::JoinRefusedSession)
        );
        input(&mut model, ChannelsInput::LineAction(id("x")));
        model.join_ended(&id("x"), JoinOutcome::Joined { at: 9 });
        assert_eq!(model.channel_line(&channel("x")), None);
        assert_eq!(
            model.channel_standing(&id("x")),
            Some(ChannelStanding::Joined)
        );
        assert!(model.leave_offered(&channel("x")));
    }

    /// `LEFT_CAP`: the channels remembered as left are bounded, the oldest
    /// Leave forgotten first and then drawn as not joined. Mutation: no
    /// bound -- the first stays left.
    #[test]
    fn the_channels_remembered_as_left_are_bounded() {
        let mut model = UiModel::new();
        let all = joins(LEFT_CAP + 1);
        model.channels_listed(all.clone(), Vec::new());
        for (c, _) in &all {
            left(&mut model, c.as_str());
        }
        let left_now = all
            .iter()
            .filter(|(c, _)| model.channel_standing(c) == Some(ChannelStanding::Left))
            .count();
        assert_eq!(left_now, LEFT_CAP);
        assert_eq!(
            model.channel_standing(&all[0].0),
            Some(ChannelStanding::NotHeld)
        );
        assert_eq!(
            model.channel_standing(&all[LEFT_CAP].0),
            Some(ChannelStanding::Left)
        );
    }

    /// STATE.md, A 2026-12-07: the left set handed to the model made next
    /// in the process is told there, the oldest Leave first, and stays
    /// bounded by `LEFT_CAP`, the oldest forgotten. Mutations run, each
    /// failing it: `left_in_order` unsorted (by `ChannelId`); `carry_left`
    /// with no bound; `carry_channels_left` doing nothing.
    #[test]
    fn left_channels_carried_are_bounded_and_keep_their_order() {
        let mut model = UiModel::new();
        model.channels_listed(vec![(id("zz"), 1), (id("aa"), 1)], Vec::new());
        left(&mut model, "zz");
        left(&mut model, "aa");
        assert_eq!(model.channels_left(), vec![id("zz"), id("aa")]);

        let mut next = UiModel::new();
        next.carry_channels_left(model.channels_left());
        next.channels_listed(Vec::new(), Vec::new());
        assert_eq!(next.channels_left(), vec![id("zz"), id("aa")]);
        assert_eq!(
            next.channel_standing(&id("zz")),
            Some(ChannelStanding::Left)
        );
        assert_eq!(
            next.channel_line(&channel("aa")).map(|l| l.text),
            Some(Said::of(UiText::ChannelLeftLine))
        );

        let many: Vec<_> = joins(LEFT_CAP + 1).into_iter().map(|(c, _)| c).collect();
        let mut full = UiModel::new();
        full.carry_channels_left(many.clone());
        full.channels_listed(Vec::new(), Vec::new());
        assert_eq!(full.channels_left().len(), LEFT_CAP);
        assert_eq!(
            full.channel_standing(&many[0]),
            Some(ChannelStanding::NotHeld)
        );
        assert_eq!(
            full.channel_standing(&many[LEFT_CAP]),
            Some(ChannelStanding::Left)
        );
    }

    /// STATE.md, A 2026-12-07: a channel is told left while no row and no
    /// configuration stands for its join. For the first identity a
    /// listing whose configuration names it ends the telling, so a later
    /// one that no longer names it shows it not held, not left; a stored
    /// join ends it for any identity; the configuration, not the second
    /// identity's, ends nothing of its. Mutations run: `listed` not
    /// pruning against the configuration -- `a` shows Left at the last
    /// listing; pruning whatever `first` says -- `b`'s `x` is ended.
    #[test]
    fn a_start_whose_configuration_names_a_left_channel_ends_left() {
        let mut a = two_held("a");
        a.channels_listed(vec![(id("x"), 1), (id("y"), 1)], Vec::new());
        left(&mut a, "x");
        left(&mut a, "y");
        a.channels_listed(Vec::new(), vec![id("x")]);
        assert_eq!(
            a.channel_standing(&id("x")),
            Some(ChannelStanding::Settings)
        );
        a.channels_listed(vec![(id("y"), 2)], Vec::new());
        assert_eq!(a.channel_standing(&id("y")), Some(ChannelStanding::Joined));
        a.channels_listed(Vec::new(), Vec::new());
        assert_eq!(a.channel_standing(&id("x")), Some(ChannelStanding::NotHeld));
        assert_eq!(a.channel_standing(&id("y")), Some(ChannelStanding::NotHeld));
        assert!(a.channels_left().is_empty());

        let mut b = two_held("b");
        b.channels_listed(vec![(id("x"), 1)], Vec::new());
        left(&mut b, "x");
        b.channels_listed(Vec::new(), vec![id("x")]);
        assert_eq!(b.channel_standing(&id("x")), Some(ChannelStanding::Left));
        b.channels_listed(Vec::new(), Vec::new());
        assert_eq!(b.channel_standing(&id("x")), Some(ChannelStanding::Left));
    }

    /// Design §10's focus table, the Leave rows: F6 on open and on Cancel,
    /// F12 asks nothing, F7 on Done, F13 on a failure, F10 its Try again
    /// done as F7. Mutation: Cancel sending focus to the line.
    #[test]
    fn each_leave_row_of_the_focus_table_is_asked_once() {
        let mut model = UiModel::new();
        model.channels_listed(vec![(id("x"), 1)], Vec::new());
        let mut seen = Vec::new();
        input(&mut model, ChannelsInput::OpenLeave(id("x")));
        model.leave_counted(&id("x"), Some(LeaveCounts::default()));
        asked(&model, &mut seen, &ChannelFocus::LeaveCancel); // F6
        input(&mut model, ChannelsInput::CancelLeave);
        asked(&model, &mut seen, &ChannelFocus::Overflow(channel("x"))); // F6
        input(&mut model, ChannelsInput::OpenLeave(id("x")));
        model.leave_counted(&id("x"), Some(LeaveCounts::default()));
        asked(&model, &mut seen, &ChannelFocus::LeaveCancel);
        input(&mut model, ChannelsInput::ConfirmLeave);
        assert_eq!(focus(&model).0, seen[seen.len() - 1], "F12");
        model.leave_ended(&id("x"), &LeaveEnding::Failed);
        asked(&model, &mut seen, &ChannelFocus::Overflow(channel("x"))); // F13
        let snack = model.channel_snackbar().unwrap().id;
        input(&mut model, ChannelsInput::SnackbarTryAgain(snack));
        model.leave_ended(
            &id("x"),
            &LeaveEnding::Done {
                cancelled: Vec::new(),
            },
        );
        asked(&model, &mut seen, &ChannelFocus::LineButton(channel("x"))); // F10
    }

    /// The model shows one snackbar: a channel's closes the one up, and
    /// one that opens after closes the channel's. Mutation: a channel
    /// snackbar opening beside the other.
    #[test]
    fn one_snackbar_at_a_time_across_channels_and_rows() {
        let mut model = UiModel::new();
        model.channels_listed(Vec::new(), Vec::new());
        model.identifier_copied(channel("y"));
        assert!(model.snackbar().is_some());
        typed_and_pressed(&mut model, "x");
        model.join_ended(&id("x"), JoinOutcome::Joined { at: 1 });
        assert!(model.channel_snackbar().is_some());
        assert_eq!(model.snackbar(), None);
        model.identifier_copied(channel("x"));
        assert!(model.snackbar().is_some());
        assert_eq!(model.channel_snackbar(), None);
    }
}
