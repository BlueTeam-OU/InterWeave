// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! Replace with a new identity, drawn (design/2026-10-24-identity-key.md
//! §5.1 to §5.4, §8, acceptance 21, 22, 23 and 40's page halves), through
//! Slint's testing backend.
//!
//! Acceptance 44's page half (a Replace or Finish replacing refused
//! before step 1) is served by
//! `a_refusal_draws_its_line_under_the_action_and_focuses_it` (the first
//! run's form and focus), `a_refusal_is_drawn_before_key_replace_unknown`
//! (the kept-record run), `a_refusal_with_no_action_drawn_is_the_last_line`
//! (the held-settle run on a block with no action),
//! `at_a_phones_width_each_refusal_form_is_drawn_whole_and_focused_under_its_action`
//! (both forms at 390 px) and
//! `a_finish_refused_while_another_replacement_runs_steps_back_to_key_replace_unfinished`
//! (the held-settle run on an unfinished replacement). What the press
//! leaves in the store, the key file and the daemon is not proved here.
//!
//! These hand the model its identities and the root's tellings directly
//! and apply the view's identity intents as a root would, app-core's
//! model side apart (apps/human-desktop's `tests/replacing.rs` drives the
//! whole root). What is proved is the view's half: what the key block,
//! the dialogs and the share-again list draw, name, focus and return for
//! a press. NOT proved here: a screen reader's reading, the rendered
//! look, and a run against a daemon (the desktop e2e's).

#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use std::time::Duration;

use i_slint_backend_testing::ElementHandle;
use interweave_human_ui_model::{
    HeldIdentity, IdentityIntent, IdentityKey, IdentityState, IdentityView, KeyProblem, OwnKey,
    ProfileEndpoint, ProfileFacts, ReplaceStanding, RuntimeHost, ShareAgainEntry, TrustLineKind,
    UiModel, UiText, isolated, placeholder_en,
};
use interweave_human_ui_slint::{CardsPage, View, ViewEvent};
use interweave_profile_identity::ProfileIdentity;
use interweave_test_support::endpoint_keys::endpoint_id;
use slint::ComponentHandle as _;
use slint::Model as _;
use slint::platform::{Key, WindowEvent};

mod common;

fn key(tag: &str) -> IdentityKey {
    IdentityKey::new(endpoint_id(tag).as_str())
}

fn en(text: UiText) -> &'static str {
    placeholder_en::text(text)
}

fn name(tag: &str) -> String {
    isolated(&format!("Name {tag}"))
}

/// `a` first and default, then `b` and `c` added; `b`'s key of `problem`.
fn held(problem: Option<&KeyProblem>) -> Vec<HeldIdentity> {
    ["a", "b", "c"]
        .iter()
        .enumerate()
        .map(|(i, tag)| HeldIdentity {
            key: key(tag),
            card_name: Some(format!("Name {tag}")),
            card_saved: true,
            alias: format!("alias-{tag}"),
            state: IdentityState::Ready,
            is_first: i == 0,
            is_default: i == 0,
            unread: 0,
            not_sent: false,
            key_problem: (*tag == "b").then(|| problem.cloned()).flatten(),
        })
        .collect()
}

thread_local! {
    static PLATFORM: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The window size these tests draw at: wide, and tall enough that the
/// page's scroll clips nothing (the testing tree leaves out what a
/// Flickable clips).
const WIDE: (f32, f32) = (1000.0, 2000.0);

/// A phone's width in logical pixels, as `look.rs` and `window.rs` draw
/// it: Android shows the same `AppWindow`. Tall, for the reason [`WIDE`]
/// is.
const PHONE: (f32, f32) = (390.0, 2000.0);

fn view() -> View {
    view_at(WIDE)
}

fn view_at((width, height): (f32, f32)) -> View {
    if !PLATFORM.replace(true) {
        i_slint_backend_testing::init_no_event_loop();
    }
    let view = View::new(RuntimeHost::Embedded).expect("a window");
    view.window()
        .window()
        .set_size(slint::LogicalSize::new(width, height));
    common::phone_or_desktop_text(view.window().window(), width < 600.0);
    view.window().show().expect("shown");
    view
}

fn elapse(ms: u64) {
    i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(ms));
    slint::platform::update_timers_and_animations();
}

/// Time for a page focus request's retries to land.
fn settle() {
    for _ in 0..12 {
        elapse(35);
    }
}

/// Every press since the last turn applied as a root would, then a
/// render; the identity intents taken, and the outcomes of each.
fn turn(view: &mut View, model: &mut UiModel) -> Vec<IdentityIntent> {
    let mut taken = Vec::new();
    for _ in 0..8 {
        let events = view.take_events(model);
        let intents = view.take_identity_intents();
        if events.is_empty() && intents.is_empty() {
            break;
        }
        for event in events {
            if let ViewEvent::SnackbarClosed(id) = event {
                model.snackbar_closed(id);
            }
        }
        for intent in intents {
            model.identities_mut().act(intent.clone(), false);
            taken.push(intent);
        }
    }
    view.render(model);
    settle();
    taken
}

fn press(view: &View, key: Key) {
    let text: slint::SharedString = key.into();
    let window = view.window().window();
    window.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    window.dispatch_event(WindowEvent::KeyReleased { text });
}

fn focus_id(view: &View) -> String {
    view.window().get_focus_id().to_string()
}

fn labelled(view: &View, label: &str) -> Vec<ElementHandle> {
    ElementHandle::find_by_accessible_label(view.window(), label).collect()
}

fn shows(view: &View, label: &str) -> bool {
    !labelled(view, label).is_empty()
}

fn one(view: &View, label: &str) -> ElementHandle {
    let found = labelled(view, label);
    assert_eq!(found.len(), 1, "one element labelled {label:?}");
    found.into_iter().next().unwrap()
}

/// The identity `front` in front with its key `own`, `b`'s key of
/// `problem`, on a root that changes identities, `front`'s page open over
/// Your identities (the page drawn from its own model, as the front's).
fn paged(front: &str, own: OwnKey, problem: Option<&KeyProblem>) -> (View, UiModel) {
    paged_at(front, own, problem, WIDE)
}

/// As [`paged`], in a window of `size`.
fn paged_at(
    front: &str,
    own: OwnKey,
    problem: Option<&KeyProblem>,
    size: (f32, f32),
) -> (View, UiModel) {
    let mut model = UiModel::new();
    let ids = model.identities_mut();
    ids.set_changes(true);
    ids.set_replaces_first(true);
    // The front's own key as its held row says it too.
    let mut list = held(problem);
    if let OwnKey::Unusable(own) = &own {
        for h in &mut list {
            if h.key == key(front) {
                h.key_problem = Some(own.clone());
            }
        }
    }
    ids.held_changed(list).expect("held");
    ids.start(Some(key(front)));
    model.identity_shown(IdentityView {
        endpoint: endpoint_id(front),
        name: format!("Name {front}"),
        given: format!("Name {front}"),
        surname: None,
        has_photo: false,
        photo: None,
        key: own,
        peer: None,
        person_saved: true,
    });
    let mut view = view_at(size);
    turn(&mut view, &mut model);
    let ids = model.identities_mut();
    ids.act(IdentityIntent::OpenIdentities, false);
    ids.act(IdentityIntent::OpenRow(key(front)), false);
    turn(&mut view, &mut model);
    turn(&mut view, &mut model);
    assert_eq!(view.window().get_cards_page(), CardsPage::OwnCard);
    (view, model)
}

/// `b` in front, its key lost.
fn lost_b(problem: KeyProblem) -> (View, UiModel) {
    lost_b_at(problem, WIDE)
}

/// As [`lost_b`], in a window of `size`.
fn lost_b_at(problem: KeyProblem, size: (f32, f32)) -> (View, UiModel) {
    let held = problem.clone();
    paged_at("b", OwnKey::Unusable(problem), Some(&held), size)
}

/// Tab from the page's title until `id`, each stop's ring whole inside
/// the page's scroll (`common::ring_cut`); the stops passed.
fn tab_to(view: &View, id: &str) -> Vec<String> {
    let window = view.window();
    window.set_focus_target("cards-title".into());
    window.set_focus_seq(window.get_focus_seq() + 1);
    settle();
    let mut passed = Vec::new();
    for _ in 0..40 {
        press(view, Key::Tab);
        slint::platform::update_timers_and_animations();
        let on = focus_id(view);
        let cut = common::ring_cut(view.window()).expect("a ring at each stop");
        assert!(cut.is_empty(), "at {on:?}: {cut:#?}");
        passed.push(on.clone());
        if on == id {
            return passed;
        }
    }
    panic!("Tab never reached {id}; passed {passed:?}");
}

/// Replace pressed on `b`, its counts told: the dialog drawn.
fn open_dialog(view: &mut View, model: &mut UiModel, matching: Option<u64>) {
    one(view, en(UiText::KeyReplace)).invoke_accessible_default_action();
    assert_eq!(turn(view, model), [IdentityIntent::ReplaceAction(key("b"))]);
    assert!(!view.window().get_id_replace().open, "not before its count");
    model.identities_mut().remove_count(&key("b"), 0);
    model
        .identities_mut()
        .replace_count(&key("b"), matching, false);
    turn(view, model);
    assert!(view.window().get_id_replace().open, "the dialog drawn");
}

/// §5.1, §8 and acceptance 21: an added identity whose key is missing
/// shows `KeyNoNewKey` and Replace with a new identity after it, which Tab
/// reaches from the block; the first identity's page in the same state
/// does too (ADR-0067 decision 5, A 2026-12-03); "key folder not safe"
/// offers no Replace; "temporarily unusable" offers Try again, then
/// Replace as a text button, and no `KeyNoNewKey`. Mutations: the model's
/// offer refusing the first identity; Replace drawn for "key folder not
/// safe".
#[test]
fn replace_is_offered_on_an_added_identity_and_on_the_first() {
    let (view, _model) = lost_b(KeyProblem::Missing);
    assert!(shows(&view, en(UiText::KeyNoNewKey)));
    let replace = one(&view, en(UiText::KeyReplace));
    let passed = tab_to(&view, "own-key-replace");
    assert!(
        !passed.iter().any(|s| s.contains("new-key")),
        "KeyNoNewKey is no stop: {passed:?}"
    );
    let below = replace.absolute_position().y;
    let line = one(&view, en(UiText::KeyNoNewKey)).absolute_position().y;
    assert!(below > line, "after KeyNoNewKey");

    let (first, first_model) = paged(
        "a",
        OwnKey::Unusable(KeyProblem::Missing),
        Some(&KeyProblem::Missing),
    );
    assert!(
        first_model.identities().replace_block(&key("a")).is_some(),
        "control: the model draws the first identity's block"
    );
    assert!(shows(&first, en(UiText::KeyNoNewKey)));
    assert!(shows(&first, en(UiText::KeyReplace)), "the first: Replace");
    tab_to(&first, "own-key-replace");

    let (unsafe_dir, _) = lost_b(KeyProblem::DirUnsafe {
        folder: "/home/ada/.local/state/interweave/default/endpoint-keys".to_owned(),
    });
    assert!(shows(&unsafe_dir, en(UiText::TryAgain)));
    assert!(!shows(&unsafe_dir, en(UiText::KeyReplace)));

    let (not_now, _) = lost_b(KeyProblem::NotNow);
    assert!(!shows(&not_now, en(UiText::KeyNoNewKey)));
    let try_again = one(&not_now, en(UiText::TryAgain)).absolute_position();
    let replace = one(&not_now, en(UiText::KeyReplace)).absolute_position();
    assert!(replace.x > try_again.x, "after Try again, on its row");
    let passed = tab_to(&not_now, "own-key-replace");
    assert_eq!(
        passed[passed.len() - 2..],
        ["own-key-try".to_owned(), "own-key-replace".to_owned()]
    );
}

/// §5.2, §8 and acceptance 22: the dialog opens on Cancel and Enter
/// cancels, focus back on Replace; Tab walks the title, every line in
/// order, Cancel and Replace and goes round inside it, each ring whole;
/// Escape and Back cancel too. Mutation: focus opened on Replace.
#[test]
fn the_dialog_opens_on_cancel_and_enter_cancels() {
    let (mut view, mut model) = lost_b(KeyProblem::Missing);
    open_dialog(&mut view, &mut model, Some(3));
    assert_eq!(focus_id(&view), "id-replace-cancel");
    let shown = view.window().get_id_replace();
    assert_eq!(
        shown.title.as_str(),
        format!("Replace {} with a new identity?", name("b"))
    );
    assert!(shown.danger, "Replace in error");
    let n = shown.lines.row_count();
    let mut want = vec![
        "id-replace-confirm".to_owned(),
        "id-replace-title".to_owned(),
    ];
    want.extend((0..n).map(|i| format!("id-replace-line:{i}")));
    want.push("id-replace-cancel".to_owned());
    let mut stops = Vec::new();
    for _ in 0..want.len() {
        press(&view, Key::Tab);
        slint::platform::update_timers_and_animations();
        let on = focus_id(&view);
        let cut = common::ring_cut(view.window()).expect("a ring");
        assert!(cut.is_empty(), "at {on:?}: {cut:#?}");
        stops.push(on);
    }
    assert_eq!(stops, want);
    press(&view, Key::Return);
    assert_eq!(turn(&mut view, &mut model), [IdentityIntent::ReplaceCancel]);
    assert!(!view.window().get_id_replace().open);
    assert_eq!(focus_id(&view), "own-key-replace", "back on Replace");

    open_dialog(&mut view, &mut model, None);
    press(&view, Key::Escape);
    assert_eq!(turn(&mut view, &mut model), [IdentityIntent::ReplaceCancel]);
    open_dialog(&mut view, &mut model, None);
    assert!(view.window().invoke_handle_back(), "Back taken");
    assert_eq!(turn(&mut view, &mut model), [IdentityIntent::ReplaceCancel]);
    assert!(!view.window().get_id_replace().open);
}

/// Identity-key §5.2 and channel join §12: where a stored join of the old
/// identity was read, the dialog draws `KeyReplaceChannels` among its
/// lines; where none was, or the read failed, it says nothing of channels
/// and still opens. Mutation: the dialog drawn with its first line only
/// -- the channels line is not drawn.
#[test]
fn the_replace_dialog_says_the_new_identity_joins_none_of_the_old_ones_channels() {
    for joined in [Some(true), Some(false), None] {
        let (mut view, mut model) = lost_b(KeyProblem::Missing);
        one(&view, en(UiText::KeyReplace)).invoke_accessible_default_action();
        assert_eq!(
            turn(&mut view, &mut model),
            [IdentityIntent::ReplaceAction(key("b"))]
        );
        model.identities_mut().remove_count(&key("b"), 0);
        model
            .identities_mut()
            .replace_count_joined(&key("b"), Some(0), false, joined);
        turn(&mut view, &mut model);
        assert!(view.window().get_id_replace().open, "{joined:?}: opens");
        let drawn = shows(&view, en(UiText::KeyReplaceChannels));
        assert_eq!(drawn, joined == Some(true), "{joined:?}");
    }
}

/// §5.3 and §8: while a replacement runs the block shows `KeyReplacing`
/// with its progress in place of every action, focused, and the page's
/// overflow offers no Remove. Mutation: Replace left drawn while it runs.
#[test]
fn while_it_runs_the_actions_and_remove_are_gone() {
    let (mut view, mut model) = lost_b(KeyProblem::NotNow);
    model.identities_mut().replace_pressed_for_test(&key("b"));
    model
        .identities_mut()
        .replace_told(&key("b"), ReplaceStanding::Running);
    turn(&mut view, &mut model);
    let replacing = format!("Replacing {}…", name("b"));
    assert!(shows(&view, &replacing));
    assert!(!shows(&view, en(UiText::KeyReplace)));
    assert!(!shows(&view, en(UiText::TryAgain)), "every action");
    assert_eq!(focus_id(&view), "own-key-progress");
    let items: Vec<String> = view
        .window()
        .get_own_overflow()
        .iter()
        .map(|e| e.text.to_string())
        .collect();
    assert!(
        !items.iter().any(|t| t == en(UiText::RemoveIdentity)),
        "{items:?}"
    );
}

/// §5.3 and the look's section 7: the progress row stands at the start
/// edge, the ring at the start and `KeyReplacing` beside it at its own
/// width, so the line's focus ring, placed by the line's own box
/// (`FocusLine`), is drawn round its words and not across the row;
/// right to left the row is mirrored, at the right. As
/// the row was first mirrored it lost its start alignment, and the line,
/// which stretches, filled the row. Mutation: the row's `alignment:
/// root.start-row` removed fails it left to right at "at its own width".
#[test]
fn the_progress_line_keeps_its_width_beside_its_ring() {
    use i_slint_backend_testing::ElementQuery;
    for rtl in [false, true] {
        let (mut view, mut model) = lost_b(KeyProblem::NotNow);
        view.window().set_rtl(rtl);
        model.identities_mut().replace_pressed_for_test(&key("b"));
        model
            .identities_mut()
            .replace_told(&key("b"), ReplaceStanding::Running);
        turn(&mut view, &mut model);
        settle();
        assert_eq!(focus_id(&view), "own-key-progress", "rtl={rtl}: focused");
        let line = one(&view, &format!("Replacing {}…", name("b")));
        let (line_left, line_width) = (line.absolute_position().x, line.size().width);
        let rings: Vec<_> = ElementQuery::from_root(view.window())
            .find_all()
            .into_iter()
            .filter(|e| e.type_name().as_deref() == Some("ProgressRing"))
            .filter(|e| e.size().width > 0.0)
            .collect();
        assert_eq!(rings.len(), 1, "rtl={rtl}: the row's progress ring");
        let (ring_left, ring_width) = (rings[0].absolute_position().x, rings[0].size().width);
        let body = ElementHandle::find_by_element_id(view.window(), "AppWindow::cards-flick")
            .next()
            .expect("the page's body");
        let (body_left, body_width) = (body.absolute_position().x, body.size().width);
        // The words are a few dozen px wide, the body of a 1000 px window
        // nearly all of it.
        assert!(
            line_width * 3.0 < body_width,
            "rtl={rtl}: at its own width, not the row's: {line_width} of {body_width}"
        );
        if rtl {
            assert!(
                (ring_left - (line_left + line_width) - 8.0).abs() < 0.5,
                "rtl={rtl}: the ring 8 px after the line, at its right"
            );
            assert!(
                ring_left + ring_width > body_left + body_width - 20.0,
                "rtl={rtl}: at the right edge: ring at {ring_left}, body {body_left}+{body_width}"
            );
        } else {
            assert!(
                (line_left - (ring_left + ring_width) - 8.0).abs() < 0.5,
                "rtl={rtl}: the line 8 px after the ring, at its right"
            );
            assert!(
                ring_left < body_left + 20.0,
                "rtl={rtl}: at the left edge: ring at {ring_left}, body at {body_left}"
            );
        }
    }
}

/// The root refuses a Replace while another identity's replacement or
/// settle runs, so `b`'s page draws none then, `KeyNoNewKey` still read,
/// and Tab from the block goes on to the page's next control; once the
/// other run ends, Replace is drawn again. Mutation: the model's
/// `held_off` ignored -- Replace drawn while `c` runs.
#[test]
fn while_another_replacement_runs_replace_is_not_drawn() {
    let (mut view, mut model) = lost_b(KeyProblem::Missing);
    assert!(shows(&view, en(UiText::KeyReplace)), "control: offered");
    model.identities_mut().replace_pressed_for_test(&key("c"));
    model
        .identities_mut()
        .replace_told(&key("c"), ReplaceStanding::Running);
    turn(&mut view, &mut model);
    assert!(!shows(&view, en(UiText::KeyReplace)), "not while c runs");
    assert!(shows(&view, en(UiText::KeyNoNewKey)));
    model
        .identities_mut()
        .replace_told(&key("c"), ReplaceStanding::Failed);
    turn(&mut view, &mut model);
    assert!(shows(&view, en(UiText::KeyReplace)), "offered again");
}

/// `front`'s page open over Your identities, its key of `problem`, on a
/// root that changes identities and replaces the first where
/// `replaces_first`; its card named `card` (`None`: never saved, as
/// its held row and its card both read).
fn carded(
    front: &str,
    problem: &KeyProblem,
    replaces_first: bool,
    card: Option<&str>,
) -> (View, UiModel) {
    let mut model = UiModel::new();
    let mut view = view();
    show_carded(&mut view, &mut model, front, problem, replaces_first, card);
    (view, model)
}

/// What [`carded`] tells, told to `model` and drawn in `view`: also the
/// page opened again after a Save, its held row now naming the card.
fn show_carded(
    view: &mut View,
    model: &mut UiModel,
    front: &str,
    problem: &KeyProblem,
    replaces_first: bool,
    card: Option<&str>,
) {
    let ids = model.identities_mut();
    ids.set_changes(true);
    ids.set_replaces_first(replaces_first);
    let mut list = held(None);
    for h in &mut list {
        if h.key == key(front) {
            h.key_problem = Some(problem.clone());
            h.card_name = card.map(str::to_owned);
            h.card_saved = card.is_some();
        }
    }
    ids.held_changed(list).expect("held");
    ids.start(Some(key(front)));
    model.identity_shown(IdentityView {
        endpoint: endpoint_id(front),
        name: card.unwrap_or_default().to_owned(),
        given: card.unwrap_or_default().to_owned(),
        surname: None,
        has_photo: false,
        photo: None,
        key: OwnKey::Unusable(problem.clone()),
        peer: None,
        person_saved: card.is_some(),
    });
    turn(view, model);
    let ids = model.identities_mut();
    ids.act(IdentityIntent::OpenIdentities, false);
    ids.act(IdentityIntent::OpenRow(key(front)), false);
    turn(view, model);
    turn(view, model);
    assert_eq!(view.window().get_cards_page(), CardsPage::OwnCard);
}

/// Every Tab stop from the page's title, in order, until one comes again.
fn tab_stops(view: &View) -> Vec<String> {
    let window = view.window();
    window.set_focus_target("cards-title".into());
    window.set_focus_seq(window.get_focus_seq() + 1);
    settle();
    let mut stops: Vec<String> = Vec::new();
    for _ in 0..80 {
        press(view, Key::Tab);
        slint::platform::update_timers_and_animations();
        let on = focus_id(view);
        if stops.contains(&on) {
            return stops;
        }
        stops.push(on);
    }
    panic!("Tab never came round: {stops:?}");
}

/// §5.1, §8 and acceptance 21 (j258), drawn: on a page whose card has no
/// name, where Replace would otherwise be offered and Save is allowed --
/// an added identity's, and the first identity's whose card was never
/// saved -- the block reads `KeyNoNewKey`, then `KeyReplaceNeedsName`,
/// text, and draws no Replace; the page's Tab stops are those of the
/// named page less Replace, so the line is no stop of its own. The page
/// opened again once a name is saved draws Replace in the line's place
/// and no line. "temporarily unusable": Try again, then the line under
/// it. A root that does not replace the first identity draws neither,
/// before and after a name. Mutations (as run): the line drawn as a
/// `FocusLine` (focus-key `own-key-needs-name`) -- the stops differ;
/// `set_own_key_needs_name` not called -- no line; the model's line set
/// whatever the offer -- a line on the root that does not replace the
/// first.
#[test]
fn a_nameless_card_reads_that_a_saved_name_brings_replace() {
    let needs = en(UiText::KeyReplaceNeedsName);
    for front in ["b", "a"] {
        let (mut view, mut model) = carded(front, &KeyProblem::Missing, true, None);
        assert!(shows(&view, en(UiText::KeyNoNewKey)), "{front}");
        let line = one(&view, needs);
        assert_eq!(
            line.accessible_role(),
            Some(i_slint_backend_testing::AccessibleRole::Text),
            "{front}: text"
        );
        assert!(!shows(&view, en(UiText::KeyReplace)), "{front}: no Replace");
        let no_new_key = one(&view, en(UiText::KeyNoNewKey)).absolute_position().y;
        assert!(line.absolute_position().y > no_new_key, "after KeyNoNewKey");
        let nameless = tab_stops(&view);

        // A Save of a name, and the page opened again.
        show_carded(
            &mut view,
            &mut model,
            front,
            &KeyProblem::Missing,
            true,
            Some(&format!("Name {front}")),
        );
        assert!(
            shows(&view, en(UiText::KeyReplace)),
            "{front}: saved, Replace"
        );
        assert!(!shows(&view, needs), "{front}: saved, no line");
        let named = tab_stops(&view);
        let less_replace: Vec<String> = named
            .iter()
            .filter(|s| *s != "own-key-replace")
            .cloned()
            .collect();
        assert_ne!(named, less_replace, "control: Replace is a stop");
        assert_eq!(nameless, less_replace, "{front}: the line is no stop");
    }

    // "temporarily unusable": Try again, then the line.
    let (view, _) = carded("b", &KeyProblem::NotNow, true, None);
    assert!(!shows(&view, en(UiText::KeyNoNewKey)));
    assert!(!shows(&view, en(UiText::KeyReplace)));
    let try_again = one(&view, en(UiText::TryAgain)).absolute_position().y;
    assert!(
        one(&view, needs).absolute_position().y > try_again,
        "after Try again"
    );

    // A root that does not replace the first: neither, before and after.
    for card in [None, Some("Name a")] {
        let (view, _) = carded("a", &KeyProblem::Missing, false, card);
        assert!(shows(&view, en(UiText::KeyNoNewKey)), "{card:?}");
        assert!(!shows(&view, needs), "{card:?}: no line");
        assert!(
            !shows(&view, en(UiText::KeyReplace)),
            "{card:?}: no Replace"
        );
    }
}

/// The dialog's Replace pressed from the keyboard: the dialog gone.
fn confirm(view: &mut View, model: &mut UiModel) {
    press(view, Key::Tab);
    slint::platform::update_timers_and_animations();
    assert_eq!(focus_id(view), "id-replace-confirm");
    press(view, Key::Return);
    assert_eq!(turn(view, model), [IdentityIntent::ReplaceConfirm]);
    assert!(!view.window().get_id_replace().open, "the dialog gone");
}

/// `KeyReplaceRefused`'s Replace form on `b`'s page.
fn refused_text() -> String {
    format!("Could not replace {}. Nothing was changed.", name("b"))
}

/// §5.4, "Refused before step 1", and §8 (acceptance 44's page half): a
/// Replace confirmed and then refused draws `KeyReplaceRefused` under
/// Replace, which stays drawn, with no `KeyReplacing`; the line takes
/// focus -- never the dialog, which is gone -- and Shift+Tab from it
/// reaches Replace, Tab passing it as text; refused again with focus
/// elsewhere, it is focused again. Mutations: the line drawn as a Tab
/// stop -- Tab from Replace lands on it; the focus request not mapped by
/// the view -- focus left on the page.
#[test]
fn a_refusal_draws_its_line_under_the_action_and_focuses_it() {
    let (mut view, mut model) = lost_b(KeyProblem::Missing);
    open_dialog(&mut view, &mut model, Some(1));
    confirm(&mut view, &mut model);
    model.identities_mut().replace_refused(&key("b"), false);
    turn(&mut view, &mut model);
    let line = one(&view, &refused_text());
    assert_eq!(focus_id(&view), "own-key-refused");
    assert_eq!(view.window().get_own_key_refused().as_str(), refused_text());
    let replace = one(&view, en(UiText::KeyReplace));
    assert!(
        line.absolute_position().y > replace.absolute_position().y,
        "under the action"
    );
    assert!(!shows(&view, &format!("Replacing {}…", name("b"))));
    press(&view, Key::Backtab);
    assert_eq!(focus_id(&view), "own-key-replace", "Shift+Tab: Replace");
    press(&view, Key::Tab);
    assert_ne!(focus_id(&view), "own-key-refused", "text, no stop");
    let window = view.window();
    window.set_focus_target("cards-title".into());
    window.set_focus_seq(window.get_focus_seq() + 1);
    settle();
    model.identities_mut().replace_refused(&key("b"), false);
    turn(&mut view, &mut model);
    assert_eq!(focus_id(&view), "own-key-refused", "focused again");

    // Finish replacing refused: its form, under Finish replacing, the
    // unfinished line still drawn.
    let (mut view, mut model) = lost_b(KeyProblem::Missing);
    model.identities_mut().replace_told(
        &key("b"),
        ReplaceStanding::Unfinished {
            new: key("c"),
            trust: None,
        },
    );
    turn(&mut view, &mut model);
    one(&view, en(UiText::KeyReplaceFinish)).invoke_accessible_default_action();
    assert_eq!(
        turn(&mut view, &mut model),
        [IdentityIntent::ReplaceAction(key("b"))]
    );
    model.identities_mut().replace_refused(&key("b"), true);
    turn(&mut view, &mut model);
    let finish = format!(
        "Could not finish replacing {}. Nothing was changed.",
        name("b")
    );
    let line = one(&view, &finish);
    assert_eq!(focus_id(&view), "own-key-refused");
    let unfinished = en(UiText::KeyReplaceUnfinished).replace("{new}", &name("c"));
    assert!(shows(&view, &unfinished));
    let action = one(&view, en(UiText::KeyReplaceFinish));
    assert!(line.absolute_position().y > action.absolute_position().y);
    press(&view, Key::Backtab);
    assert_eq!(focus_id(&view), "own-key-replace", "Shift+Tab: Finish");
}

/// §5.4: with a record kept, Replace pressed (no dialog) and refused
/// draws the line before `KeyReplaceUnknown`, which stays; focus on the
/// line, never on a progress line. Mutation: the line drawn after
/// `own-key-after`.
#[test]
fn a_refusal_is_drawn_before_key_replace_unknown() {
    let (mut view, mut model) = lost_b(KeyProblem::Missing);
    model
        .identities_mut()
        .replace_told(&key("b"), ReplaceStanding::Unknown { new: key("n") });
    turn(&mut view, &mut model);
    one(&view, en(UiText::KeyReplace)).invoke_accessible_default_action();
    assert_eq!(
        turn(&mut view, &mut model),
        [IdentityIntent::ReplaceAction(key("b"))]
    );
    model.identities_mut().replace_refused(&key("b"), false);
    turn(&mut view, &mut model);
    let unknown = en(UiText::KeyReplaceUnknown).replace("{identity}", &name("b"));
    let line = one(&view, &refused_text()).absolute_position().y;
    let after = one(&view, &unknown).absolute_position().y;
    assert!(line < after, "before KeyReplaceUnknown");
    assert_eq!(focus_id(&view), "own-key-refused");
}

/// §5.4 and §8: refused while another identity's settle runs, the block
/// draws no action and the line is its last; Shift+Tab from it reaches
/// the page's stop before the block, never `KeyNoNewKey` (text) and no
/// line of the block. Mutations: the line drawn as a Tab stop; the
/// refusal on a block with no action not focused (the old landing on
/// the page's title).
#[test]
fn a_refusal_with_no_action_drawn_is_the_last_line() {
    let (mut view, mut model) = lost_b(KeyProblem::Missing);
    open_dialog(&mut view, &mut model, Some(1));
    model.identities_mut().replace_pressed_for_test(&key("c"));
    model
        .identities_mut()
        .replace_told(&key("c"), ReplaceStanding::Running);
    turn(&mut view, &mut model);
    confirm(&mut view, &mut model);
    model.identities_mut().replace_refused(&key("b"), false);
    turn(&mut view, &mut model);
    assert!(!shows(&view, en(UiText::KeyReplace)), "none while c runs");
    let line = one(&view, &refused_text()).absolute_position().y;
    let no_new_key = one(&view, en(UiText::KeyNoNewKey)).absolute_position().y;
    assert!(line > no_new_key, "after the block's lines");
    assert_eq!(focus_id(&view), "own-key-refused");
    press(&view, Key::Backtab);
    let before = focus_id(&view);
    assert!(
        before != "own-key-refused" && !before.starts_with("own-key") && !before.is_empty(),
        "the stop before the block: {before:?}"
    );
    press(&view, Key::Tab);
    assert_ne!(focus_id(&view), "own-key-refused", "text, no stop");
}

/// `b`'s page in a window of `size`, Replace confirmed and refused: the
/// Replace form drawn.
fn refused_replace_at(size: (f32, f32)) -> (View, UiModel) {
    let (mut view, mut model) = lost_b_at(KeyProblem::Missing, size);
    open_dialog(&mut view, &mut model, Some(1));
    confirm(&mut view, &mut model);
    model.identities_mut().replace_refused(&key("b"), false);
    turn(&mut view, &mut model);
    (view, model)
}

/// `b`'s page in a window of `size`, its replacement unfinished, Finish
/// replacing pressed (no dialog) and refused: the Finish replacing form
/// drawn.
fn refused_finish_at(size: (f32, f32)) -> (View, UiModel) {
    let (mut view, mut model) = lost_b_at(KeyProblem::Missing, size);
    model.identities_mut().replace_told(
        &key("b"),
        ReplaceStanding::Unfinished {
            new: key("c"),
            trust: None,
        },
    );
    turn(&mut view, &mut model);
    one(&view, en(UiText::KeyReplaceFinish)).invoke_accessible_default_action();
    assert_eq!(
        turn(&mut view, &mut model),
        [IdentityIntent::ReplaceAction(key("b"))]
    );
    model.identities_mut().replace_refused(&key("b"), true);
    turn(&mut view, &mut model);
    (view, model)
}

/// `KeyReplaceRefusedFinish` on `b`'s page.
fn refused_finish_text() -> String {
    format!(
        "Could not finish replacing {}. Nothing was changed.",
        name("b")
    )
}

/// Identity-key acceptance 44's page half at a phone's width (§5.4,
/// "Refused before step 1"; §8's focus row): Android draws the same
/// `AppWindow` the desktop does, 390 logical pixels wide. Each form of
/// `KeyReplaceRefused` -- Replace's, after the dialog confirmed, and
/// Finish replacing's, after Finish replacing pressed on an unfinished
/// replacement -- is drawn once with its whole text (the label the
/// testing tree finds, which leaves out what a Flickable clips, and the
/// window's property), focused, under the action pressed, which stays
/// drawn, inside the window's width (its left edge at or right of 0 and
/// its right edge at or left of 390), its focus ring whole inside the
/// page's scroll (`common::ring_cut`), and no shorter than the same line
/// drawn 1000 pixels wide; Shift+Tab from it reaches the action. NOT
/// proved: the phone's own fonts and scale (the testing backend's), a
/// screen reader, a device; and a wrapped line measured short, since
/// with the testing backend's font both forms fit one line (17 px) at
/// this width, so the height comparison has no mutation behind it.
/// Mutations (as run): the line given `width: 460px` in `app.slint` --
/// the width assert fails (x 69, width 460); its `focus-wanted` set to
/// `false` -- focus is left on the dialog's `id-replace-confirm`.
#[test]
fn at_a_phones_width_each_refusal_form_is_drawn_whole_and_focused_under_its_action() {
    type Drawn = fn((f32, f32)) -> (View, UiModel);
    let forms: [(Drawn, String, &str); 2] = [
        (refused_replace_at, refused_text(), en(UiText::KeyReplace)),
        (
            refused_finish_at,
            refused_finish_text(),
            en(UiText::KeyReplaceFinish),
        ),
    ];
    for (drawn, text, action) in forms {
        let (wide, _) = drawn(WIDE);
        let wide_height = one(&wide, &text).size().height;
        drop(wide);

        let (view, _model) = drawn(PHONE);
        let line = one(&view, &text);
        assert_eq!(view.window().get_own_key_refused().as_str(), text);
        assert_eq!(focus_id(&view), "own-key-refused", "{text}: focused");
        let at = line.absolute_position();
        let size = line.size();
        assert!(
            at.x >= 0.0 && at.x + size.width <= PHONE.0,
            "{text}: inside the width, at {at:?} size {size:?}"
        );
        assert!(
            size.height >= wide_height && size.height > 0.0,
            "{text}: not measured short: {} at the phone's width, {wide_height} wide",
            size.height
        );
        let pressed = one(&view, action);
        assert!(
            at.y > pressed.absolute_position().y,
            "{text}: under the action"
        );
        press(&view, Key::Backtab);
        assert_eq!(focus_id(&view), "own-key-replace", "{text}: Shift+Tab");

        // The ring is drawn in keyboard mode, which the Shift+Tab set: the
        // line focused again, its ring whole inside the page's scroll.
        let window = view.window();
        window.set_focus_target("own-key-refused".into());
        window.set_focus_seq(window.get_focus_seq() + 1);
        settle();
        assert_eq!(focus_id(&view), "own-key-refused", "{text}: again");
        let cut = common::ring_cut(view.window()).expect("the line's ring");
        assert!(cut.is_empty(), "{text}: {cut:#?}");
    }
}

/// Identity-key acceptance 44, the third run's bullet on an unfinished
/// replacement (§5.4, §8's focus row; QUESTION 01a24c31-af24 Q2 (a)):
/// `b`'s page shows `KeyReplaceUnfinished`, with and without the trust
/// line under it (`KeyReplaceTrustFull`); Finish replacing's dialog is
/// opened (over the list's bound), another identity's replacement starts
/// (the held settle: the root refuses a press while one runs), and the
/// dialog's Finish replacing is confirmed and refused. The block draws no
/// action, the Finish replacing form is drawn after `KeyReplaceUnfinished`
/// and the trust line, focused; Shift+Tab from it reaches the trust line
/// where it shows, else `KeyReplaceUnfinished` -- never the page's control
/// before the block -- and Tab from the page's title reaches
/// `KeyReplaceUnfinished`, then the trust line where it shows, never the
/// refusal. Drawn from the model's state as the root tells it, app-core's
/// side apart (the desktop's
/// `a_refusal_while_another_replacement_runs_is_the_blocks_last_line` holds
/// a real settle, on a page showing `KeyNoNewKey`). Not proved: the hold
/// of a real settle on this page, a screen reader, a device.
/// Mutation (as run): `cards.rs` making the block's `before` lines no
/// stop while a refusal shows (`stop: b.refused.is_none() && ...`) --
/// Shift+Tab from the line lands on the page's `own-save`.
#[test]
fn a_finish_refused_while_another_replacement_runs_steps_back_to_key_replace_unfinished() {
    for trust in [None, Some(TrustLineKind::Full { remove_line: false })] {
        let (mut view, mut model) = lost_b(KeyProblem::Missing);
        model.identities_mut().replace_told(
            &key("b"),
            ReplaceStanding::Unfinished {
                new: key("c"),
                trust,
            },
        );
        turn(&mut view, &mut model);
        one(&view, en(UiText::KeyReplaceFinish)).invoke_accessible_default_action();
        assert_eq!(
            turn(&mut view, &mut model),
            [IdentityIntent::ReplaceAction(key("b"))]
        );
        model.identities_mut().finish_count(&key("b"), 4_100);
        turn(&mut view, &mut model);
        assert!(view.window().get_id_replace().open, "Finish's dialog");

        model.identities_mut().replace_pressed_for_test(&key("a"));
        model
            .identities_mut()
            .replace_told(&key("a"), ReplaceStanding::Running);
        turn(&mut view, &mut model);
        confirm(&mut view, &mut model);
        model.identities_mut().replace_refused(&key("b"), true);
        turn(&mut view, &mut model);

        assert!(
            !shows(&view, en(UiText::KeyReplaceFinish)),
            "no action while the other runs"
        );
        let line = one(&view, &refused_finish_text()).absolute_position().y;
        let unfinished = en(UiText::KeyReplaceUnfinished).replace("{new}", &name("c"));
        let above = one(&view, &unfinished).absolute_position().y;
        assert!(line > above, "after KeyReplaceUnfinished");
        assert_eq!(focus_id(&view), "own-key-refused");
        let before = if trust.is_some() {
            let full = en(UiText::KeyReplaceTrustFull).replace("{new}", &name("c"));
            assert!(
                line > one(&view, &full).absolute_position().y,
                "and the trust line"
            );
            "own-key-before:1"
        } else {
            "own-key-before:0"
        };
        press(&view, Key::Backtab);
        assert_eq!(focus_id(&view), before, "Shift+Tab, trust {trust:?}");

        let passed = tab_to(&view, "own-key-before:0");
        assert!(!passed.iter().any(|p| p == "own-key-refused"), "{passed:?}");
        if trust.is_some() {
            press(&view, Key::Tab);
            assert_eq!(focus_id(&view), "own-key-before:1", "then the trust line");
        }
    }
}

/// §5.3, §5.4, §8: each way a run ends draws its line where the design
/// puts it and focuses it -- `KeyReplaceFailed` and `KeyReplaceUnknown`
/// under the actions, `KeyReplaceUnfinished` and its trust lines before
/// Finish replacing, `KeyReplaceNewKeyMissing` before Open {new} -- and
/// Tab from a focused line reaches the action, a line that is no stop of
/// its own (`KeyReplaceTrustFullRemove`) passed. Mutation: the trust
/// remove line made a stop.
#[test]
fn each_ending_draws_its_line_and_focuses_it() {
    let end = |standing: ReplaceStanding| {
        let (mut view, mut model) = lost_b(KeyProblem::Missing);
        let ids = model.identities_mut();
        ids.replace_pressed_for_test(&key("b"));
        ids.replace_told(&key("b"), ReplaceStanding::Running);
        ids.replace_told(&key("b"), standing);
        turn(&mut view, &mut model);
        (view, model)
    };
    let (view, _) = end(ReplaceStanding::Failed);
    let failed = en(UiText::KeyReplaceFailed).replace("{identity}", &name("b"));
    assert!(shows(&view, &failed));
    assert_eq!(focus_id(&view), "own-key-after");
    assert!(shows(&view, en(UiText::KeyReplace)), "Replace again");
    assert!(view.window().get_own_key_after_error());
    press(&view, Key::Backtab);
    assert_eq!(focus_id(&view), "own-key-replace", "Shift+Tab: Replace");

    let (view, _) = end(ReplaceStanding::Unknown { new: key("n") });
    assert_eq!(focus_id(&view), "own-key-after");
    assert!(!view.window().get_own_key_after_error(), "not in error");

    let (view, _) = end(ReplaceStanding::Unfinished {
        new: key("c"),
        trust: Some(TrustLineKind::Full { remove_line: true }),
    });
    let unfinished = en(UiText::KeyReplaceUnfinished).replace("{new}", &name("c"));
    let full = en(UiText::KeyReplaceTrustFull).replace("{new}", &name("c"));
    let remove = en(UiText::KeyReplaceTrustFullRemove).replace("{new}", &name("c"));
    for line in [&unfinished, &full, &remove] {
        assert!(shows(&view, line), "{line}");
    }
    assert!(shows(&view, en(UiText::KeyReplaceFinish)));
    assert!(!shows(&view, en(UiText::KeyReplace)), "Finish in its place");
    assert_eq!(focus_id(&view), "own-key-before:1", "the trust line");
    press(&view, Key::Tab);
    assert_eq!(focus_id(&view), "own-key-replace", "the remove line passed");
    let passed = tab_to(&view, "own-key-replace");
    let n = passed.len();
    assert_eq!(
        passed[n - 3..],
        [
            "own-key-before:0".to_owned(),
            "own-key-before:1".to_owned(),
            "own-key-replace".to_owned()
        ]
    );

    let (view, _) = end(ReplaceStanding::NewKeyMissing { new: key("c") });
    assert_eq!(focus_id(&view), "own-key-before:0");
    let open = format!("Open {}", name("c"));
    assert!(shows(&view, &open));
    assert!(!shows(&view, en(UiText::KeyReplaceFinish)));
}

/// §8: a replacement's focus is about its own identity's page. `b`'s
/// page shows the line its own run left, focus on the page's title; `c`'s
/// replacement runs and fails meanwhile, and focus stays on the title --
/// never on `b`'s line, which the key block draws in the same place.
/// Mutation: `replace_page_shown` without the owner check -- focus jumps
/// to `own-key-after`.
#[test]
fn another_identitys_run_ending_leaves_focus_on_the_page_shown() {
    let (mut view, mut model) = lost_b(KeyProblem::Missing);
    let ids = model.identities_mut();
    ids.replace_pressed_for_test(&key("b"));
    ids.replace_told(&key("b"), ReplaceStanding::Running);
    ids.replace_told(&key("b"), ReplaceStanding::Failed);
    turn(&mut view, &mut model);
    assert_eq!(focus_id(&view), "own-key-after", "control: its own run");
    let window = view.window();
    window.set_focus_target("cards-title".into());
    window.set_focus_seq(window.get_focus_seq() + 1);
    settle();
    assert_eq!(focus_id(&view), "cards-title");

    model.identities_mut().replace_pressed_for_test(&key("c"));

    model
        .identities_mut()
        .replace_told(&key("c"), ReplaceStanding::Running);
    turn(&mut view, &mut model);
    assert_eq!(focus_id(&view), "cards-title", "while c runs");
    model
        .identities_mut()
        .replace_told(&key("c"), ReplaceStanding::Failed);
    turn(&mut view, &mut model);
    let failed = en(UiText::KeyReplaceFailed).replace("{identity}", &name("b"));
    assert!(shows(&view, &failed), "b's line still drawn");
    assert_eq!(focus_id(&view), "cards-title", "c's run ended");
}

/// §5.3, "Finish replacing over the list's bound", and §8: Finish asks
/// with no count; the count told opens its dialog, focus on Cancel, its
/// line saying the counts; Cancel returns focus to Finish replacing.
#[test]
fn finish_over_the_bound_opens_its_dialog() {
    let (mut view, mut model) = lost_b(KeyProblem::Missing);
    model.identities_mut().replace_told(
        &key("b"),
        ReplaceStanding::Unfinished {
            new: key("c"),
            trust: None,
        },
    );
    turn(&mut view, &mut model);
    one(&view, en(UiText::KeyReplaceFinish)).invoke_accessible_default_action();
    assert_eq!(
        turn(&mut view, &mut model),
        [IdentityIntent::ReplaceAction(key("b"))]
    );
    model.identities_mut().finish_count(&key("b"), 4_100);
    turn(&mut view, &mut model);
    let shown = view.window().get_id_replace();
    assert!(shown.open);
    assert_eq!(
        shown.title.as_str(),
        format!("Finish replacing {}?", name("b"))
    );
    assert!(!shown.danger);
    let line = shown.lines.row_data(0).expect("the line").to_string();
    assert!(line.contains("at most 4,096") && line.contains("other 4 conversations"));
    assert_eq!(focus_id(&view), "id-replace-cancel");
    press(&view, Key::Return);
    assert_eq!(turn(&mut view, &mut model), [IdentityIntent::ReplaceCancel]);
    assert_eq!(focus_id(&view), "own-key-replace", "on Finish replacing");
}

/// §5.4 and §8: the new identity's page, its key usable, shows
/// `KeyReplaced` under the fingerprint row, focused; then the share-again
/// list -- its heading, a row each, Done -- which the page asked for as
/// it showed; Tab walks the rows and Done; Done asks the list's clear and
/// sends focus to the fingerprint row. A row opens that route's
/// conversation with the share sheet open. Mutation: the list not asked
/// as the page shows.
#[test]
fn the_new_identitys_page_shows_key_replaced_and_the_share_again_list() {
    let (mut view, mut model) = paged(
        "b",
        OwnKey::Ready {
            fingerprint: "0123456789abcdef".to_owned(),
        },
        None,
    );
    // The page left and shown again asks its list again.
    model.identities_mut().act(IdentityIntent::ClosePage, false);
    turn(&mut view, &mut model);
    model
        .identities_mut()
        .act(IdentityIntent::OpenRow(key("b")), false);
    let mut asked = turn(&mut view, &mut model);
    asked.extend(turn(&mut view, &mut model));
    let peer = ProfileIdentity::generate()
        .transport_identity()
        .expect("a peer");
    let route = endpoint_id("route");
    model.identities_mut().share_again_told(
        &key("b"),
        vec![
            ShareAgainEntry {
                peer: peer.clone(),
                endpoint: route.clone(),
                title: Some("Bea".to_owned()),
            },
            ShareAgainEntry {
                peer: peer.clone(),
                endpoint: endpoint_id("other"),
                title: None,
            },
        ],
    );
    model
        .identities_mut()
        .replaced(&key("b"), &key("x"), "Name x".to_owned());
    let mut asked_all = asked;
    asked_all.extend(turn(&mut view, &mut model));
    assert!(
        asked_all.contains(&IdentityIntent::ShareAgainAsk(key("b"))),
        "{asked_all:?}"
    );
    let replaced = en(UiText::KeyReplaced)
        .replace("{new}", &name("b"))
        .replace("{old}", &name("x"));
    assert!(shows(&view, &replaced));
    assert_eq!(focus_id(&view), "own-key-replaced");
    assert!(shows(&view, en(UiText::KeyShareAgainTitle)));
    assert!(shows(&view, &isolated("Bea")));
    let passed = tab_to(&view, "own-share-done");
    let n = passed.len();
    assert_eq!(
        passed[n - 3..],
        [
            "own-share-row:0".to_owned(),
            "own-share-row:1".to_owned(),
            "own-share-done".to_owned()
        ]
    );
    press(&view, Key::Return);
    assert_eq!(
        turn(&mut view, &mut model),
        [IdentityIntent::ShareAgainDone(key("b"))]
    );
    model
        .identities_mut()
        .share_again_told(&key("b"), Vec::new());
    turn(&mut view, &mut model);
    assert!(!shows(&view, en(UiText::KeyShareAgainTitle)));
    assert_eq!(focus_id(&view), "own-key-fingerprint");

    // A row opens its route's conversation with the share sheet.
    model.identities_mut().share_again_told(
        &key("b"),
        vec![ShareAgainEntry {
            peer: peer.clone(),
            endpoint: route.clone(),
            title: Some("Bea".to_owned()),
        }],
    );
    turn(&mut view, &mut model);
    one(&view, &isolated("Bea")).invoke_accessible_default_action();
    turn(&mut view, &mut model);
    turn(&mut view, &mut model);
    assert!(view.window().get_share_open(), "the share sheet");
    assert_eq!(view.window().get_cards_page(), CardsPage::None);

    // Back on the page, not shared: the row that opened it; once shared
    // it leaves, and with no row left the fingerprint row.
    press(&view, Key::Escape);
    assert!(!view.window().get_share_open(), "Escape closed the sheet");
    let ids = model.identities_mut();
    ids.act(IdentityIntent::OpenIdentities, false);
    ids.act(IdentityIntent::OpenRow(key("b")), false);
    turn(&mut view, &mut model);
    turn(&mut view, &mut model);
    assert_eq!(view.window().get_cards_page(), CardsPage::OwnCard);
    assert_eq!(focus_id(&view), "own-share-row:0", "not shared");
    model
        .identities_mut()
        .share_again_told(&key("b"), Vec::new());
    turn(&mut view, &mut model);
    assert_eq!(focus_id(&view), "own-key-fingerprint", "shared");
}

/// §5.4 and §8 beside a key problem: the new identity's page can draw the
/// share-again list while its key is not opened yet, where no fingerprint
/// row is drawn. Done, and the list's last row shared from its
/// conversation, each land focus on the key block's first stop (Try
/// again), a control the page draws, its ring whole; Tab goes on from it.
/// Mutation: `after_share_again` answering the fingerprint row whatever
/// the page draws -- focus stays on the Done that went.
#[test]
fn share_again_done_beside_a_key_problem_lands_on_a_drawn_stop() {
    let (mut view, mut model) = lost_b(KeyProblem::NotNow);
    let peer = ProfileIdentity::generate()
        .transport_identity()
        .expect("a peer");
    let rows = vec![ShareAgainEntry {
        peer,
        endpoint: endpoint_id("route"),
        title: Some("Bea".to_owned()),
    }];
    model
        .identities_mut()
        .share_again_told(&key("b"), rows.clone());
    turn(&mut view, &mut model);
    assert!(shows(&view, en(UiText::KeyShareAgainTitle)), "the list");
    assert!(shows(&view, en(UiText::TryAgain)), "the key block");
    tab_to(&view, "own-share-done");
    press(&view, Key::Return);
    assert_eq!(
        turn(&mut view, &mut model),
        [IdentityIntent::ShareAgainDone(key("b"))]
    );
    model
        .identities_mut()
        .share_again_told(&key("b"), Vec::new());
    turn(&mut view, &mut model);
    assert!(!shows(&view, en(UiText::KeyShareAgainTitle)));
    assert_eq!(focus_id(&view), "own-key-try", "after Done");
    let cut = common::ring_cut(view.window()).expect("a ring");
    assert!(cut.is_empty(), "{cut:#?}");
    press(&view, Key::Tab);
    slint::platform::update_timers_and_animations();
    assert_ne!(focus_id(&view), "own-key-try", "Tab goes on");

    // Back from the last row's conversation, shared: the same stop.
    model.identities_mut().share_again_told(&key("b"), rows);
    turn(&mut view, &mut model);
    one(&view, &isolated("Bea")).invoke_accessible_default_action();
    turn(&mut view, &mut model);
    turn(&mut view, &mut model);
    assert_eq!(
        view.window().get_cards_page(),
        CardsPage::None,
        "the row's conversation"
    );
    // A key not opened shares no card: whether the sheet opens is not
    // this test's.
    if view.window().get_share_open() {
        press(&view, Key::Escape);
    }
    let ids = model.identities_mut();
    ids.act(IdentityIntent::OpenIdentities, false);
    ids.act(IdentityIntent::OpenRow(key("b")), false);
    turn(&mut view, &mut model);
    turn(&mut view, &mut model);
    assert_eq!(focus_id(&view), "own-share-row:0", "not shared");
    model
        .identities_mut()
        .share_again_told(&key("b"), Vec::new());
    turn(&mut view, &mut model);
    assert_eq!(focus_id(&view), "own-key-try", "shared");
    let cut = common::ring_cut(view.window()).expect("a ring");
    assert!(cut.is_empty(), "{cut:#?}");
}

/// Cards §5.2 over §5.4: a share-again row closes the page on its way to
/// the conversation, so with an unsaved change on the page it asks
/// first. Continue editing keeps the page, the change and focus on the
/// row; Close without saving goes on to that row's conversation with the
/// share sheet open. Mutation: the row's press not asking -- the share
/// sheet opens and the change is gone.
#[test]
fn a_share_again_row_over_a_change_asks_first() {
    let (mut view, mut model) = paged(
        "b",
        OwnKey::Ready {
            fingerprint: "0123456789abcdef".to_owned(),
        },
        None,
    );
    let peer = ProfileIdentity::generate()
        .transport_identity()
        .expect("a peer");
    model.identities_mut().share_again_told(
        &key("b"),
        vec![ShareAgainEntry {
            peer,
            endpoint: endpoint_id("route"),
            title: Some("Bea".to_owned()),
        }],
    );
    turn(&mut view, &mut model);
    assert!(shows(&view, &isolated("Bea")), "control: the row drawn");
    view.window().set_own_given("Changed".into());

    one(&view, &isolated("Bea")).invoke_accessible_default_action();
    turn(&mut view, &mut model);
    assert!(view.window().get_own_discard_open(), "asked");
    assert!(!view.window().get_share_open(), "no share sheet yet");
    assert_eq!(view.window().get_cards_page(), CardsPage::OwnCard);

    one(&view, en(UiText::KeepEditing)).invoke_accessible_default_action();
    turn(&mut view, &mut model);
    assert!(!view.window().get_own_discard_open());
    assert_eq!(view.window().get_own_given(), "Changed", "nothing lost");
    assert_eq!(focus_id(&view), "own-share-row:0", "focus on the row");

    one(&view, &isolated("Bea")).invoke_accessible_default_action();
    turn(&mut view, &mut model);
    one(&view, en(UiText::DiscardChanges)).invoke_accessible_default_action();
    turn(&mut view, &mut model);
    turn(&mut view, &mut model);
    assert_eq!(view.window().get_cards_page(), CardsPage::None, "page left");
    assert!(view.window().get_share_open(), "the share sheet");
}

/// §5.4 and §8 beside a key problem: a replacement that ends while the
/// new identity's key reads as unusable (not opened yet, as Finish
/// replacing at a later start can find it) still draws `KeyReplaced` on
/// the new identity's page, and the focus the replacement asks lands on
/// it, read before the key block, Tab going on into it. Mutation:
/// `KeyReplaced` drawn under the fingerprint row alone -- no line, and
/// focus asked of a control that is not drawn.
#[test]
fn key_replaced_is_drawn_beside_a_key_problem() {
    let (mut view, mut model) = lost_b(KeyProblem::NotNow);
    model
        .identities_mut()
        .replaced(&key("b"), &key("x"), "Name x".to_owned());
    turn(&mut view, &mut model);
    let replaced = en(UiText::KeyReplaced)
        .replace("{new}", &name("b"))
        .replace("{old}", &name("x"));
    assert!(shows(&view, &replaced), "the line");
    assert!(shows(&view, en(UiText::TryAgain)), "control: the key block");
    assert!(
        !shows(&view, en(UiText::Fingerprint)),
        "control: no fingerprint row"
    );
    assert_eq!(focus_id(&view), "own-key-replaced");
    // Read before the key block, and Tab goes on into it.
    press(&view, Key::Tab);
    slint::platform::update_timers_and_animations();
    assert_eq!(focus_id(&view), "own-key-try", "Tab goes on to Try again");
    let cut = common::ring_cut(view.window()).expect("a ring");
    assert!(cut.is_empty(), "{cut:#?}");
}

/// Acceptance 48 (a) drawn: the old identity named as the new one is,
/// `KeyReplaced` shows each as `IdentityNameTwin`, its `{short}` the text
/// the identity's row shows as its second line, and is read as shown.
/// Mutation: the model naming {old} alone -- the line drawn differs.
#[test]
fn key_replaced_draws_a_twin_named_pair_each_with_its_short_id() {
    let (mut view, mut model) = lost_b(KeyProblem::NotNow);
    model
        .identities_mut()
        .replaced(&key("b"), &key("x"), "Name b".to_owned());
    turn(&mut view, &mut model);
    let twin = |t: &str| format!("{} (\u{2066}{}\u{2069})", name("b"), key(t).short());
    let replaced = en(UiText::KeyReplaced)
        .replace("{new}", &twin("b"))
        .replace("{old}", &twin("x"));
    assert!(shows(&view, &replaced), "the line: {replaced}");
    assert_eq!(focus_id(&view), "own-key-replaced");
}

/// Identity-key §3, §8 and acceptance 48 (b) drawn: on the first
/// identity's page, off and replaced, the block's consequence line is
/// `KeyCannotShareOff` and no `KeyCannotShare`; turned on with focus on
/// the overflow button, `KeyCannotShare` in its place and focus left
/// where it was; turned off again, `KeyCannotShareOff`. Mutation:
/// `render_key` drawing `KeyCannotShare` whatever the state.
#[test]
fn the_consequence_line_follows_the_identity_on_and_off() {
    let (mut view, mut model) = replaced_first_off();
    let off = en(UiText::KeyCannotShareOff);
    let on = en(UiText::KeyCannotShare);
    assert!(shows(&view, off), "off");
    assert!(!shows(&view, on), "no KeyCannotShare while off");
    focus_on(&view, "own-options");
    let facts = |a_on: bool| ProfileFacts {
        endpoints: ["a", "b", "c"]
            .iter()
            .map(|t| ProfileEndpoint {
                key: key(t),
                on: *t != "a" || a_on,
            })
            .collect(),
        default: Some(key("c")),
    };
    model
        .identities_mut()
        .profile_told(facts(true))
        .expect("the facts");
    turn(&mut view, &mut model);
    assert!(shows(&view, on), "turned on");
    assert!(!shows(&view, off), "turned on: no KeyCannotShareOff");
    assert_eq!(focus_id(&view), "own-options", "focus stays");
    model
        .identities_mut()
        .profile_told(facts(false))
        .expect("the facts");
    turn(&mut view, &mut model);
    assert!(shows(&view, off), "off again");
    assert_eq!(focus_id(&view), "own-options", "focus stays");
}

/// §5.4, §8 and acceptance 23: a replaced first identity's block, its
/// record's second mark set, reads its kind's lines then `KeyReplacedBy`,
/// which is text and no stop of its own, and offers no Replace and no
/// Finish replacing: Tab from the title passes no line of the block and
/// reaches no Replace. Mutations: `KeyReplacedBy` drawn as a stop -- Tab
/// lands on it; the model offering Replace beside it -- Replace drawn.
#[test]
fn a_replaced_first_identitys_block_reads_replaced_by_and_offers_nothing() {
    let (mut view, mut model) = paged(
        "a",
        OwnKey::Unusable(KeyProblem::Missing),
        Some(&KeyProblem::Missing),
    );
    model
        .identities_mut()
        .replace_told(&key("a"), ReplaceStanding::ReplacedBy { new: key("b") });
    turn(&mut view, &mut model);
    let block = model
        .identities()
        .replace_block(&key("a"))
        .expect("the block");
    let line = block
        .before
        .iter()
        .find(|l| l.said.text == UiText::KeyReplacedBy)
        .expect("the model says KeyReplacedBy")
        .said
        .english();
    assert!(shows(&view, &line), "the line drawn: {line}");
    assert!(
        shows(&view, en(UiText::KeyNoNewKey)),
        "after its kind's line"
    );
    assert!(!shows(&view, en(UiText::KeyReplace)), "no Replace");
    assert!(!shows(&view, en(UiText::KeyReplaceFinish)), "no Finish");

    let window = view.window();
    window.set_focus_target("cards-title".into());
    window.set_focus_seq(window.get_focus_seq() + 1);
    settle();
    let mut passed = Vec::new();
    for _ in 0..30 {
        press(&view, Key::Tab);
        slint::platform::update_timers_and_animations();
        let on = focus_id(&view);
        if passed.contains(&on) {
            break;
        }
        passed.push(on);
    }
    assert!(
        !passed.iter().any(|s| s.starts_with("own-key-before")),
        "KeyReplacedBy is no stop: {passed:?}"
    );
    assert!(
        !passed.iter().any(|s| s == "own-key-replace"),
        "no Replace reached: {passed:?}"
    );
}

/// §8's row for a finished first identity's record, acceptance 47 (b): a
/// settle started by Replace that ends `added` or `unchanged` puts focus
/// on `KeyReplacedBy`, which is not a Tab stop once focus leaves it: Tab
/// goes on to the page's next control, and a full round of Tab from the
/// title never lands on it again. Mutations: the line drawn as plain text
/// (`focus_only` false) -- focus never reaches it; drawn as a stop (Tab
/// navigation left on) -- the round lands on it.
#[test]
fn a_marked_settle_ending_added_focuses_replaced_by_and_tab_passes_it() {
    let (mut view, mut model) = paged(
        "a",
        OwnKey::Unusable(KeyProblem::Missing),
        Some(&KeyProblem::Missing),
    );
    let ids = model.identities_mut();
    ids.replace_told(&key("a"), ReplaceStanding::ReplacedBy { new: key("b") });
    ids.replace_pressed_for_test(&key("a"));
    ids.replace_told(&key("a"), ReplaceStanding::Running);
    turn(&mut view, &mut model);
    model
        .identities_mut()
        .replace_told(&key("a"), ReplaceStanding::ReplacedBy { new: key("b") });
    turn(&mut view, &mut model);
    settle();
    assert_eq!(focus_id(&view), "own-key-before:0", "KeyReplacedBy focused");

    press(&view, Key::Tab);
    slint::platform::update_timers_and_animations();
    let next = focus_id(&view);
    assert!(
        !next.starts_with("own-key-before"),
        "Tab leaves the line: {next}"
    );
    let mut passed = vec![next];
    for _ in 0..30 {
        press(&view, Key::Tab);
        slint::platform::update_timers_and_animations();
        let on = focus_id(&view);
        if passed.contains(&on) {
            break;
        }
        passed.push(on);
    }
    assert!(
        !passed.iter().any(|s| s.starts_with("own-key-before")),
        "KeyReplacedBy is no stop once left: {passed:?}"
    );
}

/// The overflow as drawn: each item's text and whether it is enabled.
fn overflow_drawn(view: &View) -> Vec<(String, bool)> {
    view.window()
        .get_own_overflow()
        .iter()
        .map(|e| (e.text.to_string(), e.enabled))
        .collect()
}

/// Focus put on `id` of the page, as a person's Tab would leave it.
fn focus_on(view: &View, id: &str) {
    let window = view.window();
    window.set_focus_target(id.into());
    window.set_focus_seq(window.get_focus_seq() + 1);
    settle();
    assert_eq!(focus_id(view), id, "the premise: focus on {id}");
}

/// The first identity `a`'s page open, its key missing, `a` turned off
/// and not the default (`c` is), its record's second mark set: told
/// `ReplacedBy`, as the root tells it at the first turn.
fn replaced_first_off() -> (View, UiModel) {
    let (mut view, mut model) = paged("a", OwnKey::Unusable(KeyProblem::Missing), None);
    let ids = model.identities_mut();
    let mut list = held(None);
    list[0].key_problem = Some(KeyProblem::Missing);
    list[0].is_default = false;
    list[2].is_default = true;
    ids.held_changed(list).expect("held");
    ids.profile_told(ProfileFacts {
        endpoints: ["a", "b", "c"]
            .iter()
            .map(|t| ProfileEndpoint {
                key: key(t),
                on: *t != "a",
            })
            .collect(),
        default: Some(key("c")),
    })
    .expect("the facts");
    ids.replace_told(&key("a"), ReplaceStanding::ReplacedBy { new: key("b") });
    turn(&mut view, &mut model);
    (view, model)
}

/// Identity-key §5.4, §8's row for a settle starting at a list moment,
/// acceptance 47 (d), (e): with focus on the overflow button of the
/// first identity, off and replaced, a settle of its record -- told as
/// the root tells a marked record's, `ReplacedBySettling` -- draws
/// `KeyReplacing`, and the button stays drawn, its Turn on disabled, with
/// focus on it; when the settle ends, Turn on is enabled again and focus
/// is still on the button. Mutation: the model counting the settle as an
/// unfinished replacement, as it counted `Running`, which the root told
/// before -- the overflow is left with no item and the button goes.
#[test]
fn a_marked_settle_keeps_the_overflow_button_and_its_focus() {
    let (mut view, mut model) = replaced_first_off();
    let turn_on = en(UiText::TurnOnIdentity).to_owned();
    assert_eq!(overflow_drawn(&view), [(turn_on.clone(), true)]);
    focus_on(&view, "own-options");

    model.identities_mut().replace_told(
        &key("a"),
        ReplaceStanding::ReplacedBySettling { new: key("b") },
    );
    turn(&mut view, &mut model);
    let replacing = format!("Replacing {}…", name("a"));
    assert!(shows(&view, &replacing), "KeyReplacing");
    assert!(view.window().get_own_overflow_shown(), "the button stays");
    assert!(shows(&view, en(UiText::IdentityOptions)), "drawn");
    assert_eq!(overflow_drawn(&view), [(turn_on.clone(), false)]);
    assert_eq!(focus_id(&view), "own-options", "focus stays on it");

    model
        .identities_mut()
        .replace_told(&key("a"), ReplaceStanding::ReplacedBy { new: key("b") });
    turn(&mut view, &mut model);
    assert_eq!(overflow_drawn(&view), [(turn_on, true)]);
    assert_eq!(focus_id(&view), "own-options", "nor does the end move it");
}

/// `a`'s page (the first identity, its key missing) with its finished
/// replacement's record kept by a settle that Replace started:
/// `KeyReplacedByUnknown` focused under Replace.
fn kept_replaced_by_unknown() -> (View, UiModel) {
    let (mut view, mut model) = paged(
        "a",
        OwnKey::Unusable(KeyProblem::Missing),
        Some(&KeyProblem::Missing),
    );
    let ids = model.identities_mut();
    ids.replace_told(&key("a"), ReplaceStanding::ReplacedBy { new: key("b") });
    ids.replace_pressed_for_test(&key("a"));
    ids.replace_told(
        &key("a"),
        ReplaceStanding::ReplacedBySettling { new: key("b") },
    );
    turn(&mut view, &mut model);
    model.identities_mut().replace_told(
        &key("a"),
        ReplaceStanding::ReplacedByUnknown { new: key("b") },
    );
    turn(&mut view, &mut model);
    (view, model)
}

/// Identity-key §5.4 and acceptance 47 (b): `KeyReplacedByUnknown` is the
/// block's last line, drawn under Replace, not in `error`; Tab from the
/// page's title reaches Replace and then the page's next control, and no
/// `KeyReplacedBy` or `KeyReplaceUnknown` is drawn. Mutations: the line a
/// Tab stop (the build before) -- Tab from Replace lands on it; the line
/// drawn above the actions (as `before`) -- it is above Replace.
#[test]
fn key_replaced_by_unknown_is_drawn_under_replace_and_tab_reaches_replace() {
    let (view, model) = kept_replaced_by_unknown();
    let block = model.identities().replace_block(&key("a")).expect("block");
    let line = block.after.expect("the line").said.english();
    assert!(shows(&view, &line), "{line}");
    assert_eq!(focus_id(&view), "own-key-after", "focused as it shows");
    assert!(!view.window().get_own_key_after_error(), "not in error");
    let replace_y = one(&view, en(UiText::KeyReplace)).absolute_position().y;
    assert!(
        one(&view, &line).absolute_position().y > replace_y,
        "under the actions"
    );
    let by = en(UiText::KeyReplacedBy).replace("{new}", &name("b"));
    assert!(!shows(&view, &by), "no KeyReplacedBy");
    let unknown = en(UiText::KeyReplaceUnknown).replace("{identity}", &name("a"));
    assert!(!shows(&view, &unknown), "no KeyReplaceUnknown");

    tab_to(&view, "own-key-replace");
    press(&view, Key::Tab);
    let next = focus_id(&view);
    assert!(
        !next.starts_with("own-key") && !next.is_empty(),
        "the page's next control: {next:?}"
    );
}

/// Identity-key §8's row "a list holds the new identity while that page
/// is open with `KeyReplacedByUnknown`" and acceptance 47 (g): told
/// `ReplacedBy` as a list holds the new identity, the page draws
/// `KeyReplacedBy` and no Replace; focus that was on
/// `KeyReplacedByUnknown`, on Replace or on `KeyReplaceRefused` moves to
/// `KeyReplacedBy`, and focus anywhere else stays. Mutation: the view's
/// arm for `ReplacedByIfOnBlock` dropped -- focus is left on a line that
/// is gone.
#[test]
fn a_list_holding_the_new_identity_focuses_replaced_by_from_the_block_alone() {
    let held_again = |view: &mut View, model: &mut UiModel| {
        model
            .identities_mut()
            .replace_told(&key("a"), ReplaceStanding::ReplacedBy { new: key("b") });
        turn(view, model);
        assert!(!shows(view, en(UiText::KeyReplace)), "no Replace");
        focus_id(view)
    };

    let (mut view, mut model) = kept_replaced_by_unknown();
    assert_eq!(focus_id(&view), "own-key-after", "on KeyReplacedByUnknown");
    assert_eq!(held_again(&mut view, &mut model), "own-key-before:0");
    let by = en(UiText::KeyReplacedBy).replace("{new}", &name("b"));
    assert!(shows(&view, &by), "{by}");

    let (mut view, mut model) = kept_replaced_by_unknown();
    focus_on(&view, "own-key-replace");
    assert_eq!(held_again(&mut view, &mut model), "own-key-before:0");

    let (mut view, mut model) = kept_replaced_by_unknown();
    one(&view, en(UiText::KeyReplace)).invoke_accessible_default_action();
    assert_eq!(
        turn(&mut view, &mut model),
        [IdentityIntent::ReplaceAction(key("a"))]
    );
    model.identities_mut().replace_refused(&key("a"), false);
    turn(&mut view, &mut model);
    assert_eq!(focus_id(&view), "own-key-refused", "the premise");
    assert_eq!(held_again(&mut view, &mut model), "own-key-before:0");

    let (mut view, mut model) = kept_replaced_by_unknown();
    focus_on(&view, "cards-title");
    assert_eq!(held_again(&mut view, &mut model), "cards-title", "stays");
}

/// Identity-key §5.3 and acceptance 45 (a), (d): the new identity's page
/// while the record naming it is kept with `KeyReplaceUnknown` on the old
/// identity's page reads `KeyReplaceNewUnknown`, naming the old identity,
/// in `KeyNoNewKey`'s place after `KeyCannotShare`, and draws no Replace;
/// the line is text, no Tab stop, so Tab from the page's title passes no
/// line of the block and reaches no Replace. Mutation: the model's
/// `new_page_line` giving `KeyReplaceNewRemove` -- the line differs.
#[test]
fn key_replace_new_unknown_is_read_after_key_cannot_share_and_tab_passes_it() {
    let (mut view, mut model) = lost_b(KeyProblem::Missing);
    model
        .identities_mut()
        .replace_told(&key("a"), ReplaceStanding::Unknown { new: key("b") });
    turn(&mut view, &mut model);
    let line = en(UiText::KeyReplaceNewUnknown).replace("{old}", &name("a"));
    assert!(shows(&view, &line), "{line}");
    assert!(!shows(&view, en(UiText::KeyNoNewKey)), "in its place");
    assert!(!shows(&view, en(UiText::KeyReplace)), "no Replace");
    let cannot = one(&view, en(UiText::KeyCannotShare)).absolute_position().y;
    assert!(
        one(&view, &line).absolute_position().y > cannot,
        "after KeyCannotShare"
    );
    let stops = tab_stops(&view);
    assert!(
        !stops.iter().any(|s| s.starts_with("own-key")),
        "no stop of the block: {stops:?}"
    );
}

/// At 360 px in both directions, shown narrow and shown wide then
/// narrowed, an identity's page whose key folder is unsafe (its whole
/// path under the reason, one long word at its end) and the replace
/// dialog of a lost key: nothing lies outside the window
/// (`common::outside_the_window`). It passed before any change here.
/// Mutation (as run): `PathField`'s `char-wrap` made `word-wrap`, 1
/// element outside on the unsafe folder's page.
#[test]
fn the_key_block_and_the_replace_dialog_stay_inside_a_narrow_window() {
    let folder = "/home/someone/.local/state/interweave/profiles/desk/\
                  endpoint_keys_kept_for_the_release_working_group_identity";
    for rtl in [false, true] {
        for from in [360.0, 1000.0] {
            let at = |what: &str| format!("{what} from {from}, rtl {rtl}");
            let (mut view, mut model) = lost_b_at(
                KeyProblem::DirUnsafe {
                    folder: folder.to_owned(),
                },
                (from, 2000.0),
            );
            view.window().set_rtl(rtl);
            common::set_size(view.window(), 360.0, 2000.0);
            turn(&mut view, &mut model);
            settle();
            assert_eq!(
                view.window().get_own_key_path(),
                folder,
                "control: the folder drawn"
            );
            common::assert_inside(view.window(), 360.0, &at("an unsafe key folder"));

            let (mut view, mut model) = lost_b_at(KeyProblem::Missing, (from, 2000.0));
            view.window().set_rtl(rtl);
            common::set_size(view.window(), 360.0, 2000.0);
            turn(&mut view, &mut model);
            common::assert_inside(view.window(), 360.0, &at("a lost key's page"));
            open_dialog(&mut view, &mut model, Some(3));
            settle();
            common::assert_inside(view.window(), 360.0, &at("the replace dialog"));
        }
    }
}
