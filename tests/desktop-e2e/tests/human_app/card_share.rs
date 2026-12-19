// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! A Share closes the share sheet only once its row is made
//! (design/2026-10-21-contact-cards.md §5.3, "While Share runs, and a
//! Share that sends nothing", and acceptance 31 (a) to (f)), in a real
//! window over a real store and two real daemons, driven over AT-SPI with
//! a person's keys and pointer through XTEST.
//!
//! The client is the hooked build ([`hooked_binary`]): a started Share's
//! work is held while the file [`HOLD`] names exists and released as
//! `made` or `nothing` by what is written in it, Shares are held from
//! starting while the file [`START_HOLD`] names exists (their 5 s bound
//! still judged), the payload limit is lowered to the number the file
//! [`LIMIT`] holds (app-core's `test_hooks.rs`), and SIGUSR1 makes the
//! open store refuse every write (the desktop's `refuse_writes.rs`). Each
//! run starts in the empty direct conversation with Bea (B's daemon's
//! `human`), the identity's card "Anna Rossi" with a photo that fits,
//! written while the client is stopped, with the identity's TEST-ONLY key
//! installed so the card can be signed.
//!
//! An own card row is found by what it is read as, `CardSentLabel` and
//! the card's name (ui-slint's `message_row`); "no row" is also read from
//! the store's `pending_outbound` where no Share made one (a made row
//! leaves that table once the transport accepts it, so a count there
//! says nothing after a Share that made its row).
//!
//! Every case is ignored in the suite's run, which starts the shipped
//! binary: they need the hooked client and a display
//! (`tools/ci/with_display.sh`).
//!
//! What this does NOT prove: (b)'s first half, that Share keeps its label
//! BEFORE 400 ms -- an AT-SPI read of the window takes up to seconds on a
//! loaded host, so a read cannot be placed before the threshold (ui-slint's
//! `the_share_indicator_shows_from_400_ms` holds it with the mock clock);
//! (a)'s second half in the same process -- the refusal hook cannot be
//! undone, so "once the store accepts writes" is run as the next start of
//! the client, whose store accepts writes again, and the in-process
//! recovery is ui-slint's and app-core's; `StorageDegraded` beside the
//! line; a screen reader's own speech; Android, and (g) to (j), which are
//! Android's.

use std::path::{Path, PathBuf};
use std::time::Duration;

use interweave_human_store::{HumanStore, OwnCard, StoreOptions};
use interweave_human_ui_model::{UiText, fill, placeholder_en};

use crate::a11y::{Bus, Element, Window, describe};
use crate::common::{Home, PATIENCE, human};
use crate::display::{self, ESCAPE, Hand, RETURN};
use crate::harness::{self as app, App, until_lease, until_seeded};
use crate::moving_races::hooked_binary;
use crate::offer::{
    install_human_key, open_from_contact, plain, sheet_button, sheet_by_keys, tab_until_focused,
    until_focused,
};
use crate::world::{Peer, World, envelope, rows, two_daemons};

/// app-core's `SHARE_HOLD_FILE_VARIABLE`.
const HOLD: &str = "INTERWEAVE_TEST_SHARE_HOLD_FILE";
/// app-core's `SHARE_START_HOLD_FILE_VARIABLE`.
const START_HOLD: &str = "INTERWEAVE_TEST_SHARE_START_HOLD_FILE";
/// app-core's `PAYLOAD_LIMIT_FILE_VARIABLE`.
const LIMIT: &str = "INTERWEAVE_TEST_PAYLOAD_LIMIT_FILE";

/// The card's name, as the run's card holds it.
const NAME: &str = "Anna Rossi";
/// The contact whose conversation every run is in.
const BEA: &str = "Bea";

fn text(key: UiText) -> &'static str {
    placeholder_en::text(key)
}

/// Read as `key`'s text, whatever the role.
fn named(key: UiText) -> impl Fn(&Element) -> bool {
    move |e: &Element| plain(&e.name) == text(key)
}

/// One's own card row of the run's card (ui-slint's `message_row`: the
/// `Item` template, `CardSentLabel` as its author, the name as its body).
fn own_row(e: &Element) -> bool {
    plain(&e.name).starts_with(&format!("{}: {NAME}", text(UiText::CardSentLabel)))
}

/// A control of the sheet's primary, whichever form or state it is in.
fn primary(e: &Element) -> bool {
    e.role == "button"
        && [
            UiText::ShareCardAction,
            UiText::ShareCardWithoutPhoto,
            UiText::ShareCardSending,
        ]
        .iter()
        .any(|k| plain(&e.name) == text(*k))
}

/// A JPEG of noise, `side` pixels square: noise keeps it large enough that
/// the card fits only without it under [`LIMIT_WITHOUT_PHOTO`], and still
/// within the card's photo bound.
fn noisy_photo(side: u32) -> Vec<u8> {
    let mut state: u32 = 0x1234_5678;
    let img = image::RgbImage::from_fn(side, side, |_, _| {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let [r, g, b, _] = state.to_le_bytes();
        image::Rgb([r, g, b])
    });
    let mut bytes = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgb8(img)
        .write_to(&mut bytes, image::ImageFormat::Jpeg)
        .expect("encoded");
    bytes.into_inner()
}

/// The lowered limit under which the run's card fits only without its
/// photo: well above a card of a name and its signature, well below the
/// photo's own bytes ([`setup`] asserts the photo is larger).
const LIMIT_WITHOUT_PHOTO: usize = 4_096;
/// A limit no card fits under.
const LIMIT_NOTHING_FITS: usize = 64;

/// Bea a contact of `human` with B's route, the identity's key installed
/// and its card "Anna Rossi" with a photo, written while no client runs.
fn setup(world: &World) {
    crate::moving::seed(&world.a, &[(BEA, &[(world.b_peer.clone(), human())])]);
    install_human_key(&world.a);
    let photo = noisy_photo(96);
    assert!(
        photo.len() > 2 * LIMIT_WITHOUT_PHOTO
            && photo.len() <= interweave_human_chat_protocol::MAX_CARD_PHOTO_BYTES,
        "the photo's {} bytes fit the card and not the lowered limit",
        photo.len()
    );
    let mut store = HumanStore::open_profile(
        &world.a.paths,
        &interweave_human_store::key_custody::FilesystemCustody,
        &human(),
        StoreOptions::default(),
    )
    .expect("the app's store");
    store
        .set_own_card(
            &OwnCard {
                endpoint: human(),
                name: NAME.to_owned(),
                surname: None,
                photo: Some(photo),
                person_saved: true,
            },
            crate::world::wall_ms(),
        )
        .expect("the own card");
}

/// The files the hooks read, under `home`; none exists until a run lays
/// it.
struct Hooks {
    hold: PathBuf,
    start_hold: PathBuf,
    limit: PathBuf,
}

impl Hooks {
    fn of(home: &Home) -> Self {
        let dir = home.root.path();
        Self {
            hold: dir.join("share-hold"),
            start_hold: dir.join("share-start-hold"),
            limit: dir.join("payload-limit"),
        }
    }
}

/// The hooked client on `world.a`, its window, in Bea's empty
/// conversation.
struct Run<'b> {
    client: App,
    window: Window<'b>,
    pid: u32,
}

impl Run<'_> {
    fn log(&self) -> String {
        self.client.log()
    }
}

async fn start<'b>(world: &World, bus: &'b Bus, hooks: &Hooks) -> Run<'b> {
    let path = |p: &Path| p.to_str().expect("UTF-8").to_owned();
    let (hold, start_hold, limit) = (
        path(&hooks.hold),
        path(&hooks.start_hold),
        path(&hooks.limit),
    );
    let client = app::start_binary_env(
        &hooked_binary(),
        &world.a,
        &[],
        &[(HOLD, &hold), (START_HOLD, &start_hold), (LIMIT, &limit)],
    );
    let binding = world.a.binding();
    until_lease(&binding, true, &client).await;
    until_seeded(&binding, &human(), &client).await;
    let pid = client.child.id();
    let window = bus.window_of(pid, || client.log()).await;
    display::focus(pid, &|| client.log()).await;
    let run = Run {
        client,
        window,
        pid,
    };
    open_from_contact(&run.window, BEA, &|| run.log()).await;
    run.window
        .until("the offer's line", is_offer, &|| run.log())
        .await;
    run
}

fn is_offer(e: &Element) -> bool {
    plain(&e.name) == plain(&fill(text(UiText::ShareCardOffer), &[("title", BEA)]))
}

/// The sheet opened from the overflow by keys, focus on Cancel.
async fn open_sheet(run: &Run<'_>) {
    let log = || run.log();
    sheet_by_keys(&run.window, &log).await;
    until_focused(
        &run.window,
        "the sheet's Cancel",
        sheet_button(UiText::Cancel),
        &log,
    )
    .await;
}

/// From Cancel, Tab to Edit your card and on to the primary read as
/// `primary`.
async fn tab_to_primary(run: &Run<'_>, primary: UiText) {
    let log = || run.log();
    display::tab();
    until_focused(
        &run.window,
        "Edit your card",
        sheet_button(UiText::EditCard),
        &log,
    )
    .await;
    display::tab();
    until_focused(&run.window, "the primary", sheet_button(primary), &log).await;
}

/// Share chosen as a person chooses it: the sheet opened, Tab to Share,
/// Enter.
async fn share_by_keys(run: &Run<'_>) {
    open_sheet(run).await;
    tab_to_primary(run, UiText::ShareCardAction).await;
    Hand::new().key(RETURN);
}

/// The Share under way, past 400 ms: Share read as `ShareCardSending`,
/// focus still on it.
async fn until_sending(run: &Run<'_>) {
    until_focused(
        &run.window,
        "Share read as ShareCardSending",
        sheet_button(UiText::ShareCardSending),
        &|| run.log(),
    )
    .await;
}

/// The line above the actions, read as `key`, holding focus.
async fn until_line(run: &Run<'_>, key: UiText) -> Element {
    until_focused(&run.window, "the line", named(key), &|| run.log()).await
}

/// How many own card rows the window shows.
async fn own_rows(window: &Window<'_>) -> usize {
    window.read().await.iter().filter(|e| own_row(e)).count()
}

/// The sheet gone: no primary and no Edit your card drawn.
async fn until_sheet_closed(run: &Run<'_>) {
    let deadline = tokio::time::Instant::now() + PATIENCE;
    loop {
        let tree = run.window.read().await;
        if !tree
            .iter()
            .any(|e| primary(e) || sheet_button(UiText::EditCard)(e))
        {
            return;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "the sheet never closed\n{}\n{}",
            describe(&tree),
            run.log()
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// Exactly one own card row, and still one a while later: the window
/// does not draw a second.
async fn until_exactly_one_row(run: &Run<'_>) -> Element {
    let deadline = tokio::time::Instant::now() + PATIENCE;
    while own_rows(&run.window).await == 0 {
        assert!(
            tokio::time::Instant::now() < deadline,
            "no own card row\n{}\n{}",
            describe(&run.window.read().await),
            run.log()
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    tokio::time::sleep(Duration::from_secs(2)).await;
    let tree = run.window.read().await;
    let found: Vec<&Element> = tree.iter().filter(|e| own_row(e)).collect();
    assert_eq!(found.len(), 1, "exactly one row\n{}", describe(&tree));
    found[0].clone()
}

/// No own card row in the window, and none in the store.
async fn assert_no_row(run: &Run<'_>, home: &Home, what: &str) {
    let tree = run.window.read().await;
    assert!(
        !tree.iter().any(own_row),
        "{what}: no own card row\n{}\n{}",
        describe(&tree),
        run.log()
    );
    assert_eq!(rows(home, "pending_outbound"), 0, "{what}: nothing written");
}

/// The overflow's More options holding focus: where the sheet returns
/// focus when it was opened from there.
fn more_options(e: &Element) -> bool {
    e.role == "button" && e.name == text(UiText::MoreOptions)
}

/// Acceptance 31 (a): with the store refusing writes, Share leaves the
/// sheet open in the same form, `ShareCardNotSent` above the actions with
/// focus on it, and no own card row; Enter on the line sends nothing.
/// Then, the client started again over a store that accepts writes,
/// Share closes the sheet to More options and makes exactly one row (the
/// module's note says why not in the same process). Mutation (as run):
/// the line's focus request dropped, as (c)'s -- fails on "focus never
/// reached the line".
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "a hooked build: INTERWEAVE_HOOKED_DESKTOP names it (see hooked_binary)"]
async fn a_share_the_store_refuses_keeps_the_sheet_with_its_line_and_makes_no_row() {
    let _focus = display::exclusive().await;
    let world = two_daemons().await;
    setup(&world);
    let hooks = Hooks::of(&world.a);
    let bus = Bus::connect().await;
    {
        let mut run = start(&world, &bus, &hooks).await;
        let log = || format!("{}\n{}", run.log(), world.logs());
        open_sheet(&run).await;
        run.client.send("USR1");
        let deadline = tokio::time::Instant::now() + PATIENCE;
        while !run
            .log()
            .contains("test-hooks: the store now refuses writes")
        {
            assert!(
                tokio::time::Instant::now() < deadline,
                "the hook\n{}",
                log()
            );
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        tab_to_primary(&run, UiText::ShareCardAction).await;
        Hand::new().key(RETURN);
        until_line(&run, UiText::ShareCardNotSent).await;
        let tree = run.window.read().await;
        assert!(
            tree.iter().any(sheet_button(UiText::ShareCardAction))
                && tree.iter().any(named(UiText::ShareCardWithPhoto))
                && !tree.iter().any(named(UiText::ShareCardNoPhoto)),
            "the same form\n{}",
            describe(&tree)
        );
        assert_no_row(&run, &world.a, "refused").await;

        Hand::new().key(RETURN);
        tokio::time::sleep(Duration::from_secs(1)).await;
        until_line(&run, UiText::ShareCardNotSent).await;
        assert_no_row(&run, &world.a, "Enter on the line").await;
        assert!(run.window.read().await.iter().any(primary), "still open");
        let _ = run.client.terminate();
    }

    let mut run = start(&world, &bus, &hooks).await;
    share_by_keys(&run).await;
    until_sheet_closed(&run).await;
    until_focused(
        &run.window,
        "More options, its opener",
        more_options,
        &|| run.log(),
    )
    .await;
    until_exactly_one_row(&run).await;
    assert!(run.client.terminate().success(), "{}", run.log());
}

/// Acceptance 31 (b), and section 9 item 1's row for a Share while it
/// runs: with the Share held, Share is read as `ShareCardSending` (from
/// 400 ms) and keeps focus; a second Enter, Cancel by the pointer,
/// Escape, a press on the scrim, and Tab and Shift+Tab each leave the
/// sheet open, focus on Share, nothing written. Released as made, the
/// sheet closes, focus on More options, and exactly one own card row
/// appears, with the card's photo. Mutation (as run): the sheet closed at
/// Share's press again (app.slint's primary `pressed`) -- fails in
/// [`until_sending`], Share never read as `ShareCardSending`.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "a hooked build: INTERWEAVE_HOOKED_DESKTOP names it (see hooked_binary)"]
async fn a_held_share_holds_the_sheet_until_its_row_is_made() {
    let _focus = display::exclusive().await;
    let world = two_daemons().await;
    setup(&world);
    let hooks = Hooks::of(&world.a);
    let bus = Bus::connect().await;
    let mut run = start(&world, &bus, &hooks).await;
    let log = || format!("{}\n{}", run.log(), world.logs());
    std::fs::write(&hooks.hold, b"").expect("the hold");
    share_by_keys(&run).await;
    until_sending(&run).await;

    let held = |what: &'static str| {
        let run = &run;
        let world = &world;
        async move {
            tokio::time::sleep(Duration::from_millis(500)).await;
            until_sending(run).await;
            let tree = run.window.read().await;
            assert!(
                tree.iter().any(sheet_button(UiText::Cancel)),
                "{what}: the sheet stays\n{}",
                describe(&tree)
            );
            assert_no_row(run, &world.a, what).await;
        }
    };
    let hand = Hand::new();
    hand.key(RETURN);
    held("a second Enter").await;
    let cancel = run
        .window
        .until("the sheet's Cancel", sheet_button(UiText::Cancel), &log)
        .await;
    let (x, y, w, h) = run.window.extents(&cancel).await;
    hand.click(run.pid, x + w / 2, y + h / 2);
    held("Cancel by the pointer").await;
    hand.key(ESCAPE);
    held("Escape").await;
    // The window's corner, on the scrim: the sheet is centred with at
    // least 24 px around it.
    hand.click(run.pid, 4, 4);
    held("a press on the scrim").await;
    display::tab();
    held("Tab").await;
    hand.shift_tab();
    held("Shift+Tab").await;

    std::fs::write(&hooks.hold, b"made").expect("released");
    until_sheet_closed(&run).await;
    until_focused(&run.window, "More options, its opener", more_options, &log).await;
    let row = until_exactly_one_row(&run).await;
    assert!(
        plain(&row.name).contains(text(UiText::CardSentPhoto)),
        "with its photo: {}",
        row.name
    );
    assert!(
        !run.window.read().await.iter().any(is_offer),
        "the row took the offer's place"
    );
    assert!(run.client.terminate().success(), "{}", run.log());
}

/// Acceptance 31 (c), and section 9 item 1's row for a Share that sent
/// nothing: as (b), released as a Share that sent nothing:
/// `ShareCardNotSent` is focused, the sheet in its form from before
/// (Share, with the photo), and no own card row; Enter on the line sends
/// nothing. Mutation (as run): the line's focus request dropped
/// (app.slint's `FocusNote` `focus-wanted` made false) -- fails on
/// "focus never reached the line", as (a)'s case does.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "a hooked build: INTERWEAVE_HOOKED_DESKTOP names it (see hooked_binary)"]
async fn a_held_share_that_sent_nothing_focuses_its_line_in_the_form_before() {
    let _focus = display::exclusive().await;
    let world = two_daemons().await;
    setup(&world);
    let hooks = Hooks::of(&world.a);
    let bus = Bus::connect().await;
    let mut run = start(&world, &bus, &hooks).await;
    std::fs::write(&hooks.hold, b"").expect("the hold");
    share_by_keys(&run).await;
    until_sending(&run).await;
    std::fs::write(&hooks.hold, b"nothing").expect("released as nothing");
    until_line(&run, UiText::ShareCardNotSent).await;
    let tree = run.window.read().await;
    assert!(
        tree.iter().any(sheet_button(UiText::ShareCardAction))
            && tree.iter().any(named(UiText::ShareCardWithPhoto))
            && !tree.iter().any(named(UiText::ShareCardNoPhoto))
            && !tree.iter().any(named(UiText::ShareCardNotSentChanged)),
        "the form from before\n{}",
        describe(&tree)
    );
    assert_no_row(&run, &world.a, "sent nothing").await;
    Hand::new().key(RETURN);
    tokio::time::sleep(Duration::from_secs(1)).await;
    until_line(&run, UiText::ShareCardNotSent).await;
    assert_no_row(&run, &world.a, "Enter on the line").await;
    assert!(run.client.terminate().success(), "{}", run.log());
}

/// The overflow's Share a card pressed as a pointer presses it: the
/// conversation has an item now, so its menu's first item is not Share a
/// card and [`sheet_by_keys`] would not find it.
async fn open_sheet_by_pointer(run: &Run<'_>) {
    let log = || run.log();
    let more = run.window.until("More options", more_options, &log).await;
    run.window.activate(&more, "click").await;
    let share = run
        .window
        .until(
            "the overflow's Share a card",
            |e: &Element| e.name == text(UiText::ShareCard) && !e.actions.is_empty(),
            &log,
        )
        .await;
    run.window.activate(&share, "click").await;
    until_focused(
        &run.window,
        "the sheet's Cancel",
        sheet_button(UiText::Cancel),
        &log,
    )
    .await;
}

/// Acceptance 31 (d): the limit lowered after the sheet opened, so that
/// the card fits only without its photo: Share sends nothing, the sheet
/// shows Share without the photo and `ShareCardNoPhoto`, and the line
/// reads `ShareCardNotSentChanged`, focused; no row until Share without
/// the photo is chosen, which makes exactly one, without the photo. Then,
/// the limit lowered so that nothing fits and the sheet opened again:
/// Share without the photo sends nothing, `ShareCardTooLarge` shows, no
/// primary, `ShareCardNotSentChanged` focused, and no second row.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "a hooked build: INTERWEAVE_HOOKED_DESKTOP names it (see hooked_binary)"]
async fn a_share_over_a_lowered_limit_shows_the_new_form_and_its_changed_line() {
    let _focus = display::exclusive().await;
    let world = two_daemons().await;
    setup(&world);
    let hooks = Hooks::of(&world.a);
    let bus = Bus::connect().await;
    let mut run = start(&world, &bus, &hooks).await;
    let log = || format!("{}\n{}", run.log(), world.logs());
    open_sheet(&run).await;
    std::fs::write(&hooks.limit, LIMIT_WITHOUT_PHOTO.to_string()).expect("the limit");
    tab_to_primary(&run, UiText::ShareCardAction).await;
    Hand::new().key(RETURN);
    until_line(&run, UiText::ShareCardNotSentChanged).await;
    let tree = run.window.read().await;
    assert!(
        tree.iter().any(sheet_button(UiText::ShareCardWithoutPhoto))
            && tree.iter().any(named(UiText::ShareCardNoPhoto))
            && !tree.iter().any(sheet_button(UiText::ShareCardAction)),
        "Share without the photo\n{}",
        describe(&tree)
    );
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert_no_row(&run, &world.a, "nothing fits with the photo").await;

    // From the line, Tab to Cancel, Edit your card, Share without the
    // photo.
    display::tab();
    until_focused(
        &run.window,
        "Cancel, after the line",
        sheet_button(UiText::Cancel),
        &log,
    )
    .await;
    tab_to_primary(&run, UiText::ShareCardWithoutPhoto).await;
    Hand::new().key(RETURN);
    until_sheet_closed(&run).await;
    let row = until_exactly_one_row(&run).await;
    assert!(
        !plain(&row.name).contains(text(UiText::CardSentPhoto)),
        "without the photo: {}",
        row.name
    );

    std::fs::write(&hooks.limit, LIMIT_NOTHING_FITS.to_string()).expect("the limit");
    open_sheet_by_pointer(&run).await;
    tab_to_primary(&run, UiText::ShareCardWithoutPhoto).await;
    Hand::new().key(RETURN);
    until_line(&run, UiText::ShareCardNotSentChanged).await;
    let tree = run.window.read().await;
    assert!(
        tree.iter().any(named(UiText::ShareCardTooLarge)) && !tree.iter().any(primary),
        "ShareCardTooLarge and no primary\n{}",
        describe(&tree)
    );
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert_eq!(own_rows(&run.window).await, 1, "no second row");
    assert!(run.client.terminate().success(), "{}", run.log());
}

/// Acceptance 31 (e), and section 9 item 1's row for the sheet closing
/// without Share: the sheet opened from the empty conversation's offer, a
/// Share that sent nothing, then a message from Bea (the offer goes),
/// then Cancel by keys: focus on the conversation's header title, never
/// the composer.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "a hooked build: INTERWEAVE_HOOKED_DESKTOP names it (see hooked_binary)"]
async fn after_a_share_that_sent_nothing_cancel_returns_to_the_title_once_the_offer_went() {
    let _focus = display::exclusive().await;
    let world = two_daemons().await;
    setup(&world);
    let hooks = Hooks::of(&world.a);
    let bus = Bus::connect().await;
    let mut run = start(&world, &bus, &hooks).await;
    let log = || format!("{}\n{}", run.log(), world.logs());
    let offer_share = |e: &Element| e.role == "button" && e.name == text(UiText::ShareCard);
    tab_until_focused(&run.window, "the offer's Share a card", offer_share, &log).await;
    Hand::new().key(RETURN);
    until_focused(
        &run.window,
        "the sheet's Cancel",
        sheet_button(UiText::Cancel),
        &log,
    )
    .await;
    std::fs::write(&hooks.hold, b"nothing").expect("released as nothing");
    tab_to_primary(&run, UiText::ShareCardAction).await;
    Hand::new().key(RETURN);
    until_line(&run, UiText::ShareCardNotSent).await;

    let mut peer = Peer::new(&world.b);
    peer.until("B ready", || world.logs(), Peer::is_ready).await;
    peer.deliver(
        &world.a_peer,
        Some(human()),
        &envelope(31, "hello from Bea"),
        || world.logs(),
    )
    .await;
    let deadline = tokio::time::Instant::now() + PATIENCE;
    while run.window.read().await.iter().any(is_offer) {
        assert!(
            tokio::time::Instant::now() < deadline,
            "the offer never went\n{}",
            log()
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }

    display::tab();
    until_focused(
        &run.window,
        "Cancel, after the line",
        sheet_button(UiText::Cancel),
        &log,
    )
    .await;
    Hand::new().key(RETURN);
    let b = world.b_peer.clone();
    let title = |e: &Element| plain(&e.name) == BEA && e.description == b.as_str();
    until_focused(&run.window, "the header title", title, &log).await;
    let tree = run.window.read().await;
    let composer = tree
        .iter()
        .find(|e| e.role == "entry" && e.name == text(UiText::Composer))
        .expect("the composer");
    assert!(
        !run.window.focused(composer).await,
        "the composer holds no focus"
    );
    assert_no_row(&run, &world.a, "sent nothing").await;
    assert!(run.client.terminate().success(), "{}", run.log());
}

/// Acceptance 31 (f), first half: with the Share held from starting, at
/// 5 seconds and not before `ShareCardNotSent` is focused, and once the
/// hook lets the queue go, no row appears: the dropped Share is never
/// written.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "a hooked build: INTERWEAVE_HOOKED_DESKTOP names it (see hooked_binary)"]
async fn a_share_held_from_starting_ends_at_5_seconds_and_is_never_written() {
    let _focus = display::exclusive().await;
    let world = two_daemons().await;
    setup(&world);
    let hooks = Hooks::of(&world.a);
    let bus = Bus::connect().await;
    let mut run = start(&world, &bus, &hooks).await;
    let log = || format!("{}\n{}", run.log(), world.logs());
    std::fs::write(&hooks.start_hold, b"").expect("the hold");
    open_sheet(&run).await;
    tab_to_primary(&run, UiText::ShareCardAction).await;
    Hand::new().key(RETURN);
    let pressed = tokio::time::Instant::now();
    until_sending(&run).await;
    tokio::time::sleep_until(pressed + Duration::from_millis(3_500)).await;
    assert!(
        !run.window
            .read()
            .await
            .iter()
            .any(named(UiText::ShareCardNotSent)),
        "not before 5 s\n{}",
        log()
    );
    until_line(&run, UiText::ShareCardNotSent).await;
    assert!(
        pressed.elapsed() >= Duration::from_secs(5),
        "{:?}",
        pressed.elapsed()
    );
    std::fs::remove_file(&hooks.start_hold).expect("released");
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert_no_row(&run, &world.a, "dropped").await;
    assert!(
        run.window.read().await.iter().any(is_offer),
        "the offer stands"
    );
    assert!(run.client.terminate().success(), "{}", run.log());
}

/// Acceptance 31 (f), second half, and section 5.3's "A kill while Share
/// runs": the client killed while (b)'s Share is held, then started
/// again: the conversation shows no own card row and still its offer,
/// and the store holds no pending row.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "a hooked build: INTERWEAVE_HOOKED_DESKTOP names it (see hooked_binary)"]
async fn a_kill_while_a_share_is_held_leaves_no_row_after_a_restart() {
    let _focus = display::exclusive().await;
    let world = two_daemons().await;
    setup(&world);
    let hooks = Hooks::of(&world.a);
    let bus = Bus::connect().await;
    {
        let mut run = start(&world, &bus, &hooks).await;
        std::fs::write(&hooks.hold, b"").expect("the hold");
        share_by_keys(&run).await;
        until_sending(&run).await;
        let status = run.client.kill();
        assert!(!status.success(), "killed, not exited: {status:?}");
        until_lease(&world.a.binding(), false, &run.client).await;
    }
    std::fs::remove_file(&hooks.hold).expect("no hold for the next start");
    assert_eq!(rows(&world.a, "pending_outbound"), 0, "nothing written");

    let mut run = start(&world, &bus, &hooks).await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert_no_row(&run, &world.a, "after the restart").await;
    assert!(
        run.window.read().await.iter().any(is_offer),
        "the offer stands"
    );
    assert!(run.client.terminate().success(), "{}", run.log());
}
