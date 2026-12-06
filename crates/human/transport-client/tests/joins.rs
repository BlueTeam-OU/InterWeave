// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The session's half of an identity's joined channels (`STATE.md`, "An
//! identity's joined channels", A 2026-12-03 and A 2026-12-03 (ii)), on
//! the facade shape agreed with the client lane by message (`01a23a49-8a7e`,
//! `01a23a4a-b33e`, `01a23a4c-8458`): a refused row leaves the session open,
//! a Join with no answer is ended by the client, a Try again joins a
//! refused row with no restart, and a post reaching the session after a
//! Leave is dropped uncommitted. Each is read where the
//! caller reads it -- the facade's answers, the store's unread rows -- and
//! the fake's own membership, which is what decides whether a later post
//! of the channel reaches the session at all.

#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

mod common;

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

use interweave_human_store::{HumanStore, StoreOptions};
use interweave_human_transport_client::{
    ClientConfig, JOIN_WAIT_MS, JoinError, JoinRefusal, JoinStarted, LeaveError, SessionState,
    TransportClient,
};
use interweave_local_client_api::{
    DataCapability, DataSessionBinding, DataSessionPort, SessionEvent, SessionRequest,
};
use interweave_local_client_fake::{FakeConfig, FakeEndpoint, FakeNetwork, FakeNode, FakeSession};
use interweave_profile_identity::ProfileIdentity;
use interweave_test_support::endpoint_keys::endpoint_id;
use interweave_transport_api::{
    BroadcastMessageV1, ChannelId, DirectDestination, EndpointId, MediaType, MessageId, Payload,
    TransportError, TransportIdentity,
};

const LIMIT: usize = 49_152;

fn human() -> EndpointId {
    endpoint_id("human")
}

fn agent() -> EndpointId {
    endpoint_id("agent")
}

fn ch(name: &str) -> ChannelId {
    ChannelId::parse(name).expect("valid")
}

fn node_config() -> FakeConfig {
    FakeConfig {
        peer: ProfileIdentity::generate()
            .transport_identity()
            .expect("peer id"),
        endpoints: vec![
            FakeEndpoint::open(human(), false),
            FakeEndpoint::open(agent(), true),
        ],
        default_endpoint: Some(human()),
        queue_bound: 16,
    }
}

fn memory() -> HumanStore {
    HumanStore::open_in_memory(&human(), StoreOptions::default()).expect("store")
}

/// What the binding under the facade does with a membership command.
#[derive(Default)]
struct Script {
    /// Joins of these are refused, as the runtime refuses a full table.
    refuse: BTreeSet<ChannelId>,
    /// Joins of these are made on the node and never answered: an answer
    /// lost on its way back.
    unanswered: BTreeSet<ChannelId>,
    /// Every leave asked, in order.
    leaves: Vec<ChannelId>,
    /// Every join asked, in order.
    joins: Vec<ChannelId>,
}

/// A binding over a fake node whose sessions follow a [`Script`].
#[derive(Clone)]
struct Scripted {
    node: FakeNode,
    script: Arc<Mutex<Script>>,
}

struct ScriptedSession {
    inner: FakeSession,
    script: Arc<Mutex<Script>>,
}

impl DataSessionBinding for Scripted {
    type Session = ScriptedSession;

    async fn open(&self, request: SessionRequest) -> Result<ScriptedSession, TransportError> {
        Ok(ScriptedSession {
            inner: self.node.open(request).await?,
            script: Arc::clone(&self.script),
        })
    }
}

impl DataSessionPort for ScriptedSession {
    fn session(&self) -> &interweave_local_client_api::LocalDataSession {
        self.inner.session()
    }

    async fn join(&self, channel: ChannelId) -> Result<(), TransportError> {
        let (refuse, unanswered) = {
            let mut script = self.script.lock().unwrap();
            script.joins.push(channel.clone());
            (
                script.refuse.contains(&channel),
                script.unanswered.contains(&channel),
            )
        };
        if refuse {
            return Err(TransportError::Overloaded);
        }
        self.inner.join(channel).await?;
        if unanswered {
            std::future::pending::<()>().await;
        }
        Ok(())
    }

    async fn leave(&self, channel: ChannelId) -> Result<(), TransportError> {
        self.script.lock().unwrap().leaves.push(channel.clone());
        self.inner.leave(channel).await
    }

    async fn broadcast(
        &self,
        channel: ChannelId,
        message: BroadcastMessageV1,
    ) -> Result<(), TransportError> {
        self.inner.broadcast(channel, message).await
    }

    async fn send_direct(
        &self,
        destination: DirectDestination,
        message_id: MessageId,
        payload: Payload,
    ) -> Result<EndpointId, TransportError> {
        self.inner
            .send_direct(destination, message_id, payload)
            .await
    }

    async fn events(&self, max: usize) -> Result<Vec<SessionEvent>, TransportError> {
        self.inner.events(max).await
    }

    async fn ready(&self) -> Result<(), TransportError> {
        self.inner.ready().await
    }

    async fn query_endpoints(
        &self,
        peer: TransportIdentity,
    ) -> Result<interweave_transport_api::EndpointDirectoryV1, TransportError> {
        self.inner.query_endpoints(peer).await
    }

    async fn close(self) -> Result<Vec<SessionEvent>, interweave_local_client_api::CloseError> {
        self.inner.close().await
    }
}

type Client = TransportClient<Scripted, FakeNode>;

/// A receiver on node `b` holding `configured` from its configuration and
/// `rows` from its store, and a raw publisher on node `a`.
async fn setup(
    configured: &[&str],
    rows: &[&str],
    script: Script,
) -> (Client, FakeSession, Arc<Mutex<Script>>, FakeNode) {
    let (a, b) = FakeNetwork::pair(node_config(), node_config());
    let script = Arc::new(Mutex::new(script));
    let client = TransportClient::new(
        Scripted {
            node: b.clone(),
            script: Arc::clone(&script),
        },
        b.clone(),
        memory().speaking_as(human()),
        ClientConfig {
            client_kind: "human-client".to_owned(),
            endpoints: vec![human()],
            channels: configured.iter().map(|c| ch(c)).collect(),
            max_payload_bytes: LIMIT,
        },
        Box::new(|| 1_786_600_000_000),
        0,
    )
    .expect("pending rows read")
    .joining(rows.iter().map(|c| ch(c)));
    let publisher = a
        .open(
            SessionRequest::new(
                "raw",
                Some(agent()),
                [DataCapability::Commands, DataCapability::Events],
            )
            .expect("bounds"),
        )
        .await
        .expect("opens");
    (client, publisher, script, b)
}

/// Publish one human-chat post to `channel`, the publisher joining it
/// first (the fake publishes only to a joined channel).
async fn publish(from: &FakeSession, channel: &str, id: u8) {
    from.join(ch(channel)).await.expect("publisher joins");
    let envelope = serde_json::json!({
        "v": 2,
        "kind": "text",
        "app_message_id": format!("{id:032x}"),
        "text": "post",
    });
    from.broadcast(
        ch(channel),
        BroadcastMessageV1 {
            message_id: MessageId::from_bytes([id; 16]),
            sent_at_ms: 0,
            payload: Payload::at_ceiling(
                Some(
                    MediaType::parse("application/vnd.interweave-human-chat+json;v=2")
                        .expect("valid"),
                ),
                serde_json::to_vec(&envelope).expect("json"),
            )
            .expect("fits"),
        },
    )
    .await
    .expect("published");
}

fn unread_rows(store: &mut HumanStore) -> usize {
    let mut n = 0;
    let mut after = None;
    loop {
        let page = store
            .unread_inbound_page(after, interweave_human_store::PageLimits::default())
            .expect("page");
        n += page.items.len();
        match page.next {
            Some(next) => after = Some(next),
            None => return n,
        }
    }
}

async fn ready(c: &mut Client, now: u64) {
    c.tick(now).await;
    assert!(
        matches!(c.session_state(), SessionState::Ready { .. }),
        "{:?}",
        c.session_state()
    );
}

// --- 2. a refused stored join -------------------------------------------

/// A row whose join the session refuses stays a row and is named; the
/// session stays open and holds the rows it did join, so their posts are
/// committed. Mutation: a row's refusal failing the open, as a configured
/// channel's does -- the session is `Reconnecting`.
#[tokio::test]
async fn a_refused_row_leaves_the_session_open_and_is_named() {
    let (mut c, publisher, _, _) = setup(
        &["room"],
        &["kept", "full"],
        Script {
            refuse: BTreeSet::from([ch("full")]),
            ..Script::default()
        },
    )
    .await;
    ready(&mut c, 0).await;
    assert_eq!(c.refused_rows(), &BTreeSet::from([ch("full")]));
    publish(&publisher, "kept", 1).await;
    let got = c.drain_inbound(16, 1).await;
    assert_eq!(
        got.len(),
        1,
        "the session joined the row it was not refused"
    );
    assert_eq!(unread_rows(c.store_mut()), 1);
}

/// The control beside it: a CONFIGURED channel's refusal still fails the
/// whole open, as before the amendment.
#[tokio::test]
async fn a_refused_configured_channel_still_fails_the_open() {
    let (mut c, _, _, _) = setup(
        &["room"],
        &["kept"],
        Script {
            refuse: BTreeSet::from([ch("room")]),
            ..Script::default()
        },
    )
    .await;
    c.tick(0).await;
    assert!(
        matches!(c.session_state(), SessionState::Reconnecting { .. }),
        "{:?}",
        c.session_state()
    );
}

/// The person's Join the session refuses is answered `Refused`, holds no
/// row, and the channel's posts are not committed.
#[tokio::test]
async fn a_join_the_session_refuses_is_answered_refused() {
    let (mut c, _, _, _) = setup(
        &[],
        &[],
        Script {
            refuse: BTreeSet::from([ch("full")]),
            ..Script::default()
        },
    )
    .await;
    ready(&mut c, 0).await;
    assert_eq!(c.join(ch("full"), 0), Ok(JoinStarted::Asked));
    c.tick(1).await;
    assert_eq!(
        c.take_join_answers(),
        vec![(ch("full"), Err(JoinRefusal::Refused))]
    );
}

// --- 3. a join whose answer is lost -------------------------------------

/// A Join the session made and never answered is answered `Lost` at its
/// bound, and the client leaves the channel: a post of it published after
/// that no longer reaches the session. Before the bound it is unanswered
/// and its posts are committed, the Join counting as its row. Mutation:
/// no leave at the bound -- the later post is delivered and the leave
/// list is empty.
#[tokio::test]
async fn a_join_never_answered_is_lost_and_left_at_its_bound() {
    let (mut c, publisher, script, _) = setup(
        &[],
        &[],
        Script {
            unanswered: BTreeSet::from([ch("lost")]),
            ..Script::default()
        },
    )
    .await;
    ready(&mut c, 0).await;
    assert_eq!(c.join(ch("lost"), 0), Ok(JoinStarted::Asked));
    c.tick(1).await;
    assert!(c.take_join_answers().is_empty(), "no answer yet");
    // The control: the node made the join, and while the Join is on its
    // way its posts are committed.
    publish(&publisher, "lost", 1).await;
    assert_eq!(c.drain_inbound(16, 2).await.len(), 1);
    c.tick(JOIN_WAIT_MS).await;
    assert_eq!(
        c.take_join_answers(),
        vec![(ch("lost"), Err(JoinRefusal::Lost))]
    );
    // The leave the bound asked is polled by the next tick.
    c.tick(JOIN_WAIT_MS + 1).await;
    assert_eq!(script.lock().unwrap().leaves, vec![ch("lost")]);
    publish(&publisher, "lost", 2).await;
    assert!(c.drain_inbound(16, JOIN_WAIT_MS + 2).await.is_empty());
    assert_eq!(c.dropped_not_joined(), 0, "nothing reached the session");
    assert_eq!(unread_rows(c.store_mut()), 1, "what was taken for it stays");
}

/// A post of a person's Join still unanswered at the close, queued at the
/// session and handed back by its close, is dropped uncommitted and
/// counted, as `JoinRefusal::Lost` says: the close ends the Join before
/// it commits what it was handed. A row's post handed back by the same
/// close is committed (the control: the handback carries the posts).
/// Mutation: `session_ended` keeping the Join admitted, its future dropped,
/// until after the hold -- the Join's post is a row and nothing is dropped.
#[tokio::test]
async fn a_post_of_a_join_unanswered_at_the_close_is_dropped() {
    let (mut c, publisher, _, _) = setup(
        &[],
        &["news"],
        Script {
            unanswered: BTreeSet::from([ch("lost")]),
            ..Script::default()
        },
    )
    .await;
    ready(&mut c, 0).await;
    assert_eq!(c.join(ch("lost"), 0), Ok(JoinStarted::Asked));
    c.tick(1).await;
    assert!(c.take_join_answers().is_empty(), "no answer yet");
    // Queued at the session, never drained: the close hands both back.
    publish(&publisher, "news", 1).await;
    publish(&publisher, "lost", 2).await;
    c.close().await;
    assert_eq!(
        c.take_join_answers(),
        vec![(ch("lost"), Err(JoinRefusal::Lost))]
    );
    assert_eq!(c.dropped_not_joined(), 1, "the Join's post, dropped");
    assert_eq!(unread_rows(c.store_mut()), 1, "only the row's post");
}

/// A Join answered joined whose row the caller could not commit is left
/// by the client. Mutation: `join_not_committed` asking no leave.
#[tokio::test]
async fn a_join_whose_row_did_not_commit_is_left() {
    let (mut c, publisher, script, _) = setup(&[], &[], Script::default()).await;
    ready(&mut c, 0).await;
    assert_eq!(c.join(ch("news"), 0), Ok(JoinStarted::Asked));
    c.tick(1).await;
    assert_eq!(c.take_join_answers(), vec![(ch("news"), Ok(()))]);
    c.join_not_committed(&ch("news"), 2);
    c.tick(3).await;
    assert_eq!(script.lock().unwrap().leaves, vec![ch("news")]);
    publish(&publisher, "news", 1).await;
    assert!(c.drain_inbound(16, 4).await.is_empty());
}

// --- 4. a post after a Leave --------------------------------------------

/// A post of a row's channel queued at the session before the Leave was
/// answered is dropped uncommitted once the Leave is made; the same post
/// before the Leave is committed (the control). Mutation: the commit
/// filter admitting every channel -- the second post is a row.
#[tokio::test]
async fn a_post_after_a_leave_is_dropped_uncommitted() {
    let (mut c, publisher, _, _) = setup(&[], &["news"], Script::default()).await;
    ready(&mut c, 0).await;
    publish(&publisher, "news", 1).await;
    assert_eq!(c.drain_inbound(16, 1).await.len(), 1, "a row's post");
    // Queued at the session, then the Leave: the caller deleted the row.
    publish(&publisher, "news", 2).await;
    assert_eq!(c.leave(&ch("news"), 2), Ok(()));
    assert!(c.drain_inbound(16, 3).await.is_empty());
    assert_eq!(c.dropped_not_joined(), 1);
    assert_eq!(unread_rows(c.store_mut()), 1, "only the post before it");
}

/// A post that still reaches the session because the leave failed is
/// dropped as well: the filter, not the leave, keeps it out.
#[tokio::test]
async fn a_post_reaching_the_session_after_a_failed_leave_is_dropped() {
    let (mut c, publisher, _, _) = setup(&[], &["news"], Script::default()).await;
    ready(&mut c, 0).await;
    // The leave is never polled: no tick runs between the Leave and the
    // post, so the node still holds the join.
    assert_eq!(c.leave(&ch("news"), 1), Ok(()));
    publish(&publisher, "news", 1).await;
    assert!(c.drain_inbound(16, 2).await.is_empty());
    assert_eq!(c.dropped_not_joined(), 1);
    assert_eq!(unread_rows(c.store_mut()), 0);
}

// --- 1. the calls' immediate answers ------------------------------------

#[tokio::test]
async fn join_and_leave_answer_the_configuration_held_and_no_session() {
    let (mut c, _, script, _) = setup(&["room"], &["news"], Script::default()).await;
    assert_eq!(c.join(ch("other"), 0), Err(JoinError::NoSession));
    assert_eq!(c.join(ch("room"), 0), Ok(JoinStarted::Configured));
    assert_eq!(c.join(ch("news"), 0), Ok(JoinStarted::Held));
    assert_eq!(c.leave(&ch("room"), 0), Err(LeaveError::Configured));
    assert_eq!(c.leave(&ch("other"), 0), Err(LeaveError::NotHeld));
    ready(&mut c, 0).await;
    assert_eq!(c.join(ch("news"), 1), Ok(JoinStarted::Held));
    c.tick(2).await;
    assert!(c.take_join_answers().is_empty(), "nothing was asked");
    assert!(script.lock().unwrap().leaves.is_empty());
}

/// A Join committed in this run is joined by the next open of the same
/// facade, and a row left is not (the client lane's addition, 01a23a4c).
/// Mutation: an open joining only the rows given at the start -- the
/// committed channel's post is not delivered after the reopen.
#[tokio::test]
async fn a_reopen_joins_the_rows_as_they_stand() {
    let (mut c, publisher, _, node) = setup(&[], &["old"], Script::default()).await;
    ready(&mut c, 0).await;
    assert_eq!(c.join(ch("new"), 0), Ok(JoinStarted::Asked));
    c.tick(1).await;
    assert_eq!(c.take_join_answers(), vec![(ch("new"), Ok(()))]);
    c.join_committed(&ch("new"), 1);
    assert_eq!(c.leave(&ch("old"), 1), Ok(()));
    // The daemon restarts: the facade finds its session ended and opens
    // another on its timer.
    node.restart();
    assert!(c.drain_inbound(16, 2).await.is_empty());
    assert!(
        matches!(c.session_state(), SessionState::Reconnecting { .. }),
        "{:?}",
        c.session_state()
    );
    ready(&mut c, 3_600_000).await;
    publish(&publisher, "new", 1).await;
    publish(&publisher, "old", 2).await;
    assert_eq!(c.drain_inbound(16, 3_600_001).await.len(), 1);
    assert_eq!(c.dropped_not_joined(), 0, "the reopen joined no left row");
    assert!(c.refused_rows().is_empty());
}

/// A Join answered joined whose row commits only after a reopen is
/// joined by the session that reopen made: the session that answered it
/// ended, its join with it, and the reopen did not ask a channel no row
/// held yet. `a_reopen_joins_the_rows_as_they_stand` is the control, the
/// same commit before the restart. Mutation: `join_committed` asking no
/// join -- the post after the commit is not delivered.
#[tokio::test]
async fn a_join_committed_after_a_reopen_is_joined_by_the_new_session() {
    let (mut c, publisher, script, node) = setup(&[], &[], Script::default()).await;
    ready(&mut c, 0).await;
    assert_eq!(c.join(ch("news"), 0), Ok(JoinStarted::Asked));
    c.tick(1).await;
    assert_eq!(c.take_join_answers(), vec![(ch("news"), Ok(()))]);
    // The daemon restarts before the caller commits the row.
    node.restart();
    assert!(c.drain_inbound(16, 2).await.is_empty());
    ready(&mut c, 3_600_000).await;
    c.join_committed(&ch("news"), 3_600_001);
    c.tick(3_600_002).await;
    publish(&publisher, "news", 1).await;
    assert_eq!(c.drain_inbound(16, 3_600_003).await.len(), 1);
    assert_eq!(script.lock().unwrap().joins, vec![ch("news"), ch("news")]);
    assert!(
        c.take_join_answers().is_empty(),
        "the Join was answered once"
    );
}

/// The same Join whose row does not commit asks no leave: the session
/// that held its join ended, and no later one joined it. Mutation:
/// `join_not_committed` leaving whatever the join's session.
#[tokio::test]
async fn a_join_not_committed_after_a_reopen_asks_no_leave() {
    let (mut c, publisher, script, node) = setup(&[], &[], Script::default()).await;
    ready(&mut c, 0).await;
    assert_eq!(c.join(ch("news"), 0), Ok(JoinStarted::Asked));
    c.tick(1).await;
    assert_eq!(c.take_join_answers(), vec![(ch("news"), Ok(()))]);
    node.restart();
    assert!(c.drain_inbound(16, 2).await.is_empty());
    ready(&mut c, 3_600_000).await;
    c.join_not_committed(&ch("news"), 3_600_001);
    c.tick(3_600_002).await;
    assert!(script.lock().unwrap().leaves.is_empty());
    assert_eq!(script.lock().unwrap().joins, vec![ch("news")]);
    publish(&publisher, "news", 1).await;
    assert!(c.drain_inbound(16, 3_600_003).await.is_empty());
}

// --- 5. Try again on a refused row --------------------------------------

/// A row refused at the open, then `full`'s table has room: Try again
/// joins it with no restart, it leaves `refused_rows`, and its posts are
/// committed. No `join_committed` is called: the row was committed
/// already. Mutation: the Try again's join answered without leaving
/// `refused` -- `refused_rows` still names it.
#[tokio::test]
async fn a_try_again_joins_a_refused_row() {
    let (mut c, publisher, script, _) = setup(
        &[],
        &["kept", "full"],
        Script {
            refuse: BTreeSet::from([ch("full")]),
            ..Script::default()
        },
    )
    .await;
    ready(&mut c, 0).await;
    assert_eq!(c.refused_rows(), &BTreeSet::from([ch("full")]));
    // The control: refused, the session does not hold the channel.
    publish(&publisher, "full", 1).await;
    assert!(c.drain_inbound(16, 1).await.is_empty());
    script.lock().unwrap().refuse.clear();
    assert_eq!(c.join_again(&ch("full"), 2), Ok(JoinStarted::Asked));
    c.tick(3).await;
    assert_eq!(c.take_join_answers(), vec![(ch("full"), Ok(()))]);
    assert!(c.refused_rows().is_empty());
    publish(&publisher, "full", 2).await;
    assert_eq!(c.drain_inbound(16, 4).await.len(), 1);
    assert_eq!(unread_rows(c.store_mut()), 1);
    // Joined now, a second Try again asks nothing, and the row is a row:
    // its Leave is answered.
    assert_eq!(c.join_again(&ch("full"), 5), Ok(JoinStarted::Held));
    assert_eq!(c.leave(&ch("full"), 5), Ok(()));
}

/// A Try again the session refuses again is answered `Refused`, and the
/// row stays refused. Mutation: a refused Try again dropped from
/// `refused` -- `refused_rows` is empty.
#[tokio::test]
async fn a_try_again_refused_again_stays_refused() {
    let (mut c, _, _, _) = setup(
        &[],
        &["full"],
        Script {
            refuse: BTreeSet::from([ch("full")]),
            ..Script::default()
        },
    )
    .await;
    ready(&mut c, 0).await;
    assert_eq!(c.join_again(&ch("full"), 1), Ok(JoinStarted::Asked));
    c.tick(2).await;
    assert_eq!(
        c.take_join_answers(),
        vec![(ch("full"), Err(JoinRefusal::Refused))]
    );
    assert_eq!(c.refused_rows(), &BTreeSet::from([ch("full")]));
}

/// Try again's answers at once: a configured channel, a row joined, a
/// channel no row holds, no session; and a second press while one is on
/// its way asks the session nothing and is answered once. Mutation: a
/// second press asking again -- two joins of `full` are asked.
#[tokio::test]
async fn a_try_again_answers_at_once_and_asks_once() {
    let (mut c, _, script, _) = setup(
        &["room"],
        &["kept", "full"],
        Script {
            refuse: BTreeSet::from([ch("full")]),
            ..Script::default()
        },
    )
    .await;
    assert_eq!(c.join_again(&ch("other"), 0), Err(JoinError::NotARow));
    assert_eq!(c.join_again(&ch("room"), 0), Ok(JoinStarted::Configured));
    ready(&mut c, 0).await;
    assert_eq!(c.join_again(&ch("kept"), 1), Ok(JoinStarted::Held));
    assert_eq!(c.join_again(&ch("other"), 1), Err(JoinError::NotARow));
    let opened = script.lock().unwrap().joins.len();
    {
        let mut script = script.lock().unwrap();
        script.refuse.clear();
        script.unanswered.insert(ch("full"));
    }
    assert_eq!(c.join_again(&ch("full"), 1), Ok(JoinStarted::Asked));
    c.tick(2).await;
    assert_eq!(c.join_again(&ch("full"), 3), Ok(JoinStarted::Asked));
    c.tick(4).await;
    assert_eq!(
        script.lock().unwrap().joins[opened..],
        [ch("full")],
        "the second press asked nothing"
    );
    c.tick(1 + JOIN_WAIT_MS).await;
    assert_eq!(
        c.take_join_answers(),
        vec![(ch("full"), Err(JoinRefusal::Lost))],
        "one answer for both presses"
    );
    assert_eq!(c.refused_rows(), &BTreeSet::from([ch("full")]));
}

/// A refused row's Try again with the session closed is refused
/// unasked: the only join the session saw is the open's.
#[tokio::test]
async fn a_try_again_with_no_session_is_refused_unasked() {
    let (mut c, _, script, _) = setup(
        &[],
        &["full"],
        Script {
            refuse: BTreeSet::from([ch("full")]),
            ..Script::default()
        },
    )
    .await;
    ready(&mut c, 0).await;
    c.close().await;
    assert_eq!(c.refused_rows(), &BTreeSet::from([ch("full")]));
    assert_eq!(c.join_again(&ch("full"), 1), Err(JoinError::NoSession));
    assert_eq!(script.lock().unwrap().joins, vec![ch("full")]);
}

/// The caller deletes the row while its Try again is on its way: no post
/// of the channel is committed from the Leave, and a join the Try again
/// made is left. Mutation: the Try again left holding the channel as
/// before -- the post is committed as a row's.
#[tokio::test]
async fn a_leave_during_a_try_again_commits_nothing_and_leaves() {
    let (mut c, publisher, script, _) = setup(
        &[],
        &["full"],
        Script {
            refuse: BTreeSet::from([ch("full")]),
            ..Script::default()
        },
    )
    .await;
    ready(&mut c, 0).await;
    {
        let mut script = script.lock().unwrap();
        script.refuse.clear();
        script.unanswered.insert(ch("full"));
    }
    assert_eq!(c.join_again(&ch("full"), 1), Ok(JoinStarted::Asked));
    // The node makes the join, and the Try again stays unanswered.
    c.tick(2).await;
    assert_eq!(c.leave(&ch("full"), 3), Ok(()));
    publish(&publisher, "full", 1).await;
    assert!(c.drain_inbound(16, 3).await.is_empty());
    assert_eq!(c.dropped_not_joined(), 1, "reached the session, dropped");
    // A person's Join after the Leave is the session's to answer, not
    // held by the orphaned Try again.
    assert_eq!(c.join(ch("full"), 3), Ok(JoinStarted::Asked));
}

/// The orphaned Try again answered joined: answered `Lost`, and the join
/// it made is left after the Leave's own. Mutation: no leave for it --
/// one leave only.
#[tokio::test]
async fn a_try_again_joined_after_its_leave_is_lost_and_left() {
    let (mut c, publisher, script, _) = setup(
        &[],
        &["full"],
        Script {
            refuse: BTreeSet::from([ch("full")]),
            ..Script::default()
        },
    )
    .await;
    ready(&mut c, 0).await;
    script.lock().unwrap().refuse.clear();
    assert_eq!(c.join_again(&ch("full"), 1), Ok(JoinStarted::Asked));
    // Deleted before any tick polls the join: the join is made after the
    // Leave's leave is asked.
    assert_eq!(c.leave(&ch("full"), 1), Ok(()));
    c.tick(2).await;
    assert_eq!(
        c.take_join_answers(),
        vec![(ch("full"), Err(JoinRefusal::Lost))]
    );
    c.tick(3).await;
    assert_eq!(script.lock().unwrap().leaves, vec![ch("full"), ch("full")]);
    publish(&publisher, "full", 1).await;
    assert!(c.drain_inbound(16, 4).await.is_empty());
    assert_eq!(c.dropped_not_joined(), 0, "the node holds no join of it");
}

/// A Leave of a channel only a person's Join on its way holds is
/// `NotHeld`; once its row is committed, the Leave is answered (the
/// control).
#[tokio::test]
async fn a_leave_of_a_channel_only_a_join_holds_is_not_held() {
    let (mut c, _, _, _) = setup(&[], &[], Script::default()).await;
    ready(&mut c, 0).await;
    assert_eq!(c.join(ch("news"), 0), Ok(JoinStarted::Asked));
    assert_eq!(c.leave(&ch("news"), 0), Err(LeaveError::NotHeld));
    c.tick(1).await;
    assert_eq!(c.take_join_answers(), vec![(ch("news"), Ok(()))]);
    assert_eq!(
        c.leave(&ch("news"), 1),
        Err(LeaveError::NotHeld),
        "answered, not committed"
    );
    c.join_committed(&ch("news"), 2);
    assert_eq!(c.leave(&ch("news"), 2), Ok(()));
}
