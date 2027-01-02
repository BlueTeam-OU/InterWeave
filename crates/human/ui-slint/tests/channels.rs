// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! Join a channel, drawn (design/2026-12-03-channel-join-leave.md §4, §5,
//! §6 and §10), through Slint's testing backend.
//!
//! These hand the model what the root would tell it and apply the view's
//! channel inputs as a root would, the root's acts recorded rather than
//! carried out (apps/human-desktop's `tests/channels.rs` drives the whole
//! root through the facade thread). What is proved is the view's half:
//! what the Chats menu, the Join page and the channel snackbar draw, name,
//! focus and hand back for a press. NOT proved here: a screen reader's
//! reading, the rendered look (`join_long_id.rs` draws one case), and a
//! run against a daemon (the desktop e2e's).

#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use std::time::Duration;

use i_slint_backend_testing::ElementHandle;
use interweave_human_chat_protocol::{HumanChatV2, MessageKind};
use interweave_human_client_api::{Origin, Received};
use interweave_human_core::RowId;
use interweave_human_ui_model::{
    ChannelAct, ChannelsInput, ConversationKey, HeldIdentity, IdentityKey, IdentityState,
    JoinOutcome, LeaveCounts, LeaveEnding, LeaveTold, RuntimeHost, UiModel, UiText, drawn_channel,
    fill, placeholder_en,
};
use interweave_human_ui_slint::{View, ViewEvent};
use interweave_profile_identity::ProfileIdentity;
use interweave_transport_api::ChannelId;
use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle as _, Model as _};

mod common;

fn en(t: UiText) -> &'static str {
    placeholder_en::text(t)
}

fn ch(name: &str) -> ChannelId {
    ChannelId::parse(name).expect("valid")
}

thread_local! {
    static PLATFORM: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// A window `width` by `height`, shown.
fn view_sized(width: f32, height: f32) -> View {
    if !PLATFORM.replace(true) {
        i_slint_backend_testing::init_no_event_loop();
    }
    let view = View::new(RuntimeHost::Daemon).expect("a window");
    view.window()
        .window()
        .set_size(slint::LogicalSize::new(width, height));
    common::phone_or_desktop_text(view.window().window(), width < 600.0);
    view.window().show().expect("shown");
    view
}

fn view() -> View {
    view_sized(1000.0, 1200.0)
}

fn held(tag: &str, first: bool) -> HeldIdentity {
    HeldIdentity {
        key: IdentityKey::new(tag),
        card_name: Some(format!("Ann {tag}")),
        card_saved: true,
        alias: String::new(),
        state: IdentityState::Ready,
        is_first: first,
        is_default: first,
        unread: 0,
        not_sent: false,
        key_problem: None,
    }
}

/// A model of one identity, its channels told: none joined.
fn one() -> UiModel {
    let mut model = UiModel::new();
    model.channels_listed(Vec::new(), Vec::new());
    model
}

/// A model of identity `front` among `a` (the first) and `b`, its
/// channels told: none joined.
fn two(front: &str) -> UiModel {
    let mut model = UiModel::new();
    let ids = model.identities_mut();
    ids.held_changed(vec![held("a", true), held("b", false)])
        .expect("held");
    ids.start(Some(IdentityKey::new(front)));
    model.channels_listed(Vec::new(), Vec::new());
    model
}

fn elapse(ms: u64) {
    i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(ms));
    slint::platform::update_timers_and_animations();
}

/// Time for a focus request's retries to land.
fn settle() {
    for _ in 0..12 {
        elapse(35);
    }
}

/// Every press since the last turn applied as a root would, then a
/// render: the channel inputs the view handed over, and the acts the model
/// returned for them, which this root does not carry out.
fn turn(view: &mut View, model: &mut UiModel) -> (Vec<ChannelsInput>, Vec<ChannelAct>) {
    let (mut inputs, mut acts) = (Vec::new(), Vec::new());
    for _ in 0..16 {
        let events = view.take_events(model);
        if events.is_empty() {
            break;
        }
        for event in events {
            match event {
                ViewEvent::Channels(input) => {
                    acts.extend(model.channels_input(input.clone()));
                    inputs.push(input);
                }
                ViewEvent::SnackbarClosed(id) => model.snackbar_closed(id),
                _ => {}
            }
        }
        view.render(model);
    }
    view.render(model);
    settle();
    (inputs, acts)
}

fn press_key(view: &View, key: Key) {
    let text: slint::SharedString = key.into();
    let window = view.window().window();
    window.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    window.dispatch_event(WindowEvent::KeyReleased { text });
}

/// Type `typed` into the focused field, a key at a time.
fn type_text(view: &View, typed: &str) {
    for c in typed.chars() {
        let text: slint::SharedString = c.to_string().into();
        let window = view.window().window();
        window.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
        window.dispatch_event(WindowEvent::KeyReleased { text });
    }
}

fn focus_id(view: &View) -> String {
    view.window().get_focus_id().to_string()
}

fn labelled(view: &View, label: &str) -> Vec<ElementHandle> {
    ElementHandle::find_by_accessible_label(view.window(), label).collect()
}

fn one_labelled(view: &View, label: &str) -> ElementHandle {
    let found = labelled(view, label);
    assert_eq!(found.len(), 1, "one element labelled {label:?}");
    found.into_iter().next().unwrap()
}

/// The Chats menu opened by its button, as a press does, its first item
/// focused once it is in the window.
fn open_chats_menu(view: &View) {
    one_labelled(view, en(UiText::AppOptions)).invoke_accessible_default_action();
    settle();
}

/// The Join page opened from the Chats menu and drawn.
fn open_join(view: &mut View, model: &mut UiModel) {
    view.render(model);
    open_chats_menu(view);
    one_labelled(view, en(UiText::JoinChannelTitle)).invoke_accessible_default_action();
    turn(view, model);
    assert!(view.window().get_join_page().open, "the page is open");
}

/// `typed` typed into the page's field and Join pressed by Enter.
fn type_and_enter(view: &mut View, model: &mut UiModel, typed: &str) -> Vec<ChannelAct> {
    assert_eq!(
        focus_id(view),
        "join-field",
        "the premise: the field focused"
    );
    type_text(view, typed);
    press_key(view, Key::Return);
    turn(view, model).1
}

/// Design §4 and acceptance 1: Join a channel is the Chats menu's first
/// item, above Trust, with one identity held and with two, and takes the
/// menu's first focus. Mutation: Trust left first -- focus opens on
/// `app-trust`.
#[test]
fn join_a_channel_is_the_first_item_of_the_chats_menu_with_one_identity_and_with_two() {
    for mut model in [one(), two("a")] {
        let mut view = view();
        view.render(&model);
        open_chats_menu(&view);
        let join = one_labelled(&view, en(UiText::JoinChannelTitle));
        let trust = one_labelled(&view, en(UiText::TrustHeading));
        assert!(
            join.absolute_position().y < trust.absolute_position().y,
            "Join above Trust"
        );
        assert_eq!(focus_id(&view), "app-join", "the first item focused");
        join.invoke_accessible_default_action();
        let (inputs, _) = turn(&mut view, &mut model);
        assert_eq!(inputs, [ChannelsInput::OpenJoin]);
        assert!(view.window().get_join_page().open);
        assert_eq!(focus_id(&view), "join-field", "F1: the field");
    }
}

/// Design §5: a dialog on a wide window, the whole window on a narrow one;
/// a scrim behind the dialog only. Mutation: the page drawn at the
/// dialog's width on a narrow window -- its title starts inside the
/// window, not at its edge.
#[test]
fn the_join_page_is_a_dialog_when_wide_and_a_page_when_narrow() {
    for (width, dialog) in [(1000.0, true), (360.0, false)] {
        let mut view = view_sized(width, 800.0);
        let mut model = one();
        open_join(&mut view, &mut model);
        let field = one_labelled(&view, en(UiText::ChannelIdField));
        let (left, right) = (
            field.absolute_position().x,
            field.absolute_position().x + field.size().width,
        );
        if dialog {
            // A dialog at most 560 wide, centred: room either side.
            assert!(right - left <= 560.0, "{left}..{right}");
            assert!(left > 200.0 && right < width - 200.0, "{left}..{right}");
        } else {
            // The page's own margins only.
            assert!(left < 48.0 && right > width - 48.0, "{left}..{right}");
        }
        let title = one_labelled(&view, en(UiText::JoinChannelTitle));
        assert!(title.absolute_position().x >= left - 64.0);
    }
}

/// Design §5: Enter in the field presses Join, carried out with what was
/// typed, trimmed of its spaces and one leading `#` (§5.1, acceptance 2).
/// Mutation: the field's `accepted` left unwired -- no Join is handed
/// over.
#[test]
fn enter_in_the_field_presses_join() {
    let mut view = view();
    let mut model = one();
    open_join(&mut view, &mut model);
    let acts = type_and_enter(&mut view, &mut model, " #test.one ");
    assert_eq!(acts, [ChannelAct::Join(ch("test.one"))]);
}

/// Design §5 and §5.2: Escape closes the page with nothing changed, focus
/// back on the Chats menu's button (F11); while its Join runs, Escape and
/// the back arrow do nothing and the page stays as it was. Mutation: the
/// page's Escape not handed over -- the page stays open after it.
#[test]
fn escape_does_nothing_while_a_join_runs() {
    let mut view = view();
    let mut model = one();
    open_join(&mut view, &mut model);
    press_key(&view, Key::Escape);
    turn(&mut view, &mut model);
    assert!(!view.window().get_join_page().open, "closed by Escape");
    assert_eq!(focus_id(&view), "app-options", "F11");

    open_join(&mut view, &mut model);
    let acts = type_and_enter(&mut view, &mut model, "news");
    assert_eq!(acts, [ChannelAct::Join(ch("news"))]);
    assert!(
        view.window().get_join_page().running,
        "the premise: it runs"
    );
    for _ in 0..2 {
        press_key(&view, Key::Escape);
        turn(&mut view, &mut model);
        assert!(view.window().get_join_page().open, "Escape changed nothing");
    }
    one_labelled(&view, en(UiText::JoinClose)).invoke_accessible_default_action();
    turn(&mut view, &mut model);
    assert!(view.window().get_join_page().open, "the back arrow neither");
    assert!(view.window().get_join_page().read_only, "the field held");
}

/// Design §5.1 step 3 and acceptance 3: a refusal shows as three texts --
/// the lead, the id as typed in the code font as an isolated left-to-right
/// run, the reason -- read as one sentence, and focus goes to the field
/// (F2), the reason announced. Mutation: the id handed over without its
/// isolates.
#[test]
fn the_refusal_is_three_texts_with_the_id_in_the_code_font_as_a_left_to_right_run() {
    let mut view = view();
    let mut model = one();
    open_join(&mut view, &mut model);
    let acts = type_and_enter(&mut view, &mut model, "Test One");
    assert!(acts.is_empty(), "nothing sent");
    let page = view.window().get_join_page();
    assert_eq!(page.lead.as_str(), en(UiText::JoinRefusedLead));
    assert_eq!(page.id.as_str(), "\u{2066}Test One\u{2069}");
    let reason = "A space at position 5 is not allowed in a channel ID.";
    assert_eq!(page.reason.as_str(), reason);
    let sentence = format!("{} Test One {reason}", en(UiText::JoinRefusedLead));
    assert_eq!(page.refusal.as_str(), sentence);
    one_labelled(&view, &sentence);
    assert_eq!(focus_id(&view), "join-field", "F2");
    assert_eq!(view.window().get_join_field().as_str(), "Test One", "kept");

    // An empty field is one line alone, with no lead and no id.
    view.window().set_join_field("".into());
    view.window().invoke_join_edited("".into());
    view.window().invoke_join_pressed();
    turn(&mut view, &mut model);
    let page = view.window().get_join_page();
    assert_eq!(page.needed.as_str(), en(UiText::ChannelIdNeeded));
    assert!(page.lead.is_empty() && page.id.is_empty() && page.refusal.is_empty());
}

/// Design §10's Tab order on the Join page: the back arrow, the title,
/// `JoinAs`, the field, the helper, the refusal, Join -- and round inside
/// the page, Shift+Tab from the back arrow to Join. Every stop a ring
/// whole inside its scroll. Mutation: the page's Tab round left out --
/// Tab from Join leaves the page.
#[test]
fn the_join_pages_tab_order_is_the_designs() {
    let mut view = view();
    let mut model = two("b");
    open_join(&mut view, &mut model);
    type_and_enter(&mut view, &mut model, ".x");
    assert!(
        !view.window().get_join_page().refusal.is_empty(),
        "the premise: a refusal shows"
    );
    let window = view.window();
    window.set_focus_target("join-back".into());
    window.set_focus_seq(window.get_focus_seq() + 1);
    settle();
    assert_eq!(focus_id(&view), "join-back");
    let mut stops = vec![focus_id(&view)];
    for _ in 0..7 {
        press_key(&view, Key::Tab);
        settle();
        if let Some(cut) = common::ring_cut(view.window()) {
            assert!(cut.is_empty(), "{cut:?}");
        }
        stops.push(focus_id(&view));
    }
    assert_eq!(
        stops,
        [
            "join-back",
            "join-title",
            "join-as",
            "join-field",
            "join-help",
            "join-refusal",
            "join-action",
            "join-back",
        ]
    );
    press_key(&view, Key::Backtab);
    settle();
    assert_eq!(focus_id(&view), "join-action");
}

/// Design §5.2 and F3: while its Join runs, Join is read as `Joining`
/// with the channel, inert with its progress, and keeps focus; done, the
/// page closes and the conversation opens, `ConfirmJoined` shows in it
/// and is said, focus on the composer (F4). Mutation: the running name
/// not handed to the button -- it is still read "Join".
#[test]
fn join_reads_as_joining_while_it_runs() {
    let mut view = view();
    let mut model = one();
    open_join(&mut view, &mut model);
    one_labelled(&view, en(UiText::ChannelIdField));
    type_text(&view, "news");
    let window = view.window();
    window.set_focus_target("join-action".into());
    window.set_focus_seq(window.get_focus_seq() + 1);
    settle();
    press_key(&view, Key::Return);
    let (_, acts) = turn(&mut view, &mut model);
    assert_eq!(acts, [ChannelAct::Join(ch("news"))]);
    let joining = format!("Joining {}", drawn_channel(&ch("news")));
    let button = one_labelled(&view, &joining);
    assert!(view.window().get_join_page().running);
    assert!(
        labelled(&view, en(UiText::JoinAction)).is_empty(),
        "no Join"
    );
    assert_eq!(focus_id(&view), "join-action", "F3: focus stays");
    button.invoke_accessible_default_action();
    let (_, acts) = turn(&mut view, &mut model);
    assert!(acts.is_empty(), "a second press does nothing");

    model.join_ended(&ch("news"), JoinOutcome::Joined { at: 5 });
    turn(&mut view, &mut model);
    turn(&mut view, &mut model);
    assert!(!view.window().get_join_page().open, "closed");
    assert!(view.window().get_chan_snack_shown(), "the snackbar shows");
    let confirm = format!("Joined {}", drawn_channel(&ch("news")));
    assert_eq!(view.window().get_chan_snack_text().as_str(), confirm);
    assert!(
        view.window().get_chan_snack_action().is_empty(),
        "no action"
    );
    assert_eq!(focus_id(&view), "composer", "F4");
    // The snackbar times out as an Undo snackbar does, and the model is
    // told.
    elapse(10_000);
    turn(&mut view, &mut model);
    assert!(model.channel_snackbar().is_none());
    assert!(!view.window().get_chan_snack_shown());
    let key = ConversationKey::Channel(ch("news"));
    assert!(
        model.conversations().iter().any(|s| s.key == key),
        "the channel listed"
    );
}

/// The queue's rule for the field: an edit replaces a queued edit only
/// while no channel input follows it, so a Join reads what was typed
/// before it, and what is typed after waits behind it. A render never
/// writes over typing the model has not had. Mutation: an edit folded
/// into one queued before the Join -- the Join reads "abc".
#[test]
fn a_join_reads_what_was_typed_before_it() {
    let mut view = view();
    let mut model = one();
    open_join(&mut view, &mut model);
    type_text(&view, "ab");
    view.window().invoke_join_pressed();
    type_text(&view, "c");
    view.render(&model);
    assert_eq!(
        view.window().get_join_field().as_str(),
        "abc",
        "the render left the typing alone"
    );
    let (inputs, acts) = turn(&mut view, &mut model);
    assert_eq!(
        inputs,
        [
            ChannelsInput::Field("ab".to_owned()),
            ChannelsInput::Join,
            ChannelsInput::Field("abc".to_owned()),
        ]
    );
    assert_eq!(acts, [ChannelAct::Join(ch("ab"))]);
}

/// Design §6.1, F5 and acceptance 6: the identity losing its session
/// while the page is open puts the state's line in `JoinAs`'s place and
/// disables Join -- still a stop, read as disabled, and a press of it
/// hands nothing over -- while the field stays editable; Join had focus,
/// so focus goes to the field. Mutations: the button's own guard dropped
/// -- the press is handed over as a Join; F5 left out -- focus stays on
/// the disabled Join.
#[test]
fn with_no_session_join_is_disabled_and_a_press_hands_nothing_over() {
    let mut view = view();
    let mut model = UiModel::new();
    let ids = model.identities_mut();
    ids.held_changed(vec![held("a", true)]).expect("held");
    ids.start(Some(IdentityKey::new("a")));
    model.channels_listed(Vec::new(), Vec::new());
    open_join(&mut view, &mut model);
    assert!(view.window().get_join_page().join_enabled, "the premise");
    let window = view.window();
    window.set_focus_target("join-action".into());
    window.set_focus_seq(window.get_focus_seq() + 1);
    settle();
    assert_eq!(focus_id(&view), "join-action");
    let mut a = held("a", true);
    a.state = IdentityState::Starting {
        after_try_again: false,
    };
    model.identities_mut().held_changed(vec![a]).expect("held");
    turn(&mut view, &mut model);
    assert_eq!(focus_id(&view), "join-field", "F5");
    let page = view.window().get_join_page();
    assert!(!page.join_enabled, "disabled");
    assert!(!page.as_line.is_empty(), "the state's line in its place");
    assert!(!page.read_only, "the field editable");
    let join = one_labelled(&view, en(UiText::JoinAction));
    assert!(
        !join.accessible_enabled().unwrap_or(true),
        "read as disabled"
    );
    join.invoke_accessible_default_action();
    let (inputs, _) = turn(&mut view, &mut model);
    assert!(inputs.is_empty(), "nothing handed over: {inputs:?}");
}

/// A channel's snackbar is never left up while its conversation is not on
/// screen: leaving the conversation for the list closes it, and the model
/// is told. Mutation: the take's check left out -- the snackbar stays the
/// model's.
#[test]
fn the_channel_snackbar_closes_when_its_conversation_is_left() {
    let mut view = view_sized(360.0, 800.0);
    let mut model = one();
    open_join(&mut view, &mut model);
    type_and_enter(&mut view, &mut model, "news");
    model.join_ended(&ch("news"), JoinOutcome::Joined { at: 5 });
    turn(&mut view, &mut model);
    turn(&mut view, &mut model);
    assert!(
        view.window().get_chan_snack_shown(),
        "the premise: it shows"
    );
    view.show_chats();
    turn(&mut view, &mut model);
    assert!(model.channel_snackbar().is_none(), "closed in the model");
    assert!(!view.window().get_chan_snack_shown());
}

/// A channel post, unread, as the drain hands one over.
fn post(model: &mut UiModel, row: i64, channel: &str) {
    model.received(Received {
        row: RowId::from_stored(row),
        origin: Origin::Channel {
            channel: ch(channel),
            publisher: ProfileIdentity::generate()
                .transport_identity()
                .expect("peer id"),
        },
        envelope: HumanChatV2 {
            v: 2,
            kind: MessageKind::Text,
            app_message_id: format!("{:032x}", row + 1_000),
            text: format!("post {row}"),
            reply_to: None,
            sent_at_ms: None,
            from_endpoint: None,
        },
        received_at: u64::try_from(row).expect("positive") + 10,
    });
}

/// The Chats row of `channel` as drawn: its preview, its tag and its
/// description.
fn row_of(view: &View, channel: &str) -> (String, String, String) {
    let rows = view.window().get_conversations();
    let title = format!("#{channel}");
    let Some(row) = (0..rows.row_count())
        .filter_map(|i| rows.row_data(i))
        .find(|r| r.title.as_str().contains(&title) && !r.leaving)
    else {
        panic!("a row of {title}");
    };
    (
        row.preview.to_string(),
        row.tag.to_string(),
        row.description.to_string(),
    )
}

/// The conversation of `channel` opened, as a pick from the list.
fn open(view: &mut View, model: &mut UiModel, channel: &str) {
    view.select(ConversationKey::Channel(ch(channel)));
    turn(view, model);
}

/// `channel` left, as the root tells a Leave done.
fn left(model: &mut UiModel, channel: &str) {
    model.channels_input(ChannelsInput::OpenLeave(ch(channel)));
    model.leave_counted(&ch(channel), Some(LeaveCounts::default()));
    model.channels_input(ChannelsInput::ConfirmLeave);
    model.leave_ended(
        &ch(channel),
        &LeaveEnding::Done {
            cancelled: Vec::new(),
        },
    );
}

/// Design §7.3 and §6.4: a left channel's Chats row ends its second line
/// with `ChannelLeftTag`, in words drawn after the preview and said in its
/// description; a channel never held ends it with `ChannelNotHeldTag`.
/// Mutation: the tag drawn and not said -- the description lacks it.
#[test]
fn a_left_row_ends_with_its_tag_in_words() {
    let mut view = view();
    let mut model = UiModel::new();
    model.channels_listed(vec![(ch("gone"), 1)], Vec::new());
    post(&mut model, 1, "gone");
    post(&mut model, 2, "never");
    left(&mut model, "gone");
    turn(&mut view, &mut model);
    for (channel, tag) in [
        ("gone", UiText::ChannelLeftTag),
        ("never", UiText::ChannelNotHeldTag),
    ] {
        let (preview, drawn, description) = row_of(&view, channel);
        assert_eq!(drawn, en(tag), "{channel}");
        assert!(
            description.contains(&format!("{preview} {}", en(tag))),
            "{channel}: said after the preview: {description:?}"
        );
        assert!(preview.contains("post"), "{channel}: the preview kept");
    }
}

/// Design §5.3: a joined channel with no post is listed, its second line
/// `ChannelNoPostsYet`, and its open conversation's empty state reads the
/// same, the composer under it; a post takes both away. Mutation: the
/// empty state left out -- the conversation shows nothing.
#[test]
fn an_empty_channel_reads_no_posts_yet_on_its_row_and_in_its_conversation() {
    let mut view = view();
    let mut model = UiModel::new();
    model.channels_listed(vec![(ch("news"), 5)], Vec::new());
    turn(&mut view, &mut model);
    let (preview, tag, description) = row_of(&view, "news");
    assert_eq!(preview, en(UiText::ChannelNoPostsYet));
    assert!(tag.is_empty());
    // No time, so no slot for one: never "Channel, No posts yet, ".
    assert_eq!(
        description,
        fill(
            en(UiText::ConversationDescriptionNoTime),
            &[
                ("kind", en(UiText::ChannelConversation)),
                ("preview", en(UiText::ChannelNoPostsYet)),
            ],
        )
    );
    assert!(!description.trim_end().ends_with(','), "{description:?}");
    assert!(
        labelled(&view, en(UiText::ChannelNoPostsYet)).is_empty(),
        "no empty state before it is open"
    );
    open(&mut view, &mut model, "news");
    one_labelled(&view, en(UiText::ChannelNoPostsYet));
    assert!(view.window().get_composer_enabled(), "the composer stays");
    post(&mut model, 1, "news");
    turn(&mut view, &mut model);
    assert!(labelled(&view, en(UiText::ChannelNoPostsYet)).is_empty());
    assert_eq!(row_of(&view, "news").0, "post 1");
}

/// Look spec acceptance 19 (a), the second row: a channel whose stored
/// join the session refused, with no post, is described by
/// `ConversationDescriptionNoTime` with `ChannelNotJoinedNow` in the
/// preview's place, and nothing after it: "Channel, Not joined now".
/// Mutation: the no-time branch taken out -- the description ends ", ".
#[test]
fn a_refused_channel_with_no_post_reads_not_joined_now_and_no_time() {
    let mut view = view();
    let mut model = UiModel::new();
    model.channels_listed(vec![(ch("x"), 1)], Vec::new());
    model.channels_refused(vec![ch("x")]);
    turn(&mut view, &mut model);
    let (preview, tag, description) = row_of(&view, "x");
    assert_eq!(preview, en(UiText::ChannelNotJoinedNow));
    assert!(tag.is_empty());
    assert_eq!(
        description,
        fill(
            en(UiText::ConversationDescriptionNoTime),
            &[
                ("kind", en(UiText::ChannelConversation)),
                ("preview", en(UiText::ChannelNotJoinedNow)),
            ],
        )
    );
    assert_eq!(description, "Channel, Not joined now");
}

/// Design §8, F8 and F9: a stored join the session refused reads
/// `ChannelNotJoinedNow` on its row; its conversation shows
/// `ChannelNotJoinedLine`, its reason filled, and Try again in the
/// composer's place. Try again asks the session again, read as `Joining`
/// while it runs; refused again, the line stays and focus stays on the
/// button, the reason said again; done, the composer comes back with
/// `ConfirmJoined`, focus on the field. A left channel's line offers Join
/// again, and a refused Join again shows "Not joined:" and
/// `JoinAgainFailed` in the line's place (acceptance 8). Mutation: the
/// line's reason not filled -- the line reads "{reason}".
#[test]
fn the_not_joined_line_and_try_again_stand_in_the_composers_place() {
    let mut view = view();
    let mut model = UiModel::new();
    model.channels_listed(vec![(ch("x"), 1), (ch("gone"), 2)], Vec::new());
    model.channels_refused(vec![ch("x")]);
    post(&mut model, 1, "gone");
    left(&mut model, "gone");
    turn(&mut view, &mut model);
    assert_eq!(row_of(&view, "x").0, en(UiText::ChannelNotJoinedNow));

    open(&mut view, &mut model, "x");
    assert!(!view.window().get_composer_enabled(), "no composer");
    let reason = en(UiText::ChannelNotJoinedReason);
    let said = en(UiText::ChannelNotJoinedLine).replace("{reason}", reason);
    assert_eq!(view.window().get_chan_line().said.as_str(), said);
    one_labelled(&view, &said);
    one_labelled(&view, en(UiText::TryAgain)).invoke_accessible_default_action();
    let (_, acts) = turn(&mut view, &mut model);
    assert_eq!(acts, [ChannelAct::JoinAgain(ch("x"))]);
    let joining = format!("Joining {}", drawn_channel(&ch("x")));
    one_labelled(&view, &joining);
    model.join_ended(&ch("x"), JoinOutcome::Refused);
    turn(&mut view, &mut model);
    assert_eq!(view.window().get_chan_line().said.as_str(), said, "stays");
    assert_eq!(focus_id(&view), "channel-line-button", "F9");
    one_labelled(&view, en(UiText::TryAgain)).invoke_accessible_default_action();
    turn(&mut view, &mut model);
    model.join_ended(&ch("x"), JoinOutcome::Joined { at: 9 });
    turn(&mut view, &mut model);
    turn(&mut view, &mut model);
    assert!(!view.window().get_chan_line().shown, "the line gone");
    assert!(view.window().get_composer_enabled(), "the composer back");
    assert!(view.window().get_chan_snack_shown(), "ConfirmJoined");
    assert_eq!(focus_id(&view), "composer", "F8");

    open(&mut view, &mut model, "gone");
    let line = view.window().get_chan_line();
    assert_eq!(line.said.as_str(), en(UiText::ChannelLeftLine));
    assert_eq!(line.button.as_str(), en(UiText::JoinAgain));
    one_labelled(&view, en(UiText::JoinAgain)).invoke_accessible_default_action();
    let (_, acts) = turn(&mut view, &mut model);
    assert_eq!(acts, [ChannelAct::Join(ch("gone"))]);
    model.join_ended(&ch("gone"), JoinOutcome::Failed);
    turn(&mut view, &mut model);
    let line = view.window().get_chan_line();
    assert_eq!(line.lead.as_str(), en(UiText::JoinRefusedLead));
    assert_eq!(line.text.as_str(), en(UiText::JoinAgainFailed));
    assert_eq!(focus_id(&view), "channel-line-button", "F9");
}

/// Design §7.1 and acceptance 10: a configuration's channel's Details say
/// it is joined by this device's settings and cannot be left here --
/// `ChannelFromSettings` with one identity held, `ChannelFromSettingsAs`
/// naming the first identity with two -- and a stored join's say nothing
/// of it. Mutation: the line not handed to Details -- nothing is drawn.
#[test]
fn details_say_a_settings_channel_cannot_be_left_here() {
    for (mut model, words) in [
        (one(), en(UiText::ChannelFromSettings).to_owned()),
        (
            two("a"),
            en(UiText::ChannelFromSettingsAs)
                .replace("{identity}", &interweave_human_ui_model::isolated("Ann a")),
        ),
    ] {
        model.channels_listed(vec![(ch("mine"), 1)], vec![ch("room")]);
        let mut view = view();
        open(&mut view, &mut model, "room");
        view.window().invoke_open_overflow_menu();
        settle();
        one_labelled(&view, en(UiText::Details)).invoke_accessible_default_action();
        settle();
        assert_eq!(view.window().get_details_channel().as_str(), words);
        one_labelled(&view, &words);
        open(&mut view, &mut model, "mine");
        assert!(view.window().get_details_channel().is_empty());
    }
}

/// The open conversation's overflow menu, opened as its button does.
fn open_overflow(view: &View) {
    view.window().invoke_open_overflow_menu();
    settle();
}

/// Leave channel chosen in `channel`'s open conversation and its counts
/// told: the dialog drawn.
fn open_leave(view: &mut View, model: &mut UiModel, channel: &str, counts: LeaveCounts) {
    open_overflow(view);
    one_labelled(view, en(UiText::LeaveChannel)).invoke_accessible_default_action();
    let (_, acts) = turn(view, model);
    assert_eq!(acts, [ChannelAct::CountLeave(ch(channel))]);
    assert!(
        !view.window().get_leave_dialog().open,
        "no dialog before its counts"
    );
    model.leave_counted(&ch(channel), Some(counts));
    turn(view, model);
    assert!(view.window().get_leave_dialog().open, "the dialog drawn");
}

/// Design §7.1 and acceptance 10: Leave channel is the overflow's last
/// item, after Details, for a channel a stored join stands for; absent --
/// not disabled -- for the configuration's channel of the first identity
/// and for a channel never held. Mutation: Leave offered for every
/// channel -- the configuration's offers it.
#[test]
fn leave_channel_is_the_last_overflow_item_and_absent_for_a_settings_channel() {
    let mut view = view();
    let mut model = one();
    model.channels_listed(vec![(ch("mine"), 1)], vec![ch("room")]);
    post(&mut model, 1, "never");
    open(&mut view, &mut model, "mine");
    open_overflow(&view);
    let details = one_labelled(&view, en(UiText::Details));
    let leave = one_labelled(&view, en(UiText::LeaveChannel));
    assert!(
        leave.absolute_position().y > details.absolute_position().y,
        "after Details"
    );
    for channel in ["room", "never"] {
        press_key(&view, Key::Escape);
        settle();
        open(&mut view, &mut model, channel);
        open_overflow(&view);
        one_labelled(&view, en(UiText::Details));
        assert!(
            labelled(&view, en(UiText::LeaveChannel)).is_empty(),
            "{channel}: absent"
        );
    }
}

/// Design §7.2, F6 and §10's Tab order: the dialog opens once its counts
/// are read, focus on Cancel; it reads the title, then the body in the
/// design's order -- `LeaveBodyAs`, the unread and kept posts that stay,
/// the pending post it cancels, `LeaveOthers` -- then Cancel and Leave,
/// Leave filled in the error role (`leave_drawn.rs` draws it), and Tab
/// walks them in that order and goes round inside it. Escape cancels:
/// the dialog closes, focus on the overflow button. Mutation: Tab from
/// Leave let out of the dialog.
#[test]
fn the_leave_dialog_focuses_cancel_and_draws_leave_in_the_error_role() {
    let mut view = view();
    let mut model = two("b");
    model.channels_listed(vec![(ch("x"), 1)], Vec::new());
    open(&mut view, &mut model, "x");
    let counts = LeaveCounts {
        unread: 1,
        kept: 2,
        pending: 1,
        may_have_reached: 0,
    };
    open_leave(&mut view, &mut model, "x", counts);
    assert_eq!(focus_id(&view), "leave-cancel", "F6");
    let name = interweave_human_ui_model::isolated("Ann b");
    let title = format!("Leave {}?", drawn_channel(&ch("x")));
    let lines = [
        en(UiText::LeaveBodyAs).replace("{identity}", &name),
        en(UiText::LeaveKeepsUnreadOne).to_owned(),
        en(UiText::LeaveKeepsKeptOther).replace("{n}", "2"),
        en(UiText::LeavePendingOne).to_owned(),
        en(UiText::LeaveOthers).to_owned(),
    ];
    let tops: Vec<f32> = std::iter::once(title.as_str())
        .chain(lines.iter().map(String::as_str))
        .map(|line| one_labelled(&view, line).absolute_position().y)
        .collect();
    assert!(tops.windows(2).all(|w| w[0] < w[1]), "in order: {tops:?}");
    one_labelled(&view, en(UiText::LeaveAction));
    let mut stops = Vec::new();
    for _ in 0..9 {
        press_key(&view, Key::Tab);
        settle();
        let cut = common::ring_cut(view.window()).expect("a ring at each stop");
        assert!(cut.is_empty(), "{cut:?}");
        stops.push(focus_id(&view));
    }
    let mut want = vec!["leave-confirm".to_owned(), "leave-title".to_owned()];
    want.extend((0..5).map(|i| format!("leave-line:{i}")));
    want.extend(["leave-cancel".to_owned(), "leave-confirm".to_owned()]);
    assert_eq!(stops, want);
    press_key(&view, Key::Escape);
    let (inputs, _) = turn(&mut view, &mut model);
    assert_eq!(inputs, [ChannelsInput::CancelLeave]);
    assert!(!view.window().get_leave_dialog().open, "closed");
    assert_eq!(focus_id(&view), "more-options", "F6: the overflow button");
}

/// Design §7.2 and F12: while Leave runs the dialog stays as it was, Leave
/// read as `Leaving` and keeping focus, Cancel disabled and out of the Tab
/// order, Escape and Back changing nothing. Mutation: Cancel left in the
/// Tab order -- Tab reaches it.
#[test]
fn while_leave_runs_tab_does_not_reach_cancel() {
    let mut view = view();
    let mut model = one();
    model.channels_listed(vec![(ch("x"), 1)], Vec::new());
    open(&mut view, &mut model, "x");
    open_leave(&mut view, &mut model, "x", LeaveCounts::default());
    press_key(&view, Key::Tab);
    settle();
    assert_eq!(focus_id(&view), "leave-confirm");
    press_key(&view, Key::Return);
    let (_, acts) = turn(&mut view, &mut model);
    assert_eq!(
        acts,
        [ChannelAct::Leave {
            channel: ch("x"),
            told: LeaveTold::default()
        }]
    );
    let leaving = format!("Leaving {}", drawn_channel(&ch("x")));
    one_labelled(&view, &leaving);
    assert_eq!(focus_id(&view), "leave-confirm", "F12: focus stays");
    let cancel = one_labelled(&view, en(UiText::Cancel));
    assert!(!cancel.accessible_enabled().unwrap_or(true), "disabled");
    for _ in 0..6 {
        press_key(&view, Key::Tab);
        settle();
        assert_ne!(focus_id(&view), "leave-cancel");
    }
    press_key(&view, Key::Escape);
    assert!(view.window().invoke_handle_back(), "Back taken");
    turn(&mut view, &mut model);
    assert!(view.window().get_leave_dialog().open, "still open");
}

/// Design §7.3, F13, F10 and F7: a Leave the store refused closes the
/// dialog and shows `LeaveFailed` with Try again, focus on the overflow
/// button; Try again leaves with no second dialog, carrying the counts
/// told; done, `ConfirmLeft` shows and focus goes to Join again at the end
/// of `ChannelLeftLine`. Mutation: the snackbar's action not handed over
/// -- Try again does nothing.
#[test]
fn leave_failed_offers_try_again_on_its_snackbar() {
    let mut view = view();
    let mut model = one();
    model.channels_listed(vec![(ch("x"), 1)], Vec::new());
    open(&mut view, &mut model, "x");
    let counts = LeaveCounts {
        pending: 2,
        ..LeaveCounts::default()
    };
    open_leave(&mut view, &mut model, "x", counts);
    one_labelled(&view, en(UiText::LeaveAction)).invoke_accessible_default_action();
    turn(&mut view, &mut model);
    model.leave_ended(&ch("x"), &LeaveEnding::Failed);
    turn(&mut view, &mut model);
    assert!(!view.window().get_leave_dialog().open, "closed");
    let failed = format!(
        "Could not leave {}. Nothing was changed.",
        drawn_channel(&ch("x"))
    );
    assert!(view.window().get_chan_snack_shown());
    assert_eq!(view.window().get_chan_snack_text().as_str(), failed);
    assert_eq!(focus_id(&view), "more-options", "F13");
    assert!(view.window().get_composer_enabled(), "nothing changed");
    one_labelled(&view, en(UiText::TryAgain)).invoke_accessible_default_action();
    let (_, acts) = turn(&mut view, &mut model);
    assert_eq!(
        acts,
        [ChannelAct::Leave {
            channel: ch("x"),
            told: LeaveTold {
                pending: 2,
                may_have_reached: 0
            }
        }]
    );
    assert!(!view.window().get_leave_dialog().open, "no second dialog");
    model.leave_ended(
        &ch("x"),
        &LeaveEnding::Done {
            cancelled: Vec::new(),
        },
    );
    turn(&mut view, &mut model);
    let left = format!("Left {}", drawn_channel(&ch("x")));
    assert_eq!(view.window().get_chan_snack_text().as_str(), left);
    assert_eq!(
        view.window().get_chan_line().said.as_str(),
        en(UiText::ChannelLeftLine)
    );
    assert_eq!(focus_id(&view), "channel-line-button", "F7");
}

type Clock = std::rc::Rc<std::cell::Cell<std::time::Instant>>;

/// Step the view's monotonic clock by `ms`, fire the poll, and turn.
fn advance_ms(view: &mut View, model: &mut UiModel, clock: &Clock, ms: u64) {
    clock.set(clock.get() + Duration::from_millis(ms));
    elapse(150);
    turn(view, model);
}

fn advance(view: &mut View, model: &mut UiModel, clock: &Clock, secs: u64) {
    for _ in 0..secs {
        advance_ms(view, model, clock, 1_000);
    }
}

/// A Leave the store refused: `LeaveFailed` with Try again, focus on the
/// overflow button, the clock's first look taken.
fn leave_failed() -> (View, UiModel, Clock) {
    let clock: Clock = std::rc::Rc::new(std::cell::Cell::new(std::time::Instant::now()));
    let mut view = view();
    let c = std::rc::Rc::clone(&clock);
    view.set_monotonic(move || c.get());
    let mut model = one();
    model.channels_listed(vec![(ch("x"), 1)], Vec::new());
    open(&mut view, &mut model, "x");
    open_leave(&mut view, &mut model, "x", LeaveCounts::default());
    one_labelled(&view, en(UiText::LeaveAction)).invoke_accessible_default_action();
    turn(&mut view, &mut model);
    model.leave_ended(&ch("x"), &LeaveEnding::Failed);
    turn(&mut view, &mut model);
    assert!(view.window().get_chan_snack_shown(), "control: it shows");
    assert_eq!(focus_id(&view), "more-options", "control: F13");
    advance_ms(&mut view, &mut model, &clock, 100);
    (view, model, clock)
}

/// Channel join-leave acceptance 9f: the Leave failed snackbar waits while
/// focus is between the overflow button the failure left it on and Try
/// again, closes 6 s after focus leaves that span with the pointer off,
/// and at two minutes whatever focus and the pointer do. Mutations: the
/// single-shot timer kept; the pointer ignored; the cap dropped; every
/// control in the span.
#[test]
fn the_leave_failed_snackbar_waits_on_the_way_to_try_again() {
    let (mut view, mut model, clock) = leave_failed();
    advance(&mut view, &mut model, &clock, 10);
    assert!(model.channel_snackbar().is_some(), "focus on the overflow");
    view.window().set_focus_id("channel-snack-action".into());
    advance(&mut view, &mut model, &clock, 10);
    assert!(model.channel_snackbar().is_some(), "on Try again");
    // The line and the composer are declared after the snackbar: past
    // the span, so focus on one runs the time (design ruling on #915).
    view.window().set_focus_id("composer".into());
    advance(&mut view, &mut model, &clock, 5);
    assert!(model.channel_snackbar().is_some(), "5 s of 6 on composer");
    advance(&mut view, &mut model, &clock, 2);
    assert!(model.channel_snackbar().is_none(), "past the span");

    let (mut view, mut model, clock) = leave_failed();
    view.window().set_focus_id("header-title".into());
    advance(&mut view, &mut model, &clock, 5);
    assert!(model.channel_snackbar().is_some(), "5 s above the overflow");
    advance(&mut view, &mut model, &clock, 2);
    assert!(model.channel_snackbar().is_none(), "6 s after leaving");
    assert!(!view.channel_snack_clock_running(), "its poll stops");

    let (mut view, mut model, clock) = leave_failed();
    view.window().set_focus_id("header-title".into());
    view.window().set_chan_snack_pointer_on(true);
    advance(&mut view, &mut model, &clock, 30);
    assert!(model.channel_snackbar().is_some(), "held by the pointer");
    view.window().set_chan_snack_pointer_on(false);
    advance(&mut view, &mut model, &clock, 5);
    assert!(model.channel_snackbar().is_some());
    advance(&mut view, &mut model, &clock, 2);
    assert!(model.channel_snackbar().is_none(), "6 s after it left");

    let (mut view, mut model, clock) = leave_failed();
    advance(&mut view, &mut model, &clock, 119);
    assert!(
        model.channel_snackbar().is_some(),
        "waiting on the overflow"
    );
    advance(&mut view, &mut model, &clock, 2);
    assert!(model.channel_snackbar().is_none(), "two minutes");
}

/// The channel snackbar has no instance over the reader, so focus in the
/// reader does not hold it: 6 s after focus goes there it closes.
/// Mutation: the channel's clock ranked with the reader's action.
#[test]
fn focus_in_the_reader_does_not_hold_the_leave_failed_snackbar() {
    let (mut view, mut model, clock) = leave_failed();
    view.window().set_reader_open(true);
    advance_ms(&mut view, &mut model, &clock, 100);
    view.window().set_focus_id("reader-back".into());
    advance(&mut view, &mut model, &clock, 5);
    assert!(model.channel_snackbar().is_some(), "5 s of 6 in the reader");
    advance(&mut view, &mut model, &clock, 2);
    assert!(model.channel_snackbar().is_none(), "closed 6 s after");
}

/// A channel snackbar does not outlive a page over its pane: opening Trust
/// closes it, even under a pointer resting on it, so none comes back as a
/// new Slint instance with its pointer report off (`snacks_drawn`'s key
/// leaves the pane's condition out for that). Mutation: the take's
/// on-screen check for the channel snackbar left out.
#[test]
fn a_channel_snackbar_does_not_outlive_a_page_over_its_pane() {
    let (mut view, mut model, clock) = leave_failed();
    let bar = ElementHandle::find_by_element_type_name(view.window(), "Snackbar")
        .next()
        .expect("the channel snackbar is drawn");
    let (at, size) = (bar.absolute_position(), bar.size());
    let position = slint::LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0);
    view.window()
        .window()
        .dispatch_event(WindowEvent::PointerMoved { position });
    view.set_pointer(Some(position));
    view.window().set_focus_id("header-title".into());
    advance_ms(&mut view, &mut model, &clock, 100);
    assert!(view.window().get_chan_snack_pointer_on(), "control: held");

    one_labelled(&view, en(UiText::AppOptions)).invoke_accessible_default_action();
    one_labelled(&view, en(UiText::TrustHeading)).invoke_accessible_default_action();
    advance_ms(&mut view, &mut model, &clock, 100);
    assert!(view.window().get_trust_page(), "control: Trust is open");
    assert!(
        model.channel_snackbar().is_none(),
        "closed in the model, though the pointer rested on it"
    );
    assert!(!view.window().get_chan_snack_shown());
    one_labelled(&view, en(UiText::BackToConversations)).invoke_accessible_default_action();
    advance_ms(&mut view, &mut model, &clock, 100);
    assert!(!view.window().get_trust_page(), "back from Trust");
    assert!(
        !view.window().get_chan_snack_shown(),
        "none comes back with the page gone"
    );
}

/// A channel snackbar with no action (Joined) keeps its fixed time with the
/// view's clock never stepped. Mutation: the clock used for it.
#[test]
fn a_channel_snackbar_without_try_again_closes_at_its_fixed_time() {
    let (mut view, mut model, _) = leave_failed();
    model.leave_ended(
        &ch("x"),
        &LeaveEnding::Done {
            cancelled: Vec::new(),
        },
    );
    turn(&mut view, &mut model);
    assert!(view.window().get_chan_snack_action().is_empty());
    assert!(!view.channel_snack_clock_running());
    elapse(7_000);
    turn(&mut view, &mut model);
    assert!(model.channel_snackbar().is_none(), "closed at its time");
}

/// Whether `said` is in either of the window's two polite live regions.
fn announced(view: &View, said: &str) -> bool {
    let w = view.window();
    [w.get_announcement_a(), w.get_announcement_b()]
        .iter()
        .any(|a| a.as_str().contains(said))
}

/// Design §7.3 and F10, on a wide window and a narrow one: the Try again
/// of a store refusal's `LeaveFailed` leaves with no dialog, focus on the
/// conversation's header title while that Leave runs, `Leaving`
/// announced; refused again, focus goes to the overflow button (F13).
/// Mutation: `HeaderTitle` asking no focus in the view -- focus stays
/// where the snackbar's Try again left it.
#[test]
fn a_try_again_leave_focuses_the_header_title_saying_leaving() {
    for width in [1000.0, 360.0] {
        let mut view = view_sized(width, 800.0);
        let mut model = one();
        model.channels_listed(vec![(ch("x"), 1)], Vec::new());
        open(&mut view, &mut model, "x");
        open_leave(&mut view, &mut model, "x", LeaveCounts::default());
        one_labelled(&view, en(UiText::LeaveAction)).invoke_accessible_default_action();
        turn(&mut view, &mut model);
        model.leave_ended(&ch("x"), &LeaveEnding::Failed);
        turn(&mut view, &mut model);
        assert_eq!(focus_id(&view), "more-options", "{width}: F13");
        one_labelled(&view, en(UiText::TryAgain)).invoke_accessible_default_action();
        let (_, acts) = turn(&mut view, &mut model);
        assert_eq!(
            acts,
            [ChannelAct::Leave {
                channel: ch("x"),
                told: LeaveTold::default()
            }],
            "{width}"
        );
        assert!(!view.window().get_leave_dialog().open, "{width}: no dialog");
        assert_eq!(focus_id(&view), "header-title", "{width}: F10");
        let leaving = format!("Leaving {}", drawn_channel(&ch("x")));
        assert!(announced(&view, &leaving), "{width}: Leaving said");
        model.leave_ended(&ch("x"), &LeaveEnding::Failed);
        turn(&mut view, &mut model);
        assert_eq!(focus_id(&view), "more-options", "{width}: F13 again");
    }
}

/// Design §7.1 and F10's check: while a Leave from a snackbar's Try
/// again runs, the overflow opened shows Details and no Leave channel;
/// once that Leave is refused, the next render offers it again.
/// Mutations: the model offering Leave while it runs -- it is drawn;
/// the view not setting `leave-offered` true while a channel snackbar
/// is up -- it stays absent after the refusal.
#[test]
fn the_overflow_offers_no_leave_while_a_try_again_leave_runs() {
    let mut view = view();
    let mut model = one();
    model.channels_listed(vec![(ch("x"), 1)], Vec::new());
    open(&mut view, &mut model, "x");
    open_leave(&mut view, &mut model, "x", LeaveCounts::default());
    one_labelled(&view, en(UiText::LeaveAction)).invoke_accessible_default_action();
    turn(&mut view, &mut model);
    model.leave_ended(&ch("x"), &LeaveEnding::Failed);
    turn(&mut view, &mut model);
    one_labelled(&view, en(UiText::TryAgain)).invoke_accessible_default_action();
    turn(&mut view, &mut model);
    open_overflow(&view);
    one_labelled(&view, en(UiText::Details));
    assert!(
        labelled(&view, en(UiText::LeaveChannel)).is_empty(),
        "absent while the Leave runs"
    );
    press_key(&view, Key::Escape);
    settle();
    model.leave_ended(&ch("x"), &LeaveEnding::Failed);
    turn(&mut view, &mut model);
    open_overflow(&view);
    one_labelled(&view, en(UiText::LeaveChannel));
}

/// Identities section 11, "Keys": a right-to-left window mirrors where
/// the controls stand and never their Tab order or reading order. The Join
/// page's bar is the arrow then the title in both directions, the arrow
/// standing at the right right to left. Mutation: the arrow declared after
/// the title under `root.rtl` again.
#[test]
fn bar_tab_order_join_page_is_the_same_right_to_left() {
    let walk = |rtl: bool| {
        let mut view = view();
        let mut model = two("b");
        view.window().set_rtl(rtl);
        open_join(&mut view, &mut model);
        settle();
        let page = view.window().get_join_page();
        let x = |label: &str| {
            labelled(&view, label)
                .last()
                .expect("a control")
                .absolute_position()
                .x
        };
        assert_eq!(
            x(page.close.as_str()) > x(page.title.as_str()),
            rtl,
            "placed mirrored"
        );
        common::tab_walk(view.window().window(), || focus_id(&view), settle, 8)
    };
    let (ltr, rtl) = (walk(false), walk(true));
    common::assert_tab_order_unmirrored(
        &ltr,
        &rtl,
        &["join-back", "join-title", "join-as", "join-field"],
    );
}

/// A fresh model -- Android makes one at each change of the service's
/// running state, here with the Join page open -- numbers its channel
/// requests from the process-wide sequence, so Join opened from the app
/// options under it asks the field's focus by a number above the one the
/// model before asked by, and the field takes focus (F1; identities'
/// `a_fresh_models_first_focus_request_is_carried_out`, j378).
/// Mutation: the channels' `next` counting per model from one.
#[test]
fn join_under_a_fresh_model_takes_focus_on_its_field() {
    let mut before = one();
    let mut view = view();
    open_join(&mut view, &mut before);
    assert_eq!(focus_id(&view), "join-field", "control: the first model");
    let asked = before.channel_focus().map(|ask| ask.id);

    let mut model = one();
    view.render(&model);
    view.forget_window_reports();
    turn(&mut view, &mut model);
    assert!(!view.window().get_join_page().open, "control: no page held");
    open_join(&mut view, &mut model);
    assert_eq!(focus_id(&view), "join-field");
    assert!(
        model.channel_focus().map(|ask| ask.id) > asked,
        "the fresh model's request is newer"
    );
}

/// The two announcement slots as they stand. Each announcement swaps
/// them, so a render that said nothing leaves them as they were.
fn slots(view: &View) -> (String, String) {
    (
        view.window().get_announcement_a().to_string(),
        view.window().get_announcement_b().to_string(),
    )
}

/// `name` joined from the Join page, its `Joined` snackbar up.
fn joined(view: &mut View, model: &mut UiModel, name: &str) {
    open_join(view, model);
    type_and_enter(view, model, name);
    model.join_ended(&ch(name), JoinOutcome::Joined { at: 5 });
    turn(view, model);
    turn(view, model);
    assert!(view.window().get_chan_snack_shown(), "control: {name}");
}

/// A kept model shown again after a newer one -- its channel snackbar
/// still held, announced under it already -- is not announced again: its
/// mark is below the newer model's.
/// Mutation: the view's comparison back to `==` (`snack_announced` in
/// `channels.rs`).
#[test]
fn a_kept_models_older_channel_snackbar_is_not_announced_again() {
    let mut view = view();
    let mut kept = one();
    joined(&mut view, &mut kept, "aaa");
    let mut newer = one();
    view.render(&newer);
    joined(&mut view, &mut newer, "bbb");
    let (older, newest) = (kept.channel_snackbar(), newer.channel_snackbar());
    assert!(
        older.as_ref().map(|s| s.id) < newest.as_ref().map(|s| s.id),
        "control: the kept model's snackbar is older"
    );
    let heard = slots(&view);

    view.render(&kept);
    assert_eq!(slots(&view), heard, "the kept snackbar is not said again");
}
