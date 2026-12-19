// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! A card's Save closes the editor only once it is written
//! (design/2026-10-21-contact-cards.md §5.2, "While Save runs, and a Save
//! that writes nothing", and acceptance 28), in a real window over a real
//! store, driven over AT-SPI with a person's keys through XTEST.
//!
//! The client is the hooked build ([`hooked_binary`]): its photo comes
//! from the file [`PICK`] names in place of the file dialog (ui-slint's
//! `scan_images.rs`), a preparation is held while the file [`PHOTO_HOLD`]
//! names exists and released `usable` or `unusable` by what is written in
//! it, a Save's write is held from starting while the file [`SAVE_HOLD`]
//! names exists (app-core's `test_hooks.rs`), and SIGUSR1 makes the open
//! store refuse every write (the desktop's `refuse_writes.rs`). Each run
//! starts from a card saved in the run itself, "Rossi" with a photo, and
//! changes the name to "Bianchi". The card is read back from the store,
//! read-only, while the client runs.
//!
//! Every case is ignored in the suite's run, which starts the shipped
//! binary: they need the hooked client and a display
//! (`tools/ci/with_display.sh`).
//!
//! What this does NOT prove: 28 (a)'s second half -- the store accepting
//! writes again in the same process, which the refusal hook cannot undo,
//! so "once the store accepts writes, Save closes the editor" is
//! ui-slint's (`a_save_the_store_refused_says_so_above_save_and_focuses_it`
//! saves again) and app-core's; `StorageDegraded` shown beside the line
//! (the refusal raises it, and it is not read here); 28 (e), a kill while
//! Save runs; a screen reader's own speech (announcements are read off
//! the bus); the file dialog itself; Android's screen reader.

use std::path::{Path, PathBuf};
use std::time::Duration;

use interweave_human_ui_model::{UiText, placeholder_en};

use crate::a11y::{Announcements, Bus, Element, Window, describe};
use crate::common::{Home, PATIENCE, human};
use crate::display::{self, ESCAPE, Hand};
use crate::harness::{self as app, App, until_lease, until_seeded};
use crate::moving_races::hooked_binary;
use crate::world::{World, app_conn, two_daemons};

/// The hooked client's photo, in place of the file dialog.
const PICK: &str = "INTERWEAVE_TEST_PHOTO_PICK_FILE";
/// app-core's `OWN_PHOTO_HOLD_FILE_VARIABLE`.
const PHOTO_HOLD: &str = "INTERWEAVE_TEST_OWN_PHOTO_HOLD_FILE";
/// app-core's `OWN_SAVE_HOLD_FILE_VARIABLE`.
const SAVE_HOLD: &str = "INTERWEAVE_TEST_OWN_SAVE_HOLD_FILE";

/// The variable naming a directory for pictures of the display, taken
/// when set, for a person to look at what a case drove; unset, none.
const SHOTS: &str = "INTERWEAVE_CARD_SAVE_SHOTS";

/// The whole test display as `<SHOTS>/<name>.png`, by `ImageMagick`'s
/// `import`, when [`SHOTS`] is set.
fn shot(name: &str) {
    if let Some(dir) = std::env::var_os(SHOTS) {
        // The tree is read before the frame that shows it is drawn.
        std::thread::sleep(Duration::from_millis(500));
        let to = PathBuf::from(dir).join(format!("{name}.png"));
        let took = std::process::Command::new("import")
            .args(["-window", "root"])
            .arg(&to)
            .status()
            .expect("import runs");
        assert!(took.success(), "a picture at {}", to.display());
    }
}

/// [`shot`] at the window's size, then at a phone's width.
fn shots(pid: u32, name: &str) {
    if std::env::var_os(SHOTS).is_some() {
        shot(&format!("{name}-wide"));
        display::resize(pid, 360, 740);
        shot(&format!("{name}-360"));
        display::resize(pid, 1000, 740);
    }
}

const BACKSPACE: u32 = 0xff08;
const END: u32 = 0xff57;

fn text(key: UiText) -> &'static str {
    placeholder_en::text(key)
}

fn named(name: &'static str) -> impl Fn(&Element) -> bool {
    move |e: &Element| e.name == name
}

fn button(name: &'static str) -> impl Fn(&Element) -> bool {
    move |e: &Element| e.role == "button" && e.name == name
}

fn field(e: &Element) -> bool {
    e.role == "entry" && e.name == text(UiText::CardName)
}

/// A client on `world.a` with its hooks named, its window, and the files
/// the hooks read.
struct Run<'b> {
    client: App,
    window: Window<'b>,
    pick: PathBuf,
    photo_hold: PathBuf,
    save_hold: PathBuf,
    pid: u32,
}

impl Run<'_> {
    fn log(&self) -> String {
        self.client.log()
    }

    /// The next photo chosen is a picture of `shade`.
    fn next_pick(&self, shade: u8) {
        picture(&self.pick, shade);
    }
}

/// A small usable picture at `path`, its pixels `shade`.
fn picture(path: &Path, shade: u8) {
    let img = image::RgbaImage::from_pixel(64, 64, image::Rgba([shade, 80, 160, 255]));
    img.save_with_format(path, image::ImageFormat::Png)
        .expect("a picture");
}

/// The client started with its hooks named, and what it announces from
/// now.
async fn start<'b>(world: &World, bus: &'b Bus) -> (Run<'b>, Announcements) {
    let binary = hooked_binary();
    let dir = world.a.root.path();
    let pick = dir.join("pick.png");
    picture(&pick, 40);
    let photo_hold = dir.join("photo-hold");
    let save_hold = dir.join("save-hold");
    let client = app::start_binary_env(
        &binary,
        &world.a,
        &[],
        &[
            (PICK, pick.to_str().expect("UTF-8")),
            (PHOTO_HOLD, photo_hold.to_str().expect("UTF-8")),
            (SAVE_HOLD, save_hold.to_str().expect("UTF-8")),
        ],
    );
    let binding = world.a.binding();
    until_lease(&binding, true, &client).await;
    until_seeded(&binding, &human(), &client).await;
    let pid = client.child.id();
    let window = bus.window_of(pid, || client.log()).await;
    display::focus(pid, &|| client.log()).await;
    let heard = window.announcements().await;
    (
        Run {
            client,
            window,
            pick,
            photo_hold,
            save_hold,
            pid,
        },
        heard,
    )
}

/// The card in the store: its name, and its photo's bytes.
fn card(home: &Home) -> Option<(String, Option<Vec<u8>>)> {
    let conn = app_conn(home);
    conn.query_row(
        "SELECT name, photo FROM own_cards WHERE endpoint_id = ?1",
        [human().as_str()],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
    .ok()
}

async fn until_card(
    home: &Home,
    what: &str,
    found: impl Fn(&(String, Option<Vec<u8>>)) -> bool,
    log: &dyn Fn() -> String,
) -> (String, Option<Vec<u8>>) {
    let deadline = tokio::time::Instant::now() + PATIENCE;
    loop {
        if let Some(c) = card(home).filter(|c| found(c)) {
            return c;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "the store never held {what}: {:?}\n{}",
            card(home).map(|c| c.0),
            log()
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

async fn press(
    window: &Window<'_>,
    what: &str,
    found: impl Fn(&Element) -> bool,
    log: &dyn Fn() -> String,
) {
    let control = window.until(what, found, log).await;
    window.activate(&control, "click").await;
}

async fn until_focused(
    window: &Window<'_>,
    what: &str,
    found: impl Fn(&Element) -> bool,
    log: &dyn Fn() -> String,
) -> Element {
    let deadline = tokio::time::Instant::now() + PATIENCE;
    loop {
        let element = window.until(what, &found, log).await;
        if window.focused_now(&element).await == Some(true) {
            return element;
        }
        if tokio::time::Instant::now() >= deadline {
            // Where focus is instead: a control (the request lost in the
            // view) or none (the window itself not focused).
            let tree = window.read().await;
            let mut holding = Vec::new();
            for e in &tree {
                if window.focused_now(e).await == Some(true) {
                    holding.push(format!("{} {:?}", e.role, e.name));
                }
            }
            panic!(
                "focus never reached {what}; focused instead: {holding:?}\n{}\n{}",
                describe(&tree),
                log()
            );
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// Whether the window shows an element `found` picks.
async fn shows(window: &Window<'_>, found: impl Fn(&Element) -> bool) -> bool {
    window.read().await.iter().any(found)
}

async fn open_your_card(run: &Run<'_>) {
    let log = || run.log();
    press(
        &run.window,
        "App options",
        button(text(UiText::AppOptions)),
        &log,
    )
    .await;
    press(
        &run.window,
        "Your card",
        named(text(UiText::OwnCardTitle)),
        &log,
    )
    .await;
    run.window.until("the name field", field, &log).await;
}

/// The name field cleared and `name` typed into it.
async fn type_name(run: &Run<'_>, name: &str) {
    let log = || run.log();
    let at = run.window.until("the name field", field, &log).await;
    let (left, top, width, height) = run.window.extents(&at).await;
    let hand = Hand::new();
    hand.click(run.pid, left + width / 2, top + height / 2);
    until_focused(&run.window, "the name field", field, &log).await;
    hand.key(END);
    // Past the longest it starts with: the route label, a whole PeerId.
    for _ in 0..80 {
        hand.key(BACKSPACE);
    }
    hand.type_text(name);
    let deadline = tokio::time::Instant::now() + PATIENCE;
    loop {
        let typed = run.window.until("the name field", field, &log).await;
        let now = run.window.text_of(&typed).await;
        if now == name {
            return;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "the field holds {now:?}, not {name:?}\n{}",
            log()
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// Add a photo or Change photo: the hooked pick answers at once.
async fn choose_photo(run: &Run<'_>) {
    let log = || run.log();
    let control = run
        .window
        .until(
            "the photo's button",
            |e: &Element| {
                e.role == "button"
                    && (e.name == text(UiText::AddPhoto) || e.name == text(UiText::ChangePhoto))
            },
            &log,
        )
        .await;
    run.window.activate(&control, "click").await;
}

async fn save(run: &Run<'_>) {
    press(&run.window, "Save", button(text(UiText::Save)), &|| {
        run.log()
    })
    .await;
}

/// The page closed: no name field drawn.
async fn until_closed(run: &Run<'_>) {
    let deadline = tokio::time::Instant::now() + PATIENCE;
    while shows(&run.window, field).await {
        assert!(
            tokio::time::Instant::now() < deadline,
            "the editor never closed\n{}",
            run.log()
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// The run's starting card, "Rossi" with a photo, saved through the
/// window and closed; the photo's bytes returned.
async fn rossi(world: &World, run: &Run<'_>) -> Vec<u8> {
    let log = || format!("{}\n{}", run.log(), world.logs());
    open_your_card(run).await;
    type_name(run, "Rossi").await;
    choose_photo(run).await;
    run.window
        .until("the photo ready", named(text(UiText::CardPhotoLabel)), &log)
        .await;
    save(run).await;
    until_closed(run).await;
    let (_, photo) = until_card(
        &world.a,
        "Rossi with a photo",
        |c| c.0 == "Rossi" && c.1.is_some(),
        &log,
    )
    .await;
    // Any photo chosen from now on is another picture.
    run.next_pick(200);
    photo.expect("a photo")
}

/// A Save under way: `CardSaving` named and focused.
async fn until_saving(run: &Run<'_>) {
    until_focused(
        &run.window,
        "CardSaving",
        button(text(UiText::CardSaving)),
        &|| run.log(),
    )
    .await;
}

/// Acceptance 28 (a), first run, and its second run's photo half: the
/// store made to refuse writes, Save leaves the editor open with
/// "Bianchi" in the field, `CardNotSaved` above Save, focused, and
/// nothing announced; the card read back is "Rossi"; Escape then asks
/// `CardDiscardChanges`. A picture that cannot be used chosen with the
/// line shown keeps it `CardNotSaved`, and `PhotoUnusable` is heard,
/// `CardNotSavedPhoto` never.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "a hooked build: INTERWEAVE_HOOKED_DESKTOP names it (see hooked_binary)"]
async fn a_save_the_store_refuses_leaves_the_editor_open_with_its_line() {
    let _focus = display::exclusive().await;
    let world = two_daemons().await;
    let bus = Bus::connect().await;
    let (mut run, mut heard) = start(&world, &bus).await;
    let log = || format!("{}\n{}", run.log(), world.logs());
    rossi(&world, &run).await;

    open_your_card(&run).await;
    type_name(&run, "Bianchi").await;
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
    let _ = heard.within(Duration::from_millis(500)).await;
    save(&run).await;
    until_focused(
        &run.window,
        "CardNotSaved",
        named(text(UiText::CardNotSaved)),
        &log,
    )
    .await;
    shots(run.pid, "a-not-saved");
    let said = heard.within(Duration::from_secs(2)).await;
    assert!(
        !said.iter().any(|s| s == text(UiText::CardNotSaved)),
        "the line is not announced: {said:?}"
    );
    let typed = run.window.until("the name field", field, &log).await;
    assert_eq!(
        run.window.text_of(&typed).await,
        "Bianchi",
        "the change kept"
    );
    assert_eq!(card(&world.a).map(|c| c.0).as_deref(), Some("Rossi"));

    // The second run's photo half: a picture found unusable with the
    // store's line shown.
    std::fs::write(&run.photo_hold, b"unusable").expect("the hold");
    choose_photo(&run).await;
    run.window
        .until("PhotoUnusable", named(text(UiText::PhotoUnusable)), &log)
        .await;
    let said = heard.until(text(UiText::PhotoUnusable), &log).await;
    assert!(
        !said.iter().any(|s| s == text(UiText::CardNotSavedPhoto)),
        "{said:?}"
    );
    assert!(
        shows(&run.window, named(text(UiText::CardNotSaved))).await,
        "the line stays"
    );

    Hand::new().key(ESCAPE);
    run.window
        .until("Continue editing", button(text(UiText::KeepEditing)), &log)
        .await;
    let _ = run.client.terminate();
}

/// Acceptance 28 (b) and (c): a picture chosen and its preparation held,
/// then Save: Save reads `CardSaving` and keeps focus, the fields and the
/// photo's buttons are not reached, a second Save asks nothing, Escape
/// does nothing; released, the card is written with the new photo and
/// the editor closes with no `CardDiscardChanges`. Then (c)'s second
/// half: the same with the store refusing -- the dialog opens once Save
/// ends, and Continue editing puts focus on `CardNotSaved`.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "a hooked build: INTERWEAVE_HOOKED_DESKTOP names it (see hooked_binary)"]
async fn a_save_waits_for_its_photo_and_holds_back_until_it_ends() {
    let _focus = display::exclusive().await;
    let world = two_daemons().await;
    let bus = Bus::connect().await;
    let (mut run, _heard) = start(&world, &bus).await;
    let log = || format!("{}\n{}", run.log(), world.logs());
    let old = rossi(&world, &run).await;

    open_your_card(&run).await;
    type_name(&run, "Bianchi").await;
    std::fs::write(&run.photo_hold, b"").expect("the hold");
    choose_photo(&run).await;
    run.window
        .until("preparing", named(text(UiText::CardPhotoPreparing)), &log)
        .await;
    save(&run).await;
    until_saving(&run).await;
    shots(run.pid, "b-saving");
    // Tab goes round without stopping on a field or the photo's buttons.
    for _ in 0..12 {
        display::tab();
        tokio::time::sleep(Duration::from_millis(150)).await;
        let tree = run.window.read().await;
        for e in tree
            .iter()
            .filter(|e| field(e) || e.name == text(UiText::ChangePhoto))
        {
            assert_ne!(
                run.window.focused_now(e).await,
                Some(true),
                "an inert control reached\n{}",
                log()
            );
        }
    }
    press(
        &run.window,
        "CardSaving",
        button(text(UiText::CardSaving)),
        &log,
    )
    .await;
    Hand::new().key(ESCAPE);
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(shows(&run.window, field).await, "nothing while it runs");
    assert!(!shows(&run.window, button(text(UiText::KeepEditing))).await);
    assert_eq!(card(&world.a).map(|c| c.0).as_deref(), Some("Rossi"));

    std::fs::write(&run.photo_hold, b"usable").expect("released");
    until_closed(&run).await;
    assert!(
        !shows(&run.window, button(text(UiText::KeepEditing))).await,
        "Back acted, nothing asked"
    );
    let (name, photo) = until_card(&world.a, "Bianchi", |c| c.0 == "Bianchi", &log).await;
    assert_eq!(name, "Bianchi");
    assert_ne!(photo.as_deref(), Some(old.as_slice()), "the new photo");
    let _ = std::fs::remove_file(&run.photo_hold);

    // (c), the store refusing: the dialog once Save ends.
    open_your_card(&run).await;
    type_name(&run, "Verdi").await;
    std::fs::write(&run.photo_hold, b"").expect("the hold");
    choose_photo(&run).await;
    save(&run).await;
    until_saving(&run).await;
    run.client.send("USR1");
    Hand::new().key(ESCAPE);
    std::fs::write(&run.photo_hold, b"usable").expect("released");
    until_focused(
        &run.window,
        "Continue editing",
        button(text(UiText::KeepEditing)),
        &log,
    )
    .await;
    press(
        &run.window,
        "Continue editing",
        button(text(UiText::KeepEditing)),
        &log,
    )
    .await;
    until_focused(
        &run.window,
        "CardNotSaved",
        named(text(UiText::CardNotSaved)),
        &log,
    )
    .await;
    assert_eq!(card(&world.a).map(|c| c.0).as_deref(), Some("Bianchi"));
    let _ = run.client.terminate();
}

/// Acceptance 28 (d): the held picture released as one that cannot be
/// used: nothing is written, `CardNotSavedPhoto` shows and is heard once,
/// `PhotoUnusable` shows and is not heard, `CardNotSaved` does not show,
/// focus is on Change photo; Save then writes "Bianchi" with the old
/// photo.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "a hooked build: INTERWEAVE_HOOKED_DESKTOP names it (see hooked_binary)"]
async fn a_save_whose_photo_cannot_be_used_writes_nothing_and_says_so_once() {
    let _focus = display::exclusive().await;
    let world = two_daemons().await;
    let bus = Bus::connect().await;
    let (mut run, mut heard) = start(&world, &bus).await;
    let log = || format!("{}\n{}", run.log(), world.logs());
    let old = rossi(&world, &run).await;

    open_your_card(&run).await;
    type_name(&run, "Bianchi").await;
    std::fs::write(&run.photo_hold, b"").expect("the hold");
    choose_photo(&run).await;
    save(&run).await;
    until_saving(&run).await;
    let _ = heard.within(Duration::from_millis(200)).await;
    std::fs::write(&run.photo_hold, b"unusable").expect("released unusable");
    until_focused(
        &run.window,
        "Change photo",
        button(text(UiText::ChangePhoto)),
        &log,
    )
    .await;
    shots(run.pid, "d-photo-line");
    let said = heard.until(text(UiText::CardNotSavedPhoto), &log).await;
    let said_after = heard.within(Duration::from_secs(2)).await;
    let all: Vec<_> = said.iter().chain(said_after.iter()).collect();
    assert_eq!(
        all.iter()
            .filter(|s| s.as_str() == text(UiText::CardNotSavedPhoto))
            .count(),
        1,
        "heard once: {all:?}"
    );
    assert!(
        !all.iter()
            .any(|s| s.as_str() == text(UiText::PhotoUnusable)),
        "{all:?}"
    );
    assert!(shows(&run.window, named(text(UiText::PhotoUnusable))).await);
    assert!(shows(&run.window, named(text(UiText::CardNotSavedPhoto))).await);
    assert!(!shows(&run.window, named(text(UiText::CardNotSaved))).await);
    assert_eq!(
        card(&world.a),
        Some(("Rossi".to_owned(), Some(old.clone())))
    );

    let _ = std::fs::remove_file(&run.photo_hold);
    save(&run).await;
    until_closed(&run).await;
    let written = until_card(&world.a, "Bianchi", |c| c.0 == "Bianchi", &log).await;
    assert_eq!(written.1, Some(old), "with the old photo");
    let _ = run.client.terminate();
}

/// Acceptance 28 (d2): the preparation held past 30 s: at 30 s and not
/// before, the Save ends with nothing written, `CardNotSavedPhotoSlow`
/// focused, the circle still preparing; the hook then releases a usable
/// picture: `PhotoAdded` is heard, the line reads `CardNotSaved`, focus
/// still on it, the card still "Rossi" with its old photo; Save then
/// writes "Bianchi" with the new one.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "a hooked build: INTERWEAVE_HOOKED_DESKTOP names it (see hooked_binary)"]
async fn a_save_whose_photo_is_slow_ends_at_30_seconds_and_not_before() {
    let _focus = display::exclusive().await;
    let world = two_daemons().await;
    let bus = Bus::connect().await;
    let (mut run, mut heard) = start(&world, &bus).await;
    let log = || format!("{}\n{}", run.log(), world.logs());
    let old = rossi(&world, &run).await;

    open_your_card(&run).await;
    type_name(&run, "Bianchi").await;
    std::fs::write(&run.photo_hold, b"").expect("the hold");
    choose_photo(&run).await;
    save(&run).await;
    let pressed = tokio::time::Instant::now();
    until_saving(&run).await;
    tokio::time::sleep_until(pressed + Duration::from_secs(28)).await;
    assert!(
        shows(&run.window, button(text(UiText::CardSaving))).await
            && !shows(&run.window, named(text(UiText::CardNotSavedPhotoSlow))).await,
        "not before 30 s\n{}",
        log()
    );
    until_focused(
        &run.window,
        "CardNotSavedPhotoSlow",
        named(text(UiText::CardNotSavedPhotoSlow)),
        &log,
    )
    .await;
    let ended = pressed.elapsed();
    assert!(ended >= Duration::from_secs(30), "{ended:?}");
    shots(run.pid, "d2-slow");
    assert!(
        shows(&run.window, named(text(UiText::CardPhotoPreparing))).await,
        "still preparing"
    );
    let _ = heard.within(Duration::from_millis(200)).await;
    std::fs::write(&run.photo_hold, b"usable").expect("released");
    heard.until(text(UiText::PhotoAdded), &log).await;
    let line = until_focused(
        &run.window,
        "CardNotSaved",
        named(text(UiText::CardNotSaved)),
        &log,
    )
    .await;
    drop(line);
    let after = heard.within(Duration::from_secs(2)).await;
    assert!(
        !after.iter().any(|s| s == text(UiText::CardNotSaved)),
        "no second announcement: {after:?}"
    );
    assert_eq!(
        card(&world.a),
        Some(("Rossi".to_owned(), Some(old.clone())))
    );

    let _ = std::fs::remove_file(&run.photo_hold);
    save(&run).await;
    until_closed(&run).await;
    let written = until_card(&world.a, "Bianchi", |c| c.0 == "Bianchi", &log).await;
    assert_ne!(written.1, Some(old), "with the new photo");
    let _ = run.client.terminate();
}

/// Acceptance 28 (d3): a Save whose write is held from starting: at 5 s
/// and not before, it ends with `CardNotSaved` focused, and the card read
/// back after the hook is released is still "Rossi".
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "a hooked build: INTERWEAVE_HOOKED_DESKTOP names it (see hooked_binary)"]
async fn a_save_held_from_its_write_ends_at_5_seconds_and_is_never_written() {
    let _focus = display::exclusive().await;
    let world = two_daemons().await;
    let bus = Bus::connect().await;
    let (mut run, _heard) = start(&world, &bus).await;
    let log = || format!("{}\n{}", run.log(), world.logs());
    rossi(&world, &run).await;

    open_your_card(&run).await;
    type_name(&run, "Bianchi").await;
    std::fs::write(&run.save_hold, b"").expect("the hold");
    save(&run).await;
    let pressed = tokio::time::Instant::now();
    until_saving(&run).await;
    tokio::time::sleep_until(pressed + Duration::from_millis(4_000)).await;
    assert!(
        !shows(&run.window, named(text(UiText::CardNotSaved))).await,
        "not before 5 s\n{}",
        log()
    );
    until_focused(
        &run.window,
        "CardNotSaved",
        named(text(UiText::CardNotSaved)),
        &log,
    )
    .await;
    assert!(
        pressed.elapsed() >= Duration::from_secs(5),
        "{:?}",
        pressed.elapsed()
    );
    std::fs::remove_file(&run.save_hold).expect("released");
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert_eq!(
        card(&world.a).map(|c| c.0).as_deref(),
        Some("Rossi"),
        "never written"
    );
    let _ = run.client.terminate();
}
