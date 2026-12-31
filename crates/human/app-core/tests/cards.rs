// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! Contact cards through the root, both sides and the loop between them,
//! over two fake nodes (plan §29 step 2 and its exit gate (b);
//! `human-client-ui.md` §13): Share sends the conversation's identity's
//! card and nothing else; the card arrives as a proposal; Accept writes
//! the contact and names the conversation; Decline leaves nothing; an
//! unread card is a proposal again after a restart; a local edit stands;
//! and the identity's private key is in no file of the store.

#![allow(clippy::expect_used, clippy::panic)]

mod common;

use interweave_test_support::endpoint_keys::endpoint_id;
use std::collections::VecDeque;

use base64::Engine as _;
use interweave_human_app_core::{
    CHANGE_QUEUE_WAIT_MS, Command, FacadeSide, Failure, ModelSide, Opener, RouteMove, Surface,
    Update,
};
use interweave_human_store::identity_key::{self, FilesystemCustody, IdentityKey};
use interweave_human_store::{
    AppMessageId, HumanStore, InboundOrigin, NewInbound, OwnCard, StoreOptions,
};
use interweave_human_transport_client::{ClientConfig, TransportClient};
use interweave_human_ui_model::{
    AcceptLine, ContactRef, ConversationKey, Intent, KeyView, Photo, PhotoEdit, PhotoState,
    ProposalItem, ProposalNote, Table, UiModel, UiText, ViewEvent, WindowInput,
};
use interweave_local_client_fake::{FakeConfig, FakeEndpoint, FakeNetwork, FakeNode};
use interweave_profile_config::TrustBoundary;
use interweave_profile_config::paths::ProfilePaths;
use interweave_profile_identity::ProfileIdentity;
use interweave_transport_api::{EndpointId, TransportIdentity};

const WALL: u64 = 1_786_600_000_000;

/// The identity every side leases: the id its TEST-ONLY key derives
/// (ADR-0067), so a facade holding that key may sign as it.
fn human() -> EndpointId {
    endpoint_id("human")
}

/// Write the TEST-ONLY key named `name` at filesystem custody, as
/// `transportctl endpoint init` would mint a key: the record laid out by
/// profile-config, its body the secret. The id it derives.
fn install_test_key(paths: &ProfilePaths, name: &str) -> EndpointId {
    use interweave_profile_config::endpoint_key;
    let (signing, id) = interweave_test_support::endpoint_keys::endpoint_keys(name);
    let public = signing.verifying_key().to_bytes();
    let header = endpoint_key::header_bytes(
        endpoint_key::Custody::FilesystemOnly,
        id.as_str().as_bytes(),
        &public,
    )
    .expect("a header");
    let line = endpoint_key::encode_record(&header, &signing.to_bytes());
    interweave_profile_config::create_private_exclusive_within(
        &identity_key::key_path(paths, &id),
        line.as_bytes(),
        paths.boundary(),
    )
    .expect("installed");
    id
}

fn node() -> FakeConfig {
    node_as("human")
}

/// A node whose one endpoint is the id the TEST-ONLY key `name` derives.
fn node_as(name: &str) -> FakeConfig {
    let id = interweave_test_support::endpoint_keys::endpoint_id(name);
    FakeConfig {
        peer: ProfileIdentity::generate()
            .transport_identity()
            .expect("peer id"),
        endpoints: vec![FakeEndpoint::open(id.clone(), false)],
        default_endpoint: Some(id),
        queue_bound: 16,
    }
}

/// One profile on disk: its paths, its directory, and the id of the key
/// minted with it, as `transportctl endpoint init` would (no client mints
/// one, ADR-0067 decision 5): what its key source opens.
struct Profile {
    _dir: tempfile::TempDir,
    paths: ProfilePaths,
    key_id: EndpointId,
}

fn profile() -> Profile {
    profile_as("human")
}

/// A profile holding the TEST-ONLY key `name`, leasing the id it derives.
fn profile_as(name: &str) -> Profile {
    let dir = common::private_tempdir();
    let paths = ProfilePaths::resolve_embedded(
        "default",
        TrustBoundary::new(dir.path()).expect("boundary"),
    )
    .expect("paths");
    let key_id = install_test_key(&paths, name);
    Profile {
        _dir: dir,
        paths,
        key_id,
    }
}

fn facade(
    node: &FakeNode,
    profile: &Profile,
    key: Option<IdentityKey>,
) -> FacadeSide<FakeNode, FakeNode> {
    facade_with_wall(node, profile, key, || WALL)
}

fn facade_with_wall(
    node: &FakeNode,
    profile: &Profile,
    key: Option<IdentityKey>,
    wall: impl Fn() -> u64 + Send + Sync + 'static,
) -> FacadeSide<FakeNode, FakeNode> {
    facade_at_limit(node, profile, key, wall, 49_152)
}

/// As [`facade_with_wall`], under a payload limit of `limit` bytes.
fn facade_at_limit(
    node: &FakeNode,
    profile: &Profile,
    key: Option<IdentityKey>,
    wall: impl Fn() -> u64 + Send + Sync + 'static,
    limit: usize,
) -> FacadeSide<FakeNode, FakeNode> {
    // The store opens as the profile's identity, the one the client
    // leases: a client leases the identity its store speaks as.
    let store = HumanStore::open_profile(
        &profile.paths,
        &FilesystemCustody,
        &profile.key_id,
        StoreOptions::default(),
    )
    .expect("store");
    let client = TransportClient::new(
        node.clone(),
        node.clone(),
        store,
        ClientConfig {
            client_kind: "human-client".to_owned(),
            endpoints: vec![profile.key_id.clone()],
            channels: vec![],
            max_payload_bytes: limit,
        },
        Box::new(|| WALL),
        0,
    )
    .expect("facade");
    let mut side = FacadeSide::new(client, wall);
    if let Some(key) = key {
        side.set_identity_key(key);
    }
    side
}

/// The profile's key: the one minted with it, else the one its key
/// directory holds, else a new one.
fn key_of(profile: &Profile) -> IdentityKey {
    let id = if identity_key::key_path(&profile.paths, &profile.key_id).exists() {
        Some(profile.key_id.clone())
    } else {
        identity_key::sealed(&profile.paths)
            .expect("listed")
            .first()
            .cloned()
    };
    match id {
        Some(id) => identity_key::open(&profile.paths, &id, &FilesystemCustody)
            .expect("opens")
            .expect("a key"),
        None => identity_key::create(&profile.paths, &FilesystemCustody).expect("created"),
    }
}

#[derive(Default)]
struct Scripted {
    batches: VecDeque<Vec<ViewEvent>>,
}

impl Surface for Scripted {
    fn render(&mut self, _model: &UiModel) {}

    fn take_events(&mut self, _model: &UiModel) -> Vec<ViewEvent> {
        self.batches.pop_front().unwrap_or_default()
    }
}

#[derive(Default)]
struct NoOpener;

impl Opener for NoOpener {
    fn open(&mut self, _destination: &str) {}
    fn ask_network_access(&mut self) {}
    fn authenticate(&mut self) {}
}

struct Root {
    facade: FacadeSide<FakeNode, FakeNode>,
    model: ModelSide<Scripted, NoOpener>,
    updates: Vec<Update>,
}

impl Root {
    fn new(facade: FacadeSide<FakeNode, FakeNode>) -> Self {
        let mut root = Self {
            facade,
            model: ModelSide::new(Scripted::default(), NoOpener),
            updates: Vec::new(),
        };
        let start = root.facade.start().expect("started");
        root.model.apply(Update::Started(Box::new(start)));
        root
    }

    /// The contact's photo as its avatar shows it. The windowed start's
    /// contacts hold no photo's bytes: the avatar coming into view asks the
    /// facade for the photo, which the model then holds.
    async fn photo(&mut self, contact_id: &str, now: u64) -> Option<Photo> {
        self.model.photo_shown(contact_id);
        self.pump(now).await;
        match self.model().contact_photo(contact_id) {
            PhotoState::Shown(photo) => Some(photo.clone()),
            _ => None,
        }
    }

    /// Opens a conversation, as the windowed start holds the rows of the
    /// one open conversation only; opening it closes the one before.
    async fn open(&mut self, key: &ConversationKey, now: u64) {
        self.model.window(WindowInput::Opened(key.clone()));
        self.pump(now).await;
    }

    async fn pump(&mut self, now: u64) {
        self.facade_turn(now).await;
        let commands = self.model.turn();
        let any = !commands.is_empty();
        for command in commands {
            for update in self.facade.execute(command, now).await {
                self.updates.push(update.clone());
                self.model.apply(update);
            }
        }
        if any {
            self.facade_turn(now).await;
        }
    }

    async fn facade_turn(&mut self, now: u64) {
        for update in self.facade.turn(now).await {
            self.updates.push(update.clone());
            self.model.apply(update);
        }
    }

    /// A command run on the facade side directly, its updates applied:
    /// a test that drives the facade's own card rule with no view between,
    /// an own card row's Cancel and its Undo among them.
    async fn run(&mut self, command: Command, now: u64) {
        for update in self.facade.execute(command, now).await {
            self.updates.push(update.clone());
            self.model.apply(update);
        }
    }

    fn will(&mut self, intent: Intent) {
        self.model
            .surface_mut()
            .batches
            .push_back(vec![ViewEvent::Intent(intent)]);
    }

    /// Several intents raised in one turn, as one batch of view events.
    fn will_all(&mut self, intents: Vec<Intent>) {
        self.model
            .surface_mut()
            .batches
            .push_back(intents.into_iter().map(ViewEvent::Intent).collect());
    }

    fn model(&self) -> &UiModel {
        self.model.model()
    }

    fn failed(&self) -> Vec<(Command, Failure)> {
        self.updates
            .iter()
            .filter_map(|u| match u {
                Update::Failed { command, why } => Some((command.clone(), *why)),
                _ => None,
            })
            .collect()
    }
}

fn direct(to: &TransportIdentity) -> ConversationKey {
    ConversationKey::Direct {
        peer: to.clone(),
        endpoint: Some(human()),
    }
}

/// Alice names her card, shares it with Bob, and Bob's loop runs.
async fn shared(alice: &mut Root, bob: &mut Root, b: &FakeNode) {
    alice.will(Intent::SetOwnCard {
        name: "Ada".to_owned(),
        surname: Some("Lovelace".to_owned()),
        photo: PhotoEdit::Keep,
    });
    alice.pump(1).await;
    alice.will(
        alice
            .model()
            .share_card(&direct(b.peer()))
            .expect("offered"),
    );
    alice.pump(2).await;
    alice.pump(3).await;
    bob.pump(4).await;
}

#[tokio::test]
async fn a_valid_card_accepted_creates_the_contact_and_names_the_conversation() {
    let (a, b) = FakeNetwork::pair(node(), node());
    let (pa, pb) = (profile(), profile());
    let mut alice = Root::new(facade(&a, &pa, Some(key_of(&pa))));
    let mut bob = Root::new(facade(&b, &pb, Some(key_of(&pb))));
    alice.pump(0).await;
    bob.pump(0).await;
    bob.open(&direct(a.peer()), 0).await;
    shared(&mut alice, &mut bob, &b).await;
    assert!(alice.failed().is_empty(), "{:?}", alice.failed());

    let from_alice = direct(a.peer());
    let proposals = bob.model().proposals(&from_alice);
    assert_eq!(proposals.len(), 1, "a proposal, {:?}", bob.updates);
    let proposal = &proposals[0];
    assert_eq!(proposal.name, "Ada Lovelace");
    assert_eq!(&proposal.peer, a.peer(), "beside the full PeerId");
    assert_eq!(proposal.accept, AcceptLine::Creates);
    assert_eq!(proposal.key, KeyView::New);
    assert_eq!(proposal.fingerprint, key_of(&pa).fingerprint().to_string());
    assert!(
        bob.model().contacts().is_empty(),
        "nothing written before Accept"
    );

    bob.will(Intent::AcceptCard(proposal.row));
    bob.pump(5).await;
    assert!(bob.failed().is_empty(), "{:?}", bob.failed());
    assert!(
        bob.model().proposals(&from_alice).is_empty(),
        "the proposal is gone"
    );
    let contacts = bob.model().contacts();
    assert_eq!(contacts.len(), 1);
    assert_eq!(contacts[0].name, "Ada Lovelace");
    assert!(contacts[0].name_from_card);
    assert_eq!(
        contacts[0].routes[0].fingerprint.as_deref(),
        Some(key_of(&pa).fingerprint().to_string().as_str()),
        "the contact page shows the key's fingerprint beside the PeerId"
    );
    assert_eq!(
        bob.model().title(&from_alice),
        "Ada Lovelace",
        "the conversation takes the name"
    );
    let store = HumanStore::open_profile(
        &pb.paths,
        &FilesystemCustody,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("reopen");
    assert!(
        store.unread_inbound().expect("read").is_empty(),
        "the card has no Keep"
    );
}

#[tokio::test]
async fn a_declined_card_leaves_nothing_in_the_store() {
    let (a, b) = FakeNetwork::pair(node(), node());
    let (pa, pb) = (profile(), profile());
    let mut alice = Root::new(facade(&a, &pa, Some(key_of(&pa))));
    let mut bob = Root::new(facade(&b, &pb, None));
    alice.pump(0).await;
    bob.pump(0).await;
    bob.open(&direct(a.peer()), 0).await;
    shared(&mut alice, &mut bob, &b).await;
    let row = bob.model().proposals(&direct(a.peer()))[0].row;
    bob.will(Intent::DeclineCard(row));
    bob.pump(5).await;
    assert!(bob.model().proposals(&direct(a.peer())).is_empty());
    let store = HumanStore::open_profile(
        &pb.paths,
        &FilesystemCustody,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("reopen");
    assert!(store.contacts().expect("read").is_empty(), "no contact");
    assert!(
        store.unread_inbound().expect("read").is_empty(),
        "no unread copy"
    );
    assert!(
        store.kept_inbound().expect("read").is_empty(),
        "no kept copy"
    );
}

#[tokio::test]
async fn an_unread_card_is_a_proposal_again_after_a_restart() {
    let (a, b) = FakeNetwork::pair(node(), node());
    let (pa, pb) = (profile(), profile());
    let mut alice = Root::new(facade(&a, &pa, Some(key_of(&pa))));
    let mut bob = Root::new(facade(&b, &pb, None));
    alice.pump(0).await;
    bob.pump(0).await;
    bob.open(&direct(a.peer()), 0).await;
    shared(&mut alice, &mut bob, &b).await;
    assert_eq!(bob.model().proposals(&direct(a.peer())).len(), 1);
    Box::pin(bob.facade.close()).await;
    drop(bob);
    let mut bob = Root::new(facade(&b, &pb, None));
    bob.open(&direct(a.peer()), 0).await;
    let again = bob.model().proposals(&direct(a.peer()));
    assert_eq!(again.len(), 1, "read again from the store");
    assert_eq!(again[0].name, "Ada Lovelace");
}

#[tokio::test]
async fn a_shown_card_left_undecided_is_gone_after_a_restart() {
    let (a, b) = FakeNetwork::pair(node(), node());
    let (pa, pb) = (profile(), profile());
    let mut alice = Root::new(facade(&a, &pa, Some(key_of(&pa))));
    let mut bob = Root::new(facade(&b, &pb, None));
    alice.pump(0).await;
    bob.pump(0).await;
    bob.open(&direct(a.peer()), 0).await;
    shared(&mut alice, &mut bob, &b).await;
    let from_alice = direct(a.peer());
    let shown = bob.model().proposals_viewed(&from_alice, true);
    assert_eq!(shown.len(), 1, "showing the proposal reads it");
    assert!(
        bob.model().proposals_viewed(&from_alice, false).is_empty(),
        "an unfocused window shows nothing"
    );
    bob.model
        .surface_mut()
        .batches
        .push_back(shown.into_iter().map(ViewEvent::Intent).collect());
    bob.pump(5).await;
    assert!(bob.failed().is_empty(), "{:?}", bob.failed());
    assert_eq!(
        bob.model().proposals(&from_alice).len(),
        1,
        "still offered this session"
    );
    assert!(
        bob.model().proposals_viewed(&from_alice, true).is_empty(),
        "read once"
    );
    Box::pin(bob.facade.close()).await;
    drop(bob);
    let store = HumanStore::open_profile(
        &pb.paths,
        &FilesystemCustody,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("reopen");
    assert!(
        store.unread_inbound().expect("read").is_empty(),
        "no durable copy once shown"
    );
    drop(store);
    let mut bob = Root::new(facade(&b, &pb, None));
    bob.open(&from_alice, 0).await;
    assert!(
        bob.model().proposals(&from_alice).is_empty(),
        "not offered again"
    );
}

#[tokio::test]
async fn a_shown_card_is_still_accepted_from_the_sessions_copy() {
    let (a, b) = FakeNetwork::pair(node(), node());
    let (pa, pb) = (profile(), profile());
    let mut alice = Root::new(facade(&a, &pa, Some(key_of(&pa))));
    let mut bob = Root::new(facade(&b, &pb, None));
    alice.pump(0).await;
    bob.pump(0).await;
    bob.open(&direct(a.peer()), 0).await;
    shared(&mut alice, &mut bob, &b).await;
    let from_alice = direct(a.peer());
    let shown = bob.model().proposals_viewed(&from_alice, true);
    bob.model
        .surface_mut()
        .batches
        .push_back(shown.into_iter().map(ViewEvent::Intent).collect());
    bob.pump(5).await;
    let row = bob.model().proposals(&from_alice)[0].row;
    bob.will(Intent::AcceptCard(row));
    bob.pump(6).await;
    assert!(bob.failed().is_empty(), "{:?}", bob.failed());
    assert!(bob.model().proposals(&from_alice).is_empty());
    assert_eq!(bob.model().contacts().len(), 1, "accepted");
    assert_eq!(bob.model().title(&from_alice), "Ada Lovelace");
}

/// Hide conversation takes a shown, undecided proposal with it (message-
/// swipe §10): when its snackbar closes the model releases the proposal's
/// read copy, the facade forgets it, and an Accept then fails with
/// `CopyGone`. Nothing is declined or accepted, and nothing fails on the
/// way. Mutation: the model not releasing `(Table::Unread, row)` -- the
/// Accept after the close finds the copy and writes a contact.
#[tokio::test]
async fn a_hidden_conversations_proposal_loses_its_copy_when_the_snackbar_closes() {
    let (a, b) = FakeNetwork::pair(node(), node());
    let (pa, pb) = (profile(), profile());
    let mut alice = Root::new(facade(&a, &pa, Some(key_of(&pa))));
    let mut bob = Root::new(facade(&b, &pb, None));
    alice.pump(0).await;
    bob.pump(0).await;
    bob.open(&direct(a.peer()), 0).await;
    shared(&mut alice, &mut bob, &b).await;
    let from_alice = direct(a.peer());
    let shown = bob.model().proposals_viewed(&from_alice, true);
    bob.model
        .surface_mut()
        .batches
        .push_back(shown.into_iter().map(ViewEvent::Intent).collect());
    bob.pump(5).await;
    let row = bob.model().proposals(&from_alice)[0].row;
    let context = bob.model().proposal_context(row).expect("held").clone();

    let before = bob.updates.len();
    bob.will(Intent::HideConversation(from_alice.clone()));
    bob.pump(6).await;
    assert!(bob.model().proposals(&from_alice).is_empty(), "hidden");
    let snack = bob.model().snackbar().expect("Conversation hidden");
    bob.view(ViewEvent::SnackbarClosed(snack.id));
    bob.pump(7).await;
    assert!(bob.failed().is_empty(), "{:?}", bob.failed());
    assert!(bob.model().contacts().is_empty(), "nothing accepted");
    assert!(
        !bob.updates[before..]
            .iter()
            .any(|u| matches!(u, Update::CardResolved { .. })),
        "neither accepted nor declined: {:?}",
        &bob.updates[before..]
    );

    let updates = bob
        .facade
        .execute(
            Command::AcceptCard {
                row,
                shown: Box::new(context),
            },
            8,
        )
        .await;
    assert!(
        updates.iter().any(|u| matches!(
            u,
            Update::Failed {
                why: Failure::CopyGone,
                ..
            }
        )),
        "{updates:?}"
    );
}

/// `accept_card`'s stale-context path under ADR-0067, where a route has one
/// key: two cards from one route (so different names, one key) are both
/// shown against an empty route and accepted in one take. The first creates
/// the contact, which makes the second's shown context untrue; it is
/// refused as `ProposalChanged`, written nowhere, given again as judged
/// (never as a card received anew) and its copy put back so a later Accept
/// writes. Mutations: the `ProposalJudged` push dropped; sent as
/// `ReceivedCard`; the `copies.insert` on that error dropped.
#[tokio::test]
async fn two_cards_on_one_route_before_any_accept_refuse_the_second_as_changed_and_keep_its_copy() {
    let (a, b) = FakeNetwork::pair(node(), node());
    let (pa, pb) = (profile(), profile());
    let mut alice = Root::new(facade(&a, &pa, Some(key_of(&pa))));
    let mut bob = Root::new(facade(&b, &pb, None));
    alice.pump(0).await;
    bob.pump(0).await;
    bob.open(&direct(a.peer()), 0).await;
    alice.will(Intent::SetOwnCard {
        name: "Ada".to_owned(),
        surname: Some("Lovelace".to_owned()),
        photo: PhotoEdit::Keep,
    });
    alice.pump(1).await;
    alice.will(Intent::ShareCard(direct(b.peer())));
    alice.pump(2).await;
    alice.pump(3).await;
    // A second card from the same route, the same key, another name.
    alice.will(Intent::SetOwnCard {
        name: "Augusta".to_owned(),
        surname: None,
        photo: PhotoEdit::Keep,
    });
    alice.pump(4).await;
    alice.will(Intent::ShareCard(direct(b.peer())));
    alice.pump(5).await;
    alice.pump(6).await;
    bob.pump(7).await;
    let from_alice = direct(a.peer());
    let both = bob.model().proposals(&from_alice);
    assert_eq!(both.len(), 2, "{:?}", bob.updates);
    assert!(
        both.iter().all(|p| p.key == KeyView::New),
        "both shown against an empty route"
    );
    assert_eq!(
        both[0].fingerprint, both[1].fingerprint,
        "one route, one key"
    );
    let key = both[0].fingerprint.clone();
    let (one, two) = (both[0].row, both[1].row);
    // Both accepted before the facade has run: the second goes as it was
    // shown, new, which the first's Accept made untrue.
    bob.will(Intent::AcceptCard(one));
    bob.will(Intent::AcceptCard(two));
    bob.pump(8).await;
    assert_eq!(
        bob.failed()
            .iter()
            .filter(|(_, why)| *why == Failure::ProposalChanged)
            .count(),
        1,
        "{:?}",
        bob.failed()
    );
    assert_eq!(bob.model().contacts().len(), 1, "the second wrote nothing");
    assert_eq!(
        bob.model().contacts()[0].routes[0].fingerprint.as_deref(),
        Some(key.as_str())
    );
    let again = bob.model().proposals(&from_alice);
    assert_eq!(again.len(), 1);
    assert_eq!(again[0].row, two);
    assert_eq!(again[0].key, KeyView::Same, "given again as it now stands");
    // Judged again, never received anew, so a row the model has let go is
    // not brought back.
    // Twice: once when the first Accept judged the held copies again, once
    // by the refusal itself.
    assert_eq!(
        bob.updates
            .iter()
            .filter(|u| matches!(u, Update::ProposalJudged(p) if p.row == two))
            .count(),
        2,
        "{:?}",
        bob.updates
    );
    assert_eq!(
        bob.updates
            .iter()
            .filter(|u| matches!(u, Update::ReceivedCard(p) if p.row == two))
            .count(),
        1,
        "received once, when it arrived"
    );
    // Accepted as shown now, it writes: the copy was put back.
    bob.will(Intent::AcceptCard(two));
    bob.pump(9).await;
    assert_eq!(
        bob.failed().len(),
        1,
        "only the refusal: {:?}",
        bob.failed()
    );
    assert_eq!(
        bob.model().title(&from_alice),
        "Augusta",
        "the second card wrote"
    );
    assert!(bob.model().proposals(&from_alice).is_empty());
    assert_eq!(bob.model().contacts().len(), 1, "the same contact, updated");
}

#[tokio::test]
async fn a_keep_of_a_shown_cards_copy_is_refused_and_the_card_stays_decidable() {
    let (a, b) = FakeNetwork::pair(node(), node());
    let (pa, pb) = (profile(), profile());
    let mut alice = Root::new(facade(&a, &pa, Some(key_of(&pa))));
    let mut bob = Root::new(facade(&b, &pb, None));
    alice.pump(0).await;
    bob.pump(0).await;
    bob.open(&direct(a.peer()), 0).await;
    // A message too, for an item a Keep can name.
    alice.will(Intent::Send {
        key: direct(b.peer()),
        draft: "hello".to_owned(),
    });
    alice.pump(1).await;
    shared(&mut alice, &mut bob, &b).await;
    let from_alice = direct(a.peer());
    let item = bob.model().messages(&from_alice)[0].key;
    let row = bob.model().proposals(&from_alice)[0].row;
    for intent in bob.model().proposals_viewed(&from_alice, true) {
        let Intent::MarkRead(r) = intent else {
            panic!("{intent:?}")
        };
        bob.facade.execute(Command::MarkRead(r), 5).await;
    }
    let updates = bob
        .facade
        .execute(
            Command::Keep {
                item,
                from: (Table::Unread, row),
            },
            6,
        )
        .await;
    assert!(
        updates.iter().any(|u| matches!(
            u,
            Update::Failed {
                why: Failure::Refused,
                ..
            }
        )),
        "{updates:?}"
    );
    let shown = bob
        .model()
        .proposal_context(row)
        .expect("still offered")
        .clone();
    let updates = bob
        .facade
        .execute(
            Command::AcceptCard {
                row,
                shown: Box::new(shown),
            },
            7,
        )
        .await;
    assert!(
        updates
            .iter()
            .any(|u| matches!(u, Update::CardResolved { row: r, .. } if *r == row)),
        "the copy is still there for Accept: {updates:?}"
    );
    Box::pin(bob.facade.close()).await;
    drop(bob);
    let store = HumanStore::open_profile(
        &pb.paths,
        &FilesystemCustody,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("reopen");
    assert!(
        store.kept_inbound().expect("read").is_empty(),
        "no card kept: nothing else was asked to be"
    );
}

/// A JPEG of `width` × `height`, written straight into the identity's
/// own card: a sender that skipped the re-encode, as a remote one may.
fn own_photo(profile: &Profile, width: u32, height: u32) {
    own_card_raw(profile, "Ada", width, height);
}

/// As [`own_photo`], the card named `name`.
fn own_card_raw(profile: &Profile, name: &str, width: u32, height: u32) {
    let mut bytes = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgb8(image::RgbImage::new(width, height))
        .write_to(&mut bytes, image::ImageFormat::Jpeg)
        .expect("encoded");
    let mut store = HumanStore::open_profile(
        &profile.paths,
        &FilesystemCustody,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("store");
    store
        .set_own_card(
            &OwnCard {
                endpoint: human(),
                name: name.to_owned(),
                surname: None,
                photo: Some(bytes.into_inner()),
                person_saved: true,
            },
            WALL,
        )
        .expect("set");
}

#[tokio::test]
async fn accept_keeps_a_photo_only_when_it_decodes_within_256_by_256() {
    for (width, kept) in [(257, None), (256, Some(true))] {
        let (a, b) = FakeNetwork::pair(node(), node());
        let (pa, pb) = (profile(), profile());
        own_photo(&pa, width, 8);
        let mut alice = Root::new(facade(&a, &pa, Some(key_of(&pa))));
        let mut bob = Root::new(facade(&b, &pb, None));
        alice.pump(0).await;
        bob.pump(0).await;
        bob.open(&direct(a.peer()), 0).await;
        alice.will(Intent::ShareCard(direct(b.peer())));
        alice.pump(1).await;
        alice.pump(2).await;
        bob.pump(3).await;
        let proposal = bob.model().proposals(&direct(a.peer()))[0].clone();
        assert!(proposal.has_photo, "the card carried one, {width} wide");
        bob.will(Intent::AcceptCard(proposal.row));
        bob.pump(4).await;
        assert!(bob.failed().is_empty(), "{:?}", bob.failed());
        let contact = &bob.model().contacts()[0];
        assert_eq!(contact.name, "Ada", "the card is kept");
        assert_eq!(contact.photo_from_card, kept, "{width} wide");
    }
}

#[tokio::test]
async fn share_without_a_key_sends_nothing() {
    let (a, b) = FakeNetwork::pair(node(), node());
    let pa = profile();
    let mut alice = Root::new(facade(&a, &pa, None));
    alice.pump(0).await;
    alice.will(Intent::ShareCard(direct(b.peer())));
    alice.pump(1).await;
    assert_eq!(
        alice.failed(),
        vec![(Command::ShareCard(direct(b.peer())), Failure::NoIdentityKey)]
    );
    let store = HumanStore::open_profile(
        &pa.paths,
        &FilesystemCustody,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("reopen");
    assert!(store.pending_outbound().expect("read").is_empty());
}

/// A limit the card with a noise photo is over and the card without it
/// fits, and one neither fits: a card's fixed fields (its ids, key and
/// signature) alone are some 400 bytes.
const NO_PHOTO_FITS: usize = 2_000;
const NOTHING_FITS: usize = 100;

/// A JPEG of noise written straight into the identity's own card, under
/// the photo bound: an image that compresses little, as a photo does,
/// so the card with it is over [`NO_PHOTO_FITS`] even compressed.
fn own_noise_photo(profile: &Profile) {
    let mut seed = 0x2545_f491_u32;
    let image = image::RgbImage::from_fn(96, 96, |_, _| {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        let [r, g, b, _] = seed.to_le_bytes();
        image::Rgb([r, g, b])
    });
    let mut bytes = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgb8(image)
        .write_to(&mut bytes, image::ImageFormat::Jpeg)
        .expect("encoded");
    let photo = bytes.into_inner();
    assert!(
        photo.len() <= interweave_human_chat_protocol::MAX_CARD_PHOTO_BYTES,
        "{} bytes",
        photo.len()
    );
    let mut store = HumanStore::open_profile(
        &profile.paths,
        &FilesystemCustody,
        &human(),
        StoreOptions::default(),
    )
    .expect("store");
    store
        .set_own_card(
            &OwnCard {
                endpoint: human(),
                name: "Ada".to_owned(),
                surname: None,
                photo: Some(photo),
                person_saved: true,
            },
            WALL,
        )
        .expect("set");
}

/// Contact-cards §5.3, "Too large for this profile": the sheet knows the
/// card's fit before any send, once the session says this node's
/// `PeerId` -- the card with its photo fits, fits only without it, or
/// does not fit at all, by the limit -- and measures again when a Save
/// changes the card. Nothing is sent by measuring. Mutations (as run):
/// `measure_card_fit` answering `Fits` without asking `card_fits` --
/// fails on "over the limit with the photo"; the `FitDue::Owed` set
/// dropped from `set_own_card` -- fails on "after the photo was
/// removed".
#[tokio::test]
async fn the_sheet_knows_the_cards_fit_before_any_send() {
    use interweave_human_ui_model::ShareForm;
    for (limit, photo, form) in [
        (49_152, true, ShareForm::Share),
        (NO_PHOTO_FITS, true, ShareForm::WithoutPhoto),
        (NO_PHOTO_FITS, false, ShareForm::Share),
        (NOTHING_FITS, true, ShareForm::TooLarge),
        (NOTHING_FITS, false, ShareForm::TooLarge),
    ] {
        let (a, _b) = FakeNetwork::pair(node(), node());
        let pa = profile();
        if photo {
            own_noise_photo(&pa);
        } else {
            let mut store = HumanStore::open_profile(
                &pa.paths,
                &FilesystemCustody,
                &human(),
                StoreOptions::default(),
            )
            .expect("store");
            store
                .set_own_card(
                    &OwnCard {
                        endpoint: human(),
                        name: "Ada".to_owned(),
                        surname: None,
                        photo: None,
                        person_saved: true,
                    },
                    WALL,
                )
                .expect("set");
        }
        let mut alice = Root::new(facade_at_limit(&a, &pa, Some(key_of(&pa)), || WALL, limit));
        alice.pump(0).await;
        assert_eq!(
            alice.model().share_form(),
            form,
            "at {limit}, photo {photo}: {:?}",
            alice.updates
        );
        let store = HumanStore::open_profile(
            &pa.paths,
            &FilesystemCustody,
            &human(),
            StoreOptions::default(),
        )
        .expect("reopen");
        assert!(store.pending_outbound().expect("read").is_empty());
    }

    // Measured again on a Save: the photo removed, the card fits.
    let (a, _b) = FakeNetwork::pair(node(), node());
    let pa = profile();
    own_noise_photo(&pa);
    let mut alice = Root::new(facade_at_limit(
        &a,
        &pa,
        Some(key_of(&pa)),
        || WALL,
        NO_PHOTO_FITS,
    ));
    alice.pump(0).await;
    assert_eq!(alice.model().share_form(), ShareForm::WithoutPhoto);
    alice.will(Intent::SetOwnCard {
        name: "Ada".to_owned(),
        surname: None,
        photo: PhotoEdit::Remove,
    });
    alice.pump(1).await;
    assert_eq!(
        alice.model().share_form(),
        ShareForm::Share,
        "after the photo was removed"
    );
}

/// A view that attaches late is made a new model, told by a start (the
/// Android root's relisting): the fit told before it is told again at
/// the next turn, so the new model's sheet does not offer Share for a
/// card over the limit. Mutation (as run): `start` leaving the fit
/// settled -- fails on "a second start".
#[tokio::test]
async fn a_view_attaching_after_the_fit_is_told_it_at_its_start() {
    use interweave_human_ui_model::ShareForm;
    let (a, _b) = FakeNetwork::pair(node(), node());
    let pa = profile();
    own_noise_photo(&pa);
    let mut alice = Root::new(facade_at_limit(
        &a,
        &pa,
        Some(key_of(&pa)),
        || WALL,
        NO_PHOTO_FITS,
    ));
    alice.pump(0).await;
    assert_eq!(
        alice.model().share_form(),
        ShareForm::WithoutPhoto,
        "the premise: told once"
    );
    // Settled: a turn tells it no more.
    let again = alice.facade.turn(1).await;
    assert!(
        !again.iter().any(|u| matches!(u, Update::CardFit(_))),
        "control: settled, {again:?}"
    );
    // The late view: a new model, told by a second start.
    alice.model = ModelSide::new(Scripted::default(), NoOpener);
    let start = alice.facade.start().expect("started again");
    alice.model.apply(Update::Started(Box::new(start)));
    alice.updates.clear();
    alice.pump(2).await;
    assert!(
        alice.updates.iter().any(|u| matches!(
            u,
            Update::CardFit(interweave_human_ui_model::CardFit::WithoutPhoto)
        )),
        "a second start: the fit told again, {:?}",
        alice.updates
    );
    assert_eq!(alice.model().share_form(), ShareForm::WithoutPhoto);
}

/// Contact-cards §5.7.6 and §5.3, "No name yet", with section 9's "a
/// card saved" row (the route label left as the name) and acceptance 16:
/// the card the client made holds the route label and is no name yet;
/// a Save that keeps the label as the name ends it, the page's view told
/// saved; after a discard the next open makes the label card again, and
/// it is no name yet again. Mutations (as run): the facade's Save writing
/// `person_saved: false` -- fails on "the label saved as the name";
/// `ensure_own_card` making its card saved -- fails on "never saved";
/// `identity_view` telling `person_saved: true` whatever the card --
/// fails on "never saved".
#[tokio::test]
async fn a_save_of_the_label_ends_no_name_yet_and_a_discard_brings_it_back() {
    use interweave_human_ui_model::ShareForm;
    let (a, _b) = FakeNetwork::pair(node(), node());
    let pa = profile();
    let label = pa.key_id.as_str().to_owned();
    let mut alice = Root::new(facade(&a, &pa, Some(key_of(&pa))));
    alice.pump(0).await;
    let own = alice.model().identity().expect("the identity").clone();
    assert_eq!(own.given, label, "the premise: the card holds the label");
    assert!(!own.person_saved);
    assert_eq!(alice.model().share_form(), ShareForm::NoName, "never saved");

    alice.will(Intent::SetOwnCard {
        name: label.clone(),
        surname: None,
        photo: PhotoEdit::Keep,
    });
    alice.pump(1).await;
    assert!(alice.failed().is_empty(), "{:?}", alice.failed());
    let own = alice.model().identity().expect("the identity").clone();
    assert_eq!(own.given, label, "the name is still the label");
    assert!(own.person_saved, "told saved");
    assert_eq!(
        alice.model().share_form(),
        ShareForm::Share,
        "the label saved as the name"
    );
    drop(alice);

    let plan = interweave_human_store::at_rest::plan_discard(&pa.paths, &FilesystemCustody)
        .expect("a plan");
    interweave_human_store::at_rest::discard(&pa.paths, &FilesystemCustody, plan.confirm())
        .expect("discarded");
    let mut alice = Root::new(facade(&a, &pa, Some(key_of(&pa))));
    alice.pump(2).await;
    let own = alice.model().identity().expect("the identity").clone();
    assert_eq!(own.given, label, "named by its label again");
    assert!(!own.person_saved);
    assert_eq!(
        alice.model().share_form(),
        ShareForm::NoName,
        "no name yet after a discard"
    );
}

/// Contact-cards §5.3: Share confirmed with the photo goes with the
/// photo or not at all -- over the limit it fails closed, nothing
/// committed and no row shown, never the card without its photo in its
/// place. The sheet the person chose it in showed Share, so its line
/// says the form changed ("A Share that sent nothing"). Mutation (as
/// run): `share_card` building the card without its photo whatever the
/// form -- a row goes.
#[tokio::test]
async fn a_share_confirmed_with_the_photo_that_no_longer_fits_sends_nothing() {
    let (a, b) = FakeNetwork::pair(node(), node());
    let pa = profile();
    own_noise_photo(&pa);
    let mut alice = Root::new(facade_at_limit(
        &a,
        &pa,
        Some(key_of(&pa)),
        || WALL,
        NO_PHOTO_FITS,
    ));
    alice.pump(0).await;
    let to_bob = direct(b.peer());
    alice.will(Intent::ShareCard(to_bob.clone()));
    alice.pump(1).await;
    assert_eq!(
        alice.failed(),
        vec![(Command::ShareCard(to_bob.clone()), Failure::CardNotSent)]
    );
    assert!(alice.model().messages(&to_bob).is_empty(), "no row");
    assert_eq!(
        alice.model().share_state().not_sent_line(&to_bob),
        Some(UiText::ShareCardNotSentChanged),
        "chosen as Share, shown without the photo"
    );
    let store = HumanStore::open_profile(
        &pa.paths,
        &FilesystemCustody,
        &human(),
        StoreOptions::default(),
    )
    .expect("reopen");
    assert!(store.pending_outbound().expect("read").is_empty());
}

/// Contact-cards §5.3 and §5.5: Share without the photo sends the card
/// without it, which arrives with no photo, and the own card row shows
/// what went: no photo. Mutation (as run): the photo kept in the row's
/// `SentCard` -- fails on "the row shows what went".
#[tokio::test]
async fn share_without_the_photo_sends_and_shows_the_card_without_it() {
    use interweave_human_ui_model::SentCard;
    let (a, b) = FakeNetwork::pair(node(), node());
    let (pa, pb) = (profile(), profile());
    own_noise_photo(&pa);
    let mut alice = Root::new(facade_at_limit(
        &a,
        &pa,
        Some(key_of(&pa)),
        || WALL,
        NO_PHOTO_FITS,
    ));
    let mut bob = Root::new(facade(&b, &pb, None));
    alice.pump(0).await;
    bob.pump(0).await;
    bob.open(&direct(a.peer()), 0).await;
    let to_bob = direct(b.peer());
    alice.will(
        alice
            .model()
            .share_card_without_photo(&to_bob)
            .expect("offered"),
    );
    alice.pump(1).await;
    alice.pump(2).await;
    assert!(alice.failed().is_empty(), "{:?}", alice.failed());
    let rows = alice.model().messages(&to_bob);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(
        rows[0].card,
        Some(SentCard {
            name: "Ada".to_owned(),
            photo: None,
        }),
        "the row shows what went"
    );
    bob.pump(3).await;
    let proposal = bob.model().proposals(&direct(a.peer()))[0].clone();
    assert!(!proposal.has_photo, "it arrived without the photo");
}

/// Plan §29 (b), ADR-0059 decision 4: two cards of one name from two
/// `PeerId`s -- the second a lookalike spelling, the same name by design
/// 5.4.1's key -- are two proposals, and Accept never merges them. The
/// note names a contact (case D), in the contact's spelling, so it appears
/// on the second once the first is a contact, and not before.
#[tokio::test]
async fn two_same_name_cards_from_two_peer_ids_are_two_proposals() {
    // The fake joins two nodes at a time, so Bob's one profile is opened on
    // one node of each pair in turn; a card is verified on its sender's
    // route, which is all either receipt depends on.
    let (a, b1) = FakeNetwork::pair(node(), node());
    let (c, b2) = FakeNetwork::pair(node_as("carol"), node());
    let (pa, pc, pb) = (profile(), profile_as("carol"), profile());
    let mut alice = Root::new(facade(&a, &pa, Some(key_of(&pa))));
    let mut bob = Root::new(facade(&b1, &pb, None));
    alice.pump(0).await;
    bob.pump(0).await;
    bob.open(&direct(a.peer()), 0).await;
    shared(&mut alice, &mut bob, &b1).await;
    Box::pin(bob.facade.close()).await;
    drop(bob);
    let mut carol = Root::new(facade(&c, &pc, Some(key_of(&pc))));
    let mut bob = Root::new(facade(&b2, &pb, None));
    carol.pump(0).await;
    bob.pump(0).await;
    // Carol's name is Alice's with a Cyrillic A: the same name by design
    // 5.4.1's key, spelled otherwise, so the note can show whose spelling
    // it names.
    carol.will(Intent::SetOwnCard {
        name: "\u{410}da".to_owned(),
        surname: Some("Lovelace".to_owned()),
        photo: PhotoEdit::Keep,
    });
    carol.pump(1).await;
    carol.will(
        carol
            .model()
            .share_card(&direct(b2.peer()))
            .expect("offered"),
    );
    carol.pump(2).await;
    carol.pump(3).await;
    bob.pump(4).await;

    let from_alice = direct(a.peer());
    let from_carol = ConversationKey::Direct {
        peer: c.peer().clone(),
        endpoint: Some(pc.key_id.clone()),
    };
    // Opening one conversation closes the other, so each is read as it is
    // opened, from the store.
    bob.open(&from_alice, 4).await;
    let first = bob.model().proposals(&from_alice);
    bob.open(&from_carol, 4).await;
    let second = bob.model().proposals(&from_carol);
    assert_eq!((first.len(), second.len()), (1, 1), "{:?}", bob.updates);
    let (first, second) = (first[0].clone(), second[0].clone());
    assert_ne!(first.row, second.row, "two proposals, not one");
    assert_eq!(
        (first.name.as_str(), second.name.as_str()),
        ("Ada Lovelace", "\u{410}da Lovelace"),
        "each as its card spells it"
    );
    assert_eq!((&first.peer, &second.peer), (a.peer(), c.peer()));
    assert_ne!(first.fingerprint, second.fingerprint);
    for p in [&first, &second] {
        assert_eq!(p.accept, AcceptLine::Creates, "{p:?}");
        assert!(p.notes.is_empty(), "no contact to name yet: {p:?}");
        assert_eq!(p.accept_text(), UiText::CardAccept, "case N: {p:?}");
    }
    assert!(bob.model().contacts().is_empty(), "nothing before Accept");

    // The card is decided in its own conversation; Carol's is read once it
    // is open again.
    bob.open(&from_alice, 5).await;
    bob.will(Intent::AcceptCard(first.row));
    bob.pump(5).await;
    bob.open(&from_carol, 5).await;
    let second = bob.model().proposals(&from_carol)[0].clone();
    assert_eq!(second.accept, AcceptLine::Creates, "never an update");
    assert_eq!(
        second.notes,
        vec![ProposalNote::SameName(ContactRef {
            contact_id: bob.model().contacts()[0].contact_id.clone(),
            name: "Ada Lovelace".to_owned(),
        })],
        "the contact it shares a name with, in the contact's spelling"
    );
    assert_eq!(second.accept_text(), UiText::AcceptAsNew, "case D");
    bob.will(Intent::AcceptCard(second.row));
    bob.pump(6).await;
    assert!(bob.failed().is_empty(), "{:?}", bob.failed());
    let contacts = bob.model().contacts();
    assert_eq!(contacts.len(), 2, "two contacts, never merged");
    let mut peers: Vec<_> = contacts
        .iter()
        .map(|k| {
            assert_eq!(k.routes.len(), 1, "{k:?}");
            k.routes[0].peer.clone()
        })
        .collect();
    peers.sort();
    let mut expected = vec![a.peer().clone(), c.peer().clone()];
    expected.sort();
    assert_eq!(peers, expected);
}

#[tokio::test]
async fn the_card_shared_to_two_conversations_is_the_identitys_each_time() {
    // The fake joins two nodes at a time, so the identity is held by two
    // of its roots, one per pair, with one key: what this shows is that
    // each card carries the identity's key and own card, not that one node
    // serves two conversations (the desktop e2e's).
    let (a1, b) = FakeNetwork::pair(node(), node());
    let (a2, c) = FakeNetwork::pair(node(), node());
    let (pa1, pa2, pb, pc) = (profile(), profile(), profile(), profile());
    let fingerprint = key_of(&pa1).fingerprint().to_string();
    let mut to_bob = Root::new(facade(&a1, &pa1, Some(key_of(&pa1))));
    let mut to_carol = Root::new(facade(&a2, &pa2, Some(key_of(&pa1))));
    let mut bob = Root::new(facade(&b, &pb, None));
    let mut carol = Root::new(facade(&c, &pc, None));
    for root in [&mut to_bob, &mut to_carol, &mut bob, &mut carol] {
        root.pump(0).await;
    }
    bob.open(&direct(a1.peer()), 0).await;
    carol.open(&direct(a2.peer()), 0).await;
    shared(&mut to_bob, &mut bob, &b).await;
    shared(&mut to_carol, &mut carol, &c).await;
    for (who, root, from) in [("bob", &bob, &a1), ("carol", &carol, &a2)] {
        let got = root.model().proposals(&direct(from.peer()));
        assert_eq!(got.len(), 1, "{who}");
        assert_eq!(got[0].name, "Ada Lovelace", "{who}");
        assert_eq!(
            got[0].fingerprint, fingerprint,
            "{who}: the conversation's identity's key"
        );
    }
}

#[tokio::test]
async fn the_identity_key_never_enters_the_store() {
    let (a, b) = FakeNetwork::pair(node(), node());
    let (pa, pb) = (profile(), profile());
    let mut alice = Root::new(facade(&a, &pa, Some(key_of(&pa))));
    let mut bob = Root::new(facade(&b, &pb, Some(key_of(&pb))));
    alice.pump(0).await;
    bob.pump(0).await;
    bob.open(&direct(a.peer()), 0).await;
    shared(&mut alice, &mut bob, &b).await;
    let row = bob.model().proposals(&direct(a.peer()))[0].row;
    bob.will(Intent::AcceptCard(row));
    bob.pump(5).await;
    for root in [&mut alice, &mut bob] {
        Box::pin(root.facade.close()).await;
    }
    drop((alice, bob));

    for p in [&pa, &pb] {
        // The record's last 32 bytes are the secret at the filesystem floor.
        let line = std::fs::read_to_string(identity_key::key_path(&p.paths, &p.key_id))
            .expect("the key file");
        let record = base64::engine::general_purpose::STANDARD
            .decode(line.trim())
            .expect("base64");
        let secret = &record[record.len() - 32..];
        let forms: [Vec<u8>; 3] = [
            secret.to_vec(),
            base64::engine::general_purpose::STANDARD
                .encode(secret)
                .into_bytes(),
            secret
                .iter()
                .fold(String::new(), |mut hex, b| {
                    use std::fmt::Write as _;
                    let _ = write!(hex, "{b:02x}");
                    hex
                })
                .into_bytes(),
        ];
        let mut scanned = Vec::new();
        for entry in std::fs::read_dir(p.paths.human_dir()).expect("the store's directory") {
            let path = entry.expect("entry").path();
            scanned.push(
                path.file_name()
                    .expect("a name")
                    .to_string_lossy()
                    .into_owned(),
            );
            let bytes = std::fs::read(&path).expect("read");
            for form in &forms {
                assert!(
                    !bytes.windows(form.len()).any(|w| w == form.as_slice()),
                    "{} holds the identity's private key",
                    path.display()
                );
            }
        }
        assert!(
            scanned
                .iter()
                .any(|n| n == interweave_human_store::STORE_FILE),
            "the control: the store's own file was read, {scanned:?}"
        );
    }
}

#[test]
fn the_model_holds_as_many_read_proposals_as_the_facade_holds_copies() {
    assert_eq!(
        interweave_human_ui_model::READ_PROPOSAL_CAP,
        interweave_human_app_core::READ_COPY_CAP
    );
}

/// A Keep is refused for a card by its kind, verified or not: a stored
/// card that would no longer verify on its route is not keepable either.
#[tokio::test]
async fn a_keep_of_a_card_that_no_longer_verifies_is_refused_by_its_kind() {
    let (a, b) = FakeNetwork::pair(node(), node());
    let pb = profile();
    let row = {
        let mut store = HumanStore::open_profile(
            &pb.paths,
            &FilesystemCustody,
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        )
        .expect("store");
        store
            .commit_unread_inbound(&NewInbound {
                app_message_id: AppMessageId::parse("0000000000000000000000000000000c".to_owned())
                    .expect("id"),
                origin: InboundOrigin {
                    peer: a.peer().clone(),
                    endpoint: Some(human()),
                    channel: None,
                },
                media_type: Some(
                    interweave_transport_api::MediaType::parse(
                        "application/vnd.interweave-human-chat+json;v=2",
                    )
                    .expect("media type"),
                ),
                // A card by its kind, with no key and no signature: one
                // `classify` gives as malformed.
                payload: br#"{"v":2,"kind":"contact_card","app_message_id":"0000000000000000000000000000000c","name":"Ada"}"#
                    .to_vec(),
                received_at: 1,
                kind: interweave_human_store::InboundKind::Text,
            })
            .expect("committed")
    };
    let mut bob = facade(&b, &pb, None);
    let read = bob.execute(Command::MarkRead(row), 1).await;
    assert!(
        read.iter()
            .any(|u| matches!(u, Update::Read(r) if *r == row)),
        "{read:?}"
    );
    let mut alice = Root::new(facade(&a, &profile(), None));
    let mut bob = Root::new(bob);
    alice.pump(0).await;
    bob.pump(0).await;
    bob.open(&direct(a.peer()), 0).await;
    alice.will(Intent::Send {
        key: direct(b.peer()),
        draft: "an item to name".to_owned(),
    });
    alice.pump(1).await;
    alice.pump(2).await;
    bob.pump(3).await;
    let item = bob.model().messages(&direct(a.peer()))[0].key;
    let updates = bob
        .facade
        .execute(
            Command::Keep {
                item,
                from: (Table::Unread, row),
            },
            3,
        )
        .await;
    assert!(
        updates.iter().any(|u| matches!(
            u,
            Update::Failed {
                why: Failure::Refused,
                ..
            }
        )),
        "{updates:?}"
    );
    Box::pin(bob.facade.close()).await;
    drop(bob);
    let store = HumanStore::open_profile(
        &pb.paths,
        &FilesystemCustody,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("reopen");
    assert!(
        store.kept_inbound().expect("read").is_empty(),
        "nothing kept"
    );
}

/// Schema v10: a card received end to end is stored with the kind the
/// client's own classification of the stored row gives it, so the badge
/// counts what the start shows. Mutation: the transport client
/// committing a card as text.
#[tokio::test]
async fn a_received_cards_stored_kind_is_the_listings_own() {
    let (a, b) = FakeNetwork::pair(node(), node());
    let (pa, pb) = (profile(), profile());
    let mut alice = Root::new(facade(&a, &pa, Some(key_of(&pa))));
    let mut bob = Root::new(facade(&b, &pb, None));
    alice.pump(0).await;
    bob.pump(0).await;
    bob.open(&direct(a.peer()), 0).await;
    shared(&mut alice, &mut bob, &b).await;
    assert_eq!(
        bob.model().proposals(&direct(a.peer())).len(),
        1,
        "control: the card arrived"
    );
    Box::pin(bob.facade.close()).await;
    drop(bob);
    let store = HumanStore::open_profile(
        &pb.paths,
        &FilesystemCustody,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("reopen");
    let rows = store.unread_inbound().expect("read");
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0].kind, interweave_human_store::InboundKind::Card);
    assert_eq!(
        interweave_human_app_core::stored_kind(&rows[0]),
        rows[0].kind
    );
}

#[tokio::test]
async fn a_deleted_contact_is_gone_and_the_next_card_from_its_route_is_a_new_contact() {
    let (a, b) = FakeNetwork::pair(node(), node());
    let (pa, pb) = (profile(), profile());
    let mut alice = Root::new(facade(&a, &pa, Some(key_of(&pa))));
    let mut bob = Root::new(facade(&b, &pb, None));
    alice.pump(0).await;
    bob.pump(0).await;
    bob.open(&direct(a.peer()), 0).await;
    shared(&mut alice, &mut bob, &b).await;
    let row = bob.model().proposals(&direct(a.peer()))[0].row;
    bob.will(Intent::AcceptCard(row));
    bob.pump(5).await;
    let contact_id = bob.model().contacts()[0].contact_id.clone();
    let delete = bob.model().delete_contact(&contact_id).expect("offered");
    bob.will(delete);
    bob.pump(6).await;
    assert!(bob.model().contacts().is_empty(), "deleted");
    assert!(bob.model().delete_contact(&contact_id).is_none());

    shared(&mut alice, &mut bob, &b).await;
    let proposal = bob.model().proposals(&direct(a.peer()))[0].clone();
    assert_eq!(proposal.accept, AcceptLine::Creates, "a new contact");
    assert_eq!(proposal.key, KeyView::New, "no key survived the delete");
}

/// A PNG of `w` × `h`, as a person's file might hold one.
fn png(w: u32, h: u32) -> Vec<u8> {
    let image = image::RgbImage::from_fn(w, h, |x, y| {
        image::Rgb([
            u8::try_from(x % 256).unwrap_or(0),
            u8::try_from(y % 256).unwrap_or(0),
            90,
        ])
    });
    let mut out = Vec::new();
    image::DynamicImage::ImageRgb8(image)
        .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
        .expect("a PNG");
    out
}

/// What the screens are given of a photo: the own card's, decoded, for
/// its edit; a proposal's, nothing but that there is one; an accepted
/// contact's, decoded within the bound, with where it came from and
/// when, and when the name came too (plan section 29's exit gate: the
/// contact page says where each value came from).
#[tokio::test]
async fn a_photo_reaches_the_screens_decoded_only_once_it_is_accepted_with_its_time() {
    let (a, b) = FakeNetwork::pair(node(), node());
    let (pa, pb) = (profile(), profile());
    let mut alice = Root::new(facade(&a, &pa, Some(key_of(&pa))));
    let mut bob = Root::new(facade(&b, &pb, Some(key_of(&pb))));
    alice.pump(0).await;
    bob.pump(0).await;
    bob.open(&direct(a.peer()), 0).await;
    alice.will(Intent::SetOwnCard {
        name: "Ada".to_owned(),
        surname: None,
        photo: PhotoEdit::Chosen(png(400, 300)),
    });
    alice.pump(1).await;
    assert!(alice.failed().is_empty(), "{:?}", alice.failed());
    let own = alice.model().identity().expect("the identity").clone();
    let photo = own.photo.expect("the own card's photo, decoded");
    assert!(
        photo.width <= 256 && photo.height <= 256,
        "the card's bound"
    );
    assert_eq!(photo.rgba.len(), (photo.width * photo.height * 4) as usize);
    assert_eq!((own.given.as_str(), own.surname.as_deref()), ("Ada", None));
    alice.will(
        alice
            .model()
            .share_card(&direct(b.peer()))
            .expect("offered"),
    );
    alice.pump(2).await;
    alice.pump(3).await;
    bob.pump(4).await;

    let from_alice = direct(a.peer());
    let proposal = bob.model().proposals(&from_alice)[0].clone();
    assert!(proposal.has_photo, "the proposal says there is one");
    assert!(
        bob.model().contacts().is_empty(),
        "and nothing is decoded for it"
    );

    bob.will(Intent::AcceptCard(proposal.row));
    bob.pump(5).await;
    let contact = bob.model().contacts()[0].clone();
    let photo = bob
        .photo(&contact.contact_id, 6)
        .await
        .expect("the accepted photo, decoded");
    assert!(photo.width <= 256 && photo.height <= 256);
    assert_eq!(contact.photo_from_card, Some(true));
    assert_eq!(contact.photo_at, Some(WALL), "when it came");
    assert_eq!(contact.name_at, Some(WALL), "when the name came");
}

/// Alice sets her card to `name` and `surname` with `photo` and shares it
/// with Bob again, from `t`; the proposal Bob is shown.
async fn shared_again(
    alice: &mut Root,
    bob: &mut Root,
    (a, b): (&FakeNode, &FakeNode),
    card: (&str, Option<&str>, PhotoEdit),
    t: u64,
) -> ProposalItem {
    alice.will(Intent::SetOwnCard {
        name: card.0.to_owned(),
        surname: card.1.map(str::to_owned),
        photo: card.2,
    });
    alice.pump(t).await;
    alice.will(Intent::ShareCard(direct(b.peer())));
    alice.pump(t + 1).await;
    alice.pump(t + 2).await;
    bob.pump(t + 3).await;
    let shown = bob.model().proposals(&direct(a.peer()));
    assert_eq!(shown.len(), 1, "one proposal at a time here");
    shown[0].clone()
}

// Case S (design/2026-10-21-contact-cards.md section 5.4.1): a card is
// Close alone when Accept would write nothing -- the key recorded and each
// value the person's or already the card's -- and Update whenever a value
// that is not the person's would change. Mutations: `changes_nothing`
// ignoring the person's name (the "Countess" case is Update); ignoring the
// photo (the photo case is Close). The key is read too, but under ADR-0067
// decision 5 a card's key derives its route (a card whose key does not is
// malformed), so a route's recorded key equals the card's or is unrecorded
// and a key that differs does not arrive: nothing here would tell
// `changes_nothing` reading the key from ignoring it.
#[tokio::test]
async fn a_card_that_changes_nothing_offers_close_alone_and_one_that_changes_a_card_value_updates()
{
    let (a, b) = FakeNetwork::pair(node(), node());
    let (pa, pb) = (profile(), profile());
    let mut alice = Root::new(facade(&a, &pa, Some(key_of(&pa))));
    let mut bob = Root::new(facade(&b, &pb, None));
    alice.pump(0).await;
    bob.pump(0).await;
    bob.open(&direct(a.peer()), 0).await;
    shared(&mut alice, &mut bob, &b).await;
    let first = bob.model().proposals(&direct(a.peer()))[0].clone();
    assert_eq!(first.accept, AcceptLine::Creates);
    bob.will(Intent::AcceptCard(first.row));
    bob.pump(5).await;
    let contact_id = bob.model().contacts()[0].contact_id.clone();

    // The same card again: nothing to write, so Close (Decline) alone.
    let same = shared_again(
        &mut alice,
        &mut bob,
        (&a, &b),
        ("Ada", Some("Lovelace"), PhotoEdit::Keep),
        10,
    )
    .await;
    assert_eq!(same.accept, AcceptLine::Matches("Ada Lovelace".to_owned()));
    assert_eq!(same.accept_text(), UiText::Close);
    assert_eq!(
        bob.model().card_actions(same.row),
        vec![Intent::DeclineCard(same.row)]
    );
    bob.will(Intent::DeclineCard(same.row));
    bob.pump(15).await;
    assert!(
        bob.model().proposals(&direct(a.peer())).is_empty(),
        "closed"
    );

    // A changed name the card gave: Update.
    let renamed = shared_again(
        &mut alice,
        &mut bob,
        (&a, &b),
        ("Ada", None, PhotoEdit::Keep),
        20,
    )
    .await;
    assert_eq!(
        renamed.accept,
        AcceptLine::Updates("Ada Lovelace".to_owned())
    );
    assert_eq!(
        bob.model().card_actions(renamed.row),
        vec![
            Intent::AcceptCard(renamed.row),
            Intent::DeclineCard(renamed.row)
        ]
    );
    bob.will(Intent::DeclineCard(renamed.row));
    bob.pump(25).await;

    // The person names the contact: a card's other name changes nothing.
    bob.will(Intent::RenameContact {
        contact_id,
        name: "Countess".to_owned(),
    });
    bob.pump(30).await;
    let kept = shared_again(
        &mut alice,
        &mut bob,
        (&a, &b),
        ("Ada", Some("Byron"), PhotoEdit::Keep),
        40,
    )
    .await;
    assert_eq!(kept.accept, AcceptLine::Matches("Countess".to_owned()));
    bob.will(Intent::DeclineCard(kept.row));
    bob.pump(45).await;

    // A photo the contact does not hold, and no person's photo: Update.
    let photo = shared_again(
        &mut alice,
        &mut bob,
        (&a, &b),
        ("Ada", Some("Byron"), PhotoEdit::Chosen(png(64, 64))),
        50,
    )
    .await;
    assert_eq!(photo.accept, AcceptLine::Updates("Countess".to_owned()));
}

/// A contact change judges the held proposals again from the unread cards
/// alone, read by their kind: not one of the unread messages beside them
/// (j78; the walk of every unread row is SPIKE-011's read-walk baseline).
/// The proposal is still judged again, the control. Mutation: the cards
/// read by a walk of every unread row.
#[tokio::test]
async fn a_contact_change_reads_the_unread_cards_and_no_message() {
    const MESSAGES: u64 = 20;
    let (a, b) = FakeNetwork::pair(node(), node());
    let (pa, pb) = (profile(), profile());
    let mut alice = Root::new(facade(&a, &pa, Some(key_of(&pa))));
    let mut bob = Root::new(facade(&b, &pb, None));
    alice.pump(0).await;
    bob.pump(0).await;
    bob.open(&direct(a.peer()), 0).await;
    shared(&mut alice, &mut bob, &b).await;
    let from_alice = direct(a.peer());
    let first = bob.model().proposals(&from_alice)[0].row;
    bob.will(Intent::AcceptCard(first));
    bob.pump(5).await;
    let contact_id = bob.model().contacts()[0].contact_id.clone();
    for n in 0..MESSAGES {
        alice.will(Intent::Send {
            key: direct(b.peer()),
            draft: format!("message {n}"),
        });
        alice.pump(6).await;
        bob.pump(7).await;
    }
    let same = shared_again(
        &mut alice,
        &mut bob,
        (&a, &b),
        ("Ada", Some("Lovelace"), PhotoEdit::Keep),
        10,
    )
    .await;
    assert_eq!(same.accept, AcceptLine::Matches("Ada Lovelace".to_owned()));
    assert_eq!(
        bob.model().messages(&from_alice).len(),
        usize::try_from(MESSAGES).expect("small"),
        "control: the messages are held beside the card"
    );

    let before = bob.facade.rows_read();
    bob.will(Intent::DeleteContact { contact_id });
    bob.pump(20).await;
    assert!(bob.failed().is_empty(), "{:?}", bob.failed());
    let read = bob.facade.rows_read() - before;
    assert!(
        (1..MESSAGES).contains(&read),
        "the cards read, no message: {read} rows"
    );
    let again = bob.model().proposals(&from_alice);
    assert_eq!(again[0].accept, AcceptLine::Creates, "judged again");
}

// A held proposal is judged again when the person changes a contact: a
// card that matched a contact (case S, Close alone) offers Accept once
// that contact is deleted, since Accept would now make one -- whether the
// proposal was still unshown or shown and undecided. Mutation: the facade
// not judging held proposals again after a delete (Close alone stays).
#[tokio::test]
async fn a_matching_card_offers_accept_again_once_its_contact_is_deleted() {
    for shown_first in [false, true] {
        let (a, b) = FakeNetwork::pair(node(), node());
        let (pa, pb) = (profile(), profile());
        let mut alice = Root::new(facade(&a, &pa, Some(key_of(&pa))));
        let mut bob = Root::new(facade(&b, &pb, None));
        alice.pump(0).await;
        bob.pump(0).await;
        bob.open(&direct(a.peer()), 0).await;
        shared(&mut alice, &mut bob, &b).await;
        let from_alice = direct(a.peer());
        let first = bob.model().proposals(&from_alice)[0].row;
        bob.will(Intent::AcceptCard(first));
        bob.pump(5).await;
        let contact_id = bob.model().contacts()[0].contact_id.clone();
        let same = shared_again(
            &mut alice,
            &mut bob,
            (&a, &b),
            ("Ada", Some("Lovelace"), PhotoEdit::Keep),
            10,
        )
        .await;
        assert_eq!(same.accept, AcceptLine::Matches("Ada Lovelace".to_owned()));
        if shown_first {
            let viewed = bob.model().proposals_viewed(&from_alice, true);
            assert!(!viewed.is_empty(), "shown, so read");
            bob.model
                .surface_mut()
                .batches
                .push_back(viewed.into_iter().map(ViewEvent::Intent).collect());
            bob.pump(15).await;
        }
        bob.will(Intent::DeleteContact { contact_id });
        bob.pump(20).await;
        assert!(bob.failed().is_empty(), "{:?}", bob.failed());
        let again = bob.model().proposals(&from_alice);
        assert_eq!(again.len(), 1, "shown first: {shown_first}");
        assert_eq!(
            again[0].accept,
            AcceptLine::Creates,
            "shown first: {shown_first}"
        );
        assert_eq!(
            bob.model().card_actions(again[0].row),
            vec![
                Intent::AcceptCard(again[0].row),
                Intent::DeclineCard(again[0].row)
            ]
        );
        bob.will(Intent::AcceptCard(again[0].row));
        bob.pump(25).await;
        assert!(bob.failed().is_empty(), "{:?}", bob.failed());
        assert_eq!(bob.model().contacts().len(), 1, "accepted as a new contact");
    }
}

// The same after an Accept: of two cards on one route, the older matches
// its contact (case S) until the newer, carrying another name, is
// accepted; then the older would write its name back, so it offers
// Accept. Mutation: the facade not judging held proposals again after an
// Accept.
#[tokio::test]
async fn a_matching_card_offers_accept_once_another_card_on_its_route_is_accepted() {
    let (a, b) = FakeNetwork::pair(node(), node());
    let (pa, pb) = (profile(), profile());
    let mut alice = Root::new(facade(&a, &pa, Some(key_of(&pa))));
    let mut bob = Root::new(facade(&b, &pb, None));
    alice.pump(0).await;
    bob.pump(0).await;
    bob.open(&direct(a.peer()), 0).await;
    shared(&mut alice, &mut bob, &b).await;
    let from_alice = direct(a.peer());
    let first = bob.model().proposals(&from_alice)[0].row;
    bob.will(Intent::AcceptCard(first));
    bob.pump(5).await;
    let older = shared_again(
        &mut alice,
        &mut bob,
        (&a, &b),
        ("Ada", Some("Lovelace"), PhotoEdit::Keep),
        10,
    )
    .await;
    assert_eq!(older.accept, AcceptLine::Matches("Ada Lovelace".to_owned()));
    // A second card on the route, with another surname.
    alice.will(Intent::SetOwnCard {
        name: "Ada".to_owned(),
        surname: Some("Byron".to_owned()),
        photo: PhotoEdit::Keep,
    });
    alice.pump(20).await;
    alice.will(Intent::ShareCard(direct(b.peer())));
    alice.pump(21).await;
    alice.pump(22).await;
    bob.pump(23).await;
    let both = bob.model().proposals(&from_alice);
    assert_eq!(both.len(), 2);
    let newer = both
        .iter()
        .find(|p| p.row != older.row)
        .expect("the newer")
        .clone();
    assert_eq!(newer.accept, AcceptLine::Updates("Ada Lovelace".to_owned()));
    bob.will(Intent::AcceptCard(newer.row));
    bob.pump(25).await;
    assert!(bob.failed().is_empty(), "{:?}", bob.failed());
    let left = bob.model().proposals(&from_alice);
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].row, older.row);
    assert_eq!(left[0].accept, AcceptLine::Updates("Ada Byron".to_owned()));
    assert_eq!(
        bob.model().card_actions(older.row),
        vec![
            Intent::AcceptCard(older.row),
            Intent::DeclineCard(older.row)
        ]
    );
}

impl Root {
    fn view(&mut self, event: ViewEvent) {
        self.model.surface_mut().batches.push_back(vec![event]);
    }
}

/// Contact-cards design 5.4.2 through the loop: Accept saves the contact,
/// the snackbar's Undo deletes it with its route, and the proposal comes
/// back read and decidable from the session's copy -- an Accept after the
/// Undo saves it again.
#[tokio::test]
async fn undo_of_an_accept_deletes_the_contact_and_the_proposal_returns_to_accept_again() {
    let (a, b) = FakeNetwork::pair(node(), node());
    let (pa, pb) = (profile(), profile());
    let mut alice = Root::new(facade(&a, &pa, Some(key_of(&pa))));
    let mut bob = Root::new(facade(&b, &pb, None));
    alice.pump(0).await;
    bob.pump(0).await;
    bob.open(&direct(a.peer()), 0).await;
    shared(&mut alice, &mut bob, &b).await;
    let from_alice = direct(a.peer());
    let row = bob.model().proposals(&from_alice)[0].row;
    bob.will(Intent::AcceptCard(row));
    bob.pump(5).await;
    assert_eq!(bob.model().contacts().len(), 1);
    assert_eq!(bob.model().card_answers(&from_alice).len(), 1);
    let snack = bob.model().snackbar().expect("Contact saved");
    bob.view(ViewEvent::Undo(snack.id));
    bob.pump(6).await;
    assert!(bob.failed().is_empty(), "{:?}", bob.failed());
    assert!(bob.model().contacts().is_empty(), "the contact is gone");
    assert!(bob.model().card_answers(&from_alice).is_empty());
    assert_eq!(bob.model().proposals(&from_alice).len(), 1, "back");
    let store = HumanStore::open_profile(
        &pb.paths,
        &FilesystemCustody,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("reopen");
    assert!(store.contacts().expect("read").is_empty(), "nothing stored");
    assert!(
        store.unread_inbound().expect("read").is_empty(),
        "and no durable copy came back: the proposal is read"
    );
    drop(store);

    bob.will(Intent::AcceptCard(row));
    bob.pump(7).await;
    assert!(bob.failed().is_empty(), "{:?}", bob.failed());
    assert_eq!(bob.model().contacts().len(), 1, "saved again");
}

/// 5.4.3: Undo of a Decline brings the proposal back; once a snackbar
/// closes, the facade side lets the card go, and an Undo then finds
/// nothing to restore.
#[tokio::test]
async fn undo_of_a_decline_returns_the_proposal_and_a_closed_snackbar_lets_the_card_go() {
    let (a, b) = FakeNetwork::pair(node(), node());
    let (pa, pb) = (profile(), profile());
    let mut alice = Root::new(facade(&a, &pa, Some(key_of(&pa))));
    let mut bob = Root::new(facade(&b, &pb, None));
    alice.pump(0).await;
    bob.pump(0).await;
    bob.open(&direct(a.peer()), 0).await;
    shared(&mut alice, &mut bob, &b).await;
    let from_alice = direct(a.peer());
    let row = bob.model().proposals(&from_alice)[0].row;
    bob.will(Intent::DeclineCard(row));
    bob.pump(5).await;
    assert!(bob.model().proposals(&from_alice).is_empty());
    let snack = bob.model().snackbar().expect("Card declined");
    bob.view(ViewEvent::Undo(snack.id));
    bob.pump(6).await;
    assert_eq!(bob.model().proposals(&from_alice).len(), 1, "back");

    bob.will(Intent::DeclineCard(row));
    bob.pump(7).await;
    let snack = bob.model().snackbar().expect("Card declined");
    bob.view(ViewEvent::SnackbarClosed(snack.id));
    bob.pump(8).await;
    let updates = bob.facade.execute(Command::UndoCard(row), 9).await;
    assert!(
        updates.iter().any(|u| matches!(
            u,
            Update::Failed {
                why: Failure::NoSuchRow,
                ..
            }
        )),
        "the card was let go: {updates:?}"
    );
}

/// A facade whose identity key comes from its file through `cipher`, as
/// every root composes it (design/2026-10-24-identity-key.md).
fn facade_with_source(
    node: &FakeNode,
    profile: &Profile,
    cipher: Box<dyn identity_key::KeyCipher + Send>,
) -> FacadeSide<FakeNode, FakeNode> {
    let mut side = facade(node, profile, None);
    side.set_key_source(interweave_human_app_core::KeySource::new(
        profile.paths.clone(),
        profile.key_id.clone(),
        cipher,
    ));
    side
}

fn own_key(root: &Root) -> interweave_human_ui_model::OwnKey {
    root.model().identity().expect("the identity").key.clone()
}

/// Design sections 3 and 4.1, acceptance items 2, 5 and 6 at the facade:
/// a damaged key file leaves the identity keyless and named so, its card
/// still saves, and Share is refused. No key is made in its place
/// (ADR-0067 decision 5: the id derives from the key, so a new key is a
/// new identity, never this one's): the file is left as it is.
#[tokio::test]
async fn a_damaged_key_is_named_the_card_still_saves_and_the_file_is_left() {
    use interweave_human_ui_model::{KeyProblem, OwnKey};
    let (a, b) = FakeNetwork::pair(node(), node());
    let (pa, pb) = (profile(), profile());
    let mut alice = Root::new(facade_with_source(&a, &pa, Box::new(FilesystemCustody)));
    let mut bob = Root::new(facade(&b, &pb, None));
    alice.pump(0).await;
    bob.pump(0).await;
    bob.open(&direct(a.peer()), 0).await;
    let OwnKey::Ready { .. } = own_key(&alice) else {
        panic!("a first key: {:?}", own_key(&alice))
    };
    shared(&mut alice, &mut bob, &b).await;
    let from_alice = direct(a.peer());
    let row = bob.model().proposals(&from_alice)[0].row;
    bob.will(Intent::AcceptCard(row));
    bob.pump(5).await;
    drop(alice);

    // Alice's key file is damaged; she starts again.
    let file = identity_key::key_path(&pa.paths, &pa.key_id);
    std::fs::write(&file, "not a record\n").expect("damage");
    let mut alice = Root::new(facade_with_source(&a, &pa, Box::new(FilesystemCustody)));
    alice.pump(6).await;
    assert_eq!(own_key(&alice), OwnKey::Unusable(KeyProblem::Damaged));
    alice.will(Intent::SetOwnCard {
        name: "Ada".to_owned(),
        surname: Some("King".to_owned()),
        photo: PhotoEdit::Keep,
    });
    alice.pump(7).await;
    assert!(
        alice.failed().is_empty(),
        "Save needs no key: {:?}",
        alice.failed()
    );
    assert_eq!(alice.model().identity().expect("shown").name, "Ada King");
    let to_bob = direct(b.peer());
    alice.will(alice.model().share_card(&to_bob).expect("offered"));
    alice.pump(8).await;
    assert!(
        alice
            .failed()
            .iter()
            .any(|(_, why)| *why == Failure::NoIdentityKey),
        "nothing is signed without a key"
    );
    assert_eq!(own_key(&alice), OwnKey::Unusable(KeyProblem::Damaged));
    assert_eq!(
        std::fs::read_to_string(&file).expect("read"),
        "not a record\n",
        "the refused file is left as it is"
    );
}

/// Acceptance item 9 at the facade: a key file gone after a share is
/// missing and nothing makes one by itself (ADR-0067 decision 5: a new
/// key is a new identity).
#[tokio::test]
async fn a_missing_key_after_a_share_is_named_and_no_key_is_made_by_itself() {
    use interweave_human_ui_model::{KeyProblem, OwnKey};
    let (a, b) = FakeNetwork::pair(node(), node());
    let (pa, pb) = (profile(), profile());
    let mut alice = Root::new(facade_with_source(&a, &pa, Box::new(FilesystemCustody)));
    let mut bob = Root::new(facade(&b, &pb, None));
    alice.pump(0).await;
    bob.pump(0).await;
    shared(&mut alice, &mut bob, &b).await;
    drop(alice);
    let file = identity_key::key_path(&pa.paths, &pa.key_id);
    std::fs::remove_file(&file).expect("lost");
    let mut alice = Root::new(facade_with_source(&a, &pa, Box::new(NoSeal)));
    alice.pump(5).await;
    assert_eq!(own_key(&alice), OwnKey::Unusable(KeyProblem::Missing));
    assert!(!file.exists(), "no key made by itself");
}

/// The row `queued` named, from the updates since they were cleared.
fn queued(root: &Root) -> interweave_human_store::RowId {
    root.updates
        .iter()
        .find_map(|u| match u {
            Update::CardQueued { row, .. } => Some(*row),
            _ => None,
        })
        .expect("a card queued")
}

/// The share Details names, as the store holds it.
fn stored_share(profile: &Profile, to: &FakeNode) -> Option<u64> {
    HumanStore::open_profile(
        &profile.paths,
        &FilesystemCustody,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("reopen")
    .card_shared_at(to.peer(), &human())
    .expect("read")
}

/// Cards section 5.3, architect-cto's ruling of 2026-10-27: a
/// conversation's `card_shared_at` is written when the card's row reaches
/// Accepted by remote transport and by nothing earlier -- not while it is
/// Not sent, not by a Cancel, and a row pending across a restart is a
/// share once it is accepted after it. Mutations: the write back at queue
/// time; the start not listing the pending card rows.
#[tokio::test]
async fn a_card_is_shared_when_it_is_accepted_and_not_before() {
    use interweave_transport_api::TransportError;
    let (a, b) = FakeNetwork::pair(node(), node());
    let (pa, pb) = (profile(), profile());
    let mut alice = Root::new(facade(&a, &pa, Some(key_of(&pa))));
    let mut bob = Root::new(facade(&b, &pb, None));
    alice.pump(0).await;
    bob.pump(0).await;
    bob.open(&direct(a.peer()), 0).await;
    alice.will(Intent::SetOwnCard {
        name: "Ada".to_owned(),
        surname: None,
        photo: PhotoEdit::Keep,
    });
    alice.pump(1).await;
    let to_bob = direct(b.peer());

    // Not sent, then cancelled: no share.
    a.inject_send(TransportError::UnauthorizedPeer);
    alice.updates.clear();
    alice.will(Intent::ShareCard(to_bob.clone()));
    alice.pump(2).await;
    let row = queued(&alice);
    assert_eq!(alice.model().card_shared_at(&to_bob), None, "Not sent");
    alice.run(Command::Cancel(row), 3).await;
    assert!(
        alice
            .updates
            .iter()
            .any(|u| matches!(u, Update::Cancelled { row: r, .. } if *r == row)),
        "cancelled"
    );
    alice.pump(3).await;
    assert_eq!(alice.model().card_shared_at(&to_bob), None, "cancelled");

    // Sending across a restart, accepted after it: a share.
    a.inject_send(TransportError::Overloaded);
    alice.will(Intent::ShareCard(to_bob.clone()));
    alice.pump(4).await;
    assert_eq!(alice.model().card_shared_at(&to_bob), None, "Sending");
    drop(alice);
    assert_eq!(
        stored_share(&pa, &b),
        None,
        "nothing written before it went"
    );
    a.restart();
    let mut alice = Root::new(facade(&a, &pa, Some(key_of(&pa))));
    for at in 5..9 {
        alice.pump(at * 60_000).await;
    }
    assert_eq!(
        alice.model().card_shared_at(&to_bob),
        Some(WALL),
        "accepted: shared"
    );
    bob.pump(10 * 60_000).await;
    assert!(
        !bob.model().proposals(&direct(a.peer())).is_empty(),
        "the card arrived"
    );
    drop(alice);
    assert_eq!(stored_share(&pa, &b), Some(WALL));
}

/// #467 F1: a card row pending from before a restart is a share once it
/// is accepted, though no view ever listed the store -- the Android
/// service runs turns from its start and lists only for a view.
/// Mutation: the pending rows read only by a listing.
#[tokio::test]
async fn a_card_pending_across_a_restart_is_shared_with_no_listing() {
    use interweave_transport_api::TransportError;
    let (a, b) = FakeNetwork::pair(node(), node());
    let (pa, pb) = (profile(), profile());
    let mut alice = Root::new(facade(&a, &pa, Some(key_of(&pa))));
    let mut bob = Root::new(facade(&b, &pb, None));
    alice.pump(0).await;
    bob.pump(0).await;
    a.inject_send(TransportError::Overloaded);
    alice.will(Intent::ShareCard(direct(b.peer())));
    alice.pump(1).await;
    drop(alice);
    a.restart();
    // The service's facade: turns, and never a listing.
    let mut side = facade(&a, &pa, Some(key_of(&pa)));
    let mut told = Vec::new();
    for at in 2..6 {
        told.extend(side.turn(at * 60_000).await);
    }
    assert!(
        told.iter().any(|u| matches!(u, Update::CardShared { .. })),
        "told: {told:?}"
    );
    drop(side);
    assert_eq!(stored_share(&pa, &b), Some(WALL));
}

/// #467 F5: a share the store refuses to record at Accepted is said once
/// as such and written at the next turn, never lost with its row. The
/// refusal is a time the store cannot hold; the share is recorded at
/// the write that holds. Mutation: the owed share dropped.
#[tokio::test]
async fn a_share_the_store_refuses_at_accepted_is_written_at_the_next_turn() {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU64, Ordering};
    let (a, b) = FakeNetwork::pair(node(), node());
    let (pa, pb) = (profile(), profile());
    let clock = Arc::new(AtomicU64::new(WALL));
    let wall = Arc::clone(&clock);
    let mut alice = Root::new(facade_with_wall(&a, &pa, Some(key_of(&pa)), move || {
        wall.load(Ordering::Relaxed)
    }));
    let mut bob = Root::new(facade(&b, &pb, None));
    alice.pump(0).await;
    bob.pump(0).await;
    let to_bob = direct(b.peer());
    // Not taken at once, so it is accepted at a later turn.
    a.inject_send(interweave_transport_api::TransportError::Overloaded);
    alice.will(Intent::ShareCard(to_bob.clone()));
    alice.pump(1).await;
    assert_eq!(alice.model().card_shared_at(&to_bob), None);
    alice.updates.clear();
    // Accepted while the wall reads past what the store holds.
    clock.store(u64::MAX, Ordering::Relaxed);
    for at in 2..4 {
        alice.pump(at * 60_000).await;
    }
    let refused = alice
        .updates
        .iter()
        .filter(|u| matches!(u, Update::ShareNotRecorded(_)))
        .count();
    assert_eq!(refused, 1, "said once: {:?}", alice.updates);
    assert_eq!(alice.model().card_shared_at(&to_bob), None);
    clock.store(WALL, Ordering::Relaxed);
    alice.pump(5 * 60_000).await;
    assert_eq!(
        alice.model().card_shared_at(&to_bob),
        Some(WALL),
        "written at the next turn"
    );
}

/// Contact-cards section 5.5 through the loop: Share puts the card in
/// its conversation as one's own card row, the card as it went -- an edit
/// after the share does not rewrite the row -- with Retry and Cancel while
/// it is Not sent; after a restart the store lists the same row, read back
/// as it went. Mutations: the queued card not applied to the model; the
/// start not reading an own card back.
#[tokio::test]
async fn a_shared_card_is_its_own_card_row_as_it_went() {
    use interweave_human_ui_model::{Intent, SentCard};
    use interweave_transport_api::TransportError;
    let (a, b) = FakeNetwork::pair(node(), node());
    let pa = profile();
    let mut alice = Root::new(facade(&a, &pa, Some(key_of(&pa))));
    alice.pump(0).await;
    alice.will(Intent::SetOwnCard {
        name: "Ada".to_owned(),
        surname: Some("Lovelace".to_owned()),
        photo: PhotoEdit::Keep,
    });
    alice.pump(1).await;
    let to_bob = direct(b.peer());
    a.inject_send(TransportError::UnauthorizedPeer);
    alice.will(Intent::ShareCard(to_bob.clone()));
    alice.pump(2).await;
    alice.will(Intent::SetOwnCard {
        name: "Ada".to_owned(),
        surname: Some("King".to_owned()),
        photo: PhotoEdit::Keep,
    });
    alice.pump(3).await;
    let rows = alice.model().messages(&to_bob);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(
        rows[0].card,
        Some(SentCard {
            name: "Ada Lovelace".to_owned(),
            photo: None,
        }),
        "the card as it went"
    );
    let row = queued(&alice);
    assert_eq!(
        alice.model().actions(rows[0].key),
        vec![Intent::Retry(row), Intent::Cancel(row)]
    );

    // After a restart the store lists it, read back as it went.
    drop(alice);
    a.restart();
    a.inject_send(TransportError::UnauthorizedPeer);
    let mut alice = Root::new(facade(&a, &pa, Some(key_of(&pa))));
    alice.pump(4).await;
    let rows = alice.model().messages(&to_bob);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(
        rows[0].card,
        Some(SentCard {
            name: "Ada Lovelace".to_owned(),
            photo: None,
        }),
        "listed at start as it went"
    );
}

/// A pending row whose card the grammar refuses -- a name past its
/// bound -- is not read back as an own card row: it stays undecodable,
/// counted and never shown (#471 R2 F5). Mutation: the start reading a
/// card by a laxer parse than the grammar.
#[tokio::test]
async fn a_pending_card_the_grammar_refuses_stays_undecodable() {
    use interweave_human_store::{NewOutbound, OutboundDestination};
    use interweave_transport_api::DirectDestination;
    let (a, b) = FakeNetwork::pair(node(), node());
    let pa = profile();
    {
        let mut store = HumanStore::open_profile(
            &pa.paths,
            &FilesystemCustody,
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        )
        .expect("store");
        let card = format!(
            r#"{{"v":2,"kind":"contact_card","app_message_id":"{id}","card":{{"name":"{name}","identity_key":"{key}","signature":"{sig}"}}}}"#,
            id = "a".repeat(32),
            name = "A".repeat(65),
            key = base64::engine::general_purpose::STANDARD.encode([1u8; 32]),
            sig = base64::engine::general_purpose::STANDARD.encode([2u8; 64]),
        );
        store
            .commit_pending_outbound(&NewOutbound {
                app_message_id: AppMessageId::parse("a".repeat(32)).expect("id"),
                transport_message_id: interweave_transport_api::MessageId::parse_hex(
                    &"b".repeat(32),
                )
                .expect("id"),
                destination: OutboundDestination::Direct(DirectDestination::to_default(
                    b.peer().clone(),
                )),
                media_type: Some(
                    interweave_transport_api::MediaType::parse(
                        "application/vnd.interweave-human-chat+json;v=2",
                    )
                    .expect("media type"),
                ),
                payload: card.into_bytes(),
                created_at: 1,
            })
            .expect("committed");
    }
    let mut side = facade(&a, &pa, None);
    let start = side.start().expect("started");
    assert!(start.pending.is_empty(), "{:?}", start.pending);
    assert_eq!(start.undecodable_other, 1);
}

/// A cancelled card brought back by its Undo is pending again, and its
/// Accepted is a share like any other. Mutation: the restored row not
/// held as a card.
#[tokio::test]
async fn a_card_restored_by_undo_is_shared_when_it_is_accepted() {
    use interweave_transport_api::TransportError;
    let (a, b) = FakeNetwork::pair(node(), node());
    let (pa, pb) = (profile(), profile());
    let mut alice = Root::new(facade(&a, &pa, Some(key_of(&pa))));
    let mut bob = Root::new(facade(&b, &pb, None));
    alice.pump(0).await;
    bob.pump(0).await;
    let to_bob = direct(b.peer());
    a.inject_send(TransportError::UnauthorizedPeer);
    alice.will(Intent::ShareCard(to_bob.clone()));
    alice.pump(1).await;
    let row = queued(&alice);
    alice.run(Command::Cancel(row), 2).await;
    assert_eq!(alice.model().card_shared_at(&to_bob), None, "cancelled");
    alice.run(Command::Restore(row), 3).await;
    let restored = alice
        .updates
        .iter()
        .find_map(|u| match u {
            Update::Restored { row, .. } => Some(*row),
            _ => None,
        })
        .unwrap_or_else(|| panic!("restored: {:?}", alice.failed()));
    // Restored as it was, Not sent: the person's Retry sends it.
    alice.run(Command::Retry(restored), 4).await;
    for at in 4..7 {
        alice.pump(at * 60_000).await;
    }
    assert_eq!(alice.model().card_shared_at(&to_bob), Some(WALL));
}

/// ADR-0067 decision 5, through the facade's start: an identity whose key
/// file is gone starts "missing" and no key is made in its place, with an
/// own card row on its way (Sending, or Not sent with Retry) as with none.
/// What `a_missing_key_file_is_missing_and_none_is_made` (profile.rs) does
/// not reach is that start with pending rows in the store, so this stays
/// beside the README's citation of it. Mutation: `identity_key_under` making
/// a key (`identity_key::create`) where the file is missing.
#[tokio::test]
async fn a_key_file_gone_while_a_card_is_pending_is_missing() {
    use interweave_human_ui_model::{KeyProblem, OwnKey};
    use interweave_transport_api::TransportError;
    for (case, refused) in [
        ("Sending", None),
        ("Not sent", Some(TransportError::UnauthorizedPeer)),
    ] {
        let (a, b) = FakeNetwork::pair(node(), node());
        let pa = profile();
        let mut alice = Root::new(facade_with_source(&a, &pa, Box::new(FilesystemCustody)));
        alice.pump(0).await;
        // Sending: a peer with no address yet; Not sent: the node refuses.
        let to = match refused {
            None => direct(
                &ProfileIdentity::generate()
                    .transport_identity()
                    .expect("peer id"),
            ),
            Some(error) => {
                a.inject_send(error);
                direct(b.peer())
            }
        };
        alice.will(Intent::ShareCard(to));
        alice.pump(1).await;
        assert!(alice.failed().is_empty(), "{case}: {:?}", alice.failed());
        drop(alice);
        let file = identity_key::key_path(&pa.paths, &pa.key_id);
        std::fs::remove_file(&file).expect("lost");
        let mut alice = Root::new(facade_with_source(&a, &pa, Box::new(FilesystemCustody)));
        alice.pump(2).await;
        assert_eq!(
            own_key(&alice),
            OwnKey::Unusable(KeyProblem::Missing),
            "{case}"
        );
        assert!(!file.exists(), "{case}: no key made by itself");
    }
}

/// A cipher at the desktop's custody that cannot seal: no key can be
/// stored under it.
struct NoSeal;

impl identity_key::KeyCipher for NoSeal {
    fn custody(&self) -> identity_key::Custody {
        identity_key::Custody::FilesystemOnly
    }

    fn seal(
        &self,
        _: &str,
        _: &[u8],
        _: &[u8; 32],
    ) -> Result<Vec<u8>, identity_key::CipherFailure> {
        Err(identity_key::CipherFailure::Platform("no seal".to_owned()))
    }

    fn open(
        &self,
        alias: &str,
        aad: &[u8],
        sealed: &[u8],
    ) -> Result<zeroize::Zeroizing<[u8; 32]>, identity_key::CipherFailure> {
        FilesystemCustody.open(alias, aad, sealed)
    }

    fn retire(&self, _: &str) -> Result<(), identity_key::CipherFailure> {
        Ok(())
    }
}

// One route of a contact goes, with its key; the contact keeps the other,
// and its last route is refused, nothing written. No flow makes a second
// route yet (moving one between contacts is Stage 22's), so it is seeded
// into a plain store. Mutation: the store deleting a last route, or the
// facade not reading the contacts back.
#[tokio::test]
async fn a_route_is_deleted_and_its_contact_keeps_the_other() {
    let (a, b) = FakeNetwork::pair(node(), node());
    let pa = profile();
    let dir = common::private_tempdir();
    let path = dir.path().join("human.sqlite3");
    let mut alice = Root::new(facade(&a, &pa, Some(key_of(&pa))));
    let client = TransportClient::new(
        b.clone(),
        b.clone(),
        HumanStore::open(
            &path,
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        )
        .expect("store"),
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
    let mut bob = Root::new(FacadeSide::new(client, || WALL));
    alice.pump(0).await;
    bob.pump(0).await;
    bob.open(&direct(a.peer()), 0).await;
    shared(&mut alice, &mut bob, &b).await;
    let first = bob.model().proposals(&direct(a.peer()))[0].row;
    bob.will(Intent::AcceptCard(first));
    bob.pump(5).await;
    let contact_id = bob.model().contacts()[0].contact_id.clone();
    let other = ProfileIdentity::generate()
        .transport_identity()
        .expect("peer id");
    let conn = rusqlite::Connection::open(&path).expect("open");
    conn.execute(
        "INSERT INTO contact_routes
             (contact_id, local_endpoint_id, peer_id, endpoint_id, identity_key)
         VALUES (?1, ?5, ?2, ?3, ?4)",
        rusqlite::params![
            contact_id,
            other.as_str(),
            human().as_str(),
            [7_u8; 32].as_slice(),
            human().as_str()
        ],
    )
    .expect("seeded");
    drop(conn);

    let delete = |peer: &TransportIdentity| Command::DeleteRoute {
        contact_id: contact_id.clone(),
        peer: peer.clone(),
        endpoint: human(),
    };
    let updates = bob.facade.execute(delete(&other), 6).await;
    let listed = updates.iter().find_map(|u| match u {
        Update::ContactDirectory(Ok(contacts)) => {
            Some(contacts.iter().map(|c| c.view.clone()).collect::<Vec<_>>())
        }
        _ => None,
    });
    let listed = listed.expect("the contacts read back");
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].routes.len(), 1, "the other route stays");
    assert_eq!(&listed[0].routes[0].peer, a.peer());
    assert!(
        updates.contains(&Update::Done(delete(&other))),
        "{updates:?}"
    );

    let last = bob.facade.execute(delete(a.peer()), 7).await;
    assert_eq!(
        last,
        [Update::Failed {
            command: delete(a.peer()),
            why: Failure::Refused
        }],
        "the last route goes only with its contact"
    );
    let gone = bob.facade.execute(delete(&other), 8).await;
    assert_eq!(
        gone,
        [Update::Failed {
            command: delete(&other),
            why: Failure::NoSuchRow
        }]
    );
}

/// Contact-cards design 5.4.1 cases U and E, through the loop: a later
/// card with a new name proposes that name for the contact; once the
/// person names the contact themselves, the same card says that name stays
/// and proposes none.
#[tokio::test]
async fn a_later_card_names_the_values_it_changes_and_the_edit_it_keeps() {
    use interweave_human_ui_model::ValueChanges;
    let (a, b) = FakeNetwork::pair(node(), node());
    let (pa, pb) = (profile(), profile());
    let mut alice = Root::new(facade(&a, &pa, Some(key_of(&pa))));
    let mut bob = Root::new(facade(&b, &pb, None));
    alice.pump(0).await;
    bob.pump(0).await;
    bob.open(&direct(a.peer()), 0).await;
    shared(&mut alice, &mut bob, &b).await;
    let from_alice = direct(a.peer());
    let first = bob.model().proposals(&from_alice)[0].row;
    bob.will(Intent::AcceptCard(first));
    bob.pump(5).await;
    let contact_id = bob.model().contacts()[0].contact_id.clone();

    let share_again = |alice: &mut Root, name: &str| {
        alice.will(Intent::SetOwnCard {
            name: name.to_owned(),
            surname: None,
            photo: PhotoEdit::Keep,
        });
    };
    share_again(&mut alice, "Ada King");
    alice.pump(6).await;
    alice.will(
        alice
            .model()
            .share_card(&direct(b.peer()))
            .expect("offered"),
    );
    alice.pump(7).await;
    alice.pump(8).await;
    bob.pump(9).await;
    let proposal = bob.model().proposals(&from_alice)[0].clone();
    assert_eq!(
        proposal.values,
        ValueChanges {
            new_name: Some("Ada King".to_owned()),
            ..ValueChanges::default()
        },
        "case U: the new name named"
    );
    bob.will(Intent::DeclineCard(proposal.row));
    bob.pump(10).await;

    bob.will(Intent::RenameContact {
        contact_id,
        name: "Countess".to_owned(),
    });
    bob.pump(11).await;
    alice.will(
        alice
            .model()
            .share_card(&direct(b.peer()))
            .expect("offered"),
    );
    alice.pump(12).await;
    alice.pump(13).await;
    bob.pump(14).await;
    let proposal = bob
        .model()
        .proposals(&from_alice)
        .last()
        .expect("a proposal")
        .clone();
    assert_eq!(
        proposal.values,
        ValueChanges {
            kept_name: true,
            ..ValueChanges::default()
        },
        "case E: the person's name stays, no new name proposed"
    );
}

impl Root {
    /// The hold of the last contact change the facade side answered.
    fn last_hold(&self) -> u64 {
        self.updates
            .iter()
            .rev()
            .find_map(|u| match u {
                Update::ContactChanged { hold, .. } => Some(*hold),
                _ => None,
            })
            .expect("a contact change")
    }

    /// The snackbar's Undo, pressed.
    fn undo_snackbar(&mut self) {
        let id = self.model().snackbar().expect("a snackbar").id;
        self.model
            .surface_mut()
            .batches
            .push_back(vec![ViewEvent::Undo(id)]);
    }

    /// The snackbar closed by its timeout.
    fn close_snackbar(&mut self) {
        let id = self.model().snackbar().expect("a snackbar").id;
        self.model
            .surface_mut()
            .batches
            .push_back(vec![ViewEvent::SnackbarClosed(id)]);
    }
}

/// Contact-cards design section 6.3 through the loop: Delete contact
/// opens its snackbar and its Undo writes the contact back as it was; one
/// whose snackbar closed is let go, and an Undo then is refused; an Accept
/// that puts the deleted contact's route under a new contact withdraws
/// its Undo. Mutations: the facade not holding the delete; `ForgetContact`
/// keeping it; the Accept not withdrawing it.
#[tokio::test]
async fn a_deleted_contact_comes_back_by_its_undo_until_its_route_is_taken() {
    use interweave_human_ui_model::{Confirmation, ContactChange};
    let (a, b) = FakeNetwork::pair(node(), node());
    let (pa, pb) = (profile(), profile());
    let mut alice = Root::new(facade(&a, &pa, Some(key_of(&pa))));
    let mut bob = Root::new(facade(&b, &pb, None));
    alice.pump(0).await;
    bob.pump(0).await;
    bob.open(&direct(a.peer()), 0).await;
    shared(&mut alice, &mut bob, &b).await;
    let first = bob.model().proposals(&direct(a.peer()))[0].row;
    bob.will(Intent::AcceptCard(first));
    bob.pump(5).await;
    let before = bob.model().contacts()[0].clone();
    let delete = Intent::DeleteContact {
        contact_id: before.contact_id.clone(),
    };

    bob.will(delete.clone());
    bob.pump(6).await;
    assert!(bob.model().contacts().is_empty(), "deleted");
    let snack = bob.model().snackbar().expect("its snackbar");
    assert_eq!(snack.confirms, Confirmation::ContactDeleted);
    bob.undo_snackbar();
    bob.pump(7).await;
    assert!(bob.failed().is_empty(), "{:?}", bob.failed());
    assert_eq!(
        bob.model().contacts(),
        std::slice::from_ref(&before),
        "as it was"
    );

    // Deleted again and held, then a card on its route accepted: the
    // Undo is withdrawn, and refused if asked.
    bob.will(delete.clone());
    bob.pump(8).await;
    let held = bob.last_hold();
    // An Undo of `contact_id`'s delete under the last hold handed out.
    let undo = |bob: &Root, contact_id: &str| Command::UndoContact {
        contact_id: contact_id.to_owned(),
        change: ContactChange::Deleted,
        hold: bob.last_hold(),
    };
    let shown = shared_again(
        &mut alice,
        &mut bob,
        (&a, &b),
        ("Ada", None, PhotoEdit::Keep),
        10,
    )
    .await;
    bob.will(Intent::AcceptCard(shown.row));
    bob.pump(20).await;
    assert!(
        bob.updates.contains(&Update::ContactUndoWithdrawn(held)),
        "withdrawn"
    );
    let asked_for = undo(&bob, &before.contact_id);
    let asked = bob.facade.execute(asked_for.clone(), 21).await;
    assert!(
        asked.contains(&Update::Failed {
            command: asked_for,
            why: Failure::NoSuchRow,
        }),
        "{asked:?}"
    );

    // The new contact deleted, its snackbar closed: let go, and an Undo
    // asked then is refused.
    let now = bob.model().contacts()[0].contact_id.clone();
    bob.will(Intent::DeleteContact {
        contact_id: now.clone(),
    });
    bob.pump(22).await;
    bob.close_snackbar();
    bob.pump(23).await;
    let asked_for = undo(&bob, &now);
    let asked = bob.facade.execute(asked_for.clone(), 24).await;
    assert!(
        asked.contains(&Update::Failed {
            command: asked_for,
            why: Failure::NoSuchRow,
        }),
        "{asked:?}"
    );
}

/// Section 6.3: Remove photo opens its snackbar, and its Undo writes the
/// card's photo back with where it came from. Mutation: the removal not
/// held for its Undo.
#[tokio::test]
async fn a_removed_contact_photo_comes_back_by_its_undo() {
    use interweave_human_ui_model::Confirmation;
    let (a, b) = FakeNetwork::pair(node(), node());
    let (pa, pb) = (profile(), profile());
    let mut alice = Root::new(facade(&a, &pa, Some(key_of(&pa))));
    let mut bob = Root::new(facade(&b, &pb, None));
    alice.pump(0).await;
    bob.pump(0).await;
    bob.open(&direct(a.peer()), 0).await;
    let shown = shared_again(
        &mut alice,
        &mut bob,
        (&a, &b),
        ("Ada", None, PhotoEdit::Chosen(png(400, 300))),
        1,
    )
    .await;
    bob.will(Intent::AcceptCard(shown.row));
    bob.pump(5).await;
    let before = bob.model().contacts()[0].clone();
    let before_photo = bob.photo(&before.contact_id, 5).await;
    assert!(before_photo.is_some(), "the setup: a card's photo");

    bob.will(Intent::SetContactPhoto {
        contact_id: before.contact_id.clone(),
        photo: PhotoEdit::Remove,
    });
    bob.pump(6).await;
    assert!(bob.photo(&before.contact_id, 6).await.is_none(), "removed");
    assert_eq!(
        bob.model().snackbar().map(|s| s.confirms),
        Some(Confirmation::PhotoRemoved)
    );
    bob.undo_snackbar();
    bob.pump(7).await;
    assert!(bob.failed().is_empty(), "{:?}", bob.failed());
    assert_eq!(
        bob.model().contacts(),
        std::slice::from_ref(&before),
        "source and time back"
    );
    assert_eq!(
        bob.photo(&before.contact_id, 7).await,
        before_photo,
        "photo back"
    );
}

/// #433 F1 through the loop: Remove photo, then Delete contact on the
/// same contact; the first snackbar's release lets go of its own hold
/// only, so the delete's Undo writes the contact back. Mutation: the
/// facade side's release by the contact's id.
#[tokio::test]
async fn a_delete_after_a_photo_removal_on_one_contact_keeps_its_undo() {
    let (a, b) = FakeNetwork::pair(node(), node());
    let (pa, pb) = (profile(), profile());
    let mut alice = Root::new(facade(&a, &pa, Some(key_of(&pa))));
    let mut bob = Root::new(facade(&b, &pb, None));
    alice.pump(0).await;
    bob.pump(0).await;
    bob.open(&direct(a.peer()), 0).await;
    let shown = shared_again(
        &mut alice,
        &mut bob,
        (&a, &b),
        ("Ada", None, PhotoEdit::Chosen(png(400, 300))),
        1,
    )
    .await;
    bob.will(Intent::AcceptCard(shown.row));
    bob.pump(5).await;
    let contact_id = bob.model().contacts()[0].contact_id.clone();
    bob.will(Intent::SetContactPhoto {
        contact_id: contact_id.clone(),
        photo: PhotoEdit::Remove,
    });
    bob.pump(6).await;
    let without_photo = bob.model().contacts()[0].clone();
    bob.will(Intent::DeleteContact {
        contact_id: contact_id.clone(),
    });
    bob.pump(7).await;
    assert!(bob.model().contacts().is_empty(), "deleted");
    bob.undo_snackbar();
    bob.pump(8).await;
    assert!(bob.failed().is_empty(), "{:?}", bob.failed());
    assert_eq!(
        bob.model().contacts(),
        std::slice::from_ref(&without_photo),
        "back as the delete found it"
    );
}

/// #433 F6, contact-cards design 5.4.1 cases U and E for the photo: a
/// later card with a photo, the contact's photo not the person's, names
/// the new photo; once the person chose their own, the same card says
/// that photo stays and changes none. Mutations: `PhotoChange::New` or
/// `PhotoChange::Kept` never chosen.
#[tokio::test]
async fn a_later_cards_photo_is_named_as_new_or_as_the_persons_kept() {
    use interweave_human_ui_model::{PhotoChange, ValueChanges};
    let (a, b) = FakeNetwork::pair(node(), node());
    let (pa, pb) = (profile(), profile());
    let mut alice = Root::new(facade(&a, &pa, Some(key_of(&pa))));
    let mut bob = Root::new(facade(&b, &pb, None));
    alice.pump(0).await;
    bob.pump(0).await;
    bob.open(&direct(a.peer()), 0).await;
    let first = shared_again(
        &mut alice,
        &mut bob,
        (&a, &b),
        ("Ada", None, PhotoEdit::Keep),
        1,
    )
    .await;
    bob.will(Intent::AcceptCard(first.row));
    bob.pump(5).await;
    let contact_id = bob.model().contacts()[0].contact_id.clone();

    let with_photo = shared_again(
        &mut alice,
        &mut bob,
        (&a, &b),
        ("Ada", None, PhotoEdit::Chosen(png(400, 300))),
        10,
    )
    .await;
    assert_eq!(
        with_photo.values,
        ValueChanges {
            photo: PhotoChange::New,
            ..ValueChanges::default()
        },
        "case U: the card's photo would replace the contact's"
    );
    bob.will(Intent::DeclineCard(with_photo.row));
    bob.pump(15).await;

    bob.will(Intent::SetContactPhoto {
        contact_id,
        photo: PhotoEdit::Chosen(png(64, 64)),
    });
    bob.pump(16).await;
    assert!(bob.failed().is_empty(), "{:?}", bob.failed());
    alice.will(Intent::ShareCard(direct(b.peer())));
    alice.pump(20).await;
    alice.pump(21).await;
    bob.pump(22).await;
    let again = bob.model().proposals(&direct(a.peer()));
    assert_eq!(
        again.last().expect("a proposal").values,
        ValueChanges {
            photo: PhotoChange::Kept,
            ..ValueChanges::default()
        },
        "case E: the person's photo stays"
    );
}

/// The confirmation row an Accept left at `row`.
fn answer_of(
    root: &Root,
    key: &ConversationKey,
    row: interweave_human_store::RowId,
) -> interweave_human_ui_model::CardAnswer {
    root.model()
        .card_answers(key)
        .into_iter()
        .find(|a| a.row == row)
        .expect("answered")
}

/// Contact-cards design 5.4.1 and item 7: a later card with no photo, on a
/// route whose contact's photo came from a card, is case U naming the
/// removal; Accept leaves no photo and its Undo gives it back; against a
/// photo the person chose, the same card changes nothing (case S).
/// Mutations: `PhotoChange::Removed` never chosen; `photo_changes` ignoring
/// the person's photo.
#[tokio::test]
async fn a_later_card_with_no_photo_removes_a_cards_photo_until_undone() {
    use interweave_human_ui_model::{PhotoChange, ValueChanges};
    let (a, b) = FakeNetwork::pair(node(), node());
    let (pa, pb) = (profile(), profile());
    let mut alice = Root::new(facade(&a, &pa, Some(key_of(&pa))));
    let mut bob = Root::new(facade(&b, &pb, None));
    alice.pump(0).await;
    bob.pump(0).await;
    bob.open(&direct(a.peer()), 0).await;
    let from_alice = direct(a.peer());
    let first = shared_again(
        &mut alice,
        &mut bob,
        (&a, &b),
        ("Ada", None, PhotoEdit::Chosen(png(64, 64))),
        1,
    )
    .await;
    bob.will(Intent::AcceptCard(first.row));
    bob.pump(5).await;
    assert_eq!(bob.model().contacts()[0].photo_from_card, Some(true));

    let without = shared_again(
        &mut alice,
        &mut bob,
        (&a, &b),
        ("Ada", None, PhotoEdit::Remove),
        10,
    )
    .await;
    assert_eq!(without.accept, AcceptLine::Updates("Ada".to_owned()));
    assert_eq!(
        without.values,
        ValueChanges {
            photo: PhotoChange::Removed,
            ..ValueChanges::default()
        },
        "case U: the contact's photo would go"
    );
    bob.will(Intent::AcceptCard(without.row));
    bob.pump(15).await;
    assert!(bob.failed().is_empty(), "{:?}", bob.failed());
    let id = bob.model().contacts()[0].contact_id.clone();
    assert!(bob.photo(&id, 15).await.is_none(), "removed");
    let answer = answer_of(&bob, &from_alice, without.row);
    assert!(answer.photo_removed && !answer.photo_dropped, "{answer:?}");
    let snack = bob.model().snackbar().expect("Contact updated");
    bob.view(ViewEvent::Undo(snack.id));
    bob.pump(16).await;
    assert!(bob.failed().is_empty(), "{:?}", bob.failed());
    let contact = bob.model().contacts()[0].clone();
    assert!(
        bob.photo(&contact.contact_id, 16).await.is_some(),
        "Undo gives the photo back"
    );
    assert_eq!(contact.photo_from_card, Some(true));

    bob.will(Intent::DeclineCard(without.row));
    bob.pump(17).await;
    bob.will(Intent::SetContactPhoto {
        contact_id: contact.contact_id,
        photo: PhotoEdit::Chosen(png(64, 64)),
    });
    bob.pump(18).await;
    assert!(bob.failed().is_empty(), "{:?}", bob.failed());
    alice.will(Intent::ShareCard(direct(b.peer())));
    alice.pump(20).await;
    alice.pump(21).await;
    bob.pump(22).await;
    let again = bob.model().proposals(&from_alice);
    let again = again.last().expect("a proposal");
    assert_eq!(
        again.accept,
        AcceptLine::Matches("Ada".to_owned()),
        "case S: the person's photo stays and nothing changes"
    );
    assert_eq!(
        again.values,
        ValueChanges {
            photo: PhotoChange::Kept,
            ..ValueChanges::default()
        },
        "and the proposal says that photo stays (#443)"
    );
}

/// Contact-cards design 5.4.2 and item 7: a later card whose photo does
/// not decode within its bound is a new photo before Accept, since what
/// decodes is decided at Accept; the confirmation then says the contact's
/// previous photo went too when it was not a local choice, and only that the
/// card's was not used when there was none. Mutations: `photo_changes` judged
/// on the decoded photo (no prior photo: case S, no Accept); the store's
/// `PhotoAccepted::Removed` never chosen.
#[tokio::test]
async fn a_later_cards_unusable_photo_is_named_and_its_answer_says_what_went() {
    use interweave_human_ui_model::{PhotoChange, ValueChanges};
    for prior in [true, false] {
        let (a, b) = FakeNetwork::pair(node(), node());
        let (pa, pb) = (profile(), profile());
        let mut alice = Root::new(facade(&a, &pa, Some(key_of(&pa))));
        let mut bob = Root::new(facade(&b, &pb, None));
        alice.pump(0).await;
        bob.pump(0).await;
        bob.open(&direct(a.peer()), 0).await;
        let from_alice = direct(a.peer());
        let photo = if prior {
            PhotoEdit::Chosen(png(64, 64))
        } else {
            PhotoEdit::Keep
        };
        let first = shared_again(&mut alice, &mut bob, (&a, &b), ("Ada", None, photo), 1).await;
        bob.will(Intent::AcceptCard(first.row));
        bob.pump(5).await;
        let id = bob.model().contacts()[0].contact_id.clone();
        assert_eq!(bob.photo(&id, 5).await.is_some(), prior);

        drop(alice);
        own_photo(&pa, 257, 8);
        let mut alice = Root::new(facade(&a, &pa, Some(key_of(&pa))));
        alice.pump(10).await;
        alice.will(Intent::ShareCard(direct(b.peer())));
        alice.pump(11).await;
        alice.pump(12).await;
        bob.pump(13).await;
        let later = bob.model().proposals(&from_alice)[0].clone();
        assert_eq!(
            later.values,
            ValueChanges {
                photo: PhotoChange::New,
                ..ValueChanges::default()
            },
            "prior photo {prior}: the card carries one"
        );
        bob.will(Intent::AcceptCard(later.row));
        bob.pump(14).await;
        assert!(bob.failed().is_empty(), "{:?}", bob.failed());
        assert!(bob.photo(&id, 14).await.is_none(), "prior {prior}");
        let answer = answer_of(&bob, &from_alice, later.row);
        assert!(answer.photo_dropped, "prior {prior}");
        assert_eq!(answer.photo_removed, prior, "{answer:?}");
    }
}

/// Item 7, case E: a contact the person named, whose photo came from a
/// card, meets a later card with another name and no photo: the edit
/// stays and the photo goes, each said before Accept. The same contact,
/// as it was, meets one with another name and an unusable photo: the
/// edit stays, the photo is named new, and the answer says the previous
/// photo went. Mutation: `PhotoChange::Removed` never chosen.
#[tokio::test]
async fn a_later_card_keeps_the_persons_name_and_names_the_photo_it_removes() {
    use interweave_human_ui_model::{PhotoChange, ValueChanges};
    let (a, b) = FakeNetwork::pair(node(), node());
    let (pa, pb) = (profile(), profile());
    let mut alice = Root::new(facade(&a, &pa, Some(key_of(&pa))));
    let mut bob = Root::new(facade(&b, &pb, None));
    alice.pump(0).await;
    bob.pump(0).await;
    bob.open(&direct(a.peer()), 0).await;
    let from_alice = direct(a.peer());
    let first = shared_again(
        &mut alice,
        &mut bob,
        (&a, &b),
        ("Ada", None, PhotoEdit::Chosen(png(64, 64))),
        1,
    )
    .await;
    bob.will(Intent::AcceptCard(first.row));
    bob.pump(5).await;
    let contact_id = bob.model().contacts()[0].contact_id.clone();
    bob.will(Intent::RenameContact {
        contact_id,
        name: "Countess".to_owned(),
    });
    bob.pump(6).await;

    let without = shared_again(
        &mut alice,
        &mut bob,
        (&a, &b),
        ("Ada King", None, PhotoEdit::Remove),
        10,
    )
    .await;
    assert_eq!(
        without.values,
        ValueChanges {
            kept_name: true,
            photo: PhotoChange::Removed,
            ..ValueChanges::default()
        },
        "case E: the name stays, the photo goes"
    );
    bob.will(Intent::AcceptCard(without.row));
    bob.pump(15).await;
    assert!(bob.failed().is_empty(), "{:?}", bob.failed());
    let contact = bob.model().contacts()[0].clone();
    assert_eq!(contact.name, "Countess");
    assert!(
        bob.photo(&contact.contact_id, 15).await.is_none(),
        "the photo is gone"
    );
    let snack = bob.model().snackbar().expect("Contact updated");
    bob.view(ViewEvent::Undo(snack.id));
    bob.pump(16).await;
    bob.will(Intent::DeclineCard(without.row));
    bob.pump(17).await;
    let id = bob.model().contacts()[0].contact_id.clone();
    assert!(bob.photo(&id, 17).await.is_some(), "as it was");

    drop(alice);
    own_card_raw(&pa, "Ada King", 257, 8);
    let mut alice = Root::new(facade(&a, &pa, Some(key_of(&pa))));
    alice.pump(20).await;
    alice.will(Intent::ShareCard(direct(b.peer())));
    alice.pump(21).await;
    alice.pump(22).await;
    bob.pump(23).await;
    let unusable = bob.model().proposals(&from_alice);
    let unusable = unusable.last().expect("a proposal").clone();
    assert_eq!(
        unusable.values,
        ValueChanges {
            kept_name: true,
            photo: PhotoChange::New,
            ..ValueChanges::default()
        },
    );
    bob.will(Intent::AcceptCard(unusable.row));
    bob.pump(24).await;
    assert!(bob.failed().is_empty(), "{:?}", bob.failed());
    let answer = answer_of(&bob, &from_alice, unusable.row);
    assert!(answer.photo_dropped && answer.photo_removed, "{answer:?}");
    assert_eq!(bob.model().contacts()[0].name, "Countess");
}

/// Turns until the own card's chosen photo is no longer being prepared:
/// its thread answers in its own time.
async fn prepared(root: &mut Root, from: u64) {
    use interweave_human_ui_model::OwnPhotoStep;
    for t in from..from + 500 {
        root.pump(t).await;
        if !matches!(root.model().own_photo(), Some(OwnPhotoStep::Preparing)) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("the photo was never prepared");
}

fn set_own(photo: PhotoEdit) -> Intent {
    Intent::SetOwnCard {
        name: "Ada".to_owned(),
        surname: None,
        photo,
    }
}

/// Contact-cards design 5.2, "The photo": a chosen image is prepared off
/// the facade's task, and the editor previews exactly what a share sends,
/// 256 x 256; Save takes it; an image that cannot be prepared leaves the
/// card's photo as it was. Mutations: Save writing the card without the
/// prepared bytes; an unusable choice clearing the card's photo.
#[tokio::test]
async fn a_chosen_photo_is_previewed_as_prepared_and_saved_by_save() {
    use interweave_human_ui_model::OwnPhotoStep;
    let (a, _b) = FakeNetwork::pair(node(), node());
    let pa = profile();
    let mut alice = Root::new(facade(&a, &pa, Some(key_of(&pa))));
    alice.pump(0).await;
    alice.will(set_own(PhotoEdit::Keep));
    alice.pump(1).await;
    assert!(alice.model().identity().is_some_and(|i| i.photo.is_none()));

    alice.will(Intent::ChooseOwnPhoto(png(400, 300)));
    prepared(&mut alice, 2).await;
    let Some(OwnPhotoStep::Prepared(preview)) = alice.model().own_photo().cloned() else {
        panic!("prepared: {:?}", alice.model().own_photo());
    };
    assert_eq!(
        (preview.width, preview.height),
        (256, 256),
        "the largest centred square"
    );
    assert!(
        alice.model().identity().is_some_and(|i| i.photo.is_none()),
        "nothing saved before Save"
    );
    alice.will(set_own(alice.model().own_photo_edit()));
    alice.pump(600).await;
    assert!(alice.failed().is_empty(), "{:?}", alice.failed());
    let saved = alice.model().identity().and_then(|i| i.photo.clone());
    assert_eq!(saved, Some(preview), "what was previewed is what was saved");
    assert_eq!(
        alice.model().own_photo(),
        None,
        "the editor's choice is done"
    );

    alice.will(Intent::ChooseOwnPhoto(b"not an image".to_vec()));
    prepared(&mut alice, 601).await;
    assert_eq!(alice.model().own_photo(), Some(&OwnPhotoStep::Unusable));
    alice.will(set_own(alice.model().own_photo_edit()));
    alice.pump(1200).await;
    assert!(
        alice.model().identity().is_some_and(|i| i.photo.is_some()),
        "the card's photo as it was"
    );
}

/// Design 5.2: "Save waits for it". A Save that reaches the facade while
/// the chosen photo is still being prepared is carried out once it is,
/// with that photo; one whose photo cannot be prepared writes nothing,
/// the name included ("A photo that cannot be used, found while Save
/// waits for it"; `a_photo_unusable_while_save_waits_writes_nothing_then_save_keeps_the_old`).
/// Mutation: the held Save dropped, or carried out before the photo is
/// ready.
#[tokio::test]
async fn a_save_while_the_photo_is_prepared_waits_for_it() {
    let (a, _b) = FakeNetwork::pair(node(), node());
    let pa = profile();
    let mut alice = Root::new(facade(&a, &pa, Some(key_of(&pa))));
    alice.pump(0).await;
    alice.will_all(vec![
        Intent::ChooseOwnPhoto(png(64, 64)),
        set_own(PhotoEdit::Prepared),
    ]);
    alice.pump(1).await;
    for t in 2..500 {
        if alice.model().identity().is_some_and(|i| i.photo.is_some()) {
            break;
        }
        alice.pump(t).await;
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(alice.failed().is_empty(), "{:?}", alice.failed());
    let photo = alice.model().identity().and_then(|i| i.photo.clone());
    assert_eq!(
        photo.map(|p| (p.width, p.height)),
        Some((64, 64)),
        "saved with the photo, never enlarged"
    );
}

/// A Save of the own card whose photo is held by the hook at `hold`
/// (`FacadeSide::hold_own_photos_while`), the file made empty: held.
fn hold_photos(root: &mut Root, hold: &std::path::Path) {
    std::fs::write(hold, "").expect("held");
    root.facade.hold_own_photos_while(Some(hold.to_owned()));
}

/// The own card's Saves told ended in `updates`: written (`Done`) or not
/// (`Failed`, with why).
fn save_endings(updates: &[Update]) -> Vec<Result<String, Failure>> {
    updates
        .iter()
        .filter_map(|u| match u {
            Update::Done(Command::SetOwnCard { name, .. }) => Some(Ok(name.clone())),
            Update::Failed {
                command: Command::SetOwnCard { .. },
                why,
            } => Some(Err(*why)),
            _ => None,
        })
        .collect()
}

/// The own card as the store holds it: its name and its photo's size.
fn own_card_read_back(profile: &Profile) -> (String, Option<(u32, u32)>) {
    let store = HumanStore::open_profile(
        &profile.paths,
        &FilesystemCustody,
        &profile.key_id,
        StoreOptions::default(),
    )
    .expect("store");
    let card = store
        .own_card(&profile.key_id)
        .expect("read")
        .expect("own card");
    let size = card.photo.as_deref().map(|bytes| {
        let image = image::load_from_memory(bytes).expect("a photo");
        (image.width(), image.height())
    });
    (card.name, size)
}

/// Contact-cards design 5.2, "While Save runs": a Save is told `Done`
/// only once its write landed, after the card it wrote, and exactly once;
/// never at the press. A Save whose photo is held ends nothing while it
/// waits, and once the photo is ready it is written and told `Done` once.
/// Mutations: `Done` pushed at the press (as before this rule) -- the
/// held Save is told done before its write; `Done` pushed both at the
/// press and at the write -- twice.
#[tokio::test]
async fn a_saves_done_comes_once_and_only_once_it_is_written() {
    let (a, _b) = FakeNetwork::pair(node(), node());
    let pa = profile();
    let mut alice = Root::new(facade(&a, &pa, Some(key_of(&pa))));
    alice.pump(0).await;
    let written = alice.facade.execute(save_named("Ada"), 1).await;
    assert_eq!(save_endings(&written), vec![Ok("Ada".to_owned())], "once");
    let card = written
        .iter()
        .position(|u| matches!(u, Update::IdentityShown(_)))
        .expect("the card it wrote");
    let done = written
        .iter()
        .position(|u| matches!(u, Update::Done(_)))
        .expect("done");
    assert!(card < done, "told after what it wrote: {written:?}");

    let dir = common::private_tempdir();
    let hold = dir.path().join("hold");
    hold_photos(&mut alice, &hold);
    let mut told = alice
        .facade
        .execute(
            Command::PrepareOwnPhoto {
                chosen: png(64, 64),
                seq: 1,
                basis: interweave_human_ui_model::PhotoBasis::Card,
            },
            2,
        )
        .await;
    let pressed = alice
        .facade
        .execute(
            Command::SetOwnCard {
                name: "Bea".to_owned(),
                surname: None,
                photo: PhotoEdit::Prepared,
            },
            3,
        )
        .await;
    assert_eq!(save_endings(&pressed), vec![], "nothing at the press");
    for _ in 0..20 {
        told.extend(alice.facade.turn(4).await);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(save_endings(&told), vec![], "nothing while the photo waits");
    assert_eq!(own_card_read_back(&pa), ("Ada".to_owned(), None));
    std::fs::write(&hold, "usable").expect("released");
    for _ in 0..400 {
        told.extend(alice.facade.turn(5).await);
        if !save_endings(&told).is_empty() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    for _ in 0..5 {
        told.extend(alice.facade.turn(6).await);
    }
    assert_eq!(save_endings(&told), vec![Ok("Bea".to_owned())], "once");
    assert_eq!(
        own_card_read_back(&pa),
        ("Bea".to_owned(), Some((64, 64))),
        "written with its photo"
    );
}

/// Design 5.2, "A Save that wrote nothing", the store refusing: the Save
/// ends `Failed` with nothing written, the card read back as it was; the
/// editor stays as before Save, its photo kept, and the line above Save
/// is `CardNotSaved`; nothing says saved. Mutations: the editor's photo
/// forgotten at the press (as before this rule); the refusal told `Done`.
#[tokio::test]
async fn a_save_the_store_refuses_writes_nothing_and_the_editor_keeps_its_photo() {
    use interweave_human_ui_model::{NotSavedLine, NotSavedText, OwnPhotoStep, OwnSaveState};
    let (a, _b) = FakeNetwork::pair(node(), node());
    let pa = profile();
    let store = HumanStore::open_profile(
        &pa.paths,
        &FilesystemCustody,
        &pa.key_id,
        StoreOptions::default(),
    )
    .expect("store");
    let mut hook = store.handle_speaking_as(pa.key_id.clone());
    let client = TransportClient::new(
        a.clone(),
        a.clone(),
        store,
        ClientConfig {
            client_kind: "human-client".to_owned(),
            endpoints: vec![pa.key_id.clone()],
            channels: vec![],
            max_payload_bytes: 49_152,
        },
        Box::new(|| WALL),
        0,
    )
    .expect("facade");
    let mut side = FacadeSide::new(client, || WALL);
    side.set_identity_key(key_of(&pa));
    let mut alice = Root::new(side);
    alice.pump(0).await;
    alice.will(set_own(PhotoEdit::Keep));
    alice.pump(1).await;
    alice.will(Intent::ChooseOwnPhoto(png(64, 64)));
    prepared(&mut alice, 2).await;
    let Some(OwnPhotoStep::Prepared(preview)) = alice.model().own_photo().cloned() else {
        panic!("prepared: {:?}", alice.model().own_photo());
    };

    hook.refuse_writes().expect("the hook runs");
    let before = alice.updates.len();
    alice.will(Intent::SetOwnCard {
        name: "Bea".to_owned(),
        surname: None,
        photo: alice.model().own_photo_edit(),
    });
    alice.pump(600).await;
    let endings = save_endings(&alice.updates[before..]);
    assert!(
        matches!(endings.as_slice(), [Err(_)]),
        "one ending, not written: {endings:?}"
    );
    assert_eq!(
        alice.model().own_save(),
        OwnSaveState::NotSaved(NotSavedLine {
            text: NotSavedText::NotSaved,
            from_photo: false,
        })
    );
    assert_eq!(
        alice.model().own_photo(),
        Some(&OwnPhotoStep::Prepared(preview)),
        "the editor keeps its photo"
    );
    assert_eq!(alice.model().identity().expect("shown").name, "Ada");
    drop(alice);
    drop(hook);
    assert_eq!(own_card_read_back(&pa), ("Ada".to_owned(), None));
}

/// Design 5.2, the queue's bound and the editor's photo: a Save dropped
/// before its write gives the editor back the photo it took, so the next
/// Save writes it. Mutation: the photo not given back -- the second Save
/// keeps the card's none.
#[tokio::test]
async fn a_save_that_wrote_nothing_gives_the_editor_its_photo_back() {
    let (a, _b) = FakeNetwork::pair(node(), node());
    let pa = profile();
    let mut alice = Root::new(facade(&a, &pa, Some(key_of(&pa))));
    alice.pump(0).await;
    alice.run(save_named("Ada"), 1).await;
    alice
        .run(
            Command::PrepareOwnPhoto {
                chosen: png(64, 64),
                seq: 1,
                basis: interweave_human_ui_model::PhotoBasis::Card,
            },
            2,
        )
        .await;
    let mut seen = false;
    for _ in 0..400 {
        let updates = alice.facade.turn(3).await;
        if updates
            .iter()
            .any(|u| matches!(u, Update::OwnPhotoPrepared { seq: 1, .. }))
        {
            seen = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(seen, "prepared");
    let save = || Command::SetOwnCard {
        name: "Bea".to_owned(),
        surname: None,
        photo: PhotoEdit::Prepared,
    };
    let dropped = alice
        .facade
        .execute_asked(save(), 100, 100 + CHANGE_QUEUE_WAIT_MS)
        .await;
    assert_eq!(save_endings(&dropped), vec![Err(Failure::NotStarted)]);
    let written = alice.facade.execute(save(), 10_000).await;
    assert_eq!(save_endings(&written), vec![Ok("Bea".to_owned())]);
    assert_eq!(
        own_card_read_back(&pa),
        ("Bea".to_owned(), Some((64, 64))),
        "the photo the dropped Save gave back"
    );
}

/// Acceptance 28 (d): a picture that cannot be prepared, found while Save
/// waits for it, writes nothing -- the card read back is the old name with
/// its old photo -- and ends `PhotoUnusable`; the editor shows the photo
/// step's unusable choice, `CardNotSavedPhoto` above Save, announced in
/// `PhotoUnusable`'s place. While the Save runs, a second Save and a new
/// choice ask nothing. Save then writes the new name with the old photo,
/// what the editor showed before that picture. Mutations: the facade's
/// `prepared.or(current.photo)` fallback restored (the Save writes the name
/// with the old photo); the model admitting a second Save (it writes
/// "Cy"); the model admitting a choice while saving.
#[tokio::test]
async fn a_photo_unusable_while_save_waits_writes_nothing_then_save_keeps_the_old() {
    use interweave_human_ui_model::{NotSavedLine, NotSavedText, OwnPhotoStep, OwnSaveState};
    let (a, _b) = FakeNetwork::pair(node(), node());
    let pa = profile();
    let mut alice = Root::new(facade(&a, &pa, Some(key_of(&pa))));
    alice.pump(0).await;
    alice.will(Intent::ChooseOwnPhoto(png(64, 64)));
    prepared(&mut alice, 1).await;
    alice.will(set_own(alice.model().own_photo_edit()));
    alice.pump(600).await;
    assert_eq!(own_card_read_back(&pa), ("Ada".to_owned(), Some((64, 64))));

    let dir = common::private_tempdir();
    let hold = dir.path().join("hold");
    hold_photos(&mut alice, &hold);
    let before = alice.updates.len();
    alice.will_all(vec![
        Intent::ChooseOwnPhoto(b"not an image".to_vec()),
        Intent::SetOwnCard {
            name: "Bea".to_owned(),
            surname: None,
            photo: PhotoEdit::Prepared,
        },
    ]);
    alice.pump(601).await;
    assert_eq!(alice.model().own_save(), OwnSaveState::Saving);
    alice.will_all(vec![
        Intent::SetOwnCard {
            name: "Cy".to_owned(),
            surname: None,
            photo: PhotoEdit::Prepared,
        },
        Intent::ChooseOwnPhoto(png(80, 80)),
    ]);
    alice.pump(602).await;
    std::fs::write(&hold, "unusable").expect("released");
    for t in 603..1000 {
        alice.pump(t).await;
        if !save_endings(&alice.updates[before..]).is_empty() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    for t in 1000..1010 {
        alice.pump(t).await;
    }
    let since = &alice.updates[before..];
    assert_eq!(save_endings(since), vec![Err(Failure::PhotoUnusable)]);
    assert!(
        !since.iter().any(|u| matches!(
            u,
            // The unusable picture is choice 2; a choice while saving
            // would be the next.
            Update::Done(Command::PrepareOwnPhoto { seq: 3.., .. })
        )),
        "no choice while saving: {since:?}"
    );
    assert_eq!(
        own_card_read_back(&pa),
        ("Ada".to_owned(), Some((64, 64))),
        "nothing written, the name included"
    );
    assert_eq!(
        alice.model().own_save(),
        OwnSaveState::NotSaved(NotSavedLine {
            text: NotSavedText::Photo,
            from_photo: true,
        })
    );
    assert_eq!(alice.model().own_photo(), Some(&OwnPhotoStep::Unusable));
    assert_eq!(
        alice.model().own_said().map(|s| s.text),
        Some(UiText::CardNotSavedPhoto)
    );

    alice.facade.hold_own_photos_while(None);
    alice.will(Intent::SetOwnCard {
        name: "Bea".to_owned(),
        surname: None,
        photo: alice.model().own_photo_edit(),
    });
    alice.pump(1100).await;
    assert_eq!(
        own_card_read_back(&pa),
        ("Bea".to_owned(), Some((64, 64))),
        "saved without the new photo"
    );
    assert_eq!(alice.model().own_save(), OwnSaveState::Saved);
}

/// Acceptance 28 (d2), design 5.2 "A photo not ready within 30 seconds":
/// a Save whose photo is held ends `PhotoNotReady` at
/// `OWN_PHOTO_WAIT_MS` after its press and not a millisecond before,
/// nothing written; the preparation goes on and its preview still comes
/// to the editor; the timed-out Save is never written, and the next Save
/// writes the new photo. Mutations: `>=` made `>` (nothing ends at the
/// bound); the bound counted from the photo instead of the press (never
/// ends); the preparation not given back (no preview, the next Save keeps
/// the card's none); the timed-out Save left queued (written once the
/// photo comes).
#[tokio::test]
async fn a_save_whose_photo_is_not_ready_in_30_s_ends_and_is_never_written() {
    use interweave_human_app_core::OWN_PHOTO_WAIT_MS;
    let (a, _b) = FakeNetwork::pair(node(), node());
    let pa = profile();
    let mut alice = Root::new(facade(&a, &pa, Some(key_of(&pa))));
    alice.pump(0).await;
    alice.run(save_named("Ada"), 1).await;
    let dir = common::private_tempdir();
    let hold = dir.path().join("hold");
    hold_photos(&mut alice, &hold);
    let _ = alice
        .facade
        .execute(
            Command::PrepareOwnPhoto {
                chosen: png(64, 64),
                seq: 1,
                basis: interweave_human_ui_model::PhotoBasis::Card,
            },
            2,
        )
        .await;
    let mut told = alice
        .facade
        .execute_asked(
            Command::SetOwnCard {
                name: "Bea".to_owned(),
                surname: None,
                photo: PhotoEdit::Prepared,
            },
            2,
            2,
        )
        .await;
    told.extend(alice.facade.turn(2 + OWN_PHOTO_WAIT_MS - 1).await);
    assert_eq!(save_endings(&told), vec![], "not before the bound");
    told.extend(alice.facade.turn(2 + OWN_PHOTO_WAIT_MS).await);
    assert_eq!(
        save_endings(&told),
        vec![Err(Failure::PhotoNotReady)],
        "at the bound"
    );

    std::fs::write(&hold, "usable").expect("released");
    let mut preview = None;
    for _ in 0..400 {
        let updates = alice.facade.turn(40_000).await;
        told.extend(updates.iter().cloned());
        preview = updates.into_iter().find_map(|u| match u {
            Update::OwnPhotoPrepared { seq: 1, photo } => Some(photo),
            _ => None,
        });
        if preview.is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(
        preview.is_some_and(|p| p.is_some()),
        "the preparation went on to its preview"
    );
    for _ in 0..5 {
        told.extend(alice.facade.turn(40_001).await);
    }
    assert_eq!(
        save_endings(&told),
        vec![Err(Failure::PhotoNotReady)],
        "the timed-out Save never written"
    );
    assert_eq!(own_card_read_back(&pa), ("Ada".to_owned(), None));

    let written = alice
        .facade
        .execute(
            Command::SetOwnCard {
                name: "Bea".to_owned(),
                surname: None,
                photo: PhotoEdit::Prepared,
            },
            50_000,
        )
        .await;
    assert_eq!(save_endings(&written), vec![Ok("Bea".to_owned())]);
    assert_eq!(own_card_read_back(&pa), ("Bea".to_owned(), Some((64, 64))));
}

/// Design 5.2: once a Save waiting for its photo ends at the 30 s bound,
/// the Saves behind it are judged in turn -- one pressed then, whose 5 s
/// queue bound has long passed, ends `NotStarted` in the same turn, so
/// none waits on an ending that has come. Mutation: the loop stopping
/// after the timed-out Save -- the one behind is told nothing.
#[tokio::test]
async fn the_saves_behind_one_past_its_photo_bound_are_judged_in_turn() {
    use interweave_human_app_core::OWN_PHOTO_WAIT_MS;
    let (a, _b) = FakeNetwork::pair(node(), node());
    let pa = profile();
    let mut alice = Root::new(facade(&a, &pa, Some(key_of(&pa))));
    alice.pump(0).await;
    alice.run(save_named("Ada"), 1).await;
    let dir = common::private_tempdir();
    let hold = dir.path().join("hold");
    hold_photos(&mut alice, &hold);
    let mut told = alice
        .facade
        .execute(
            Command::PrepareOwnPhoto {
                chosen: png(64, 64),
                seq: 1,
                basis: interweave_human_ui_model::PhotoBasis::Card,
            },
            2,
        )
        .await;
    told.extend(
        alice
            .facade
            .execute(
                Command::SetOwnCard {
                    name: "Bea".to_owned(),
                    surname: None,
                    photo: PhotoEdit::Prepared,
                },
                2,
            )
            .await,
    );
    told.extend(alice.facade.execute(save_named("Cy"), 3).await);
    assert_eq!(save_endings(&told), vec![], "both wait");
    told.extend(alice.facade.turn(2 + OWN_PHOTO_WAIT_MS).await);
    assert_eq!(
        save_endings(&told),
        vec![Err(Failure::PhotoNotReady), Err(Failure::NotStarted)]
    );
    std::fs::write(&hold, "usable").expect("released");
    assert_eq!(own_card_read_back(&pa), ("Ada".to_owned(), None));
}

/// Acceptance 28 (d3) at the facade side: a Save whose write is held from
/// starting (`FacadeSide::hold_own_saves_while`) ends `NotStarted` at
/// `CHANGE_QUEUE_WAIT_MS` after its photo was ready and not before, and is
/// never written once the hold goes. Mutations: the hold judged before the
/// bound (it never ends); `>=` made `>`.
#[tokio::test]
async fn a_held_save_is_dropped_at_its_bound_and_never_written() {
    let (a, _b) = FakeNetwork::pair(node(), node());
    let pa = profile();
    let mut alice = Root::new(facade(&a, &pa, Some(key_of(&pa))));
    alice.pump(0).await;
    alice.run(save_named("Ada"), 1).await;
    let dir = common::private_tempdir();
    let hold = dir.path().join("hold");
    std::fs::write(&hold, "").expect("held");
    alice.facade.hold_own_saves_while(Some(hold.clone()));
    let mut told = alice
        .facade
        .execute_asked(save_named("Bea"), 100, 100)
        .await;
    told.extend(alice.facade.turn(100 + CHANGE_QUEUE_WAIT_MS - 1).await);
    assert_eq!(save_endings(&told), vec![], "held, not before the bound");
    told.extend(alice.facade.turn(100 + CHANGE_QUEUE_WAIT_MS).await);
    assert_eq!(save_endings(&told), vec![Err(Failure::NotStarted)]);
    std::fs::remove_file(&hold).expect("released");
    told.extend(alice.facade.turn(100 + CHANGE_QUEUE_WAIT_MS + 1).await);
    assert_eq!(save_endings(&told), vec![Err(Failure::NotStarted)], "once");
    assert_eq!(own_card_read_back(&pa), ("Ada".to_owned(), None));

    // Released before its bound, it is written.
    std::fs::write(&hold, "").expect("held");
    let mut told = alice.facade.execute_asked(save_named("Cy"), 200, 200).await;
    std::fs::remove_file(&hold).expect("released");
    told.extend(alice.facade.turn(201).await);
    assert_eq!(save_endings(&told), vec![Ok("Cy".to_owned())]);
}

/// Design 5.2 as #443 proposes it: Remove photo in the editor is an
/// unsaved change that drops a photo being prepared; Save then removes
/// the card's photo, and the dropped preparation changes nothing after.
/// Mutation: `RemoveOwnPhoto` leaving the facade side's prepared photo for
/// a later Save to take.
#[tokio::test]
async fn an_editors_remove_drops_a_photo_being_prepared_and_save_removes_the_cards() {
    let (a, _b) = FakeNetwork::pair(node(), node());
    let pa = profile();
    let mut alice = Root::new(facade(&a, &pa, Some(key_of(&pa))));
    alice.pump(0).await;
    alice.will(Intent::ChooseOwnPhoto(png(64, 64)));
    prepared(&mut alice, 1).await;
    alice.will(set_own(alice.model().own_photo_edit()));
    alice.pump(600).await;
    assert!(
        alice.model().identity().is_some_and(|i| i.photo.is_some()),
        "the setup"
    );

    alice.will_all(vec![
        Intent::ChooseOwnPhoto(png(80, 80)),
        Intent::RemoveOwnPhoto,
    ]);
    alice.pump(601).await;
    assert_eq!(alice.model().own_photo_edit(), PhotoEdit::Remove);
    alice.will(set_own(alice.model().own_photo_edit()));
    alice.pump(602).await;
    for t in 603..700 {
        alice.pump(t).await;
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(alice.failed().is_empty(), "{:?}", alice.failed());
    assert!(
        alice.model().identity().is_some_and(|i| i.photo.is_none()),
        "removed, and the dropped photo never came back"
    );
    assert_eq!(alice.model().own_photo(), None);

    // A prepared photo removed in the editor is let go on the facade side
    // too: what it holds is the removal, so a Save naming the prepared
    // photo writes none, never the 80 x 80 removed.
    alice.will(Intent::ChooseOwnPhoto(png(64, 64)));
    prepared(&mut alice, 701).await;
    alice.will(set_own(alice.model().own_photo_edit()));
    alice.pump(1300).await;
    alice.will(Intent::ChooseOwnPhoto(png(80, 80)));
    prepared(&mut alice, 1301).await;
    alice.will(Intent::RemoveOwnPhoto);
    alice.pump(1900).await;
    alice.will(set_own(PhotoEdit::Prepared));
    alice.pump(1901).await;
    assert!(alice.failed().is_empty(), "{:?}", alice.failed());
    assert!(
        alice.model().identity().is_some_and(|i| i.photo.is_none()),
        "the removal written, the removed 80 x 80 not"
    );
}

/// Contact-cards design item 7 as #443 left it: after Remove photo on a
/// contact whose name came from a card, a later card with the same name
/// and a photo is case S keeping no photo, and Close leaves the contact
/// without one; the same name and no photo is case S with no photo line;
/// another name with a photo updates the name and keeps no photo. The
/// control: the same card against the contact before Remove photo is case
/// U with a new photo. Mutations: `KeptNone` never chosen; a card photo
/// judged against the contact's when it is not a local choice.
#[tokio::test]
async fn after_remove_photo_a_later_cards_photo_is_not_used() {
    use interweave_human_ui_model::{PhotoChange, ValueChanges};
    let (a, b) = FakeNetwork::pair(node(), node());
    let (pa, pb) = (profile(), profile());
    let mut alice = Root::new(facade(&a, &pa, Some(key_of(&pa))));
    let mut bob = Root::new(facade(&b, &pb, None));
    alice.pump(0).await;
    bob.pump(0).await;
    bob.open(&direct(a.peer()), 0).await;
    let from_alice = direct(a.peer());
    let first = shared_again(
        &mut alice,
        &mut bob,
        (&a, &b),
        ("Ada", None, PhotoEdit::Chosen(png(64, 64))),
        1,
    )
    .await;
    bob.will(Intent::AcceptCard(first.row));
    bob.pump(5).await;
    let contact_id = bob.model().contacts()[0].contact_id.clone();

    // The control: the same card again, the photo a card's: an update.
    alice.will(Intent::ShareCard(direct(b.peer())));
    alice.pump(6).await;
    alice.pump(7).await;
    bob.pump(8).await;
    let control = bob.model().proposals(&from_alice)[0].clone();
    assert_eq!(control.accept, AcceptLine::Updates("Ada".to_owned()));
    assert_eq!(
        control.values.photo,
        PhotoChange::New,
        "never compared undecoded"
    );
    bob.will(Intent::DeclineCard(control.row));
    bob.pump(9).await;

    bob.will(Intent::SetContactPhoto {
        contact_id: contact_id.clone(),
        photo: PhotoEdit::Remove,
    });
    bob.pump(10).await;
    assert!(bob.failed().is_empty(), "{:?}", bob.failed());

    alice.will(Intent::ShareCard(direct(b.peer())));
    alice.pump(11).await;
    alice.pump(12).await;
    bob.pump(13).await;
    let same = bob.model().proposals(&from_alice)[0].clone();
    assert_eq!(same.accept, AcceptLine::Matches("Ada".to_owned()), "case S");
    assert_eq!(
        same.values,
        ValueChanges {
            photo: PhotoChange::KeptNone,
            ..ValueChanges::default()
        }
    );
    bob.will(Intent::DeclineCard(same.row));
    bob.pump(14).await;
    assert!(
        bob.model().contacts()[0].photo.is_none(),
        "still without one"
    );

    let no_photo = shared_again(
        &mut alice,
        &mut bob,
        (&a, &b),
        ("Ada", None, PhotoEdit::Remove),
        20,
    )
    .await;
    assert_eq!(no_photo.accept, AcceptLine::Matches("Ada".to_owned()));
    assert_eq!(no_photo.values, ValueChanges::default(), "no photo line");
    bob.will(Intent::DeclineCard(no_photo.row));
    bob.pump(25).await;

    let renamed = shared_again(
        &mut alice,
        &mut bob,
        (&a, &b),
        ("Ada King", None, PhotoEdit::Chosen(png(64, 64))),
        30,
    )
    .await;
    assert_eq!(
        renamed.values,
        ValueChanges {
            new_name: Some("Ada King".to_owned()),
            photo: PhotoChange::KeptNone,
            ..ValueChanges::default()
        }
    );
    bob.will(Intent::AcceptCard(renamed.row));
    bob.pump(35).await;
    let contact = bob.model().contacts()[0].clone();
    assert_eq!(contact.name, "Ada King");
    assert!(contact.photo.is_none(), "the card's photo not used");
}

/// #449 F3, design 5.2 "Save waits for it": a Save that names a photo
/// still being prepared is written once it is, with that photo, whatever
/// the facade is sent meanwhile -- a new choice here -- and a later Save
/// lands after it, never before. Driven at the facade side: the model
/// sends neither while a Save runs
/// (`a_photo_unusable_while_save_waits_writes_nothing_then_save_keeps_the_old`),
/// but the facade's queue keeps its order whatever it is sent. Mutations:
/// a new choice dropping the held Save; Saves written out of their order.
#[tokio::test]
async fn a_save_waiting_for_its_photo_is_neither_dropped_nor_overtaken() {
    use interweave_human_ui_model::PhotoBasis;
    let (a, _b) = FakeNetwork::pair(node(), node());
    let pa = profile();
    let mut alice = Root::new(facade(&a, &pa, Some(key_of(&pa))));
    alice.pump(0).await;
    alice.will(set_own(PhotoEdit::Keep));
    alice.pump(1).await;

    // All four before any turn: the first Save is certainly still waiting
    // for its photo when the facade is sent another choice and a Save of a
    // new name that keeps the card's photo.
    for command in [
        Command::PrepareOwnPhoto {
            chosen: png(64, 64),
            seq: 1,
            basis: PhotoBasis::Card,
        },
        Command::SetOwnCard {
            name: "Ada".to_owned(),
            surname: None,
            photo: PhotoEdit::Prepared,
        },
        Command::PrepareOwnPhoto {
            chosen: png(80, 80),
            seq: 2,
            basis: PhotoBasis::Card,
        },
        Command::SetOwnCard {
            name: "Ada Lovelace".to_owned(),
            surname: None,
            photo: PhotoEdit::Keep,
        },
    ] {
        alice.run(command, 2).await;
    }
    for t in 3..600 {
        if alice
            .model()
            .identity()
            .is_some_and(|i| i.given == "Ada Lovelace" && i.photo.is_some())
        {
            break;
        }
        alice.pump(t).await;
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(alice.failed().is_empty(), "{:?}", alice.failed());
    let identity = alice.model().identity().expect("shown");
    assert_eq!(identity.given, "Ada Lovelace", "the later Save, last");
    assert_eq!(
        identity.photo.as_ref().map(|p| (p.width, p.height)),
        Some((64, 64)),
        "the first Save's photo, which it waited for"
    );
}

/// #449 F2 on the facade side, design 5.2: a choice that comes to nothing
/// leaves what the editor showed before it -- a prepared photo stays the
/// one Save writes, and a removal stays a removal. Mutation: an unusable
/// choice falling back to the saved card.
#[tokio::test]
async fn an_unusable_choice_leaves_what_the_editor_showed_before_it() {
    let (a, _b) = FakeNetwork::pair(node(), node());
    let pa = profile();
    let mut alice = Root::new(facade(&a, &pa, Some(key_of(&pa))));
    alice.pump(0).await;
    alice.will(set_own(PhotoEdit::Keep));
    alice.pump(1).await;

    alice.will(Intent::ChooseOwnPhoto(png(64, 64)));
    prepared(&mut alice, 2).await;
    alice.will(Intent::ChooseOwnPhoto(b"not an image".to_vec()));
    prepared(&mut alice, 600).await;
    alice.will(set_own(alice.model().own_photo_edit()));
    alice.pump(1200).await;
    assert!(alice.failed().is_empty(), "{:?}", alice.failed());
    assert_eq!(
        alice
            .model()
            .identity()
            .and_then(|i| i.photo.as_ref().map(|p| (p.width, p.height))),
        Some((64, 64)),
        "the prepared photo before the unusable one"
    );

    alice.will(Intent::RemoveOwnPhoto);
    alice.pump(1201).await;
    alice.will(Intent::ChooseOwnPhoto(b"not an image".to_vec()));
    prepared(&mut alice, 1202).await;
    alice.will(set_own(alice.model().own_photo_edit()));
    alice.pump(1800).await;
    assert!(
        alice.model().identity().is_some_and(|i| i.photo.is_none()),
        "the removal before the unusable choice"
    );
}

/// #449 F4: what a new choice falls back to is what the model showed, as
/// its basis names it, never a photo whose answer the model did not take.
/// Driven at the facade side as the window's thread can interleave it: a
/// first choice's answer reaches the facade side, a second choice is made
/// over the saved card before the model took the first, and it proves
/// unusable; Save keeps the card's photo (none). The control: the same
/// with the first choice as the basis saves it. Mutation: the fallback
/// taken from what the facade side holds, whatever the basis.
#[tokio::test]
async fn a_choices_fallback_is_what_the_model_showed() {
    use interweave_human_ui_model::PhotoBasis;
    for (basis, kept) in [
        (PhotoBasis::Card, None),
        (PhotoBasis::Prepared(1), Some((64, 64))),
    ] {
        let (a, _b) = FakeNetwork::pair(node(), node());
        let pa = profile();
        let mut alice = Root::new(facade(&a, &pa, Some(key_of(&pa))));
        alice.pump(0).await;
        alice.will(set_own(PhotoEdit::Keep));
        alice.pump(1).await;

        let answered = |updates: &[Update], seq: u64| {
            updates
                .iter()
                .any(|u| matches!(u, Update::OwnPhotoPrepared { seq: s, .. } if *s == seq))
        };
        for (seq, chosen, basis) in [
            (1, png(64, 64), PhotoBasis::Card),
            (2, b"not an image".to_vec(), basis),
        ] {
            let _ = alice
                .facade
                .execute(Command::PrepareOwnPhoto { chosen, seq, basis }, 2)
                .await;
            let mut seen = false;
            for _ in 0..400 {
                if answered(&alice.facade.turn(3).await, seq) {
                    seen = true;
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            assert!(seen, "choice {seq} answered on the facade side");
        }
        let updates = alice
            .facade
            .execute(
                Command::SetOwnCard {
                    name: "Ada".to_owned(),
                    surname: None,
                    photo: PhotoEdit::Prepared,
                },
                4,
            )
            .await;
        for update in updates {
            alice.model.apply(update);
        }
        let photo = alice
            .model()
            .identity()
            .and_then(|i| i.photo.as_ref().map(|p| (p.width, p.height)));
        assert_eq!(photo, kept, "basis {basis:?}");
    }
}

/// #449 F4, the chained case: the model shows P1 when it chooses P2, and
/// chooses P3 before it took P2's answer, so P3's basis names P1 while
/// the facade side holds P2 over it. P3 proves unusable, and Save writes
/// P1, what the editor shows. Mutation: a prepared photo's fallback
/// dropped when it is held.
#[tokio::test]
async fn a_basis_finds_its_photo_under_an_answer_not_taken() {
    use interweave_human_ui_model::PhotoBasis;
    let (a, _b) = FakeNetwork::pair(node(), node());
    let pa = profile();
    let mut alice = Root::new(facade(&a, &pa, Some(key_of(&pa))));
    alice.pump(0).await;
    alice.will(set_own(PhotoEdit::Keep));
    alice.pump(1).await;
    for (seq, chosen, basis) in [
        (1, png(64, 64), PhotoBasis::Card),
        (2, png(80, 80), PhotoBasis::Prepared(1)),
        (3, b"not an image".to_vec(), PhotoBasis::Prepared(1)),
    ] {
        let _ = alice
            .facade
            .execute(Command::PrepareOwnPhoto { chosen, seq, basis }, 2)
            .await;
        let mut seen = false;
        for _ in 0..400 {
            let updates = alice.facade.turn(3).await;
            if updates
                .iter()
                .any(|u| matches!(u, Update::OwnPhotoPrepared { seq: s, .. } if *s == seq))
            {
                seen = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(seen, "choice {seq} answered on the facade side");
    }
    let updates = alice
        .facade
        .execute(
            Command::SetOwnCard {
                name: "Ada".to_owned(),
                surname: None,
                photo: PhotoEdit::Prepared,
            },
            4,
        )
        .await;
    for update in updates {
        alice.model.apply(update);
    }
    let photo = alice
        .model()
        .identity()
        .and_then(|i| i.photo.as_ref().map(|p| (p.width, p.height)));
    assert_eq!(photo, Some((64, 64)), "P1, under the untaken P2");
}

/// How each Share told in `updates` ended, in order: `Ok` for `Done`.
fn share_endings(updates: &[Update]) -> Vec<Result<(), Failure>> {
    updates
        .iter()
        .filter_map(|u| match u {
            Update::Done(Command::ShareCard(_) | Command::ShareCardWithoutPhoto(_)) => Some(Ok(())),
            Update::Failed {
                command: Command::ShareCard(_) | Command::ShareCardWithoutPhoto(_),
                why,
            } => Some(Err(*why)),
            _ => None,
        })
        .collect()
}

/// The pending rows the profile's store holds, read past the facade.
fn pending_rows(profile: &Profile) -> usize {
    HumanStore::open_profile(
        &profile.paths,
        &FilesystemCustody,
        &human(),
        StoreOptions::default(),
    )
    .expect("reopen")
    .pending_outbound()
    .expect("read")
    .len()
}

/// A named identity's facade with its session ready, beside a peer to
/// share with.
async fn sharing_alice() -> (Root, Profile, ConversationKey, FakeNode) {
    let (a, b) = FakeNetwork::pair(node(), node());
    let pa = profile();
    let mut alice = Root::new(facade(&a, &pa, Some(key_of(&pa))));
    alice.pump(0).await;
    alice.run(save_named("Ada"), 1).await;
    let to_bob = direct(b.peer());
    (alice, pa, to_bob, b)
}

/// Contact-cards §5.3, "While Share runs", the queue's bound: a Share
/// taken up `CHANGE_QUEUE_WAIT_MS` after its press is dropped before
/// anything is written and ends `NotStarted`; one taken up a millisecond
/// sooner makes its row. Mutation (as run): `>=` made `>` in
/// `share_asks_due` -- fails on "at the bound".
#[tokio::test]
async fn a_share_not_started_within_its_bound_is_dropped_and_writes_nothing() {
    let (mut alice, pa, to_bob, _b) = sharing_alice().await;
    let late = 100 + CHANGE_QUEUE_WAIT_MS;
    let told = alice
        .facade
        .execute_asked(Command::ShareCard(to_bob.clone()), 100, late)
        .await;
    assert_eq!(
        share_endings(&told),
        vec![Err(Failure::NotStarted)],
        "at the bound"
    );
    assert_eq!(pending_rows(&pa), 0, "nothing written");
    let told = alice
        .facade
        .execute_asked(Command::ShareCard(to_bob), 101, late)
        .await;
    assert_eq!(
        share_endings(&told),
        vec![Ok(())],
        "a millisecond inside it"
    );
    assert_eq!(pending_rows(&pa), 1);
}

/// Acceptance 31 (f) at the facade side: a Share held from starting
/// (`FacadeSide::hold_share_starts_while`) ends `NotStarted` at
/// `CHANGE_QUEUE_WAIT_MS` from its press and not before, and is never
/// written once the hold goes; released before its bound, it makes its
/// row. Mutations (as run): the hold judged before the bound -- fails on
/// "at the bound" (it never ends); `>=` made `>` -- fails the same.
#[tokio::test]
async fn a_share_held_from_starting_is_dropped_at_its_bound_and_never_written() {
    let (mut alice, pa, to_bob, _b) = sharing_alice().await;
    let dir = common::private_tempdir();
    let hold = dir.path().join("hold");
    std::fs::write(&hold, "").expect("held");
    alice.facade.hold_share_starts_while(Some(hold.clone()));
    let mut told = alice
        .facade
        .execute_asked(Command::ShareCard(to_bob.clone()), 100, 100)
        .await;
    told.extend(alice.facade.turn(100 + CHANGE_QUEUE_WAIT_MS - 1).await);
    assert_eq!(share_endings(&told), vec![], "held, not before the bound");
    told.extend(alice.facade.turn(100 + CHANGE_QUEUE_WAIT_MS).await);
    assert_eq!(
        share_endings(&told),
        vec![Err(Failure::NotStarted)],
        "at the bound"
    );
    std::fs::remove_file(&hold).expect("released");
    told.extend(alice.facade.turn(100 + CHANGE_QUEUE_WAIT_MS + 1).await);
    assert_eq!(share_endings(&told), vec![Err(Failure::NotStarted)], "once");
    assert_eq!(pending_rows(&pa), 0, "the dropped Share is never written");

    std::fs::write(&hold, "").expect("held");
    let mut told = alice
        .facade
        .execute_asked(Command::ShareCard(to_bob), 20_000, 20_000)
        .await;
    assert_eq!(share_endings(&told), vec![], "control: held");
    std::fs::remove_file(&hold).expect("released");
    told.extend(alice.facade.turn(20_001).await);
    assert_eq!(share_endings(&told), vec![Ok(())], "released: made");
    assert_eq!(pending_rows(&pa), 1);
}

/// Acceptance 31 (b) and (c) at the facade side: a started Share held by
/// `FacadeSide::hold_shares_while` writes nothing while held -- past the
/// queue's bound too, which no longer applies once it started -- and ends
/// as its file says: `nothing`, `CardNotSent` with nothing written;
/// `made`, or the file removed, its row made; held past
/// `SHARE_HOLD_LIMIT_MS`, its work runs. Mutations (as run): the bound
/// judged for a started Share (`started_at` ignored) -- fails on "past
/// the bound, still held"; `share_released` answering `Run` for
/// `nothing` -- fails on "nothing: not sent"; the limit's check removed
/// -- fails on "past the hold's limit".
#[tokio::test]
async fn a_held_share_ends_as_its_file_says_and_writes_nothing_while_held() {
    use interweave_human_app_core::test_hooks::SHARE_HOLD_LIMIT_MS;
    let (mut alice, pa, to_bob, _b) = sharing_alice().await;
    let dir = common::private_tempdir();
    let hold = dir.path().join("hold");
    alice.facade.hold_shares_while(Some(hold.clone()));
    let share = || Command::ShareCard(to_bob.clone());

    std::fs::write(&hold, "").expect("held");
    let mut told = alice.facade.execute_asked(share(), 100, 100).await;
    told.extend(alice.facade.turn(100 + CHANGE_QUEUE_WAIT_MS + 10).await);
    assert_eq!(share_endings(&told), vec![], "past the bound, still held");
    assert_eq!(pending_rows(&pa), 0, "nothing written while held");
    std::fs::write(&hold, "nothing").expect("said");
    told.extend(alice.facade.turn(100 + CHANGE_QUEUE_WAIT_MS + 11).await);
    assert_eq!(
        share_endings(&told),
        vec![Err(Failure::CardNotSent)],
        "nothing: not sent"
    );
    assert_eq!(pending_rows(&pa), 0, "nothing written");

    std::fs::write(&hold, "").expect("held");
    let mut told = alice.facade.execute_asked(share(), 10_000, 10_000).await;
    std::fs::write(&hold, "made").expect("said");
    told.extend(alice.facade.turn(10_001).await);
    assert_eq!(share_endings(&told), vec![Ok(())], "made");
    assert_eq!(pending_rows(&pa), 1);

    std::fs::write(&hold, "").expect("held");
    let mut told = alice.facade.execute_asked(share(), 20_000, 20_000).await;
    std::fs::remove_file(&hold).expect("released");
    told.extend(alice.facade.turn(20_001).await);
    assert_eq!(share_endings(&told), vec![Ok(())], "the file removed");
    assert_eq!(pending_rows(&pa), 2);

    std::fs::write(&hold, "").expect("held");
    let mut told = alice.facade.execute_asked(share(), 30_000, 30_000).await;
    told.extend(alice.facade.turn(30_000 + SHARE_HOLD_LIMIT_MS - 1).await);
    assert_eq!(share_endings(&told), vec![], "control: within the limit");
    told.extend(alice.facade.turn(30_000 + SHARE_HOLD_LIMIT_MS).await);
    assert_eq!(share_endings(&told), vec![Ok(())], "past the hold's limit");
    assert_eq!(pending_rows(&pa), 3);
}

/// Contact-cards §5.3, "A Share that sent nothing": the card is measured
/// again before the Share's `Failed`, in the same updates, so the form
/// the sheet shows next and the line the ending gives come from one
/// answer; and a payload limit a test lowers
/// (`FacadeSide::limit_payload_from`, acceptance 31 (d)) is read at each
/// turn without measuring the card again, so the sheet keeps the form it
/// shows until a Share measures it. Mutations (as run): the `Owed` set
/// dropped from `share_asks_due`'s failure -- fails on "told its fit
/// first"; the turn not handing the file's limit to the client -- fails
/// on "the Share sends nothing"; the hook marking the fit owed -- fails
/// on "the fit left as told".
#[tokio::test]
async fn a_share_that_sends_nothing_is_told_its_fit_before_its_failure() {
    use interweave_human_ui_model::{CardFit, ShareForm};
    let (a, b) = FakeNetwork::pair(node(), node());
    let pa = profile();
    own_noise_photo(&pa);
    let mut alice = Root::new(facade(&a, &pa, Some(key_of(&pa))));
    alice.pump(0).await;
    assert_eq!(alice.model().share_form(), ShareForm::Share, "the premise");
    let dir = common::private_tempdir();
    let limit = dir.path().join("limit");
    alice.facade.limit_payload_from(Some(limit.clone()));
    alice.pump(1).await;
    std::fs::write(&limit, NO_PHOTO_FITS.to_string()).expect("lowered");
    alice.updates.clear();
    alice.pump(2).await;
    assert!(
        !alice
            .updates
            .iter()
            .any(|u| matches!(u, Update::CardFit(_))),
        "the fit left as told: {:?}",
        alice.updates
    );
    assert_eq!(
        alice.model().share_form(),
        ShareForm::Share,
        "the sheet as shown"
    );

    let to_bob = direct(b.peer());
    alice.updates.clear();
    alice.will(Intent::ShareCard(to_bob.clone()));
    alice.pump(3).await;
    assert_eq!(
        share_endings(&alice.updates),
        vec![Err(Failure::CardNotSent)],
        "the Share sends nothing"
    );
    let fit_at = alice
        .updates
        .iter()
        .position(|u| matches!(u, Update::CardFit(CardFit::WithoutPhoto)));
    let failed_at = alice
        .updates
        .iter()
        .position(|u| matches!(u, Update::Failed { .. }));
    assert!(
        fit_at.is_some() && fit_at < failed_at,
        "told its fit first: {:?}",
        alice.updates
    );
    assert_eq!(alice.model().share_form(), ShareForm::WithoutPhoto);
    assert_eq!(
        alice.model().share_state().not_sent_line(&to_bob),
        Some(UiText::ShareCardNotSentChanged)
    );
    assert_eq!(pending_rows(&pa), 0, "nothing written");

    // Share without the photo, as the sheet now offers, goes.
    alice.updates.clear();
    alice.will(Intent::ShareCardWithoutPhoto(to_bob.clone()));
    alice.pump(4).await;
    assert_eq!(share_endings(&alice.updates), vec![Ok(())]);
    assert_eq!(pending_rows(&pa), 1);
}

/// Acceptance 31 (d)'s hook, read where it measures: a payload limit
/// lowered after the last turn binds a Share the facade executes before
/// the next one -- the command reads the file itself
/// (`FacadeSide::execute_asked`), so the Share with the photo is measured
/// under the new limit, sends nothing and writes no row. The desktop's
/// hooked run met it: a Share pressed with no turn between the file's
/// write and the press made its row under the old limit. Mutation (as
/// run): the read dropped from `execute_asked` -- fails on "measured
/// under the limit written since".
#[tokio::test]
async fn a_share_executed_before_a_turn_is_measured_under_the_limit_written_since() {
    let (a, b) = FakeNetwork::pair(node(), node());
    let pa = profile();
    own_noise_photo(&pa);
    let mut alice = Root::new(facade(&a, &pa, Some(key_of(&pa))));
    alice.pump(0).await;
    let dir = common::private_tempdir();
    let limit = dir.path().join("limit");
    alice.facade.limit_payload_from(Some(limit.clone()));
    alice.pump(1).await;
    std::fs::write(&limit, NO_PHOTO_FITS.to_string()).expect("lowered");
    // No turn between the write and the command.
    let told = alice
        .facade
        .execute(Command::ShareCard(direct(b.peer())), 2)
        .await;
    assert_eq!(
        share_endings(&told),
        vec![Err(Failure::CardNotSent)],
        "measured under the limit written since: {told:?}"
    );
    assert_eq!(pending_rows(&pa), 0, "nothing written");
}

/// A Save of the name `name`, its photo the card's own.
fn save_named(name: &str) -> Command {
    Command::SetOwnCard {
        name: name.to_owned(),
        surname: None,
        photo: PhotoEdit::Keep,
    }
}

/// Contact-cards design 5.2, the queue bound: a Save taken up
/// `CHANGE_QUEUE_WAIT_MS` after its press is dropped before its first
/// statement and ends `NotStarted`, the own card as it was; one taken up a
/// millisecond sooner is written. Mutations: `>=` made `>` -- the first
/// is written; the check removed -- the first is written.
#[tokio::test]
async fn a_save_that_waited_past_its_bound_is_dropped_and_writes_nothing() {
    let (a, _b) = FakeNetwork::pair(node(), node());
    let pa = profile();
    let mut alice = Root::new(facade(&a, &pa, Some(key_of(&pa))));
    alice.pump(0).await;
    alice.will(set_own(PhotoEdit::Keep));
    alice.pump(1).await;
    assert_eq!(alice.model().identity().expect("shown").name, "Ada");

    let late = 100 + CHANGE_QUEUE_WAIT_MS;
    let updates = alice
        .facade
        .execute_asked(save_named("Bea"), 100, late)
        .await;
    assert!(
        updates.iter().any(|u| matches!(
            u,
            Update::Failed {
                command: Command::SetOwnCard { .. },
                why: Failure::NotStarted
            }
        )),
        "ends NotStarted: {updates:?}"
    );
    for update in updates {
        alice.model.apply(update);
    }
    assert_eq!(
        alice.model().identity().expect("shown").name,
        "Ada",
        "nothing written"
    );

    let updates = alice
        .facade
        .execute_asked(save_named("Bea"), 101, late)
        .await;
    assert!(
        !updates.iter().any(|u| matches!(u, Update::Failed { .. })),
        "taken up one millisecond inside the bound: {updates:?}"
    );
    for update in updates {
        alice.model.apply(update);
    }
    assert_eq!(alice.model().identity().expect("shown").name, "Bea");
}

/// The bound counts from the photo's readiness, not the press: a Save made
/// while its photo is being prepared, the photo seen ready 20 s after the
/// press, is written. Mutation: the bound counted from the press alone --
/// the Save is dropped.
#[tokio::test]
async fn a_save_waiting_for_its_photo_counts_from_the_photo_not_the_press() {
    let (a, _b) = FakeNetwork::pair(node(), node());
    let pa = profile();
    let mut alice = Root::new(facade(&a, &pa, Some(key_of(&pa))));
    alice.pump(0).await;
    alice.will(set_own(PhotoEdit::Keep));
    alice.pump(1).await;

    let _ = alice
        .facade
        .execute(
            Command::PrepareOwnPhoto {
                chosen: png(64, 64),
                seq: 1,
                basis: interweave_human_ui_model::PhotoBasis::Card,
            },
            2,
        )
        .await;
    let held = alice
        .facade
        .execute_asked(
            Command::SetOwnCard {
                name: "Bea".to_owned(),
                surname: None,
                photo: PhotoEdit::Prepared,
            },
            2,
            2,
        )
        .await;
    assert!(
        held.iter().all(|u| !matches!(u, Update::Failed { .. })),
        "waits for its photo: {held:?}"
    );
    // The photo is seen ready 20 s after the press; a written Save tells
    // the card it wrote, a dropped one `Failed`.
    let mut told = Vec::new();
    for _ in 0..400 {
        told.extend(alice.facade.turn(20_000).await);
        if told
            .iter()
            .any(|u| matches!(u, Update::IdentityShown(_) | Update::Failed { .. }))
        {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(
        !told.iter().any(|u| matches!(u, Update::Failed { .. })),
        "not dropped: {told:?}"
    );
    for update in told {
        alice.model.apply(update);
    }
    assert_eq!(alice.model().identity().expect("shown").name, "Bea");
}

/// Bob's side on a plain store at `path`, with Alice's card accepted on
/// her route and a second route, on `other`, seeded under that contact
/// with key `[7; 32]` -- a key of the test's choosing, which a Move would
/// carry from another contact -- as the store's writer inserts one. `hook` speaks to the same store, so a test
/// can make it refuse writes under the session.
struct TwoRoutes {
    alice: Root,
    bob: Root,
    a: FakeNode,
    b: FakeNode,
    dir: tempfile::TempDir,
    path: std::path::PathBuf,
    hook: HumanStore,
    contact_id: String,
    other: TransportIdentity,
}

async fn two_routes() -> TwoRoutes {
    let (a, b) = FakeNetwork::pair(node(), node());
    let pa = profile();
    let dir = common::private_tempdir();
    let path = dir.path().join("human.sqlite3");
    let mut alice = Root::new(facade(&a, &pa, Some(key_of(&pa))));
    let store = HumanStore::open(&path, &human(), StoreOptions::default()).expect("store");
    let hook = store.handle_speaking_as(human());
    let client = TransportClient::new(
        b.clone(),
        b.clone(),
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
    let mut bob = Root::new(FacadeSide::new(client, || WALL));
    alice.pump(0).await;
    bob.pump(0).await;
    bob.open(&direct(a.peer()), 0).await;
    shared(&mut alice, &mut bob, &b).await;
    let first = bob.model().proposals(&direct(a.peer()))[0].row;
    bob.will(Intent::AcceptCard(first));
    bob.pump(5).await;
    let contact_id = bob.model().contacts()[0].contact_id.clone();
    let other = ProfileIdentity::generate()
        .transport_identity()
        .expect("peer id");
    seed_route_under(&path, &contact_id, &other, &human());
    // The model reads the contacts again at a change: a rename to the
    // name it has is one that reads them.
    bob.will(Intent::RenameContact {
        contact_id: contact_id.clone(),
        name: "Ada".to_owned(),
    });
    bob.pump(6).await;
    assert_eq!(bob.model().contacts()[0].routes.len(), 2, "the setup");
    TwoRoutes {
        alice,
        bob,
        a,
        b,
        dir,
        path,
        hook,
        contact_id,
        other,
    }
}

/// A route of `peer` on `endpoint` under `contact_id`, its key `[7; 32]`.
fn seed_route_under(
    path: &std::path::Path,
    contact_id: &str,
    peer: &TransportIdentity,
    endpoint: &EndpointId,
) {
    let conn = rusqlite::Connection::open(path).expect("open");
    conn.execute(
        "INSERT INTO contact_routes
             (contact_id, local_endpoint_id, peer_id, endpoint_id, identity_key)
         VALUES (?1, ?5, ?2, ?3, ?4)",
        rusqlite::params![
            contact_id,
            peer.as_str(),
            endpoint.as_str(),
            [7_u8; 32].as_slice(),
            human().as_str()
        ],
    )
    .expect("seeded");
}

/// Every route row of the store, every column, in a stable order.
fn route_rows(path: &std::path::Path) -> Vec<Vec<rusqlite::types::Value>> {
    let conn = rusqlite::Connection::open(path).expect("open");
    let mut stmt = conn
        .prepare("SELECT * FROM contact_routes ORDER BY peer_id, endpoint_id")
        .expect("prepared");
    let width = stmt.column_count();
    stmt.query_map([], |row| {
        (0..width)
            .map(|i| row.get::<_, rusqlite::types::Value>(i))
            .collect::<rusqlite::Result<Vec<_>>>()
    })
    .expect("read")
    .collect::<rusqlite::Result<Vec<_>>>()
    .expect("rows")
}

impl Root {
    /// The hold of the last route removal the facade side answered.
    fn last_route_hold(&self) -> u64 {
        self.updates
            .iter()
            .rev()
            .find_map(|u| match u {
                Update::RouteRemoved { hold, .. } => Some(*hold),
                _ => None,
            })
            .expect("a route removal")
    }
}

/// Identities design section 10: Remove from this contact takes the route
/// and its key, opens its snackbar, and its Undo puts both back. Mutation:
/// `undo_contact` restoring nothing for a route and answering Ok.
#[tokio::test]
async fn a_removed_route_comes_back_by_its_undo_with_its_key() {
    use interweave_human_ui_model::{Confirmation, ContactChange};
    let mut t = Box::pin(two_routes()).await;
    let before = route_rows(&t.path);
    let remove = t
        .bob
        .model()
        .delete_route(&t.contact_id, &t.other, &human())
        .expect("offered");
    t.bob.will(remove);
    t.bob.pump(7).await;
    assert!(t.bob.failed().is_empty(), "{:?}", t.bob.failed());
    assert_eq!(route_rows(&t.path).len(), 1, "the route and its key left");
    assert_eq!(t.bob.model().contacts()[0].routes.len(), 1);
    let snack = t.bob.model().snackbar().expect("its snackbar");
    assert_eq!(
        snack.confirms,
        Confirmation::RouteRemoved { trusted: false },
        "no trust list read here"
    );
    assert!(snack.undo);
    t.bob.undo_snackbar();
    t.bob.pump(8).await;
    assert!(t.bob.failed().is_empty(), "{:?}", t.bob.failed());
    assert_eq!(route_rows(&t.path), before, "route and key back");
    assert_eq!(t.bob.model().contacts()[0].routes.len(), 2);
    assert!(t.bob.updates.contains(&Update::ContactRestored {
        contact_id: t.contact_id.clone(),
        change: ContactChange::RouteRemoved,
    }));
}

/// Section 10: a removal's Undo is withdrawn when the route comes under a
/// contact by an Accept, and is replaced (its hold answering no row) by the
/// contact's delete and by a Move that puts a route of its `PeerId` under
/// the contact; the store itself refuses that Undo, nothing written, once
/// such a route is there. Mutation: the Accept's withdrawal not looking at
/// a held removal.
#[tokio::test]
async fn a_removed_routes_undo_is_withdrawn_on_each_of_its_three_events() {
    use interweave_human_ui_model::ContactChange;
    let undo = |t: &TwoRoutes, hold: u64| Command::UndoContact {
        contact_id: t.contact_id.clone(),
        change: ContactChange::RouteRemoved,
        hold,
    };

    // An Accept on the removed route: Alice's, removed while `other` stays.
    let mut t = Box::pin(two_routes()).await;
    let remove = t
        .bob
        .model()
        .delete_route(&t.contact_id, t.a.peer(), &human())
        .expect("offered");
    t.bob.will(remove);
    t.bob.pump(7).await;
    let hold = t.bob.last_route_hold();
    let shown = shared_again(
        &mut t.alice,
        &mut t.bob,
        (&t.a, &t.b),
        ("Ada", None, PhotoEdit::Keep),
        10,
    )
    .await;
    t.bob.will(Intent::AcceptCard(shown.row));
    t.bob.pump(20).await;
    assert!(
        t.bob.updates.contains(&Update::ContactUndoWithdrawn(hold)),
        "withdrawn"
    );
    assert!(t.bob.model().snackbar().is_none_or(|s| s.contact.is_none()));
    let asked = t.bob.facade.execute(undo(&t, hold), 21).await;
    assert!(
        asked.contains(&Update::Failed {
            command: undo(&t, hold),
            why: Failure::NoSuchRow
        }),
        "{asked:?}"
    );

    // The contact deleted: its delete's hold replaces the removal's.
    let mut t = Box::pin(two_routes()).await;
    let remove = t
        .bob
        .model()
        .delete_route(&t.contact_id, &t.other, &human())
        .expect("offered");
    t.bob.will(remove);
    t.bob.pump(7).await;
    let hold = t.bob.last_route_hold();
    t.bob.will(Intent::DeleteContact {
        contact_id: t.contact_id.clone(),
    });
    t.bob.pump(8).await;
    let rows = route_rows(&t.path);
    let asked = t.bob.facade.execute(undo(&t, hold), 9).await;
    assert!(
        asked.contains(&Update::Failed {
            command: undo(&t, hold),
            why: Failure::NoSuchRow
        }),
        "{asked:?}"
    );
    assert_eq!(route_rows(&t.path), rows, "nothing written");

    // A route of the same PeerId moved under the contact, from Cee: the
    // Move's hold replaces the removal's.
    let mut t = Box::pin(two_routes()).await;
    let other = t.other.clone();
    let cee = another_contact(&mut t, "Cee", &other, &endpoint_id("claude"), 7).await;
    let remove = t
        .bob
        .model()
        .delete_route(&t.contact_id, &t.other, &human())
        .expect("offered");
    t.bob.will(remove);
    t.bob.pump(8).await;
    let hold = t.bob.last_route_hold();
    let moving = t
        .bob
        .model()
        .move_route_now(&cee, &other, &endpoint_id("claude"), &t.contact_id)
        .expect("offered");
    t.bob.will(moving);
    t.bob.pump(9).await;
    assert!(t.bob.failed().is_empty(), "{:?}", t.bob.failed());
    assert!(
        t.bob
            .model()
            .snackbar()
            .is_some_and(|s| s.confirms == interweave_human_ui_model::Confirmation::RouteMoved),
        "the removal's snackbar closed under the Move's"
    );
    let rows = route_rows(&t.path);
    let asked = t.bob.facade.execute(undo(&t, hold), 10).await;
    assert!(
        asked.contains(&Update::Failed {
            command: undo(&t, hold),
            why: Failure::NoSuchRow
        }),
        "{asked:?}"
    );
    assert_eq!(route_rows(&t.path), rows, "nothing written");

    // And the store refuses it on its own, nothing written: a route of the
    // PeerId put under the contact past the facade.
    let mut t = Box::pin(two_routes()).await;
    let remove = t
        .bob
        .model()
        .delete_route(&t.contact_id, &t.other, &human())
        .expect("offered");
    t.bob.will(remove);
    t.bob.pump(7).await;
    let hold = t.bob.last_route_hold();
    seed_route_under(&t.path, &t.contact_id, &t.other, &endpoint_id("claude"));
    let rows = route_rows(&t.path);
    let asked = t.bob.facade.execute(undo(&t, hold), 8).await;
    assert!(
        asked.contains(&Update::Failed {
            command: undo(&t, hold),
            why: Failure::Refused
        }),
        "{asked:?}"
    );
    assert_eq!(route_rows(&t.path), rows, "nothing written");
}

/// Section 10 and acceptance 19: an Undo the store refuses leaves the
/// route removed; and a Remove the store refuses (ux-designer's
/// 0c787f2d4) leaves route and key under the contact and opens no
/// snackbar, focus on the route's menu button (F33). Mutation: the
/// refused Remove not handed back to the model (focus left unset).
#[tokio::test]
async fn a_refused_route_undo_or_remove_writes_nothing() {
    use interweave_human_ui_model::FocusTarget;
    let mut t = Box::pin(two_routes()).await;
    let remove = t
        .bob
        .model()
        .delete_route(&t.contact_id, &t.other, &human())
        .expect("offered");
    t.bob.will(remove.clone());
    t.bob.pump(7).await;
    let removed = route_rows(&t.path);
    t.hook.refuse_writes().expect("the hook runs");
    t.bob.undo_snackbar();
    t.bob.pump(8).await;
    assert!(!t.bob.failed().is_empty(), "the Undo refused");
    assert_eq!(route_rows(&t.path), removed, "the route stays removed");
    assert!(t.bob.model().snackbar().is_none());
    assert_eq!(
        t.bob.model().outcome().and_then(|o| o.focus.clone()),
        Some(FocusTarget::CardsTitle),
        "F16"
    );

    let mut t = Box::pin(two_routes()).await;
    let before = route_rows(&t.path);
    // The Accept's own snackbar, from the setup.
    let shown = t.bob.model().snackbar().map(|s| s.id);
    let remove = t
        .bob
        .model()
        .delete_route(&t.contact_id, &t.other, &human())
        .expect("offered");
    t.hook.refuse_writes().expect("the hook runs");
    t.bob.will(remove);
    t.bob.pump(7).await;
    assert!(!t.bob.failed().is_empty(), "the Remove refused");
    assert_eq!(route_rows(&t.path), before, "route and key stay");
    assert_eq!(
        t.bob.model().snackbar().map(|s| s.id),
        shown,
        "no snackbar of its own"
    );
    assert_eq!(
        t.bob.model().outcome().and_then(|o| o.focus.clone()),
        Some(FocusTarget::RouteMenu {
            contact_id: t.contact_id.clone(),
            peer: t.other.clone(),
            endpoint: human(),
        }),
        "F33"
    );
}

/// Acceptance 19's last line: the command line's `contacts route delete`
/// (the store's `delete_route`) and the window's Remove from this contact
/// leave the same rows, from one store copied before either ran.
#[tokio::test]
async fn the_command_lines_route_delete_and_remove_leave_the_same_rows() {
    let mut t = Box::pin(two_routes()).await;
    // A copy of the store as it is now, the WAL folded in.
    let copy = t.dir.path().join("copy.sqlite3");
    {
        let conn = rusqlite::Connection::open(&t.path).expect("open");
        conn.execute("VACUUM INTO ?1", [copy.to_str().expect("utf-8")])
            .expect("copied");
    }
    {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(&copy, std::fs::Permissions::from_mode(0o600)).expect("private");
    }
    let remove = t
        .bob
        .model()
        .delete_route(&t.contact_id, &t.other, &human())
        .expect("offered");
    t.bob.will(remove);
    t.bob.pump(7).await;
    let mut line = HumanStore::open(&copy, &human(), StoreOptions::default()).expect("opens");
    assert_eq!(
        line.delete_route(&t.contact_id, &t.other, &human())
            .expect("deleted"),
        interweave_human_store::RouteDeleted::Deleted
    );
    drop(line);
    assert_eq!(route_rows(&copy), route_rows(&t.path));
}

/// A contact named `name` accepted past the facade on `peer`/`endpoint`
/// (one route, key `[9; 32]`), and the model's contacts read again, as
/// `two_routes` reads them, by a rename of Ada to her own name.
async fn another_contact(
    t: &mut TwoRoutes,
    name: &str,
    peer: &TransportIdentity,
    endpoint: &EndpointId,
    now: u64,
) -> String {
    let id = t
        .hook
        .accept_card(
            &interweave_human_store::AcceptedCard {
                peer,
                endpoint,
                name,
                surname: None,
                identity_key: [9; 32],
                photo: None,
            },
            WALL,
        )
        .expect("accepted")
        .contact_id;
    t.bob.will(Intent::RenameContact {
        contact_id: t.contact_id.clone(),
        name: "Ada".to_owned(),
    });
    t.bob.pump(now).await;
    assert!(t.bob.model().contact(&id).is_some(), "the setup");
    id
}

impl Root {
    /// The last Move the facade side answered as done.
    fn last_move(&self) -> (u64, bool) {
        self.updates
            .iter()
            .rev()
            .find_map(|u| match u {
                Update::RouteMoved {
                    hold,
                    source_deleted,
                    ..
                } => Some((*hold, *source_deleted)),
                _ => None,
            })
            .expect("a Move")
    }

    /// Move chosen in the route's menu: the picker opens, and its id.
    async fn open_move(&mut self, source: &str, peer: &TransportIdentity, now: u64) -> u64 {
        use interweave_human_ui_model::MoveInput;
        self.view(ViewEvent::Move(MoveInput::Open {
            source: source.to_owned(),
            peer: peer.clone(),
            endpoint: human(),
        }));
        self.pump(now).await;
        self.model().move_dialog().expect("the picker").id
    }

    /// `target`'s row chosen in the picker `dialog`: its confirmation shows.
    async fn choose_move(&mut self, dialog: u64, target: &str, now: u64) {
        use interweave_human_ui_model::MoveInput;
        let row = self
            .model()
            .move_dialog()
            .expect("the picker")
            .rows
            .iter()
            .position(|r| r.contact.contact_id == target)
            .expect("listed");
        self.view(ViewEvent::Move(MoveInput::Choose { dialog, row }));
        self.pump(now).await;
        assert!(
            self.model()
                .move_dialog()
                .is_some_and(|d| d.confirmation.is_some()),
            "the confirmation"
        );
    }

    /// The confirmation's Move, pressed.
    async fn press_move(&mut self, dialog: u64, now: u64) {
        use interweave_human_ui_model::MoveInput;
        self.view(ViewEvent::Move(MoveInput::Move { dialog }));
        self.pump(now).await;
    }

    /// A Move made as the window makes it: the picker, the row, Move.
    async fn move_by_dialog(
        &mut self,
        source: &str,
        peer: &TransportIdentity,
        target: &str,
        now: u64,
    ) {
        let dialog = self.open_move(source, peer, now).await;
        self.choose_move(dialog, target, now).await;
        self.press_move(dialog, now).await;
    }
}

/// Contact-cards design section 6.3: Move puts the route under the target
/// and opens its snackbar; its Undo puts it back, and, when the Move
/// deleted the source, writes the source back first. Mutation:
/// `undo_contact` restoring nothing for a Move and answering Ok.
#[tokio::test]
async fn a_move_is_carried_out_and_its_undo_puts_the_route_and_a_deleted_source_back() {
    use interweave_human_ui_model::{Confirmation, ContactChange};
    let mut t = Box::pin(two_routes()).await;
    let bea_peer = ProfileIdentity::generate()
        .transport_identity()
        .expect("peer id");
    let bea = another_contact(&mut t, "Bea", &bea_peer, &human(), 7).await;
    let before = route_rows(&t.path);
    let ada = t.contact_id.clone();

    let moving = t
        .bob
        .model()
        .move_route_now(&ada, &t.other, &human(), &bea)
        .expect("offered");
    t.bob.will(moving);
    t.bob.pump(8).await;
    assert!(t.bob.failed().is_empty(), "{:?}", t.bob.failed());
    assert!(!t.bob.last_move().1, "Ada keeps a route");
    let model = t.bob.model();
    assert_eq!(model.contact(&ada).expect("stays").routes.len(), 1);
    assert_eq!(model.contact(&bea).expect("there").routes.len(), 2);
    let snack = model.snackbar().expect("its snackbar");
    assert_eq!(snack.confirms, Confirmation::RouteMoved);
    assert!(snack.undo);
    t.bob.undo_snackbar();
    t.bob.pump(9).await;
    assert!(t.bob.failed().is_empty(), "{:?}", t.bob.failed());
    assert_eq!(route_rows(&t.path), before, "back under Ada, every column");
    assert!(t.bob.updates.contains(&Update::ContactRestored {
        contact_id: ada.clone(),
        change: ContactChange::RouteMoved,
    }));

    // Bea's only route: the Move deletes Bea, its Undo writes her back.
    let contacts = |path: &std::path::Path| {
        let conn = rusqlite::Connection::open(path).expect("open");
        let mut stmt = conn
            .prepare("SELECT * FROM contacts ORDER BY contact_id")
            .expect("prepared");
        let width = stmt.column_count();
        stmt.query_map([], |row| {
            (0..width)
                .map(|i| row.get::<_, rusqlite::types::Value>(i))
                .collect::<rusqlite::Result<Vec<_>>>()
        })
        .expect("read")
        .collect::<rusqlite::Result<Vec<_>>>()
        .expect("rows")
    };
    let held = contacts(&t.path);
    t.bob.move_by_dialog(&bea, &bea_peer, &ada, 10).await;
    assert!(t.bob.failed().is_empty(), "{:?}", t.bob.failed());
    assert!(t.bob.last_move().1, "Bea deleted");
    assert!(t.bob.model().contact(&bea).is_none());
    assert_eq!(t.bob.model().contact(&ada).expect("there").routes.len(), 3);
    t.bob.undo_snackbar();
    t.bob.pump(11).await;
    assert!(t.bob.failed().is_empty(), "{:?}", t.bob.failed());
    assert_eq!(contacts(&t.path), held, "Bea back with her values");
    assert_eq!(route_rows(&t.path), before);
    assert!(t.bob.model().contact(&bea).is_some());
}

/// Identities design section 10: a Move whose confirmation no longer
/// holds -- here it said nothing of Ada's deletion, and Ada's other route
/// was removed while it showed -- writes nothing and is answered
/// `MoveRouteNotMoved`, with no Undo, its confirmation closed.
/// Mutation: the facade passing `said_last: None` to the store.
#[tokio::test]
async fn a_move_whose_confirmation_no_longer_holds_writes_nothing_and_says_not_moved() {
    use interweave_human_ui_model::Confirmation;
    let mut t = Box::pin(two_routes()).await;
    let bea_peer = ProfileIdentity::generate()
        .transport_identity()
        .expect("peer id");
    let bea = another_contact(&mut t, "Bea", &bea_peer, &human(), 7).await;
    let dialog = t
        .bob
        .open_move(&t.contact_id.clone(), &t.other.clone(), 8)
        .await;
    t.bob.choose_move(dialog, &bea, 8).await;
    let alices = t
        .bob
        .model()
        .contact(&t.contact_id)
        .and_then(|c| c.routes.iter().find(|r| r.peer != t.other))
        .cloned()
        .expect("Alice's route");
    assert_eq!(
        t.hook
            .delete_route(&t.contact_id, &alices.peer, &alices.endpoint)
            .expect("written"),
        interweave_human_store::RouteDeleted::Deleted,
        "the other route removed"
    );
    let before = route_rows(&t.path);
    t.bob.press_move(dialog, 8).await;
    assert!(t.bob.failed().is_empty(), "{:?}", t.bob.failed());
    assert_eq!(t.bob.model().move_dialog(), None, "closed");
    assert_eq!(route_rows(&t.path), before, "nothing moved");
    assert!(t.bob.updates.contains(&Update::RouteNotMoved {
        source: t.contact_id.clone(),
        peer: t.other.clone(),
        endpoint: human(),
    }));
    let snack = t.bob.model().snackbar().expect("its snackbar");
    assert_eq!(snack.confirms, Confirmation::RouteNotMoved);
    assert!(!snack.undo);
}

/// Contact-cards design section 6.3 and section 9 item 8: a card accepted
/// on the moved route withdraws the Move's Undo, whose hold then answers
/// no row. Mutation: the Accept's withdrawal not looking at a held Move.
#[tokio::test]
async fn a_moves_undo_is_withdrawn_once_a_card_on_the_moved_route_is_accepted() {
    use interweave_human_ui_model::ContactChange;
    let mut t = Box::pin(two_routes()).await;
    let bea_peer = ProfileIdentity::generate()
        .transport_identity()
        .expect("peer id");
    let bea = another_contact(&mut t, "Bea", &bea_peer, &human(), 7).await;
    let moving = t
        .bob
        .model()
        .move_route_now(&t.contact_id, t.a.peer(), &human(), &bea)
        .expect("offered");
    t.bob.will(moving);
    t.bob.pump(8).await;
    let (hold, _) = t.bob.last_move();
    let shown = shared_again(
        &mut t.alice,
        &mut t.bob,
        (&t.a, &t.b),
        ("Ada", None, PhotoEdit::Keep),
        10,
    )
    .await;
    t.bob.will(Intent::AcceptCard(shown.row));
    t.bob.pump(20).await;
    assert!(
        t.bob.updates.contains(&Update::ContactUndoWithdrawn(hold)),
        "withdrawn"
    );
    let undo = Command::UndoContact {
        contact_id: t.contact_id.clone(),
        change: ContactChange::RouteMoved,
        hold,
    };
    let asked = t.bob.facade.execute(undo.clone(), 21).await;
    assert!(
        asked.contains(&Update::Failed {
            command: undo,
            why: Failure::NoSuchRow
        }),
        "{asked:?}"
    );
}

/// Architect-cto's ruling M5: the Undo of an Accept whose created contact
/// gained a route by a Move deletes nothing and is answered as a withdrawn
/// Undo -- no row, no proposal back, the contact with both routes.
/// Mutation: `undo_answer` ignoring the store's answer, as before the
/// ruling.
#[tokio::test]
async fn an_accepts_undo_on_a_contact_that_gained_a_route_is_answered_as_withdrawn() {
    let mut t = Box::pin(two_routes()).await;
    let accepted = t
        .bob
        .updates
        .iter()
        .find_map(|u| match u {
            Update::CardResolved { row, .. } => Some(*row),
            _ => None,
        })
        .expect("the setup's Accept");
    // Ada's second route came from SQL; a third comes by a Move, run on
    // the facade side directly so the Accept's Undo is still held.
    let cee_peer = ProfileIdentity::generate()
        .transport_identity()
        .expect("peer id");
    let cee = another_contact(&mut t, "Cee", &cee_peer, &human(), 7).await;
    t.bob
        .run(
            Command::MoveRoute(Box::new(RouteMove {
                source: cee,
                peer: cee_peer,
                endpoint: human(),
                target: t.contact_id.clone(),
                said_last: Some(true),
            })),
            8,
        )
        .await;
    let before = route_rows(&t.path);
    assert_eq!(before.len(), 3, "the setup");
    let asked = t.bob.facade.execute(Command::UndoCard(accepted), 9).await;
    assert!(
        asked.contains(&Update::Failed {
            command: Command::UndoCard(accepted),
            why: Failure::NoSuchRow
        }),
        "{asked:?}"
    );
    assert!(
        !asked
            .iter()
            .any(|u| matches!(u, Update::ProposalRestored(_))),
        "{asked:?}"
    );
    assert_eq!(route_rows(&t.path), before, "nothing deleted");
    let again = t.bob.facade.execute(Command::UndoCard(accepted), 10).await;
    assert!(
        again.contains(&Update::Failed {
            command: Command::UndoCard(accepted),
            why: Failure::NoSuchRow
        }),
        "its hold let go: {again:?}"
    );
}

impl Root {
    /// What the desktop's test build does as Move's dialog stands where
    /// it stands: the facade side's race at that moment, its updates
    /// applied; the line it says.
    fn race(&mut self) -> Option<String> {
        use interweave_human_app_core::test_hooks::MoveMoment;
        let moment = MoveMoment::of(self.model().move_dialog()?);
        let (updates, line) = self.facade.race_move(&moment)?;
        for update in updates {
            self.updates.push(update.clone());
            self.model.apply(update);
        }
        Some(line)
    }
}

/// A route of `peer` on `endpoint`, accepted by the store as a new
/// contact named `name`, its key `[9; 32]`, while the session runs: the
/// contact's id. The model is not told.
fn accepted_now(
    t: &TwoRoutes,
    name: &str,
    peer: &TransportIdentity,
    endpoint: &EndpointId,
) -> String {
    let mut hook = t.hook.handle_speaking_as(human());
    hook.accept_card(
        &interweave_human_store::AcceptedCard {
            peer,
            endpoint,
            name,
            surname: None,
            identity_key: [9; 32],
            photo: None,
        },
        WALL,
    )
    .expect("accepted")
    .contact_id
}

/// The tests here lay a Move race through the facade's faults, and a
/// moment that race does not take falls through to the race the
/// environment names (`FacadeSide::race_move`): with the variable set,
/// a second race would act and every expected line would be wrong.
fn assert_move_race_variable_unset() {
    use interweave_human_app_core::test_hooks::MOVE_RACE_VARIABLE;
    assert!(
        std::env::var_os(MOVE_RACE_VARIABLE).is_none(),
        "{MOVE_RACE_VARIABLE} is set: these tests lay their own race and \
         assume no other, since a moment it does not take reads the \
         environment's; unset it to run them"
    );
}

/// Who else a race's setup holds beside Ada and Bea.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Others {
    /// Cee, on a `PeerId` of her own.
    Cee,
    /// Cee, holding Ada's `other` on a second endpoint: left out of a
    /// picker on Ada's `other`, which lists Bea alone.
    CeeOnOther,
    /// Cee on her own, and Dee holding Ada's `other` on a second endpoint.
    CeeAndDee,
}

/// What one race came to: the line, whether Move moved nothing, and the
/// `PeerIds` of the routes each contact holds after.
struct Raced {
    /// The `PeerId` of Ada's `other` route.
    other: String,
    line: Option<String>,
    not_moved: bool,
    routes: std::collections::BTreeMap<String, Vec<String>>,
}

/// Ada (two routes: Alice's, and `other`), Bea on a `PeerId` of her own,
/// and `others`. `race` laid on the facade side's faults; Move opened on
/// Bea's route when `from_bea`, else on Ada's `other`; `to` chosen; the
/// race taken at the picker and at the confirmation as the desktop's test
/// build takes it; then Move pressed.
async fn race_move(
    race: interweave_human_app_core::test_hooks::MoveRace,
    others: Others,
    from_bea: bool,
    to: &str,
) -> Raced {
    use interweave_human_app_core::test_hooks::StoreFaults;
    assert_move_race_variable_unset();
    let mut t = Box::pin(two_routes()).await;
    let bea_peer = ProfileIdentity::generate()
        .transport_identity()
        .expect("peer id");
    let cee_peer = ProfileIdentity::generate()
        .transport_identity()
        .expect("peer id");
    let bea = another_contact(&mut t, "Bea", &bea_peer, &human(), 7).await;
    let other = t.other.clone();
    let second = endpoint_id("second");
    let cee = if others == Others::CeeOnOther {
        accepted_now(&t, "Cee", &other, &second)
    } else {
        accepted_now(&t, "Cee", &cee_peer, &human())
    };
    if others == Others::CeeAndDee {
        let _ = accepted_now(&t, "Dee", &other, &second);
    }
    // The model reads the contacts again.
    t.bob.will(Intent::RenameContact {
        contact_id: t.contact_id.clone(),
        name: "Ada".to_owned(),
    });
    t.bob.pump(8).await;
    let faults = std::sync::Arc::new(StoreFaults::default());
    faults.set_move_race(race);
    t.bob.facade.lay_store_faults(faults);
    let (source, peer) = if from_bea {
        (bea.clone(), bea_peer)
    } else {
        (t.contact_id.clone(), other)
    };
    let target = match to {
        "Ada" => t.contact_id.clone(),
        "Bea" => bea.clone(),
        _ => cee.clone(),
    };
    let dialog = t.bob.open_move(&source, &peer, 9).await;
    let mut line = t.bob.race();
    t.bob.choose_move(dialog, &target, 10).await;
    line = line.or_else(|| t.bob.race());
    assert_eq!(t.bob.race(), None, "once");
    t.bob.press_move(dialog, 11).await;
    assert!(t.bob.failed().is_empty(), "{:?}", t.bob.failed());
    let not_moved = t
        .bob
        .updates
        .iter()
        .any(|u| matches!(u, Update::RouteNotMoved { .. }));
    let names = [(t.contact_id.clone(), "Ada"), (bea, "Bea"), (cee, "Cee")];
    let conn = rusqlite::Connection::open(&t.path).expect("open");
    let mut stmt = conn
        .prepare("SELECT contact_id, peer_id FROM contact_routes")
        .expect("prepared");
    let rows: Vec<(String, String)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .expect("read")
        .collect::<rusqlite::Result<_>>()
        .expect("rows");
    let mut routes = std::collections::BTreeMap::new();
    for (contact, peer) in rows {
        let owner = names
            .iter()
            .find(|(id, _)| *id == contact)
            .map_or_else(|| contact.clone(), |(_, n)| (*n).to_owned());
        routes.entry(owner).or_insert_with(Vec::new).push(peer);
    }
    Raced {
        other: t.other.as_str().to_owned(),
        line,
        not_moved,
        routes,
    }
}

/// Identities design F33 and acceptance 18: each of the hook's six races
/// makes its change through the store at the moment of its kind and says
/// so on its line; the Move then pressed moves nothing and says
/// `MoveRouteNotMoved`; and no contact ends with two routes of one
/// `PeerId`. Mutation: `remove-other-route` removing the route itself
/// (Ada is then left with Alice's route and the line is not its own).
#[tokio::test]
async fn each_move_race_makes_its_change_through_the_store() {
    use interweave_human_app_core::test_hooks::MoveRace;
    let cases = [
        (
            MoveRace::DeleteOnlyTarget,
            Others::CeeOnOther,
            false,
            "Bea",
            "deleted the one contact",
        ),
        (
            MoveRace::RouteToListed,
            Others::CeeAndDee,
            false,
            "Bea",
            "moved a route of this PeerId",
        ),
        (
            MoveRace::DeleteChosen,
            Others::Cee,
            false,
            "Bea",
            "deleted the chosen contact",
        ),
        (
            MoveRace::RemoveRoute,
            Others::Cee,
            false,
            "Bea",
            "removed the route from",
        ),
        (
            MoveRace::RemoveOtherRoute,
            Others::Cee,
            false,
            "Bea",
            "removed the contact's other",
        ),
        (
            MoveRace::MoveOtherRouteIn,
            Others::Cee,
            true,
            "Ada",
            "moved another contact's route",
        ),
    ];
    for (race, others, from_bea, to, said) in cases {
        let raced = Box::pin(race_move(race, others, from_bea, to)).await;
        let line = raced.line.unwrap_or_default();
        assert!(
            line.starts_with(&format!("move race {}: ", race.value())) && line.contains(said),
            "{race:?}: {line}"
        );
        assert!(raced.not_moved, "{race:?}: MoveRouteNotMoved");
        for (owner, peers) in &raced.routes {
            let mut unique = peers.clone();
            unique.sort();
            unique.dedup();
            assert_eq!(
                unique.len(),
                peers.len(),
                "{race:?}: {owner} holds one route per PeerId"
            );
        }
        match race {
            MoveRace::RemoveOtherRoute => {
                assert_eq!(
                    raced.routes.get("Ada"),
                    Some(&vec![raced.other.clone()]),
                    "Ada keeps the route, not deleted"
                );
            }
            MoveRace::MoveOtherRouteIn => {
                assert_eq!(
                    raced.routes.get("Bea").map(Vec::len),
                    Some(2),
                    "Bea keeps both"
                );
            }
            _ => {}
        }
    }
}

/// Identities design F33: a race whose state is missing writes nothing
/// and says so on its line, and the Move then moves as the confirmation
/// said. Mutations: `remove-route` answered "removed" whatever the
/// store's answer -- its case's line then says it removed the route;
/// `delete-only-target` and `delete-chosen` answered "deleted" when the
/// store held no such contact -- their lines then say they deleted it.
#[tokio::test]
async fn a_move_race_whose_state_is_missing_writes_nothing_and_says_so() {
    use interweave_human_app_core::test_hooks::MoveRace;
    let cases = [
        // Bea and Cee listed: not one.
        (
            MoveRace::DeleteOnlyTarget,
            false,
            "Cee",
            "lists 2 contacts, not one",
        ),
        (
            MoveRace::RouteToListed,
            false,
            "Cee",
            "no contact the picker left out",
        ),
        (MoveRace::RemoveRoute, true, "Ada", "only one"),
        (
            MoveRace::RemoveOtherRoute,
            true,
            "Ada",
            "says MoveRouteLast",
        ),
        (
            MoveRace::MoveOtherRouteIn,
            false,
            "Cee",
            "does not say MoveRouteLast",
        ),
    ];
    for (race, from_bea, to, said) in cases {
        let raced = Box::pin(race_move(race, Others::Cee, from_bea, to)).await;
        let line = raced.line.unwrap_or_default();
        assert!(
            line.starts_with(&format!("move race {}: nothing: ", race.value()))
                && line.contains(said),
            "{race:?}: {line}"
        );
        assert!(!raced.not_moved, "{race:?}: moved as said");
    }
    // The contact a delete would take already gone from the store when
    // its moment comes: the store's "no such contact" is the missing
    // state, not a deletion.
    for (race, said) in [
        (MoveRace::DeleteOnlyTarget, "no longer held"),
        (MoveRace::DeleteChosen, "no longer held"),
    ] {
        let (line, updates, before, after) = Box::pin(race_on_a_contact_gone(race)).await;
        assert!(
            line.starts_with(&format!("move race {}: nothing: ", race.value()))
                && line.contains(said),
            "{race:?}: {line}"
        );
        assert_eq!(updates, 0, "{race:?}: no updates");
        assert_eq!(after, before, "{race:?}: no contact deleted");
    }
}

/// Ada (two routes), Bea on her own `PeerId` and Cee holding Ada's
/// `other` on a second endpoint, so a picker on Ada's `other` lists Bea
/// alone. `race` laid; the picker opened; for `DeleteChosen` Bea chosen;
/// then Bea deleted through the store before the race is taken at that
/// moment. The race's line, how many updates it gave, and the store's
/// contacts counted before and after the race.
async fn race_on_a_contact_gone(
    race: interweave_human_app_core::test_hooks::MoveRace,
) -> (String, usize, i64, i64) {
    use interweave_human_app_core::test_hooks::{MoveMoment, MoveRace, StoreFaults};
    assert_move_race_variable_unset();
    let mut t = Box::pin(two_routes()).await;
    let bea_peer = ProfileIdentity::generate()
        .transport_identity()
        .expect("peer id");
    let bea = another_contact(&mut t, "Bea", &bea_peer, &human(), 7).await;
    let other = t.other.clone();
    let _ = accepted_now(&t, "Cee", &other, &endpoint_id("second"));
    t.bob.will(Intent::RenameContact {
        contact_id: t.contact_id.clone(),
        name: "Ada".to_owned(),
    });
    t.bob.pump(8).await;
    let faults = std::sync::Arc::new(StoreFaults::default());
    faults.set_move_race(race);
    t.bob.facade.lay_store_faults(faults);
    let source = t.contact_id.clone();
    let dialog = t.bob.open_move(&source, &other, 9).await;
    if race == MoveRace::DeleteChosen {
        t.bob.choose_move(dialog, &bea, 10).await;
    }
    assert!(t.hook.delete_contact(&bea).expect("deleted"), "the setup");
    let count = || -> i64 {
        rusqlite::Connection::open(&t.path)
            .expect("open")
            .query_row("SELECT COUNT(*) FROM contacts", [], |r| r.get(0))
            .expect("counted")
    };
    let before = count();
    let moment = MoveMoment::of(t.bob.model().move_dialog().expect("the dialog"));
    let (updates, line) = t.bob.facade.race_move(&moment).expect("the race acts");
    (line, updates.len(), before, count())
}

/// Identities design section 10: a Move's Undo the store refuses leaves
/// the route at the target and closes its snackbar, focus on the page's
/// title (F16); a Move the store refuses leaves the route where it was,
/// opens no snackbar -- not `MoveRouteNotMoved` either -- and sends focus
/// as F33. Mutation: a refused Move answered with `RouteNotMoved`.
#[tokio::test]
async fn a_refused_move_or_move_undo_writes_nothing() {
    use interweave_human_ui_model::FocusTarget;
    let mut t = Box::pin(two_routes()).await;
    let bea_peer = ProfileIdentity::generate()
        .transport_identity()
        .expect("peer id");
    let bea = another_contact(&mut t, "Bea", &bea_peer, &human(), 7).await;
    let moving = t
        .bob
        .model()
        .move_route_now(&t.contact_id, &t.other, &human(), &bea)
        .expect("offered");
    t.bob.will(moving.clone());
    t.bob.pump(8).await;
    let moved = route_rows(&t.path);
    t.hook.refuse_writes().expect("the hook runs");
    t.bob.undo_snackbar();
    t.bob.pump(9).await;
    assert!(!t.bob.failed().is_empty(), "the Undo refused");
    assert_eq!(route_rows(&t.path), moved, "the route stays at Bea");
    assert!(t.bob.model().snackbar().is_none());
    assert_eq!(
        t.bob.model().outcome().and_then(|o| o.focus.clone()),
        Some(FocusTarget::CardsTitle),
        "F16"
    );

    let mut t = Box::pin(two_routes()).await;
    let bea = another_contact(&mut t, "Bea", &bea_peer, &human(), 7).await;
    let before = route_rows(&t.path);
    let shown = t.bob.model().snackbar().map(|s| s.id);
    let moving = t
        .bob
        .model()
        .move_route_now(&t.contact_id, &t.other, &human(), &bea)
        .expect("offered");
    t.hook.refuse_writes().expect("the hook runs");
    t.bob.will(moving);
    t.bob.pump(8).await;
    assert!(!t.bob.failed().is_empty(), "the Move refused");
    assert_eq!(route_rows(&t.path), before, "nothing moved");
    assert!(
        !t.bob
            .updates
            .iter()
            .any(|u| matches!(u, Update::RouteNotMoved { .. })),
        "not MoveRouteNotMoved"
    );
    assert_eq!(
        t.bob.model().snackbar().map(|s| s.id),
        shown,
        "no snackbar of its own"
    );
    assert_eq!(
        t.bob.model().outcome().and_then(|o| o.focus.clone()),
        Some(FocusTarget::RouteMenu {
            contact_id: t.contact_id.clone(),
            peer: t.other.clone(),
            endpoint: human(),
        }),
        "F33"
    );
}
