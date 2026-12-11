// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! `channels`, `channels join` and `channels leave` at the model level:
//! the session over `app-core`'s two sides, composed as a run composes
//! them (`crate::side`), against the in-memory pair of nodes, over a
//! store file the next run reads. What these do not show -- the IPC
//! binding, a real daemon's subscription table, the exit code -- is
//! `tests/process.rs`'s and the desktop-e2e suite's.

#![allow(clippy::expect_used, clippy::panic)]

use std::path::Path;
use std::time::{Duration, Instant};

use interweave_human_store::{HumanStore, StoreOptions};
use interweave_human_transport_client::ClientConfig;
use interweave_human_ui_model::{ChannelStanding, ConversationKey, LeaveTold};
use interweave_local_client_fake::{FakeConfig, FakeEndpoint, FakeNetwork, FakeNode};
use interweave_test_support::endpoint_keys::endpoint_id;
use interweave_transport_api::{ChannelId, EndpointId};
use serde_json::Value;

use crate::Failure;
use crate::cli::Verb;
use crate::session::Session;
use crate::verbs::{self, Run};

fn human() -> EndpointId {
    endpoint_id("human")
}

fn ch(name: &str) -> ChannelId {
    ChannelId::parse(name).expect("a channel")
}

/// A node holding `endpoints`, `human` its default.
fn node(endpoints: &[EndpointId]) -> FakeConfig {
    FakeConfig {
        peer: interweave_profile_identity::ProfileIdentity::generate()
            .transport_identity()
            .expect("peer id"),
        endpoints: endpoints
            .iter()
            .map(|e| FakeEndpoint::open(e.clone(), false))
            .collect(),
        default_endpoint: Some(human()),
        queue_bound: 16,
    }
}

fn private_dir() -> tempfile::TempDir {
    use std::os::unix::fs::PermissionsExt as _;
    let mut builder = tempfile::Builder::new();
    builder.permissions(std::fs::Permissions::from_mode(0o700));
    builder.tempdir().expect("tempdir")
}

/// The store in `dir`, opened as the first identity and speaking as
/// `speaks`.
fn store(dir: &Path, speaks: &EndpointId) -> HumanStore {
    HumanStore::open(
        &dir.join("human.sqlite3"),
        &human(),
        StoreOptions::default(),
    )
    .expect("store")
    .speaking_as(speaks.clone())
}

/// A run speaking as `speaks` over the store in `dir`, given `channels`
/// as the configuration's, composed as `main` composes it.
fn session(
    node: &FakeNode,
    dir: &Path,
    speaks: &EndpointId,
    channels: Vec<ChannelId>,
) -> Session<FakeNode, FakeNode> {
    session_seeing(node, dir, speaks, channels, true)
}

/// [`session`], `daemon` what the probe for a daemon answers: with
/// `false`, the run sees no daemon and its session never opens.
fn session_seeing(
    node: &FakeNode,
    dir: &Path,
    speaks: &EndpointId,
    channels: Vec<ChannelId>,
    daemon: bool,
) -> Session<FakeNode, FakeNode> {
    let side = crate::side(
        node.clone(),
        node.clone(),
        store(dir, speaks),
        ClientConfig {
            client_kind: "human-client".to_owned(),
            endpoints: vec![speaks.clone()],
            channels,
            max_payload_bytes: 49_152,
        },
        &human(),
    )
    .expect("the side");
    Session::new(side, move || Some(daemon)).expect("a session")
}

/// The stored joins of `speaks` in the store in `dir`.
fn joined(dir: &Path, speaks: &EndpointId) -> Vec<ChannelId> {
    store(dir, speaks)
        .channel_joins()
        .expect("the rows")
        .into_iter()
        .map(|row| row.channel)
        .collect()
}

fn join(channel: &str) -> Verb {
    Verb::ChannelJoin(ch(channel))
}

/// Run `verb`; what it printed, and how it ended.
async fn run(
    s: &mut Session<FakeNode, FakeNode>,
    verb: Verb,
    json: bool,
) -> (String, Result<(), Failure>) {
    let mut out = String::new();
    let r = Run {
        profile: "test",
        json,
        until: Instant::now() + Duration::from_millis(1_500),
    };
    let result = verbs::run(s, &verb, &r, &mut out).await;
    (out, result)
}

fn lines(out: &str) -> Vec<Value> {
    out.lines()
        .map(|l| serde_json::from_str(l).expect("a JSON line"))
        .collect()
}

/// Each standing has its token; a channel left in this run, or one the
/// model holds no standing for, is `not-joined`, as STATE.md says the
/// command line shows a channel no row and no configuration stands for.
/// Mutation: `Left` given a token of its own.
#[test]
fn each_standing_has_its_token() {
    use crate::channels::standing_token;
    assert_eq!(standing_token(Some(ChannelStanding::Joined)), "joined");
    assert_eq!(standing_token(Some(ChannelStanding::Settings)), "settings");
    assert_eq!(
        standing_token(Some(ChannelStanding::NotJoinedNow)),
        "not-joined-now"
    );
    for standing in [
        Some(ChannelStanding::Left),
        Some(ChannelStanding::NotHeld),
        None,
    ] {
        assert_eq!(standing_token(standing), "not-joined", "{standing:?}");
    }
}

/// STATE.md: the command line's list of an identity's channels "is the
/// same set the graphical list holds for that identity, the
/// configuration's channels named as the configuration's". A first run
/// given `old` by the configuration takes a post to it; the next run's
/// configuration names `room` instead, and its store holds a stored join
/// of `news`: `channels` lists `room` (the configuration's, no post),
/// `news` (joined, no post) and `old` (not joined, its unread post), each
/// line naming the identity -- exactly the channels the model lists.
/// Mutations: a channel of the model's list skipped -- `room` missing;
/// the standing read as `joined` whatever it is -- `old` reads `joined`.
#[tokio::test(flavor = "multi_thread")]
async fn the_channel_list_is_the_models_set_with_the_configurations_named() {
    let (a, b) = FakeNetwork::pair(node(&[human()]), node(&[human()]));
    let (dir_a, dir_b) = (private_dir(), private_dir());
    let old = ch("old");
    let mut poster = session(&a, dir_a.path(), &human(), vec![old.clone()]);
    let mut taker = session(&b, dir_b.path(), &human(), vec![old.clone()]);
    run(&mut taker, Verb::Status, false).await.1.expect("open");
    run(
        &mut poster,
        Verb::Send {
            conversation: ConversationKey::Channel(old.clone()),
            text: Some("a post".to_owned()),
            pending: true,
        },
        false,
    )
    .await
    .1
    .expect("posted");
    poster.close().await;
    taker
        .settle(Instant::now() + Duration::from_millis(1_500))
        .await;
    taker.close().await;
    store(dir_b.path(), &human())
        .add_channel_join(&ch("news"), 5)
        .expect("a stored join");

    let mut next = session(&b, dir_b.path(), &human(), vec![ch("room")]);
    let (out, listed) = run(&mut next, Verb::Channels, true).await;
    listed.expect("listed");
    let mut got: Vec<(String, String, u64, String)> = lines(&out)
        .iter()
        .map(|l| {
            (
                l["channel"].as_str().expect("channel").to_owned(),
                l["standing"].as_str().expect("standing").to_owned(),
                l["unread"].as_u64().expect("unread"),
                l["identity"].as_str().expect("identity").to_owned(),
            )
        })
        .collect();
    got.sort();
    let me = human().as_str().to_owned();
    assert_eq!(
        got,
        vec![
            ("#news".to_owned(), "joined".to_owned(), 0, me.clone()),
            ("#old".to_owned(), "not-joined".to_owned(), 1, me.clone()),
            ("#room".to_owned(), "settings".to_owned(), 0, me),
        ],
        "{out}"
    );
    let channels_in_the_model = next
        .model()
        .conversations()
        .iter()
        .filter(|c| matches!(c.key, ConversationKey::Channel(_)))
        .count();
    assert_eq!(got.len(), channels_in_the_model);
    let (text, _) = run(&mut next, Verb::Channels, false).await;
    assert!(text.contains("#old  not-joined  1 unread\n"), "{text}");
    next.close().await;
}

/// An added identity's list holds its own stored join and none of the
/// first identity's, and its lines name the added identity.
#[tokio::test(flavor = "multi_thread")]
async fn an_added_identitys_list_is_its_own() {
    let added = endpoint_id("added");
    let (_a, b) = FakeNetwork::pair(node(&[human()]), node(&[human(), added.clone()]));
    let dir = private_dir();
    store(dir.path(), &human())
        .add_channel_join(&ch("firsts"), 1)
        .expect("a row");
    store(dir.path(), &added)
        .add_channel_join(&ch("mine"), 1)
        .expect("a row");
    let mut s = session(&b, dir.path(), &added, Vec::new());
    let (out, listed) = run(&mut s, Verb::Channels, true).await;
    listed.expect("listed");
    let got = lines(&out);
    assert_eq!(got.len(), 1, "{out}");
    assert_eq!(got[0]["channel"], "#mine");
    assert_eq!(got[0]["identity"], added.as_str());
    s.close().await;
}

// --- channels join -------------------------------------------------------

/// Section 4's table, the join rows: each outcome its token and its exit
/// class -- 0 for a channel joined or already held, 1 for `limit`,
/// `refused` and `not-saved`, 3 for a session gone before the ask -- and
/// the session's refusal says nothing of a later try. Mutations: a lost
/// answer printed `refused`; `Refused` saying to try again.
#[test]
fn each_join_outcome_has_its_token_and_exit() {
    use crate::channels::join_ending;
    use interweave_human_ui_model::JoinOutcome;
    let code = |r: &Result<(), Failure>| match r {
        Ok(()) => 0,
        Err(Failure::Refused(_)) => 1,
        Err(Failure::Unreachable(_)) => 3,
        Err(other) => panic!("{other:?}"),
    };
    for (outcome, token, exit) in [
        (Some(JoinOutcome::Joined { at: 1 }), Some("joined"), 0),
        (Some(JoinOutcome::AlreadyJoined), Some("already-joined"), 0),
        (Some(JoinOutcome::NotJoinedNow), Some("not-joined-now"), 0),
        (Some(JoinOutcome::Settings), Some("settings"), 0),
        (Some(JoinOutcome::Limit), Some("limit"), 1),
        (Some(JoinOutcome::Refused), Some("refused"), 1),
        (Some(JoinOutcome::Failed), Some("not-saved"), 1),
        (None, Some("not-saved"), 1),
        (Some(JoinOutcome::NoSession), None, 3),
    ] {
        let (said, result) = join_ending(outcome);
        assert_eq!((said, code(&result)), (token, exit), "{outcome:?}");
    }
    let (_, refused) = join_ending(Some(JoinOutcome::Refused));
    let why = refused.expect_err("refused").message().to_owned();
    assert!(!why.contains("again") && !why.contains("try"), "{why}");
}

/// A Join asked of the session commits the stored join on its answer:
/// `joined`, naming the identity, and the next run's store holds the row
/// and lists the channel joined. Mutation: the Join not pressed once the
/// session is ready -- no answer, `not-saved`.
#[tokio::test(flavor = "multi_thread")]
async fn a_join_is_committed_on_the_answer_and_the_next_run_lists_it() {
    let (_a, b) = FakeNetwork::pair(node(&[human()]), node(&[human()]));
    let dir = private_dir();
    let mut s = session(&b, dir.path(), &human(), Vec::new());
    let (out, joined_now) = run(&mut s, join("news"), false).await;
    joined_now.expect("joined");
    assert_eq!(out, format!("joined #news as {}\n", human().as_str()));
    s.close().await;
    assert_eq!(joined(dir.path(), &human()), vec![ch("news")]);
    let mut next = session(&b, dir.path(), &human(), Vec::new());
    let (out, _) = run(&mut next, Verb::Channels, false).await;
    assert_eq!(out, "#news  joined  0 unread\n");
    next.close().await;
}

/// Section 4: `join` of a held channel answers with no daemon -- a stored
/// join's `already-joined`, the configuration's `settings` with no row
/// written -- while one not held needs the session: no daemon is exit 3
/// and writes nothing. Mutation: the held checks made after the session
/// is asked for -- `already-joined` is exit 3.
#[tokio::test(flavor = "multi_thread")]
async fn channels_join_of_a_held_channel_needs_no_daemon() {
    let (_a, b) = FakeNetwork::pair(node(&[human()]), node(&[human()]));
    let dir = private_dir();
    store(dir.path(), &human())
        .add_channel_join(&ch("news"), 1)
        .expect("a row");
    b.stop();
    let mut s = session_seeing(&b, dir.path(), &human(), vec![ch("room")], false);
    let me = human();
    let (out, held) = run(&mut s, join("news"), true).await;
    held.expect("already joined");
    assert_eq!(lines(&out)[0]["ending"], "already-joined", "{out}");
    assert_eq!(lines(&out)[0]["identity"], me.as_str(), "{out}");
    let (out, settings) = run(&mut s, join("room"), false).await;
    settings.expect("the configuration's");
    assert_eq!(out, format!("settings #room as {}\n", me.as_str()));
    let (out, none) = run(&mut s, join("other"), false).await;
    assert!(matches!(none, Err(Failure::Unreachable(_))), "{none:?}");
    assert!(out.is_empty(), "{out}");
    s.close().await;
    assert_eq!(joined(dir.path(), &me), vec![ch("news")], "nothing written");
}

/// Design acceptance 5: at 64 stored joins the 65th is refused by name,
/// `limit`, before any session is asked for -- here none could be -- and
/// writes nothing; a held channel is still answered. Mutation: the limit
/// not read from the Join page -- the session is asked for, exit 3.
#[tokio::test(flavor = "multi_thread")]
async fn the_65th_join_from_the_command_line_is_refused_by_name() {
    let (_a, b) = FakeNetwork::pair(node(&[human()]), node(&[human()]));
    let dir = private_dir();
    {
        let mut rows = store(dir.path(), &human());
        for i in 0..interweave_human_store::CHANNEL_JOIN_CAP {
            rows.add_channel_join(&ch(&format!("c{i}")), 1)
                .expect("a row");
        }
    }
    b.stop();
    let mut s = session_seeing(&b, dir.path(), &human(), Vec::new(), false);
    let (out, limit) = run(&mut s, join("late"), false).await;
    assert!(matches!(limit, Err(Failure::Refused(_))), "{limit:?}");
    assert_eq!(out, format!("limit #late as {}\n", human().as_str()));
    let (out, held) = run(&mut s, join("c5"), false).await;
    held.expect("held");
    assert!(out.starts_with("already-joined "), "{out}");
    s.close().await;
    assert_eq!(
        joined(dir.path(), &human()).len(),
        interweave_human_store::CHANNEL_JOIN_CAP
    );
}

// --- channels leave ------------------------------------------------------

/// `channels leave`, `confirm` the counts `--confirm leave --pending
/// --may-have-reached` carries, `None` without `--confirm leave`.
fn leave(channel: &str, confirm: Option<LeaveTold>) -> Verb {
    Verb::ChannelLeave {
        channel: ch(channel),
        confirm,
    }
}

/// The counts a confirming run carries: `pending` posts, `may_have_reached`
/// of them.
fn told(pending: u64, may_have_reached: u64) -> LeaveTold {
    LeaveTold {
        pending,
        may_have_reached,
    }
}

/// The pending posts of the first identity in the store in `dir`.
fn pending(dir: &Path) -> usize {
    store(dir, &human())
        .pending_outbound()
        .expect("the pending rows")
        .len()
}

/// A run over the store in `dir`, as `session`, with `posts` posts to
/// `#news` committed pending before it starts, as an earlier run with no
/// session leaves them: never attempted.
async fn with_posts(node: &FakeNode, dir: &Path, posts: usize) -> Session<FakeNode, FakeNode> {
    use interweave_human_app_core::Command;
    let mut side = crate::side(
        node.clone(),
        node.clone(),
        store(dir, &human()),
        ClientConfig {
            client_kind: "human-client".to_owned(),
            endpoints: vec![human()],
            channels: Vec::new(),
            max_payload_bytes: 49_152,
        },
        &human(),
    )
    .expect("the side");
    for _ in 0..posts {
        side.execute(
            Command::Send {
                key: ConversationKey::Channel(ch("news")),
                draft: "waiting".to_owned(),
            },
            0,
        )
        .await;
    }
    Session::new(side, || Some(true)).expect("a session")
}

/// A stored join of `#news` in a fresh store: its directory.
fn joined_news() -> tempfile::TempDir {
    let dir = private_dir();
    store(dir.path(), &human())
        .add_channel_join(&ch("news"), 1)
        .expect("a row");
    dir
}

/// Section 4: `channels leave` without `--confirm leave` prints what the
/// Leave would do -- `would-leave`, the counts, naming the identity --
/// leaves nothing and exits 1. Mutation: `confirm` not read -- the
/// channel is left.
#[tokio::test(flavor = "multi_thread")]
async fn leave_without_confirm_lists_and_changes_nothing() {
    let (_a, b) = FakeNetwork::pair(node(&[human()]), node(&[human()]));
    let dir = joined_news();
    let mut s = with_posts(&b, dir.path(), 0).await;
    let (out, listed) = run(&mut s, leave("news", None), true).await;
    assert!(matches!(listed, Err(Failure::Refused(_))), "{listed:?}");
    let line = &lines(&out)[0];
    assert_eq!(line["ending"], "would-leave", "{out}");
    assert_eq!(line["identity"], human().as_str());
    assert_eq!(
        (
            &line["unread"],
            &line["kept"],
            &line["pending"],
            &line["left"]
        ),
        (
            &Value::from(0),
            &Value::from(0),
            &Value::from(0),
            &Value::from(false)
        )
    );
    s.close().await;
    assert_eq!(joined(dir.path(), &human()), vec![ch("news")], "kept");
}

/// STATE.md, A 2026-12-05: "the confirming run carries the count the
/// person confirmed". The listing run prints the flags that carry the
/// count it showed, two posts (text and JSON); a confirming run carrying
/// three -- fewer waiting than confirmed refuses nothing -- leaves, and
/// `cancelled` is the store's own count, two, both gone with the stored
/// join. Mutations: the confirmed count not carried (0) -- refused
/// `more-pending`; `cancelled` printed from the count carried -- 3.
#[tokio::test(flavor = "multi_thread")]
async fn leave_with_confirm_cancels_the_pending_posts_and_says_how_many() {
    let (_a, b) = FakeNetwork::pair(node(&[human()]), node(&[human()]));
    let dir = joined_news();
    let mut s = with_posts(&b, dir.path(), 2).await;
    assert_eq!(pending(dir.path()), 2, "the premise");
    let (out, _) = run(&mut s, leave("news", None), false).await;
    assert!(
        out.ends_with("to leave, add: --confirm leave --pending 2\n"),
        "{out}"
    );
    let (out, _) = run(&mut s, leave("news", None), true).await;
    assert_eq!(
        lines(&out)[0]["confirm"],
        "--confirm leave --pending 2",
        "{out}"
    );
    let (out, left) = run(&mut s, leave("news", Some(told(3, 0))), false).await;
    left.expect("left");
    assert_eq!(
        out,
        format!(
            "left #news as {}\ncancelled 2 posts waiting to be sent\n",
            human().as_str()
        )
    );
    s.close().await;
    assert_eq!(pending(dir.path()), 0, "cancelled in the transaction");
    assert!(joined(dir.path(), &human()).is_empty(), "the row is gone");
}

/// STATE.md: the confirming run "is refused where the recount is
/// higher". Two posts wait and the run confirmed one: `more-pending` with
/// the recount and the count confirmed, exit 1, nothing cancelled and
/// the stored join kept. Mutation: the recount not compared with the
/// count confirmed -- the dialog's own count is carried and both posts
/// are cancelled.
#[tokio::test(flavor = "multi_thread")]
async fn a_leave_whose_recount_is_higher_than_confirmed_is_refused_and_changes_nothing() {
    let (_a, b) = FakeNetwork::pair(node(&[human()]), node(&[human()]));
    let dir = joined_news();
    let mut s = with_posts(&b, dir.path(), 2).await;
    let (out, refused) = run(&mut s, leave("news", Some(told(1, 0))), false).await;
    assert!(matches!(refused, Err(Failure::Refused(_))), "{refused:?}");
    assert_eq!(
        out,
        format!(
            "more-pending #news as {} pending 2 may-have-reached 0 confirmed 1 \
             may-have-reached 0\n",
            human().as_str()
        )
    );
    let (out, _) = run(&mut s, leave("news", Some(told(1, 0))), true).await;
    let line = &lines(&out)[0];
    assert_eq!(
        (&line["ending"], &line["pending"], &line["confirmed"]),
        (
            &Value::from("more-pending"),
            &Value::from(2),
            &Value::from(1)
        ),
        "{out}"
    );
    s.close().await;
    assert_eq!(pending(dir.path()), 2, "none cancelled");
    assert_eq!(joined(dir.path(), &human()), vec![ch("news")], "kept");
}

/// A run over the store in `dir` with two posts to `#news` pending, the
/// first attempted before the run starts -- as a run whose send went out
/// and was not answered leaves it -- so it may have reached the channel.
async fn with_one_attempted(node: &FakeNode, dir: &Path) -> Session<FakeNode, FakeNode> {
    with_posts(node, dir, 2).await.close().await;
    let mut held = store(dir, &human());
    let first = held.pending_outbound().expect("the pending rows")[0].row_id;
    held.record_attempt(first, 1).expect("an attempt");
    drop(held);
    with_posts(node, dir, 0).await
}

/// STATE.md, A 2026-12-07: the listing prints both counts and the flags
/// that carry both, and its refusal does not repeat the flags; a
/// confirming run carrying both leaves and tells back what the store
/// cancelled, here the counts confirmed (ux REPLY 01a25e6a),
/// and both posts, the attempted one too, are gone with the stored join.
/// Mutations: `--may-have-reached` left out of the flags printed -- the
/// flags read `--pending 2` alone; the may-have-reached count not told
/// on the `cancelled` line -- `cancelled 2` alone, and its JSON field
/// missing.
#[tokio::test(flavor = "multi_thread")]
async fn leave_confirming_both_counts_cancels_the_attempted_post_too() {
    let (_a, b) = FakeNetwork::pair(node(&[human()]), node(&[human()]));
    let dir = joined_news();
    let mut s = with_one_attempted(&b, dir.path()).await;
    let (out, refused) = run(&mut s, leave("news", None), false).await;
    assert_eq!(
        refused.expect_err("not confirmed").message(),
        "the channel is still joined: the leave was not confirmed (stdout's last line gives the \
         flags to add)"
    );
    assert!(
        out.contains("cancels 2 posts waiting to be sent, 1 of which may already have arrived"),
        "{out}"
    );
    assert!(
        out.ends_with("to leave, add: --confirm leave --pending 2 --may-have-reached 1\n"),
        "{out}"
    );
    let (out, _) = run(&mut s, leave("news", None), true).await;
    let line = &lines(&out)[0];
    assert_eq!(
        (
            &line["pending"],
            &line["may_have_reached"],
            &line["confirm"]
        ),
        (
            &Value::from(2),
            &Value::from(1),
            &Value::from("--confirm leave --pending 2 --may-have-reached 1")
        ),
        "{out}"
    );
    let (out, left) = run(&mut s, leave("news", Some(told(2, 1))), false).await;
    left.expect("left");
    assert_eq!(
        out,
        format!(
            "left #news as {}\ncancelled 2 posts waiting to be sent, 1 of which may already have \
             arrived\n",
            human().as_str()
        )
    );
    s.close().await;
    assert_eq!(pending(dir.path()), 0, "cancelled in the transaction");
    assert!(joined(dir.path(), &human()).is_empty(), "the row is gone");
    let dir = joined_news();
    let mut s = with_one_attempted(&b, dir.path()).await;
    let (out, left) = run(&mut s, leave("news", Some(told(2, 1))), true).await;
    left.expect("left");
    let line = &lines(&out)[0];
    assert_eq!(
        (&line["cancelled"], &line["may_have_reached"]),
        (&Value::from(2), &Value::from(1)),
        "{out}"
    );
    s.close().await;
}

/// STATE.md, A 2026-12-07: the confirming run is refused where the
/// recount is higher "in the posts that hold an attempt", the total no
/// higher. Two posts wait, one of which may have reached; the run
/// confirmed two and none of them as such: `more-pending` with both
/// recounts and both counts confirmed, exit 1, nothing cancelled and the
/// stored join kept. Mutation: the pre-check comparing the total alone --
/// the dialog's own counts are carried and both posts are cancelled.
#[tokio::test(flavor = "multi_thread")]
async fn a_leave_whose_recount_is_higher_only_in_may_have_reached_is_refused() {
    let (_a, b) = FakeNetwork::pair(node(&[human()]), node(&[human()]));
    let dir = joined_news();
    let mut s = with_one_attempted(&b, dir.path()).await;
    let (out, refused) = run(&mut s, leave("news", Some(told(2, 0))), false).await;
    assert!(matches!(refused, Err(Failure::Refused(_))), "{refused:?}");
    assert_eq!(
        out,
        format!(
            "more-pending #news as {} pending 2 may-have-reached 1 confirmed 2 \
             may-have-reached 0\n",
            human().as_str()
        )
    );
    let (out, _) = run(&mut s, leave("news", Some(told(2, 0))), true).await;
    let line = &lines(&out)[0];
    assert_eq!(
        (
            &line["ending"],
            &line["pending"],
            &line["may_have_reached"],
            &line["confirmed"],
            &line["confirmed_may_have_reached"]
        ),
        (
            &Value::from("more-pending"),
            &Value::from(2),
            &Value::from(1),
            &Value::from(2),
            &Value::from(0)
        ),
        "{out}"
    );
    s.close().await;
    assert_eq!(pending(dir.path()), 2, "none cancelled");
    assert_eq!(joined(dir.path(), &human()), vec![ch("news")], "kept");
}

/// Design §7.3: Leave needs no session. `--confirm leave` of a channel
/// no post waits for deletes the stored join, prints `left` and
/// `cancelled 0` naming the identity, and opens no session on the node;
/// the next run lists nothing. Mutation: the Leave carried out by a full
/// step, the facade turned -- a session opens.
#[tokio::test(flavor = "multi_thread")]
async fn leave_with_confirm_deletes_the_stored_join_and_opens_no_session() {
    let (_a, b) = FakeNetwork::pair(node(&[human()]), node(&[human()]));
    let dir = joined_news();
    let mut s = with_posts(&b, dir.path(), 0).await;
    let (out, left) = run(&mut s, leave("news", Some(told(0, 0))), false).await;
    left.expect("left");
    assert_eq!(
        out,
        format!(
            "left #news as {}\ncancelled 0 posts waiting to be sent\n",
            human().as_str()
        )
    );
    assert_eq!(b.open_sessions(), 0, "no session opened");
    s.close().await;
    assert!(joined(dir.path(), &human()).is_empty(), "the row is gone");
    let mut next = session(&b, dir.path(), &human(), Vec::new());
    let (out, _) = run(&mut next, Verb::Channels, false).await;
    assert!(out.is_empty(), "{out}");
    next.close().await;
}

/// Section 4: the configuration's channel is refused by name,
/// `settings`, though a stored join names it too -- the configuration
/// decides, and the side refuses its Leave as well -- and a channel not
/// joined is refused as `not-joined`; each exit 1, nothing changed.
/// Mutation: the configuration's standing not checked -- the run asks for
/// counts the side refuses and ends exit 5, no token.
#[tokio::test(flavor = "multi_thread")]
async fn the_configurations_channel_and_one_not_joined_are_refused_by_name() {
    let (_a, b) = FakeNetwork::pair(node(&[human()]), node(&[human()]));
    let dir = private_dir();
    store(dir.path(), &human())
        .add_channel_join(&ch("room"), 1)
        .expect("a row");
    let mut s = session(&b, dir.path(), &human(), vec![ch("room")]);
    let me = human();
    let (out, settings) = run(&mut s, leave("room", Some(told(0, 0))), false).await;
    assert!(matches!(settings, Err(Failure::Refused(_))), "{settings:?}");
    assert_eq!(out, format!("settings #room as {}\n", me.as_str()));
    let (out, none) = run(&mut s, leave("other", Some(told(0, 0))), true).await;
    assert!(matches!(none, Err(Failure::Refused(_))), "{none:?}");
    assert_eq!(lines(&out)[0]["ending"], "not-joined", "{out}");
    s.close().await;
    assert_eq!(joined(dir.path(), &me), vec![ch("room")], "kept");
}

/// The four forms of a done Leave's result line (language-culture-en
/// REPLY 01a25fc7): the noun says what is counted, and one post of one
/// that may have arrived is said without "1 of which".
#[test]
fn a_leaves_result_line_names_what_it_counts_in_four_forms() {
    assert_eq!(
        crate::channels::cancelled_line(0, 0),
        "cancelled 0 posts waiting to be sent"
    );
    assert_eq!(
        crate::channels::cancelled_line(1, 0),
        "cancelled 1 post waiting to be sent"
    );
    assert_eq!(
        crate::channels::cancelled_line(3, 0),
        "cancelled 3 posts waiting to be sent"
    );
    assert_eq!(
        crate::channels::cancelled_line(1, 1),
        "cancelled 1 post waiting to be sent, which may already have arrived"
    );
    assert_eq!(
        crate::channels::cancelled_line(3, 2),
        "cancelled 3 posts waiting to be sent, 2 of which may already have arrived"
    );
}
