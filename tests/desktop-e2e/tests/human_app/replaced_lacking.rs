// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! A finished replacement of the first identity whose new identity the
//! daemon's list lacks, in the shipped client against the shipped daemon
//! (design/2026-10-24-identity-key.md §5.4's "A finished replacement
//! whose new identity the list lacks", §8's focus rows and acceptance 47
//! (d), (e) and (f); `architecture/clients/human/STATE.md`, A 2026-12-04),
//! driven as a screen reader drives it, over AT-SPI, with a Tab as a
//! person's key. The set-up is acceptance 47's: acceptance 46 (k)'s run
//! done (`replacing_first.rs`), a third identity added beside the two and
//! made the default, then, the window closed, the new identity's endpoint
//! removed outside the app by a bare `admin.endpoints.remove`, which
//! leaves its key file in place. The window started again settles the
//! record at its open, the daemon answers the add `added`, and the new
//! identity is listed again: 47 (a)'s state, where each case begins.
//!
//! What the client asks of the daemon is read by a proxy standing at the
//! admin socket's path ([`AddGate`]), which counts the client's
//! `admin.endpoints.add` requests -- the add a settle sends while the
//! new identity's key file is in place -- and holds each for a while before passing
//! it on, so the settle runs long enough for the window to be read while
//! it runs. Nothing in the client is a seam: the daemon is the shipped
//! one and its answer is its own.
//!
//! What this does NOT prove: 47 (a) as its own case (its state is every
//! case's start, and it is read there: `KeyReplacedBy` on the first
//! identity's page and the new identity listed again, not its Trust
//! page); 47 (b), (g) and (d)'s second half, which need the add's answer
//! lost or the entry kept from the client (item 36's seam, which the
//! shipped binary does not have: `tools/checks/check_shipped_test_hooks.sh`);
//! 47 (c), not written here; in (f), that no settle ran at all: a settle
//! with the key file missing sends no add and ends as no settle leaves
//! the page, so the gate's count of adds and the page cannot tell it (a
//! list moment made to owe it was not caught); a screen reader's own
//! reading of the lines; `KeyCannotShare` and `KeyCannotShareOff`, which
//! are not read here.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::{UnixListener, UnixStream};

use interweave_human_store::identity_key::{self, FilesystemCustody};
use interweave_human_ui_model::UiText;
use interweave_local_client_api::{
    AdminCapability, AdminPort as _, EndpointAddChange, EndpointRemoveChange,
};
use interweave_transport_api::EndpointId;

use crate::a11y::{Bus, Element, Window, describe};
use crate::common::{Daemon, Home, PATIENCE, human};
use crate::display;
use crate::harness::AdminOpen as _;
use crate::harness::{self as human_app, App, until_lease_of};
use crate::removing::{button, named, open_overflow, press, text};
use crate::replacing_first::{
    MOST_TABS, NAME, OFF, filled, first_alone, records, replace_first, tab_to, until_focused,
    window_of,
};
use crate::turning_off::{until_views, view};

/// The third identity's alias, its name in the window.
const THIRD: &str = "carla";

/// How long the gate holds each add once a case asks it to: longer than
/// the defects this suite was written for took to show (an Undo shown
/// for about half a second, focus lost about 1.4 s after the press), so
/// the window is read while the settle runs for longer than either.
const HELD: Duration = Duration::from_secs(3);

/// How long a snackbar stays up at the least (ui-slint's
/// `SNACKBAR_MIN_MS`), the window's own setting on the test display.
const SNACKBAR_UP: Duration = Duration::from_secs(6);

/// The `admin.endpoints.add` method.
const ADD: &str = "admin.endpoints.add";

/// The `admin.endpoints.list` method.
const LIST: &str = "admin.endpoints.list";

/// Every request the gate passed: the process that sent it, and its
/// method.
type Asked = Arc<Mutex<Vec<(Option<i32>, String)>>>;

/// A proxy standing at the daemon's admin socket path: the daemon's
/// socket moves aside and every connection to the path is passed through
/// to it, every request recorded with the process that sent it, and an
/// `admin.endpoints.add` held for [`AddGate::hold`]'s time before it
/// goes on. The IPC frame is a four-byte big-endian length and that many
/// bytes of JSON, so the proxy passes whole frames.
struct AddGate {
    asked: Asked,
    hold_ms: Arc<AtomicU64>,
}

impl AddGate {
    fn install(socket: &std::path::Path) -> Self {
        let real = std::path::PathBuf::from(format!("{}.real", socket.display()));
        std::fs::rename(socket, &real).expect("the daemon's socket moves aside");
        let listener = UnixListener::bind(socket).expect("the gate listens at the path");
        let asked = Arc::new(Mutex::new(Vec::new()));
        let hold_ms = Arc::new(AtomicU64::new(0));
        let (record, hold) = (Arc::clone(&asked), Arc::clone(&hold_ms));
        tokio::spawn(async move {
            while let Ok((from, _)) = listener.accept().await {
                let pid = from.peer_cred().ok().and_then(|c| c.pid());
                let (record, hold, real) = (Arc::clone(&record), Arc::clone(&hold), real.clone());
                tokio::spawn(async move {
                    let Ok(to) = UnixStream::connect(&real).await else {
                        return;
                    };
                    pass(from, to, pid, record, hold).await;
                });
            }
        });
        Self { asked, hold_ms }
    }

    /// Hold each add from now on for `held`.
    fn hold(&self, held: Duration) {
        let ms = u64::try_from(held.as_millis()).expect("a short hold");
        self.hold_ms.store(ms, Ordering::SeqCst);
    }

    /// How many `method` requests processes other than this test's sent.
    fn count(&self, method: &str) -> usize {
        let me = i32::try_from(std::process::id()).expect("a pid");
        self.asked
            .lock()
            .expect("the record")
            .iter()
            .filter(|(pid, m)| *pid != Some(me) && m == method)
            .count()
    }

    /// How many `method` requests process `pid` sent.
    fn count_by(&self, pid: u32, method: &str) -> usize {
        let pid = i32::try_from(pid).expect("a pid");
        self.asked
            .lock()
            .expect("the record")
            .iter()
            .filter(|(p, m)| *p == Some(pid) && m == method)
            .count()
    }

    /// Wait until processes other than this test's sent `count` adds.
    async fn until_adds(&self, count: usize, log: &dyn Fn() -> String) {
        let deadline = tokio::time::Instant::now() + PATIENCE;
        while self.count(ADD) < count {
            assert!(
                tokio::time::Instant::now() < deadline,
                "never {count} adds: {}\n{}",
                self.count(ADD),
                log()
            );
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }
}

/// One connection through the gate, both ways, until either side ends.
async fn pass(
    mut from: UnixStream,
    mut to: UnixStream,
    pid: Option<i32>,
    record: Asked,
    hold: Arc<AtomicU64>,
) {
    let (mut from_read, mut from_write) = from.split();
    let (mut to_read, mut to_write) = to.split();
    let upstream = async {
        let mut pending = Vec::new();
        let mut buffer = [0_u8; 8192];
        'read: loop {
            let n = match from_read.read(&mut buffer).await {
                Ok(0) | Err(_) => break,
                Ok(n) => n,
            };
            pending.extend_from_slice(&buffer[..n]);
            while pending.len() >= 4 {
                let len = usize::try_from(u32::from_be_bytes(
                    pending[..4].try_into().expect("four bytes"),
                ))
                .expect("a length");
                if pending.len() < 4 + len {
                    break;
                }
                let frame: Vec<u8> = pending.drain(..4 + len).collect();
                let method = serde_json::from_slice::<serde_json::Value>(&frame[4..])
                    .ok()
                    .filter(|v| v["type"] == "request")
                    .and_then(|v| v["method"].as_str().map(str::to_owned));
                if let Some(method) = method {
                    let is_add = method == ADD;
                    record.lock().expect("the record").push((pid, method));
                    let ms = hold.load(Ordering::SeqCst);
                    if is_add && ms > 0 {
                        tokio::time::sleep(Duration::from_millis(ms)).await;
                    }
                }
                if to_write.write_all(&frame).await.is_err() {
                    break 'read;
                }
            }
        }
        let _ = to_write.shutdown().await;
    };
    let downstream = async {
        let _ = tokio::io::copy(&mut to_read, &mut from_write).await;
        let _ = from_write.shutdown().await;
    };
    tokio::join!(upstream, downstream);
}

/// Acceptance 47's set-up, the window closed: the first identity replaced
/// as acceptance 46 (k) replaces it, the record's second mark set; a
/// third identity, [`THIRD`], added with a key the human store sealed and
/// made the default; then the new identity's endpoint removed by a bare
/// `admin.endpoints.remove`, its key file left in place.
struct Lacking {
    home: Home,
    daemon: Daemon,
    gate: AddGate,
    new: EndpointId,
    third: EndpointId,
}

async fn lacking(bus: &Bus) -> Lacking {
    let (home, daemon) = first_alone().await;
    let gate = AddGate::install(&home.admin_socket());
    let binding = home.binding();
    let mut app = human_app::start(&home);
    let log = || format!("desktop:\n{}\n{}", app.log(), daemon.log());
    until_lease_of(&binding, &human(), true, &app).await;
    let window = window_of(bus, &app, &log).await;
    let new = replace_first(&home, &app, &window, &log).await;
    drop(window);
    assert!(app.running(), "{}", app.report());
    assert!(app.terminate().success(), "{}", app.log());
    let adds = gate.count(ADD);

    let third = identity_key::create(&home.paths, &FilesystemCustody)
        .expect("a key sealed")
        .endpoint()
        .clone();
    let admin = binding.admin_port(&[AdminCapability::Endpoints]).await;
    assert_eq!(
        admin
            .add_endpoint(
                interweave_profile_config::endpoint_key::key_file_name(&third),
                THIRD.to_owned(),
                vec!["human-client".to_owned()],
            )
            .await
            .expect("admin.endpoints.add"),
        EndpointAddChange::Added(third.clone()),
        "the third added"
    );
    admin
        .set_default_endpoint(Some(third.clone()))
        .await
        .expect("admin.endpoints.set_default");
    drop(admin);
    remove_outside(&home, &new).await;
    assert!(
        identity_key::key_path(&home.paths, &new).exists(),
        "the premise: the new identity's key file is left in place"
    );
    assert_eq!(
        records(&home),
        [(human().as_str().to_owned(), new.as_str().to_owned(), true)],
        "the premise: the record, its second mark set"
    );
    assert_eq!(
        gate.count(ADD),
        adds,
        "the premise: the client added nothing"
    );
    Lacking {
        home,
        daemon,
        gate,
        new,
        third,
    }
}

/// `id`'s endpoint removed outside the app: a bare
/// `admin.endpoints.remove`, which the daemon answers removed, and then
/// lists `id` no more.
async fn remove_outside(home: &Home, id: &EndpointId) {
    let admin = home
        .binding()
        .admin_port(&[AdminCapability::Endpoints])
        .await;
    let change = admin
        .remove_endpoint(id.clone())
        .await
        .expect("admin.endpoints.remove");
    assert!(
        matches!(change, EndpointRemoveChange::Removed { .. }),
        "removed: {change:?}"
    );
    drop(admin);
    until_views(
        home,
        "the new identity unlisted",
        |v| v.iter().all(|r| &r.endpoint != id),
        &|| String::new(),
    )
    .await;
}

/// 47 (a)'s state: the window started over [`lacking`]'s profile, the
/// settle at its open answered `added` -- one add more through the gate,
/// the new identity listed again, enabled and leased -- and the first
/// identity's page open from Your identities, its row read as off,
/// `KeyReplacedBy` on it.
async fn open_a<'b>(bus: &'b Bus, s: &Lacking, app: &App, log: &dyn Fn() -> String) -> Window<'b> {
    let adds = s.gate.count(ADD);
    let binding = s.home.binding();
    s.gate.until_adds(adds + 1, log).await;
    let views = until_views(
        &s.home,
        "the new identity listed again",
        |v| v.iter().any(|r| r.endpoint == s.new),
        log,
    )
    .await;
    assert!(view(&views, &s.new).enabled, "{views:?}");
    assert!(view(&views, &s.third).default, "{views:?}");
    until_lease_of(&binding, &s.third, true, app).await;
    until_lease_of(&binding, &s.new, true, app).await;
    let window = window_of(bus, app, log).await;
    open_first(&window, log).await;
    window
}

/// Your identities, then the first identity's row, read as off: its page,
/// `KeyReplacedBy` on it.
async fn open_first(window: &Window<'_>, log: &dyn Fn() -> String) {
    press(window, "App options", button(text(UiText::AppOptions)), log).await;
    press(
        window,
        "Your identities",
        named(text(UiText::IdentitiesTitle)),
        log,
    )
    .await;
    let first_row = window
        .until(
            "the first identity's row, off",
            |e: &Element| e.role == "button" && e.name == NAME && e.description.contains(OFF),
            log,
        )
        .await;
    window.activate(&first_row, "click").await;
    tab_to(window, filled(UiText::KeyReplacedBy), log).await;
}

/// Whether the snackbar shows `ConfirmIdentityOff`: its line, which the
/// tree reads after the page's back arrow, as the snackbar is drawn over
/// the page. The window's live region, read before the panes, holds the
/// same words for as long as nothing else is announced, so a line read
/// before the back arrow is not the snackbar.
fn snackbar_off(tree: &[Element]) -> bool {
    tree.iter()
        .skip_while(|e| !button(text(UiText::BackToIdentities))(e))
        .any(|e| e.name.ends_with("\u{2069} is now turned off"))
}

/// What the window showed while a settle was watched.
#[derive(Debug, Default)]
struct Watched {
    /// Reads of the tree made.
    reads: usize,
    /// Reads whose snackbar showed `ConfirmIdentityOff`.
    snackbar: usize,
    /// Reads that held the snackbar's Undo.
    undo: usize,
    /// Reads that held `KeyReplacing`.
    replacing: usize,
    /// The read `KeyReplacing` first showed at.
    first_replacing: Option<usize>,
    /// Reads from that one on that held Undo, and the snackbar.
    undo_from_replacing: usize,
    snackbar_from_replacing: usize,
    /// When the first read without Undo was made.
    undo_gone: Option<tokio::time::Instant>,
    /// Whether the page was scrolled to its end since the add was sent.
    scrolled: bool,
}

/// A point of the window over the card page, where the wheel scrolls it.
const PAGE: (i32, i32) = (590, 300);

/// The page scrolled to its end by the wheel, as a person scrolls it:
/// the block grows by the progress line as a settle starts, below the
/// view the page was left at, and the tree leaves out what is clipped.
/// A wheel moves no focus.
fn scroll_to_end(pid: u32) {
    display::Hand::new().wheel_down(pid, PAGE.0, PAGE.1, 10);
}

/// Watch the window from a Turn off's press, or from a removal and a
/// reconnection, until the settle the gate holds has ended: its add sent
/// (`adds` in all), `KeyReplacing` seen and gone, `KeyReplacedBy` shown,
/// and at least `least` gone by. Every read asserts that the overflow
/// button `options` holds the keyboard focus, its node the one read
/// before the watch (a button drawn anew is a focus lost).
async fn watch(
    window: &Window<'_>,
    pid: u32,
    gate: &AddGate,
    adds: usize,
    options: &Element,
    least: Duration,
    log: &dyn Fn() -> String,
) -> Watched {
    let started = tokio::time::Instant::now();
    let deadline = started + PATIENCE;
    let mut w = Watched::default();
    scroll_to_end(pid);
    loop {
        // Focus first, the cheaper ask, so a fall between two reads of the
        // whole tree is seen as soon as it can be.
        let focused = window.focused_now(options).await;
        let tree = window.read().await;
        w.reads += 1;
        assert_eq!(
            focused,
            Some(true),
            "focus left the overflow button {:?} into the watch (read {}): {:?}\n{}\n{}",
            started.elapsed(),
            w.reads,
            w,
            describe(&tree),
            log()
        );
        let undo = tree.iter().any(button(text(UiText::Undo)));
        let snackbar = snackbar_off(&tree);
        let replacing = tree.iter().any(filled(UiText::KeyReplacing));
        w.snackbar += usize::from(snackbar);
        w.undo += usize::from(undo);
        if !undo && w.undo_gone.is_none() {
            w.undo_gone = Some(tokio::time::Instant::now());
        }
        if replacing {
            w.first_replacing.get_or_insert(w.reads);
            w.replacing += 1;
        }
        if w.first_replacing.is_some() {
            w.undo_from_replacing += usize::from(undo);
            w.snackbar_from_replacing += usize::from(snackbar);
        }
        if !w.scrolled && gate.count(ADD) >= adds {
            scroll_to_end(pid);
            w.scrolled = true;
        }
        // Ended only once `KeyReplacing` was seen and is gone: a read made
        // as the add reaches the gate can precede the line.
        let ended = gate.count(ADD) >= adds
            && w.replacing > 0
            && !replacing
            && tree.iter().any(filled(UiText::KeyReplacedBy));
        if ended && started.elapsed() >= least {
            return w;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "the settle never ended: {} adds of {adds}; {w:?}\n{}\n{}",
            gate.count(ADD),
            describe(&tree),
            log()
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// The overflow's Turn on chosen: `ConfirmIdentityOn`, and the first
/// identity leased again.
async fn turn_on(window: &Window<'_>, home: &Home, app: &App, log: &dyn Fn() -> String) {
    open_overflow(window, UiText::TurnOnIdentity, log).await;
    press(
        window,
        "Turn on this identity",
        named(text(UiText::TurnOnIdentity)),
        log,
    )
    .await;
    window
        .until(
            "ConfirmIdentityOn",
            |e: &Element| e.name.ends_with("\u{2069} is now turned on"),
            log,
        )
        .await;
    until_lease_of(&home.binding(), &human(), true, app).await;
}

/// The overflow's Turn off chosen.
async fn turn_off(window: &Window<'_>, log: &dyn Fn() -> String) {
    open_overflow(window, UiText::TurnOffIdentity, log).await;
    press(
        window,
        "Turn off this identity",
        named(text(UiText::TurnOffIdentity)),
        log,
    )
    .await;
}

/// The page's overflow button, as read now.
async fn options(window: &Window<'_>, log: &dyn Fn() -> String) -> Element {
    window
        .until(
            "the overflow button",
            button(text(UiText::IdentityOptions)),
            log,
        )
        .await
}

/// After a settle ended `added`: the daemon lists the new identity again,
/// enabled, the first identity disabled, the default unchanged; the
/// record and its second mark kept; no key minted.
async fn after_added(s: &Lacking, sealed: usize, log: &dyn Fn() -> String) {
    let views = until_views(
        &s.home,
        "the new identity listed again, the first off",
        |v| {
            v.iter().any(|r| r.endpoint == s.new && r.enabled)
                && v.iter().any(|r| r.endpoint == human() && !r.enabled)
        },
        log,
    )
    .await;
    assert!(view(&views, &s.third).default, "{views:?}");
    assert_eq!(
        records(&s.home),
        [(human().as_str().to_owned(), s.new.as_str().to_owned(), true)],
        "the record kept, its second mark set"
    );
    assert_eq!(
        identity_key::sealed(&s.home.paths).expect("the keys").len(),
        sealed,
        "no key minted"
    );
}

/// Acceptance 47 (d), its first run, against the shipped daemon: from
/// (a)'s state, Turn on chosen on the first identity; the new identity's
/// endpoint removed outside the app while the window runs; Turn off
/// chosen. The Turn off's end is a list moment that settles the record:
/// `ConfirmIdentityOff` shows and no read of the window ever holds Undo,
/// `KeyReplacing` shows while the gate holds the settle's add, the
/// keyboard focus is on the overflow button at every read from the
/// press until the settle has ended and at least [`HELD`] past the press,
/// and the page then shows `KeyReplacedBy`, with Turn on offered, which
/// turns the identity on. The gate counts one add for the removal; the
/// daemon lists the new identity again and the first off, the record
/// keeps its second mark. Observables: the AT-SPI tree and the focused
/// state of the button's node, read back to back (about every 300 ms on
/// the test display); the gate's count; the daemon's endpoint list.
/// Mutations seen to fail it: ui-model's `change_ended` without its
/// `ReplacedBySettling` clause (Undo read through the settle), and
/// app-core's `start_settle` telling a marked record's settle `Running`
/// (focus off the overflow button about 1.3 s into the watch).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_turn_off_whose_end_settles_shows_no_undo_and_keeps_focus_on_the_overflow() {
    let _focus = display::exclusive().await;
    let bus = Bus::connect().await;
    let mut s = lacking(&bus).await;
    let mut app = human_app::start(&s.home);
    let daemon = &s.daemon;
    let log = || format!("desktop:\n{}\n{}", app.log(), daemon.log());
    let window = open_a(&bus, &s, &app, &log).await;
    let sealed = identity_key::sealed(&s.home.paths).expect("the keys").len();

    turn_on(&window, &s.home, &app, &log).await;
    // The Turn on's end is a list moment, which still holds the new
    // identity: its list read is let go before the removal, so the
    // removal is first seen at the Turn off's end.
    tokio::time::sleep(Duration::from_secs(1)).await;
    let adds = s.gate.count(ADD);
    remove_outside(&s.home, &s.new).await;
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert_eq!(
        s.gate.count(ADD),
        adds,
        "the premise: no settle before the Turn off"
    );

    s.gate.hold(HELD);
    let options = options(&window, &log).await;
    turn_off(&window, &log).await;
    until_focused(&window, &options, &log).await;
    let w = watch(
        &window,
        app.child.id(),
        &s.gate,
        adds + 1,
        &options,
        HELD,
        &log,
    )
    .await;
    assert!(w.snackbar > 0, "ConfirmIdentityOff shown: {w:?}");
    assert_eq!(w.undo, 0, "no read held Undo: {w:?}");
    assert!(w.replacing > 0, "KeyReplacing shown while it ran: {w:?}");
    assert_eq!(s.gate.count(ADD), adds + 1, "one add for the removal");
    after_added(&s, sealed, &log).await;

    s.gate.hold(Duration::ZERO);
    turn_on(&window, &s.home, &app, &log).await;
    assert_eq!(s.gate.count(ADD), adds + 1, "the Turn on adds nothing");

    drop(window);
    assert!(app.running(), "{}", app.report());
    assert!(app.terminate().success(), "{}", app.log());
    assert!(s.daemon.terminate().await.success(), "{}", s.daemon.log());
}

/// Acceptance 47 (e), against the shipped daemon: from (a)'s state, Turn
/// on chosen, then Turn off, its end answered while the list holds the
/// new identity, so `ConfirmIdentityOff` shows with Undo. While it shows,
/// the new identity's endpoint is removed outside the app and the third
/// identity's lease revoked by an `admin.endpoints.revoke`: its session
/// is reconnected, a list moment, which settles the record. Undo shows
/// as the watch begins and is gone more than a second before the
/// snackbar's time is up, and no read from `KeyReplacing`'s first holds
/// the snackbar or its Undo (they close as the settle starts); the
/// keyboard focus is on the overflow button at every read, and the page
/// then shows
/// `KeyReplacedBy` with Turn on offered, which turns the identity on.
/// The gate counts one add; the daemon lists the new identity again and
/// the first off. Observables as (d)'s. Mutation seen to fail it:
/// app-core's `start_settle` telling a marked record's settle `Running`
/// (focus off the overflow button as the settle starts).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_settle_at_a_reconnection_withdraws_the_undo_and_keeps_focus_on_the_overflow() {
    let _focus = display::exclusive().await;
    let bus = Bus::connect().await;
    let mut s = lacking(&bus).await;
    let mut app = human_app::start(&s.home);
    let daemon = &s.daemon;
    let log = || format!("desktop:\n{}\n{}", app.log(), daemon.log());
    let window = open_a(&bus, &s, &app, &log).await;
    let sealed = identity_key::sealed(&s.home.paths).expect("the keys").len();

    turn_on(&window, &s.home, &app, &log).await;
    tokio::time::sleep(Duration::from_secs(1)).await;
    let adds = s.gate.count(ADD);
    let options = options(&window, &log).await;
    turn_off(&window, &log).await;
    window
        .until("Turn off's Undo", button(text(UiText::Undo)), &log)
        .await;
    let undo_shown = tokio::time::Instant::now();
    until_focused(&window, &options, &log).await;

    s.gate.hold(HELD);
    remove_outside(&s.home, &s.new).await;
    let admin = s
        .home
        .binding()
        .admin_port(&[AdminCapability::Endpoints])
        .await;
    admin
        .revoke_endpoint(s.third.clone())
        .await
        .expect("admin.endpoints.revoke");
    drop(admin);
    let w = watch(
        &window,
        app.child.id(),
        &s.gate,
        adds + 1,
        &options,
        HELD,
        &log,
    )
    .await;
    assert!(w.replacing > 0, "KeyReplacing shown while it ran: {w:?}");
    // The Undo went before its time ran out: the settle withdrew it.
    assert!(
        w.undo > 0,
        "the premise: Undo showed as the watch began: {w:?}"
    );
    let gone = w.undo_gone.expect("Undo gone");
    assert!(
        gone < undo_shown + SNACKBAR_UP - Duration::from_secs(1),
        "Undo withdrawn {:?} after it showed, before the snackbar's {SNACKBAR_UP:?}: {w:?}",
        gone - undo_shown
    );
    assert!(
        w.undo_from_replacing == 0 && w.snackbar_from_replacing == 0,
        "no snackbar and no Undo from KeyReplacing's first read on: {w:?}"
    );
    assert_eq!(s.gate.count(ADD), adds + 1, "one add for the removal");
    after_added(&s, sealed, &log).await;

    s.gate.hold(Duration::ZERO);
    turn_on(&window, &s.home, &app, &log).await;

    drop(window);
    assert!(app.running(), "{}", app.report());
    assert!(app.terminate().success(), "{}", app.log());
    assert!(s.daemon.terminate().await.success(), "{}", s.daemon.log());
}

/// Acceptance 47 (f), against the shipped daemon: from (a)'s state, the
/// window closed, the new identity's key file deleted, the window started
/// again. The list holds the new identity, so no settle runs: the gate
/// sees the client read the endpoint list and send no add, through the
/// start, the first identity's page and the new identity's page and its
/// dialog. The first identity's page shows `KeyReplacedBy` and, Tabbed
/// round, no Replace; the new identity's page shows `KeyMissing`, Tabbed
/// round no `KeyReplaceNewRemove`, and Replace, which opens §5.2's dialog
/// (`KeyReplaceTitle`) with focus on Cancel; Cancel closes it, focus back
/// on Replace, and no key is minted. Observables: the AT-SPI tree and
/// focus, the gate's counts of `admin.endpoints.list` and
/// `admin.endpoints.add`, the sealed key files. Mutation seen to fail
/// it: ui-model's `ReplaceStanding::new_identity` naming a marked
/// record's new identity (`KeyReplaceNewRemove` on its page). Not
/// caught: app-core's list moment owing the settle while the list holds
/// the new identity -- the settle finds the key missing, sends no add
/// and ends `ReplacedBy`, so neither the gate nor the page tells it ran.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_listed_new_identity_without_its_key_is_not_settled_and_offers_replace() {
    let _focus = display::exclusive().await;
    let bus = Bus::connect().await;
    let mut s = lacking(&bus).await;
    let mut app = human_app::start(&s.home);
    {
        let daemon = &s.daemon;
        let log = || format!("desktop:\n{}\n{}", app.log(), daemon.log());
        let window = open_a(&bus, &s, &app, &log).await;
        drop(window);
    }
    assert!(app.running(), "{}", app.report());
    assert!(app.terminate().success(), "{}", app.log());
    let adds = s.gate.count(ADD);
    std::fs::remove_file(identity_key::key_path(&s.home.paths, &s.new))
        .expect("the new identity's key file deleted");
    let sealed = identity_key::sealed(&s.home.paths).expect("the keys").len();

    let mut app = human_app::start(&s.home);
    let daemon = &s.daemon;
    let log = || format!("desktop:\n{}\n{}", app.log(), daemon.log());
    let binding = s.home.binding();
    until_lease_of(&binding, &s.third, true, &app).await;
    let window = window_of(&bus, &app, &log).await;
    open_first(&window, &log).await;
    // Tab round the first identity's page: no Replace.
    for _ in 0..MOST_TABS {
        let tree = window.read().await;
        assert!(
            !tree.iter().any(named(text(UiText::KeyReplace))),
            "no Replace on the first identity's page\n{}",
            describe(&tree)
        );
        display::tab();
        tokio::time::sleep(Duration::from_millis(150)).await;
    }

    // The new identity's page: its row is the one named as the card is,
    // not read as off.
    press(
        &window,
        "back",
        button(text(UiText::BackToIdentities)),
        &log,
    )
    .await;
    let new_row = window
        .until(
            "the new identity's row",
            |e: &Element| e.role == "button" && e.name == NAME && !e.description.contains(OFF),
            &log,
        )
        .await;
    window.activate(&new_row, "click").await;
    window
        .until("KeyMissing", named(text(UiText::KeyMissing)), &log)
        .await;
    for _ in 0..MOST_TABS {
        let tree = window.read().await;
        assert!(
            !tree.iter().any(filled(UiText::KeyReplaceNewRemove))
                && !tree.iter().any(filled(UiText::KeyReplacedBy)),
            "no KeyReplaceNewRemove on the new identity's page\n{}",
            describe(&tree)
        );
        display::tab();
        tokio::time::sleep(Duration::from_millis(150)).await;
    }
    let replace = tab_to(&window, button(text(UiText::KeyReplace)), &log).await;
    window.activate(&replace, "click").await;
    window
        .until("KeyReplaceTitle", filled(UiText::KeyReplaceTitle), &log)
        .await;
    let cancel = window
        .until("the dialog's Cancel", button(text(UiText::Cancel)), &log)
        .await;
    until_focused(&window, &cancel, &log).await;
    window.activate(&cancel, "click").await;
    let replace = window
        .until("Replace again", button(text(UiText::KeyReplace)), &log)
        .await;
    until_focused(&window, &replace, &log).await;

    let pid = app.child.id();
    assert!(
        s.gate.count_by(pid, LIST) > 0,
        "control: the client read the endpoint list"
    );
    assert_eq!(s.gate.count(ADD), adds, "no settle: no add");
    assert_eq!(
        identity_key::sealed(&s.home.paths).expect("the keys").len(),
        sealed,
        "no key minted"
    );
    assert_eq!(
        records(&s.home),
        [(human().as_str().to_owned(), s.new.as_str().to_owned(), true)],
        "the record kept, its second mark set"
    );

    drop(window);
    assert!(app.running(), "{}", app.report());
    assert!(app.terminate().success(), "{}", app.log());
    assert!(s.daemon.terminate().await.success(), "{}", s.daemon.log());
}
