// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The roster replaces an added identity, or the first one on a roster
//! that replaces it, with a new one
//! (`design/2026-10-24-identity-key.md` §5.3 and §5.4; ADR-0067 decision
//! 5; ADR-0061 decision 7; `STATE.md`'s replacement paragraph;
//! architect-cto's rulings Q1 to Q8 and j190 of 2026-12-02, and those of
//! 2026-12-03 and 2026-12-04 on the first identity's second mark): over the
//! fake network for the sessions, an admin binding whose endpoint list,
//! add, remove, default change and the endpoint dimension of
//! `admin.trust` are scripted (`changes/mod.rs`), a real store on disk
//! and a real `endpoint-keys/` under a private directory.
//!
//! What this does NOT prove: the daemon's add, remove, trust overlay and
//! its row bound (the scripted port answers as the contract says;
//! `crates/transport/composition` proves the daemon's), a page, a dialog,
//! a window, the desktop's facade thread, Android's Keystore, or the
//! daemon's `set_enabled` that step 5 sends for the first identity (the
//! fake applies it, or a reply is scripted).
//!
//! Every key here is TEST-ONLY (`interweave_test_support::endpoint_keys`,
//! or generated into a temporary directory).

#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

mod changes;
mod common;

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use changes::{Device, Reply, Sets, Step, WALL, human, started, view};
use interweave_human_app_core::{
    Command, Failure, IdentityAct, IdentityTold, ReplaceState, Roster, TrustLine, Update,
};
use interweave_human_store::identity_key::{self, FilesystemCustody};
use interweave_human_store::{AcceptedCard, OwnCard, SHARE_AGAIN_CAP, StoreOptions};
use interweave_human_ui_model::{ConversationKey, DefaultEnding, RemoveEnding};
use interweave_local_client_api::{
    EndpointAddChange, EndpointAddRefusal, EndpointAdminView, EndpointRemoveChange,
    EndpointRemoveRefusal,
};
use interweave_profile_identity::ProfileIdentity;
use interweave_test_support::endpoint_keys::endpoint_id;
use interweave_transport_api::{ChannelId, EndpointId, TransportError, TransportIdentity};

type Held = Roster<changes::Data, changes::Admins>;

fn peer() -> TransportIdentity {
    ProfileIdentity::generate()
        .transport_identity()
        .expect("a peer id")
}

/// `endpoint` holds a contact named `name` on `peer`'s route `on`.
fn contact(
    device: &Device,
    endpoint: &EndpointId,
    peer: &TransportIdentity,
    on: &EndpointId,
    name: &str,
) {
    device
        .open(StoreOptions::default())
        .handle_speaking_as(endpoint.clone())
        .accept_card(
            &AcceptedCard {
                peer,
                endpoint: on,
                name,
                surname: None,
                identity_key: [7; 32],
                photo: None,
            },
            WALL,
        )
        .expect("accepted");
}

/// `endpoint`'s card was shared on `peer`'s route `on` at `at`.
fn shared(
    device: &Device,
    endpoint: &EndpointId,
    peer: &TransportIdentity,
    on: &EndpointId,
    at: u64,
) {
    device
        .open(StoreOptions::default())
        .handle_speaking_as(endpoint.clone())
        .mark_card_shared(peer, on, at)
        .expect("marked");
}

/// `endpoint`'s contacts' names, sorted.
fn contacts_of(device: &Device, endpoint: &EndpointId) -> Vec<String> {
    let mut names: Vec<String> = device
        .open(StoreOptions::default())
        .handle_speaking_as(endpoint.clone())
        .contacts()
        .expect("contacts")
        .into_iter()
        .map(|c| c.display_name)
        .collect();
    names.sort();
    names
}

fn records(device: &Device) -> Vec<(EndpointId, EndpointId, bool)> {
    device
        .open(StoreOptions::default())
        .replaces()
        .expect("the record reads")
        .into_iter()
        .map(|r| (r.old, r.new, r.carried))
        .collect()
}

fn card_name(device: &Device, endpoint: &EndpointId) -> Option<String> {
    device
        .open(StoreOptions::default())
        .own_card(endpoint)
        .expect("the card reads")
        .map(|c| c.name)
}

fn trusted(device: &Device, endpoint: &EndpointId) -> Vec<TransportIdentity> {
    device.log.with(|s| {
        s.trust
            .as_ref()
            .and_then(|t| t.get(endpoint))
            .map(|sets| sets.inbound.clone())
            .unwrap_or_default()
    })
}

fn trust_writes(device: &Device) -> usize {
    device.log.count(|s| matches!(s, Step::TrustSet(..)))
}

fn key_files(device: &Device) -> usize {
    std::fs::read_dir(device.paths.state_dir().join("endpoint-keys")).map_or(0, Iterator::count)
}

/// A state told that ends an act: anything but `Running` and
/// `ReplacedBySettling`.
fn ends(told: &IdentityTold) -> bool {
    match told {
        IdentityTold::Replace { state, .. } => !matches!(
            state,
            ReplaceState::Running | ReplaceState::ReplacedBySettling { .. }
        ),
        IdentityTold::Replaced { .. } | IdentityTold::ReplaceRefused { .. } => true,
        _ => false,
    }
}

/// A Replace of `identity` refused before step 1.
fn refused(identity: &EndpointId) -> IdentityTold {
    IdentityTold::ReplaceRefused {
        identity: identity.clone(),
        finishing: false,
    }
}

/// A Finish replacing of `identity` refused before its settle.
fn finish_refused(identity: &EndpointId) -> IdentityTold {
    IdentityTold::ReplaceRefused {
        identity: identity.clone(),
        finishing: true,
    }
}

/// Whether any press was refused.
fn any_refused(told: &[IdentityTold]) -> bool {
    told.iter()
        .any(|t| matches!(t, IdentityTold::ReplaceRefused { .. }))
}

/// Carry out `act` at `now`, then turn until it ends: everything told.
async fn act(roster: &mut Held, act: IdentityAct, now: u64) -> Vec<IdentityTold> {
    roster.change(act, now, now).await;
    let mut told = roster.take_change_told();
    for t in now + 1..now + 40 {
        if told.iter().any(ends) {
            break;
        }
        roster.turn(t).await;
        told.extend(roster.take_change_told());
    }
    told
}

fn replace(identity: &EndpointId, told: u64) -> IdentityAct {
    IdentityAct::Replace {
        identity: identity.clone(),
        told,
    }
}

fn finish(identity: &EndpointId, told: Option<u64>) -> IdentityAct {
    IdentityAct::FinishReplacing {
        identity: identity.clone(),
        told,
    }
}

/// The states told of `identity`, in order.
fn states(told: &[IdentityTold], identity: &EndpointId) -> Vec<ReplaceState> {
    told.iter()
        .filter_map(|t| match t {
            IdentityTold::Replace { identity: i, state } if i == identity => Some(state.clone()),
            _ => None,
        })
        .collect()
}

/// The new identity the told states or result name.
fn new_of(told: &[IdentityTold]) -> EndpointId {
    told.iter()
        .find_map(|t| match t {
            IdentityTold::Replaced { new, .. }
            | IdentityTold::Replace {
                state: ReplaceState::Unfinished { new, .. } | ReplaceState::NewKeyMissing { new },
                ..
            } => Some(new.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no new identity told: {told:?}"))
}

/// The scripted trust, set: what `Script::trust` holds.
#[expect(
    clippy::unnecessary_wraps,
    reason = "the script's field is an Option, unset answering as the trait's default"
)]
fn trust_of(entries: Vec<(EndpointId, Sets)>) -> Option<BTreeMap<EndpointId, Sets>> {
    Some(entries.into_iter().collect())
}

/// Replace confirmed on an added identity that is the default, trusts P
/// and Q, holds contacts A and B and shared its card in A's and B's
/// conversations: one new identity, registered, with the old card's name,
/// both contacts, P and Q trusted in that order, made the default; the
/// old identity removed by Remove's order with its record, its key and
/// its rows; the new one in front, `KeyReplaced` and the list of A and B,
/// the most recently shared first, titled from the copied contacts.
/// Mutations: the carry skipped -- no contact and no list; step 4 skipped
/// -- the remove is refused as the default's and no result is told.
#[tokio::test]
async fn an_added_identity_is_replaced_whole() {
    let device = Device::new(1);
    let a = device.added(0);
    let (p, q) = (peer(), peer());
    device.script(|s| s.trust = trust_of(vec![(a.clone(), Sets::own(&[p.clone(), q.clone()]))]));
    let (pa, pb) = (peer(), peer());
    let (ea, eb) = (endpoint_id("anna"), endpoint_id("bruno"));
    contact(&device, &a, &pa, &ea, "Anna");
    contact(&device, &a, &pb, &eb, "Bruno");
    shared(&device, &a, &pa, &ea, WALL - 10);
    shared(&device, &a, &pb, &eb, WALL + 10);
    let mut roster = device.roster(Some(a.clone()));
    started(&mut roster).await;

    let told = act(&mut roster, replace(&a, 2), 10).await;
    let new = new_of(&told);
    assert_eq!(states(&told, &a), [ReplaceState::Running], "{told:?}");
    assert!(told.contains(&IdentityTold::Replaced {
        new: new.clone(),
        old: a.clone()
    }));
    let list = told
        .iter()
        .find_map(|t| match t {
            IdentityTold::ShareAgain { new: n, rows } if n == &new => Some(rows.clone()),
            _ => None,
        })
        .expect("the list told");
    let routes: Vec<(TransportIdentity, EndpointId, Option<String>)> = list
        .into_iter()
        .map(|r| (r.peer, r.endpoint, r.title))
        .collect();
    assert_eq!(
        routes,
        [
            (pb.clone(), eb.clone(), Some("Bruno".to_owned())),
            (pa.clone(), ea.clone(), Some("Anna".to_owned())),
        ],
        "the most recently shared first, titled from the copy"
    );

    assert_ne!(new, a);
    assert!(device.key_file(&new), "the new key");
    assert!(!device.key_file(&a), "the old key taken");
    assert!(!device.rows_of(&a), "the old rows deleted");
    assert!(records(&device).is_empty(), "the record went with them");
    assert_eq!(card_name(&device, &new).as_deref(), Some("Added 0"));
    assert_eq!(contacts_of(&device, &new), ["Anna", "Bruno"]);
    assert_eq!(trusted(&device, &new), [p, q], "P then Q");
    let steps = device.log.steps();
    let at = |f: &dyn Fn(&Step) -> bool| steps.iter().position(f).expect("taken");
    let added = at(&|s| matches!(s, Step::Added { endpoint, .. } if endpoint == &new));
    let defaulted = at(&|s| *s == Step::Default(Some(new.clone())));
    let removed = at(&|s| matches!(s, Step::Removed { endpoint, .. } if endpoint == &a));
    assert!(added < defaulted && defaulted < removed, "{steps:?}");
    assert_eq!(
        device.log.count(|s| matches!(s, Step::Added { .. })),
        1,
        "one new identity"
    );
    assert_eq!(
        roster.held().cloned().collect::<Vec<_>>(),
        [human(), new.clone()]
    );
    assert_eq!(roster.front(), &new, "the new identity in front");
    assert_eq!(
        device
            .open(StoreOptions::default())
            .last_front()
            .expect("read"),
        Some(new),
        "where the next start opens it"
    );
}

/// The add answered `refused`: the record is discarded once the new key
/// path is emptied and the remove answered, and `Failed` is told, never
/// with a record left; the old identity is as it was and holds no second
/// identity. Mutation: `Unknown` told as `Failed` -- the next test's
/// state fails.
#[tokio::test]
async fn a_refused_add_ends_failed_with_no_record_left() {
    let device = Device::new(1);
    let a = device.added(0);
    device.script(|s| {
        s.adds.push_back(Reply::Now(Ok(EndpointAddChange::Refused {
            reason: EndpointAddRefusal::Exists,
            detail: String::new(),
        })));
    });
    let mut roster = device.roster(None);
    started(&mut roster).await;
    let told = act(&mut roster, replace(&a, 0), 10).await;
    assert_eq!(
        states(&told, &a),
        [ReplaceState::Running, ReplaceState::Failed]
    );
    assert!(records(&device).is_empty(), "no record left");
    assert_eq!(key_files(&device), 1, "the old key alone");
    assert!(
        device.key_file(&a) && device.rows_of(&a),
        "the old one as it was"
    );
    assert_eq!(roster.held().count(), 2, "no second identity held");
    assert_eq!(
        device.log.count(|s| matches!(s, Step::Removed { .. })),
        1,
        "the new id's remove"
    );
}

/// Any other answer of the add keeps the record and the new key, and is
/// `Unknown`, never `Failed`. Replace then settles the record with no
/// second key: the add sent again with the same key registers it, which
/// is `Unfinished`; Finish replacing completes it. Mutation: `Unknown`
/// told `Failed` -- the second state fails.
#[tokio::test]
async fn an_add_not_known_is_unknown_and_replace_settles_it_with_no_second_key() {
    let device = Device::new(1);
    let a = device.added(0);
    device.script(|s| {
        s.adds.push_back(Reply::Now(Err(TransportError::Internal)));
        s.trust = trust_of(Vec::new());
    });
    let mut roster = device.roster(None);
    started(&mut roster).await;
    let told = act(&mut roster, replace(&a, 0), 10).await;
    let kept = records(&device);
    assert_eq!(kept.len(), 1, "the record kept");
    let new = kept[0].1.clone();
    assert_eq!(
        states(&told, &a),
        [
            ReplaceState::Running,
            ReplaceState::Unknown { new: new.clone() }
        ],
        "the not-known state names the record's new identity"
    );
    assert!(device.key_file(&new), "its key kept");
    let keys = key_files(&device);

    let told = act(&mut roster, replace(&a, 0), 50).await;
    assert_eq!(
        states(&told, &a),
        [
            ReplaceState::Running,
            ReplaceState::Unfinished {
                new: new.clone(),
                trust_line: None
            }
        ]
    );
    assert_eq!(key_files(&device), keys, "no second key");
    assert_eq!(
        device
            .log
            .count(|s| matches!(s, Step::Added { endpoint, .. } if endpoint == &new)),
        2,
        "the same add, again"
    );
    let told = act(&mut roster, finish(&a, None), 100).await;
    assert!(
        told.contains(&IdentityTold::Replaced { new, old: a }),
        "{told:?}"
    );
}

/// More conversations match at the carry than the list holds and than
/// the count told: nothing of step 2 is written -- no list, no contact,
/// no trust -- and the step stops `Unfinished` with the new count told.
/// Finish replacing with no dialog asks first, again with nothing
/// written; with the count confirmed it writes the first 4,096 and
/// completes. Mutation: the carry given the count as told whatever --
/// `Grew` is not met and the list is written at the first try.
#[tokio::test]
async fn a_list_grown_past_the_count_told_writes_nothing_and_finish_with_the_new_count_writes() {
    let device = Device::new(1);
    let a = device.added(0);
    let p = peer();
    device.script(|s| {
        s.trust = trust_of(vec![(a.clone(), Sets::own(std::slice::from_ref(&p)))]);
    });
    contact(&device, &a, &p, &endpoint_id("anna"), "Anna");
    let over = SHARE_AGAIN_CAP + 1;
    {
        let mut sql = device.sql();
        let tx = sql.transaction().expect("a transaction");
        for n in 0..over {
            let mut key = [0_u8; 32];
            key[..8].copy_from_slice(&u64::try_from(n).expect("small").to_le_bytes());
            let endpoint = EndpointId::from_ed25519_public(&key);
            tx.execute(
                "INSERT INTO conversation_index
                     (conversation_id, local_endpoint_id, peer_id, endpoint_id, card_shared_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                rusqlite::params![
                    format!("test:{n}"),
                    a.as_str(),
                    p.as_str(),
                    endpoint.as_str(),
                    i64::try_from(n).expect("small")
                ],
            )
            .expect("a row");
        }
        tx.commit().expect("committed");
    }
    let matching = u64::try_from(over).expect("small");
    let mut roster = device.roster(None);
    started(&mut roster).await;

    let told = act(&mut roster, replace(&a, 0), 10).await;
    let new = new_of(&told);
    assert!(
        told.contains(&IdentityTold::FinishCount {
            identity: a.clone(),
            matching
        }),
        "{told:?}"
    );
    let nothing = |device: &Device| {
        assert!(contacts_of(device, &new).is_empty(), "no contact copied");
        assert!(
            device
                .open(StoreOptions::default())
                .share_again(&new)
                .expect("the list")
                .is_empty(),
            "no list"
        );
        assert_eq!(trust_writes(device), 0, "no trust written");
        assert!(!records(device)[0].2, "not carried");
    };
    nothing(&device);

    let told = act(&mut roster, finish(&a, None), 50).await;
    assert!(told.contains(&IdentityTold::FinishCount {
        identity: a.clone(),
        matching
    }));
    nothing(&device);

    let told = act(&mut roster, finish(&a, Some(matching)), 100).await;
    assert!(told.contains(&IdentityTold::Replaced {
        new: new.clone(),
        old: a
    }));
    assert_eq!(
        device
            .open(StoreOptions::default())
            .share_again(&new)
            .expect("the list")
            .len(),
        SHARE_AGAIN_CAP
    );
    assert_eq!(contacts_of(&device, &new), ["Anna"]);
}

/// The trust copy meets the row bound after P: the step stops
/// `Unfinished` with `KeyReplaceTrustFull` and its Remove line, another
/// added identity with its own set trusting someone; the new identity
/// holds P alone. Finish replacing with nothing freed ends the same way
/// and writes nothing more; once room is made it copies Q alone -- the
/// carried contacts are not copied again -- and completes. Mutations:
/// the line read from no others -- `Outside`; the carry run again on
/// Finish -- refused as written, so Finish never completes.
#[tokio::test]
#[expect(
    clippy::many_single_char_names,
    reason = "P, Q and W as the design's acceptance names them"
)]
async fn a_copy_at_the_row_bound_is_unfinished_with_its_line_and_finish_resumes_it() {
    let device = Device::new(2);
    let (a, w) = (device.added(0), device.added(1));
    let (p, q, r) = (peer(), peer(), peer());
    device.script(|s| {
        s.trust = trust_of(vec![
            (a.clone(), Sets::own(&[p.clone(), q.clone()])),
            (w.clone(), Sets::own(std::slice::from_ref(&r))),
        ]);
        s.trust_room = Some(1);
    });
    contact(&device, &a, &p, &endpoint_id("anna"), "Anna");
    let mut roster = device.roster(None);
    started(&mut roster).await;

    let told = act(&mut roster, replace(&a, 0), 10).await;
    let new = new_of(&told);
    let full = ReplaceState::Unfinished {
        new: new.clone(),
        trust_line: Some(TrustLine::Full { remove_line: true }),
    };
    assert_eq!(states(&told, &a), [ReplaceState::Running, full.clone()]);
    assert_eq!(
        trusted(&device, &new),
        std::slice::from_ref(&p),
        "P and no other"
    );
    assert_eq!(contacts_of(&device, &new), ["Anna"]);

    let writes = trust_writes(&device);
    let told = act(&mut roster, finish(&a, None), 50).await;
    assert_eq!(states(&told, &a), [ReplaceState::Running, full]);
    assert_eq!(trust_writes(&device), writes + 1, "Q tried once more");
    assert_eq!(trusted(&device, &new), std::slice::from_ref(&p));

    device.script(|s| s.trust_room = None);
    let told = act(&mut roster, finish(&a, None), 100).await;
    assert!(told.contains(&IdentityTold::Replaced {
        new: new.clone(),
        old: a
    }));
    assert_eq!(trusted(&device, &new), [p.clone(), q], "P and Q once each");
    assert_eq!(
        device
            .log
            .count(|s| matches!(s, Step::TrustSet(e, peer) if e == &new && peer == &p)),
        1,
        "P not written twice"
    );
    assert_eq!(
        contacts_of(&device, &new),
        ["Anna"],
        "the copy not made twice"
    );
}

/// The new identity's key file deleted while unfinished: Finish replacing
/// ends `NewKeyMissing` with nothing written -- no store row, no trust,
/// nothing asked of the device. Mutation: the key check dropped -- the
/// settle's list is asked.
#[tokio::test]
async fn finish_with_the_new_key_missing_ends_there_with_nothing_written() {
    let device = Device::new(1);
    let a = device.added(0);
    let p = peer();
    device.script(|s| {
        s.trust = trust_of(vec![(a.clone(), Sets::own(std::slice::from_ref(&p)))]);
        s.trust_room = Some(0);
    });
    let mut roster = device.roster(None);
    started(&mut roster).await;
    let told = act(&mut roster, replace(&a, 0), 10).await;
    let new = new_of(&told);
    std::fs::remove_file(identity_key::key_path(&device.paths, &new)).expect("deleted");
    device.script(|s| s.trust_room = None);
    let steps = device.log.steps().len();
    let before = records(&device);

    let told = act(&mut roster, finish(&a, None), 50).await;
    assert_eq!(
        states(&told, &a),
        [ReplaceState::NewKeyMissing { new: new.clone() }]
    );
    assert_eq!(device.log.steps().len(), steps, "nothing asked");
    assert_eq!(records(&device), before);
    assert!(trusted(&device, &new).is_empty());
}

/// Step 5's administrative remove refused after the rows' delete: the
/// result is told -- the new identity in front, `KeyReplaced` and the
/// list -- and then Remove's own unfinished state on the old identity,
/// never a replace state (Q1); no record is left. Mutation: the result
/// left out on that end -- `Replaced` is missing.
#[tokio::test]
async fn step_5_stopped_after_its_rows_tells_the_result_then_removes_state() {
    let device = Device::new(1);
    let a = device.added(0);
    device.script(|s| {
        s.trust = trust_of(Vec::new());
        s.removes
            .push_back(Reply::Now(Ok(EndpointRemoveChange::Refused {
                reason: EndpointRemoveRefusal::Authored,
                detail: String::new(),
            })));
    });
    let mut roster = device.roster(None);
    started(&mut roster).await;
    let told = act(&mut roster, replace(&a, 0), 10).await;
    let new = new_of(&told);
    let replaced = told
        .iter()
        .position(|t| matches!(t, IdentityTold::Replaced { .. }))
        .expect("the result");
    let unfinished = told
        .iter()
        .position(|t| {
            *t == IdentityTold::RemoveEnded {
                identity: a.clone(),
                ending: RemoveEnding::UnfinishedRows,
            }
        })
        .expect("Remove's own state");
    assert!(replaced < unfinished, "{told:?}");
    assert_eq!(states(&told, &a), [ReplaceState::Running]);
    assert!(records(&device).is_empty());
    assert!(!device.rows_of(&a));
    assert_eq!(roster.front(), &new);
}

/// Replace is refused with nothing touched on the first identity of a
/// roster that does not replace it (Android's),
/// on the new identity of a record, while a Remove runs, and while
/// another replacement runs; a Remove pressed while a replacement runs
/// is refused. Mutations: each guard dropped -- the first identity mints
/// a key; the Remove's key is taken.
#[tokio::test]
async fn replace_is_refused_on_the_first_identity_and_while_a_remove_runs() {
    let device = Device::new(2);
    let (a, b) = (device.added(0), device.added(1));
    device.script(|s| s.removes.push_back(Reply::Holds));
    let mut roster = device.roster(None);
    started(&mut roster).await;

    let told = act(&mut roster, replace(&human(), 0), 10).await;
    assert_eq!(told, [refused(&human())]);
    assert_eq!(key_files(&device), 2, "no key minted");

    roster.change(IdentityAct::Remove(b.clone()), 20, 20).await;
    let _ = roster.take_change_told();
    let told = act(&mut roster, replace(&a, 0), 21).await;
    assert_eq!(told, [refused(&a)]);
    assert!(records(&device).is_empty());

    let device = Device::new(2);
    let (a, b) = (device.added(0), device.added(1));
    device.script(|s| s.adds.push_back(Reply::Holds));
    let mut roster = device.roster(None);
    started(&mut roster).await;
    roster.change(replace(&a, 0), 10, 10).await;
    let _ = roster.take_change_told();
    roster.change(IdentityAct::Remove(b.clone()), 11, 11).await;
    assert_eq!(
        roster.take_change_told(),
        [IdentityTold::RemoveEnded {
            identity: b.clone(),
            ending: RemoveEnding::Refused
        }]
    );
    assert!(device.key_file(&b), "its key at its path");
    let told = act(&mut roster, replace(&b, 0), 12).await;
    assert_eq!(told[0], refused(&b));
    let new = records(&device)[0].1.clone();
    let told = act(&mut roster, replace(&new, 0), 13).await;
    assert_eq!(told[0], refused(&new));
}

/// Replace and then Finish replacing pressed on `identity` at `now`: each
/// refused, and told with the action it refused (identity-key §5.4,
/// "Refused before step 1": `KeyReplaceRefused` has one form for each),
/// with no key minted and no add sent.
async fn refused_both(device: &Device, roster: &mut Held, identity: &EndpointId, now: u64) {
    let keys = key_files(device);
    let adds = device.log.count(|s| matches!(s, Step::Added { .. }));
    let refusals = |told: &[IdentityTold]| -> Vec<IdentityTold> {
        told.iter()
            .filter(|t| matches!(t, IdentityTold::ReplaceRefused { .. }))
            .cloned()
            .collect()
    };
    let told = act(roster, replace(identity, 0), now).await;
    assert_eq!(refusals(&told), [refused(identity)], "Replace: {told:?}");
    let told = act(roster, finish(identity, None), now + 50).await;
    assert_eq!(
        refusals(&told),
        [finish_refused(identity)],
        "Finish replacing: {told:?}"
    );
    assert_eq!(key_files(device), keys, "no key minted");
    assert_eq!(
        device.log.count(|s| matches!(s, Step::Added { .. })),
        adds,
        "no add sent"
    );
}

/// The refusal names the action refused, Replace or Finish replacing, for
/// each cause a test reaches: a degraded store, `replaces` records that
/// cannot be read, another replacement running, a Remove running, the
/// first identity on a roster that does not replace it, and the new
/// identity of a record. A press the model did not ask -- none of these
/// pages offers it -- is answered the same way. Mutation: `finishing`
/// told false from Finish replacing's guard -- every Finish replacing
/// case fails; each cause's guard dropped from `replace_refused` -- that
/// case mints a key or starts a settle.
#[tokio::test]
async fn a_refusal_names_the_action_refused() {
    // The store degraded.
    let device = Device::new(1);
    let a = device.added(0);
    let tight = device.open(StoreOptions { max_pages: Some(1) });
    let mut roster = device.roster_with(tight, None, Arc::new(FilesystemCustody));
    started(&mut roster).await;
    refused_both(&device, &mut roster, &a, 10).await;
    assert!(records(&device).is_empty(), "no record written");

    // The `replaces` records cannot be read: the table hidden by a second
    // connection.
    let device = Device::new(1);
    let a = device.added(0);
    let mut roster = device.roster(None);
    started(&mut roster).await;
    let hide = |sql: &str| {
        device.sql().execute_batch(sql).expect("the table renamed");
    };
    hide("ALTER TABLE replaces RENAME TO replaces_hidden;");
    refused_both(&device, &mut roster, &a, 10).await;
    hide("ALTER TABLE replaces_hidden RENAME TO replaces;");
    assert!(records(&device).is_empty(), "no record written");

    // Another replacement running: `a`'s add held.
    let device = Device::new(2);
    let (a, b) = (device.added(0), device.added(1));
    device.script(|s| s.adds.push_back(Reply::Holds));
    let mut roster = device.roster(None);
    started(&mut roster).await;
    roster.change(replace(&a, 0), 10, 10).await;
    let _ = roster.take_change_told();
    refused_both(&device, &mut roster, &b, 11).await;

    // A Remove running: `b`'s remove held.
    let device = Device::new(2);
    let (a, b) = (device.added(0), device.added(1));
    device.script(|s| s.removes.push_back(Reply::Holds));
    let mut roster = device.roster(None);
    started(&mut roster).await;
    roster.change(IdentityAct::Remove(b.clone()), 10, 10).await;
    let _ = roster.take_change_told();
    refused_both(&device, &mut roster, &a, 11).await;
    assert!(records(&device).is_empty(), "no record written");

    // No page offers the action: the first identity on a roster that
    // does not replace it, and the new identity of a record.
    let device = Device::new(2);
    let (a, b) = (device.added(0), device.added(1));
    device
        .open(StoreOptions::default())
        .write_replaces(&a, &b)
        .expect("a record");
    let mut roster = device.roster(None);
    started(&mut roster).await;
    refused_both(&device, &mut roster, &human(), 10).await;
    refused_both(&device, &mut roster, &b, 200).await;
    assert_eq!(records(&device).len(), 1, "the record alone");
}

/// A record left ahead -- the key sealed, the add never answered -- with
/// `a`'s key path emptied, and `a` held: the record, the new key and
/// `a`'s rows as each case leaves them.
fn left_ahead(device: &Device, a: &EndpointId, sealed: bool) -> EndpointId {
    let new = if sealed {
        identity_key::create(&device.paths, &FilesystemCustody)
            .expect("a key")
            .endpoint()
            .clone()
    } else {
        endpoint_id("never-sealed")
    };
    device
        .open(StoreOptions::default())
        .write_replaces(a, &new)
        .expect("a record");
    std::fs::remove_file(identity_key::key_path(&device.paths, a)).expect("a's key gone");
    new
}

/// j190 (i): the list lacks both the old and the new identity, the old
/// one's key path is empty: nothing of the old identity is deleted and
/// the record stays; the record is settled -- its add sent again.
/// Mutation: the wait dropped -- the old identity's rows are deleted.
#[tokio::test]
async fn the_rule_waits_on_an_old_identity_while_the_list_lacks_its_new_one() {
    let device = Device::new(1);
    let a = device.added(0);
    let new = left_ahead(&device, &a, true);
    device.script(|s| {
        s.listed = vec![view(&human())];
        s.adds.push_back(Reply::Now(Err(TransportError::Internal)));
    });
    let mut roster = device.roster(None).cleaning();
    started(&mut roster).await;
    for now in 3..8 {
        roster.turn(now).await;
    }
    assert!(device.rows_of(&a), "the old identity's rows wait");
    assert_eq!(records(&device), [(a.clone(), new.clone(), false)]);
    assert!(device.key_file(&new));
    assert!(
        device
            .log
            .count(|s| matches!(s, Step::Added { endpoint, .. } if endpoint == &new))
            >= 1,
        "the record settled: its add sent again"
    );
    assert!(!roster.take_change_told().contains(&IdentityTold::Left(a)));
}

/// j190 (ii): the list holds the new identity and lacks the old one,
/// whose key path is empty: the old identity's rows go, and the record
/// with them. Mutation: the rule held back whenever a record names the
/// old identity -- the rows stay.
#[tokio::test]
async fn the_rule_takes_an_old_identity_and_its_record_once_the_list_holds_the_new_one() {
    let device = Device::new(1);
    let a = device.added(0);
    let new = left_ahead(&device, &a, true);
    device.script(|s| s.listed = vec![view(&human()), view(&new)]);
    let mut roster = device.roster(None).cleaning();
    started(&mut roster).await;
    for now in 3..8 {
        roster.turn(now).await;
    }
    assert!(!device.rows_of(&a), "the old identity's rows went");
    assert!(records(&device).is_empty(), "the record with them");
    assert!(roster.take_change_told().contains(&IdentityTold::Left(a)));
}

/// j190 (iii): the new identity listed with its key missing holds the
/// rule back on nothing: the old identity, unlisted with its key path
/// empty, goes with the record. Mutation: the rule waiting while the new
/// identity's key is missing -- the rows stay.
#[tokio::test]
async fn a_new_identity_listed_with_its_key_missing_holds_no_rule_back() {
    let device = Device::new(1);
    let a = device.added(0);
    let new = left_ahead(&device, &a, false);
    device.script(|s| s.listed = vec![view(&human()), view(&new)]);
    let mut roster = device.roster(None).cleaning();
    started(&mut roster).await;
    for now in 3..8 {
        roster.turn(now).await;
    }
    assert!(!device.rows_of(&a), "the old identity's rows went");
    assert!(records(&device).is_empty());
}

/// An old identity the endpoint overlay lacks is not held at start, yet
/// it has rows and a record naming a new identity the list lacks too: the
/// rule owes it a settle (j190), and the settle runs though no side holds
/// it -- the add sent once, its alias chosen from the old card's name in
/// the store -- and its outcome is applied with no model row for it.
/// Refused for a key never sealed, the record goes and the next list's
/// rule takes the old identity's rows; added, the new identity is held
/// and, once the list holds it, the rule takes the old identity's rows
/// and the record with them. Mutation: the owed settle started only for
/// a held identity (the build before) -- no add is ever sent, and the
/// old identity's rows and its record stay.
#[tokio::test]
async fn an_owed_settle_runs_for_an_old_identity_not_held() {
    use interweave_human_app_core::AddAct;
    let unheld = |sealed: bool| {
        let device = Device::new(0);
        let old = endpoint_id("unheld-old");
        let new = if sealed {
            identity_key::create(&device.paths, &FilesystemCustody)
                .expect("a key")
                .endpoint()
                .clone()
        } else {
            endpoint_id("never-sealed")
        };
        let mut store = device.open(StoreOptions::default());
        store
            .set_own_card(
                &OwnCard {
                    endpoint: old.clone(),
                    name: "Old one".to_owned(),
                    surname: None,
                    photo: None,
                    person_saved: true,
                },
                WALL,
            )
            .expect("a card");
        store.write_replaces(&old, &new).expect("a record");
        device.script(|s| s.listed = vec![view(&human())]);
        (device, old, new)
    };
    let adds = |device: &Device, new: &EndpointId| {
        device.log.with(|s| {
            s.steps
                .iter()
                .filter_map(|step| match step {
                    Step::Added { endpoint, alias } if endpoint == new => Some(alias.clone()),
                    _ => None,
                })
                .collect::<Vec<_>>()
        })
    };

    // Never sealed: the add is refused for the missing key.
    let (device, old, new) = unheld(false);
    let mut roster = device.roster(None).cleaning();
    started(&mut roster).await;
    for now in 3..8 {
        roster.turn(now).await;
    }
    assert!(!roster.held().any(|e| e == &old), "never held");
    assert_eq!(adds(&device, &new), ["old-one"], "sent once, as named");
    assert!(
        roster.take_change_told().contains(&IdentityTold::Replace {
            identity: old.clone(),
            state: ReplaceState::Failed
        }),
        "the outcome told"
    );
    assert!(records(&device).is_empty(), "the record discarded");
    roster.add(AddAct::ListOpened, 8);
    for now in 9..12 {
        roster.turn(now).await;
    }
    assert!(!device.rows_of(&old), "the rule took the old rows");
    assert_eq!(adds(&device, &new).len(), 1, "never sent again");

    // Sealed: the add answers added.
    let (device, old, new) = unheld(true);
    let mut roster = device.roster(None).cleaning();
    started(&mut roster).await;
    for now in 3..8 {
        roster.turn(now).await;
    }
    assert_eq!(adds(&device, &new), ["old-one"]);
    assert!(roster.held().any(|e| e == &new), "the new identity held");
    assert!(
        roster
            .take_change_told()
            .iter()
            .any(|t| matches!(t, IdentityTold::Replace {
                identity,
                state: ReplaceState::Unfinished { new: n, .. },
            } if identity == &old && n == &new)),
        "the outcome told"
    );
    device.script(|s| s.listed = vec![view(&human()), view(&new)]);
    roster.add(AddAct::ListOpened, 8);
    for now in 9..12 {
        roster.turn(now).await;
    }
    assert!(!device.rows_of(&old), "the rule took the old rows");
    assert!(records(&device).is_empty(), "and the record with them");
    assert_eq!(adds(&device, &new).len(), 1, "never sent again");
}

/// The new identity of a record, unlisted with its key path empty and
/// rows of its own, keeps its rows while the record names it (identity
/// key §9 item 38). Mutation: the exception dropped -- its rows go.
#[tokio::test]
async fn the_rule_takes_no_new_identity_a_record_names() {
    let device = Device::new(1);
    let a = device.added(0);
    let new = endpoint_id("never-sealed");
    let mut store = device.open(StoreOptions::default());
    store.write_replaces(&a, &new).expect("a record");
    store
        .set_own_card(
            &OwnCard {
                endpoint: new.clone(),
                name: "Kept".to_owned(),
                surname: None,
                photo: None,
                person_saved: true,
            },
            WALL,
        )
        .expect("a row of its own");
    drop(store);
    device.script(|s| {
        s.listed = vec![view(&human()), view(&a)];
        // The settle's add not known: the record stays, and no act runs
        // that names the new identity while the list is read.
        s.adds.push_back(Reply::Now(Err(TransportError::Internal)));
    });
    let mut roster = device.roster(None).cleaning();
    started(&mut roster).await;
    for now in 3..8 {
        roster.turn(now).await;
    }
    assert!(device.rows_of(&new), "its rows kept");
    assert_eq!(records(&device).len(), 1);
}

/// At the first turn a record left ahead is settled: its add sent again
/// registers the new identity, held at once, and `Unfinished` is told.
/// Finish replacing writes its card from the old card as it is then, and
/// completes; a card the new identity already has is never rewritten.
/// Mutation: the card written whether or not it has one -- the second
/// device's card reads the old name.
#[tokio::test]
async fn the_first_turn_settles_a_record_and_finish_writes_a_card_only_where_none_is() {
    for has_card in [false, true] {
        let device = Device::new(1);
        let a = device.added(0);
        let new = identity_key::create(&device.paths, &FilesystemCustody)
            .expect("a key")
            .endpoint()
            .clone();
        let mut store = device.open(StoreOptions::default());
        store.write_replaces(&a, &new).expect("a record");
        if has_card {
            store
                .set_own_card(
                    &OwnCard {
                        endpoint: new.clone(),
                        name: "Renamed".to_owned(),
                        surname: None,
                        photo: None,
                        person_saved: true,
                    },
                    WALL,
                )
                .expect("its card");
        }
        drop(store);
        device.script(|s| s.trust = trust_of(Vec::new()));
        let mut roster = device.roster(None);
        roster.turn(0).await;
        let mut told = roster.take_change_told();
        for now in 1..5 {
            roster.turn(now).await;
            told.extend(roster.take_change_told());
        }
        assert_eq!(
            states(&told, &a),
            [
                ReplaceState::Running,
                ReplaceState::Unfinished {
                    new: new.clone(),
                    trust_line: None
                }
            ],
            "has_card {has_card}"
        );
        assert!(roster.held().any(|e| e == &new), "held at once");
        let told = act(&mut roster, finish(&a, None), 10).await;
        assert!(told.contains(&IdentityTold::Replaced {
            new: new.clone(),
            old: a
        }));
        let expected = if has_card { "Renamed" } else { "Added 0" };
        assert_eq!(card_name(&device, &new).as_deref(), Some(expected));
    }
}

/// The new identity's card is the old one's name with the old one's
/// saved mark (contact-cards §5.7.6, "No name yet"; architect-cto's
/// ruling of 2026-12-16): an old card holding its label, never saved,
/// gives a new card that is no name yet though its text is not the new
/// identity's label; an old card the person saved gives a saved one.
/// Mutations (as run): `card_for` writing `person_saved: true` -- fails
/// on "never saved"; writing `false` -- fails on "saved".
#[tokio::test]
async fn the_new_card_carries_the_old_cards_saved_mark() {
    for saved in [false, true] {
        let what = if saved { "saved" } else { "never saved" };
        let device = Device::new(1);
        let a = device.added(0);
        let new = identity_key::create(&device.paths, &FilesystemCustody)
            .expect("a key")
            .endpoint()
            .clone();
        device
            .sql()
            .execute(
                "UPDATE own_cards SET name = endpoint_id, person_saved = ?2
                 WHERE endpoint_id = ?1",
                rusqlite::params![a.as_str(), saved],
            )
            .expect("the old card set by hand");
        device
            .open(StoreOptions::default())
            .write_replaces(&a, &new)
            .expect("a record");
        device.script(|s| s.trust = trust_of(Vec::new()));
        let mut roster = device.roster(None);
        for now in 0..5 {
            roster.turn(now).await;
        }
        let _ = act(&mut roster, finish(&a, None), 10).await;
        let card = device
            .open(StoreOptions::default())
            .own_card(&new)
            .expect("the card reads")
            .expect("a card written");
        assert_eq!(card.name, a.as_str(), "{what}: the old card's name");
        assert_eq!(card.person_saved, saved, "{what}");
    }
}

/// The dialog's counts: the Remove list's, and the conversations the list
/// would hold -- two shared and one with an own card row not yet Accepted
/// (Q4). After Replace, step 3 withdraws that row with no Undo, the
/// earlier Cancel of another card row restores nothing, and the list
/// holds the three routes by their latest time. Step 4's change refused
/// keeps the old identity here to be asked. Mutations: the pending routes
/// left out of the count -- 2; the withdrawal skipped -- no `Cancelled`;
/// the Undo kept -- the Restore succeeds.
#[tokio::test]
async fn step_3_withdraws_the_held_card_rows_and_lets_go_of_their_undo() {
    let device = Device::new(1);
    let a = device.added(0);
    device.script(|s| {
        s.trust = trust_of(Vec::new());
        s.defaults
            .push_back(Reply::Now(Err(TransportError::Internal)));
    });
    let (pa, pb) = (peer(), peer());
    let (ea, eb) = (endpoint_id("anna"), endpoint_id("bruno"));
    shared(&device, &a, &pa, &ea, WALL - 10);
    shared(&device, &a, &pb, &eb, WALL + 10);
    let mut roster = device.roster(Some(a.clone()));
    started(&mut roster).await;
    roster
        .side_mut(&a)
        .expect("held")
        .set_key_source(interweave_human_app_core::KeySource::new(
            device.paths.clone(),
            a.clone(),
            Box::new(FilesystemCustody),
        ));
    let route = |endpoint: EndpointId| ConversationKey::Direct {
        peer: device.peer.peer().clone(),
        endpoint: Some(endpoint),
    };
    let queued = |updates: Vec<(EndpointId, Vec<Update>)>| {
        updates
            .into_iter()
            .flat_map(|(_, u)| u)
            .find_map(|u| match u {
                Update::CardQueued { row, .. } => Some(row),
                _ => None,
            })
            .expect("queued")
    };
    device.node.inject_send(TransportError::Timeout);
    let held = queued(
        roster
            .execute(&a, Command::ShareCard(route(human())), 5)
            .await
            .expect("held"),
    );
    roster.turn(6).await;
    device.node.inject_send(TransportError::Timeout);
    let cancelled = queued(
        roster
            .execute(&a, Command::ShareCard(route(endpoint_id("other"))), 7)
            .await
            .expect("held"),
    );
    roster.turn(8).await;
    roster
        .execute(&a, Command::Cancel(cancelled), 9)
        .await
        .expect("held");

    roster
        .change(IdentityAct::ReplaceAsked(a.clone()), 10, 10)
        .await;
    let told = roster.take_change_told();
    assert!(
        told.contains(&IdentityTold::ReplaceCount {
            identity: a.clone(),
            matching: Some(3),
            pending: Some(true),
            joined: Some(false),
        }),
        "{told:?}"
    );
    assert!(
        told.iter()
            .any(|t| matches!(t, IdentityTold::RemoveCount { identity, .. } if identity == &a))
    );

    roster.change(replace(&a, 3), 11, 11).await;
    let mut withdrawn = Vec::new();
    let mut told = roster.take_change_told();
    // What step 3 told the model is routed at the turn after it, so one
    // turn runs whether or not the act ended in the press itself.
    for now in 12..30 {
        if now > 12 && told.iter().any(ends) {
            break;
        }
        for (e, updates) in roster.turn(now).await {
            if e == a {
                withdrawn.extend(updates);
            }
        }
        told.extend(roster.take_change_told());
    }
    let new = new_of(&told);
    assert!(
        withdrawn.contains(&Update::Cancelled {
            row: held,
            restorable: false
        }),
        "{withdrawn:?}"
    );
    let restored = roster
        .execute(&a, Command::Restore(cancelled), 40)
        .await
        .expect("held");
    assert!(
        restored.iter().flat_map(|(_, u)| u).any(|u| matches!(
            u,
            Update::Failed {
                why: Failure::NoSuchRow,
                ..
            }
        )),
        "{restored:?}"
    );
    let list = device
        .open(StoreOptions::default())
        .share_again(&new)
        .expect("the list");
    assert_eq!(
        list,
        [(pb, eb), (device.peer.peer().clone(), human()), (pa, ea)],
        "by the latest time"
    );
}

/// A surface that draws nothing and hands over the presses a test queues.
#[derive(Default)]
struct Pressed {
    batches: std::collections::VecDeque<Vec<interweave_human_ui_model::ViewEvent>>,
}

impl interweave_human_app_core::Surface for Pressed {
    fn render(&mut self, _model: &interweave_human_ui_model::UiModel) {}
    fn take_events(
        &mut self,
        _model: &interweave_human_ui_model::UiModel,
    ) -> Vec<interweave_human_ui_model::ViewEvent> {
        self.batches.pop_front().unwrap_or_default()
    }
}

struct NoOpener;

impl interweave_human_app_core::Opener for NoOpener {
    fn open(&mut self, _destination: &str) {}
    fn ask_network_access(&mut self) {}
    fn authenticate(&mut self) {}
}

/// Step 3 (identity-key §5.3) where the person's own Cancel took the old
/// identity's only own card row: no row is left to withdraw, so no
/// `Cancelled` goes out, and the model is told all the same that the
/// card rows' Undo was let go: the Cancel snackbar closes rather than
/// keep an Undo whose Restore would fail `NoSuchRow`. Mutations: the
/// telling dropped from `withdraw_own_cards` -- nothing told; the model
/// side applying it as nothing -- the snackbar stays up.
#[tokio::test]
async fn step_3_closes_a_card_rows_cancel_snackbar_with_no_row_left() {
    use interweave_human_app_core::ModelSide;
    use interweave_human_ui_model::{Intent, ViewEvent};
    /// What the turns routed to `a`, applied to its model and kept.
    fn apply(
        model: &mut ModelSide<Pressed, NoOpener>,
        told: &mut Vec<Update>,
        a: &EndpointId,
        routed: Vec<(EndpointId, Vec<Update>)>,
    ) {
        for (e, updates) in routed {
            if &e == a {
                for update in updates {
                    told.push(update.clone());
                    model.apply(update);
                }
            }
        }
    }
    let device = Device::new(1);
    let a = device.added(0);
    device.script(|s| s.trust = trust_of(Vec::new()));
    let mut roster = device.roster(None);
    started(&mut roster).await;
    roster
        .side_mut(&a)
        .expect("held")
        .set_key_source(interweave_human_app_core::KeySource::new(
            device.paths.clone(),
            a.clone(),
            Box::new(FilesystemCustody),
        ));
    let start = roster
        .start()
        .into_iter()
        .find(|(e, _)| e == &a)
        .expect("a's start")
        .1
        .expect("started");
    let mut model = ModelSide::new(Pressed::default(), NoOpener);
    model.apply(Update::Started(Box::new(start)));
    let mut a_told = Vec::new();

    let route = ConversationKey::Direct {
        peer: device.peer.peer().clone(),
        endpoint: Some(human()),
    };
    device.node.inject_send(TransportError::Timeout);
    let shared = roster
        .execute(&a, Command::ShareCard(route), 5)
        .await
        .expect("held");
    let row = shared
        .iter()
        .flat_map(|(_, u)| u)
        .find_map(|u| match u {
            Update::CardQueued { row, .. } => Some(*row),
            _ => None,
        })
        .expect("queued");
    apply(&mut model, &mut a_told, &a, shared);
    let turned = roster.turn(6).await;
    apply(&mut model, &mut a_told, &a, turned);
    model
        .surface_mut()
        .batches
        .push_back(vec![ViewEvent::Intent(Intent::Cancel(row))]);
    for command in model.turn() {
        let done = roster.execute(&a, command, 7).await.expect("held");
        apply(&mut model, &mut a_told, &a, done);
    }
    let up = model.model().snackbar().expect("the person's Cancel");
    assert!(up.undo, "with its Undo");

    roster.change(replace(&a, 1), 10, 10).await;
    let mut told = roster.take_change_told();
    let at = a_told.len();
    for now in 11..30 {
        if now > 11 && told.iter().any(ends) {
            break;
        }
        let turned = roster.turn(now).await;
        apply(&mut model, &mut a_told, &a, turned);
        told.extend(roster.take_change_told());
    }
    let step_3 = &a_told[at..];
    assert!(
        step_3.contains(&Update::CardUndosWithdrawn),
        "told: {step_3:?}"
    );
    assert!(
        !step_3.iter().any(|u| matches!(u, Update::Cancelled { .. })),
        "no row left to withdraw: {step_3:?}"
    );
    assert_eq!(model.model().snackbar(), None, "closed with its Undo");
}

/// The records with their second mark.
fn marks(device: &Device) -> Vec<(EndpointId, EndpointId, bool)> {
    device
        .open(StoreOptions::default())
        .replaces()
        .expect("the record reads")
        .into_iter()
        .map(|r| (r.old, r.new, r.turned_off))
        .collect()
}

/// A record naming the first identity toward a new identity whose key
/// is sealed, its second mark set where `marked`.
fn first_record(device: &Device, marked: bool) -> EndpointId {
    let new = identity_key::create(&device.paths, &FilesystemCustody)
        .expect("a key")
        .endpoint()
        .clone();
    let mut store = device.open(StoreOptions::default());
    store.write_replaces(&human(), &new).expect("a record");
    if marked {
        store.mark_turned_off(&human()).expect("marked");
    }
    new
}

/// An endpoint list naming the first identity on or off, then `rest` on.
fn listed_first(on: bool, rest: &[EndpointId]) -> Vec<EndpointAdminView> {
    let mut first = view(&human());
    first.enabled = on;
    std::iter::once(first)
        .chain(rest.iter().map(view))
        .collect()
}

/// How many times the first identity's turning off was sent.
fn first_offs(device: &Device) -> usize {
    device.log.count(|s| *s == Step::Enabled(human(), false))
}

fn turn(identity: &EndpointId, on: bool) -> IdentityAct {
    IdentityAct::SetEnabled {
        identity: identity.clone(),
        on,
    }
}

/// Turn `roster` from `from` for `n` turns: everything told.
async fn turns(roster: &mut Held, from: u64, n: u64) -> Vec<IdentityTold> {
    let mut told = roster.take_change_told();
    for now in from..from + n {
        roster.turn(now).await;
        told.extend(roster.take_change_told());
    }
    told
}

/// Identity-key §5.3 step 5 for the first identity, the default, with
/// contact Anna: step 4 makes the new identity the default and step 5
/// sends `set_enabled(first, false)` after it; while that answer is held
/// the record's second mark is unset and no result is told; answered,
/// the mark is set, the record kept, the first identity's rows and its
/// contact intact and never removed, the new identity in front and the
/// next start's, `Replaced` told and then `ReplacedBy`, with no
/// `EnabledEnded` of a Turn the person did not ask. Mutations: step 5's
/// Remove arm chosen for the first -- Remove refuses it, unfinished; the
/// mark written before the answer -- the held assertion fails.
#[tokio::test]
async fn replacing_the_first_turns_it_off_marks_and_keeps_the_record() {
    let device = Device::new(1);
    let a = device.added(0);
    contact(&device, &human(), &peer(), &endpoint_id("anna"), "Anna");
    let gate = Arc::new(AtomicBool::new(false));
    device.script(|s| {
        s.trust = trust_of(Vec::new());
        s.enables
            .push_back(Reply::Gated(Arc::clone(&gate), Ok(None)));
    });
    let mut roster = device.roster(Some(human())).replacing_first();
    started(&mut roster).await;
    roster.change(replace(&human(), 0), 10, 10).await;
    let mut told = roster.take_change_told();
    for now in 11..40 {
        if first_offs(&device) == 1 {
            break;
        }
        roster.turn(now).await;
        told.extend(roster.take_change_told());
    }
    assert_eq!(first_offs(&device), 1, "{told:?}");
    told.extend(turns(&mut roster, 40, 5).await);
    let new = records(&device)[0].1.clone();
    assert_eq!(
        marks(&device),
        [(human(), new.clone(), false)],
        "no mark while the answer is held"
    );
    assert!(
        !told
            .iter()
            .any(|t| matches!(t, IdentityTold::Replaced { .. })),
        "{told:?}"
    );

    gate.store(true, Ordering::SeqCst);
    told.extend(turns(&mut roster, 45, 5).await);
    assert_eq!(
        states(&told, &human()),
        [
            ReplaceState::Running,
            ReplaceState::ReplacedBy { new: new.clone() }
        ],
        "{told:?}"
    );
    let replaced = told
        .iter()
        .position(|t| {
            *t == IdentityTold::Replaced {
                new: new.clone(),
                old: human(),
            }
        })
        .expect("the result");
    let by = told
        .iter()
        .position(|t| {
            matches!(
                t,
                IdentityTold::Replace {
                    state: ReplaceState::ReplacedBy { .. },
                    ..
                }
            )
        })
        .expect("replaced by");
    assert!(replaced < by, "{told:?}");
    assert!(
        !told
            .iter()
            .any(|t| matches!(t, IdentityTold::EnabledEnded { .. })),
        "no Turn the person asked"
    );
    assert_eq!(marks(&device), [(human(), new.clone(), true)]);
    assert!(device.rows_of(&human()), "the first identity's rows kept");
    assert_eq!(contacts_of(&device, &human()), ["Anna"]);
    assert_eq!(contacts_of(&device, &new), ["Anna"]);
    let steps = device.log.steps();
    let at = |f: &dyn Fn(&Step) -> bool| steps.iter().position(f).expect("taken");
    let defaulted = at(&|s| *s == Step::Default(Some(new.clone())));
    let off = at(&|s| *s == Step::Enabled(human(), false));
    assert!(defaulted < off, "{steps:?}");
    assert_eq!(
        device
            .log
            .count(|s| matches!(s, Step::Removed { endpoint, .. } if endpoint == &human())),
        0,
        "never removed"
    );
    assert_eq!(
        roster.held().cloned().collect::<Vec<_>>(),
        [human(), a, new.clone()]
    );
    assert_eq!(roster.front(), &new);
    assert_eq!(
        device
            .open(StoreOptions::default())
            .last_front()
            .expect("read"),
        Some(new)
    );
}

/// ADR-0067 A 2026-12-04: a third identity C the default before Replace
/// stays the default -- no change of the default is sent -- and the
/// first identity is still turned off and marked. Mutation: step 4 run
/// whatever the default -- a `set_default` is sent.
#[tokio::test]
async fn a_third_identity_stays_the_default_and_the_first_is_still_turned_off() {
    let device = Device::new(1);
    let c = device.added(0);
    device.script(|s| s.trust = trust_of(Vec::new()));
    let mut roster = device.roster(Some(c)).replacing_first();
    started(&mut roster).await;
    let told = act(&mut roster, replace(&human(), 0), 10).await;
    let new = new_of(&told);
    assert!(
        states(&told, &human()).contains(&ReplaceState::ReplacedBy { new: new.clone() }),
        "{told:?}"
    );
    assert_eq!(device.log.count(|s| matches!(s, Step::Default(_))), 0);
    assert_eq!(first_offs(&device), 1);
    assert_eq!(marks(&device), [(human(), new, true)]);
}

/// A turning off refused (`InvalidArgument`), or not known (another
/// error, the list read back failing), leaves the replacement
/// unfinished with the mark unset and no result. Mutation: the mark
/// written on any end -- the mark reads set.
#[tokio::test]
async fn a_turning_off_refused_or_not_known_leaves_it_unfinished_and_unmarked() {
    for known in [true, false] {
        let device = Device::new(1);
        device.script(|s| {
            s.trust = trust_of(Vec::new());
            if known {
                s.enables
                    .push_back(Reply::Now(Err(TransportError::InvalidArgument)));
            } else {
                s.enables
                    .push_back(Reply::Now(Err(TransportError::Internal)));
                s.lists.push_back(Reply::Now(Err(TransportError::Internal)));
            }
        });
        let mut roster = device.roster(Some(human())).replacing_first();
        started(&mut roster).await;
        let told = act(&mut roster, replace(&human(), 0), 10).await;
        let new = records(&device)[0].1.clone();
        assert_eq!(first_offs(&device), 1, "known {known}");
        assert_eq!(
            states(&told, &human()).last(),
            Some(&ReplaceState::Unfinished {
                new: new.clone(),
                trust_line: None
            }),
            "known {known}: {told:?}"
        );
        assert_eq!(marks(&device), [(human(), new, false)], "known {known}");
        assert!(
            !told
                .iter()
                .any(|t| matches!(t, IdentityTold::Replaced { .. })),
            "known {known}"
        );
    }
}

/// Finish replacing of the first identity by its three cases (§5.3):
/// found on with the mark set, a finished replacement -- refused, no
/// `set_enabled` sent; on with the mark unset -- step 5 turns it off and
/// marks; off with the mark unset -- `set_enabled(false)` is sent all
/// the same and the mark set. Mutations: the marked record's refusal
/// dropped -- the first case is not refused; the call skipped where the
/// list shows the first off -- the third case sends none.
#[tokio::test]
async fn finish_of_the_first_by_its_three_cases() {
    let device = Device::new(1);
    let a = device.added(0);
    let new = first_record(&device, true);
    device.script(|s| {
        s.trust = trust_of(Vec::new());
        s.listed = listed_first(true, &[a.clone(), new.clone()]);
    });
    let mut roster = device.roster(Some(a)).replacing_first().cleaning();
    started(&mut roster).await;
    let _ = turns(&mut roster, 3, 3).await;
    let told = act(&mut roster, finish(&human(), None), 10).await;
    assert!(told.contains(&finish_refused(&human())), "{told:?}");
    assert_eq!(first_offs(&device), 0, "nothing sent");
    assert_eq!(marks(&device), [(human(), new, true)]);

    for on in [true, false] {
        let device = Device::new(1);
        let a = device.added(0);
        let new = first_record(&device, false);
        device.script(|s| {
            s.trust = trust_of(Vec::new());
            s.listed = listed_first(on, &[a.clone(), new.clone()]);
        });
        let mut roster = device.roster(Some(a)).replacing_first().cleaning();
        started(&mut roster).await;
        let told = turns(&mut roster, 3, 5).await;
        assert_eq!(
            states(&told, &human()).last(),
            Some(&ReplaceState::Unfinished {
                new: new.clone(),
                trust_line: None
            }),
            "on {on}: {told:?}"
        );
        let told = act(&mut roster, finish(&human(), None), 10).await;
        assert!(
            told.contains(&IdentityTold::Replaced {
                new: new.clone(),
                old: human()
            }),
            "on {on}: {told:?}"
        );
        assert_eq!(first_offs(&device), 1, "on {on}");
        assert_eq!(marks(&device), [(human(), new, true)], "on {on}");
    }
}

/// No second replacement of the first identity while a marked record
/// names it, on or off: Replace and Finish replacing are refused, no key
/// is minted, the record is as it was. An unmarked one settles its record
/// and mints none either. Mutation: the marked record's refusal dropped
/// -- Replace settles, and the told state is not a refusal.
#[tokio::test]
async fn no_second_replacement_of_the_first_while_a_record_names_it() {
    for on in [true, false] {
        let device = Device::new(1);
        let a = device.added(0);
        let new = first_record(&device, true);
        device.script(|s| {
            s.trust = trust_of(Vec::new());
            s.listed = listed_first(on, &[a.clone(), new.clone()]);
        });
        let mut roster = device.roster(Some(a)).replacing_first().cleaning();
        started(&mut roster).await;
        let _ = turns(&mut roster, 3, 3).await;
        for (asked, answer) in [
            (replace(&human(), 0), refused(&human())),
            (finish(&human(), None), finish_refused(&human())),
        ] {
            let told = act(&mut roster, asked, 10).await;
            assert!(told.contains(&answer), "on {on}: {told:?}");
        }
        assert_eq!(key_files(&device), 2, "on {on}: no key minted");
        assert_eq!(marks(&device), [(human(), new, true)], "on {on}");
        assert_eq!(
            device.log.count(|s| matches!(s, Step::Added { .. })),
            0,
            "on {on}"
        );
    }

    let device = Device::new(1);
    let a = device.added(0);
    let new = first_record(&device, false);
    device.script(|s| s.trust = trust_of(Vec::new()));
    let mut roster = device.roster(Some(a)).replacing_first();
    started(&mut roster).await;
    let _ = turns(&mut roster, 3, 3).await;
    let _ = act(&mut roster, replace(&human(), 0), 10).await;
    assert_eq!(key_files(&device), 2, "no second key");
    assert_eq!(marks(&device), [(human(), new, false)]);
}

/// The record stays through the first identity's Turn on, which the mark
/// allows and which writes nothing to the store, and goes with the new
/// identity's Remove, after which the first identity is told `Offered`.
/// Mutation: a Turn on refused whenever a record names the first -- not
/// `Done`.
#[tokio::test]
async fn the_record_stays_through_turn_on_and_goes_with_the_new_identitys_remove() {
    let device = Device::new(1);
    let a = device.added(0);
    device.script(|s| s.trust = trust_of(Vec::new()));
    let mut roster = device.roster(Some(a)).replacing_first();
    started(&mut roster).await;
    let told = act(&mut roster, replace(&human(), 0), 10).await;
    let new = new_of(&told);

    roster.change(turn(&human(), true), 30, 30).await;
    let told = turns(&mut roster, 31, 3).await;
    assert!(
        told.contains(&IdentityTold::EnabledEnded {
            identity: human(),
            on: true,
            ending: DefaultEnding::Done
        }),
        "{told:?}"
    );
    assert_eq!(marks(&device), [(human(), new.clone(), true)]);

    roster
        .change(IdentityAct::Remove(new.clone()), 40, 40)
        .await;
    let told = turns(&mut roster, 41, 5).await;
    assert!(
        told.contains(&IdentityTold::RemoveEnded {
            identity: new,
            ending: RemoveEnding::Done
        }),
        "{told:?}"
    );
    assert!(marks(&device).is_empty(), "the record went with it");
    assert_eq!(states(&told, &human()), [ReplaceState::Offered]);
}

/// No Turn on of the first identity while a record names it with the
/// mark unset (`STATE.md`, A 2026-12-03): refused, nothing sent.
/// Mutation: that guard dropped -- `set_enabled(first, true)` is sent.
#[tokio::test]
async fn no_turn_on_of_the_first_while_its_record_is_unmarked() {
    let device = Device::new(1);
    let a = device.added(0);
    let new = first_record(&device, false);
    device.script(|s| s.trust = trust_of(Vec::new()));
    let mut roster = device.roster(Some(a)).replacing_first();
    started(&mut roster).await;
    let told = turns(&mut roster, 3, 3).await;
    assert_eq!(
        states(&told, &human()).last(),
        Some(&ReplaceState::Unfinished {
            new,
            trust_line: None
        }),
        "the settle ended: {told:?}"
    );
    roster.change(turn(&human(), true), 10, 10).await;
    assert!(
        roster
            .take_change_told()
            .contains(&IdentityTold::EnabledEnded {
                identity: human(),
                on: true,
                ending: DefaultEnding::Refused
            })
    );
    assert_eq!(device.log.count(|s| *s == Step::Enabled(human(), true)), 0);
}

/// A Turn running is no cause of refusal before step 1 (identity-key
/// §5.4, "Refused before step 1"): a Replace of an added identity while
/// the first identity's Turn off waits is taken up as before the first
/// identity could be replaced, and mints its key; the first identity's
/// own step 5 waits on a Turn by ending unfinished
/// (`a_replace_of_the_first_while_its_turn_waits_ends_unfinished_at_step_five`).
/// Mutation: the Turn made a cause again -- the Replace is refused and
/// mints nothing.
#[tokio::test]
async fn a_replace_is_taken_up_while_a_turn_runs() {
    let device = Device::new(1);
    let a = device.added(0);
    device.script(|s| s.enables.push_back(Reply::Holds));
    let mut roster = device.roster(Some(a.clone())).replacing_first();
    started(&mut roster).await;
    roster.change(turn(&human(), false), 10, 10).await;
    let _ = roster.take_change_told();
    assert_eq!(first_offs(&device), 1, "the Turn runs");
    let told = act(&mut roster, replace(&a, 0), 11).await;
    assert!(!any_refused(&told), "{told:?}");
    assert_eq!(key_files(&device), 2, "the new key minted");
}

/// Step 5 of the first identity's replacement is one change at a time:
/// while the person's Turn off of it waits, the replacement runs steps 1
/// to 3 and ends unfinished at step 5, the record kept unmarked and no
/// second turning off sent, so Finish replacing takes it up once the Turn
/// ends. Mutation: step 5's wait on a running Turn dropped -- a second
/// `set_enabled(false)` sent.
#[tokio::test]
async fn a_replace_of_the_first_while_its_turn_waits_ends_unfinished_at_step_five() {
    let device = Device::new(1);
    let a = device.added(0);
    device.script(|s| {
        s.trust = trust_of(Vec::new());
        s.enables.push_back(Reply::Holds);
    });
    let mut roster = device.roster(Some(a.clone())).replacing_first();
    started(&mut roster).await;
    roster.change(turn(&human(), false), 10, 10).await;
    let _ = roster.take_change_told();
    let told = act(&mut roster, replace(&human(), 0), 11).await;
    let new = records(&device)[0].1.clone();
    assert_eq!(
        states(&told, &human()).last(),
        Some(&ReplaceState::Unfinished {
            new: new.clone(),
            trust_line: None
        }),
        "{told:?}"
    );
    assert_eq!(first_offs(&device), 1, "only the person's Turn off");
    assert_eq!(marks(&device), [(human(), new, false)]);
}

/// While step 5 turns the first identity off, a Turn of another identity
/// and a Make default are refused, one change at a time; while step 1
/// runs, a Turn off of the first identity it names is refused. Mutations:
/// the replacement's change not counted -- `a`'s Turn on is sent; the
/// named identity not refused -- the first's Turn off is sent.
#[tokio::test]
async fn a_turn_or_make_default_is_refused_while_the_first_is_turned_off() {
    let device = Device::new(1);
    let a = device.added(0);
    device.script(|s| {
        s.trust = trust_of(Vec::new());
        s.enables.push_back(Reply::Holds);
    });
    let mut roster = device.roster(Some(human())).replacing_first();
    started(&mut roster).await;
    roster.change(replace(&human(), 0), 10, 10).await;
    for now in 11..40 {
        if first_offs(&device) == 1 {
            break;
        }
        roster.turn(now).await;
    }
    assert_eq!(first_offs(&device), 1, "step 5 runs");
    let _ = roster.take_change_told();
    roster.change(turn(&a, true), 50, 50).await;
    roster
        .change(IdentityAct::MakeDefault(a.clone()), 50, 50)
        .await;
    let told = roster.take_change_told();
    assert!(
        told.contains(&IdentityTold::EnabledEnded {
            identity: a.clone(),
            on: true,
            ending: DefaultEnding::Refused
        }),
        "{told:?}"
    );
    assert!(
        told.contains(&IdentityTold::DefaultEnded {
            to: a.clone(),
            ending: DefaultEnding::Refused
        }),
        "{told:?}"
    );
    assert_eq!(
        device.log.count(|s| *s == Step::Enabled(a.clone(), true)),
        0
    );
    assert_eq!(
        device.log.count(|s| *s == Step::Default(Some(a.clone()))),
        0
    );

    let device = Device::new(1);
    let a = device.added(0);
    device.script(|s| s.adds.push_back(Reply::Holds));
    let mut roster = device.roster(Some(a)).replacing_first();
    started(&mut roster).await;
    roster.change(replace(&human(), 0), 10, 10).await;
    let _ = turns(&mut roster, 11, 3).await;
    roster.change(turn(&human(), false), 20, 20).await;
    assert!(
        roster
            .take_change_told()
            .contains(&IdentityTold::EnabledEnded {
                identity: human(),
                on: false,
                ending: DefaultEnding::Refused
            })
    );
    assert_eq!(first_offs(&device), 0);
}

/// A marked record is told `ReplacedBy` from the store at the first
/// turn, with no call: no add, no list, no turning off. Mutation: the
/// marked record owed a settle like any -- an add is sent.
#[tokio::test]
async fn a_marked_record_is_told_replaced_by_at_the_first_turn_with_no_call() {
    let device = Device::new(0);
    let new = first_record(&device, true);
    let mut roster = device.roster(None).replacing_first();
    let told = turns(&mut roster, 0, 5).await;
    assert_eq!(
        states(&told, &human()),
        [ReplaceState::ReplacedBy { new }],
        "{told:?}"
    );
    assert!(
        device
            .log
            .steps()
            .iter()
            .all(|s| matches!(s, Step::Open(_) | Step::Close { .. })),
        "{:?}",
        device.log.steps()
    );
}

/// A marked record whose new identity the list lacks and whose key is
/// gone, removed outside the client, is settled as any record: its add
/// refused, it is discarded, and the first identity is told `Offered`,
/// never `Failed`; the settle runs no step 2 to 5 and restores no
/// default. Mutation: the discard told as `Failed` (the added identity's
/// state).
#[tokio::test]
async fn a_marked_record_whose_new_identity_is_gone_is_discarded_and_offered() {
    let device = Device::new(0);
    let new = endpoint_id("never-sealed");
    let mut store = device.open(StoreOptions::default());
    store.write_replaces(&human(), &new).expect("a record");
    store.mark_turned_off(&human()).expect("marked");
    drop(store);
    device.script(|s| s.listed = listed_first(false, &[]));
    let mut roster = device.roster(None).replacing_first().cleaning();
    let told = turns(&mut roster, 0, 10).await;
    assert_eq!(
        states(&told, &human()),
        [
            ReplaceState::ReplacedBy { new: new.clone() },
            ReplaceState::ReplacedBySettling { new: new.clone() },
            ReplaceState::Offered
        ],
        "{told:?}"
    );
    assert!(marks(&device).is_empty(), "discarded");
    assert_eq!(
        device
            .log
            .count(|s| matches!(s, Step::Added { endpoint, .. } if endpoint == &new)),
        1
    );
    assert_eq!(device.log.count(|s| matches!(s, Step::Default(_))), 0);
    assert_eq!(device.log.count(|s| matches!(s, Step::Enabled(..))), 0);
}

/// A marked record, the first identity trusting P, whose new identity
/// the list lacks, its key sealed: the record and the list as acceptance
/// 47 sets them, with the first turn's settle's add answered as `adds`
/// script it. The roster after the first turns, and what they told.
async fn marked_settle(
    adds: Vec<Result<EndpointAddChange, TransportError>>,
) -> (
    Device,
    Held,
    EndpointId,
    TransportIdentity,
    Vec<IdentityTold>,
) {
    let device = Device::new(1);
    let c = device.added(0);
    let p = peer();
    let new = first_record(&device, true);
    device.script(|s| {
        s.trust = trust_of(vec![(human(), Sets::own(std::slice::from_ref(&p)))]);
        s.listed = listed_first(false, std::slice::from_ref(&c));
        s.adds.extend(adds.into_iter().map(Reply::Now));
    });
    let mut roster = device.roster(Some(c)).replacing_first().cleaning();
    let told = turns(&mut roster, 0, 10).await;
    (device, roster, new, p, told)
}

/// STATE.md A 2026-12-05: once a settle of the first identity's record
/// has ended with the record kept, a list that still lacks the new
/// identity owes it no further settle while that lack lasts -- no add is
/// sent again with nothing pressed -- while a Replace pressed still
/// settles it (the lack's end: `a_kept_record_is_owed_again_once_its_lack_ended`). Here the list moment is a Turn on's
/// end. Mutation: the list moment's `kept` check dropped -- a second add
/// is sent and the first identity is told `ReplacedBySettling` again.
#[tokio::test]
async fn a_kept_settle_of_the_first_is_not_owed_again_by_a_list_this_run() {
    let (device, mut roster, new, _, _) = marked_settle(vec![Err(TransportError::Internal)]).await;
    let adds = |device: &Device| {
        device
            .log
            .count(|s| matches!(s, Step::Added { endpoint, .. } if endpoint == &new))
    };
    assert_eq!(adds(&device), 1, "the settle at the open");
    let mut told = act(&mut roster, turn(&human(), true), 20).await;
    told.extend(turns(&mut roster, 60, 20).await);
    assert!(
        told.iter()
            .any(|t| matches!(t, IdentityTold::EnabledEnded { .. })),
        "the Turn ended: {told:?}"
    );
    assert_eq!(adds(&device), 1, "no add sent again by a list");
    assert!(
        !states(&told, &human()).contains(&ReplaceState::ReplacedBySettling { new: new.clone() }),
        "{told:?}"
    );
    let told = act(&mut roster, replace(&human(), 0), 100).await;
    assert_eq!(
        states(&told, &human()).first(),
        Some(&ReplaceState::ReplacedBySettling { new: new.clone() })
    );
    assert_eq!(adds(&device), 2, "a press settles it");
}

/// STATE.md A 2026-12-05 (ii), "once a list has been read that holds its
/// new identity": the list ends the lack and turns a `ReplacedByUnknown`
/// first identity back to `ReplacedBy` even where the store cannot be
/// read at that list moment, the `replaces` table hidden by a second
/// connection; the identity removed again, the next list owes the new
/// lack its settle. Mutation: the lack ended after the store reads --
/// neither `ReplacedBy` is told nor the add sent.
#[tokio::test]
async fn a_list_that_holds_the_new_identity_ends_the_lack_whatever_the_store() {
    use interweave_human_app_core::AddAct;
    let (device, mut roster, new, _, _) = marked_settle(vec![Err(TransportError::Internal)]).await;
    let c = device.added(0);
    let adds = |device: &Device| {
        device
            .log
            .count(|s| matches!(s, Step::Added { endpoint, .. } if endpoint == &new))
    };
    let hide = |sql: &str| {
        rusqlite::Connection::open(&device.store_path)
            .expect("a second connection")
            .execute_batch(sql)
            .expect("the table renamed");
    };
    device.script(|s| s.listed = listed_first(false, &[c.clone(), new.clone()]));
    hide("ALTER TABLE replaces RENAME TO replaces_hidden;");
    roster.add(AddAct::ListOpened, 30);
    let told = turns(&mut roster, 31, 20).await;
    hide("ALTER TABLE replaces_hidden RENAME TO replaces;");
    assert_eq!(
        states(&told, &human()).last(),
        Some(&ReplaceState::ReplacedBy { new: new.clone() }),
        "a finished replacement again: {told:?}"
    );
    device.script(|s| s.listed = listed_first(false, std::slice::from_ref(&c)));
    let before = adds(&device);
    roster.add(AddAct::ListOpened, 60);
    let told = turns(&mut roster, 61, 30).await;
    assert!(adds(&device) > before, "the new lack's settle: {told:?}");
}

/// STATE.md A 2026-12-05 (ii): the exception lasts as long as the lack a
/// kept settle left. It ends when a settle of the record answers `added`
/// -- a Replace pressed here -- and when a list holds the new identity
/// with nobody pressing; a later removal of the new identity outside the
/// client is a new lack, which the next list moment owes its settle.
/// Mutations: the pair not taken out at `added` -- the first case sends
/// no add after the removal; the list not ending it -- the second case
/// sends none.
#[tokio::test]
async fn a_kept_record_is_owed_again_once_its_lack_ended() {
    for pressed in [true, false] {
        let (device, mut roster, new, _, _) =
            marked_settle(vec![Err(TransportError::Internal)]).await;
        let c = device.added(0);
        let adds = |device: &Device| {
            device
                .log
                .count(|s| matches!(s, Step::Added { endpoint, .. } if endpoint == &new))
        };
        if pressed {
            let told = act(&mut roster, replace(&human(), 0), 30).await;
            assert_eq!(
                states(&told, &human()).last(),
                Some(&ReplaceState::ReplacedBy { new: new.clone() }),
                "{told:?}"
            );
        } else {
            // The add took effect after all: a list shows the identity.
            device.script(|s| s.listed = listed_first(false, &[c.clone(), new.clone()]));
            let _ = act(&mut roster, turn(&human(), true), 30).await;
            let _ = turns(&mut roster, 60, 20).await;
        }
        // Removed outside the client: the list lacks it again.
        device.script(|s| s.listed = listed_first(false, std::slice::from_ref(&c)));
        let before = adds(&device);
        let mut told = act(&mut roster, turn(&human(), true), 100).await;
        told.extend(turns(&mut roster, 140, 20).await);
        assert!(
            adds(&device) > before,
            "pressed {pressed}: the new lack's settle sent its add: {told:?}"
        );
    }
}

/// STATE.md A 2026-12-05 is per record ("unless a settle of that row has
/// ended in this run of the app with the row kept"): after a kept settle of
/// one record of the first identity, that record discarded by a press
/// and the first identity replaced again, the new record -- never
/// settled -- is owed its settle by a list that lacks its new identity.
/// Mutation: the kept set keyed by the old identity alone -- no list
/// moment sends the second record's add again.
#[tokio::test]
async fn a_later_record_of_the_first_is_owed_its_settle_after_one_was_kept() {
    let (device, mut roster, first_new, _, _) = marked_settle(vec![
        Err(TransportError::Internal),
        Ok(EndpointAddChange::Refused {
            reason: EndpointAddRefusal::KeyMissing,
            detail: String::new(),
        }),
    ])
    .await;
    let told = act(&mut roster, replace(&human(), 0), 30).await;
    assert_eq!(
        states(&told, &human()).last(),
        Some(&ReplaceState::Offered),
        "the kept record discarded: {told:?}"
    );
    let told = act(&mut roster, replace(&human(), 0), 50).await;
    let second = records(&device)
        .into_iter()
        .map(|(_, new, _)| new)
        .next()
        .expect("the second record");
    assert_ne!(second, first_new);
    assert_eq!(
        states(&told, &human()).last(),
        Some(&ReplaceState::ReplacedBy {
            new: second.clone()
        }),
        "{told:?}"
    );
    let adds = |device: &Device| {
        device
            .log
            .count(|s| matches!(s, Step::Added { endpoint, .. } if endpoint == &second))
    };
    let before = adds(&device);
    // A list moment -- a Turn on's end -- with the list still lacking it.
    let mut told = act(&mut roster, turn(&human(), true), 100).await;
    told.extend(turns(&mut roster, 140, 20).await);
    assert!(
        adds(&device) > before,
        "the second record's settle sent its add: {told:?}"
    );
}

/// Identity-key §5.4 ("A finished replacement whose new identity the
/// list lacks") and acceptance 47 (b): the settle of a marked record
/// whose add is not known keeps the record, `ReplacedByUnknown`, the mark
/// set. Finish replacing is still refused; Replace settles the record
/// with no key minted and no turning off: the add answered `added`, it
/// is `ReplacedBy` and the new identity is held with its trusted set
/// empty, nothing of the first identity's trust copied to it
/// (Q-settle-trust); the add refused, the record is discarded and
/// `Offered` is told, never `Failed`. Control: an unmarked record's
/// Finish replacing copies P. Mutations: `Unknown` told `ReplacedBy` in
/// `settled_marked` -- the first state fails; the `settles` exception
/// dropped from `replace_refused` -- Replace refused; it not limited to
/// Replace -- Finish replacing is not refused; the settle going on to
/// steps 2 to 5 -- P trusted by the new identity.
#[tokio::test]
async fn a_marked_settle_not_known_is_replaced_by_unknown_and_replace_settles_it() {
    let (device, mut roster, new, p, told) =
        marked_settle(vec![Err(TransportError::Internal)]).await;
    assert_eq!(
        states(&told, &human()),
        [
            ReplaceState::ReplacedBy { new: new.clone() },
            ReplaceState::ReplacedBySettling { new: new.clone() },
            ReplaceState::ReplacedByUnknown { new: new.clone() },
        ],
        "{told:?}"
    );
    assert_eq!(marks(&device), [(human(), new.clone(), true)], "kept");
    let keys = key_files(&device);

    let told = act(&mut roster, finish(&human(), None), 20).await;
    assert!(
        told.contains(&finish_refused(&human())),
        "no Finish replacing: {told:?}"
    );

    let told = act(&mut roster, replace(&human(), 0), 30).await;
    assert_eq!(
        states(&told, &human()),
        [
            ReplaceState::ReplacedBySettling { new: new.clone() },
            ReplaceState::ReplacedBy { new: new.clone() }
        ],
        "{told:?}"
    );
    assert_eq!(key_files(&device), keys, "no key minted");
    assert_eq!(
        device
            .log
            .count(|s| matches!(s, Step::Added { endpoint, .. } if endpoint == &new)),
        2,
        "the record's own add, again"
    );
    assert!(roster.held().any(|e| e == &new), "the new identity held");
    assert_eq!(trusted(&device, &new), Vec::new(), "trusting no one");
    assert_eq!(trusted(&device, &human()), [p], "the first's set as it was");
    assert_eq!(trust_writes(&device), 0, "no trust written");
    assert_eq!(marks(&device), [(human(), new.clone(), true)]);
    assert_eq!(first_offs(&device), 0, "no turning off");
    assert_eq!(device.log.count(|s| matches!(s, Step::Default(_))), 0);

    // The add refused: discarded, `Offered`, no `Failed`, still no key.
    let (device, mut roster, new, _, _) = marked_settle(vec![
        Err(TransportError::Internal),
        Ok(EndpointAddChange::Refused {
            reason: EndpointAddRefusal::KeyMissing,
            detail: String::new(),
        }),
    ])
    .await;
    let keys = key_files(&device);
    let told = act(&mut roster, replace(&human(), 0), 30).await;
    assert_eq!(
        states(&told, &human()),
        [
            ReplaceState::ReplacedBySettling { new: new.clone() },
            ReplaceState::Offered
        ],
        "{told:?}"
    );
    assert!(marks(&device).is_empty(), "discarded");
    assert_eq!(
        key_files(&device),
        keys - 1,
        "the new key path emptied, no key minted"
    );
    assert!(!device.key_file(&new));

    // Control: an unmarked record's settle, then Finish replacing, copies
    // the first identity's trust.
    let device = Device::new(1);
    let c = device.added(0);
    let p2 = peer();
    let new = first_record(&device, false);
    device.script(|s| {
        s.trust = trust_of(vec![(human(), Sets::own(std::slice::from_ref(&p2)))]);
        s.listed = listed_first(true, std::slice::from_ref(&c));
        s.adds.push_back(Reply::Now(Err(TransportError::Internal)));
    });
    let mut roster = device.roster(Some(c)).replacing_first().cleaning();
    // The settle's add not known -- no list settles it again this run
    // (`a_kept_settle_of_the_first_is_not_owed_again_by_a_list_this_run`)
    // -- then Replace pressed settles it, and it registers.
    let told = turns(&mut roster, 0, 10).await;
    assert_eq!(
        states(&told, &human()).last(),
        Some(&ReplaceState::Unknown { new: new.clone() }),
        "{told:?}"
    );
    let told = act(&mut roster, replace(&human(), 0), 20).await;
    let settled = states(&told, &human());
    assert_eq!(
        settled.last(),
        Some(&ReplaceState::Unfinished {
            new: new.clone(),
            trust_line: None
        }),
        "{told:?}"
    );
    assert_eq!(trust_writes(&device), 0, "no copy before Finish replacing");
    let told = act(&mut roster, finish(&human(), None), 40).await;
    assert!(
        told.contains(&IdentityTold::Replaced {
            new: new.clone(),
            old: human()
        }),
        "{told:?}"
    );
    assert_eq!(trusted(&device, &new), [p2], "the copy made");
}

/// Acceptance 47 (a)'s state: a third identity C held, on and the
/// default; the first identity's record marked, its new identity listed
/// and its key sealed; the first identity listed on where `on`. The
/// roster after its first turns, which tell `ReplacedBy` and settle
/// nothing.
async fn finished_listed(on: bool) -> (Device, Held, EndpointId, EndpointId) {
    let (device, roster, c, new, _) = finished_listed_told(on).await;
    (device, roster, c, new)
}

/// [`finished_listed`], with what its first turns told.
async fn finished_listed_told(
    on: bool,
) -> (Device, Held, EndpointId, EndpointId, Vec<IdentityTold>) {
    let device = Device::new(1);
    let c = device.added(0);
    let new = first_record(&device, true);
    device.script(|s| s.listed = listed_first(on, &[c.clone(), new.clone()]));
    let mut roster = device.roster(Some(c.clone())).replacing_first().cleaning();
    let told = turns(&mut roster, 0, 10).await;
    assert_eq!(
        states(&told, &human()),
        [ReplaceState::ReplacedBy { new: new.clone() }],
        "{told:?}"
    );
    (device, roster, c, new, told)
}

/// Where `f` first holds in `told`.
fn place(told: &[IdentityTold], f: impl Fn(&IdentityTold) -> bool) -> Option<usize> {
    told.iter().position(f)
}

/// A Turn off of the first identity that ended made.
fn turned_off(told: &IdentityTold) -> bool {
    matches!(
        told,
        IdentityTold::EnabledEnded {
            on: false,
            ending: DefaultEnding::Done,
            ..
        }
    )
}

/// A surface that hands over the person's identity acts, one batch a
/// take, and draws nothing.
#[derive(Default)]
struct Asks {
    intents: std::collections::VecDeque<Vec<interweave_human_ui_model::IdentityIntent>>,
}

impl interweave_human_app_core::Surface for Asks {
    fn render(&mut self, _model: &interweave_human_ui_model::UiModel) {}
    fn take_events(
        &mut self,
        _model: &interweave_human_ui_model::UiModel,
    ) -> Vec<interweave_human_ui_model::ViewEvent> {
        Vec::new()
    }
    fn take_identity_intents(&mut self) -> Vec<interweave_human_ui_model::IdentityIntent> {
        self.intents.pop_front().unwrap_or_default()
    }
}

type Side = interweave_human_app_core::ModelSide<Asks, NoOpener>;

/// The held list, where it changed, then what was told, each in turn to
/// `side`, as the root tells them: what was told, and whether a Turn
/// off's Undo was offered after any of it.
fn tell_side(side: &mut Side, roster: &mut Held) -> (Vec<IdentityTold>, bool) {
    if let Some(held) = roster.held_if_changed() {
        side.held_changed(&held).expect("the held list");
    }
    let told = roster.take_change_told();
    let mut undo = false;
    for t in &told {
        side.change_told(t.clone());
        undo |= side.model().identities().change_undo().is_some();
    }
    (told, undo)
}

/// A model side whose front is the first identity, holding what `roster`
/// holds, told `told` (its first turns').
fn side_of(roster: &mut Held, told: Vec<IdentityTold>) -> Side {
    let mut side = Side::new(Asks::default(), NoOpener);
    let held = roster.held_if_changed().expect("the held list");
    let endpoints: Vec<EndpointId> = held
        .iter()
        .map(|h| EndpointId::parse_derived(h.key.as_str()).expect("an endpoint"))
        .collect();
    assert!(side.hold(&endpoints, &human()));
    side.can_change(true);
    side.can_replace_first(true);
    side.held_changed(&held).expect("the held list");
    for t in told {
        side.change_told(t);
    }
    side
}

/// The person turns the first identity off on `side`'s page at `now`, and
/// `roster` carries it out over twenty turns: what was told, and whether
/// the model offered a Turn off's Undo at any moment.
async fn turn_off_on_side(
    side: &mut Side,
    roster: &mut Held,
    now: u64,
) -> (Vec<IdentityTold>, bool) {
    use interweave_human_ui_model::{IdentityIntent, IdentityKey};
    let key = IdentityKey::new(human().as_str());
    side.surface_mut().intents.push_back(vec![
        IdentityIntent::OpenIdentities,
        IdentityIntent::OpenRow(key.clone()),
        IdentityIntent::TurnOff(key),
    ]);
    side.take_identity_acts(now, |_| {});
    let acts = side.take_identity_change_acts();
    assert_eq!(acts, [turn(&human(), false)], "the person's Turn off");
    let mut told = Vec::new();
    let mut undo = false;
    for act in acts {
        roster.change(act, now, now).await;
    }
    for t in now..now + 20 {
        if t > now {
            roster.turn(t).await;
        }
        let (more, offered) = tell_side(side, roster);
        told.extend(more);
        undo |= offered;
    }
    (told, undo)
}

/// The first `ReplacedBySettling` of the first identity in `told`, and
/// the first Replace state told of it after that: the settle's outcome.
fn settle_places(told: &[IdentityTold]) -> (usize, usize) {
    let of_first = |t: &IdentityTold| matches!(t, IdentityTold::Replace { identity, .. } if identity == &human());
    let settling = place(told, |t| {
        of_first(t)
            && matches!(
                t,
                IdentityTold::Replace {
                    state: ReplaceState::ReplacedBySettling { .. },
                    ..
                }
            )
    })
    .unwrap_or_else(|| panic!("a settle: {told:?}"));
    let after = told[settling + 1..]
        .iter()
        .position(of_first)
        .unwrap_or_else(|| panic!("the settle's outcome: {told:?}"));
    (settling, settling + 1 + after)
}

/// Where the facts that show the first identity off are first told.
fn off_place(told: &[IdentityTold]) -> usize {
    place(told, |t| match t {
        IdentityTold::Profile(facts) => facts
            .endpoints
            .iter()
            .any(|e| e.key.as_str() == human().as_str() && !e.on),
        _ => false,
    })
    .unwrap_or_else(|| panic!("the facts: {told:?}"))
}

/// Identity-key §5.4 ("Where the settle starts at the end of that Turn
/// off itself ..., `ConfirmIdentityOff` shows without Undo"), §8 and
/// acceptance 47 (d): a Turn off, pressed on a model side, of a finished
/// first identity whose new identity was removed outside the app. Its end
/// is a list moment, whose list lacks the new identity and starts a
/// settle. The end is told once, after the facts that show the identity
/// off and after the settle's `ReplacedBySettling`, and before the
/// settle's outcome -- here `ReplacedBy` again, its add answering
/// `added` in the same poll as the settle's start; the model fed what was
/// told, in its order, offers the Turn off's Undo at no moment, and
/// shows its snackbar. Mutations: nothing held in `end_or_hold` -- the
/// end is told before the settle; the settle advanced before the held end
/// is told in `release_end` -- the end is told after `ReplacedBy`, and
/// the model offers Undo.
#[tokio::test]
async fn a_turn_off_whose_settle_starts_at_its_end_is_told_after_it() {
    let (device, mut roster, c, new, start) = finished_listed_told(true).await;
    let mut side = side_of(&mut roster, start);
    device.script(|s| s.listed = listed_first(false, std::slice::from_ref(&c)));
    let (told, undo) = turn_off_on_side(&mut side, &mut roster, 20).await;
    let (settling, outcome) = settle_places(&told);
    let ended = place(&told, turned_off).unwrap_or_else(|| panic!("the end: {told:?}"));
    assert!(settling < ended, "the settle first: {told:?}");
    assert!(
        ended < outcome,
        "the end before the settle's outcome: {told:?}"
    );
    assert!(
        off_place(&told) < ended,
        "Done after the facts that show it: {told:?}"
    );
    assert_eq!(told.iter().filter(|t| turned_off(t)).count(), 1);
    assert_eq!(
        told[outcome],
        IdentityTold::Replace {
            identity: human(),
            state: ReplaceState::ReplacedBy { new: new.clone() },
        }
    );
    assert_eq!(
        device
            .log
            .count(|s| matches!(s, Step::Added { endpoint, .. } if endpoint == &new)),
        1
    );
    assert!(!undo, "no Undo at any moment: {told:?}");
    assert!(
        side.model().identities().change_snackbar().is_some(),
        "ConfirmIdentityOff shows"
    );
}

/// The same Turn off where the settle ends in its own first poll, not
/// known: the end's list read lacks the new identity, and the settle's
/// own list read answers an error at once, as one whose admin socket is
/// gone does. The end is still told between the settle's
/// `ReplacedBySettling` and its `ReplacedByUnknown`, and the model fed
/// what was told offers no Undo at any moment. Mutation: the settle
/// advanced before the held end is told in `release_end` -- the end
/// follows `ReplacedByUnknown`, and the model offers Undo.
#[tokio::test]
async fn a_turn_off_whose_settle_fails_in_its_first_poll_is_told_before_it_ends() {
    let (device, mut roster, c, new, start) = finished_listed_told(true).await;
    let mut side = side_of(&mut roster, start);
    device.script(|s| {
        let lacking = listed_first(false, std::slice::from_ref(&c));
        s.listed = lacking.clone();
        s.lists.push_back(Reply::Now(Ok(lacking)));
        s.lists.push_back(Reply::Now(Err(TransportError::Internal)));
    });
    let (told, undo) = turn_off_on_side(&mut side, &mut roster, 20).await;
    let (settling, outcome) = settle_places(&told);
    let ended = place(&told, turned_off).unwrap_or_else(|| panic!("the end: {told:?}"));
    assert!(settling < ended, "the settle first: {told:?}");
    assert!(
        ended < outcome,
        "the end before the settle's outcome: {told:?}"
    );
    assert_eq!(
        told[outcome],
        IdentityTold::Replace {
            identity: human(),
            state: ReplaceState::ReplacedByUnknown { new },
        },
        "{told:?}"
    );
    assert_eq!(told.iter().filter(|t| turned_off(t)).count(), 1);
    assert!(!undo, "no Undo at any moment: {told:?}");
    assert!(
        side.model().identities().change_snackbar().is_some(),
        "ConfirmIdentityOff shows"
    );
}

/// The hold of a Turn off's end never waits for what will not come, and
/// holds nothing where no settle may start at its end: on a roster that
/// reads no list, the end is told at once; where the list read fails, it
/// is told once that read failed, with no settle; for a first identity
/// told `ReplacedByUnknown` -- the kept record no list moment settles
/// (STATE.md A 2026-12-05 (ii)) -- it is told at once although the list
/// read never answers, so that Turn off keeps its Undo (acceptance 47
/// (d)'s last part); a Turn off that ended refused, which offers no Undo,
/// is told at once too. Mutations: the read's answer marked only for a
/// list that answered -- the failed read never lets it go; the
/// `ReplacedBy` condition widened to `ReplacedByUnknown` -- the kept
/// record's end is held; `cleaning` dropped from the condition -- the
/// roster that reads no list holds it for ever; any ending held -- the
/// refused end waits on the read that never answers.
#[tokio::test]
async fn a_turn_off_end_is_held_only_while_a_list_may_start_its_settle() {
    // No list read at its moments: told at once.
    let device = Device::new(1);
    let c = device.added(0);
    let _ = first_record(&device, true);
    device.script(|s| s.listed = listed_first(true, std::slice::from_ref(&c)));
    let mut roster = device.roster(Some(c.clone())).replacing_first();
    let _ = turns(&mut roster, 0, 5).await;
    roster.change(turn(&human(), false), 10, 10).await;
    let told = turns(&mut roster, 11, 5).await;
    assert!(told.iter().any(turned_off), "not cleaning: {told:?}");

    // The read fails: told then, no settle.
    let (device, mut roster, _, new2) = finished_listed(true).await;
    device.script(|s| {
        s.listed = listed_first(false, &[]);
        s.lists.push_back(Reply::Now(Err(TransportError::Internal)));
    });
    roster.change(turn(&human(), false), 20, 20).await;
    let told = turns(&mut roster, 21, 10).await;
    assert!(told.iter().any(turned_off), "after a failed read: {told:?}");
    assert!(
        !states(&told, &human()).contains(&ReplaceState::ReplacedBySettling { new: new2 }),
        "{told:?}"
    );

    // Kept `ReplacedByUnknown`: told at once, the list never answering.
    let (device, mut roster, _, _, _) = marked_settle(vec![Err(TransportError::Internal)]).await;
    let _ = act(&mut roster, turn(&human(), true), 20).await;
    device.script(|s| s.lists.push_back(Reply::Holds));
    roster.change(turn(&human(), false), 70, 70).await;
    let told = turns(&mut roster, 71, 5).await;
    assert!(told.iter().any(turned_off), "a kept record: {told:?}");

    // A Turn off refused -- its answer lost, the list read back naming the
    // identity still on -- offers no Undo: told at once, the list moment's
    // read never answering.
    let (device, mut roster, c, new) = finished_listed(true).await;
    device.script(|s| {
        s.enables
            .push_back(Reply::Now(Err(TransportError::Internal)));
        s.lists.push_back(Reply::Now(Ok(listed_first(
            true,
            &[c.clone(), new.clone()],
        ))));
        s.lists.push_back(Reply::Holds);
    });
    roster.change(turn(&human(), false), 20, 20).await;
    let told = turns(&mut roster, 21, 10).await;
    assert!(
        told.contains(&IdentityTold::EnabledEnded {
            identity: human(),
            on: false,
            ending: DefaultEnding::Refused,
        }),
        "a refused end: {told:?}"
    );
}

/// A Turn off's end held while its list read is waited for is told once
/// that read is dropped unanswered at its bound (`ADD_WAIT_MS`, as a read
/// that failed), and, where the app stops first, at the close: nothing
/// the person asked goes untold. Mutations: the close not telling it --
/// no end at the close; the read's bound not letting it go (the answer
/// marked for a list that answered alone) -- no end at the bound.
#[tokio::test]
async fn a_held_turn_off_end_is_told_at_the_reads_bound_or_the_close() {
    use interweave_human_transport_client::ADD_WAIT_MS;
    let (device, mut roster, _, _) = finished_listed(true).await;
    device.script(|s| s.lists.push_back(Reply::Holds));
    roster.change(turn(&human(), false), 20, 20).await;
    let told = turns(&mut roster, 21, 5).await;
    assert!(!told.iter().any(turned_off), "held: {told:?}");
    roster.close().await;
    let told = roster.take_change_told();
    assert!(told.iter().any(turned_off), "told at the close: {told:?}");

    let (device, mut roster, _, _) = finished_listed(true).await;
    device.script(|s| s.lists.push_back(Reply::Holds));
    roster.change(turn(&human(), false), 20, 20).await;
    let told = turns(&mut roster, 21, 5).await;
    assert!(!told.iter().any(turned_off), "held: {told:?}");
    let told = turns(&mut roster, 20 + ADD_WAIT_MS, 3).await;
    assert!(told.iter().any(turned_off), "told at the bound: {told:?}");
}

/// Identity-key §5.4's last paragraph and acceptance 47 (f): a finished
/// replacement whose new identity is listed with its key file missing
/// (an add applied late). No settle runs -- not at the open, not at a
/// list moment -- and the first identity is `ReplacedBy`; the new
/// identity, the record's second mark set, is replaceable: its dialog's
/// count is told, and its Replace is taken up as step 1, not refused
/// (STATE.md A 2026-12-04). Mutations: the new identity of a marked
/// record refused in `replace_refused` -- Replace refused; a listed new
/// identity owed a settle -- an add is sent.
#[tokio::test]
async fn a_finished_replacements_new_identity_with_its_key_missing_is_not_settled_and_replaceable()
{
    use interweave_human_app_core::AddAct;
    let device = Device::new(2);
    let c = device.added(0);
    let new = device.added(1);
    let mut store = device.open(StoreOptions::default());
    store.write_replaces(&human(), &new).expect("a record");
    store.mark_turned_off(&human()).expect("marked");
    drop(store);
    std::fs::remove_file(identity_key::key_path(&device.paths, &new)).expect("the key gone");
    device.script(|s| s.listed = listed_first(false, &[c.clone(), new.clone()]));
    let mut roster = device.roster(Some(c)).replacing_first().cleaning();
    let mut told = turns(&mut roster, 0, 10).await;
    roster.add(AddAct::ListOpened, 20);
    told.extend(turns(&mut roster, 21, 10).await);
    assert_eq!(
        states(&told, &human()),
        [ReplaceState::ReplacedBy { new: new.clone() }],
        "no settle: {told:?}"
    );
    let adds = device.log.count(|s| matches!(s, Step::Added { .. }));
    assert_eq!(adds, 0, "no add sent");

    roster
        .change(IdentityAct::ReplaceAsked(new.clone()), 40, 40)
        .await;
    let told = roster.take_change_told();
    assert!(
        told.iter()
            .any(|t| matches!(t, IdentityTold::ReplaceCount { identity, .. } if identity == &new)),
        "the dialog's count: {told:?}"
    );
    let told = act(&mut roster, replace(&new, 0), 50).await;
    assert!(!any_refused(&told), "{told:?}");
    assert_eq!(
        states(&told, &new).first(),
        Some(&ReplaceState::Running),
        "step 1 runs: {told:?}"
    );
}

/// A roster that replaces the first identity tells the model side that
/// the profile desires channels, where it does, for the first identity's
/// dialog; one that does not replace it, or desires none, tells nothing.
/// Mutation: told whatever the channels -- the second roster tells it.
#[tokio::test]
async fn a_roster_replacing_the_first_tells_the_desired_channels() {
    let device = Device::new(0);
    let room = ChannelId::parse("room").expect("valid");
    let mut roster = device
        .roster_desiring(None, vec![room.clone()])
        .replacing_first();
    assert!(
        roster
            .take_change_told()
            .contains(&IdentityTold::DesiredChannels)
    );
    let mut roster = device.roster(None).replacing_first();
    assert!(
        !roster
            .take_change_told()
            .contains(&IdentityTold::DesiredChannels)
    );
    let mut roster = device.roster_desiring(None, vec![room]);
    assert!(
        !roster
            .take_change_told()
            .contains(&IdentityTold::DesiredChannels)
    );
}

/// What a process started again over the files a cut left reads, for
/// each point. The test runs itself in a child process per point, which
/// ends at the point with the cut's status; the parent then starts a
/// roster over the same files.
const CHILD_ROOT: &str = "INTERWEAVE_TEST_REPLACE_ROOT";
const CHILD_OLD: &str = "INTERWEAVE_TEST_REPLACE_OLD";

/// A cut after each point of the act leaves a state the next start reads
/// as the design says: before the record, nothing; after the record and
/// before the seal, a settle whose add is refused for the missing key
/// discards it (`Failed`); from the seal on, the settle registers the new
/// identity (`Unfinished`) and Finish replacing completes it, with one new
/// identity; after the old identity's rows' delete, no record is left.
/// Mutation: the cut's status changed -- every child's status fails.
#[tokio::test]
async fn a_cut_after_each_point_leaves_what_the_next_start_reads() {
    use interweave_human_app_core::test_hooks::{REPLACE_CUT_STATUS, REPLACE_CUT_VARIABLE};
    if let Ok(root) = std::env::var(CHILD_ROOT) {
        let old = EndpointId::parse_derived(std::env::var(CHILD_OLD).expect("the old id"))
            .expect("an id");
        // The first identity, the default, on a roster that replaces it.
        let first = old == human();
        let added = if first { Vec::new() } else { vec![old.clone()] };
        let device = Device::reopen(PathBuf::from(root), added);
        device.script(|s| s.trust = trust_of(vec![(old.clone(), Sets::own(&[peer(), peer()]))]));
        let mut roster = device.roster(Some(old.clone()));
        if first {
            roster = roster.replacing_first();
        }
        started(&mut roster).await;
        let _ = act(&mut roster, replace(&old, 0), 10).await;
        panic!("the cut was not reached");
    }
    let points = [
        "KeyGenerated",
        "Recorded",
        "Sealed",
        "Added",
        "Carried",
        "TrustPeer(1)",
        "CardsWithdrawn",
        "DefaultSet",
        "OldKeyTaken",
        "OldRowsDeleted",
    ];
    for point in points {
        let device = Device::new(1);
        let a = device.added(0);
        contact(&device, &a, &peer(), &endpoint_id("anna"), "Anna");
        let status = std::process::Command::new(std::env::current_exe().expect("this test"))
            .args([
                "--exact",
                "a_cut_after_each_point_leaves_what_the_next_start_reads",
                "--test-threads=1",
            ])
            .env(CHILD_ROOT, &device.root)
            .env(CHILD_OLD, a.as_str())
            .env(REPLACE_CUT_VARIABLE, point)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .expect("the child ran");
        assert_eq!(status.code(), Some(REPLACE_CUT_STATUS), "{point}");

        let kept = records(&device);
        let after = Device::reopen(device.root.clone(), vec![a.clone()]);
        after.script(|s| s.trust = trust_of(Vec::new()));
        let mut roster = after.roster(None);
        let mut told = Vec::new();
        for now in 0..6 {
            roster.turn(now).await;
            told.extend(roster.take_change_told());
        }
        match point {
            "KeyGenerated" => {
                assert!(kept.is_empty(), "{point}: no record");
                assert_eq!(key_files(&device), 1, "{point}: no new key");
                assert!(states(&told, &a).is_empty(), "{point}: {told:?}");
            }
            "Recorded" => {
                assert_eq!(kept.len(), 1, "{point}");
                assert_eq!(
                    states(&told, &a),
                    [ReplaceState::Running, ReplaceState::Failed],
                    "{point}"
                );
                assert!(records(&device).is_empty(), "{point}: discarded");
            }
            "OldRowsDeleted" => {
                assert!(kept.is_empty(), "{point}: the record went with the rows");
                assert!(!device.rows_of(&a), "{point}");
            }
            _ => {
                let new = kept[0].1.clone();
                assert_eq!(
                    states(&told, &a).last(),
                    Some(&ReplaceState::Unfinished {
                        new: new.clone(),
                        trust_line: None
                    }),
                    "{point}: {told:?}"
                );
                let told = act(&mut roster, finish(&a, None), 10).await;
                assert!(
                    told.contains(&IdentityTold::Replaced {
                        new: new.clone(),
                        old: a.clone()
                    }),
                    "{point}: {told:?}"
                );
                assert_eq!(key_files(&device), 1, "{point}: the new key alone");
                assert_eq!(contacts_of(&device, &new), ["Anna"], "{point}");
            }
        }
    }

    // The first identity, cut after step 4 and after its turning off was
    // answered, with the next start's list naming it on and off: the mark
    // is unset at both, so the start tells `Unfinished`, Turn on is
    // refused, and Finish replacing sends the turning off and sets the
    // mark, with one new key. Mutation: `TurnedOff` reached after the
    // mark's write -- the mark reads set at that cut.
    for (point, on) in [
        ("DefaultSet", true),
        ("DefaultSet", false),
        ("TurnedOff", true),
        ("TurnedOff", false),
    ] {
        let device = Device::new(0);
        contact(&device, &human(), &peer(), &endpoint_id("anna"), "Anna");
        let status = std::process::Command::new(std::env::current_exe().expect("this test"))
            .args([
                "--exact",
                "a_cut_after_each_point_leaves_what_the_next_start_reads",
                "--test-threads=1",
            ])
            .env(CHILD_ROOT, &device.root)
            .env(CHILD_OLD, human().as_str())
            .env(REPLACE_CUT_VARIABLE, point)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .expect("the child ran");
        assert_eq!(status.code(), Some(REPLACE_CUT_STATUS), "first {point}");
        let kept = marks(&device);
        assert_eq!(kept.len(), 1, "first {point}");
        let new = kept[0].1.clone();
        assert!(!kept[0].2, "first {point} on {on}: the mark unset");

        let after = Device::reopen(device.root.clone(), Vec::new());
        after.script(|s| {
            s.trust = trust_of(Vec::new());
            s.listed = listed_first(on, std::slice::from_ref(&new));
        });
        let mut roster = after.roster(None).replacing_first().cleaning();
        let told = turns(&mut roster, 0, 6).await;
        assert_eq!(
            states(&told, &human()).last(),
            Some(&ReplaceState::Unfinished {
                new: new.clone(),
                trust_line: None
            }),
            "first {point} on {on}: {told:?}"
        );
        roster.change(turn(&human(), true), 10, 10).await;
        assert!(
            roster
                .take_change_told()
                .contains(&IdentityTold::EnabledEnded {
                    identity: human(),
                    on: true,
                    ending: DefaultEnding::Refused
                }),
            "first {point} on {on}"
        );
        let told = act(&mut roster, finish(&human(), None), 20).await;
        assert!(
            told.contains(&IdentityTold::Replaced {
                new: new.clone(),
                old: human()
            }),
            "first {point} on {on}: {told:?}"
        );
        assert_eq!(first_offs(&after), 1, "first {point} on {on}");
        assert_eq!(
            marks(&device),
            [(human(), new.clone(), true)],
            "first {point} on {on}"
        );
        assert_eq!(key_files(&device), 1, "first {point}: one new key");
        assert_eq!(contacts_of(&device, &new), ["Anna"], "first {point}");
    }
}

fn news() -> ChannelId {
    ChannelId::parse("news").expect("valid")
}

/// What the Replace dialog of `identity` was told of its stored joins.
async fn joined_told(roster: &mut Held, identity: &EndpointId) -> Option<bool> {
    roster
        .change(IdentityAct::ReplaceAsked(identity.clone()), 5, 5)
        .await;
    roster
        .take_change_told()
        .into_iter()
        .find_map(|t| match t {
            IdentityTold::ReplaceCount {
                identity: i,
                joined,
                ..
            } if &i == identity => Some(joined),
            _ => None,
        })
        .expect("the count told")
}

/// STATE.md: a replacement identity takes none of the replaced identity's
/// joins, which the confirmation says where the replaced identity holds
/// at least one (`KeyReplaceChannels`): told `Some(true)` for an identity
/// with a stored join, `Some(false)` for one with none. Mutation: the
/// joins read under the first identity's handle -- the first's row is
/// read for both.
#[tokio::test]
async fn the_replace_count_says_whether_the_old_identity_holds_a_join() {
    let device = Device::new(2);
    let (a, b) = (device.added(0), device.added(1));
    device
        .open(StoreOptions::default())
        .handle_speaking_as(a.clone())
        .add_channel_join(&news(), 1)
        .expect("a row");
    let mut roster = device.roster(Some(a.clone()));
    started(&mut roster).await;
    assert_eq!(joined_told(&mut roster, &a).await, Some(true));
    assert_eq!(joined_told(&mut roster, &b).await, Some(false));
}

/// STATE.md A 2026-12-03 (iv): where the replaced identity's joins cannot
/// be read the confirmation says nothing of them -- told `None` -- and
/// the replacement is not refused for it. A row whose channel is no
/// `ChannelId` is one this build never writes. Mutation: an unread table
/// told `Some(false)`.
#[tokio::test]
async fn a_join_table_that_cannot_be_read_says_nothing_and_refuses_no_replacement() {
    let device = Device::new(1);
    let a = device.added(0);
    let mut roster = device.roster(Some(a.clone()));
    started(&mut roster).await;
    device
        .sql()
        .execute(
            "INSERT INTO channel_joins (local_endpoint_id, channel_id, joined_at)
             VALUES (?1, 'not a channel', 1)",
            [a.as_str()],
        )
        .expect("a row this build does not write");
    assert_eq!(joined_told(&mut roster, &a).await, None);
    let told = act(&mut roster, replace(&a, 0), 10).await;
    assert!(!any_refused(&told), "{told:?}");
    assert_eq!(
        states(&told, &a).first(),
        Some(&ReplaceState::Running),
        "taken up: {told:?}"
    );
}

/// STATE.md: a replacement identity takes none of the replaced identity's
/// stored joins and, an added identity, joins nothing of the
/// configuration's channels; the first's stored join is the first's.
/// Mutation: the identity held later given the first identity's stored
/// joins -- its client holds `x`, a Join of it answered joined.
#[tokio::test]
async fn a_replacement_identity_holds_no_join_row_and_joins_nothing_of_the_configuration() {
    let device = Device::new(1);
    let a = device.added(0);
    let room = ChannelId::parse("room").expect("valid");
    let x = ChannelId::parse("x").expect("valid");
    let store = device.open(StoreOptions::default());
    store
        .handle_speaking_as(a.clone())
        .add_channel_join(&news(), 1)
        .expect("a row");
    store
        .handle_speaking_as(human())
        .add_channel_join(&x, 1)
        .expect("a row");
    drop(store);
    device.script(|s| s.trust = trust_of(vec![(a.clone(), Sets::own(&[peer()]))]));
    let mut roster = device.roster_desiring(Some(a.clone()), vec![room]);
    started(&mut roster).await;
    let told = act(&mut roster, replace(&a, 0), 10).await;
    let new = new_of(&told);
    assert!(
        told.contains(&IdentityTold::Replaced {
            new: new.clone(),
            old: a.clone()
        }),
        "the premise: replaced: {told:?}"
    );
    assert!(device.joined(&new).is_empty(), "no stored join");
    // The fake does not lease the new endpoint, so its client's own set
    // is read through a Join: a channel the client holds would be
    // answered joined with no session; one it does not hold, no session.
    for channel in [x, news(), ChannelId::parse("room").expect("valid")] {
        let routed = roster
            .execute(&new, Command::JoinChannel(channel.clone()), 200)
            .await
            .expect("held");
        let outcome = routed.iter().flat_map(|(_, u)| u).find_map(|u| match u {
            Update::JoinEnded { outcome, .. } => Some(*outcome),
            _ => None,
        });
        assert_eq!(
            outcome,
            Some(interweave_human_ui_model::JoinOutcome::NoSession),
            "{channel:?} is not the new identity's"
        );
    }
    assert!(device.joins_of(&new).is_empty(), "its session joins none");
}

/// Neither identity a replaces record names is un-held while the record
/// names it, though the list lacks it and its key file is kept
/// (ADR-0061 decision 7, A 2026-12-24): the list lacking both keeps the
/// old and the new identity held, the record settled and kept; the list
/// holding the new one and lacking the old keeps the old one held. Once
/// the record ends, the next list that answers without the old id
/// un-holds it, its rows kept. Mutations: the old id not spared -- it
/// leaves at the first list; the new id not spared -- it leaves at the
/// first list.
#[tokio::test]
async fn neither_identity_a_replaces_record_names_is_unheld_while_it_names_them() {
    let device = Device::new(2);
    let (a, b) = (device.added(0), device.added(1));
    device
        .open(StoreOptions::default())
        .write_replaces(&a, &b)
        .expect("a record");
    device.script(|s| {
        s.listed = vec![view(&human())];
        // The settle's add not known: the record stays.
        for _ in 0..8 {
            s.adds.push_back(Reply::Now(Err(TransportError::Internal)));
        }
    });
    let mut roster = device.roster(None).cleaning();
    started(&mut roster).await;
    for now in 3..8 {
        roster.turn(now).await;
    }
    let left = |told: &[IdentityTold]| {
        told.iter()
            .filter(|t| matches!(t, IdentityTold::Left(_)))
            .count()
    };
    assert!(device.log.count(|s| *s == Step::Listed) > 0, "a list read");
    assert!(roster.held().any(|e| e == &a), "the old one held");
    assert!(roster.held().any(|e| e == &b), "the new one held");
    assert_eq!(records(&device).len(), 1, "the record kept");
    assert_eq!(left(&roster.take_change_told()), 0);

    // The list holds the new identity and lacks the old one.
    device.script(|s| s.listed = vec![view(&human()), view(&b)]);
    roster
        .change(IdentityAct::RemoveAsked(b.clone()), 10, 10)
        .await;
    for now in 11..15 {
        roster.turn(now).await;
    }
    assert!(roster.held().any(|e| e == &a), "the old one still held");
    assert_eq!(left(&roster.take_change_told()), 0);

    // The record ends, past the roster: the next list un-holds the old.
    device
        .sql()
        .execute("DELETE FROM replaces", [])
        .expect("the record gone");
    roster
        .change(IdentityAct::RemoveAsked(b.clone()), 20, 20)
        .await;
    for now in 21..25 {
        roster.turn(now).await;
    }
    assert!(
        !roster.held().any(|e| e == &a),
        "un-held once no record names it"
    );
    assert!(device.rows_of(&a), "its rows kept");
    assert!(roster.take_change_told().contains(&IdentityTold::Left(a)));
}
