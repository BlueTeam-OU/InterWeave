// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! What the person does with an identity's channels, and what the root
//! tells back (design/2026-12-03-channel-join-leave.md §5, §6, §8, §10):
//! the Join page, the Join at the end of a channel's line, the channel
//! snackbars and the focus each case asks.

use interweave_transport_api::ChannelId;

use super::{ConversationKey, UiModel};
use crate::channels::{
    ChannelAct, ChannelFocusAsk, ChannelSnackbar, ChannelsInput, JoinOutcome, JoinPageView,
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
    use crate::channels::{
        ChannelAct, ChannelFocus, ChannelStanding, ChannelsInput, JOIN_CAP, JoinControl,
        JoinOutcome, JoinRefusalView,
    };
    use crate::identities::{IdentityKey, IdentityState, Said};
    use crate::labels::UiText;
    use crate::model::UiModel;
    use crate::model::channel_list::tests::{channel, held, id, two_held};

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
