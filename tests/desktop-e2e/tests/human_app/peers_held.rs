// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! A Remove awaiting its answer in the shipped window
//! (`design/2026-10-22-add-a-peer.md` §5.2 and §8 item 1's rows "Remove
//! pressed, its answer awaited", "a row's menu opened while any address
//! change awaits its answer", "the add page opened while another
//! change awaits its answer" and "a snackbar's Undo or Try again pressed
//! while a change awaits its answer", the last with item 10, and §5.2's
//! names of a held snackbar action, `SnackActionWaitingOther` and
//! `SnackActionUnderWay`), read over AT-SPI as a screen reader reads it,
//! the keys the display's (XTEST). A Try again is reached by a removal
//! the daemon refuses at its admin connection's open ([`Crowd`]).
//!
//! The client is the hooked build ([`hooked_binary`]): while the file
//! `INTERWEAVE_TEST_PEERS_ANSWER_HOLD_FILE` names exists, an address
//! change is sent and answered by the daemon as always, and the answer is
//! kept from the window (app-core's `PEERS_ANSWER_HOLD_FILE_VARIABLE`).
//! Each case's control that the hold is live is the daemon's own list:
//! `transportctl` no longer lists the address removed while the window
//! still draws its row and no removal's snackbar. With the variable
//! misnamed, so that nothing is held, every case fails there (run
//! 2026-12-22). The file removed, the answer is handed over and the
//! window goes on as without the hook.
//!
//! What this does NOT prove: a screen reader's own speech (the
//! announcements are the adapter's events, not what Orca says; a held
//! snackbar action's name is read as a value, never heard spoken), the
//! wait's look (its contrast is ui-slint's
//! `the_held_controls_are_drawn_at_full_contrast_during_another_changes_wait`),
//! an add held (the same hook holds
//! it; no case here), an Undo held by its own change (ui-slint's
//! `a_held_snackbar_actions_name_says_which_change_holds_it`; here a Try
//! again is), a Try again after an Undo not made or an unknown change,
//! a wait begun under an already open add page, the
//! snackbar's own timing rows, and Android, whose window has no
//! accessibility tree to read (look spec §7).

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::time::Duration;

use interweave_human_ui_model::{UiText, fill, placeholder_en, short_peer};
use interweave_ipc_client::IpcBinding;
use interweave_local_client_api::{AdminBinding, AdminCapability, AdminPort as _};
use interweave_transport_api::TransportError;

use crate::a11y::{Bus, Element, Window, describe};
use crate::common::{Home, PATIENCE};
use crate::display::{self, Hand, RETURN};
use crate::harness::{self as app, App, until_lease};
use crate::moving_races::hooked_binary;
use crate::package::transportctl_ok;
use crate::peers_undo::{tab_until_focused, until_focused};
use crate::world::{World, two_daemons};

/// The hook's variable (app-core's `PEERS_ANSWER_HOLD_FILE_VARIABLE`).
const HOLD: &str = "INTERWEAVE_TEST_PEERS_ANSWER_HOLD_FILE";

fn text(key: UiText) -> &'static str {
    placeholder_en::text(key)
}

/// A fresh peer's address on a private host, and its `PeerId` in short as
/// its row is named.
fn fresh() -> (String, String) {
    let peer = libp2p::identity::Keypair::generate_ed25519()
        .public()
        .to_peer_id()
        .to_string();
    (
        format!("/ip4/192.168.1.20/tcp/4001/p2p/{peer}"),
        short_peer(&peer),
    )
}

/// A snackbar's Undo while another change holds it, as its accessible
/// name reads (§5.2).
fn undo_waiting_other() -> String {
    held_action(UiText::SnackActionWaitingOther, UiText::Undo)
}

/// A snackbar's action while `hold` holds it, as its accessible name
/// reads (§5.2).
fn held_action(hold: UiText, action: UiText) -> String {
    fill(text(hold), &[("action", text(action))])
}

fn press(name: String) -> impl Fn(&Element) -> bool {
    move |e: &Element| e.name == name && e.actions == ["click"]
}

/// A row is read as a label named by its peer in short, with no action.
fn row(short: &str) -> impl Fn(&Element) -> bool + '_ {
    move |e: &Element| e.name == short && e.actions.is_empty()
}

fn listed(home: &Home, address: &str) -> bool {
    transportctl_ok(home, &["peers", "addresses"], "")
        .lines()
        .any(|l| l.contains(address))
}

/// The daemon's list without `address` within [`PATIENCE`]: the write
/// reached it, so what the window shows from here is the answer held.
async fn until_unlisted(home: &Home, address: &str) {
    let deadline = tokio::time::Instant::now() + PATIENCE;
    while listed(home, address) {
        assert!(
            tokio::time::Instant::now() < deadline,
            "the daemon never applied the removal of {address}"
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// Two addresses `transportctl` added, the second (`b`) newest and so
/// drawn first; the hooked client on `world.a` with its hold file named,
/// not yet laid, its window on Peers.
struct Held<'b> {
    client: App,
    window: Window<'b>,
    hold: PathBuf,
    a: (String, String),
    b: (String, String),
}

impl Held<'_> {
    fn log(&self) -> String {
        self.client.log()
    }

    /// The answers held from now on, until [`Self::release`].
    fn lay(&self) {
        std::fs::write(&self.hold, b"").expect("the hold file laid");
    }

    /// The answers handed over from the next turn on.
    fn release(&self) {
        std::fs::remove_file(&self.hold).expect("the hold file removed");
    }

    /// The control that the hold is live, after a Remove of `which`
    /// (an address and its row's name): the daemon has applied it, and
    /// the window still draws its row and no new removal's snackbar.
    async fn until_held(&self, world: &World, which: &(String, String), snackbars: usize) {
        until_unlisted(&world.a, &which.0).await;
        // A turn or two for an answer the hook failed to hold to reach
        // the window, so its absence is watched, not assumed.
        tokio::time::sleep(Duration::from_millis(1000)).await;
        let tree = self.window.read().await;
        assert!(
            tree.iter().any(row(&which.1)),
            "the row drawn as it was while its removal is held\n{}\n{}",
            describe(&tree),
            self.log()
        );
        // A snackbar counted by its Undo, described by its line: the
        // line's own text is also the live region's that said it. The
        // removal held, an earlier snackbar's Undo is named by that hold.
        let held = undo_waiting_other();
        assert_eq!(
            tree.iter()
                .filter(|e| (e.name == text(UiText::Undo) || e.name == held)
                    && e.description == text(UiText::ConfirmAddressRemoved))
                .count(),
            snackbars,
            "no new removal's snackbar while its answer is held\n{}",
            describe(&tree)
        );
    }
}

async fn start<'b>(world: &World, bus: &'b Bus) -> Held<'b> {
    let a = fresh();
    let b = fresh();
    transportctl_ok(&world.a, &["peers", "add", &a.0], "");
    transportctl_ok(&world.a, &["peers", "add", &b.0], "");
    let hold = world.a.root.path().join("peers-answer-hold");
    let named = hold.to_str().expect("UTF-8").to_owned();
    let client = app::start_binary_env(&hooked_binary(), &world.a, &[], &[(HOLD, &named)]);
    until_lease(&world.a.binding(), true, &client).await;
    let pid = client.child.id();
    let window = bus.window_of(pid, || client.log()).await;
    display::focus(pid, || client.log()).await;
    let log = || client.log();
    for (what, name) in [
        ("the app's options", text(UiText::AppOptions)),
        ("the app's Peers entry", text(UiText::PeersTitle)),
    ] {
        let control = window.until(what, press(name.to_owned()), &log).await;
        window.activate(&control, "click").await;
    }
    window.until("A's row", row(&a.1), &log).await;
    window.until("B's row", row(&b.1), &log).await;
    Held {
        client,
        window,
        hold,
        a,
        b,
    }
}

/// What a screen reader is told of a held control's state: unavailable,
/// `Enabled` and `Sensitive` both absent (the add-a-peer design's section
/// 8 "read as unavailable (AT-SPI)", and its focus table's rows of a held
/// Remove and a held snackbar action). Slint marks the control disabled
/// (`accessible-enabled: false`), and `accesskit_atspi_common` 0.21.0 and
/// later drop both states for a disabled node of any role. Up to 0.19.1,
/// the release Slint 1.18.1's lock reached, it dropped them only for a
/// role that supports read-only, so a held button read usable; this
/// helper then pinned that, `read_usable_though_held`, and on Slint
/// 1.19.1 (`accesskit_atspi_common` 0.21.2) that pin failed in both
/// cases that call it (measured 2026-12-23), before it was turned.
async fn read_unavailable_while_held(window: &Window<'_>, control: &Element, what: &str) {
    assert_eq!(
        window.unavailable_now(control).await,
        Some(true),
        "{what}, held: read as unavailable over AT-SPI"
    );
}

fn menu_of(short: &str) -> String {
    fill(text(UiText::PeerMenu), &[("peer", short)])
}

/// A row's Remove pressed as a screen reader presses it: its menu
/// opened, then Remove, each by its accessible action.
async fn remove_by_action(run: &Held<'_>, short: &str) {
    let log = || run.log();
    for (what, name) in [
        ("the row's menu", menu_of(short)),
        ("Remove", text(UiText::RemoveAddress).to_owned()),
    ] {
        let control = run.window.until(what, press(name), &log).await;
        run.window.activate(&control, "click").await;
    }
}

/// The daemon's admin places taken by connections of the test's own,
/// so the app's next admin connection -- the one a removal opens -- is
/// refused `Overloaded` at its open, which the app reads as a removal not
/// made (`classify_address`, `Unavailable`): the removal's snackbar is
/// `RemoveFailed` with Try again, a real refusal of the real daemon. Each
/// connection is opened until one is refused, so the count is the
/// daemon's, whatever the app holds itself (its standing status
/// connection). The app also opens short admin connections of its own (an
/// endpoint list's read), and one open as the crowd fills gives its place
/// back a moment later, to the app's next open: so the crowd tops itself
/// up until a round a second after the last admits none. Without the top
/// up the removal was once admitted (run 2026-12-24, the second case
/// below); with it, one run of six counted 2 places then 1 more a second
/// later, the other five 3 at once. While crowded, `transportctl` is refused too, so nothing here
/// reads the daemon's list until [`Self::leave`].
struct Crowd(Vec<<IpcBinding as AdminBinding>::Admin>);

impl Crowd {
    async fn fill(home: &Home) -> Self {
        let binding = home.binding();
        let mut held = Vec::new();
        for round in 0.. {
            let mut admitted = 0;
            loop {
                match binding
                    .admin(BTreeSet::from([AdminCapability::Status]))
                    .await
                {
                    Ok(port) => {
                        held.push(port);
                        admitted += 1;
                    }
                    Err(TransportError::Overloaded) => break,
                    Err(e) => panic!("an admin connection of the crowd: {e:?}"),
                }
                assert!(
                    held.len() <= 16,
                    "the daemon admitted more than ipc.max_admin_clients allows"
                );
            }
            if round > 0 && admitted == 0 {
                break;
            }
            assert!(round < 20, "the crowd never stopped growing");
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
        Self(held)
    }

    /// Every place given back: each close answered, so the daemon has
    /// freed it (`LOCAL-CLIENT.md`, closing an admin port is awaited).
    async fn leave(self) {
        for port in self.0 {
            port.close().await.expect("a crowd connection closed");
        }
    }
}

/// A's removal refused at its open ([`Crowd`]): its snackbar
/// `RemoveFailed`, its action Try again by its label alone, read
/// available -- the control that a later read of it unavailable is the
/// hold's -- and A still in the daemon's list once the crowd has left.
async fn a_failed_removal(run: &Held<'_>, world: &World) -> Element {
    let log = || run.log();
    let crowd = Crowd::fill(&world.a).await;
    remove_by_action(run, &run.a.1).await;
    let [_, again] = run
        .window
        .until_snackbar_and_undo(
            "the removal's failure",
            &|e: &Element| e.name == text(UiText::RemoveFailed),
            &press(text(UiText::TryAgain).to_owned()),
            &log,
        )
        .await;
    crowd.leave().await;
    assert!(listed(&world.a, &run.a.0), "A's removal not made");
    assert_eq!(
        run.window.enabled_now(&again).await,
        Some(true),
        "Try again, nothing held: read available"
    );
    again
}

/// The focus table's row of a snackbar's Try again pressed while a change
/// awaits its answer, and §5.2's `SnackActionWaitingOther`: A's removal
/// refused (its Try again shown, read available), then a Remove of B
/// held; Try again reads `SnackActionWaitingOther`, unavailable over
/// AT-SPI ([`read_unavailable_while_held`]); reached by Tab and pressed by
/// Return it keeps focus, and sends nothing (A still listed). B's answer released, B's removal's snackbar replaces
/// the failure, its Undo read available, and A is still listed past the
/// time a Try again queued behind B would have gone.
/// Mutation (2026-12-24, the hooked client rebuilt): ui-slint's Peers
/// snackbar names of the two holds swapped failed it, no Try again named
/// by B's hold ever in the tree.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "a hooked build: INTERWEAVE_HOOKED_DESKTOP names it (see hooked_binary)"]
async fn a_try_again_held_by_another_change_reads_unavailable_and_sends_nothing() {
    let _focus = display::exclusive().await;
    let world = two_daemons().await;
    let bus = Bus::connect().await;
    let mut run = start(&world, &bus).await;
    let log = || run.log();
    a_failed_removal(&run, &world).await;

    run.lay();
    remove_by_action(&run, &run.b.1).await;
    run.until_held(&world, &run.b, 0).await;
    let held = press(held_action(
        UiText::SnackActionWaitingOther,
        UiText::TryAgain,
    ));
    let again = run
        .window
        .until("Try again named by B's hold", &held, &log)
        .await;
    read_unavailable_while_held(&run.window, &again, "Try again").await;
    let tree = run.window.read().await;
    assert!(
        !tree.iter().any(press(text(UiText::TryAgain).to_owned())),
        "no Try again by its label alone while held\n{}",
        describe(&tree)
    );
    // Pressed as a keyboard presses it: Tab to it, Return, focus kept.
    tab_until_focused(&run.window, "the held Try again", &held, &log).await;
    let mut moves = run.window.focus_moves().await;
    moves.settle(Duration::from_millis(300)).await;
    Hand::new().key(RETURN);
    assert!(
        !moves.gains_within(Duration::from_millis(1000)).await,
        "Return on the held Try again moves no focus"
    );
    assert_eq!(
        run.window.focused_now(&again).await,
        Some(true),
        "focus kept on the held Try again\n{}",
        describe(&run.window.read().await)
    );
    let deadline = tokio::time::Instant::now() + Duration::from_secs(2);
    while tokio::time::Instant::now() < deadline {
        assert!(
            listed(&world.a, &run.a.0),
            "the held Try again sent nothing"
        );
        tokio::time::sleep(Duration::from_millis(200)).await;
    }

    run.release();
    let undo = |e: &Element| {
        e.name == text(UiText::Undo)
            && e.actions == ["click"]
            && e.description == text(UiText::ConfirmAddressRemoved)
    };
    let free = run
        .window
        .until("B's removal's Undo, the wait over", undo, &log)
        .await;
    assert_eq!(
        run.window.enabled_now(&free).await,
        Some(true),
        "B's Undo, the wait over: read available"
    );
    // A Try again sent at the press would wait behind B's held removal
    // and go once its answer is handed over: A is watched past that.
    let deadline = tokio::time::Instant::now() + Duration::from_secs(3);
    while tokio::time::Instant::now() < deadline {
        assert!(
            listed(&world.a, &run.a.0),
            "A still listed: Try again sent nothing"
        );
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    assert!(run.client.terminate().success(), "{}", run.client.log());
}

/// §5.2's `SnackActionUnderWay` and the focus table's row of a snackbar's
/// action pressed while its own change awaits its answer: A's removal
/// refused, Try again focused and pressed by Return with the answer held.
/// The removal reaches the daemon (A unlisted) while the window still
/// draws A's row and the failure's snackbar; Try again, focus kept on it,
/// reads `SnackActionUnderWay`, unavailable over AT-SPI, and that name
/// is announced once as the hold begins. Return on it again moves no
/// focus. Released, A's row goes, the removal's snackbar shows, and
/// nothing is said again of the hold.
/// Mutations (2026-12-24, the hooked client rebuilt): ui-slint's Peers
/// snackbar names of the two holds swapped failed it, no Try again named
/// by its own hold ever in the tree; and the hold's announcement dropped
/// (`said_hold` never set) failed it, the name never announced.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "a hooked build: INTERWEAVE_HOOKED_DESKTOP names it (see hooked_binary)"]
async fn a_try_again_held_by_its_own_removal_reads_unavailable_and_says_so_once() {
    let _focus = display::exclusive().await;
    let world = two_daemons().await;
    let bus = Bus::connect().await;
    let mut run = start(&world, &bus).await;
    let log = || run.log();
    a_failed_removal(&run, &world).await;
    let again = press(text(UiText::TryAgain).to_owned());
    tab_until_focused(&run.window, "Try again", &again, &log).await;

    run.lay();
    let own = held_action(UiText::SnackActionUnderWay, UiText::TryAgain);
    let mut said = run.window.announcements().await;
    let hand = Hand::new();
    hand.key(RETURN);
    until_unlisted(&world.a, &run.a.0).await;
    let pressed = run
        .window
        .until("Try again named by its own hold", press(own.clone()), &log)
        .await;
    read_unavailable_while_held(&run.window, &pressed, "Try again").await;
    assert_eq!(
        run.window.focused_now(&pressed).await,
        Some(true),
        "focus kept on Try again\n{}",
        describe(&run.window.read().await)
    );
    let tree = run.window.read().await;
    assert!(
        tree.iter().any(row(&run.a.1)),
        "A's row drawn while its removal's answer is held\n{}",
        describe(&tree)
    );
    said.until(&own, &log).await;
    let more = said.within(Duration::from_millis(1500)).await;
    assert!(
        !more.iter().any(|s| s.contains(&own)),
        "the hold's name said once: then {more:?}"
    );
    let mut moves = run.window.focus_moves().await;
    moves.settle(Duration::from_millis(300)).await;
    hand.key(RETURN);
    assert!(
        !moves.gains_within(Duration::from_millis(1000)).await,
        "Return on the held Try again moves no focus"
    );

    run.release();
    let deadline = tokio::time::Instant::now() + PATIENCE;
    while run.window.read().await.iter().any(row(&run.a.1)) {
        assert!(
            tokio::time::Instant::now() < deadline,
            "A's row never went with its answer\n{}",
            log()
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    run.window
        .until(
            "the removal's snackbar",
            |e: &Element| e.name == text(UiText::ConfirmAddressRemoved),
            &log,
        )
        .await;
    let ended = said.within(Duration::from_millis(1500)).await;
    assert!(
        !ended.iter().any(|s| s.contains(&own)),
        "nothing said again of the hold as it ends: {ended:?}"
    );
    assert!(run.client.terminate().success(), "{}", run.client.log());
}

/// §8 "Remove pressed, its answer awaited": focus on that row's menu
/// button, the row drawn as it was, never the app's window and focus
/// never lost, heard from Enter on Remove through the held answer; then,
/// the answer released, focus to the row after it -- the configured
/// route's, B being drawn first, before A -- still never the window.
/// Mutation (2026-12-22, the hooked client rebuilt): Remove's `pressed`
/// in app.slint asking no focus (`root.focus-target` and `focus-seq` left
/// alone) failed it, the window's frame heard and never the menu button.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "a hooked build: INTERWEAVE_HOOKED_DESKTOP names it (see hooked_binary)"]
async fn a_held_remove_keeps_its_row_drawn_and_focus_on_its_menu_button() {
    let _focus = display::exclusive().await;
    let world = two_daemons().await;
    let bus = Bus::connect().await;
    let mut run = start(&world, &bus).await;
    run.lay();
    let log = || run.log();
    let hand = Hand::new();
    let menu = menu_of(&run.a.1);
    tab_until_focused(&run.window, "A's menu", press(menu.clone()), &log).await;
    hand.key(RETURN);
    tab_until_focused(
        &run.window,
        "Remove",
        press(text(UiText::RemoveAddress).to_owned()),
        &log,
    )
    .await;
    let mut moves = run.window.focus_moves().await;
    moves.settle(Duration::from_millis(300)).await;
    hand.key(RETURN);
    let heard = run
        .window
        .gains_until(&mut moves, press(menu.clone()), &log)
        .await;
    assert_eq!(
        heard,
        [format!("button: {menu} [\"click\"]")],
        "the one gain after Remove is A's menu button"
    );
    run.until_held(&world, &run.a, 0).await;
    assert!(
        !moves.gains_within(Duration::from_millis(1500)).await,
        "focus stays on A's menu button while the answer is held"
    );
    let button = run
        .window
        .until("A's menu button", press(menu.clone()), &log)
        .await;
    assert_eq!(
        run.window.focused_now(&button).await,
        Some(true),
        "focus still on A's menu button, never lost\n{}",
        describe(&run.window.read().await)
    );

    run.release();
    let route = short_peer(world.b_peer.as_str());
    let heard = run.window.gains_until(&mut moves, row(&route), &log).await;
    assert!(
        !heard.iter().any(|h| h.starts_with("frame:")),
        "no gain on the window between the answer and the next row: {heard:?}"
    );
    run.window
        .until(
            "the removal's snackbar",
            |e: &Element| e.name == text(UiText::ConfirmAddressRemoved),
            &log,
        )
        .await;
    assert!(
        !run.window.read().await.iter().any(row(&run.a.1)),
        "A's row gone with its answer\n{}",
        describe(&run.window.read().await)
    );
    assert!(run.client.terminate().success(), "{}", run.client.log());
}

/// §8 "a row's menu opened while any address change awaits its answer":
/// with A's removal held, B's menu reads `RemoveWaiting` in Remove's
/// place, a focus stop; Enter on it
/// leaves the menu open and focus on it, and sends nothing (B still in
/// the daemon's list). The answer released, the same item reads
/// `RemoveAddress` again, focus on it and not moved. While held it is
/// read unavailable over AT-SPI ([`read_unavailable_while_held`]), and
/// released it reads available again.
/// Mutation (2026-12-22, the hooked client rebuilt): Remove's
/// `enabled-action` in app.slint left `true` while busy failed it, Enter
/// then closing the menu and moving focus.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "a hooked build: INTERWEAVE_HOOKED_DESKTOP names it (see hooked_binary)"]
async fn another_rows_remove_waits_while_a_removal_is_held_and_returns_in_place() {
    let _focus = display::exclusive().await;
    let world = two_daemons().await;
    let bus = Bus::connect().await;
    let mut run = start(&world, &bus).await;
    run.lay();
    let log = || run.log();
    remove_by_action(&run, &run.a.1).await;
    run.until_held(&world, &run.a, 0).await;

    let hand = Hand::new();
    let waiting = |e: &Element| e.name == text(UiText::RemoveWaiting);
    tab_until_focused(&run.window, "B's menu", press(menu_of(&run.b.1)), &log).await;
    hand.key(RETURN);
    tab_until_focused(&run.window, "B's Remove, waiting", waiting, &log).await;
    let item = run.window.until("B's Remove", waiting, &log).await;
    read_unavailable_while_held(&run.window, &item, "RemoveWaiting").await;
    let mut moves = run.window.focus_moves().await;
    moves.settle(Duration::from_millis(300)).await;
    hand.key(RETURN);
    assert!(
        !moves.gains_within(Duration::from_millis(1500)).await,
        "Enter on RemoveWaiting moves no focus"
    );
    let item = run.window.until("B's Remove", waiting, &log).await;
    assert_eq!(
        run.window.focused_now(&item).await,
        Some(true),
        "the menu open and focus on RemoveWaiting after Enter\n{}",
        describe(&run.window.read().await)
    );
    assert!(listed(&world.a, &run.b.0), "nothing sent for B");

    run.release();
    run.window
        .until(
            "the removal's snackbar",
            |e: &Element| e.name == text(UiText::ConfirmAddressRemoved),
            &log,
        )
        .await;
    let remove = |e: &Element| e.name == text(UiText::RemoveAddress);
    let item = run.window.until("B's Remove again", remove, &log).await;
    assert_eq!(
        run.window.focused_now(&item).await,
        Some(true),
        "focus on B's Remove, where it was\n{}",
        describe(&run.window.read().await)
    );
    assert_eq!(
        run.window.enabled_now(&item).await,
        Some(true),
        "B's Remove, released: read available again"
    );
    assert!(
        !moves.gains_within(Duration::from_millis(1000)).await,
        "the answer moves no focus off B's menu"
    );
    // A Remove of B sent by that Enter would wait behind A's held one and
    // go once A's answer is handed over: B is watched past that, not read
    // once at the snackbar.
    let deadline = tokio::time::Instant::now() + Duration::from_secs(3);
    while tokio::time::Instant::now() < deadline {
        assert!(
            listed(&world.a, &run.b.0),
            "B still listed: Enter sent nothing"
        );
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    assert!(run.client.terminate().success(), "{}", run.client.log());
}

/// §8 "the add page opened while another change awaits its answer" and
/// item 10's presses on it: with A's removal held, Add an address opens
/// the page with focus on the field, `AddWaitingOther` drawn under Add
/// and announced once. The field takes no typing; Open an image, Paste an
/// image and Add each keep their label and Tab stop (each read
/// unavailable, [`read_unavailable_while_held`]), and Enter on each does
/// nothing (no dialog, no
/// `AddressNeeded`, focus kept). The answer released, the line goes,
/// nothing is announced for its end, focus stays on Add, the three read
/// available again, and the daemon's list is as it was at the presses:
/// none of them sent a change.
/// Mutation (2026-12-22, the hooked client rebuilt): ui-slint's
/// `add_waits_said` never saying the other change's wait failed it,
/// `AddWaitingOther` never announced.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "a hooked build: INTERWEAVE_HOOKED_DESKTOP names it (see hooked_binary)"]
async fn an_add_page_opened_during_a_held_removal_says_its_wait_once() {
    let _focus = display::exclusive().await;
    let world = two_daemons().await;
    let bus = Bus::connect().await;
    let mut run = start(&world, &bus).await;
    run.lay();
    let log = || run.log();
    remove_by_action(&run, &run.a.1).await;
    run.until_held(&world, &run.a, 0).await;

    let mut said = run.window.announcements().await;
    let add = run
        .window
        .until(
            "Add an address",
            press(text(UiText::AddAddress).to_owned()),
            &log,
        )
        .await;
    run.window.activate(&add, "click").await;
    let field = |e: &Element| e.name == text(UiText::AddressField);
    until_focused(&run.window, "the field", field, &log).await;
    let line = |e: &Element| e.name == text(UiText::AddWaitingOther);
    run.window.until("AddWaitingOther", line, &log).await;
    said.until(text(UiText::AddWaitingOther), &log).await;
    let more = said.within(Duration::from_millis(1500)).await;
    assert!(
        !more
            .iter()
            .any(|s| s.contains(text(UiText::AddWaitingOther))),
        "AddWaitingOther said once: then {more:?}"
    );
    let before = transportctl_ok(&world.a, &["peers", "addresses"], "");
    let hand = Hand::new();
    hand.type_text("abc1");
    tokio::time::sleep(Duration::from_millis(500)).await;
    let typed = run.window.until("the field", field, &log).await;
    assert_eq!(
        run.window.text_of(&typed).await,
        "",
        "the field takes no edit during the other change's wait"
    );
    let mut moves = run.window.focus_moves().await;
    for (what, key) in [
        ("Open an image", UiText::OpenCodeImage),
        ("Paste an image", UiText::PasteCodeImage),
        ("Add", UiText::AddAction),
    ] {
        let is = move |e: &Element| e.name == text(key);
        tab_until_focused(&run.window, what, is, &log).await;
        let control = run.window.until(what, is, &log).await;
        read_unavailable_while_held(&run.window, &control, what).await;
        moves.settle(Duration::from_millis(300)).await;
        hand.key(RETURN);
        assert!(
            !moves.gains_within(Duration::from_millis(1000)).await,
            "Enter on {what}, held, moves no focus (no dialog takes it)"
        );
        assert_eq!(
            run.window.focused_now(&control).await,
            Some(true),
            "focus kept on {what} after Enter\n{}",
            describe(&run.window.read().await)
        );
    }
    assert!(
        !run.window
            .read()
            .await
            .iter()
            .any(|e| e.name == text(UiText::AddressNeeded)),
        "Add, held, judged nothing"
    );

    moves.settle(Duration::from_millis(300)).await;
    run.release();
    until_unlisted(&world.a, &run.a.0).await;
    let deadline = tokio::time::Instant::now() + PATIENCE;
    while run.window.read().await.iter().any(line) {
        assert!(
            tokio::time::Instant::now() < deadline,
            "AddWaitingOther never went with the answer\n{}",
            log()
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let ended = said.within(Duration::from_millis(1500)).await;
    assert!(
        !ended
            .iter()
            .any(|s| s.contains(text(UiText::AddWaitingOther))),
        "nothing said again as the wait ends: {ended:?}"
    );
    assert!(
        !moves.gains_within(Duration::from_millis(500)).await,
        "the wait's end moves no focus"
    );
    let is_add = |e: &Element| e.name == text(UiText::AddAction);
    until_focused(&run.window, "Add, unmoved", is_add, &log).await;
    for (what, key) in [
        ("Open an image", UiText::OpenCodeImage),
        ("Paste an image", UiText::PasteCodeImage),
        ("Add", UiText::AddAction),
    ] {
        let control = run
            .window
            .until(what, move |e| e.name == text(key), &log)
            .await;
        assert_eq!(
            run.window.enabled_now(&control).await,
            Some(true),
            "{what}, released: read available again"
        );
    }
    // `before` was read with A's removal already applied (`until_held`).
    assert_eq!(
        transportctl_ok(&world.a, &["peers", "addresses"], ""),
        before,
        "the daemon's list changed by A's removal alone"
    );
    assert!(run.client.terminate().success(), "{}", run.client.log());
}

/// Item 10's Undo held behind another change: A removed and answered, its
/// snackbar showing with Undo; a Remove of B held; Undo pressed (its
/// accessible action) sends nothing, and the Undo reads
/// `SnackActionWaitingOther` before and after the press (§5.2), read
/// unavailable over AT-SPI ([`read_unavailable_while_held`]; the focus
/// table's row of a snackbar's Undo pressed while a change awaits its
/// answer). B's
/// answer released within 30 s of the Undo (the hold's line, item 10), A
/// is still absent from the daemon's list, B's row is gone, and a
/// removal's snackbar shows, its Undo named by its label alone and read
/// available again.
/// Mutation (2026-12-22, the hooked client rebuilt): the snackbar's
/// action left enabled while busy (app.slint) and ui-model's `re_add`
/// without its busy check, together -- either alone keeps the Undo from
/// being sent -- failed it: the Undo waited behind B's held removal and
/// A was listed again once B's answer was released. And (j447) ui-slint's
/// Peers snackbar action name left empty failed it: no Undo named by B's
/// hold was ever in the tree.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "a hooked build: INTERWEAVE_HOOKED_DESKTOP names it (see hooked_binary)"]
async fn an_undo_pressed_during_a_held_removal_sends_nothing() {
    let _focus = display::exclusive().await;
    let world = two_daemons().await;
    let bus = Bus::connect().await;
    let mut run = start(&world, &bus).await;
    let log = || run.log();
    remove_by_action(&run, &run.a.1).await;
    let undo = |e: &Element| e.name == text(UiText::Undo) && e.actions == ["click"];
    run.window
        .until_snackbar_and_undo(
            "the removal's snackbar",
            &|e: &Element| e.name == text(UiText::ConfirmAddressRemoved),
            &undo,
            &log,
        )
        .await;
    assert!(!listed(&world.a, &run.a.0), "A removed and answered");

    run.lay();
    remove_by_action(&run, &run.b.1).await;
    run.until_held(&world, &run.b, 1).await;
    let held = press(undo_waiting_other());
    let pressed = run
        .window
        .until("A's Undo named by B's hold", &held, &log)
        .await;
    read_unavailable_while_held(&run.window, &pressed, "A's Undo").await;
    run.window.activate(&pressed, "click").await;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(2);
    while tokio::time::Instant::now() < deadline {
        assert!(!listed(&world.a, &run.a.0), "the held Undo sent nothing");
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    let tree = run.window.read().await;
    assert_eq!(
        tree.iter().filter(|e| held(e)).count(),
        1,
        "the pressed Undo still named by B's hold\n{}",
        describe(&tree)
    );
    assert!(
        !tree.iter().any(undo),
        "no Undo by its label alone while held\n{}",
        describe(&tree)
    );

    run.release();
    let deadline = tokio::time::Instant::now() + PATIENCE;
    while run.window.read().await.iter().any(row(&run.b.1)) {
        assert!(
            tokio::time::Instant::now() < deadline,
            "B's row never went with its answer\n{}",
            log()
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    run.window
        .until(
            "B's removal's snackbar",
            |e: &Element| e.name == text(UiText::ConfirmAddressRemoved),
            &log,
        )
        .await;
    let free = run
        .window
        .until("its Undo by its label alone, the wait over", undo, &log)
        .await;
    assert_eq!(
        run.window.enabled_now(&free).await,
        Some(true),
        "the Undo, the wait over: read available again"
    );
    // An Undo sent at the press would wait behind B's held removal and go
    // once its answer is handed over: A is watched past that.
    let deadline = tokio::time::Instant::now() + Duration::from_secs(3);
    while tokio::time::Instant::now() < deadline {
        assert!(
            !listed(&world.a, &run.a.0),
            "A still absent: Undo sent nothing"
        );
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    assert!(run.client.terminate().success(), "{}", run.client.log());
}
