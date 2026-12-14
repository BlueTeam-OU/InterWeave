// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! TEST/DEBUG BUILDS ONLY: SIGUSR2 makes every held identity list its
//! conversation summaries again, as the client's
//! `ClientEvent::UnreadInStore` makes it (app-core's
//! `Roster::relist_as_unread_in_store`), for the start window's
//! acceptance item 13b (c) and (g)
//! (`design/2026-10-27-start-window.md` section 10). The client raises
//! that event only when a session closes over more handed-back rows than
//! it holds, which no test brings about in a running app.
//!
//! ```text
//! cargo build -p interweave-human-desktop --features test-hooks
//! kill -USR2 <pid of human-desktop>
//! human-desktop: test-hooks: summaries listed again (UnreadInStore)
//! ```
//!
//! The signal reaches the facade thread as a command on its own channel
//! ([`crate::facade_thread::ToFacade::Relist`]), so the updates are
//! routed and turned like any other, and the line above is said once
//! they are handed to the window. Compiled under this app's `test-hooks`
//! feature, off by default, as `src/refuse_writes.rs` is, and under
//! `cfg(test)` for its unit tests (src/lib.rs), so the binary a
//! workspace test run builds carries none of it;
//! `tools/checks/check_shipped_test_hooks.sh` fails a shipped build whose
//! graph turns it on (desktop-e2e's
//! `the_client_this_suite_starts_has_no_relist_hook`, in
//! `tests/desktop-e2e/tests/human_app/lifecycle.rs`, sends that binary
//! SIGUSR2 and expects its default action).

use std::sync::mpsc;

use tokio::signal::unix::{SignalKind, signal};

/// The line said on standard error once a relist's updates are handed
/// to the window: what a tester waits on to know the signal landed.
pub(crate) const LISTED_AGAIN: &str =
    "human-desktop: test-hooks: summaries listed again (UnreadInStore)";

/// Watch SIGUSR2 from a thread of its own, calling `relist` at each
/// delivery; `relist` answers false once the facade thread has ended,
/// and the watch then stops. Returns once the handler is installed, so a
/// signal sent after it is caught rather than given its default action,
/// which ends the process.
pub(crate) fn on_sigusr2(relist: impl Fn() -> bool + Send + 'static) {
    let (installed, wait) = mpsc::sync_channel::<Result<(), String>>(1);
    let spawned = std::thread::Builder::new()
        .name("human-relist".to_owned())
        .spawn(move || {
            let runtime = match tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                Ok(runtime) => runtime,
                Err(e) => {
                    let _ = installed.send(Err(e.to_string()));
                    return;
                }
            };
            runtime.block_on(async {
                let mut stream = match signal(SignalKind::user_defined2()) {
                    Ok(stream) => stream,
                    Err(e) => {
                        let _ = installed.send(Err(e.to_string()));
                        return;
                    }
                };
                let _ = installed.send(Ok(()));
                while stream.recv().await.is_some() {
                    if !relist() {
                        eprintln!("human-desktop: test-hooks: SIGUSR2 came after the facade ended");
                        break;
                    }
                }
            });
        });
    let outcome = match spawned {
        Ok(_) => wait
            .recv()
            .unwrap_or_else(|_| Err("the watching thread ended".to_owned())),
        Err(e) => Err(e.to_string()),
    };
    if let Err(e) = outcome {
        eprintln!("human-desktop: test-hooks: SIGUSR2 cannot be watched: {e}");
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::panic)]

    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::{Duration, Instant};

    use interweave_human_app_core::{FacadeSide, Update};
    use interweave_human_store::{
        AppMessageId, HumanStore, InboundKind, InboundOrigin, NewInbound, StoreOptions,
    };
    use interweave_human_transport_client::{ClientConfig, ClientEvent, TransportClient};
    use interweave_local_client_fake::{FakeConfig, FakeEndpoint, FakeNetwork};
    use interweave_profile_identity::ProfileIdentity;
    use interweave_test_support::endpoint_keys::endpoint_id;
    use interweave_transport_api::{EndpointId, MediaType};

    use super::on_sigusr2;
    use crate::facade_thread::{FacadeThread, FromFacade};

    fn human() -> EndpointId {
        endpoint_id("human")
    }

    /// The real signal, raised at this process by `kill(1)` after the
    /// handler is installed, so a delivery is caught rather than ending
    /// the test process. Mutation (as run): the watch loop's arm without
    /// its `relist` call -- this test fails at its deadline.
    #[test]
    fn sigusr2_calls_the_relist_the_watch_holds() {
        let calls = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&calls);
        on_sigusr2(move || {
            counted.fetch_add(1, Ordering::SeqCst);
            true
        });
        let status = std::process::Command::new("kill")
            .args(["-USR2", &std::process::id().to_string()])
            .status()
            .expect("kill(1) runs");
        assert!(status.success());
        let deadline = Instant::now() + Duration::from_secs(10);
        while calls.load(Ordering::SeqCst) == 0 {
            assert!(
                Instant::now() < deadline,
                "the signal never reached the relist"
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// The desktop command routes: a relist sent to the facade thread
    /// comes back to the window as the event and the summaries the
    /// store holds, for the identity the side speaks as, the unread row
    /// counted. Mutations (as run): the facade thread's `Relist` arm
    /// without its `routed` call -- nothing comes back and the test
    /// fails at its deadline; `FacadeThread::relister` sending nothing --
    /// the same.
    #[test]
    fn a_relist_comes_back_to_the_window_as_the_summaries_listed_again() {
        let config = || FakeConfig {
            peer: ProfileIdentity::generate()
                .transport_identity()
                .expect("peer"),
            endpoints: vec![FakeEndpoint::open(human(), false)],
            default_endpoint: Some(human()),
            queue_bound: 16,
        };
        let (a, _b) = FakeNetwork::pair(config(), config());
        let mut store =
            HumanStore::open_in_memory(&human(), StoreOptions::default()).expect("store");
        let id = "000000000000000000000000000000d1";
        store
            .commit_unread_inbound(&NewInbound {
                app_message_id: AppMessageId::parse(id.to_owned()).expect("an id"),
                origin: InboundOrigin {
                    peer: ProfileIdentity::generate()
                        .transport_identity()
                        .expect("a sender"),
                    endpoint: Some(human()),
                    channel: None,
                },
                media_type: Some(
                    MediaType::parse("application/vnd.interweave-human-chat+json;v=2")
                        .expect("media"),
                ),
                payload: format!(r#"{{"v":2,"kind":"text","app_message_id":"{id}","text":"hi"}}"#)
                    .into_bytes(),
                received_at: 1,
                kind: InboundKind::Text,
            })
            .expect("committed");
        let thread = FacadeThread::spawn(
            move || {
                let client = TransportClient::new(
                    a.clone(),
                    a,
                    store,
                    ClientConfig {
                        client_kind: "human-client".to_owned(),
                        endpoints: vec![human()],
                        channels: vec![],
                        max_payload_bytes: 49_152,
                    },
                    Box::new(|| 1_786_600_000_000),
                    0,
                )
                .expect("facade");
                Ok(FacadeSide::new(client, || 1_786_600_000_000))
            },
            || Ok(true),
            Arc::new(|| {}),
            |_| {},
        )
        .expect("the facade thread");
        // Taken up after the start, whenever it is sent: the start's own
        // updates carry no `UnreadInStore`, so the summaries after that
        // event are the relist's.
        let deadline = Instant::now() + Duration::from_secs(30);
        let relist = thread.relister();
        assert!(relist(), "the facade thread takes it");
        let mut event = false;
        loop {
            assert!(Instant::now() < deadline, "the relist never came back");
            for message in thread.take() {
                let FromFacade::Update(identity, update) = message else {
                    continue;
                };
                match *update {
                    Update::Client(ClientEvent::UnreadInStore { .. }) => {
                        assert_eq!(identity, human());
                        event = true;
                    }
                    Update::SummariesListed { summaries, .. } if event => {
                        assert_eq!(identity, human());
                        assert_eq!(summaries.len(), 1);
                        assert_eq!(summaries[0].unread, 1);
                        return;
                    }
                    _ => {}
                }
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}
