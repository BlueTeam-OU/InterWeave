// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The human client's admin budget against the real daemon process
//! (human-client-ui.md §8, A 2026-12-02): a burst of admin calls through
//! the budget is never refused `Overloaded`, while the same burst with
//! none mostly is. Each call ends its port as the client's calls do: its
//! close asked with the answer and not waited for. Under the budget the slot is
//! held until that close ends, and the daemon frees a connection's place
//! before it ends the stream (`LOCAL-CLIENT.md` §5), so the budget lends
//! no place the daemon still counts. Without one the asked close is
//! dropped, which ends the connection at once; the daemon frees its place
//! when it reads that end. The counts are printed, as §8 cites them
//! (#814, request 01a23a45).

#![cfg(unix)]
#![allow(clippy::expect_used, clippy::panic)]

use std::collections::{BTreeMap, BTreeSet};
use std::future::Future;

use futures_util::FutureExt as _;

use interweave_human_transport_client::{AdminBudget, budget_for};
use interweave_local_client_api::{AdminBinding as _, AdminCapability, AdminPort};
use interweave_transport_api::{TransportError, TransportIdentity};

mod common;

use common::{Home, human, stranger};

/// How many assertions each burst asks at once: the profile's bound on
/// held identities, each asserting at start-up.
const BURST: usize = 64;

/// A one-endpoint profile at the default `ipc` limits
/// (`max_admin_clients` 4).
fn profile(trusted: &TransportIdentity) -> String {
    format!(
        "schema_version: 2
profile: {{ name: e2e }}
trust: {{ policy: static-allowlist, allowed_peers: [\"{}\"] }}
endpoints:
  default_direct_endpoint: human
  entries:
    - {{ key: 12D3KooWK26ch85cLfzj6U4MegkVaGjpTcecHrnDX1zeFV3DCycr.key, alias: human, enabled: true, advertise: false }}
channels: {{ desired: [] }}
discovery: {{ providers: [] }}
transport: {{ listen: {{ addresses: [\"/ip4/127.0.0.1/tcp/0\"] }} }}
",
        trusted.as_str()
    )
}

/// [`BURST`] advertise assertions at once, each on a connection of its
/// own opened by `open` and ended as the client's calls end theirs, and
/// their outcomes counted by kind.
async fn burst<F, Fut, P>(open: F) -> BTreeMap<String, usize>
where
    F: Fn() -> Fut + Clone + Send + 'static,
    Fut: Future<Output = Result<P, TransportError>> + Send,
    P: AdminPort + Send + 'static,
{
    let tasks: Vec<_> = (0..BURST)
        .map(|_| {
            let open = open.clone();
            tokio::spawn(async move {
                match open().await {
                    Ok(port) => {
                        let answer = match port.set_endpoint_advertise(human(), false).await {
                            Ok(()) => "ok".to_owned(),
                            Err(e) => format!("asserted {e:?}"),
                        };
                        // The close asked, polled once, not waited for.
                        let mut close = std::pin::pin!(port.close());
                        let _ = close.as_mut().now_or_never();
                        answer
                    }
                    Err(e) => format!("opened {e:?}"),
                }
            })
        })
        .collect();
    let mut outcomes = BTreeMap::new();
    for task in tasks {
        *outcomes.entry(task.await.expect("the task")).or_insert(0) += 1;
    }
    outcomes
}

fn overloaded(outcomes: &BTreeMap<String, usize>) -> usize {
    outcomes.get("opened Overloaded").copied().unwrap_or(0)
}

/// Through the budget (3 at the default limit of 4) no assertion of a
/// burst of 64 is refused, where without one the daemon admits 4 at once
/// and refuses the rest; every outcome is an answer or an `Overloaded`
/// open. The budget's burst runs first, so no connection the control
/// dropped is still counted when it starts. The control is the burst
/// without the budget: its refusals show the daemon's limit was reached,
/// so the comparison measured something. Mutations: a budget of 64
/// (`AdminBudget::new(binding, BURST)`) refuses as often as the control;
/// the slot given on before the port's close ended, at the drop of the
/// port or of its close (`Held` and `Closing` in `admin_budget.rs`).
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_burst_through_the_budget_is_never_refused() {
    let home = Home::new("e2e");
    home.write_key();
    home.write_config(&profile(&stranger()));
    let mut daemon = home.start(&[]);
    daemon.serving(&home).await;

    let budget = AdminBudget::new(home.binding(), budget_for(Some(4)));
    let budgeted = burst(move || {
        let budget = budget.clone();
        async move {
            budget
                .admin(BTreeSet::from([AdminCapability::Endpoints]))
                .await
        }
    })
    .await;
    let raw = home.binding();
    let control = burst(move || {
        let raw = raw.clone();
        async move {
            raw.admin(BTreeSet::from([AdminCapability::Endpoints]))
                .await
        }
    })
    .await;
    println!("no budget: {control:?}");
    println!("budget of {}: {budgeted:?}", budget_for(Some(4)));
    daemon.terminate().await;

    for outcomes in [&control, &budgeted] {
        assert_eq!(
            outcomes.get("ok").copied().unwrap_or(0) + overloaded(outcomes),
            BURST,
            "only answers and Overloaded opens: {outcomes:?}"
        );
    }
    assert!(
        overloaded(&control) > BURST / 2,
        "the premise: without the budget the daemon's limit is reached: {control:?}"
    );
    assert_eq!(
        overloaded(&budgeted),
        0,
        "the budget lends no place the daemon still counts: {budgeted:?} against {control:?}"
    );
}
