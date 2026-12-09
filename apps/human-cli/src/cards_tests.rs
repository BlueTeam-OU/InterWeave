// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! Batch 2's verbs at the model level: the own card, sharing it, a
//! proposal shown and decided, and the contacts, against the in-memory
//! node pair over file stores, each side holding its identity's key. What
//! these do not show -- the IPC binding and a real daemon -- is
//! `tests/desktop-e2e/tests/human_cli.rs`'s.

#![allow(clippy::expect_used, clippy::panic)]

use interweave_test_support::endpoint_keys::endpoint_id;
use std::path::Path;
use std::time::{Duration, Instant};

use interweave_human_app_core::FacadeSide;
use interweave_human_app_core::test_hooks::{Fault, StoreFaults};
use interweave_human_store::identity_key::IdentityKey;
use interweave_human_store::{HumanStore, StoreOptions};
use interweave_human_transport_client::{ClientConfig, TransportClient};
use interweave_human_ui_model::ConversationKey;
use interweave_local_client_fake::{FakeConfig, FakeEndpoint, FakeNetwork, FakeNode};
use interweave_profile_config::{ProfilePaths, TrustBoundary};
use interweave_profile_identity::ProfileIdentity;
use interweave_transport_api::{EndpointId, TransportIdentity};
use serde_json::Value;

use crate::Failure;
use crate::cli::{PhotoArg, Verb};
use crate::session::Session;
use crate::verbs::{self, Run};
use crate::verbs_tests::{Shared, after, held_for, unread_count};

const WALL: u64 = 1_792_652_603_000;

/// The identity every side leases: the id its TEST-ONLY key derives
/// (ADR-0067), so a side holding that key may sign as it.
fn endpoint() -> EndpointId {
    endpoint_id("human")
}

/// Write `endpoint()`'s TEST-ONLY key at filesystem custody, as
/// `transportctl endpoint init` would mint a key: the record laid out by
/// profile-config, its body the secret.
fn install_test_key(paths: &ProfilePaths) {
    use interweave_profile_config::endpoint_key;
    let signing = interweave_test_support::endpoint_keys::signing_key("human");
    let header = endpoint_key::header_bytes(
        endpoint_key::Custody::FilesystemOnly,
        endpoint().as_str().as_bytes(),
        &signing.verifying_key().to_bytes(),
    )
    .expect("a header");
    let line = endpoint_key::encode_record(&header, &signing.to_bytes());
    interweave_profile_config::create_private_exclusive_within(
        &interweave_human_store::identity_key::key_path(paths, &endpoint()),
        line.as_bytes(),
        paths.boundary(),
    )
    .expect("installed");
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

fn store(dir: &Path) -> HumanStore {
    HumanStore::open(
        &dir.join("human.sqlite3"),
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("store")
}

/// A side: its node, and its store directory, under which its identity's
/// key file lives: every run of it opens the key, as every start of the
/// client does, by app-core's rule.
struct Side {
    node: FakeNode,
    dir: tempfile::TempDir,
}

impl Side {
    fn new(node: FakeNode) -> Self {
        Self {
            node,
            dir: private_dir(),
        }
    }

    fn paths(&self) -> ProfilePaths {
        ProfilePaths::resolve_embedded(
            "default",
            TrustBoundary::new(self.dir.path()).expect("a boundary"),
        )
        .expect("paths")
    }

    /// The side's one key: installed the first time, as `transportctl
    /// endpoint init` would mint it (no client mints one, ADR-0067
    /// decision 5), and opened by app-core's rule every time.
    fn key(&self) -> IdentityKey {
        let paths = self.paths();
        if !interweave_human_store::identity_key::key_path(&paths, &endpoint()).exists() {
            install_test_key(&paths);
        }
        interweave_human_app_core::identity_key(&paths, &[endpoint()], &store(self.dir.path()))
            .expect("opened")
            .expect("a key")
    }

    fn session(&self) -> Session<FakeNode, FakeNode> {
        let mut facade = self.facade();
        facade.set_identity_key(self.key());
        Session::new(facade, || Some(true)).expect("session")
    }

    /// A run whose store refuses to read or decline `rows`: each refusal
    /// comes after the row's page was read.
    fn session_refusing(&self, rows: &[i64]) -> Session<FakeNode, FakeNode> {
        let faults = std::sync::Arc::new(StoreFaults::default());
        for row in rows {
            faults.refuse_row(interweave_human_store::RowId::from_stored(*row));
        }
        self.session_faulted(faults)
    }

    /// A run whose facade consults `faults`.
    fn session_faulted(&self, faults: std::sync::Arc<StoreFaults>) -> Session<FakeNode, FakeNode> {
        let mut facade = self.facade().with_store_faults(faults);
        facade.set_identity_key(self.key());
        Session::new(facade, || Some(true)).expect("session")
    }

    /// A run that opens its key as `main` does, from the key source: a
    /// key file it refuses leaves the run with no key, the problem shown.
    fn session_from_file(&self) -> Session<FakeNode, FakeNode> {
        let mut facade = self.facade();
        facade.set_key_source(interweave_human_app_core::KeySource::new(
            self.paths(),
            self.key_id(),
            Box::new(interweave_human_store::identity_key::FilesystemCustody),
        ));
        Session::new(facade, || Some(true)).expect("session")
    }

    /// The id the side's key derives, installing the key if it has none.
    fn key_id(&self) -> EndpointId {
        if !interweave_human_store::identity_key::key_path(&self.paths(), &endpoint()).exists() {
            install_test_key(&self.paths());
        }
        endpoint()
    }

    fn facade(&self) -> FacadeSide<FakeNode, FakeNode> {
        let client = TransportClient::for_command_line(
            self.node.clone(),
            self.node.clone(),
            store(self.dir.path()),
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
        FacadeSide::new(client, || WALL)
    }

    fn route(&self) -> ConversationKey {
        to(self.node.peer())
    }
}

fn to(peer: &TransportIdentity) -> ConversationKey {
    ConversationKey::Direct {
        peer: peer.clone(),
        endpoint: Some(endpoint()),
    }
}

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
        .map(|l| serde_json::from_str(l).unwrap_or_else(|e| panic!("{l:?}: {e}")))
        .collect()
}

fn set(name: &str, surname: Option<&str>) -> Verb {
    Verb::CardSet {
        name: name.to_owned(),
        surname: surname.map(str::to_owned),
        photo: PhotoArg::Keep,
    }
}

/// Alice names her card and shares it with Bob, whose client holds the
/// session: Bob then holds one proposal from her.
async fn shared() -> (Side, Side, Session<FakeNode, FakeNode>) {
    let (a, b) = FakeNetwork::pair(node(), node());
    let (alice, bob) = (Side::new(a), Side::new(b));
    let mut b_run = bob.session();
    run(&mut b_run, Verb::Status, false)
        .await
        .1
        .expect("status");
    let mut a_run = alice.session();
    run(&mut a_run, set("Ada", Some("Lovelace")), false)
        .await
        .1
        .expect("set");
    let (out, shared) = run(&mut a_run, Verb::CardShare(bob.route()), true).await;
    shared.expect("shared");
    assert_eq!(lines(&out)[0]["status"], "accepted", "{out}");
    a_run.close().await;
    (alice, bob, b_run)
}

#[tokio::test]
async fn the_own_card_is_set_and_shown_with_its_fingerprint() {
    let (a, _b) = FakeNetwork::pair(node(), node());
    let alice = Side::new(a);
    let mut s = alice.session();
    let (_, done) = run(&mut s, set("Ada", Some("Lovelace")), false).await;
    done.expect("set");
    let (out, shown) = run(&mut s, Verb::CardShow, true).await;
    shown.expect("shown");
    let card = &lines(&out)[0];
    assert_eq!(card["name"], "Ada Lovelace");
    assert_eq!(card["endpoint"], endpoint().as_str());
    assert_eq!(card["has_photo"], false);
    let fingerprint = card["fingerprint"].as_str().expect("a fingerprint");
    assert_eq!(fingerprint.len(), 16);
    assert!(fingerprint.chars().all(|c| c.is_ascii_hexdigit()));
}

#[tokio::test]
async fn a_shared_card_is_a_proposal_that_accept_makes_a_contact() {
    let (alice, _bob, mut b_run) = Box::pin(shared()).await;
    let (out, listed) = run(&mut b_run, Verb::Proposals, true).await;
    listed.expect("proposals");
    let held = lines(&out);
    assert_eq!(held.len(), 1, "{out}");
    assert_eq!(held[0]["status"], "unread", "listing reads nothing");
    assert_eq!(held[0]["name"], "Ada Lovelace");
    assert_eq!(held[0]["peer"], alice.node.peer().as_str());
    assert_eq!(held[0]["accept"]["creates"], true);
    let id = held[0]["id"].as_str().expect("id").to_owned();

    let (out, read) = run(
        &mut b_run,
        Verb::ProposalsRead {
            conversation: alice.route(),
            accept: vec![id],
            decline: vec![],
        },
        true,
    )
    .await;
    read.expect("accepted");
    assert_eq!(lines(&out)[0]["status"], "accepted", "{out}");

    let (out, _) = run(&mut b_run, Verb::Contacts, true).await;
    let contacts = lines(&out);
    assert_eq!(contacts.len(), 1, "{out}");
    assert_eq!(contacts[0]["name"], "Ada Lovelace");
    assert_eq!(contacts[0]["name_from"], "card");
    let id = contacts[0]["id"].as_str().expect("id").to_owned();
    let (out, shown) = run(&mut b_run, Verb::ContactShow(id), true).await;
    shown.expect("shown");
    let route = &lines(&out)[0]["routes"][0];
    assert_eq!(route["peer"], alice.node.peer().as_str());
    assert_eq!(route["endpoint"], endpoint().as_str());
    assert_eq!(route["fingerprint"], held[0]["fingerprint"]);
}

#[tokio::test]
async fn a_proposal_shown_and_left_undecided_is_gone_from_the_next_run() {
    let (alice, bob, mut b_run) = Box::pin(shared()).await;
    let (out, read) = run(
        &mut b_run,
        Verb::ProposalsRead {
            conversation: alice.route(),
            accept: vec![],
            decline: vec![],
        },
        true,
    )
    .await;
    read.expect("read");
    assert_eq!(lines(&out)[0]["status"], "read");
    b_run.close().await;
    let mut next = bob.session();
    let (out, _) = run(&mut next, Verb::Proposals, true).await;
    assert!(out.is_empty(), "RETENTION.md: a card shown is read: {out}");
    let (out, _) = run(&mut next, Verb::Contacts, true).await;
    assert!(out.is_empty(), "and nothing was written: {out}");
}

#[tokio::test]
async fn decline_writes_nothing() {
    let (alice, _bob, mut b_run) = Box::pin(shared()).await;
    let (out, _) = run(&mut b_run, Verb::Proposals, true).await;
    let id = lines(&out)[0]["id"].as_str().expect("id").to_owned();
    let (out, declined) = run(
        &mut b_run,
        Verb::ProposalsRead {
            conversation: alice.route(),
            accept: vec![],
            decline: vec![id],
        },
        true,
    )
    .await;
    declined.expect("declined");
    assert_eq!(lines(&out)[0]["status"], "declined");
    let (out, _) = run(&mut b_run, Verb::Contacts, true).await;
    assert!(out.is_empty(), "{out}");
}

#[tokio::test]
async fn a_decision_naming_no_proposal_refuses_before_anything_is_read() {
    let (alice, _bob, mut b_run) = Box::pin(shared()).await;
    for (accept, decline) in [
        (vec!["u999".to_owned()], vec![]),
        (vec![], vec!["p1".to_owned()]),
    ] {
        let (out, refused) = run(
            &mut b_run,
            Verb::ProposalsRead {
                conversation: alice.route(),
                accept,
                decline,
            },
            false,
        )
        .await;
        assert!(matches!(refused, Err(Failure::Refused(_))), "{refused:?}");
        assert!(out.is_empty());
    }
    let (out, _) = run(&mut b_run, Verb::Proposals, true).await;
    let id = lines(&out)[0]["id"].as_str().expect("id").to_owned();
    assert_eq!(lines(&out)[0]["status"], "unread", "still unread");
    let (_, both) = run(
        &mut b_run,
        Verb::ProposalsRead {
            conversation: alice.route(),
            accept: vec![id.clone()],
            decline: vec![id],
        },
        false,
    )
    .await;
    assert!(matches!(both, Err(Failure::Refused(_))), "{both:?}");
    let (out, _) = run(&mut b_run, Verb::Proposals, true).await;
    assert_eq!(lines(&out)[0]["status"], "unread", "still unread");
}

#[tokio::test]
async fn a_decision_that_fails_after_the_read_still_prints_the_proposals() {
    let (alice, bob, mut b_run) = Box::pin(shared()).await;
    let (out, _) = run(&mut b_run, Verb::Proposals, true).await;
    let id = lines(&out)[0]["id"].as_str().expect("id").to_owned();
    // The store refuses to read the card's row: showing it fails after
    // the proposals were listed, and they are printed all the same.
    let row: i64 = id[1..].parse().expect("a row");
    b_run.close().await;
    let mut b_run = bob.session_refusing(&[row]);
    let (out, read) = run(
        &mut b_run,
        Verb::ProposalsRead {
            conversation: alice.route(),
            accept: vec![id],
            decline: vec![],
        },
        true,
    )
    .await;
    assert!(read.is_err(), "{read:?}");
    let shown = lines(&out);
    assert_eq!(shown.len(), 1, "printed: {out}");
    assert_eq!(shown[0]["name"], "Ada Lovelace");
}

#[tokio::test]
async fn a_contact_is_renamed_its_photo_removed_and_deleted_by_the_person() {
    let (alice, _bob, mut b_run) = Box::pin(shared()).await;
    let (out, _) = run(&mut b_run, Verb::Proposals, true).await;
    let id = lines(&out)[0]["id"].as_str().expect("id").to_owned();
    run(
        &mut b_run,
        Verb::ProposalsRead {
            conversation: alice.route(),
            accept: vec![id],
            decline: vec![],
        },
        false,
    )
    .await
    .1
    .expect("accepted");
    let (out, _) = run(&mut b_run, Verb::Contacts, true).await;
    let contact = lines(&out)[0]["id"].as_str().expect("id").to_owned();
    let (_, renamed) = run(
        &mut b_run,
        Verb::ContactRename(contact.clone(), "Countess".to_owned()),
        false,
    )
    .await;
    renamed.expect("renamed");
    let (_, removed) = run(
        &mut b_run,
        Verb::ContactPhoto(contact.clone(), PhotoArg::Remove),
        false,
    )
    .await;
    removed.expect("removed");
    let (out, _) = run(&mut b_run, Verb::ContactShow(contact.clone()), true).await;
    let shown = &lines(&out)[0];
    assert_eq!(shown["name"], "Countess");
    assert_eq!(
        shown["name_from"], "own",
        "the person's name, which no card replaces"
    );
    let (_, unknown) = run(
        &mut b_run,
        Verb::ContactRename("no-such-contact".to_owned(), "X".to_owned()),
        false,
    )
    .await;
    assert!(matches!(unknown, Err(Failure::Refused(_))), "{unknown:?}");
    let (out, deleted) = run(&mut b_run, Verb::ContactDelete(contact.clone()), false).await;
    deleted.expect("deleted");
    assert_eq!(out, format!("{contact} deleted\n"));
    let (out, _) = run(&mut b_run, Verb::Contacts, true).await;
    assert!(out.is_empty(), "{out}");
    let (_, again) = run(&mut b_run, Verb::ContactDelete(contact), false).await;
    assert!(matches!(again, Err(Failure::Refused(_))), "{again:?}");
}

#[tokio::test]
async fn a_card_is_shared_only_on_a_route_naming_its_endpoint() {
    let (a, b) = FakeNetwork::pair(node(), node());
    let alice = Side::new(a);
    let mut s = alice.session();
    for key in [
        ConversationKey::Direct {
            peer: b.peer().clone(),
            endpoint: None,
        },
        ConversationKey::Channel(
            interweave_transport_api::ChannelId::parse("general").expect("a channel"),
        ),
    ] {
        let (out, refused) = run(&mut s, Verb::CardShare(key), false).await;
        assert!(matches!(refused, Err(Failure::Refused(_))), "{refused:?}");
        assert!(out.is_empty());
    }
}

#[test]
fn a_photo_file_past_the_bound_is_refused_unread() {
    let dir = private_dir();
    let big = dir.path().join("big.jpg");
    let file = std::fs::File::create(&big).expect("create");
    file.set_len(crate::cards::MAX_PHOTO_FILE + 1)
        .expect("sparse");
    assert!(matches!(
        crate::cards::photo(&PhotoArg::File(big)),
        Err(Failure::Refused(_))
    ));
    let fits = dir.path().join("fits.jpg");
    std::fs::write(&fits, b"not checked here").expect("write");
    assert!(matches!(
        crate::cards::photo(&PhotoArg::File(fits)),
        Ok(interweave_human_ui_model::PhotoEdit::Chosen(bytes)) if bytes == b"not checked here"
    ));
}

#[tokio::test]
async fn listen_prints_a_card_as_a_proposal_and_leaves_it_unread() {
    let (a, b) = FakeNetwork::pair(node(), node());
    let (alice, bob) = (Side::new(a), Side::new(b));
    let mut b_run = bob.session();
    run(&mut b_run, Verb::Status, false)
        .await
        .1
        .expect("status");
    let mut a_run = alice.session();
    run(&mut a_run, set("Ada", None), false)
        .await
        .1
        .expect("set");
    run(&mut a_run, Verb::CardShare(bob.route()), false)
        .await
        .1
        .expect("shared");
    let out = Shared::default();
    verbs::listen(
        &mut b_run,
        verbs::ListenMode {
            filter: crate::cli::ListenFilter::default(),
            json: true,
            consume: false,
            input: None,
        },
        &mut out.clone(),
        {
            let shown = out.clone();
            after(
                &out,
                Duration::from_millis(500),
                "its proposal event",
                move || shown.has(|e| e["event"] == "proposal"),
            )
        },
    )
    .await
    .expect("listened");
    let out = out.text();
    let card = lines(&out)
        .into_iter()
        .find(|e| e["event"] == "proposal")
        .unwrap_or_else(|| panic!("a proposal event: {out}"));
    assert_eq!(card["name"], "Ada");
    assert_eq!(card["status"], "unread");
    let (out, _) = run(&mut b_run, Verb::Proposals, true).await;
    assert_eq!(lines(&out)[0]["status"], "unread", "still unread: {out}");
}

/// On the windowed start no conversation is open, so the model holds
/// none of a received row: `listen` says a message and a card from the
/// update that brought them, and its filter by conversation reads the
/// conversation there too -- a message of a conversation the filter does
/// not name is not printed, the control that the filter is live.
/// Mutations: each line looked up among the rows the model holds, as
/// before the windowed start (not printed); the filter's conversation so
/// looked up (printed under a filter naming another).
#[tokio::test]
async fn listen_prints_a_message_and_a_card_for_a_conversation_not_open() {
    // `until`: the events it is to print before it may stop; `arrived`:
    // what says the rows it is to see have reached the store.
    async fn listen(
        s: &mut Session<FakeNode, FakeNode>,
        about: ConversationKey,
        until: &[&str],
        arrived: impl Fn() -> bool,
    ) -> Vec<Value> {
        let out = Shared::default();
        verbs::listen(
            s,
            verbs::ListenMode {
                filter: crate::cli::ListenFilter {
                    events: None,
                    conversation: Some(about),
                },
                json: true,
                consume: false,
                input: None,
            },
            &mut out.clone(),
            {
                let shown = out.clone();
                after(
                    &out,
                    Duration::ZERO,
                    "the events it was to print",
                    // With none to wait for, the window from the arrival
                    // is the claim.
                    held_for(Duration::from_millis(500), move || {
                        arrived() && until.iter().all(|k| shown.has(|e| e["event"] == *k))
                    }),
                )
            },
        )
        .await
        .expect("listened");
        lines(&out.text())
    }
    fn send(to: ConversationKey, text: &str) -> Verb {
        Verb::Send {
            conversation: to,
            text: Some(text.to_owned()),
            pending: true,
        }
    }
    let (a, b) = FakeNetwork::pair(node(), node());
    let (alice, bob) = (Side::new(a), Side::new(b));
    let mut b_run = bob.session();
    run(&mut b_run, Verb::Status, false)
        .await
        .1
        .expect("status");
    let mut a_run = alice.session();
    run(&mut a_run, send(bob.route(), "filtered out"), false)
        .await
        .1
        .expect("sent");
    let elsewhere = to(&ProfileIdentity::generate()
        .transport_identity()
        .expect("peer id"));
    let held = bob.dir.path().join("human.sqlite3");
    let events = listen(&mut b_run, elsewhere, &[], || unread_count(&held) == 1).await;
    assert!(
        !events.iter().any(|e| e["event"] == "message"),
        "a filter naming another conversation: {events:?}"
    );

    run(&mut a_run, set("Ada", None), false)
        .await
        .1
        .expect("set");
    run(&mut a_run, Verb::CardShare(bob.route()), false)
        .await
        .1
        .expect("shared");
    run(
        &mut a_run,
        send(bob.route(), "to a closed conversation"),
        false,
    )
    .await
    .1
    .expect("sent");
    let events = listen(&mut b_run, alice.route(), &["message", "proposal"], || true).await;
    let message = events
        .iter()
        .find(|e| e["event"] == "message")
        .unwrap_or_else(|| panic!("a message event: {events:?}"));
    assert_eq!(message["text"], "to a closed conversation");
    assert_eq!(message["status"], "unread");
    assert_eq!(
        message["conversation"],
        crate::cli::conversation_text(&alice.route()).as_str()
    );
    let card = events
        .iter()
        .find(|e| e["event"] == "proposal")
        .unwrap_or_else(|| panic!("a proposal event: {events:?}"));
    assert_eq!(card["name"], "Ada");
    assert_eq!(card["status"], "unread");
    assert!(
        b_run.model().messages(&alice.route()).is_empty(),
        "the control: the model holds no row of the conversation"
    );
}

#[tokio::test]
async fn an_accept_made_before_another_fails_is_printed_accepted() {
    let (alice, bob, mut b_run) = Box::pin(shared()).await;
    // A second card on the same route: shown as creating a contact too,
    // which the first accept makes false, so the second is refused as
    // changed after the first was made.
    let mut a_run = alice.session();
    run(&mut a_run, Verb::CardShare(bob.route()), false)
        .await
        .1
        .expect("shared again");
    a_run.close().await;
    let (out, _) = run(&mut b_run, Verb::Proposals, true).await;
    let held = lines(&out);
    assert_eq!(held.len(), 2, "{out}");
    let ids: Vec<String> = held
        .iter()
        .map(|p| p["id"].as_str().expect("id").to_owned())
        .collect();
    let (out, read) = run(
        &mut b_run,
        Verb::ProposalsRead {
            conversation: alice.route(),
            accept: ids.clone(),
            decline: vec![],
        },
        true,
    )
    .await;
    assert!(matches!(read, Err(Failure::Refused(_))), "{read:?}");
    let shown = lines(&out);
    assert_eq!(shown[0]["status"], "accepted", "the one made: {out}");
    assert_eq!(shown[1]["status"], "read", "the one refused: {out}");
    let (out, _) = run(&mut b_run, Verb::Contacts, true).await;
    assert_eq!(lines(&out).len(), 1, "the first accept stands: {out}");
}

#[tokio::test]
async fn proposals_are_read_on_a_route_naming_its_endpoint() {
    let (alice, _bob, mut b_run) = Box::pin(shared()).await;
    let (out, refused) = run(
        &mut b_run,
        Verb::ProposalsRead {
            conversation: ConversationKey::Direct {
                peer: alice.node.peer().clone(),
                endpoint: None,
            },
            accept: vec![],
            decline: vec![],
        },
        false,
    )
    .await;
    assert!(matches!(refused, Err(Failure::Refused(_))), "{refused:?}");
    assert!(out.is_empty());
    let (out, _) = run(&mut b_run, Verb::Proposals, true).await;
    assert_eq!(lines(&out)[0]["status"], "unread");
}

// Case S: a card that changes nothing of its contact says `matches`, and
// an `--accept` naming it is refused before anything is read, so it stays
// unread; `--decline` closes it. Mutations: `matches` printed as
// `updates`; the refusal removed (the accept reaches the model, which
// offers Decline alone, and is refused after the read).
#[tokio::test]
async fn a_card_that_changes_nothing_says_it_matches_and_is_only_declined() {
    let (alice, bob, mut b_run) = Box::pin(shared()).await;
    let (out, _) = run(&mut b_run, Verb::Proposals, true).await;
    let id = lines(&out)[0]["id"].as_str().expect("id").to_owned();
    let accept = |id: String| Verb::ProposalsRead {
        conversation: alice.route(),
        accept: vec![id],
        decline: vec![],
    };
    run(&mut b_run, accept(id), true).await.1.expect("accepted");
    // The same card again.
    let mut a_run = alice.session();
    let (_, shared) = run(&mut a_run, Verb::CardShare(bob.route()), true).await;
    shared.expect("shared again");
    a_run.close().await;
    let (out, _) = run(&mut b_run, Verb::Proposals, true).await;
    let held = lines(&out);
    assert_eq!(held.len(), 1, "{out}");
    assert_eq!(held[0]["accept"]["matches"], "Ada Lovelace", "{out}");
    let id = held[0]["id"].as_str().expect("id").to_owned();
    let (out, refused) = run(&mut b_run, accept(id.clone()), true).await;
    assert!(matches!(refused, Err(Failure::Refused(_))), "{refused:?}");
    assert!(out.is_empty(), "nothing read or printed: {out}");
    let (out, _) = run(&mut b_run, Verb::Proposals, true).await;
    assert_eq!(lines(&out)[0]["status"], "unread", "{out}");
    let (out, closed) = run(
        &mut b_run,
        Verb::ProposalsRead {
            conversation: alice.route(),
            accept: vec![],
            decline: vec![id],
        },
        true,
    )
    .await;
    closed.expect("declined");
    assert_eq!(lines(&out)[0]["status"], "declined");
}

fn read_with(conversation: ConversationKey, accept: &[&str]) -> Verb {
    let ids = |ids: &[&str]| ids.iter().map(|s| (*s).to_owned()).collect();
    Verb::ProposalsRead {
        conversation,
        accept: ids(accept),
        decline: vec![],
    }
}

#[tokio::test]
async fn identity_show_prints_the_fingerprint_of_the_identity_in_front() {
    let (a, _b) = FakeNetwork::pair(node(), node());
    let alice = Side::new(a);
    let fingerprint = alice.key().fingerprint().to_string();
    let mut s = alice.session_from_file();
    let (out, shown) = run(&mut s, Verb::IdentityShow(None), true).await;
    shown.expect("shown");
    let line = &lines(&out)[0];
    assert_eq!(line["endpoint"], endpoint().as_str());
    assert_eq!(line["fingerprint"], fingerprint.as_str());
    assert_eq!(line["key_problem"], Value::Null);
    let (out, _) = run(&mut s, Verb::IdentityShow(None), false).await;
    assert_eq!(
        out,
        format!(
            "identity     {}\nfingerprint  {fingerprint}\n",
            endpoint().as_str()
        )
    );
}

/// Overwrite a key file with what is no record, its mode kept.
fn damage(path: &Path) {
    std::fs::write(path, "not a record\n").expect("damaged");
}

/// `identity show` of a damaged key: named by its kind, no fingerprint,
/// exit 1, and the file left as it is -- no verb makes a key in its place
/// (ADR-0067 decision 5).
#[tokio::test]
async fn a_damaged_key_is_shown_by_its_kind_and_left_as_it_is() {
    let (a, _b) = FakeNetwork::pair(node(), node());
    let alice = Side::new(a);
    let file = interweave_human_store::identity_key::key_path(&alice.paths(), &alice.key_id());
    damage(&file);
    let damaged = std::fs::read(&file).expect("read");
    let mut s = alice.session_from_file();
    let (out, shown) = run(&mut s, Verb::IdentityShow(None), true).await;
    assert!(matches!(shown, Err(Failure::Refused(_))), "{shown:?}");
    assert_eq!(lines(&out)[0]["key_problem"], "damaged", "{out}");
    assert_eq!(lines(&out)[0]["fingerprint"], Value::Null);
    s.close().await;
    assert_eq!(
        std::fs::read(&file).expect("read"),
        damaged,
        "the refused file is left as it is"
    );
}

#[test]
fn another_identitys_key_is_read_and_never_made() {
    let dir = private_dir();
    let paths = ProfilePaths::resolve_embedded(
        "default",
        TrustBoundary::new(dir.path()).expect("a boundary"),
    )
    .expect("paths");
    let key = interweave_human_store::identity_key::IdentityKey::generate().expect("a key");
    let second = key.endpoint().clone();
    let mut out = String::new();
    let shown = crate::identity::show_file(&paths, &second, true, &mut out);
    assert!(matches!(shown, Err(Failure::Refused(_))), "{shown:?}");
    assert_eq!(lines(&out)[0]["key_problem"], "absent", "{out}");
    assert!(
        !interweave_human_store::identity_key::key_path(&paths, &second).exists(),
        "no key is made for it"
    );
    interweave_human_store::identity_key::install(
        &paths,
        &key,
        &interweave_human_store::identity_key::FilesystemCustody,
    )
    .expect("installed");
    let mut out = String::new();
    crate::identity::show_file(&paths, &second, true, &mut out).expect("shown");
    assert_eq!(
        lines(&out)[0]["fingerprint"],
        key.fingerprint().to_string().as_str()
    );
}

#[tokio::test]
async fn a_route_is_deleted_and_the_last_is_refused_as_a_contact_delete() {
    let (alice, bob, mut b_run) = Box::pin(shared()).await;
    let (out, _) = run(&mut b_run, Verb::Proposals, true).await;
    let id = lines(&out)[0]["id"].as_str().expect("id").to_owned();
    run(&mut b_run, read_with(alice.route(), &[&id]), false)
        .await
        .1
        .expect("accepted");
    let (out, _) = run(&mut b_run, Verb::Contacts, true).await;
    let contact = lines(&out)[0]["id"].as_str().expect("id").to_owned();
    b_run.close().await;
    // A second route with a key of the test's choosing: it is
    // seeded as the store's writer inserts one, under bob's identity --
    // his profile's first endpoint, `endpoint()` as the route's is.
    let other = ProfileIdentity::generate()
        .transport_identity()
        .expect("peer id");
    let conn = rusqlite::Connection::open(bob.dir.path().join("human.sqlite3")).expect("open");
    conn.execute(
        "INSERT INTO contact_routes
             (contact_id, local_endpoint_id, peer_id, endpoint_id, identity_key)
         VALUES (?1, ?3, ?2, ?3, ?4)",
        rusqlite::params![
            contact,
            other.as_str(),
            endpoint().as_str(),
            [7_u8; 32].as_slice()
        ],
    )
    .expect("seeded");
    drop(conn);

    let mut s = bob.session();
    let delete = |peer: &TransportIdentity, endpoint: &str| Verb::RouteDelete {
        contact: contact.clone(),
        peer: peer.clone(),
        endpoint: endpoint_id(endpoint),
    };
    let (_, unknown) = run(&mut s, delete(&other, "other"), false).await;
    assert!(matches!(unknown, Err(Failure::Refused(_))), "{unknown:?}");
    let (out, deleted) = run(&mut s, delete(&other, "human"), false).await;
    deleted.expect("deleted");
    assert_eq!(
        out,
        format!(
            "{}/{} deleted from {contact}\n",
            other.as_str(),
            endpoint().as_str()
        )
    );
    let (out, _) = run(&mut s, Verb::ContactShow(contact.clone()), true).await;
    let routes = lines(&out)[0]["routes"].clone();
    assert_eq!(routes.as_array().expect("routes").len(), 1, "{out}");
    assert_eq!(routes[0]["peer"], alice.node.peer().as_str());

    let (out, last) = run(&mut s, delete(alice.node.peer(), "human"), false).await;
    match &last {
        Err(Failure::Refused(why)) => {
            assert!(why.contains(&format!("contacts delete {contact}")), "{why}");
        }
        other => panic!("{other:?}"),
    }
    assert!(out.is_empty(), "{out}");
    s.close().await;
    let mut next = bob.session();
    let (out, _) = run(&mut next, Verb::ContactShow(contact), true).await;
    assert_eq!(
        lines(&out)[0]["routes"].as_array().expect("routes").len(),
        1,
        "nothing written: {out}"
    );
}

#[tokio::test]
async fn a_key_folder_not_safe_is_shown_as_such_and_left() {
    let (a, _b) = FakeNetwork::pair(node(), node());
    let alice = Side::new(a);
    let fingerprint = alice.key().fingerprint().to_string();
    // endpoint-keys/ made a link to the real folder: not one this account
    // alone owns as a folder, which the client never follows or changes.
    let keys = alice.paths().state_dir().join("endpoint-keys");
    let real = alice.paths().state_dir().join("endpoint-keys.real");
    std::fs::rename(&keys, &real).expect("moved");
    std::os::unix::fs::symlink(&real, &keys).expect("linked");
    let file = real.join(format!("{}.key", endpoint().as_str()));
    let before = std::fs::read(&file).expect("read");

    let mut s = alice.session_from_file();
    let (out, shown) = run(&mut s, Verb::IdentityShow(None), true).await;
    assert!(matches!(shown, Err(Failure::Refused(_))), "{shown:?}");
    assert_eq!(lines(&out)[0]["key_problem"], "key-folder-unsafe", "{out}");
    s.close().await;
    assert_eq!(std::fs::read(&file).expect("read"), before, "the key stays");
    std::fs::remove_file(&keys).expect("unlinked");
    std::fs::rename(&real, &keys).expect("moved back");
    assert_eq!(alice.key().fingerprint().to_string(), fingerprint);
}

/// Bob's contact made from Alice's card, his session closed, and two more
/// contacts of one route each, Bea and Cee, accepted past the client into
/// his store, with their `PeerId`s.
async fn three_contacts() -> (
    Side,
    Side,
    String,
    (String, TransportIdentity),
    (String, TransportIdentity),
) {
    let (alice, bob, mut b_run) = Box::pin(shared()).await;
    let (out, _) = run(&mut b_run, Verb::Proposals, true).await;
    let id = lines(&out)[0]["id"].as_str().expect("id").to_owned();
    run(&mut b_run, read_with(alice.route(), &[&id]), false)
        .await
        .1
        .expect("accepted");
    let (out, _) = run(&mut b_run, Verb::Contacts, true).await;
    let ada = lines(&out)[0]["id"].as_str().expect("id").to_owned();
    b_run.close().await;
    let mut store = HumanStore::open(
        &bob.dir.path().join("human.sqlite3"),
        &endpoint(),
        StoreOptions::default(),
    )
    .expect("opens");
    let mut other = |name: &str, key: u8| {
        let peer = ProfileIdentity::generate()
            .transport_identity()
            .expect("peer id");
        let id = store
            .accept_card(
                &interweave_human_store::AcceptedCard {
                    peer: &peer,
                    endpoint: &endpoint(),
                    name,
                    surname: None,
                    identity_key: [key; 32],
                    photo: None,
                },
                10,
            )
            .expect("accepted")
            .contact_id;
        (id, peer)
    };
    let bea = other("Bea", 8);
    let cee = other("Cee", 9);
    drop(store);
    (alice, bob, ada, bea, cee)
}

fn route_move(from: &str, peer: &TransportIdentity, to: &str) -> Verb {
    Verb::RouteMove {
        contact: from.to_owned(),
        peer: peer.clone(),
        endpoint: endpoint(),
        to: to.to_owned(),
    }
}

/// Every route row of `bob`'s store, every column.
fn route_rows(bob: &Side) -> Vec<Vec<rusqlite::types::Value>> {
    let conn = rusqlite::Connection::open(bob.dir.path().join("human.sqlite3")).expect("open");
    let mut stmt = conn
        .prepare("SELECT * FROM contact_routes ORDER BY peer_id, endpoint_id, local_endpoint_id")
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

/// Architect-cto's ruling M3: `contacts route move` runs at once, prints
/// the move, and prints `<contact> deleted` on its own line only when the
/// source went with its last route; `--json` gives one object whose
/// `deleted_contact` is the source's id or null. Mutation: the deleted
/// line printed unconditionally.
#[tokio::test]
async fn a_route_is_moved_at_once_and_a_source_left_empty_is_said_deleted() {
    let (alice, bob, ada, (bea, bea_peer), (cee, cee_peer)) = Box::pin(three_contacts()).await;
    let mut s = bob.session();
    let e = endpoint();

    // Bea's only route, to Ada: Bea goes.
    let (out, moved) = run(&mut s, route_move(&bea, &bea_peer, &ada), false).await;
    moved.expect("moved");
    assert_eq!(
        out,
        format!(
            "{}/{} moved from {bea} to {ada}\n{bea} deleted\n",
            bea_peer.as_str(),
            e.as_str()
        )
    );
    // That route again, from Ada to Cee: Ada keeps Alice's.
    let (out, moved) = run(&mut s, route_move(&ada, &bea_peer, &cee), false).await;
    moved.expect("moved");
    assert_eq!(
        out,
        format!(
            "{}/{} moved from {ada} to {cee}\n",
            bea_peer.as_str(),
            e.as_str()
        )
    );
    // As JSON, back to Ada: nothing deleted, null.
    let (out, moved) = run(&mut s, route_move(&cee, &bea_peer, &ada), true).await;
    moved.expect("moved");
    let line = &lines(&out)[0];
    assert_eq!(line["peer"], bea_peer.as_str());
    assert_eq!(line["endpoint"], e.as_str());
    assert_eq!(line["from"], cee.as_str());
    assert_eq!(line["to"], ada.as_str());
    assert_eq!(line["deleted_contact"], Value::Null);
    // Cee's last, as JSON: Cee goes, by its id.
    let (out, moved) = run(&mut s, route_move(&cee, &cee_peer, &ada), true).await;
    moved.expect("moved");
    assert_eq!(lines(&out)[0]["deleted_contact"], cee.as_str());
    let (out, _) = run(&mut s, Verb::ContactShow(ada.clone()), true).await;
    let routes = lines(&out)[0]["routes"].clone();
    assert_eq!(routes.as_array().expect("routes").len(), 3, "{out}");
    assert!(
        routes
            .as_array()
            .expect("routes")
            .iter()
            .any(|r| r["peer"] == alice.node.peer().as_str()),
        "{out}"
    );
    s.close().await;
}

/// Architect-cto's ruling M3: a refused move exits 1 (`Refused`), prints
/// nothing and writes nothing -- the target holds the `PeerId`, the route
/// is not in the source, the source is the target, or the target is a
/// contact of another identity. Mutation: the model's refusals said as a
/// store failure (exit 5).
#[tokio::test]
async fn a_move_is_refused_with_exit_1_and_nothing_written() {
    let (alice, bob, ada, (bea, bea_peer), (cee, cee_peer)) = Box::pin(three_contacts()).await;
    // Dan holds Bea's PeerId on another EndpointId; Eve is another
    // identity's contact in the same store.
    let mut store = HumanStore::open(
        &bob.dir.path().join("human.sqlite3"),
        &endpoint(),
        StoreOptions::default(),
    )
    .expect("opens");
    let card = |peer, endpoint, name| interweave_human_store::AcceptedCard {
        peer,
        endpoint,
        name,
        surname: None,
        identity_key: [5; 32],
        photo: None,
    };
    let other = endpoint_id("other");
    let dan = store
        .accept_card(&card(&bea_peer, &other, "Dan"), 20)
        .expect("accepted")
        .contact_id;
    let eve = store
        .handle_speaking_as(endpoint_id("claude"))
        .accept_card(&card(&cee_peer, &endpoint(), "Eve"), 20)
        .expect("accepted")
        .contact_id;
    drop(store);
    let before = route_rows(&bob);
    let mut s = bob.session();
    let alice_peer = alice.node.peer().clone();
    for (why, verb) in [
        (
            "the target holds the PeerId",
            route_move(&bea, &bea_peer, &dan),
        ),
        ("not in the source", route_move(&ada, &bea_peer, &cee)),
        ("the same contact", route_move(&ada, &alice_peer, &ada)),
        (
            "another identity's contact",
            route_move(&ada, &alice_peer, &eve),
        ),
    ] {
        let (out, refused) = run(&mut s, verb, false).await;
        assert!(
            matches!(refused, Err(Failure::Refused(_))),
            "{why}: {refused:?}"
        );
        assert!(out.is_empty(), "{why}: {out}");
    }
    s.close().await;
    assert_eq!(route_rows(&bob), before, "nothing written");
}

/// `listen --consume` declines a card the store held unread when it
/// opened, and says it as `declined` once that is done: the carrier keeps
/// nothing a roster peer sends it. Mutation: the drain leaving proposals.
#[tokio::test]
async fn listen_consume_declines_a_card_held_at_open() {
    let (_alice, bob, mut b_run) = Box::pin(shared()).await;
    // Committed unread by a run that lists it and reads nothing.
    let (out, _) = run(&mut b_run, Verb::Proposals, true).await;
    assert_eq!(lines(&out).len(), 1, "held: {out}");
    b_run.close().await;
    let mut b_run = bob.session();
    let out = Shared::default();
    verbs::listen(
        &mut b_run,
        verbs::ListenMode {
            filter: crate::cli::ListenFilter::default(),
            json: true,
            consume: true,
            input: None,
        },
        &mut out.clone(),
        {
            let shown = out.clone();
            after(
                &out,
                Duration::from_millis(500),
                "its proposal declined",
                move || shown.has(|e| e["event"] == "proposal" && e["status"] == "declined"),
            )
        },
    )
    .await
    .expect("listened");
    let out = out.text();
    let card = lines(&out)
        .into_iter()
        .find(|e| e["event"] == "proposal")
        .unwrap_or_else(|| panic!("a proposal event: {out}"));
    assert_eq!(card["status"], "declined", "{out}");
    let (out, _) = run(&mut b_run, Verb::Proposals, true).await;
    assert!(out.is_empty(), "none held: {out}");
}

/// A card declined in the step a stop ends `listen` on is said
/// `declined` before it ends: its conversation's message line, drained
/// beside it, is the one the stop comes on, so no later turn says it.
/// Mutation: the stop's last step leaving its updates untaken.
#[tokio::test]
async fn a_card_declined_as_listen_stops_is_said_declined() {
    let (alice, bob, mut b_run) = Box::pin(shared()).await;
    let mut a_run = alice.session();
    run(
        &mut a_run,
        Verb::Send {
            conversation: bob.route(),
            text: Some("and a word".to_owned()),
            pending: true,
        },
        false,
    )
    .await
    .1
    .expect("sent");
    a_run.close().await;
    // Both committed unread by runs that read nothing.
    let (out, _) = run(&mut b_run, Verb::Proposals, true).await;
    assert_eq!(lines(&out).len(), 1, "held: {out}");
    run(&mut b_run, Verb::Conversations, true)
        .await
        .1
        .expect("listed");
    b_run.close().await;
    let mut b_run = bob.session();
    let (stop, stopped) = tokio::sync::oneshot::channel();
    let mut tap = crate::verbs_tests::Tap {
        out: Vec::new(),
        messages: None,
        stop: Some(stop),
    };
    verbs::listen(
        &mut b_run,
        verbs::ListenMode {
            filter: crate::cli::ListenFilter::default(),
            json: true,
            consume: true,
            input: None,
        },
        &mut tap,
        crate::listen_stops::on("its first message line", stopped),
    )
    .await
    .expect("listened");
    let out = String::from_utf8(tap.out).expect("utf-8");
    assert!(
        lines(&out).iter().any(|e| e["event"] == "message"),
        "the message line the stop came on: {out}"
    );
    let cards: Vec<Value> = lines(&out)
        .into_iter()
        .filter(|e| e["event"] == "proposal")
        .collect();
    assert_eq!(cards.len(), 1, "said once: {out}");
    assert_eq!(cards[0]["status"], "declined", "{out}");
    let (out, _) = run(&mut b_run, Verb::Proposals, true).await;
    assert!(out.is_empty(), "none held: {out}");
}

/// A decline the store refuses for a proposal this listen said it would
/// decline is said, by its row, though `failed` is not among the events
/// named: the proposal it named is not declined (#508 review F5).
/// Mutation: only a printed message's failure exempt from the filter.
#[tokio::test]
async fn a_refused_decline_of_a_proposal_listen_named_is_said_whatever_the_filter() {
    let (_alice, bob, mut b_run) = Box::pin(shared()).await;
    let (out, _) = run(&mut b_run, Verb::Proposals, true).await;
    let held = lines(&out);
    assert_eq!(held.len(), 1, "held: {out}");
    let row: i64 = held[0]["id"].as_str().expect("id")[1..]
        .parse()
        .expect("a row");
    b_run.close().await;
    // The store refuses the decline after the card's page was read.
    let mut b_run = bob.session_refusing(&[row]);
    let out = Shared::default();
    verbs::listen(
        &mut b_run,
        verbs::ListenMode {
            filter: crate::cli::ListenFilter {
                events: Some(vec!["proposal"]),
                conversation: None,
            },
            json: true,
            consume: true,
            input: None,
        },
        &mut out.clone(),
        {
            let shown = out.clone();
            after(
                &out,
                Duration::from_millis(500),
                "the refused decline said",
                move || shown.has(|e| e["event"] == "failed"),
            )
        },
    )
    .await
    .expect("listened");
    let out = out.text();
    assert!(
        lines(&out)
            .iter()
            .any(|e| e["event"] == "failed"
                && e["id"].as_str().is_some_and(|id| id.starts_with('u'))),
        "{out}"
    );
}

/// And one that arrives while it listens. Mutation: a card that arrives
/// printed unread under `--consume`.
#[tokio::test]
async fn listen_consume_declines_a_card_as_it_arrives() {
    let (a, b) = FakeNetwork::pair(node(), node());
    let (alice, bob) = (Side::new(a), Side::new(b));
    let mut b_run = bob.session();
    run(&mut b_run, Verb::Status, false)
        .await
        .1
        .expect("status");
    let mut a_run = alice.session();
    run(&mut a_run, set("Ada", None), false)
        .await
        .1
        .expect("set");
    run(&mut a_run, Verb::CardShare(bob.route()), false)
        .await
        .1
        .expect("shared");
    let out = Shared::default();
    verbs::listen(
        &mut b_run,
        verbs::ListenMode {
            filter: crate::cli::ListenFilter::default(),
            json: true,
            consume: true,
            input: None,
        },
        &mut out.clone(),
        {
            let shown = out.clone();
            after(
                &out,
                Duration::from_millis(500),
                "its proposal declined",
                move || shown.has(|e| e["event"] == "proposal" && e["status"] == "declined"),
            )
        },
    )
    .await
    .expect("listened");
    let out = out.text();
    let cards: Vec<Value> = lines(&out)
        .into_iter()
        .filter(|e| e["event"] == "proposal")
        .collect();
    assert_eq!(cards.len(), 1, "said once: {out}");
    assert_eq!(cards[0]["status"], "declined", "{out}");
    let (out, _) = run(&mut b_run, Verb::Proposals, true).await;
    assert!(out.is_empty(), "none held: {out}");
}

/// G7: a card arriving while a `listen --consume` filtered to messages
/// listens is neither printed nor declined: it stays a proposal, unread.
/// Mutation: the decline asked for every proposal whatever the filter.
#[tokio::test]
async fn a_listen_filtered_to_messages_declines_no_card() {
    let (a, b) = FakeNetwork::pair(node(), node());
    let (alice, bob) = (Side::new(a), Side::new(b));
    let mut b_run = bob.session();
    run(&mut b_run, Verb::Status, false)
        .await
        .1
        .expect("status");
    let mut a_run = alice.session();
    run(&mut a_run, set("Ada", None), false)
        .await
        .1
        .expect("set");
    run(&mut a_run, Verb::CardShare(bob.route()), false)
        .await
        .1
        .expect("shared");
    let out = Shared::default();
    let held = bob.dir.path().join("human.sqlite3");
    verbs::listen(
        &mut b_run,
        verbs::ListenMode {
            filter: crate::cli::ListenFilter {
                events: Some(vec!["message"]),
                conversation: None,
            },
            json: true,
            consume: true,
            input: None,
        },
        &mut out.clone(),
        // The window is the claim, from the card's arrival: nothing may
        // be printed or consumed within it.
        after(
            &out,
            Duration::ZERO,
            "the card held unread",
            held_for(Duration::from_millis(500), move || unread_count(&held) == 1),
        ),
    )
    .await
    .expect("listened");
    let out = out.text();
    assert!(
        !lines(&out).iter().any(|e| e["event"] == "proposal"),
        "{out}"
    );
    let (out, _) = run(&mut b_run, Verb::Proposals, true).await;
    assert_eq!(lines(&out).len(), 1, "still held, undeclined: {out}");
}

/// A message handed over in the same turn as a card is printed once, not
/// again by the drain the card starts. Mutation: the drain blind to the
/// rows its own step already holds.
#[tokio::test]
async fn a_message_received_with_a_card_is_printed_once() {
    let (a, b) = FakeNetwork::pair(node(), node());
    let (alice, bob) = (Side::new(a), Side::new(b));
    let mut b_run = bob.session();
    run(&mut b_run, Verb::Status, false)
        .await
        .1
        .expect("status");
    let mut a_run = alice.session();
    run(&mut a_run, set("Ada", None), false)
        .await
        .1
        .expect("set");
    run(&mut a_run, Verb::CardShare(bob.route()), false)
        .await
        .1
        .expect("shared");
    let message = Verb::Send {
        conversation: bob.route(),
        text: Some("beside the card".to_owned()),
        pending: true,
    };
    run(&mut a_run, message, false).await.1.expect("sent");
    let out = Shared::default();
    verbs::listen(
        &mut b_run,
        verbs::ListenMode {
            filter: crate::cli::ListenFilter::default(),
            json: true,
            consume: true,
            input: None,
        },
        &mut out.clone(),
        {
            let shown = out.clone();
            after(
                &out,
                Duration::from_millis(500),
                "the message and the card printed",
                move || {
                    shown.has(|e| e["text"] == "beside the card")
                        && shown.has(|e| e["event"] == "proposal")
                },
            )
        },
    )
    .await
    .expect("listened");
    let out = out.text();
    let messages = lines(&out)
        .into_iter()
        .filter(|e| e["event"] == "message" && e["text"] == "beside the card")
        .count();
    assert_eq!(messages, 1, "once: {out}");
    assert!(
        !out.contains(r#""event":"failed""#),
        "no second read refused: {out}"
    );
}

/// `contacts` prints the client's one order (human-client-ui.md section
/// 3), the shared fixture's, whatever order the store holds them in.
/// Mutation: the model's `contacts_listed` keeping the store's order
/// (`contact_id`, random here) prints them in that order, which is this
/// one only once in 120 runs.
#[tokio::test]
async fn contacts_are_printed_in_the_collated_order() {
    let (a, b) = FakeNetwork::pair(node(), node());
    let (alice, bob) = (Side::new(a), Side::new(b));
    let fixture = ["Zoe", "Ben", "Chloe", "Åke", "ben"];
    {
        let mut held = store(bob.dir.path());
        for (i, name) in fixture.iter().enumerate() {
            let at = endpoint_id(&format!("e{i}"));
            held.accept_card(
                &interweave_human_store::AcceptedCard {
                    peer: alice.node.peer(),
                    endpoint: &at,
                    name,
                    surname: None,
                    identity_key: [u8::try_from(i).expect("small") + 1; 32],
                    photo: None,
                },
                WALL,
            )
            .expect("accepted");
        }
    }
    let mut b_run = bob.session();
    let (out, listed) = run(&mut b_run, Verb::Contacts, true).await;
    listed.expect("listed");
    let names: Vec<String> = lines(&out)
        .iter()
        .map(|c| c["name"].as_str().expect("a name").to_owned())
        .collect();
    assert_eq!(names, ["Åke", "ben", "Ben", "Chloe", "Zoe"], "{out}");
}

/// Bob holds Alice's card between `HELD_ROW_CAP + 100` older and as many
/// newer messages from her: past the held-row ceiling from either end,
/// where the first pass's focus, moving up to the oldest, leaves it
/// behind. Bob's windowed run, and how many rows his store holds unread.
async fn a_card_behind_the_ceiling() -> (Side, Side, Session<FakeNode, FakeNode>, i64) {
    let (alice, bob, mut b_run) = Box::pin(shared()).await;
    // The step that takes the card from the node commits it.
    run(&mut b_run, Verb::Proposals, false)
        .await
        .1
        .expect("taken");
    b_run.close().await;
    let mut held = store(bob.dir.path());
    let newer = interweave_human_ui_model::HELD_ROW_CAP + 100;
    for n in 0..2 * newer {
        let id = format!("{n:032x}");
        let n = u64::try_from(n).expect("small");
        let newer = u64::try_from(newer).expect("small");
        held.commit_unread_inbound(&interweave_human_store::NewInbound {
            app_message_id: interweave_human_store::AppMessageId::parse(id.clone()).expect("an id"),
            origin: interweave_human_store::InboundOrigin {
                peer: alice.node.peer().clone(),
                endpoint: Some(endpoint()),
                channel: None,
            },
            media_type: Some(
                interweave_transport_api::MediaType::parse(
                    "application/vnd.interweave-human-chat+json;v=2",
                )
                .expect("media"),
            ),
            payload: format!(r#"{{"v":2,"kind":"text","app_message_id":"{id}","text":"around"}}"#)
                .into_bytes(),
            received_at: if n < newer {
                WALL + 1 + n
            } else {
                WALL - 1 - (n - newer)
            },
            kind: interweave_human_store::InboundKind::Text,
        })
        .expect("committed");
    }
    drop(held);
    let b_run = bob.session();
    let unread = i64::try_from(2 * newer + 1).expect("small");
    assert_eq!(unread_rows(&bob), unread, "the card and the messages");
    (alice, bob, b_run, unread)
}

/// The card's unread row: the first committed, before the messages.
fn card_row(side: &Side) -> i64 {
    rusqlite::Connection::open(side.dir.path().join("human.sqlite3"))
        .expect("the store file")
        .query_row("SELECT MIN(row_id) FROM unread_inbound", [], |r| r.get(0))
        .expect("a row")
}

fn unread_rows(side: &Side) -> i64 {
    rusqlite::Connection::open(side.dir.path().join("human.sqlite3"))
        .expect("the store file")
        .query_row("SELECT COUNT(*) FROM unread_inbound", [], |r| r.get(0))
        .expect("a count")
}

/// architect-cto's 01a18ecf Q3: `proposals` walks each conversation with
/// an unread row to its top, the first pass alone: a card older than
/// the held-row ceiling is listed, and nothing is read. Mutation: the
/// proposals the model holds at the start listed, unwalked -- none.
#[tokio::test]
async fn proposals_lists_a_card_older_than_the_held_row_ceiling_and_reads_none() {
    let (alice, bob, mut b_run, unread) = Box::pin(a_card_behind_the_ceiling()).await;
    let (out, listed) = run(&mut b_run, Verb::Proposals, true).await;
    listed.expect("listed");
    let held = lines(&out);
    assert_eq!(held.len(), 1, "{out}");
    assert_eq!(held[0]["name"], "Ada Lovelace");
    assert_eq!(held[0]["peer"], alice.node.peer().as_str());
    assert_eq!(held[0]["status"], "unread");
    assert_eq!(unread_rows(&bob), unread, "nothing read");
}

/// `proposals read` walks the conversation to its top before an id is
/// checked: a card older than the held-row ceiling is found, accepted and
/// read, and no message beside it. Mutation: the walk removed -- the id
/// refused as naming no proposal.
#[tokio::test]
async fn proposals_read_finds_a_card_older_than_the_held_row_ceiling() {
    let (alice, bob, mut b_run, unread) = Box::pin(a_card_behind_the_ceiling()).await;
    let (out, read) = run(
        &mut b_run,
        Verb::ProposalsRead {
            conversation: alice.route(),
            accept: vec![format!("u{}", card_row(&bob))],
            decline: vec![],
        },
        true,
    )
    .await;
    read.expect("accepted");
    assert_eq!(lines(&out)[0]["status"], "accepted", "{out}");
    assert_eq!(unread_rows(&bob), unread - 1, "the card read, alone");
}

/// The start's read of the contacts failed: the contact verbs refuse with
/// the store's failure, never an empty list or "no contact has that id",
/// which would be false; the control, the same store read, lists the
/// contact. Mutation: the check removed -- an empty list, exit 0.
#[tokio::test]
async fn contacts_refuse_when_the_start_could_not_read_them() {
    let (alice, bob, mut b_run) = Box::pin(shared()).await;
    let (out, _) = run(&mut b_run, Verb::Proposals, true).await;
    let id = lines(&out)[0]["id"].as_str().expect("id").to_owned();
    run(
        &mut b_run,
        Verb::ProposalsRead {
            conversation: alice.route(),
            accept: vec![id],
            decline: vec![],
        },
        false,
    )
    .await
    .1
    .expect("accepted");
    b_run.close().await;

    let faults = std::sync::Arc::new(StoreFaults::default());
    faults.set_contacts(Fault::Fail);
    let mut b_run = bob.session_faulted(faults);
    let (out, listed) = run(&mut b_run, Verb::Contacts, true).await;
    assert!(
        matches!(&listed, Err(Failure::Store(why)) if why.contains("contacts")),
        "{listed:?} {out}"
    );
    assert!(out.is_empty(), "{out}");
    let (_, shown) = run(&mut b_run, Verb::ContactShow("c1".to_owned()), true).await;
    assert!(matches!(shown, Err(Failure::Store(_))), "{shown:?}");
    b_run.close().await;

    let mut b_run = bob.session();
    let (out, listed) = run(&mut b_run, Verb::Contacts, true).await;
    listed.expect("listed");
    assert_eq!(lines(&out).len(), 1, "the control: {out}");
}
