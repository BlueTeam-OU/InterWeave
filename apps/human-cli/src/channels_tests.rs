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
use interweave_human_ui_model::{ChannelStanding, ConversationKey};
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
    Session::new(side, || Some(true)).expect("a session")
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
