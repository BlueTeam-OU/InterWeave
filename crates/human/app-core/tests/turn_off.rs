// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! Turn off this identity, Turn on and the Undo of a Turn off
//! (`design/2026-10-21-contact-cards.md` §5.2; ADR-0061 decision 7;
//! `human-client-ui.md` §13): the roster turns an identity's endpoint on
//! or off on a connection of its own, polled, over the device of
//! `changes/mod.rs`, whose fake applies the change -- revoking a turned
//! off endpoint's lease and refusing its next -- unless a reply is
//! scripted.
//!
//! What this does NOT prove: the daemon's `set_enabled` (the fake answers
//! as the contract says), that the daemon keeps an endpoint's trusted set
//! across off and on (its own tests; here only that the client writes no
//! trust for either), a window, the snackbar's Undo (ui-model's).

#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

mod changes;
mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use changes::{Device, Reply, Step, as_default, human, started, tags, view};
use interweave_human_app_core::{AddAct, Command, IdentityAct, IdentityTold, Roster};
use interweave_human_store::StoreOptions;
use interweave_human_ui_model::{
    ConversationKey, DefaultEnding, IdentityKey, IdentityState, ProfileFacts,
};
use interweave_transport_api::EndpointId;

type Held = Roster<changes::Data, changes::Admins>;

async fn set(roster: &mut Held, identity: &EndpointId, on: bool, now: u64) {
    roster
        .change(
            IdentityAct::SetEnabled {
                identity: identity.clone(),
                on,
            },
            now,
            now,
        )
        .await;
}

fn ended(identity: &EndpointId, on: bool, ending: DefaultEnding) -> IdentityTold {
    IdentityTold::EnabledEnded {
        identity: identity.clone(),
        on,
        ending,
    }
}

/// The ends and facts told, in their order, nothing else.
fn turns(told: Vec<IdentityTold>) -> Vec<IdentityTold> {
    told.into_iter()
        .filter(|t| {
            matches!(
                t,
                IdentityTold::EnabledEnded { .. } | IdentityTold::Profile(_)
            )
        })
        .collect()
}

/// Whether `facts` name `identity` on.
fn on_in(facts: &ProfileFacts, identity: &EndpointId) -> Option<bool> {
    facts
        .endpoints
        .iter()
        .find(|e| e.key.as_str() == identity.as_str())
        .map(|e| e.on)
}

fn state_of(roster: &mut Held, identity: &EndpointId) -> Option<IdentityState> {
    roster.held_if_changed().and_then(|held| {
        held.iter()
            .find(|h| h.key.as_str() == identity.as_str())
            .map(|h| h.state)
    })
}

/// The first identity's messages waiting to be sent, each with how many
/// times it was attempted.
fn pending_of_first(device: &Device) -> Vec<u32> {
    device
        .open(StoreOptions::default())
        .pending_outbound()
        .expect("pending rows")
        .iter()
        .map(|p| p.attempts)
        .collect()
}

/// Cards §5.2 and §5.7.6, human-client-ui.md §13: a Turn off of the
/// first identity, with an added one on and the default, is asked of the
/// device as `set_enabled(false)`; the facts telling it off are told
/// before its end, done; its lease is revoked and its session refused,
/// told unavailable; a message written as it stays waiting, never tried.
/// Turned on, facts and end alike, its session is re-opened and leased,
/// and the waiting message is tried; neither writes any trust.
/// Mutations: the facts told after the end -- the first assertion of
/// order; the session not re-opened on a Turn on -- never leased again.
#[tokio::test(flavor = "multi_thread")]
async fn a_turn_off_is_told_off_before_its_end_and_a_turn_on_reopens_its_session() {
    let device = Device::new(1);
    let a = device.added(0);
    let mut roster = device.roster(Some(a.clone()));
    started(&mut roster).await;
    let _ = roster.take_change_told();
    assert!(device.leased(&human()).await, "the premise: leased");

    set(&mut roster, &human(), false, 10).await;
    let told = turns(roster.take_change_told());
    assert_eq!(told.len(), 2, "{told:?}");
    let IdentityTold::Profile(facts) = &told[0] else {
        panic!("the facts first: {told:?}");
    };
    assert_eq!(on_in(facts, &human()), Some(false));
    assert_eq!(on_in(facts, &a), Some(true));
    assert_eq!(facts.default, Some(IdentityKey::new(a.as_str())));
    assert_eq!(told[1], ended(&human(), false, DefaultEnding::Done));
    assert_eq!(device.log.count(|s| *s == Step::Enabled(human(), false)), 1);
    assert!(!device.leased(&human()).await, "its lease revoked");

    let mut now = 11;
    let mut state = None;
    for _ in 0..60 {
        roster.turn(now).await;
        now += 1_000;
        if let Some(s) = state_of(&mut roster, &human()) {
            state = Some(s);
        }
        if state == Some(IdentityState::Unavailable) {
            break;
        }
    }
    assert_eq!(state, Some(IdentityState::Unavailable), "refused: off");
    assert!(!device.leased(&human()).await, "never leased while off");

    let send = Command::Send {
        key: ConversationKey::Direct {
            peer: device.peer.peer().clone(),
            endpoint: Some(human()),
        },
        draft: "while off".to_owned(),
    };
    roster.execute(&human(), send, now).await;
    for _ in 0..5 {
        roster.turn(now).await;
        now += 1_000;
    }
    assert_eq!(
        pending_of_first(&device),
        [0],
        "it waits while off, never tried"
    );

    set(&mut roster, &human(), true, now).await;
    let told = turns(roster.take_change_told());
    assert_eq!(told.len(), 2, "{told:?}");
    let IdentityTold::Profile(facts) = &told[0] else {
        panic!("the facts first: {told:?}");
    };
    assert_eq!(on_in(facts, &human()), Some(true));
    assert_eq!(told[1], ended(&human(), true, DefaultEnding::Done));
    let tried = |p: &[u32]| p.first().is_none_or(|a| *a > 0);
    for _ in 0..60 {
        roster.turn(now).await;
        now += 1_000;
        if tried(&pending_of_first(&device)) && device.leased(&human()).await {
            break;
        }
    }
    assert!(device.leased(&human()).await, "leased again");
    // Tried, not necessarily accepted: what the peer answers is the
    // transport's, and this fake's peer does not take it.
    assert!(
        tried(&pending_of_first(&device)),
        "tried once on: {:?}",
        pending_of_first(&device)
    );
    assert_eq!(
        device.log.count(|s| matches!(s, Step::TrustSet(..))),
        0,
        "neither writes trust"
    );
}

/// The roster's own guard, below the pages: a Turn off is refused with
/// nothing asked of the device for the default, for an added identity,
/// where no other identity held is on by the newest list, with one
/// identity held, and for an identity not held; a Turn on of one that is
/// off is asked. Mutations: each clause of `set_enabled`'s `allowed`
/// dropped in turn -- `set_enabled` is asked for that case.
#[tokio::test]
async fn no_identity_is_turned_off_where_none_would_stay_on() {
    let refused = |identity: &EndpointId, on: bool| ended(identity, on, DefaultEnding::Refused);

    // The default.
    let device = Device::new(1);
    let a = device.added(0);
    let mut roster = device.roster(Some(human()));
    started(&mut roster).await;
    let _ = roster.take_change_told();
    set(&mut roster, &human(), false, 10).await;
    assert_eq!(
        turns(roster.take_change_told()),
        [refused(&human(), false)],
        "the default"
    );

    // An added identity, not the default.
    set(&mut roster, &a, false, 11).await;
    assert_eq!(
        turns(roster.take_change_told()),
        [refused(&a, false)],
        "an added one"
    );

    // An identity not held.
    let stranger = interweave_test_support::endpoint_keys::endpoint_id("stranger");
    set(&mut roster, &stranger, true, 12).await;
    assert_eq!(turns(roster.take_change_told()), [refused(&stranger, true)]);
    assert_eq!(device.log.count(|s| matches!(s, Step::Enabled(..))), 0);

    // No other identity on, by the newest list.
    let device = Device::new(1);
    let a = device.added(0);
    let mut off = view(&a);
    off.enabled = false;
    device.script(|s| s.listed = vec![view(&human()), off]);
    let mut roster = device.roster(Some(a.clone())).cleaning();
    started(&mut roster).await;
    let _ = roster.take_change_told();
    set(&mut roster, &human(), false, 10).await;
    assert_eq!(
        turns(roster.take_change_told()),
        [refused(&human(), false)],
        "the added one is off"
    );
    assert_eq!(device.log.count(|s| matches!(s, Step::Enabled(..))), 0);
    set(&mut roster, &a, true, 11).await;
    assert!(
        roster
            .take_change_told()
            .contains(&ended(&a, true, DefaultEnding::Done)),
        "a Turn on of one that is off is asked"
    );

    // One identity held.
    let device = Device::new(0);
    let mut roster = device.roster(None);
    started(&mut roster).await;
    set(&mut roster, &human(), false, 10).await;
    assert_eq!(
        turns(roster.take_change_told()),
        [refused(&human(), false)],
        "one held"
    );
    assert_eq!(device.log.count(|s| matches!(s, Step::Enabled(..))), 0);
}

/// One change at a time: a Turn off asked while a Make default waits is
/// refused, and a Make default asked while a Turn off waits is refused,
/// nothing more asked of the device. Mutation: `make_default` without its
/// check of a running Turn -- a second call is asked.
#[tokio::test]
async fn one_change_at_a_time_across_make_default_and_turn() {
    let device = Device::new(1);
    let a = device.added(0);
    device.script(|s| s.defaults.push_back(Reply::Holds));
    let mut roster = device.roster(None);
    started(&mut roster).await;
    let _ = roster.take_change_told();
    roster
        .change(IdentityAct::MakeDefault(a.clone()), 10, 10)
        .await;
    set(&mut roster, &human(), false, 11).await;
    assert_eq!(
        turns(roster.take_change_told()),
        [ended(&human(), false, DefaultEnding::Refused)]
    );
    assert_eq!(device.log.count(|s| matches!(s, Step::Enabled(..))), 0);

    let device = Device::new(1);
    let a = device.added(0);
    device.script(|s| s.enables.push_back(Reply::Holds));
    let mut roster = device.roster(Some(a.clone()));
    started(&mut roster).await;
    let _ = roster.take_change_told();
    set(&mut roster, &human(), false, 10).await;
    roster
        .change(IdentityAct::MakeDefault(human()), 11, 11)
        .await;
    assert!(
        roster
            .take_change_told()
            .contains(&IdentityTold::DefaultEnded {
                to: human(),
                ending: DefaultEnding::Refused
            })
    );
    assert_eq!(device.log.count(|s| matches!(s, Step::Default(_))), 0);
}

/// A list read that started before a Turn off ended, answered from the
/// profile as it was -- the first identity on -- does not turn it back on
/// in the facts: the list's answer and the change's are ready before one
/// turn, and the last facts told name it off. Mutation: the list's
/// `enabled` taken whatever the read's start -- the last facts name it
/// on.
#[tokio::test]
async fn a_list_read_before_a_turn_ended_keeps_the_turned_value() {
    let device = Device::new(1);
    let a = device.added(0);
    let mut as_default = view(&a);
    as_default.default = true;
    let before = vec![view(&human()), as_default];
    device.script(|s| s.listed.clone_from(&before));
    let mut roster = device.roster(Some(a.clone())).cleaning();
    started(&mut roster).await;
    let _ = roster.take_change_told();

    let gate = Arc::new(AtomicBool::new(false));
    device.script(|s| {
        s.lists
            .push_back(Reply::Gated(Arc::clone(&gate), Ok(before.clone())));
        s.enables
            .push_back(Reply::Gated(Arc::clone(&gate), Ok(None)));
    });
    roster.add(AddAct::ListOpened, 5);
    roster.turn(6).await;
    set(&mut roster, &human(), false, 7).await;
    assert!(turns(roster.take_change_told()).is_empty(), "both wait");

    gate.store(true, Ordering::SeqCst);
    roster.turn(8).await;
    let told = turns(roster.take_change_told());
    assert!(
        told.contains(&ended(&human(), false, DefaultEnding::Done)),
        "the premise: the change ended in this turn: {told:?}"
    );
    let facts: Vec<&ProfileFacts> = told
        .iter()
        .filter_map(|t| match t {
            IdentityTold::Profile(f) => Some(f),
            _ => None,
        })
        .collect();
    assert_eq!(facts.len(), 2, "the change's and the read's: {told:?}");
    assert_eq!(
        on_in(facts[1], &human()),
        Some(false),
        "the read's facts keep it off"
    );
}

/// Cards §5.2, "While a change runs": a Turn on the daemon made but
/// whose answer was lost, the list read back lost too, ends Unknown and
/// re-opens nothing; the next list that names the identity on re-opens
/// its refused session, and it is leased again. The same list path
/// serves an identity turned on by another client. Mutation: `listed`
/// not re-opening an identity the list names on again -- never leased.
#[tokio::test(flavor = "multi_thread")]
async fn a_turn_on_whose_end_is_unknown_reopens_once_the_list_names_it_on() {
    use interweave_local_client_api::{AdminBinding as _, AdminCapability, AdminPort as _};
    use interweave_transport_api::TransportError;

    let device = Device::new(1);
    let a = device.added(0);
    let mut as_default = view(&a);
    as_default.default = true;
    let mut human_off = view(&human());
    human_off.enabled = false;
    device.script(|s| s.listed = vec![view(&human()), as_default.clone()]);
    let mut roster = device.roster(Some(a.clone())).cleaning();
    started(&mut roster).await;
    // The daemon's list from the Turn off on names it off.
    device.script(|s| s.listed = vec![human_off.clone(), as_default.clone()]);
    set(&mut roster, &human(), false, 10).await;
    let mut now = 11;
    let mut seen = None;
    for _ in 0..60 {
        roster.turn(now).await;
        now += 1_000;
        if let Some(s) = state_of(&mut roster, &human()) {
            seen = Some(s);
        }
        if seen == Some(IdentityState::Unavailable) {
            break;
        }
    }
    assert!(!device.leased(&human()).await, "the premise: off, refused");
    let _ = roster.take_change_told();

    // The daemon turns it on; its answer and the read back are lost --
    // two lists lost, as the roster's own read may take the first.
    device
        .node
        .admin(std::collections::BTreeSet::from([
            AdminCapability::Endpoints,
        ]))
        .await
        .expect("admin")
        .set_endpoint_enabled(human(), true)
        .await
        .expect("enabled");
    device.script(|s| {
        s.enables
            .push_back(Reply::Now(Err(TransportError::Internal)));
        s.lists.push_back(Reply::Now(Err(TransportError::Internal)));
        s.lists.push_back(Reply::Now(Err(TransportError::Internal)));
    });
    set(&mut roster, &human(), true, now).await;
    let mut unknown =
        turns(roster.take_change_told()).contains(&ended(&human(), true, DefaultEnding::Unknown));
    for _ in 0..30 {
        if unknown {
            break;
        }
        roster.turn(now).await;
        now += 1_000;
        unknown = turns(roster.take_change_told()).contains(&ended(
            &human(),
            true,
            DefaultEnding::Unknown,
        ));
    }
    assert!(unknown, "the premise: the Turn on ended Unknown");
    assert!(!device.leased(&human()).await, "Unknown re-opens nothing");

    // The next list names it on.
    device.script(|s| s.listed = vec![view(&human()), as_default.clone()]);
    roster.add(AddAct::ListOpened, now);
    for _ in 0..60 {
        roster.turn(now).await;
        now += 1_000;
        if device.leased(&human()).await {
            break;
        }
    }
    assert!(device.leased(&human()).await, "leased once listed on");
}

/// STATE.md, "An identity's joined channels": the first identity turned
/// off and on again joins, at its session's new open, its stored joins and
/// the configuration's channels, from what the client read at its start
/// (A 2026-12-03 (iii)). Mutation: the roster not reading the rows -- `x`
/// is joined neither before nor after.
#[tokio::test(flavor = "multi_thread")]
async fn an_identity_turned_on_again_joins_its_rows_and_the_configurations() {
    let room = interweave_transport_api::ChannelId::parse("room").expect("valid");
    let x = interweave_transport_api::ChannelId::parse("x").expect("valid");
    let device = Device::new(1);
    let a = device.added(0);
    device
        .open(StoreOptions::default())
        .add_channel_join(&x, 1)
        .expect("a row");
    let mut roster = device.roster_desiring(Some(a.clone()), vec![room.clone()]);
    started(&mut roster).await;
    let joined = |device: &Device| {
        let joins = device.joins_of(&human());
        (
            joins.iter().filter(|c| **c == room).count(),
            joins.iter().filter(|c| **c == x).count(),
        )
    };
    assert_eq!(joined(&device), (1, 1), "the premise: both at the start");

    set(&mut roster, &human(), false, 10).await;
    let mut now = 11;
    for _ in 0..60 {
        roster.turn(now).await;
        now += 1_000;
        if state_of(&mut roster, &human()) == Some(IdentityState::Unavailable) {
            break;
        }
    }
    assert!(!device.leased(&human()).await, "the premise: off");
    set(&mut roster, &human(), true, now).await;
    for _ in 0..60 {
        roster.turn(now).await;
        now += 1_000;
        if device.leased(&human()).await && joined(&device) == (2, 2) {
            break;
        }
    }
    assert!(device.leased(&human()).await, "leased again");
    assert_eq!(joined(&device), (2, 2), "both again at the new open");
    assert!(device.joins_of(&a).is_empty(), "the added identity: none");
}

/// TRACE (j353 review risk A, Turn on). An added identity b listed off,
/// its Turn on asked and its answer held; a list read lacking b, whose
/// key file is kept, un-holds it (`Left(b)`) while the change runs. The
/// answer then comes `Ok`: the change ends `Done` with the facts last
/// told told again unchanged (they do not name b), b is not re-opened or
/// leased (not held), and the read back the end owes follows in the same
/// turn. b listed again, on, is held again and leased. Turn off is not
/// reachable here: `set_enabled` allows it on the first identity alone,
/// which is never un-held. Records current behaviour for review risk
/// tracing. Mutation checked: `enabled_made` not telling the facts again
/// -- the batch at the end lacks its first `Profile`.
#[tokio::test(flavor = "multi_thread")]
async fn trace_a_turn_on_of_an_identity_unheld_while_it_runs() {
    let device = Device::new(2);
    let (a, b) = (device.added(0), device.added(1));
    let names = [(&human(), "human"), (&a, "a"), (&b, "b")];
    let mut b_off = view(&b);
    b_off.enabled = false;
    device.script(|s| s.listed = vec![view(&human()), as_default(&a), b_off.clone()]);
    let mut roster = device.roster(Some(a.clone())).cleaning();
    started(&mut roster).await;
    let _ = roster.take_change_told();
    let _ = roster.held_if_changed();
    assert!(device.key_file(&b), "the premise: b's key file is kept");

    let change = Arc::new(AtomicBool::new(false));
    device.script(|s| {
        s.enables
            .push_back(Reply::Gated(Arc::clone(&change), Ok(None)));
        s.listed = vec![view(&human()), as_default(&a)];
    });
    set(&mut roster, &b, true, 10).await;
    roster.add(AddAct::ListOpened, 11);
    roster.turn(12).await;
    assert_eq!(
        tags(&roster.take_change_told(), &names),
        ["Profile(default=a;human,a)", "Left(b)"],
        "the list un-holds b while its Turn on runs"
    );
    assert!(roster.held().all(|e| e != &b), "b is not held");

    change.store(true, Ordering::SeqCst);
    roster.turn(20).await;
    assert_eq!(
        tags(&roster.take_change_told(), &names),
        [
            "Profile(default=a;human,a)",
            "EnabledEnded(b,on,Done)",
            "Profile(default=a;human,a)"
        ],
        "the facts again, the end, the read back"
    );
    for now in 21..30 {
        roster.turn(now).await;
    }
    assert!(!device.leased(&b).await, "not held: nothing leases b");

    device.script(|s| s.listed = vec![view(&human()), as_default(&a), view(&b)]);
    roster.add(AddAct::ListOpened, 30);
    let mut now = 31;
    for _ in 0..60 {
        roster.turn(now).await;
        now += 1_000;
        if device.leased(&b).await {
            break;
        }
    }
    assert!(roster.held().any(|e| e == &b), "b is held again");
    assert!(device.leased(&b).await, "and leased");
}
