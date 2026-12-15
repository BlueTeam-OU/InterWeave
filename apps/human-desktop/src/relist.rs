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
//! routed and turned like any other, and a line saying what came of it
//! ([`what_came_of`]) is said once they are handed to the window: the
//! one above when every held identity listed its summaries again,
//! `summaries not listed again: <failure>` when one could not, and
//! `nothing to list` when no identity listed anything. Compiled under this app's `test-hooks`
//! feature, off by default, as `src/refuse_writes.rs` is, and under
//! `cfg(test)` for its unit tests (src/lib.rs), so the binary a
//! workspace test run builds carries none of it;
//! `tools/checks/check_shipped_test_hooks.sh` fails a shipped build whose
//! graph turns it on (desktop-e2e's
//! `the_client_this_suite_starts_has_no_relist_hook`, in
//! `tests/desktop-e2e/tests/human_app/lifecycle.rs`, sends that binary
//! SIGUSR2 and expects its default action).

use std::sync::mpsc;

use interweave_human_app_core::{Facade, Routed, Update};
use tokio::signal::unix::{SignalKind, signal};

/// The line, as the facade thread reports it (the window's report puts
/// `human-desktop: ` before it), once a relist's updates are handed to
/// the window and every held identity listed its summaries again: what
/// a tester waits on to know the signal landed and the listing was made.
pub(crate) const LISTED_AGAIN: &str = "test-hooks: summaries listed again (UnreadInStore)";

/// The head of the line said instead when an identity's summaries could
/// not be listed again (`Update::UnreadNotListed`); the failure's class
/// follows it.
pub(crate) const NOT_LISTED_AGAIN: &str = "test-hooks: summaries not listed again: ";

/// The line said instead when the relist listed nothing for any identity.
pub(crate) const NOTHING_LISTED: &str = "test-hooks: nothing to list";

/// Make `side` list every held identity's summaries again, hand the
/// updates to the window through `routed`, then say what came of them
/// ([`what_came_of`]) through `report`: after, so a tester who reads the
/// line finds the updates already handed on, and through `report` so a
/// unit test hears the line the window's report prints
/// (`a_relist_that_cannot_list_says_the_failure`).
pub(crate) fn hand_on(side: &mut impl Facade, routed: impl Fn(Routed), report: fn(&str)) {
    let relisted = side.relist_as_unread_in_store();
    let line = what_came_of(&relisted);
    routed(relisted);
    report(&line);
}

/// The line a relist's `routed` updates earn: [`LISTED_AGAIN`] only when
/// every identity's updates hold `SummariesListed`; else the first
/// failure an identity's updates hold, after [`NOT_LISTED_AGAIN`]; else
/// [`NOTHING_LISTED`] when no identity's updates hold a listing (none
/// held, or an empty answer). An identity whose updates hold neither a
/// listing nor a failure says the line naming that
/// (`a_relist_line_says_what_came_of_it`).
pub(crate) fn what_came_of(routed: &Routed) -> String {
    let listed = |updates: &[Update]| {
        updates
            .iter()
            .any(|u| matches!(u, Update::SummariesListed { .. }))
    };
    if let Some(failure) = routed
        .iter()
        .flat_map(|(_, updates)| updates)
        .find_map(|u| match u {
            Update::UnreadNotListed(failure) => Some(failure),
            _ => None,
        })
    {
        return format!("{NOT_LISTED_AGAIN}{failure:?}");
    }
    if routed.iter().all(|(_, updates)| !listed(updates)) {
        return NOTHING_LISTED.to_owned();
    }
    if routed.iter().all(|(_, updates)| listed(updates)) {
        return LISTED_AGAIN.to_owned();
    }
    format!("{NOT_LISTED_AGAIN}an identity listed nothing")
}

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

    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex, PoisonError};
    use std::time::{Duration, Instant};

    use interweave_human_app_core::test_hooks::{Fault, StoreFaults};
    use interweave_human_app_core::{FacadeSide, Failure, Update};
    use interweave_human_store::{
        AppMessageId, HumanStore, InboundKind, InboundOrigin, NewInbound, StoreOptions,
    };
    use interweave_human_transport_client::{ClientConfig, ClientEvent, TransportClient};
    use interweave_local_client_fake::{FakeConfig, FakeEndpoint, FakeNetwork};
    use interweave_profile_identity::ProfileIdentity;
    use interweave_test_support::endpoint_keys::endpoint_id;
    use interweave_transport_api::{EndpointId, MediaType};

    use super::{LISTED_AGAIN, NOT_LISTED_AGAIN, NOTHING_LISTED, on_sigusr2, what_came_of};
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

    /// The line each shape of a relist's answer earns: listed for every
    /// identity, a failure, nothing, and one identity of two listing
    /// nothing.
    #[test]
    fn a_relist_line_says_what_came_of_it() {
        let listed = || Update::SummariesListed {
            summaries: Vec::new(),
            counted_through: None,
            undecodable: 0,
            kept: 0,
        };
        let event = || Update::Client(ClientEvent::UnreadInStore { not_handed_over: 0 });
        let other = endpoint_id("other");
        assert_eq!(what_came_of(&Vec::new()), NOTHING_LISTED);
        assert_eq!(what_came_of(&vec![(human(), Vec::new())]), NOTHING_LISTED);
        assert_eq!(
            what_came_of(&vec![(human(), vec![event(), listed()])]),
            LISTED_AGAIN
        );
        assert_eq!(
            what_came_of(&vec![
                (human(), vec![event(), listed()]),
                (
                    other.clone(),
                    vec![
                        event(),
                        Update::UnreadNotListed(Failure::StorageUnavailable)
                    ]
                ),
            ]),
            format!("{NOT_LISTED_AGAIN}StorageUnavailable")
        );
        assert_eq!(
            what_came_of(&vec![
                (human(), vec![event(), listed()]),
                (other, vec![event()]),
            ]),
            format!("{NOT_LISTED_AGAIN}an identity listed nothing")
        );
    }

    /// What the relist's thread tests report: each reporter keeps the
    /// relist lines of its own test, so the two running at once never
    /// read each other's.
    static LISTED_LINES: Mutex<Vec<String>> = Mutex::new(Vec::new());
    static FAILED_LINES: Mutex<Vec<String>> = Mutex::new(Vec::new());

    fn keep(lines: &Mutex<Vec<String>>, line: &str) {
        if line.starts_with("test-hooks: ") {
            lines
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(line.to_owned());
        }
    }

    /// The facade thread over a fake network and a store holding one
    /// unread text for the identity, its side given `faults`, reporting
    /// to `report`.
    fn thread_over_one_unread(faults: Arc<StoreFaults>, report: fn(&str)) -> FacadeThread {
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
        FacadeThread::spawn(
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
                Ok(FacadeSide::new(client, || 1_786_600_000_000).with_store_faults(faults))
            },
            || Ok(true),
            Arc::new(|| {}),
            report,
        )
        .expect("the facade thread")
    }

    /// The relist lines `lines` holds once it holds one, within the
    /// deadline.
    fn until_line(lines: &Mutex<Vec<String>>) -> Vec<String> {
        let deadline = Instant::now() + Duration::from_secs(30);
        loop {
            let held = lines.lock().unwrap_or_else(PoisonError::into_inner).clone();
            if !held.is_empty() {
                return held;
            }
            assert!(Instant::now() < deadline, "no relist line was reported");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// The desktop command routes: a relist sent to the facade thread
    /// comes back to the window as the event and the summaries the
    /// store holds, for the identity the side speaks as, the unread row
    /// counted, and the line said is [`LISTED_AGAIN`]. Mutations (as
    /// run): [`super::hand_on`], which the facade thread's `Relist` arm
    /// calls, without its `routed` call -- nothing comes back and the test
    /// fails at its deadline, while the failure case beside it, its line
    /// still said, fails at once on its `UnreadNotListed` assertion;
    /// `FacadeThread::relister` sending nothing -- both fail at their
    /// deadline.
    #[test]
    fn a_relist_comes_back_to_the_window_as_the_summaries_listed_again() {
        fn report(line: &str) {
            keep(&LISTED_LINES, line);
        }
        let thread = thread_over_one_unread(Arc::new(StoreFaults::default()), report);
        // Taken up after the start, whenever it is sent: the start's own
        // updates carry no `UnreadInStore`, so the summaries after that
        // event are the relist's.
        let deadline = Instant::now() + Duration::from_secs(30);
        let relist = thread.relister();
        assert!(relist(), "the facade thread takes it");
        let mut event = false;
        'listed: loop {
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
                        break 'listed;
                    }
                    _ => {}
                }
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(until_line(&LISTED_LINES), [LISTED_AGAIN]);
    }

    /// A relist whose listing fails -- the store's unread listing laid to
    /// fail (app-core's `StoreFaults::set_unread_listing`) -- hands the
    /// window `UnreadNotListed` and says so, naming the failure, never
    /// [`LISTED_AGAIN`]. Mutation (as run): [`super::hand_on`] reporting
    /// [`LISTED_AGAIN`] whatever came of it -- this fails on the line.
    #[test]
    fn a_relist_that_cannot_list_says_the_failure() {
        fn report(line: &str) {
            keep(&FAILED_LINES, line);
        }
        // The start reads under its own fault (`set_start_listing`), so
        // laying this one first fails the relist's listing alone.
        let faults = Arc::new(StoreFaults::default());
        faults.set_unread_listing(Fault::Fail);
        let thread = thread_over_one_unread(faults, report);
        let deadline = Instant::now() + Duration::from_secs(30);
        assert!(thread.relister()(), "the facade thread takes it");
        let mut not_listed = false;
        let lines = loop {
            assert!(Instant::now() < deadline, "the relist never came back");
            for message in thread.take() {
                if let FromFacade::Update(_, update) = message {
                    not_listed |= matches!(*update, Update::UnreadNotListed(_));
                }
            }
            let lines = FAILED_LINES
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone();
            if !lines.is_empty() {
                break lines;
            }
            std::thread::sleep(Duration::from_millis(20));
        };
        // The line is said after the updates are handed on.
        for message in thread.take() {
            if let FromFacade::Update(_, update) = message {
                not_listed |= matches!(*update, Update::UnreadNotListed(_));
            }
        }
        assert!(not_listed, "the window is told UnreadNotListed");
        assert_eq!(lines, [format!("{NOT_LISTED_AGAIN}StorageUnavailable")]);
    }
}
