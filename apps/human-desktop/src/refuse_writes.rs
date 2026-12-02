// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! TEST/DEBUG BUILDS ONLY: SIGUSR1 makes the open store refuse every write
//! from then on, as a failing medium does, so the storage-degraded session
//! notice rises through the real path (the migration notice's acceptance
//! item 9, `design/2026-11-19-stage22-migration-notice.md` section 9).
//!
//! ```text
//! cargo build -p interweave-human-desktop --features test-hooks
//! kill -USR1 <pid of human-desktop>
//! ```
//!
//! The refusal lasts until the process ends; the next start opens a
//! writable store. Compiled under this app's `test-hooks` feature, off by
//! default; `tools/checks/check_shipped_test_hooks.sh` fails a shipped
//! build whose graph turns it on, and a release command line that gains a
//! feature flag. The lib's own unit-test build compiles this module
//! without the feature (`cfg(test)`, src/lib.rs), so CI's workspace clippy
//! and test runs build and run the tests below while the binary, which
//! links the lib built without `cfg(test)`, carries none of it
//! (desktop-e2e's `the_client_this_suite_starts_has_no_write_refusal_hook`
//! sends that binary SIGUSR1 and expects its default action).

use std::sync::mpsc;

use interweave_human_store::HumanStore;
use tokio::signal::unix::{SignalKind, signal};

/// Refuse writes on `store` and say so: the one stderr line the tester
/// reads to know the signal landed. What the signal calls, so a test can
/// reach it without a signal.
pub(crate) fn refuse_now(store: &mut HumanStore) -> String {
    match store.refuse_writes() {
        Ok(health) => {
            format!("human-desktop: test-hooks: the store now refuses writes ({health:?})")
        }
        Err(e) => {
            format!("human-desktop: test-hooks: the store could not be made to refuse writes: {e}")
        }
    }
}

/// Watch SIGUSR1 from a thread of its own, holding a handle on the one
/// open store (every handle shares its connection). Returns once the
/// handler is installed, so a signal sent after it is caught rather than
/// given its default action, which ends the process.
pub(crate) fn on_sigusr1(store: &HumanStore) {
    let mut store = store.handle_speaking_as(store.identity().clone());
    let (installed, wait) = mpsc::sync_channel::<Result<(), String>>(1);
    let spawned = std::thread::Builder::new()
        .name("human-refuse-writes".to_owned())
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
                let mut stream = match signal(SignalKind::user_defined1()) {
                    Ok(stream) => stream,
                    Err(e) => {
                        let _ = installed.send(Err(e.to_string()));
                        return;
                    }
                };
                let _ = installed.send(Ok(()));
                while stream.recv().await.is_some() {
                    eprintln!("{}", refuse_now(&mut store));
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
        eprintln!("human-desktop: test-hooks: SIGUSR1 cannot be watched: {e}");
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use interweave_human_store::{HumanStore, StorageHealth, StoreOptions};
    use interweave_test_support::endpoint_keys::endpoint_id;

    use super::{on_sigusr1, refuse_now};

    fn store() -> HumanStore {
        HumanStore::open_in_memory(&endpoint_id("human"), StoreOptions::default()).expect("store")
    }

    #[test]
    fn the_line_names_the_degraded_store() {
        let mut store = store();
        assert_eq!(store.health(), StorageHealth::Healthy);
        let line = refuse_now(&mut store);
        assert!(line.contains("refuses writes (Degraded)"), "{line}");
        assert_eq!(store.health(), StorageHealth::Degraded);
    }

    /// The real signal, raised at this process by `kill(1)` after the
    /// handler is installed, so a delivery is caught rather than ending
    /// the test process. Mutation: the watch loop's arm without its
    /// `refuse_now` call leaves the store healthy and this test fails
    /// at its deadline.
    #[test]
    fn sigusr1_degrades_the_store_the_watch_holds_a_handle_on() {
        let store = store();
        on_sigusr1(&store);
        let status = std::process::Command::new("kill")
            .args(["-USR1", &std::process::id().to_string()])
            .status()
            .expect("kill(1) runs");
        assert!(status.success());
        let deadline = Instant::now() + Duration::from_secs(10);
        while store.health() != StorageHealth::Degraded {
            assert!(
                Instant::now() < deadline,
                "the signal never reached the store"
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}
