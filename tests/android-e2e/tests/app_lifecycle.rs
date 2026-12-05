// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! Two Platform-tests lines of plan §20 on a device, through the app
//! itself rather than the cases' runner: the app's own `MainActivity`
//! and `NetworkService`, started by `am start` on a profile the cases'
//! `provision` wrote, with D, a desktop daemon on this host, as its one
//! trusted peer over adb's reversed port.
//!
//! - `an_arrival_while_no_window_has_focus_posts_a_count_notice`: with
//!   the notification shade over the window, a message D sends is posted
//!   as the `messages` channel's notice, its count and never its text;
//!   the window taking focus back withdraws it
//!   (`human-client-android.md`, "Notifications").
//! - `a_process_death_restarts_the_service_into_the_same_store`: a
//!   message committed unread, then the process crashed; the platform
//!   restarts the service with no person present, its runtime takes a
//!   second message from D, and the store holds both unread. The
//!   example's profile is `stay-reachable`, so the restart is the
//!   foreground service's (`device-runs/2026-10-20-gate-b.md` ran it by
//!   hand). `ActivityManager` lengthens the restart delay of a service
//!   that crashed minutes before, past `PATIENCE`: a rerun waits a few
//!   minutes after the last (seen on the A40, 2026-10-22).
//!
//! Device only (`#[ignore]`d): the line is the platform's, and the host
//! stand-in has no notification manager and no process to kill. Run as
//! `src/adb.rs` says, after `installDebug installDebugAndroidTest`. Each
//! case writes the app's profile, so it is for a phone whose data may be
//! replaced (`pm clear` first on one with a user-presence profile, whose
//! seed no instrumentation can unwrap).
//!
//! What this does NOT prove: a radio network (adb's reversed port
//! carries D), the person's view of the notice (its text is read from
//! `dumpsys notification`, not seen), and, under API 33, the
//! `POST_NOTIFICATIONS` grant, which those levels do not have.

#![cfg(target_os = "linux")]
#![allow(clippy::expect_used, clippy::panic)]

use std::os::unix::fs::PermissionsExt as _;
use std::time::{Duration, Instant};

use interweave_android_e2e_cases::{
    Recording, StoreUnreadArgs, Tap, cases, chat_text, desktop_message_id, keys, unread_ids,
};
use interweave_android_e2e_tests::adb::{AdbDevice, PACKAGE};
use interweave_android_e2e_tests::platform::{self, app_pid, dump, sdk, shell};
use interweave_android_e2e_tests::{Desktop, Device, PATIENCE, PROFILE, free_port, human};
use interweave_human_chat_protocol::{HumanChatV2, MessageKind};
use interweave_human_store::{HumanStore, StoreOptions};
use interweave_human_transport_client::{
    ClientConfig, ClientEvent, Destination, OutboundStatus, SessionState, TransportClient,
};
use interweave_human_ui_model::{UiText, placeholder_en};
use interweave_ipc_client::IpcBinding;
use interweave_test_support::e2e;
use interweave_transport_api::{MAX_PAYLOAD_BYTES, TransportIdentity};
use serde_json::Value;

/// Where an `embedded-android` profile listens: a wildcard only.
const WILDCARD: &str = "/ip4/0.0.0.0/tcp/0";

/// The app's notices of waiting messages: `NetworkService.kt`'s
/// `MESSAGES_ID` on its `MESSAGES_CHANNEL`. One post is two records under
/// that id, told apart by their tag: a child for each identity with news
/// (its tag the identity's key) and the group's summary, tagged
/// `SUMMARY_TAG`.
const NOTICE_ID: &str = "id=2 ";
const NOTICE_CHANNEL: &str = "channel=messages";
const SUMMARY_TAG: &str = "summary";

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "needs a device with the app's androidTest build: ANDROID_SERIAL and INTERWEAVE_ANDROID_INSTRUMENTATION (src/adb.rs); one phone, so --test-threads 1"]
async fn an_arrival_while_no_window_has_focus_posts_a_count_notice() {
    let (mut phone, d, mut side) = started().await;
    let log = || format!("D:\n{}\nphone:\n{}", d.log(), phone.log());

    let shade = Shade::open();
    until(&log, "the window giving up focus", || !app_focused());
    assert!(notice().is_none(), "control: no notice before the arrival");

    let text = chat_text(1, "D", false);
    side.send(&phone.peer(), 1, &text).await;
    side.until_accepted(&log, 1).await;
    let posted = until_some(&log, "the identity's notice posted", child_notice);
    let summary = until_some(&log, "the group's summary posted", summary_notice);
    assert!(
        posted.contains(NOTICE_CHANNEL),
        "the messages channel: {posted}"
    );
    // The dump carries the notices' words, so their absence below is
    // read, not assumed.
    let title = placeholder_en::text(UiText::NewMessage);
    assert!(
        posted.contains(&format!("android.title=String ({title})")),
        "the child's count title, {title:?}, in the dump: {posted}"
    );
    // The summary is the lock screen's one entry: the public text, with
    // no count and no identity's name.
    let public = placeholder_en::text(UiText::MessagesChannel);
    assert!(
        summary.contains(&format!("android.title=String ({public})")),
        "the summary's public text, {public:?}, in the dump: {summary}"
    );
    assert!(
        !summary.contains(&format!("android.title=String ({title})"))
            && !summary.contains("android.title=String (New messages:")
            && !summary.contains("android.subText=String ("),
        "the summary carries no count and no name: {summary}"
    );
    for record in [&posted, &summary] {
        assert!(
            !record.contains(&text) && !record.contains("from **D**"),
            "a count, never the text: {record}"
        );
    }

    // The window back in front: what waited is read there, and the
    // notice goes.
    drop(shade);
    until(&log, "the window taking focus back", app_focused);
    until(&log, "the notice withdrawn", || notice().is_none());
    phone.stop();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "needs a device with the app's androidTest build: ANDROID_SERIAL and INTERWEAVE_ANDROID_INSTRUMENTATION (src/adb.rs); one phone, so --test-threads 1"]
async fn a_process_death_restarts_the_service_into_the_same_store() {
    let (mut phone, d, mut side) = started().await;
    let log = || format!("D:\n{}\nphone:\n{}", d.log(), phone.log());

    // Committed unread: posted only after the commit.
    shell(&["input", "keyevent", "KEYCODE_HOME"]);
    until(&log, "the window leaving", || !app_focused());
    side.send(&phone.peer(), 1, &chat_text(1, "D", false)).await;
    side.until_accepted(&log, 1).await;
    until_some(&log, "the first notice", notice);
    // The first process's notice withdrawn before the crash, by the window
    // taking focus (it reads nothing: the list shows, no conversation),
    // so a notice after the restart can only be the new process's: a
    // crash runs no cancel, and a notice the platform kept would satisfy
    // the wait below.
    launch();
    until(&log, "the window in front again", app_focused);
    until(&log, "the first notice withdrawn", || notice().is_none());
    shell(&["input", "keyevent", "KEYCODE_HOME"]);
    until(&log, "the window leaving again", || !app_focused());

    let before = app_pid().expect("the app's process");
    shell(&["am", "crash", PACKAGE]);
    let after = until_some(&log, "the service restarted in a new process", || {
        app_pid().filter(|p| *p != before)
    });

    side.send(&phone.peer(), 2, &chat_text(2, "D", false)).await;
    side.until_accepted(&log, 2).await;
    until_some(&log, "the restarted process's notice", notice);
    assert_eq!(
        app_pid(),
        Some(after),
        "no person and no second restart: the same process took it"
    );

    // Read at rest, in the app's process: the store is encrypted under a
    // Keystore-sealed key (ADR-0060) that opens in no other, so a pulled
    // copy is ciphertext here. The case runs with no runtime, so no writer.
    phone.stop();
    let out = phone
        .run_case(
            cases::STORE_UNREAD,
            &StoreUnreadArgs {
                profile: PROFILE.to_owned(),
            }
            .to_json(),
        )
        .result();
    assert_eq!(
        out.get(keys::RESULT).and_then(Value::as_str),
        Some(keys::PASS),
        "the store's unread rows: {out:?}\nphone:\n{}",
        phone.log()
    );
    let unread = unread_ids(out[keys::UNREAD].as_str().expect("the ids as text"));
    for serial in [1, 2] {
        assert!(
            unread.contains(&desktop_message_id(serial)),
            "message {serial} unread in the store after the restart: {unread:?}"
        );
    }
}

/// The phone provisioned with D as its one trusted peer, the app started
/// and in front, and D's session ready.
async fn started() -> (AdbDevice, Desktop, Side) {
    let mut phone = AdbDevice::connect();
    if sdk() >= 33 {
        let granted = dump(&["package", PACKAGE]);
        assert!(
            granted.contains("android.permission.POST_NOTIFICATIONS: granted=true"),
            "API 33+: grant the app's notifications first, as a person does"
        );
    }
    let mut d = Desktop::new();
    let d_port = free_port(std::net::Ipv4Addr::LOCALHOST);
    let d_listen = format!("/ip4/127.0.0.1/tcp/{d_port}");
    d.start(&e2e::example(
        "human-desktop.yaml",
        &phone.peer(),
        &d_listen,
        None,
    ))
    .await;
    phone.reach(d_port);
    phone.start(&e2e::example(
        "human-android.yaml",
        &d.peer,
        WILDCARD,
        Some(&format!("{d_listen}/p2p/{}", d.peer.as_str())),
    ));
    launch();
    let mut side = Side::new(d.binding());
    let log = || format!("D:\n{}\nphone:\n{}", d.log(), phone.log());
    until(&log, "the app in front", app_focused);
    side.until(&log, "D's session ready", Side::is_ready).await;
    (phone, d, side)
}

/// The activity brought to the front. An `am start -W` behind a secure
/// keyguard never returns, so the phone is unlocked first, asking the
/// person if it has to.
fn launch() {
    platform::until_unlocked();
    shell(&[
        "am",
        "start",
        "-W",
        "-n",
        &format!("{PACKAGE}/.MainActivity"),
    ]);
}

/// D's person: the desktop client's facade over D's daemon.
struct Side {
    client: TransportClient<Recording<IpcBinding>, IpcBinding>,
    accepted: Vec<String>,
    clock: Instant,
    _store_dir: tempfile::TempDir,
}

impl Side {
    fn new(binding: IpcBinding) -> Self {
        let store_dir = private_dir();
        let store = HumanStore::open(
            &store_dir.path().join("human.sqlite"),
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        )
        .expect("a store");
        let client = TransportClient::new(
            Recording::new(binding.clone(), Tap::default()),
            binding,
            store,
            ClientConfig {
                client_kind: "human-client".to_owned(),
                endpoints: vec![human()],
                channels: Vec::new(),
                max_payload_bytes: MAX_PAYLOAD_BYTES,
            },
            Box::new(wall_ms),
            0,
        )
        .expect("an empty store's pending rows");
        Self {
            client,
            accepted: Vec::new(),
            clock: Instant::now(),
            _store_dir: store_dir,
        }
    }

    async fn step(&mut self) {
        let now = u64::try_from(self.clock.elapsed().as_millis()).expect("ms");
        Box::pin(self.client.tick(now)).await;
        let _ = Box::pin(self.client.drain(64, now)).await;
        while let Some(event) = self.client.next_event() {
            if let ClientEvent::Outbound(update) = event
                && matches!(update.status, OutboundStatus::Accepted { .. })
            {
                self.accepted
                    .push(update.app_message_id.as_str().to_owned());
            }
        }
    }

    fn is_ready(&self) -> bool {
        matches!(self.client.session_state(), SessionState::Ready { .. })
    }

    async fn send(&mut self, to: &TransportIdentity, serial: u8, text: &str) {
        let envelope = HumanChatV2 {
            v: 2,
            kind: MessageKind::Text,
            app_message_id: desktop_message_id(serial),
            text: text.to_owned(),
            reply_to: None,
            sent_at_ms: Some(wall_ms()),
            from_endpoint: Some(human()),
        };
        let destination = Destination::Direct {
            peer: to.clone(),
            endpoint: Some(human()),
        };
        Box::pin(self.client.send(destination, &envelope, 0))
            .await
            .expect("the facade commits it");
    }

    /// Step until the phone's endpoint queue admitted message `serial`.
    async fn until_accepted(&mut self, log: &impl Fn() -> String, serial: u8) {
        let id = desktop_message_id(serial);
        self.until(log, &format!("message {serial} accepted"), |s| {
            s.accepted.contains(&id)
        })
        .await;
    }

    async fn until(&mut self, log: &impl Fn() -> String, what: &str, done: impl Fn(&Self) -> bool) {
        let deadline = Instant::now() + PATIENCE;
        loop {
            self.step().await;
            if done(self) {
                return;
            }
            assert!(
                Instant::now() < deadline,
                "{what} did not happen in time\n{}",
                log()
            );
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }
}

/// Poll `done` until it holds, failing with `log` when `PATIENCE` runs
/// out. The device's state is read by `adb`, a second or so a round.
fn until(log: &impl Fn() -> String, what: &str, done: impl Fn() -> bool) {
    until_some(log, what, || done().then_some(()));
}

fn until_some<T>(log: &impl Fn() -> String, what: &str, found: impl Fn() -> Option<T>) -> T {
    let deadline = Instant::now() + PATIENCE;
    loop {
        if let Some(t) = found() {
            return t;
        }
        assert!(
            Instant::now() < deadline,
            "{what} did not happen in time\n{}",
            log()
        );
        std::thread::sleep(Duration::from_millis(250));
    }
}

/// The notification shade over the window while held: put away when
/// dropped, a failing case's unwind included, so no run leaves the
/// device with a shade it did not find.
struct Shade;

impl Shade {
    fn open() -> Self {
        shell(&["cmd", "statusbar", "expand-notifications"]);
        Self
    }
}

impl Drop for Shade {
    fn drop(&mut self) {
        // Never a second panic while unwinding: the result is not asserted.
        let _ = platform::adb()
            .args(["shell", "cmd", "statusbar", "collapse"])
            .output();
    }
}

/// Whether the app's window has the platform's input focus, read by
/// `input_focus`: a dump cut short panics in [`dump`] and one with no
/// `mCurrentFocus=` panics here, never reading as "not focused", which
/// the cases wait for.
fn app_focused() -> bool {
    window_focused(&dump(&["window"]))
}

fn window_focused(dump: &str) -> bool {
    let (window, _) = platform::input_focus(dump).unwrap_or_else(|e| panic!("{e}"));
    window.is_some_and(|w| w.starts_with(&format!("{PACKAGE}/")))
}

/// The dump's arguments: `dumpsys notification --noredact p <package>`
/// prints only that package's records, so no other app's notification
/// text reaches the host, in a record read or in the panic of a dump cut
/// short, which prints the whole of what came (measured on the A40,
/// 2026-12-05: the filtered dump holds no other package).
const NOTICE_DUMP: [&str; 4] = ["notification", "--noredact", "p", PACKAGE];

/// What `NotificationRecord.dump` prints, one record per element: the
/// text after `NotificationRecord(` up to the end of its own block. A
/// record is this app's id-2 notice by its OWN first line (an archived
/// `StatusBarNotification(` line or another record's text further down
/// is not its), and its block ends at a blank line, a line that is not
/// indented, a following `StatusBarNotification(` or `NotificationRecord(`
/// or a section header (a line ending in `:` with no `=`). A cut dump
/// panics in `platform::dump` and never reads as no notice.
fn parse_records(dump: &str) -> Vec<String> {
    let own = format!("pkg={PACKAGE} ");
    dump.split("NotificationRecord(")
        .skip(1)
        .filter_map(|chunk| {
            let (first, rest) = chunk.split_once('\n').unwrap_or((chunk, ""));
            if !(first.contains(&own) && first.contains(NOTICE_ID)) {
                return None;
            }
            let mut record = first.to_owned();
            for line in rest.lines() {
                let trimmed = line.trim();
                let header = trimmed.ends_with(':') && !trimmed.contains('=');
                if trimmed.is_empty()
                    || !line.starts_with(char::is_whitespace)
                    || trimmed.starts_with("StatusBarNotification(")
                    || header
                {
                    break;
                }
                record.push('\n');
                record.push_str(line);
            }
            Some(record)
        })
        .collect()
}

/// The app's posted notices of waiting messages as the phone holds them
/// now ([`NOTICE_DUMP`]).
fn notice_records() -> Vec<String> {
    parse_records(&dump(&NOTICE_DUMP))
}

/// Whether `record` carries the group summary's tag.
fn is_summary(record: &str) -> bool {
    record.contains(&format!("tag={SUMMARY_TAG} "))
}

/// Any of the app's notices of waiting messages: none means the shade
/// shows nothing of them.
fn notice() -> Option<String> {
    notice_records().into_iter().next()
}

/// An identity's notification, the child of the group: id 2, a tag that
/// is not the summary's.
fn child_notice() -> Option<String> {
    notice_records().into_iter().find(|r| !is_summary(r))
}

/// The group's summary: id 2, tag `summary`.
fn summary_notice() -> Option<String> {
    notice_records().into_iter().find(|r| is_summary(r))
}

/// A scratch directory the store accepts: owner-only at creation,
/// whatever the umask (ADR-0028 A 2026-10-08).
fn private_dir() -> tempfile::TempDir {
    tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()
        .expect("a private directory")
}

fn wall_ms() -> u64 {
    u64::try_from(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("a clock")
            .as_millis(),
    )
    .expect("a Unix time in ms")
}

/// A dump with another app's record last and an archived line naming this
/// app's id-2 notice after it: the other app's record is not ours, and
/// the archived line is no part of any record.
#[test]
fn another_apps_record_is_no_record_of_ours_whatever_follows_it() {
    let dump = concat!(
        "  Notification List:\n",
        "    NotificationRecord(0x1: pkg=org.interweave.human user=UserHandle{0} id=2 tag=abc importance=3 key=k1: Notification(channel=messages vis=SECRET))\n",
        "      extras={\n",
        "        android.title=String (New message)\n",
        "      }\n",
        "    NotificationRecord(0x2: pkg=other.app user=UserHandle{0} id=7 tag=null importance=3 key=k2: Notification(channel=x vis=PRIVATE))\n",
        "      extras={\n",
        "        android.title=String (Private text)\n",
        "      }\n",
        "  Archived notifications:\n",
        "    StatusBarNotification(pkg=org.interweave.human user=UserHandle{0} id=2 tag=old key=k3: Notification(channel=messages))\n",
    );
    let records = parse_records(dump);
    assert_eq!(records.len(), 1, "{records:#?}");
    assert!(records[0].contains("android.title=String (New message)"));
    assert!(
        !records[0].contains("Private text") && !records[0].contains("other.app"),
        "another app's text is no part of ours: {records:#?}"
    );
    let last = "NotificationRecord(0x2: pkg=other.app user=0 id=7 tag=null key=k2: N())\n  extras={\n  }\nArchived notifications:\n  StatusBarNotification(pkg=org.interweave.human id=2 tag=old)\n";
    assert!(parse_records(&format!("  {last}")).is_empty());
}

/// The dump asks the phone for this app's records alone.
#[test]
fn the_notification_dump_is_filtered_to_this_package() {
    assert_eq!(
        NOTICE_DUMP,
        ["notification", "--noredact", "p", "org.interweave.human"]
    );
}

/// The window focus as `dumpsys window` prints it: the app's window, the
/// notification shade's, and a dump with no focus line, which is no answer.
#[test]
fn the_apps_focus_is_read_by_input_focus_and_a_dump_without_it_panics() {
    let app = "  mCurrentFocus=Window{2e297f1 u0 org.interweave.human/org.interweave.human.MainActivity}\n  mFocusedApp=null\n";
    assert!(window_focused(app));
    assert!(!window_focused(
        "  mCurrentFocus=Window{2e297f1 u0 NotificationShade}\n  mFocusedApp=null\n"
    ));
    assert!(!window_focused(
        "  mCurrentFocus=null\n  mFocusedApp=null\n"
    ));
    assert!(std::panic::catch_unwind(|| window_focused("WINDOW MANAGER POLICY STATE\n")).is_err());
}
