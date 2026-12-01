// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The Stage 22 migration notice on the desktop, in a real window over a
//! real store migrated from schema v13
//! (design/2026-11-19-stage22-migration-notice.md section 9): acceptance
//! 2, 5, 6 and 7 -- the banner at each open until OK with focus on its
//! Details, again after a kill, Escape changing nothing, gone with its
//! row after OK -- and 9's first run, through the j136 hook: the open
//! store made to refuse writes while the dialog is open.
//!
//! Both cases are ignored in the suite's run, which starts the shipped
//! binary: they need the hooked build below, named by [`HOOKED`], and a
//! display (`tools/ci/with_display.sh`). With [`SHOTS`] set they leave
//! pictures of the display at each step.
//!
//! The client is a test build of `human-desktop` with its `ui-trace` and
//! `test-hooks` features, named by [`HOOKED`]: the trace says the notice
//! drawn and where focus is (`apps/human-desktop/src/trace.rs`), and
//! SIGUSR1 makes the open store refuse writes
//! (`apps/human-desktop/src/refuse_writes.rs`). Keys are a person's, sent
//! through XTEST ([`Hand`]). The store's row is read by query, read-only
//! under its key, while the client runs.
//!
//! What this does NOT prove: the shipped build, which has neither
//! feature; what a screen reader says (the trace names the focused
//! control, not its words: ui-slint's `tests/migrated.rs` holds the
//! tree's words and order); a frame drawn; Android's half of each item.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use interweave_android_e2e_tests::screen;

use crate::common::{Home, PATIENCE};
use crate::display::{self, ESCAPE, Hand, RETURN};
use crate::harness::{self as app, App, until_lease};
use crate::world::{app_conn, two_daemons};

#[allow(dead_code, unused_imports, clippy::all, clippy::pedantic)]
#[path = "../../../../crates/human/store/tests/common/mod.rs"]
mod store_common;

/// The variable naming the hooked client: `human-desktop` built with its
/// `ui-trace` and `test-hooks` features.
const HOOKED: &str = "INTERWEAVE_HOOKED_DESKTOP";

/// The store's row of what v14 discarded (`schema.rs`'s `V14_DISCARDED`,
/// crate-private there). A rename fails the first case at its first
/// query, "the row, until OK", never passes it.
const ROW: &str = "v14_discarded";

fn hooked_binary() -> PathBuf {
    let bin = std::env::var_os(HOOKED).map_or_else(
        || {
            panic!(
                "{HOOKED} is not set: build the hooked client with `cargo build \
                 -p interweave-human-desktop --features ui-trace,test-hooks \
                 --target-dir target/hooked` and name target/hooked/debug/human-desktop"
            )
        },
        PathBuf::from,
    );
    assert!(
        bin.is_file(),
        "{HOOKED} names {}, which is no file",
        bin.display()
    );
    bin
}

/// The variable naming a directory for pictures of the display, taken
/// when set, for a person to look at what the case drove; unset, none.
const SHOTS: &str = "INTERWEAVE_MIGRATED_SHOTS";

/// The whole test display as `<SHOTS>/<name>.png`, by `ImageMagick`'s
/// `import`, when [`SHOTS`] is set.
fn shot(name: &str) {
    if let Some(dir) = std::env::var_os(SHOTS) {
        // The trace line comes before the frame that shows it.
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

/// Whether the store under `home` holds the migration's row, read-only.
fn row_present(home: &Home) -> bool {
    let conn = app_conn(home);
    let n: i64 = conn
        .query_row("SELECT COUNT(*) FROM settings WHERE key = ?1", [ROW], |r| {
            r.get(0)
        })
        .expect("a count");
    n == 1
}

/// The store under `home`, which this build made, put back to schema v13
/// holding what v14 discards and counts: two pending rows never
/// attempted, one attempted, and an unread message, all with a peer whose
/// card nobody accepted -- as app-core's `tests/migrated.rs` builds it.
/// The client must be stopped.
fn back_to_v13_with_discards(home: &Home) {
    let conn = interweave_human_store::at_rest::open_writable_for_tests(
        &home.paths,
        &interweave_human_store::key_custody::FilesystemCustody,
    )
    .expect("the store, writable under its key");
    conn.execute_batch(store_common::UNDO_V14)
        .expect("back to v13");
    let peer = interweave_test_support::endpoint_keys::endpoint_id("node-p")
        .as_str()
        .to_owned();
    for (serial, created, attempts) in [(1, 1, 0), (4, 4, 0), (2, 2, 2)] {
        conn.execute(
            "INSERT INTO pending_outbound
                 (app_message_id, transport_message_id, destination_peer,
                  destination_endpoint, channel_id, payload, created_at, attempts)
             VALUES (?1, randomblob(16), ?2, 'stranger', NULL, x'01', ?3, ?4)",
            rusqlite::params![format!("{serial:032x}"), peer, created, attempts],
        )
        .expect("a pending row");
    }
    conn.execute(
        "INSERT INTO unread_inbound
             (app_message_id, source_peer, source_endpoint, channel_id, payload,
              received_at, kind)
         VALUES (?1, ?2, 'stranger', NULL, x'7b7d', 3, 'text')",
        rusqlite::params![format!("{:032x}", 3), peer],
    )
    .expect("an unread row");
}

/// The hooked client on `home`, its window holding the display's focus.
async fn open(home: &Home, binary: &std::path::Path) -> App {
    let client = app::start_binary(binary, home, &[]);
    until_lease(&home.binding(), true, &client).await;
    display::focus(client.child.id(), || client.log()).await;
    client
}

/// Wait until `client`'s log after byte `mark` holds the trace line
/// `line`; returns the byte after it.
async fn until_said(client: &App, mark: usize, line: &str) -> usize {
    let want = format!("{}{line}", screen::TRACE);
    let deadline = Instant::now() + PATIENCE;
    loop {
        let log = client.log();
        if let Some(at) = log.get(mark..).and_then(|rest| rest.find(&want)) {
            return mark + at + want.len();
        }
        assert!(Instant::now() < deadline, "never said {want:?}:\n{log}");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

/// The last focus the trace said after byte `mark`.
fn last_focus(client: &App, mark: usize) -> Option<String> {
    let said = format!("{}focus=", screen::TRACE);
    let log = client.log();
    log.get(mark..)?
        .lines()
        .rev()
        .find_map(|l| Some(l.split_at(l.find(&said)? + said.len()).1.trim().to_owned()))
}

/// A person's key, then the trace's focus line it leads to.
async fn key_to(client: &App, hand: &Hand, keysym: u32, focus: &str) -> usize {
    let mark = client.log().len();
    tokio::task::block_in_place(|| hand.key(keysym));
    until_said(client, mark, &format!("focus={focus}")).await
}

/// A store migrated with discards and the client opened on it, ready.
async fn migrated_world() -> (crate::world::World, PathBuf) {
    let binary = hooked_binary();
    let world = two_daemons().await;
    // A first run makes the store at this build's schema.
    let mut first = app::start_binary(&binary, &world.a, &[]);
    until_lease(&world.a.binding(), true, &first).await;
    assert!(first.terminate().success(), "{}", first.log());
    back_to_v13_with_discards(&world.a);
    (world, binary)
}

/// Acceptance 2, 5, 6 and 7 on a real window: the open shows the banner
/// with focus on Details and the row is there; a kill and an open show it
/// again; Return opens the dialog on OK, Escape closes it back on Details
/// with the row kept; Return, Return acknowledges -- focus on Chats'
/// heading, the row gone -- and the next open shows no banner.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "a hooked build: INTERWEAVE_HOOKED_DESKTOP names it (see hooked_binary)"]
async fn the_banner_shows_at_each_open_until_ok_deletes_the_row() {
    let _focus = display::exclusive().await;
    let (world, binary) = migrated_world().await;
    let hand = Hand::new();

    let mut client = open(&world.a, &binary).await;
    until_said(&client, 0, "notice=migrated").await;
    until_said(&client, 0, "focus=migrated-details").await;
    assert!(row_present(&world.a), "the row, until OK");
    client.kill();

    let mut client = open(&world.a, &binary).await;
    until_said(&client, 0, "notice=migrated").await;
    until_said(&client, 0, "focus=migrated-details").await;
    shot("banner-details-focused");

    key_to(&client, &hand, RETURN, "migrated-ok").await;
    shot("dialog-open");
    key_to(&client, &hand, ESCAPE, "migrated-details").await;
    assert!(row_present(&world.a), "Escape keeps the row");
    key_to(&client, &hand, RETURN, "migrated-ok").await;

    key_to(&client, &hand, RETURN, "conversations-heading").await;
    let deadline = Instant::now() + PATIENCE;
    while row_present(&world.a) {
        assert!(
            Instant::now() < deadline,
            "OK deletes the row: {}",
            client.log()
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(client.terminate().success(), "{}", client.log());

    let mut client = open(&world.a, &binary).await;
    // The lease is held once the start is applied, which carries the row
    // when there is one; a few renders past it, still no banner.
    tokio::time::sleep(Duration::from_secs(2)).await;
    let log = client.log();
    assert!(
        !log.contains(&format!("{}notice=migrated", screen::TRACE)),
        "no banner after OK:\n{log}"
    );
    assert!(client.terminate().success(), "{}", client.log());
}

/// Acceptance 9's first run: with the dialog open, SIGUSR1 makes the open
/// store refuse writes; storage degraded takes the slot under the dialog,
/// whose OK keeps focus; OK closes it with focus on that notice; the row
/// stays (the delete was refused); and a healthy open shows the banner
/// again.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "a hooked build: INTERWEAVE_HOOKED_DESKTOP names it (see hooked_binary)"]
async fn a_store_refusing_writes_under_the_dialog_keeps_the_row() {
    let _focus = display::exclusive().await;
    let (world, binary) = migrated_world().await;
    let hand = Hand::new();

    let client = open(&world.a, &binary).await;
    until_said(&client, 0, "focus=migrated-details").await;
    let mark = key_to(&client, &hand, RETURN, "migrated-ok").await;

    client.send("USR1");
    until_said(&client, mark, "notice=storage-degraded").await;
    shot("9-degraded-under-dialog");
    assert!(
        client
            .log()
            .contains("test-hooks: the store now refuses writes"),
        "the hook answered: {}",
        client.log()
    );
    assert_eq!(
        last_focus(&client, mark).as_deref(),
        None,
        "focus did not move off OK"
    );

    key_to(&client, &hand, RETURN, "notice").await;
    shot("9-ok-focus-on-notice");
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert!(row_present(&world.a), "the refused delete leaves the row");
    let mut client = client;
    assert!(client.terminate().success(), "{}", client.log());

    let mut client = open(&world.a, &binary).await;
    until_said(&client, 0, "notice=migrated").await;
    assert!(client.terminate().success(), "{}", client.log());
}
