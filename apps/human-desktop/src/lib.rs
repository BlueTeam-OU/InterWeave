// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The desktop human client's composition root (plan section 18). Thin by
//! rule: the root's logic is `crates/human/app-core`; this crate holds the
//! command line, the profile's paths and store, the facade's thread and
//! runtime over the IPC binding, and the window's side.

#![forbid(unsafe_code)]

#[cfg(unix)]
pub mod app;
#[cfg(unix)]
pub mod daemon;
#[cfg(unix)]
pub mod facade_thread;
#[cfg(unix)]
pub mod ipc;
#[cfg(unix)]
pub mod refusal;
#[cfg(unix)]
pub mod run;
// TEST/DEBUG BUILDS ONLY: the acceptance-9 hook (src/refuse_writes.rs).
// Under `cfg(test)` too, so the lib's own unit-test build compiles and
// runs its tests with no feature; the binary links the lib built without
// `cfg(test)`, and run.rs calls the hook under the feature alone.
#[cfg(all(unix, any(test, feature = "test-hooks")))]
mod refuse_writes;
// TEST BUILDS ONLY: Move's race hook, watched as the refusal hook above is
// built (src/move_race.rs).
#[cfg(all(unix, any(test, feature = "test-hooks")))]
mod move_race;
// TEST/DEBUG BUILDS ONLY (tools/checks/check_shipped_test_hooks.sh;
// desktop-e2e's `the_client_this_suite_starts_has_no_relist_hook`):
// SIGUSR2's relist hook, built as the refusal hook above is
// (src/relist.rs); window.rs arms it under the feature alone.
#[cfg(all(unix, any(test, feature = "test-hooks")))]
mod relist;
#[cfg(unix)]
mod signals;
#[cfg(unix)]
pub mod startup;
// Compiled for its unit tests too, so the stamp the opening case reads is
// held by `cargo test` without the feature.
#[cfg(all(unix, any(feature = "ui-trace", test)))]
mod trace;
#[cfg(unix)]
mod window;
