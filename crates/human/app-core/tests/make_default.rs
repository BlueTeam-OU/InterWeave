// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! Make default and its Undo (cards §5.2: Make default, "A default that
//! is no identity", "While a change runs"; Q-B3): the roster changes the
//! profile's default on a connection of its own, polled, over the device
//! of `changes/mod.rs`, its default change and its list scripted.
//!
//! What this does NOT prove: the daemon's `set_default` (the scripted
//! port answers as the contract says), a window, the snackbar's Undo
//! (ui-model's), the desktop's facade thread.

#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

mod changes;
mod common;

use std::time::Duration;

use changes::{Device, Reply, Step, human, started, view};
use interweave_human_app_core::{AddAct, IdentityAct, IdentityTold, Roster};
use interweave_human_ui_model::{DefaultEnding, IdentityKey, ProfileFacts, RemoveEnding};
use interweave_local_client_api::{EndpointRemoveChange, EndpointRemoveRefusal};
use interweave_test_support::endpoint_keys::endpoint_id;
use interweave_transport_api::{EndpointId, TransportError};

type Held = Roster<changes::Data, changes::Admins>;

fn ended(to: &EndpointId, ending: DefaultEnding) -> IdentityTold {
    IdentityTold::DefaultEnded {
        to: to.clone(),
        ending,
    }
}

async fn make_default(roster: &mut Held, to: &EndpointId, now: u64) {
    roster
        .change(IdentityAct::MakeDefault(to.clone()), now, now)
        .await;
}

/// The default changes, as `told` names them.
fn default_ends(told: Vec<IdentityTold>) -> Vec<IdentityTold> {
    told.into_iter()
        .filter(|t| matches!(t, IdentityTold::DefaultEnded { .. }))
        .collect()
}

/// The identity the held list names the default, if any.
fn told_default(roster: &mut Held) -> Option<String> {
    roster
        .held_if_changed()
        .expect("told again")
        .iter()
        .find(|h| h.is_default)
        .map(|h| h.key.as_str().to_owned())
}

/// Make default moves the default: `set_default` is asked for it, it
/// ends done, and the held list names it the default; the Undo, a change
/// back to the previous by its id, moves it back. Mutation: the roster's
/// default not moved on `Set` -- the held list names the old.
#[tokio::test]
async fn make_default_moves_the_default_and_its_undo_moves_it_back() {
    let device = Device::new(2);
    let (a, b) = (device.added(0), device.added(1));
    let mut roster = device.roster(Some(a.clone()));
    started(&mut roster).await;
    let _ = roster.held_if_changed();
    make_default(&mut roster, &b, 10).await;
    assert_eq!(
        default_ends(roster.take_change_told()),
        [ended(&b, DefaultEnding::Done)]
    );
    assert_eq!(told_default(&mut roster).as_deref(), Some(b.as_str()));
    make_default(&mut roster, &a, 11).await;
    assert_eq!(
        default_ends(roster.take_change_told()),
        [ended(&a, DefaultEnding::Done)]
    );
    assert_eq!(told_default(&mut roster).as_deref(), Some(a.as_str()));
    let asked: Vec<Step> = device
        .log
        .steps()
        .into_iter()
        .filter(|s| matches!(s, Step::Default(_)))
        .collect();
    assert_eq!(asked, [Step::Default(Some(b)), Step::Default(Some(a))]);
}

/// Two identities, no switch ever made: Make default on the other moves
/// nothing at the next start, the identity in front then being the one
/// in front when the client closed (STATE.md, one client process,
/// several identities, A 2026-12-18), since the start that read no row
/// wrote the one it put in front. Mutation: `Roster::new` without that
/// write -- the next start reads no row and resolves the new default.
#[tokio::test]
async fn a_start_with_no_row_writes_the_front_and_make_default_moves_nothing_at_the_next() {
    let device = Device::new(1);
    let a = device.added(0);
    let mut roster = device.roster(Some(human()));
    started(&mut roster).await;
    assert_eq!(roster.front(), &human());
    make_default(&mut roster, &a, 10).await;
    assert_eq!(
        default_ends(roster.take_change_told()),
        [ended(&a, DefaultEnding::Done)],
        "the premise: the default moved"
    );
    drop(roster);

    let restarted = device.roster(Some(a));
    assert_eq!(restarted.front(), &human(), "in front as when it closed");
}

/// A change the device refuses changes nothing: it ends refused, and the
/// default is what it was. One whose answer is lost and whose list read
/// back does not answer either ends unknown, the default left as it was
/// until a list says. Mutation: the default moved on every end -- the
/// held list names the refused one.
#[tokio::test]
async fn a_refused_make_default_changes_nothing() {
    let device = Device::new(2);
    let (a, b) = (device.added(0), device.added(1));
    device.script(|s| {
        s.defaults
            .push_back(Reply::Now(Err(TransportError::EndpointDisabled)));
        s.defaults
            .push_back(Reply::Now(Err(TransportError::Internal)));
        s.lists.push_back(Reply::Now(Err(TransportError::Internal)));
    });
    let mut roster = device.roster(Some(a.clone()));
    started(&mut roster).await;
    let _ = roster.held_if_changed();
    make_default(&mut roster, &b, 10).await;
    assert_eq!(
        default_ends(roster.take_change_told()),
        [ended(&b, DefaultEnding::Refused)]
    );
    make_default(&mut roster, &b, 11).await;
    for now in 12..15 {
        roster.turn(now).await;
    }
    assert_eq!(
        default_ends(roster.take_change_told()),
        [ended(&b, DefaultEnding::Unknown)]
    );
    roster.turn(16).await;
    let held = roster.held_if_changed();
    assert!(
        held.is_none_or(|held| held
            .iter()
            .any(|h| h.is_default && h.key.as_str() == a.as_str())),
        "the default stays"
    );
}

/// Make default is refused, with nothing asked of the device, on an
/// endpoint neither held nor named by the newest list, and on a partly
/// removed identity; a route the list names that is no identity -- an
/// Undo's target (Q-B3) -- is asked. Mutation: the partly removed guard
/// dropped -- `set_default` is asked for it.
#[tokio::test]
async fn make_default_is_refused_on_an_identity_not_held_or_partly_removed() {
    let device = Device::new(1);
    let a = device.added(0);
    let route = endpoint_id("agent");
    device.script(|s| {
        s.removes
            .push_back(Reply::Now(Ok(EndpointRemoveChange::Refused {
                reason: EndpointRemoveRefusal::Default,
                detail: "the default".to_owned(),
            })));
        s.listed = vec![view(&human()), view(&a), view(&route)];
    });
    let mut roster = device.roster(None).cleaning();
    started(&mut roster).await;
    roster.change(IdentityAct::Remove(a.clone()), 5, 5).await;
    assert!(
        roster
            .take_change_told()
            .contains(&IdentityTold::RemoveEnded {
                identity: a.clone(),
                ending: RemoveEnding::UnfinishedRows
            }),
        "the premise: a is partly removed"
    );
    let stranger = endpoint_id("stranger");
    make_default(&mut roster, &stranger, 10).await;
    make_default(&mut roster, &a, 11).await;
    assert_eq!(
        default_ends(roster.take_change_told()),
        [
            ended(&stranger, DefaultEnding::Refused),
            ended(&a, DefaultEnding::Refused)
        ]
    );
    assert_eq!(device.log.count(|s| matches!(s, Step::Default(_))), 0);
    make_default(&mut roster, &route, 12).await;
    assert_eq!(
        default_ends(roster.take_change_told()),
        [ended(&route, DefaultEnding::Done)]
    );
    assert_eq!(
        device
            .log
            .count(|s| *s == Step::Default(Some(route.clone()))),
        1
    );
}

/// A list read that started before a change of the default ended, and
/// was answered from the profile as it was then -- the old default --
/// does not take the default back: the list's answer and the change's
/// are both ready before one turn, the change polled first, and after
/// the turn the roster's default and the last facts told name the new
/// one, so a Remove of it is refused as the default's, with its key at
/// its path. Mutation: the list's default taken whatever the read's
/// start -- the old default comes back and the Remove runs on the new.
#[tokio::test]
async fn a_list_read_before_a_change_ended_keeps_the_changed_default() {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    let device = Device::new(2);
    let (a, b) = (device.added(0), device.added(1));
    let as_default = |e: &EndpointId| {
        let mut v = view(e);
        v.default = true;
        v
    };
    let before = vec![view(&human()), as_default(&a), view(&b)];
    device.script(|s| s.listed.clone_from(&before));
    let mut roster = device.roster(Some(a.clone())).cleaning();
    started(&mut roster).await;
    let _ = roster.take_change_told();

    let gate = Arc::new(AtomicBool::new(false));
    device.script(|s| {
        s.lists
            .push_back(Reply::Gated(Arc::clone(&gate), Ok(before.clone())));
        s.defaults
            .push_back(Reply::Gated(Arc::clone(&gate), Ok(())));
        // What the daemon answers once the change applied.
        s.listed = vec![view(&human()), view(&a), as_default(&b)];
    });
    // A list moment: the read starts, and is asked of the device, before
    // the change is.
    roster.add(AddAct::ListOpened, 5);
    roster.turn(6).await;
    make_default(&mut roster, &b, 7).await;
    let asked: Vec<Step> = device
        .log
        .steps()
        .into_iter()
        .filter(|s| matches!(s, Step::Listed | Step::Default(_)))
        .collect();
    assert_eq!(
        asked.last_chunk::<2>(),
        Some(&[Step::Listed, Step::Default(Some(b.clone()))]),
        "the premise: the read asked before the change"
    );
    assert!(default_ends(roster.take_change_told()).is_empty());

    gate.store(true, Ordering::SeqCst);
    roster.turn(8).await;
    let told = roster.take_change_told();
    assert!(
        told.contains(&ended(&b, DefaultEnding::Done)),
        "the premise: the change ended in this turn: {told:?}"
    );
    let facts: Vec<&ProfileFacts> = told
        .iter()
        .filter_map(|t| match t {
            IdentityTold::Profile(f) => Some(f),
            _ => None,
        })
        .collect();
    assert_eq!(facts.len(), 1, "the premise: the read answered: {told:?}");
    assert_eq!(
        facts[0].default,
        Some(IdentityKey::new(b.as_str())),
        "the facts tell the new default"
    );
    assert_eq!(told_default(&mut roster).as_deref(), Some(b.as_str()));

    roster.change(IdentityAct::Remove(b.clone()), 9, 9).await;
    assert!(
        roster
            .take_change_told()
            .contains(&IdentityTold::RemoveEnded {
                identity: b.clone(),
                ending: RemoveEnding::Refused
            }),
        "a Remove of the default is refused"
    );
    assert!(device.key_file(&b), "its key is at its path");
}

/// One change at a time: a second asked while the first's answer is
/// waited for is refused, and nothing more is asked of the device.
/// Mutation: the running guard dropped -- a second `set_default`.
#[tokio::test]
async fn a_second_change_while_one_runs_is_refused() {
    let device = Device::new(2);
    let (a, b) = (device.added(0), device.added(1));
    device.script(|s| s.defaults.push_back(Reply::Holds));
    let mut roster = device.roster(None);
    started(&mut roster).await;
    make_default(&mut roster, &a, 10).await;
    make_default(&mut roster, &b, 11).await;
    assert_eq!(
        default_ends(roster.take_change_told()),
        [ended(&b, DefaultEnding::Refused)]
    );
    assert_eq!(device.log.count(|s| matches!(s, Step::Default(_))), 1);
}

/// The change holds no identity's turn: while it is never answered, a
/// message to the first identity is drained and committed unread. Run on
/// a thread of its own and waited for with `recv_timeout`. Mutation: the
/// change polled until it ends inside the act -- it never returns.
#[test]
fn the_change_holds_no_identitys_turn() {
    let (done, finished) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("a runtime");
        runtime.block_on(async {
            let device = Device::new(1);
            let a = device.added(0);
            device.script(|s| s.defaults.push_back(Reply::Holds));
            let mut roster = device.roster(None);
            started(&mut roster).await;
            make_default(&mut roster, &a, 5).await;
            device.deliver(&human(), 1).await;
            for now in 6..40 {
                roster.turn(now).await;
                if device.unread_of(&human()) > 0 {
                    break;
                }
            }
            assert_eq!(device.unread_of(&human()), 1, "the first drained it");
            assert!(
                default_ends(roster.take_change_told()).is_empty(),
                "the change waits"
            );
        });
        let _ = done.send(());
    });
    finished
        .recv_timeout(Duration::from_secs(60))
        .expect("the turns ran while the change was waited for");
}
