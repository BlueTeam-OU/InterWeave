// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The two-pass walk against a real store file, as architect-cto's rulings
//! pin it (01a18d00, 01a18ecf): a conversation with more rows than the
//! held-row ceiling is handed over whole, each row once, oldest first; the
//! first pass hands over nothing and marks nothing read; a row committed
//! during the walk comes after the walk's last row; the session bound is
//! passed by Show more messages.

#![allow(clippy::expect_used, clippy::panic)]

use interweave_test_support::endpoint_keys::endpoint_id;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use interweave_human_app_core::FacadeSide;
use interweave_human_app_core::test_hooks::{Fault, StoreFaults};
use interweave_human_store::{
    AppMessageId, HumanStore, InboundKind, InboundOrigin, NewInbound, StoreOptions,
};
use interweave_human_transport_client::{ClientConfig, TransportClient};
use interweave_human_ui_model::{
    Anchor, ConversationKey, HELD_ROW_CAP, READ_PROPOSAL_CAP, SESSION_ITEM_CAP,
};
use interweave_local_client_fake::{FakeConfig, FakeEndpoint, FakeNetwork, FakeNode};
use interweave_profile_identity::ProfileIdentity;
use interweave_transport_api::{EndpointId, MediaType, TransportIdentity};

use crate::Failure;
use crate::session::Session;
use crate::walk::{Progress, Walk};

const WALL: u64 = 1_792_652_603_000;

fn endpoint() -> EndpointId {
    endpoint_id("human")
}

fn node() -> FakeConfig {
    FakeConfig {
        peer: ProfileIdentity::generate()
            .transport_identity()
            .expect("peer id"),
        endpoints: vec![FakeEndpoint::open(endpoint(), false)],
        default_endpoint: Some(endpoint()),
        queue_bound: 16,
    }
}

fn private_dir() -> tempfile::TempDir {
    use std::os::unix::fs::PermissionsExt as _;
    let mut builder = tempfile::Builder::new();
    builder.permissions(std::fs::Permissions::from_mode(0o700));
    builder.tempdir().expect("tempdir")
}

fn store_at(dir: &Path) -> HumanStore {
    HumanStore::open(
        &dir.join("human.sqlite3"),
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("store")
}

fn to(peer: &TransportIdentity) -> ConversationKey {
    ConversationKey::Direct {
        peer: peer.clone(),
        endpoint: Some(endpoint()),
    }
}

/// One row seeded: its text, when it arrived, and whether it is kept.
struct Row {
    text: String,
    at: u64,
    kept: bool,
}

/// Commit `rows` from `from` to the store in `dir`, and answer the order
/// a conversation draws them in: by when they arrived, an unread row
/// before a kept one at the same instant, then by row id.
fn seed(dir: &Path, from: &TransportIdentity, rows: &[Row]) -> Vec<String> {
    let mut store = store_at(dir);
    let mut drawn = Vec::new();
    for (n, row) in rows.iter().enumerate() {
        let id = format!("{n:032x}");
        let stored = store
            .commit_unread_inbound(&NewInbound {
                app_message_id: AppMessageId::parse(id.clone()).expect("an id"),
                origin: InboundOrigin {
                    peer: from.clone(),
                    endpoint: Some(endpoint()),
                    channel: None,
                },
                media_type: Some(
                    MediaType::parse("application/vnd.interweave-human-chat+json;v=2")
                        .expect("media"),
                ),
                payload: format!(
                    r#"{{"v":2,"kind":"text","app_message_id":"{id}","text":"{}"}}"#,
                    row.text
                )
                .into_bytes(),
                received_at: row.at,
                kind: InboundKind::Text,
            })
            .expect("committed");
        let (table, id) = if row.kept {
            let read = store.mark_read(stored, row.at).expect("read");
            (2, store.keep(&read, row.at).expect("kept").get())
        } else {
            (1, stored.get())
        };
        drawn.push(((row.at, table, id), row.text.clone()));
    }
    drawn.sort();
    drawn.into_iter().map(|(_, text)| text).collect()
}

fn session(
    node: &FakeNode,
    dir: &Path,
    faults: Option<Arc<StoreFaults>>,
) -> Session<FakeNode, FakeNode> {
    let client = TransportClient::for_command_line(
        node.clone(),
        node.clone(),
        store_at(dir),
        ClientConfig {
            client_kind: "human-client".to_owned(),
            endpoints: vec![endpoint()],
            channels: vec![],
            max_payload_bytes: 49_152,
        },
        Box::new(|| WALL),
        0,
    )
    .expect("facade");
    let mut facade = FacadeSide::new(client, || WALL);
    if let Some(faults) = faults {
        facade = facade.with_store_faults(faults);
    }
    Session::new(facade, || Some(true)).expect("session")
}

/// What a walk handed over, as texts, and how it ended.
struct Walked {
    texts: Vec<String>,
    chunks_before_down: usize,
    end: Result<(), Failure>,
}

/// The texts of `anchors`' messages.
fn texts_of(
    s: &Session<FakeNode, FakeNode>,
    key: &ConversationKey,
    anchors: Vec<Anchor>,
) -> Vec<String> {
    let shown = s.model().messages(key);
    anchors
        .into_iter()
        .filter_map(|anchor| match anchor {
            Anchor::Item(k) => Some(
                shown
                    .iter()
                    .find(|m| m.key == k)
                    .expect("handed over held")
                    .source
                    .clone(),
            ),
            Anchor::Card(_) => None,
        })
        .collect()
}

/// Walk `key` to its end, at most `bound` advances, calling `between`
/// with the advance's number after each.
async fn walk(
    s: &mut Session<FakeNode, FakeNode>,
    key: &ConversationKey,
    bound: usize,
    mut between: impl FnMut(usize),
) -> Walked {
    let mut w = Walk::open(s, key);
    let mut walked = Walked {
        texts: Vec::new(),
        chunks_before_down: 0,
        end: Ok(()),
    };
    for n in 0..bound {
        match w.advance(s).await {
            Err(e) => {
                walked.end = Err(e);
                return walked;
            }
            Ok(Progress::Working) => {}
            Ok(Progress::Chunk(anchors)) => {
                if !w.past_the_top() {
                    walked.chunks_before_down += 1;
                }
                walked.texts.extend(texts_of(s, key, anchors));
            }
            Ok(Progress::Late(items)) => {
                walked.texts.extend(items.into_iter().map(|m| m.source));
            }
            Ok(Progress::Done) => return walked,
        }
        between(n);
    }
    panic!("the walk did not end within {bound} advances");
}

fn rows(n: usize, kept_every: usize) -> Vec<Row> {
    (1..=n)
        .map(|i| Row {
            text: format!("row {i}"),
            // Every tenth row arrives at the same instant as the one
            // before it: the drawn order then falls to the table and row.
            at: 10_000 + u64::try_from(i - usize::from(i % 10 == 0)).expect("small"),
            kept: kept_every != 0 && i % kept_every == 0,
        })
        .collect()
}

/// architect-cto's (b): a conversation with more rows than the held-row
/// ceiling is handed over whole, every row once, in the order it draws
/// -- ties broken by table and row, kept rows among unread ones -- and
/// nothing is handed over before the top is reached. Mutations: the
/// barrier ignored; the cursor check removed.
#[tokio::test]
async fn a_conversation_past_the_held_row_ceiling_prints_every_row_once_oldest_first() {
    let (a, b) = FakeNetwork::pair(node(), node());
    let dir = private_dir();
    let expected = seed(dir.path(), b.peer(), &rows(HELD_ROW_CAP + 300, 33));
    let mut s = session(&a, dir.path(), None);
    let walked = walk(&mut s, &to(b.peer()), 20_000, |_| {}).await;
    walked.end.expect("walked");
    assert_eq!(walked.chunks_before_down, 0, "nothing before the top");
    assert_eq!(walked.texts.len(), expected.len(), "each row once");
    assert_eq!(walked.texts, expected, "oldest first");
}

/// The same at bounds small enough that gaps form, merge and fill many
/// times over.
#[tokio::test]
async fn at_small_bounds_every_row_is_printed_once_oldest_first() {
    let (a, b) = FakeNetwork::pair(node(), node());
    let dir = private_dir();
    let expected = seed(dir.path(), b.peer(), &rows(60, 7));
    let mut s = session(&a, dir.path(), None);
    s.side().set_bounds_for_test(SESSION_ITEM_CAP, 8, 4);
    let walked = walk(&mut s, &to(b.peer()), 20_000, |_| {}).await;
    walked.end.expect("walked");
    assert_eq!(walked.texts, expected);
}

/// architect-cto's (a): the first pass hands over nothing and marks
/// nothing read. A page read failing in it ends the walk with the store's
/// failure, nothing handed over, and every row still unread in the store.
/// Mutation: the first pass handing over what its pages bring.
#[tokio::test]
async fn the_first_pass_marks_nothing_read_and_prints_nothing() {
    let (a, b) = FakeNetwork::pair(node(), node());
    let dir = private_dir();
    seed(dir.path(), b.peer(), &rows(300, 0));
    let faults = Arc::new(StoreFaults::default());
    let mut s = session(&a, dir.path(), Some(Arc::clone(&faults)));
    let pages = Arc::clone(&faults);
    let walked = walk(&mut s, &to(b.peer()), 1_000, move |n| {
        if n == 2 {
            pages.set_pages(Fault::Fail);
        }
    })
    .await;
    assert!(walked.texts.is_empty(), "{:?}", walked.texts);
    assert!(
        matches!(&walked.end, Err(Failure::Store(why)) if why.contains("could not be read")),
        "{:?}",
        walked.end.as_ref().err().map(Failure::message)
    );
    drop(s);
    let unread: i64 = rusqlite::Connection::open(dir.path().join("human.sqlite3"))
        .expect("the store file")
        .query_row("SELECT COUNT(*) FROM unread_inbound", [], |r| r.get(0))
        .expect("a count");
    assert_eq!(unread, 300, "nothing read");
}

/// Walk B's conversation in A's store, seeded with `rows`, B sending
/// "late" to A once the first chunk is handed over; what was handed over.
async fn walked_with_a_send_midway(rows: &[Row]) -> (Vec<String>, Vec<String>) {
    let (a, b) = FakeNetwork::pair(node(), node());
    let (dir_a, dir_b) = (private_dir(), private_dir());
    let expected = seed(dir_a.path(), b.peer(), rows);
    let mut alice = session(&a, dir_a.path(), None);
    let mut bob = session(&b, dir_b.path(), None);
    let until = Instant::now() + Duration::from_secs(5);
    alice.open(until).await;
    bob.open(until).await;
    let key = to(b.peer());

    let mut w = Walk::open(&mut alice, &key);
    let mut texts = Vec::new();
    let mut sent = false;
    for _ in 0..20_000 {
        match w.advance(&mut alice).await.expect("walked") {
            Progress::Working => {}
            Progress::Chunk(anchors) => {
                texts.extend(texts_of(&alice, &key, anchors));
                if !sent {
                    sent = true;
                    let r = crate::verbs::Run {
                        profile: "test",
                        json: true,
                        until: Instant::now() + Duration::from_secs(5),
                    };
                    let mut out = String::new();
                    crate::verbs::run(
                        &mut bob,
                        &crate::cli::Verb::Send {
                            conversation: to(a.peer()),
                            text: Some("late".to_owned()),
                            pending: false,
                        },
                        &r,
                        &mut out,
                    )
                    .await
                    .expect("sent");
                }
            }
            Progress::Late(items) => texts.extend(items.into_iter().map(|m| m.source)),
            Progress::Done => return (texts, expected),
        }
    }
    panic!("the walk did not end");
}

/// architect-cto's (b): a row committed while the walk runs comes after
/// the walk's last row, and every stored row once before it. Mutations:
/// the row also handed over where it draws (twice); held back and never
/// handed over.
#[tokio::test]
async fn a_row_committed_mid_walk_prints_after_the_walks_last_row() {
    let (texts, mut expected) =
        Box::pin(walked_with_a_send_midway(&rows(HELD_ROW_CAP + 100, 0))).await;
    expected.push("late".to_owned());
    assert_eq!(texts, expected);
}

/// The same when the row draws before rows not yet handed over -- the
/// stored rows arrived after this device's clock now reads -- still after
/// the walk's last row, though the ceiling let it go in the step that
/// brought it. Mutation: held back and never handed over.
#[tokio::test]
async fn a_row_committed_mid_walk_drawn_before_the_cursor_prints_last() {
    let ahead: Vec<Row> = (1..=u64::try_from(HELD_ROW_CAP + 100).expect("small"))
        .map(|i| Row {
            text: format!("ahead {i}"),
            at: WALL + 1_000 + i,
            kept: false,
        })
        .collect();
    let (texts, mut expected) = Box::pin(walked_with_a_send_midway(&ahead)).await;
    expected.push("late".to_owned());
    assert_eq!(texts, expected);
}

/// At the session bound the walk presses Show more messages and goes on,
/// every row handed over once, oldest first. Mutation: the walk stopping
/// at the limit row.
#[tokio::test]
async fn at_the_session_bound_the_walk_presses_show_anyway() {
    let (a, b) = FakeNetwork::pair(node(), node());
    let dir = private_dir();
    let expected = seed(dir.path(), b.peer(), &rows(30, 0));
    let mut s = session(&a, dir.path(), None);
    s.side()
        .set_bounds_for_test(8, HELD_ROW_CAP, READ_PROPOSAL_CAP);
    let walked = walk(&mut s, &to(b.peer()), 5_000, |_| {}).await;
    walked.end.expect("walked");
    assert_eq!(walked.texts, expected);
}

/// How many rows of `table` the store in `dir` holds.
fn count(dir: &Path, table: &str) -> i64 {
    rusqlite::Connection::open(dir.join("human.sqlite3"))
        .expect("the store file")
        .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
        .expect("a count")
}

/// What `read` wrote, and the store's unread count at each flush.
struct Watched<'a> {
    dir: &'a Path,
    bytes: Vec<u8>,
    /// At each flush: the lines written so far, the rows still unread.
    flushes: Vec<(usize, i64)>,
    /// Set to fail every page read at the first flush with a line in it.
    fail_after_first: Option<Arc<StoreFaults>>,
    /// Run at the first flush with a line in it.
    on_first_line: Option<Box<dyn FnOnce() + 'a>>,
}

impl<'a> Watched<'a> {
    fn new(dir: &'a Path) -> Self {
        Self {
            dir,
            bytes: Vec::new(),
            flushes: Vec::new(),
            fail_after_first: None,
            on_first_line: None,
        }
    }

    fn texts(&self) -> Vec<String> {
        String::from_utf8(self.bytes.clone())
            .expect("utf-8")
            .lines()
            .map(|l| {
                let v: serde_json::Value = serde_json::from_str(l).expect("a JSON line");
                v["text"].as_str().expect("a text").to_owned()
            })
            .collect()
    }
}

impl std::io::Write for Watched<'_> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.bytes.extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        let lines = self.bytes.split(|b| *b == b'\n').count() - 1;
        self.flushes
            .push((lines, count(self.dir, "unread_inbound")));
        if lines > 0
            && let Some(faults) = self.fail_after_first.take()
        {
            faults.set_pages(Fault::Fail);
        }
        if lines > 0
            && let Some(then) = self.on_first_line.take()
        {
            then();
        }
        Ok(())
    }
}

fn run_args() -> crate::verbs::Run<'static> {
    crate::verbs::Run {
        profile: "test",
        json: true,
        until: Instant::now() + Duration::from_millis(500),
    }
}

/// `read` of `key` over `s`, written to `out`, keeping `keep`.
async fn read(
    s: &mut Session<FakeNode, FakeNode>,
    key: &ConversationKey,
    keep: &[&str],
    out: &mut Watched<'_>,
) -> Result<(), Failure> {
    crate::verbs::stream(
        s,
        &crate::cli::Verb::Read {
            conversation: key.clone(),
            keep: keep.iter().map(|k| (*k).to_owned()).collect(),
        },
        &run_args(),
        out,
    )
    .await
}

/// architect-cto's Q5 (2): `read` marks a chunk read and writes it, and
/// flushes it before the next chunk is marked read: at every flush the
/// store has read exactly the rows written, so a failure leaves no row
/// read and unwritten -- and the conversation past the ceiling is read
/// whole, oldest first, a chunk at a time. Mutations: the whole held
/// conversation read at the first chunk; a chunk written before it is
/// read.
#[tokio::test]
async fn read_marks_each_chunk_read_as_it_is_written_and_no_row_before() {
    let (a, b) = FakeNetwork::pair(node(), node());
    let dir = private_dir();
    let total = HELD_ROW_CAP + 300;
    let expected = seed(dir.path(), b.peer(), &rows(total, 0));
    let mut s = session(&a, dir.path(), None);
    let mut out = Watched::new(dir.path());
    read(&mut s, &to(b.peer()), &[], &mut out)
        .await
        .expect("read");
    assert_eq!(out.texts(), expected, "every row once, oldest first");
    let total = i64::try_from(total).expect("small");
    for (lines, unread) in &out.flushes {
        assert_eq!(
            *unread,
            total - i64::try_from(*lines).expect("small"),
            "the rows read are the rows written, at every flush: {:?}",
            out.flushes
        );
    }
    let written: Vec<usize> = out.flushes.iter().map(|(l, _)| *l).collect();
    assert!(
        written
            .windows(2)
            .all(|w| w[1] - w[0] <= crate::walk::CHUNK),
        "a chunk at a time: {written:?}"
    );
    assert_eq!(count(dir.path(), "unread_inbound"), 0);
}

/// architect-cto's Q5 (1): every `--keep` id is checked over the whole
/// conversation before anything is read -- one naming the oldest row,
/// past the ceiling and held by no page at the start, is found, and a
/// mistyped one beside it refuses with nothing read and nothing written.
/// Mutations: the ids checked against the rows held at the start; the
/// check removed.
#[tokio::test]
async fn a_keep_past_the_held_row_ceiling_is_checked_before_anything_is_read() {
    let (a, b) = FakeNetwork::pair(node(), node());
    let dir = private_dir();
    let total = HELD_ROW_CAP + 100;
    let expected = seed(dir.path(), b.peer(), &rows(total, 0));
    let key = to(b.peer());
    // The first row seeded draws first: its id is u1.
    assert_eq!(expected[0], "row 1");

    let mut s = session(&a, dir.path(), None);
    let mut out = Watched::new(dir.path());
    let refused = read(&mut s, &key, &["u1", "u999999"], &mut out).await;
    assert!(
        matches!(&refused, Err(Failure::Refused(why)) if why.starts_with("--keep number 2:")),
        "{:?}",
        refused.as_ref().err().map(Failure::message)
    );
    assert!(out.bytes.is_empty(), "nothing written");
    assert_eq!(
        count(dir.path(), "unread_inbound"),
        i64::try_from(total).expect("small"),
        "nothing read"
    );
    drop(s);

    let mut s = session(&a, dir.path(), None);
    let mut out = Watched::new(dir.path());
    read(&mut s, &key, &["u1"], &mut out).await.expect("read");
    assert_eq!(out.texts(), expected);
    assert_eq!(count(dir.path(), "unread_inbound"), 0);
    assert_eq!(count(dir.path(), "kept_inbound"), 1, "the oldest kept");
}

/// architect-cto's Q5 (3) and Q8: a page that cannot be read mid-walk
/// stops `read` at once with the store's failure, naming the
/// conversation; the rows written are read and the later ones stay
/// unread, and a second `read` goes on from them. Mutation: the failure
/// swallowed, the walk ended as if whole.
#[tokio::test]
async fn a_page_failing_mid_read_stops_it_and_a_second_read_goes_on() {
    let (a, b) = FakeNetwork::pair(node(), node());
    let dir = private_dir();
    let total = HELD_ROW_CAP + 300;
    let expected = seed(dir.path(), b.peer(), &rows(total, 0));
    let key = to(b.peer());
    let faults = Arc::new(StoreFaults::default());
    let mut s = session(&a, dir.path(), Some(Arc::clone(&faults)));
    let mut out = Watched::new(dir.path());
    out.fail_after_first = Some(Arc::clone(&faults));
    let stopped = read(&mut s, &key, &[], &mut out).await;
    let conversation = crate::cli::conversation_text(&key);
    assert!(
        matches!(&stopped, Err(Failure::Store(why)) if why.contains(&conversation)),
        "{:?}",
        stopped.as_ref().err().map(Failure::message)
    );
    let first = out.texts();
    assert!(
        !first.is_empty() && first.len() < total,
        "stopped mid-walk: {}",
        first.len()
    );
    assert_eq!(first, expected[..first.len()]);
    assert_eq!(
        count(dir.path(), "unread_inbound"),
        i64::try_from(total - first.len()).expect("small"),
        "the later rows stay unread"
    );
    drop(s);

    faults.set_pages(Fault::Pass);
    let mut s = session(&a, dir.path(), Some(faults));
    let mut out = Watched::new(dir.path());
    read(&mut s, &key, &[], &mut out).await.expect("read");
    assert_eq!(out.texts(), expected[first.len()..], "on from them");
    assert_eq!(count(dir.path(), "unread_inbound"), 0);
}

/// `messages` writes a conversation past the ceiling whole, oldest first,
/// and reads none of it: the verb over the walk the tests above hold.
#[tokio::test]
async fn messages_writes_a_conversation_past_the_ceiling_and_reads_none() {
    let (a, b) = FakeNetwork::pair(node(), node());
    let dir = private_dir();
    let total = HELD_ROW_CAP + 100;
    let expected = seed(dir.path(), b.peer(), &rows(total, 0));
    let mut s = session(&a, dir.path(), None);
    let mut out = Watched::new(dir.path());
    crate::verbs::stream(
        &mut s,
        &crate::cli::Verb::Messages(to(b.peer())),
        &run_args(),
        &mut out,
    )
    .await
    .expect("written");
    assert_eq!(out.texts(), expected);
    assert_eq!(
        count(dir.path(), "unread_inbound"),
        i64::try_from(total).expect("small")
    );
}

/// architect-cto's 01a18ecf Q2: `unkeep` of a kept row older than the
/// held-row ceiling walks the conversation's first pass until a page
/// brings the row, unkeeps it, and marks nothing read. Mutation: the
/// walk removed -- refused as no message held.
#[tokio::test]
async fn an_unkeep_of_a_row_older_than_the_held_row_ceiling_reads_nothing() {
    let (a, b) = FakeNetwork::pair(node(), node());
    let dir = private_dir();
    let mut seeded = rows(HELD_ROW_CAP + 100, 0);
    seeded[0].kept = true;
    seed(dir.path(), b.peer(), &seeded);
    let unread = count(dir.path(), "unread_inbound");
    assert_eq!(count(dir.path(), "kept_inbound"), 1);
    let mut s = session(&a, dir.path(), None);
    let mut out = String::new();
    crate::verbs::run(
        &mut s,
        &crate::cli::Verb::Unkeep("k1".to_owned()),
        &run_args(),
        &mut out,
    )
    .await
    .expect("unkept");
    assert_eq!(out, "{\"id\":\"k1\",\"status\":\"unkept\"}\n");
    assert_eq!(count(dir.path(), "kept_inbound"), 0, "unkept");
    assert_eq!(count(dir.path(), "unread_inbound"), unread, "nothing read");
}

/// architect-cto's 01a18ecf Q1: `status` counts what the store holds --
/// unread from the summaries, kept from the store's count -- whatever
/// rows are held, which on the windowed start are none. Mutation: the
/// counts taken from the rows held, as before the windowed start.
#[tokio::test]
async fn status_counts_what_the_store_holds_past_the_held_row_ceiling() {
    let (a, b) = FakeNetwork::pair(node(), node());
    let dir = private_dir();
    seed(dir.path(), b.peer(), &rows(HELD_ROW_CAP + 300, 10));
    let (unread, kept) = (
        count(dir.path(), "unread_inbound"),
        count(dir.path(), "kept_inbound"),
    );
    assert!(kept > 0 && unread > i64::try_from(HELD_ROW_CAP).expect("small"));
    let mut s = session(&a, dir.path(), None);
    let mut out = String::new();
    crate::verbs::run(&mut s, &crate::cli::Verb::Status, &run_args(), &mut out)
        .await
        .expect("status");
    let status: serde_json::Value = serde_json::from_str(out.trim()).expect("a JSON line");
    assert_eq!(status["unread"], unread, "{out}");
    assert_eq!(status["kept"], kept, "{out}");
    assert_eq!(status["pending"], 0, "{out}");
}

/// `listen --consume` drains a conversation past the held-row ceiling by
/// walking it: every row printed once, oldest first, and read once
/// written, until the store holds none unread. Mutation: the drain's
/// walk never opened -- nothing printed, nothing read.
#[tokio::test]
async fn listen_consume_drains_a_conversation_past_the_held_row_ceiling() {
    let (a, b) = FakeNetwork::pair(node(), node());
    let dir = private_dir();
    let expected = seed(dir.path(), b.peer(), &rows(60, 0));
    let mut s = session(&a, dir.path(), None);
    s.side().set_bounds_for_test(SESSION_ITEM_CAP, 8, 4);
    let path = dir.path().to_owned();
    let mut out = Vec::new();
    crate::verbs::listen(
        &mut s,
        crate::verbs::ListenMode {
            filter: crate::cli::ListenFilter::default(),
            json: true,
            consume: true,
            input: None,
        },
        &mut out,
        // Until the store holds none unread.
        crate::listen_stops::when("an empty unread table", move || {
            count(&path, "unread_inbound") == 0
        }),
    )
    .await
    .expect("listened");
    let out = String::from_utf8(out).expect("utf-8");
    let texts: Vec<String> = out
        .lines()
        .map(|l| serde_json::from_str::<serde_json::Value>(l).expect("a JSON line"))
        .filter(|e| e["event"] == "message")
        .map(|e| e["text"].as_str().expect("a text").to_owned())
        .collect();
    assert_eq!(texts, expected, "{out}");
    assert_eq!(count(dir.path(), "unread_inbound"), 0);
}

/// #519 review F1: a message that reaches `read` in one of its own steps
/// -- the step that marks a chunk read -- is the walk's arrival like one
/// reaching it in the walk's step: printed after the last row, unread,
/// and left unread in the store. The peer sends once the first chunk is
/// written, so the next chunk's read step brings it; a `--keep` of a row
/// of that chunk makes a keep step follow, which drops what the read step
/// reported unless the walk took it first. Mutation: the read step not
/// handed to the walk -- the message read where it draws.
#[tokio::test(flavor = "multi_thread")]
async fn read_prints_a_row_arriving_during_its_own_step_last_and_unread() {
    let (a, b) = FakeNetwork::pair(node(), node());
    let (dir_a, dir_b) = (private_dir(), private_dir());
    let mut expected = seed(dir_a.path(), b.peer(), &rows(200, 0));
    let mut alice = session(&a, dir_a.path(), None);
    let mut bob = session(&b, dir_b.path(), None);
    let until = Instant::now() + Duration::from_secs(5);
    alice.open(until).await;
    bob.open(until).await;
    let to_alice = to(a.peer());
    let mut out = Watched::new(dir_a.path());
    out.on_first_line = Some(Box::new(|| {
        tokio::task::block_in_place(|| {
            tokio::runtime::Handle::current().block_on(async {
                let mut sent = String::new();
                crate::verbs::run(
                    &mut bob,
                    &crate::cli::Verb::Send {
                        conversation: to_alice,
                        text: Some("late".to_owned()),
                        pending: false,
                    },
                    &crate::verbs::Run {
                        profile: "test",
                        json: true,
                        until: Instant::now() + Duration::from_secs(5),
                    },
                    &mut sent,
                )
                .await
                .expect("sent");
            });
        });
    }));
    // The 100th row drawn, in the second chunk: rows draw by when they
    // arrived, every tenth tied with the one before it.
    read(&mut alice, &to(b.peer()), &["u100"], &mut out)
        .await
        .expect("read");
    assert_eq!(count(dir_a.path(), "kept_inbound"), 1, "u100 kept");
    expected.push("late".to_owned());
    assert_eq!(out.texts(), expected, "last, once");
    let last: serde_json::Value = serde_json::from_str(
        String::from_utf8(out.bytes.clone())
            .expect("utf-8")
            .lines()
            .last()
            .expect("a line"),
    )
    .expect("a JSON line");
    assert_eq!(last["status"], "unread", "{last}");
    assert_eq!(count(dir_a.path(), "unread_inbound"), 1, "left unread");
}

/// What `listen` writes, handing `line` to its input once the first
/// `message` line is out -- the drain under way -- and stopping it once
/// the input's answer is out.
struct MidDrain {
    out: Vec<u8>,
    input: Option<(
        tokio::sync::mpsc::Sender<crate::verbs::InputLine>,
        crate::verbs::InputLine,
    )>,
    stop: Option<tokio::sync::oneshot::Sender<()>>,
}

impl std::io::Write for MidDrain {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.out.extend_from_slice(buf);
        let has = |what: &[u8]| buf.windows(what.len()).any(|w| w == what);
        if has(br#""event":"message""#)
            && let Some((lines, line)) = self.input.take()
        {
            lines.try_send(line).expect("room for one line");
        }
        if has(br#""event":"input-refused""#)
            && let Some(stop) = self.stop.take()
        {
            let _ = stop.send(());
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// j224: `listen --consume --input` takes its input, and looks at its
/// stop, while the drain of what the store held unread at open is under
/// way, not once it ends: a carrier whose stdin goes unread for the
/// whole drain is killed as wedged. A line handed over once the first
/// message line is out is answered, and the stop that answer brings ends
/// `listen`, with rows of the backlog still unread; every row printed is
/// read, and no row unprinted. Mutation: a turn that queues reads goes
/// round again before the input and the stop are looked at -- the answer
/// comes after the last row, and nothing is left unread.
#[tokio::test]
async fn listen_consume_takes_input_and_a_stop_during_its_drain() {
    const BACKLOG: usize = 320;
    let (a, b) = FakeNetwork::pair(node(), node());
    let dir = private_dir();
    seed(dir.path(), b.peer(), &rows(BACKLOG, 0));
    let mut s = session(&a, dir.path(), None);
    let (lines, input) = tokio::sync::mpsc::channel(crate::verbs::INPUT_QUEUE);
    let (stop, stopped) = tokio::sync::oneshot::channel();
    let mut out = MidDrain {
        out: Vec::new(),
        input: Some((lines, Ok("not json".to_owned()))),
        stop: Some(stop),
    };
    crate::verbs::listen(
        &mut s,
        crate::verbs::ListenMode {
            filter: crate::cli::ListenFilter::default(),
            json: true,
            consume: true,
            input: Some(input),
        },
        &mut out,
        crate::listen_stops::on("the input line's answer", stopped),
    )
    .await
    .expect("listened");
    let out = String::from_utf8(out.out).expect("utf-8");
    let events: Vec<serde_json::Value> = out
        .lines()
        .map(|l| serde_json::from_str(l).expect("a JSON line"))
        .collect();
    let printed = events.iter().filter(|e| e["event"] == "message").count();
    assert!(
        events.iter().any(|e| e["event"] == "input-refused"),
        "answered: {out}"
    );
    assert!(
        printed < BACKLOG,
        "the stop ended listen before the drain did: {printed} of {BACKLOG} printed"
    );
    s.close().await;
    assert_eq!(
        count(dir.path(), "unread_inbound"),
        i64::try_from(BACKLOG - printed).expect("small"),
        "every row printed read, none unprinted"
    );
}
