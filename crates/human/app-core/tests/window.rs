// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The windowed start (design/2026-10-27-start-window.md sections 3 and
//! 11) over a real store and the fake network: what the facade side reads
//! at a start, counted in rows, and what the model is given.
//!
//! What this does NOT prove: a memory figure, a real daemon, a real
//! window. A row count is what a test can hold; the time a start takes on
//! the phone is the device run's.

#![allow(clippy::expect_used, clippy::panic)]

mod common;

use interweave_human_app_core::{
    Command, FacadeSide, Failure, ModelSide, Opener, Surface, Update, WindowCommand,
};
use interweave_human_chat_protocol::{CardDraft, CardRoute, build_card};
use interweave_human_store::identity_key::IdentityKey;
use interweave_human_store::{
    AppMessageId, HumanStore, InboundKind, InboundOrigin, NewInbound, StoreOptions,
};
use interweave_human_transport_client::{ClientConfig, TransportClient};
use interweave_human_ui_model::{
    ConversationKey, Edge, Intent, MarkKind, PhotoAsk, PhotoState, READ_PROPOSAL_CAP, Reply,
    UiModel, ViewEvent, WindowEvent, WindowInput,
};
use interweave_local_client_fake::{FakeConfig, FakeEndpoint, FakeNetwork, FakeNode};
use interweave_profile_identity::ProfileIdentity;
use interweave_test_support::endpoint_keys::endpoint_id;
use interweave_transport_api::{EndpointId, MediaType, TransportIdentity};

const WALL: u64 = 1_786_600_000_000;

fn peer() -> TransportIdentity {
    ProfileIdentity::generate()
        .transport_identity()
        .expect("peer id")
}

/// The identity every side leases: the id its TEST-ONLY key derives
/// (ADR-0067), so a facade holding [`human_key`] may sign as it.
fn human() -> EndpointId {
    endpoint_id("human")
}

/// `human()`'s TEST-ONLY key, read from a filesystem-custody record laid
/// out by profile-config: the store makes a key only from a record or the
/// CSPRNG, and a CSPRNG key names another id.
fn human_key() -> IdentityKey {
    use interweave_human_store::identity_key::FilesystemCustody;
    use interweave_profile_config::endpoint_key;
    let signing = interweave_test_support::endpoint_keys::signing_key("human");
    let header = endpoint_key::header_bytes(
        endpoint_key::Custody::FilesystemOnly,
        human().as_str().as_bytes(),
        &signing.verifying_key().to_bytes(),
    )
    .expect("a header");
    let line = endpoint_key::encode_record(&header, &signing.to_bytes());
    IdentityKey::from_record(&line, "default", &human(), &FilesystemCustody).expect("opens")
}

fn node() -> FakeConfig {
    FakeConfig {
        peer: peer(),
        endpoints: vec![FakeEndpoint::open(human(), false)],
        default_endpoint: Some(human()),
        queue_bound: 16,
    }
}

fn facade(node: &FakeNode, store: HumanStore) -> FacadeSide<FakeNode, FakeNode> {
    let client = TransportClient::new(
        node.clone(),
        node.clone(),
        store,
        ClientConfig {
            client_kind: "human-client".to_owned(),
            endpoints: vec![human()],
            channels: vec![],
            max_payload_bytes: 49_152,
        },
        Box::new(|| WALL),
        0,
    )
    .expect("facade");
    FacadeSide::new(client, || WALL)
}

/// Message `n` from `from`, a text envelope as the facade commits one. Its
/// kind is left `Other`, as a store no client has classified holds it.
fn message(n: u32, from: &TransportIdentity, at: u64) -> NewInbound {
    let id = format!("{n:032x}");
    NewInbound {
        app_message_id: AppMessageId::parse(id.clone()).expect("an id"),
        origin: InboundOrigin {
            peer: from.clone(),
            endpoint: Some(human()),
            channel: None,
        },
        media_type: Some(
            MediaType::parse("application/vnd.interweave-human-chat+json;v=2").expect("media"),
        ),
        payload: format!(r#"{{"v":2,"kind":"text","app_message_id":"{id}","text":"message {n}"}}"#)
            .into_bytes(),
        received_at: at,
        kind: InboundKind::Other,
    }
}

/// A surface that draws nothing: it counts its renders and hands over the
/// window reports a test queues, as a view would.
#[derive(Default)]
struct Blind {
    renders: usize,
    window: Vec<WindowEvent>,
    events: Vec<ViewEvent>,
}

impl Surface for Blind {
    fn render(&mut self, _model: &UiModel) {
        self.renders += 1;
    }
    fn take_events(&mut self, _model: &UiModel) -> Vec<ViewEvent> {
        std::mem::take(&mut self.events)
    }
    fn take_window(&mut self) -> Vec<WindowEvent> {
        std::mem::take(&mut self.window)
    }
}

struct NoOpener;

impl Opener for NoOpener {
    fn open(&mut self, _destination: &str) {}
    fn ask_network_access(&mut self) {}
    fn authenticate(&mut self) {}
}

const CONVERSATIONS: u32 = 3;
const PER_CONVERSATION: u32 = 300;

/// A start reads one row per conversation, its newest, and none of a
/// backlog: three conversations of 300 unread rows are started from three
/// rows, every badge the store's count, and the model holds no row of
/// them. The first start pays the kinds' classification once, every row:
/// the control that shows the count is live. Mutation: the start
/// summarising by reading every row.
#[test]
fn a_start_reads_a_row_per_conversation_never_the_backlog() {
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    let peers: Vec<TransportIdentity> = (0..CONVERSATIONS).map(|_| peer()).collect();
    {
        let mut store = HumanStore::open(
            &path,
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        )
        .expect("store");
        let mut n = 0;
        for (i, from) in peers.iter().enumerate() {
            for at in 0..PER_CONVERSATION {
                n += 1;
                let at = u64::from(at) * 10 + u64::try_from(i).expect("small");
                store
                    .commit_unread_inbound(&message(n, from, at))
                    .expect("committed");
            }
        }
        let mut hidden = message(n + 1, &peers[0], 1);
        hidden.payload = b"no envelope".to_vec();
        store
            .commit_unread_inbound(&hidden)
            .expect("a row not shown");
    }
    let total = u64::from(CONVERSATIONS * PER_CONVERSATION) + 1;
    let (a, _b) = FakeNetwork::pair(node(), node());

    let mut first = facade(
        &a,
        HumanStore::open(
            &path,
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        )
        .expect("store"),
    );
    first.start().expect("started");
    assert!(
        first.rows_read() >= total,
        "the first start classifies every row: {}",
        first.rows_read()
    );
    drop(first);

    let mut side = facade(
        &a,
        HumanStore::open(
            &path,
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        )
        .expect("store"),
    );
    let start = side.start().expect("started");
    assert_eq!(
        side.rows_read(),
        u64::from(CONVERSATIONS),
        "one row per conversation"
    );
    assert_eq!(start.summaries.len(), peers.len());
    assert_eq!(start.undecodable_unread, 1);
    assert!(start.contacts.is_ok());

    let mut model = ModelSide::new(Blind::default(), NoOpener);
    model.apply(Update::Started(Box::new(start)));
    assert!(model.model().windowed());
    assert!(model.model().is_empty(), "no row of a conversation is held");
    for from in &peers {
        let key = ConversationKey::Direct {
            peer: from.clone(),
            endpoint: Some(human()),
        };
        let listed = model
            .model()
            .conversations()
            .into_iter()
            .find(|c| c.key == key)
            .expect("listed");
        assert_eq!(
            listed.unread,
            usize::try_from(PER_CONVERSATION).expect("small")
        );
        assert!(!listed.last.as_ref().unwrap().preview.shown().is_empty());
    }
    assert_eq!(model.hidden_rows(), 1);
    assert_eq!(
        model.model().rows_not_shown(),
        1,
        "the count reaches the model"
    );
}

const MEDIA: &str = "application/vnd.interweave-human-chat+json;v=2";

/// Card `n`, signed by `key` for the route `from` sends it on, with a
/// photo when one is given (its bytes as a share sends them).
fn card(
    n: u32,
    key: &IdentityKey,
    from: &TransportIdentity,
    at: u64,
    photo: Option<&[u8]>,
) -> NewInbound {
    let id = format!("{n:032x}");
    let text = build_card(
        &id,
        CardDraft {
            name: "Ada",
            surname: None,
            photo: photo.map(|p| ("image/jpeg", p)),
        },
        key.public_key(),
        CardRoute {
            source_peer: from,
            source_endpoint: &human(),
        },
        Some(at),
        |message| key.sign(message),
    )
    .expect("a card");
    NewInbound {
        app_message_id: AppMessageId::parse(id).expect("an id"),
        origin: InboundOrigin {
            peer: from.clone(),
            endpoint: Some(human()),
            channel: None,
        },
        media_type: Some(MediaType::parse(MEDIA).expect("media")),
        payload: text.into_bytes(),
        received_at: at,
        kind: InboundKind::Card,
    }
}

/// A model side started windowed over `side`, and every update kept.
struct Root {
    side: FacadeSide<FakeNode, FakeNode>,
    model: ModelSide<Blind, NoOpener>,
    updates: Vec<Update>,
}

impl Root {
    fn start(mut side: FacadeSide<FakeNode, FakeNode>) -> Self {
        let mut model = ModelSide::new(Blind::default(), NoOpener);
        model.apply(Update::Started(Box::new(side.start().expect("started"))));
        Self {
            side,
            model,
            updates: Vec::new(),
        }
    }

    /// The model side's turn, and every command it asks carried out.
    async fn turn(&mut self) {
        for command in self.model.turn() {
            self.execute(command).await;
        }
    }

    async fn execute(&mut self, command: Command) {
        for update in self.side.execute(command, 1).await {
            self.updates.push(update.clone());
            self.model.apply(update);
        }
    }

    fn model(&self) -> &UiModel {
        self.model.model()
    }
}

fn direct(from: &TransportIdentity) -> ConversationKey {
    ConversationKey::Direct {
        peer: from.clone(),
        endpoint: Some(human()),
    }
}

/// Opened, a conversation's rows come a page at a time from the store
/// through the facade, the newest first, until none remain: a backlog of
/// 100 is two pages, every row held once, and the edge then asks nothing.
/// Mutation: the ask's bound not handed to the store, so every page
/// repeats the first.
#[tokio::test]
async fn an_opened_conversation_pages_its_rows_in_from_the_store() {
    let from = peer();
    let mut store = HumanStore::open_in_memory(
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("store");
    for n in 1..=100 {
        let mut row = message(n, &from, u64::from(n));
        row.kind = InboundKind::Text;
        store.commit_unread_inbound(&row).expect("committed");
    }
    let (a, _b) = FakeNetwork::pair(node(), node());
    let mut root = Root::start(facade(&a, store));
    let key = direct(&from);
    root.model.window(WindowInput::Opened(key.clone()));
    root.turn().await;
    assert_eq!(root.model().messages(&key).len(), 64, "one page");
    for _ in 0..2 {
        root.model.window(WindowInput::Reached {
            conversation: key.clone(),
            edge: Edge::Top,
        });
        root.turn().await;
        root.model.window(WindowInput::Left {
            conversation: key.clone(),
            edge: Edge::Top,
        });
    }
    let held = root.model().messages(&key);
    assert_eq!(held.len(), 100, "every row, once");
    let pages = root
        .updates
        .iter()
        .filter(|u| matches!(u, Update::Page(_)))
        .count();
    assert_eq!(pages, 2, "the exhausted edge asks nothing more");
}

/// A conversation read and hidden leaves Chats of a model started from the
/// store's summaries, through the real store. Mutation: the windowed list
/// taking no account of the hide (`UiModel::conversations`).
#[tokio::test]
async fn a_read_conversation_hidden_leaves_the_windowed_list() {
    let from = peer();
    let (a, _b) = FakeNetwork::pair(node(), node());
    let mut root = Root::start(facade(&a, texts(&from, 2)));
    let key = direct(&from);
    let listed = |root: &Root| root.model().conversations().iter().any(|c| c.key == key);
    assert!(listed(&root));

    root.model.window(WindowInput::Opened(key.clone()));
    root.turn().await;
    let reads = root.model().conversation_viewed(&key, true);
    assert_eq!(reads.len(), 2);
    root.model
        .surface_mut()
        .events
        .extend(reads.into_iter().map(ViewEvent::Intent));
    root.turn().await;
    root.model.window(WindowInput::Closed(key.clone()));
    root.turn().await;
    assert!(listed(&root), "read, and still listed");
    assert!(root.model().conversation_hide_offered(&key));

    root.model
        .surface_mut()
        .events
        .push(ViewEvent::Intent(Intent::HideConversation(key.clone())));
    root.turn().await;
    assert!(!listed(&root), "hidden");
    root.turn().await;
    assert!(!listed(&root), "and stays hidden");
}

/// Paging a conversation of more unread cards than the read proposals the
/// session holds (`READ_PROPOSAL_CAP`) stops at that bound, with the limit
/// row, while each shown card is read: no read proposal is evicted and the
/// facade still holds the copy of the first, which a Decline needs
/// (architect-cto's ruling on j68 B2). Mutation: the page's room taken
/// from the session's items alone, ignoring the proposals'.
#[tokio::test]
async fn paging_past_the_read_proposal_bound_evicts_none_and_loses_no_copy() {
    let from = peer();
    let key = human_key();
    let mut store = HumanStore::open_in_memory(
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("store");
    let total = u32::try_from(READ_PROPOSAL_CAP).expect("small") + 44;
    for n in 1..=total {
        store
            .commit_unread_inbound(&card(n, &key, &from, u64::from(n), None))
            .expect("committed");
    }
    let (a, _b) = FakeNetwork::pair(node(), node());
    let mut root = Root::start(facade(&a, store));
    let conversation = direct(&from);
    root.model.window(WindowInput::Opened(conversation.clone()));
    let mut first_read = None;
    for _ in 0..8 {
        root.turn().await;
        // What a view showing them raises: each shown card read.
        for intent in root.model().proposals_viewed(&conversation, true) {
            if let Intent::MarkRead(row) = intent {
                first_read.get_or_insert(row);
                root.execute(Command::MarkRead(row)).await;
            }
        }
        root.model.window(WindowInput::Reached {
            conversation: conversation.clone(),
            edge: Edge::Top,
        });
        root.turn().await;
        root.model.window(WindowInput::Left {
            conversation: conversation.clone(),
            edge: Edge::Top,
        });
    }
    assert_eq!(
        root.model().proposals(&conversation).len(),
        READ_PROPOSAL_CAP,
        "every read proposal held, none past the bound"
    );
    assert!(
        root.model()
            .window_marks(&conversation)
            .iter()
            .any(|m| m.kind == MarkKind::AtLimit(Edge::Top)),
        "the limit row: {:?}",
        root.model().window_marks(&conversation)
    );
    let first = first_read.expect("cards were read");
    root.updates.clear();
    root.execute(Command::DeclineCard(first)).await;
    assert!(
        !root.updates.iter().any(|u| matches!(
            u,
            Update::Failed {
                why: Failure::CopyGone,
                ..
            }
        )),
        "the first card's copy is held: {:?}",
        root.updates
    );
}

/// A contact's photo is read when asked, as it stood then: the contacts an
/// Accept hands back say the contact has one without its bytes -- no
/// contact's photo reaches the model but through its ask, under its cap
/// (#501 review F3) -- the ask brings it decoded, and an ask made under an
/// older time brings none, the photo it named being gone. Mutation: the
/// photo given whatever its time. (A contact write answered with every
/// contact's photo decoded no longer has a shape: the contacts it hands
/// back are the directory, which holds no photo's bytes.)
#[tokio::test]
async fn a_photo_is_read_when_asked_and_only_as_it_stood() {
    let from = peer();
    let key = human_key();
    let png = png();
    let photo = interweave_human_app_core::card_photo::prepare_photo(&png).expect("prepared");
    let mut store = HumanStore::open_in_memory(
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("store");
    store
        .commit_unread_inbound(&card(1, &key, &from, 1, Some(&photo.bytes)))
        .expect("committed");
    let (a, _b) = FakeNetwork::pair(node(), node());
    let mut root = Root::start(facade(&a, store));
    let conversation = direct(&from);
    root.model.window(WindowInput::Opened(conversation.clone()));
    root.turn().await;
    let proposal = root
        .updates
        .iter()
        .find_map(|u| match u {
            Update::Page(rows) => rows.proposals.first().cloned(),
            _ => None,
        })
        .expect("the card's proposal");
    root.execute(Command::AcceptCard {
        row: proposal.row,
        shown: Box::new(proposal.context.clone()),
    })
    .await;
    let contact = root
        .updates
        .iter()
        .rev()
        .find_map(|u| match u {
            Update::ContactDirectory(Ok(contacts)) => contacts.first().cloned(),
            _ => None,
        })
        .expect("the contacts the Accept hands back");
    assert!(
        contact.has_photo && contact.view.photo.is_none(),
        "no bytes"
    );
    let id = contact.view.contact_id.clone();
    assert_eq!(root.model().contact_photo(&id), PhotoState::Initials);

    // Try again's read gives the same: the contacts, no bytes.
    root.updates.clear();
    root.execute(Command::Window(WindowCommand::ReadContacts))
        .await;
    assert!(
        root.updates.iter().any(|u| matches!(
            u,
            Update::ContactDirectory(Ok(c)) if c.len() == 1 && c[0].view.photo.is_none()
        )),
        "{:?}",
        root.updates
    );

    root.model.photo_shown(&id);
    root.turn().await;
    assert!(
        matches!(root.model().contact_photo(&id), PhotoState::Shown(_)),
        "{:?}",
        root.model().contact_photo(&id)
    );

    root.updates.clear();
    root.execute(Command::Window(WindowCommand::ReadPhoto(PhotoAsk {
        contact_id: id.clone(),
        photo_at: contact.view.photo_at.map(|at| at - 1),
    })))
    .await;
    assert!(
        root.updates
            .iter()
            .any(|u| matches!(u, Update::ContactPhoto { photo: None, .. })),
        "{:?}",
        root.updates
    );
}

/// A small PNG.
fn png() -> Vec<u8> {
    let image = image::RgbaImage::from_pixel(8, 8, image::Rgba([200, 40, 40, 255]));
    let mut out = Vec::new();
    image::DynamicImage::ImageRgba8(image)
        .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
        .expect("a PNG");
    out
}

/// A card the drain hands over to a windowed start counts once in its
/// conversation's badge and is its newest row, as a card: the facade
/// side's `ReceivedCard` reaches the model as an arrival, not as a stored
/// card the counts already hold (#498 review F1, carried to this batch).
/// Mutation: the model side giving a drained card to `card_received`.
#[tokio::test]
async fn a_card_the_drain_hands_over_counts_once_in_its_badge() {
    let (a, b) = FakeNetwork::pair(node(), node());
    let mut alice = facade(
        &a,
        HumanStore::open_in_memory(
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        )
        .expect("store"),
    );
    alice.set_identity_key(human_key());
    let mut bob = Root::start(facade(
        &b,
        HumanStore::open_in_memory(
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        )
        .expect("store"),
    ));
    for now in 0..3 {
        alice.turn(now).await;
        for update in bob.side.turn(now).await {
            bob.model.apply(update);
        }
    }
    let updates = alice.execute(Command::ShareCard(direct(b.peer())), 3).await;
    assert!(
        updates
            .iter()
            .any(|u| matches!(u, Update::CardQueued { .. })),
        "{updates:?}"
    );
    for now in 4..8 {
        alice.turn(now).await;
        for update in bob.side.turn(now).await {
            bob.updates.push(update.clone());
            bob.model.apply(update);
        }
    }
    assert!(
        bob.updates
            .iter()
            .any(|u| matches!(u, Update::ReceivedCard(_))),
        "control: the card was drained, {:?}",
        bob.updates
    );
    let listed = bob
        .model()
        .conversations()
        .into_iter()
        .find(|c| c.key == direct(a.peer()))
        .expect("the conversation is listed");
    assert_eq!(listed.unread, 1);
    assert!(listed.last.as_ref().unwrap().card);
}

/// What the view reports of the window reaches the model through the
/// turn, and the page it reaches is read: an opening reported by the
/// surface brings the conversation's first page with no call past the
/// surface. Mutation: the turn not draining the surface's reports.
#[tokio::test]
async fn the_turn_takes_the_views_window_reports_and_reads_the_page() {
    let from = peer();
    let mut store = HumanStore::open_in_memory(
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("store");
    for n in 1..=10 {
        let mut row = message(n, &from, u64::from(n));
        row.kind = InboundKind::Text;
        store.commit_unread_inbound(&row).expect("committed");
    }
    let (a, _b) = FakeNetwork::pair(node(), node());
    let mut root = Root::start(facade(&a, store));
    let key = direct(&from);
    root.model
        .surface_mut()
        .window
        .push(WindowEvent::Input(WindowInput::Opened(key.clone())));
    root.turn().await;
    assert_eq!(root.model().messages(&key).len(), 10);
}

/// A report that changes what is drawn and asks the facade nothing --
/// closing the open conversation lets its rows go and takes its marks
/// away -- is drawn by the turn that takes it, since no update would bring
/// another; the person's place, which a scroll reports on every move,
/// draws nothing. Mutations: a changed report not drawn; every report
/// drawn.
#[tokio::test]
async fn a_report_that_changes_what_is_drawn_draws_and_a_place_never_does() {
    let from = peer();
    let mut store = HumanStore::open_in_memory(
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("store");
    for n in 1..=100 {
        let mut row = message(n, &from, u64::from(n));
        row.kind = InboundKind::Text;
        store.commit_unread_inbound(&row).expect("committed");
    }
    let (a, _b) = FakeNetwork::pair(node(), node());
    let mut root = Root::start(facade(&a, store));
    let key = direct(&from);
    root.model.window(WindowInput::Opened(key.clone()));
    root.turn().await;
    assert!(!root.model().window_marks(&key).is_empty(), "the top line");
    let renders = |root: &mut Root| root.model.surface_mut().renders;

    let before = renders(&mut root);
    root.model
        .surface_mut()
        .window
        .push(WindowEvent::Input(WindowInput::Place {
            conversation: key.clone(),
            focused: None,
            in_view: Vec::new(),
        }));
    assert!(root.model.turn().is_empty());
    assert_eq!(renders(&mut root), before + 1, "the turn's own render only");

    let before = renders(&mut root);
    root.model
        .surface_mut()
        .window
        .push(WindowEvent::Input(WindowInput::Closed(key.clone())));
    assert!(root.model.turn().is_empty(), "closing asks nothing");
    assert!(root.model().window_marks(&key).is_empty());
    assert_eq!(
        renders(&mut root),
        before + 2,
        "drawn again by the same turn"
    );
}

/// A store of `count` unread text rows from `from`, for the cases below
/// (most of them lay `test-hooks` faults on it).
fn texts(from: &TransportIdentity, count: u32) -> HumanStore {
    let mut store = HumanStore::open_in_memory(
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("store");
    for n in 1..=count {
        let mut row = message(n, from, u64::from(n));
        row.kind = InboundKind::Text;
        store.commit_unread_inbound(&row).expect("committed");
    }
    store
}

/// A row the hooks refuse is refused its read, as a store that cannot be
/// written refuses, and its unread copy stays; another row reads. A
/// decline of a refused row is refused alike. Mutation: the hook not
/// consulted -- the row read.
#[tokio::test]
async fn a_refused_rows_read_fails_and_its_unread_copy_stays() {
    use interweave_human_app_core::test_hooks::StoreFaults;
    use interweave_human_store::RowId;
    let from = peer();
    let faults = std::sync::Arc::new(StoreFaults::default());
    let (a, _b) = FakeNetwork::pair(node(), node());
    let mut side = facade(&a, texts(&from, 2)).with_store_faults(faults.clone());
    let (first, second) = (RowId::from_stored(1), RowId::from_stored(2));
    faults.refuse_row(first);
    for command in [Command::MarkRead(first), Command::DeclineCard(first)] {
        let refused = side.execute(command.clone(), 0).await;
        assert!(
            refused.contains(&Update::Failed {
                command,
                why: Failure::StorageUnavailable,
            }),
            "{refused:?}"
        );
    }
    let read = side.execute(Command::MarkRead(second), 0).await;
    assert!(read.contains(&Update::Read(second)), "{read:?}");
    let left = side.start().expect("started");
    assert_eq!(
        left.summaries.iter().map(|s| s.unread).sum::<u64>(),
        1,
        "the refused row stays unread"
    );
}

fn top_failed(root: &Root, key: &ConversationKey) -> bool {
    root.model()
        .window_marks(key)
        .iter()
        .any(|m| m.kind == MarkKind::Failed(Edge::Top))
}

/// A page read the hooks fail is its command's failure: the top shows the
/// failure row and holds no row; with the fault lifted, Try again reads
/// the page. Mutation: the hook not consulted -- the page read.
#[tokio::test]
async fn a_failed_page_read_is_its_commands_failure_and_try_again_reads_it() {
    use interweave_human_app_core::test_hooks::{Fault, StoreFaults};
    let from = peer();
    let faults = std::sync::Arc::new(StoreFaults::default());
    faults.set_pages(Fault::Fail);
    let (a, _b) = FakeNetwork::pair(node(), node());
    let mut root = Root::start(facade(&a, texts(&from, 10)).with_store_faults(faults.clone()));
    let key = direct(&from);
    root.model.window(WindowInput::Opened(key.clone()));
    root.turn().await;
    assert!(root.model().messages(&key).is_empty(), "nothing read");
    assert!(top_failed(&root, &key), "the failure row");
    faults.set_pages(Fault::Pass);
    root.model.window(WindowInput::TryAgain {
        conversation: key.clone(),
        edge: Edge::Top,
    });
    root.turn().await;
    assert_eq!(root.model().messages(&key).len(), 10, "Try again reads it");
}

/// A page read no service took -- Android's kept model while the start
/// is refused for the person (unlock note §11, j98 A17) -- shows no
/// failure row, whose Try again could not succeed then; the same read
/// failed by the store shows it (the control). Mutation: every failed
/// page read taken as the store's failure.
#[tokio::test]
async fn a_page_read_no_service_took_shows_no_failure_row() {
    for (why, failed) in [
        (Failure::ServiceStopped, false),
        (Failure::StorageUnavailable, true),
    ] {
        let from = peer();
        let (a, _b) = FakeNetwork::pair(node(), node());
        let mut root = Root::start(facade(&a, texts(&from, 10)));
        let key = direct(&from);
        root.model.window(WindowInput::Opened(key.clone()));
        let page = root
            .model
            .turn()
            .into_iter()
            .find(|c| matches!(c, Command::Window(WindowCommand::FetchPage(_))))
            .expect("the opening's page asked");
        root.model.apply(Update::Failed { command: page, why });
        assert_eq!(top_failed(&root, &key), failed, "{why:?}");
    }
}

/// A held page read waits for the test and then reads: what lets a
/// headless test see the progress row and the pressed row while a read
/// is on its way. Mutation: a hold that does not wait.
#[tokio::test]
async fn a_held_page_read_returns_once_released() {
    use interweave_human_app_core::test_hooks::{Fault, StoreFaults};
    let from = peer();
    let faults = std::sync::Arc::new(StoreFaults::default());
    faults.set_pages(Fault::Hold);
    let (a, _b) = FakeNetwork::pair(node(), node());
    let mut root = Root::start(facade(&a, texts(&from, 10)).with_store_faults(faults.clone()));
    let key = direct(&from);
    root.model.window(WindowInput::Opened(key.clone()));
    let release = {
        let faults = faults.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(200));
            faults.set_pages(Fault::Pass);
        })
    };
    let began = std::time::Instant::now();
    root.turn().await;
    let waited = began.elapsed();
    release.join().expect("released");
    assert!(
        waited >= std::time::Duration::from_millis(200),
        "it waited: {waited:?}"
    );
    assert_eq!(root.model().messages(&key).len(), 10, "then read");
}

/// The contacts failing at start are the start's contacts error: the
/// model knows them unread. Mutation: the hook not consulted at start.
#[tokio::test]
async fn contacts_failed_at_start_are_the_starts_contacts_error() {
    use interweave_human_app_core::test_hooks::{Fault, StoreFaults};
    let faults = std::sync::Arc::new(StoreFaults::default());
    faults.set_contacts(Fault::Fail);
    let (a, _b) = FakeNetwork::pair(node(), node());
    let root = Root::start(facade(&a, texts(&peer(), 1)).with_store_faults(faults));
    assert_eq!(
        root.model().contacts_state(),
        interweave_human_ui_model::ContactsState::Unread
    );
}

/// A photo the hooks slow takes at least its delay, and one they make
/// unreadable arrives as none, the contact's initials staying. Mutations:
/// the delay not taken; the photo read as it is.
#[tokio::test]
async fn a_slowed_or_unreadable_photo_is_read_as_the_hooks_say() {
    use interweave_human_app_core::test_hooks::StoreFaults;
    let from = peer();
    let key = human_key();
    let photo = interweave_human_app_core::card_photo::prepare_photo(&png()).expect("prepared");
    let mut store = HumanStore::open_in_memory(
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("store");
    store
        .commit_unread_inbound(&card(1, &key, &from, 1, Some(&photo.bytes)))
        .expect("committed");
    let faults = std::sync::Arc::new(StoreFaults::default());
    let (a, _b) = FakeNetwork::pair(node(), node());
    let mut root = Root::start(facade(&a, store).with_store_faults(faults.clone()));
    root.model.window(WindowInput::Opened(direct(&from)));
    root.turn().await;
    let proposal = root
        .updates
        .iter()
        .find_map(|u| match u {
            Update::Page(rows) => rows.proposals.first().cloned(),
            _ => None,
        })
        .expect("the card's proposal");
    root.execute(Command::AcceptCard {
        row: proposal.row,
        shown: Box::new(proposal.context.clone()),
    })
    .await;
    let contact = root
        .updates
        .iter()
        .rev()
        .find_map(|u| match u {
            Update::ContactDirectory(Ok(contacts)) => contacts.first().cloned(),
            _ => None,
        })
        .expect("the contacts the Accept hands back");
    let ask = PhotoAsk {
        contact_id: contact.view.contact_id.clone(),
        photo_at: contact.view.photo_at,
    };
    faults.set_photo_delay(std::time::Duration::from_millis(150));
    let began = std::time::Instant::now();
    root.updates.clear();
    root.execute(Command::Window(WindowCommand::ReadPhoto(ask.clone())))
        .await;
    assert!(
        began.elapsed() >= std::time::Duration::from_millis(150),
        "slowed"
    );
    assert!(
        root.updates
            .iter()
            .any(|u| matches!(u, Update::ContactPhoto { photo: Some(_), .. })),
        "then read"
    );
    faults.set_photo_delay(std::time::Duration::ZERO);
    faults.set_unreadable_photo(&ask.contact_id);
    root.updates.clear();
    root.execute(Command::Window(WindowCommand::ReadPhoto(ask)))
        .await;
    assert!(
        root.updates
            .iter()
            .any(|u| matches!(u, Update::ContactPhoto { photo: None, .. })),
        "unreadable: none"
    );
}

/// Message `n` from `from`, a text envelope replying to message `target`.
fn reply_message(n: u32, target: u32, from: &TransportIdentity, at: u64) -> NewInbound {
    let id = format!("{n:032x}");
    let mut row = message(n, from, at);
    row.payload = format!(
        r#"{{"v":2,"kind":"text","app_message_id":"{id}","text":"message {n}","reply_to":"{target:032x}"}}"#
    )
    .into_bytes();
    row.kind = InboundKind::Text;
    row
}

/// The reply line of the message whose text is `text`.
fn reply_line(root: &Root, key: &ConversationKey, text: &str) -> Option<Reply> {
    root.model()
        .messages(key)
        .into_iter()
        .find(|m| m.source == text)
        .and_then(|m| m.reply)
}

/// Item 17 (b) through the real facade and store (start-window §5.2): an
/// opened conversation's newest page holds replies whose targets it does
/// not hold. The store is asked once for each, after the page, and a
/// target stored in the conversation beyond the window reads present
/// (`Reply::Stored`); one never received, and one stored only in another
/// conversation, read unavailable. Paging up to the target makes it held.
/// That a probe reads no row is the store's plan test
/// (`a_reply_target_is_read_from_an_index_alone`), which the facade's row
/// count cannot see. Mutation: the model side not turning the model's
/// reply asks into commands.
#[tokio::test]
async fn a_reply_target_beyond_the_window_reads_present_from_the_store() {
    let from = peer();
    let other = peer();
    let mut store = HumanStore::open_in_memory(
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("store");
    for n in 1..=77 {
        let mut row = message(n, &from, u64::from(n));
        row.kind = InboundKind::Text;
        store.commit_unread_inbound(&row).expect("committed");
    }
    let mut elsewhere = message(500, &other, 1);
    elsewhere.kind = InboundKind::Text;
    store
        .commit_unread_inbound(&elsewhere)
        .expect("the other's");
    for (n, target) in [(78, 1), (79, 999), (80, 500)] {
        store
            .commit_unread_inbound(&reply_message(n, target, &from, u64::from(n)))
            .expect("a reply");
    }
    let (a, _b) = FakeNetwork::pair(node(), node());
    let mut root = Root::start(facade(&a, store));
    let key = direct(&from);
    root.model.window(WindowInput::Opened(key.clone()));
    root.turn().await;
    assert_eq!(root.model().messages(&key).len(), 64, "one page");
    assert!(
        matches!(
            reply_line(&root, &key, "message 78"),
            Some(Reply::Unavailable(_))
        ),
        "not answered yet"
    );
    root.turn().await;
    let answers: Vec<(String, bool)> = root
        .updates
        .iter()
        .filter_map(|u| match u {
            Update::ReplyTarget { ask, stored } => Some((ask.target.clone(), *stored)),
            _ => None,
        })
        .collect();
    assert_eq!(answers.len(), 3, "one ask per target: {answers:?}");
    assert_eq!(
        reply_line(&root, &key, "message 78"),
        Some(Reply::Stored(format!("{:032x}", 1))),
        "stored beyond the window"
    );
    assert!(
        matches!(
            reply_line(&root, &key, "message 79"),
            Some(Reply::Unavailable(_))
        ),
        "never received"
    );
    assert!(
        matches!(
            reply_line(&root, &key, "message 80"),
            Some(Reply::Unavailable(_))
        ),
        "stored in another conversation only"
    );
    root.turn().await;
    let asks = root
        .updates
        .iter()
        .filter(|u| matches!(u, Update::ReplyTarget { .. }))
        .count();
    assert_eq!(asks, 3, "asked once");

    root.model.window(WindowInput::Reached {
        conversation: key.clone(),
        edge: Edge::Top,
    });
    root.turn().await;
    assert!(
        matches!(
            reply_line(&root, &key, "message 78"),
            Some(Reply::Present(_))
        ),
        "held once paged in"
    );
}

/// A Chats row's newest row leaves the store when it is read: the model
/// asks for the conversation's newest, the facade answers it from the
/// store by one row, and the answer is the older unread row; with every
/// row read it answers none. Against a real store. Mutations: the model
/// side not turning `take_newest_asks` into `ReadNewest`; the facade
/// answering from the summaries' start rather than the store now (the
/// answer is the read row).
#[tokio::test]
async fn a_read_newest_row_asks_the_store_for_the_next_and_gets_it() {
    let from = peer();
    let (a, _b) = FakeNetwork::pair(node(), node());
    let mut root = Root::start(facade(&a, texts(&from, 2)));
    let key = direct(&from);
    root.model.window(WindowInput::Opened(key.clone()));
    root.turn().await;
    let held = root.model().messages(&key);
    assert_eq!(held.len(), 2);
    let newest = held.iter().max_by_key(|m| m.local_at).expect("two");
    assert_eq!(newest.key.to_string(), "u2", "rows are numbered from one");
    let (older_row, newest_row) = (
        interweave_human_store::RowId::from_stored(1),
        interweave_human_store::RowId::from_stored(2),
    );

    root.execute(Command::MarkRead(newest_row)).await;
    let commands = root.model.turn();
    let asks: Vec<_> = commands
        .iter()
        .filter_map(|c| match c {
            Command::Window(WindowCommand::ReadNewest(ask)) => Some(ask.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(asks.len(), 1, "the read newest is asked for: {commands:?}");
    assert_eq!(asks[0].conversation, key);
    let before = root.side.rows_read();
    for command in commands {
        root.execute(command).await;
    }
    assert_eq!(root.side.rows_read(), before + 1, "one row read");
    let answered: Vec<_> = root
        .updates
        .iter()
        .filter_map(|u| match u {
            Update::Newest { newest, .. } => Some(newest.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(answered.len(), 1);
    let answered = answered[0].as_ref().expect("the older row is stored");
    assert_eq!(answered.row, older_row, "the older, not the row read");
    // The answer is applied (the model's own tests say how it shows), and
    // asks nothing more.
    assert!(
        !root
            .model
            .turn()
            .iter()
            .any(|c| matches!(c, Command::Window(WindowCommand::ReadNewest(_)))),
        "answered once"
    );

    root.execute(Command::MarkRead(older_row)).await;
    for command in root.model.turn() {
        root.execute(command).await;
    }
    let last = root.updates.iter().rev().find_map(|u| match u {
        Update::Newest { newest, .. } => Some(newest.clone()),
        _ => None,
    });
    assert_eq!(last, Some(None), "nothing stored is none");
}

/// A route whose recorded key differs from its card's is a damaged row
/// (STATE.md, `contact_routes`), and the store answers its standing
/// `Corrupt`. That one proposal is set aside and the conversation's page
/// opens with the rest: an ordinary message beside it is listed, the
/// damaged card is no proposal, no page failure reaches the model, and the
/// card left unshown is told as `UnreadNotListed(Corrupt)`, as an arriving
/// card's failure is. The control: the same card on a route recording the
/// card's own key is a proposal, and nothing is told. Mutations:
/// `listing::page` propagating the proposal's error with `?` -- the page
/// read fails; the facade not telling what the page set aside -- the
/// planted run hears nothing.
#[tokio::test]
async fn a_damaged_route_key_sets_its_proposal_aside_not_the_page() {
    damaged_card_context(None).await;
    damaged_card_context(Some("UPDATE contact_routes SET identity_key = x'0707070707070707070707070707070707070707070707070707070707070707'")).await;
}

/// Any other corrupt row of the card's contact -- here a negative
/// `name_at`, which `Core::contact` refuses as corrupt -- sets the card
/// aside and is told as the damaged key is, never failing the page
/// (`a_damaged_route_key_sets_its_proposal_aside_not_the_page` has the
/// control and the mutations).
#[tokio::test]
async fn a_damaged_contact_row_sets_its_proposal_aside_and_is_told() {
    damaged_card_context(Some("UPDATE contacts SET name_at = -1")).await;
}

/// One message and one card from a peer whose route is accepted on the
/// card's key; `damage`, when given, is run on the closed store before the
/// conversation opens.
async fn damaged_card_context(damage: Option<&str>) {
    let planted = damage.is_some();
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    let from = peer();
    let key = human_key();
    {
        let mut store = HumanStore::open(&path, &human(), StoreOptions::default()).expect("store");
        let mut text = message(1, &from, 1);
        text.kind = InboundKind::Text;
        store.commit_unread_inbound(&text).expect("a message");
        store
            .commit_unread_inbound(&card(2, &key, &from, 2, None))
            .expect("a card");
        store
            .accept_card(
                &interweave_human_store::AcceptedCard {
                    peer: &from,
                    endpoint: &human(),
                    name: "Ada",
                    surname: None,
                    identity_key: key.public_key(),
                    photo: None,
                },
                3,
            )
            .expect("a route recording the card's key");
    }
    if let Some(damage) = damage {
        // The damage no writer makes, planted by hand.
        let changed = rusqlite::Connection::open(&path)
            .expect("raw")
            .execute(damage, [])
            .expect("planted");
        assert_eq!(changed, 1, "{damage}: one row damaged");
    }
    let store = HumanStore::open(&path, &human(), StoreOptions::default()).expect("store");
    let (a, _b) = FakeNetwork::pair(node(), node());
    let mut root = Root::start(facade(&a, store));
    let conversation = direct(&from);
    root.model.window(WindowInput::Opened(conversation.clone()));
    root.turn().await;
    assert!(
        !top_failed(&root, &conversation),
        "{damage:?}: the page opens"
    );
    assert_eq!(
        root.model().messages(&conversation).len(),
        1,
        "{damage:?}: the ordinary message is listed"
    );
    assert_eq!(
        root.model().proposals(&conversation).len(),
        usize::from(!planted),
        "{damage:?}: the damaged card is no proposal, the sound one is"
    );
    let told = root
        .updates
        .iter()
        .filter(|u| matches!(u, Update::UnreadNotListed(Failure::Corrupt)))
        .count();
    assert_eq!(
        told,
        usize::from(planted),
        "{damage:?}: the card set aside is told once, a sound page tells nothing"
    );
}

/// A store with a card from `from` for each of `cards` (the row's `at` is
/// its number) on a route recording a key other than the cards', and one
/// message first when `with_message` is set: every card is a damaged row
/// the page sets aside.
fn plant_damaged_cards(
    path: &std::path::Path,
    from: &TransportIdentity,
    cards: &[u32],
    with_message: bool,
) {
    let key = human_key();
    {
        let mut store = HumanStore::open(path, &human(), StoreOptions::default()).expect("store");
        if with_message {
            let mut text = message(1, from, 1);
            text.kind = InboundKind::Text;
            store.commit_unread_inbound(&text).expect("a message");
        }
        for n in cards {
            store
                .commit_unread_inbound(&card(*n, &key, from, u64::from(*n), None))
                .expect("a card");
        }
        store
            .accept_card(
                &interweave_human_store::AcceptedCard {
                    peer: from,
                    endpoint: &human(),
                    name: "Ada",
                    surname: None,
                    identity_key: key.public_key(),
                    photo: None,
                },
                100,
            )
            .expect("a route");
    }
    let changed = rusqlite::Connection::open(path)
        .expect("raw")
        .execute(DAMAGE_ROUTE_KEY, [])
        .expect("planted");
    assert_eq!(changed, 1, "one route damaged");
}

const DAMAGE_ROUTE_KEY: &str = "UPDATE contact_routes SET identity_key = x'0707070707070707070707070707070707070707070707070707070707070707'";

fn unread_listed(root: &Root, key: &ConversationKey) -> Option<usize> {
    root.model()
        .conversations()
        .into_iter()
        .find(|c| c.key == *key)
        .map(|c| c.unread)
}

fn told_corrupt(root: &Root) -> usize {
    root.updates
        .iter()
        .filter(|u| matches!(u, Update::UnreadNotListed(Failure::Corrupt)))
        .count()
}

fn moved(root: &Root) -> usize {
    root.updates
        .iter()
        .filter(|u| matches!(u, Update::CardSetAside { .. }))
        .count()
}

/// The page command of the last page, asked again.
async fn fetch_again(root: &mut Root) {
    let ask = root
        .updates
        .iter()
        .rev()
        .find_map(|u| match u {
            Update::Page(rows) => Some(rows.ask.clone()),
            _ => None,
        })
        .expect("a page was fetched");
    root.execute(Command::Window(WindowCommand::FetchPage(Box::new(ask))))
        .await;
}

/// Cards a page sets aside as corrupt (j273) are taken, for the session,
/// out of their conversation's unread count and counted among the rows not
/// shown, once each: two in one page move two, and a page fetched again
/// tells and moves nothing more. The move announces nothing (no problem
/// but the one log line, no snackbar), writes nothing (a new start over
/// the same store counts both as cards again, nothing hidden until its page
/// is fetched), and survives a model made again over the same facade
/// (Android's window made again in a process). Mutations: the facade's
/// `ToldRows::remember` check removed -- the second fetch tells and moves
/// again; `Update::CardSetAside` not applied -- the count stands; the
/// start's `set_aside` not applied -- the remade model counts them again.
#[tokio::test]
async fn a_card_set_aside_moves_once_out_of_the_count_and_into_the_hidden_rows() {
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    let from = peer();
    plant_damaged_cards(&path, &from, &[2, 3], true);
    let conversation = direct(&from);
    let store = HumanStore::open(&path, &human(), StoreOptions::default()).expect("store");
    let (a, _b) = FakeNetwork::pair(node(), node());
    let mut root = Root::start(facade(&a, store));
    assert_eq!(unread_listed(&root, &conversation), Some(3), "by kind");
    assert_eq!(root.model.hidden_rows(), 0);

    root.model.window(WindowInput::Opened(conversation.clone()));
    root.turn().await;
    assert_eq!(unread_listed(&root, &conversation), Some(1), "both left it");
    assert_eq!(root.model.hidden_rows(), 2, "two in one page, two moved");
    assert_eq!((told_corrupt(&root), moved(&root)), (1, 2));
    assert!(root.model().snackbar().is_none(), "nothing announced");
    assert_eq!(root.model.take_problems().len(), 1, "only the log line");

    fetch_again(&mut root).await;
    assert_eq!(unread_listed(&root, &conversation), Some(1));
    assert_eq!(root.model.hidden_rows(), 2);
    assert_eq!((told_corrupt(&root), moved(&root)), (1, 2), "told once");

    // A model made again over the same facade keeps the move.
    let mut again = ModelSide::new(Blind::default(), NoOpener);
    again.apply(Update::Started(Box::new(
        root.side.start().expect("started"),
    )));
    assert_eq!(again.hidden_rows(), 2);
    let listed = again
        .model()
        .conversations()
        .into_iter()
        .find(|c| c.key == conversation)
        .map(|c| c.unread);
    assert_eq!(listed, Some(1));
    drop(root);

    // Nothing was written: a new start counts them as cards again.
    let store = HumanStore::open(&path, &human(), StoreOptions::default()).expect("store");
    let (a, _b) = FakeNetwork::pair(node(), node());
    let root = Root::start(facade(&a, store));
    assert_eq!(unread_listed(&root, &conversation), Some(3));
    assert_eq!(root.model.hidden_rows(), 0);
}

/// A Remove's close forgets the cards the side told set aside: their rows
/// went with the identity's, and a Remove that stops leaves the side held,
/// whose next start must not count them among the rows not shown (review
/// of #898 round 1, F2). Mutation: `close_for_remove` keeping
/// `told_set_aside` -- the start carries both rows.
#[tokio::test]
async fn a_start_after_a_remove_carries_no_set_aside_rows() {
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    let from = peer();
    plant_damaged_cards(&path, &from, &[2, 3], true);
    let conversation = direct(&from);
    let store = HumanStore::open(&path, &human(), StoreOptions::default()).expect("store");
    let (a, _b) = FakeNetwork::pair(node(), node());
    let mut root = Root::start(facade(&a, store));
    root.model.window(WindowInput::Opened(conversation));
    root.turn().await;
    assert_eq!(root.model.hidden_rows(), 2, "the control: both told");
    root.side.close_for_remove().await;
    let mut again = ModelSide::new(Blind::default(), NoOpener);
    again.apply(Update::Started(Box::new(
        root.side.start().expect("started"),
    )));
    assert_eq!(again.hidden_rows(), 0);
}

/// A conversation holding only the card set aside stays listed, its count
/// at 0 (architect-cto DECISION 01a26de7). Mutation: the summary removed
/// when its count reaches 0 -- it is not listed.
#[tokio::test]
async fn a_conversation_of_only_a_set_aside_card_stays_listed_at_zero() {
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    let from = peer();
    plant_damaged_cards(&path, &from, &[2], false);
    let conversation = direct(&from);
    let store = HumanStore::open(&path, &human(), StoreOptions::default()).expect("store");
    let (a, _b) = FakeNetwork::pair(node(), node());
    let mut root = Root::start(facade(&a, store));
    assert_eq!(unread_listed(&root, &conversation), Some(1));
    root.model.window(WindowInput::Opened(conversation.clone()));
    root.turn().await;
    assert_eq!(unread_listed(&root, &conversation), Some(0), "still listed");
    assert_eq!(root.model.hidden_rows(), 1);
}

/// The control: a card on a route recording its own key is a proposal and
/// moves nothing.
#[tokio::test]
async fn a_sound_card_moves_nothing() {
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    let from = peer();
    plant_damaged_cards(&path, &from, &[2], true);
    let changed = rusqlite::Connection::open(&path)
        .expect("raw")
        .execute(
            "UPDATE contact_routes SET identity_key = ?1",
            [human_key().public_key().as_slice()],
        )
        .expect("repaired");
    assert_eq!(changed, 1);
    let conversation = direct(&from);
    let store = HumanStore::open(&path, &human(), StoreOptions::default()).expect("store");
    let (a, _b) = FakeNetwork::pair(node(), node());
    let mut root = Root::start(facade(&a, store));
    root.model.window(WindowInput::Opened(conversation.clone()));
    root.turn().await;
    assert_eq!(root.model.hidden_rows(), 0);
    assert_eq!((moved(&root), told_corrupt(&root)), (0, 0));
}

/// Contact-cards section 5.3: a direct conversation whose only item is a
/// card proposal never shows the empty conversation's offer across its
/// Accept, at any point between the updates the facade hands over for it.
/// The updates are the facade's own, in its order (`accept_card` in
/// facade.rs: `Read` when the row is read now, `CardResolved`, then the
/// contacts read back, `ContactDirectory`, then the proposals judged
/// again), and the desktop root sends each down its channel apart
/// (`facade_thread.rs`' `routed`) and draws whatever a turn has taken, so
/// a turn can draw the model between any two of them. The offer is asked
/// after each, as the view asks it as it draws (ui-slint's
/// `render_share`). The answer row that replaced the proposal is drawn
/// after every update from `CardResolved` on, the contact held or not
/// yet. Mutations: the answer row not drawn until its contact is held
/// (the row is missing after `CardResolved`, and the offer shows).
#[tokio::test]
async fn an_accepted_card_never_lets_the_offer_nor_the_answer_row_go_between_its_updates() {
    let from = peer();
    let key = human_key();
    let mut store = HumanStore::open_in_memory(
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("store");
    store
        .commit_unread_inbound(&card(1, &key, &from, 1, None))
        .expect("committed");
    let (a, _b) = FakeNetwork::pair(node(), node());
    let mut root = Root::start(facade(&a, store));
    let conversation = direct(&from);
    root.model.window(WindowInput::Opened(conversation.clone()));
    root.turn().await;
    let proposal = root
        .updates
        .iter()
        .find_map(|u| match u {
            Update::Page(rows) => rows.proposals.first().cloned(),
            _ => None,
        })
        .expect("the card's proposal");
    assert!(
        !root.model().share_card_offered(&conversation),
        "control: the proposal is an item"
    );
    let updates = root
        .side
        .execute(
            Command::AcceptCard {
                row: proposal.row,
                shown: Box::new(proposal.context.clone()),
            },
            1,
        )
        .await;
    let mut order = Vec::new();
    let mut resolved_applied = false;
    for update in updates {
        let name = format!("{update:?}");
        order.push(name.split(['(', ' ', '{']).next().unwrap_or("").to_owned());
        resolved_applied |= order.last().is_some_and(|u| u == "CardResolved");
        root.model.apply(update);
        assert!(
            !root.model().share_card_offered(&conversation),
            "the offer after {order:?}"
        );
        if resolved_applied {
            let answers = root.model().card_answers(&conversation);
            assert_eq!(answers.len(), 1, "the answer row after {order:?}");
            assert_eq!(
                answers[0].name, "Ada",
                "named for the card, after {order:?}"
            );
        }
    }
    let resolved = order.iter().position(|u| u == "CardResolved");
    let listed = order.iter().position(|u| u == "ContactDirectory");
    assert!(
        resolved.is_some() && listed.is_some() && resolved < listed,
        "the facade's order: {order:?}"
    );
    assert_eq!(
        root.model().card_answers(&conversation).len(),
        1,
        "the answer row stands"
    );
}

/// Contact-cards §5.3 and §9 item 29 (c) (at 6308ef978): a conversation
/// whose card was shared before this start -- its `card_shared_at` in the
/// store, nothing of it held -- opens empty and shows no offer, and its
/// overflow still offers Share; the start tells the model the stored
/// value, which Details reads too. A conversation never shared, beside
/// it, shows the offer. Mutation: the start's `cards_shared` not applied
/// by the model side.
#[tokio::test]
async fn a_card_shared_before_the_start_keeps_the_offer_away() {
    let (shared, other) = (peer(), peer());
    let mut store = HumanStore::open_in_memory(
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("store");
    store
        .mark_card_shared(&shared, &human(), 5)
        .expect("written");
    let (a, _b) = FakeNetwork::pair(node(), node());
    let mut root = Root::start(facade(&a, store));
    for (from, was_shared) in [(&shared, true), (&other, false)] {
        let conversation = direct(from);
        root.model.window(WindowInput::Opened(conversation.clone()));
        root.turn().await;
        assert!(
            root.model().messages(&conversation).is_empty(),
            "nothing held"
        );
        assert_eq!(
            root.model().card_shared_at(&conversation).is_some(),
            was_shared,
            "the stored value told"
        );
        assert_eq!(
            root.model().share_card_offered(&conversation),
            !was_shared,
            "the offer, shared {was_shared}"
        );
        assert_eq!(
            root.model().share_card(&conversation),
            Some(Intent::ShareCard(conversation.clone())),
            "the overflow's Share stays"
        );
    }
}
