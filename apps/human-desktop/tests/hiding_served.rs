// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The advertise assertion made before every lease (ADR-0061 decision 5),
//! made by the desktop's own session code against the runtime the daemon
//! runs, over its two sockets: plan §30 exit gate (b)'s desktop half for
//! a publish made to fail and made to hold, at the first lease and at the
//! re-lease after a restart (the note of 2026-11-29).
//!
//! The desktop is composed as `window.rs` composes it -- the profile
//! resolved by `startup::resolve`, the store opened by
//! `startup::open_store`, the roster built by `ipc::facade_over_ipc` on
//! the IPC binding, run on the real facade thread -- and what the window
//! is told is read off that thread's queue. The runtime is the home's
//! profile served in this process (`interweave_test_support::e2e::served`)
//! with the composition's `test-hooks` on, which is what makes its publish
//! fail or hold. That no lease is held is read on the runtime's side
//! (`ServedRuntime::try_lease_held`), never from what the window is told.
//!
//! The same cases over a scripted admin port are
//! `crates/human/transport-client/tests/hiding.rs`; what this adds is the
//! real IPC server, the real runtime and the desktop's composition.
//!
//! A failed publish is answered `BackendUnavailable` (the composition's
//! "as if the substrate were gone"), which the IPC binding cannot tell
//! from a daemon that is not there: the client retries it on its timer
//! (`classify_assertion`), and the row reads `Starting`, not `NotHidden`.
//!
//! What this does NOT prove: a window, a screen reader, the daemon
//! program's own start and stop around the runtime.
//!
//! Every key here is TEST-ONLY (generated into a temporary home).

#![cfg(unix)]
#![allow(clippy::expect_used, clippy::panic)]

mod common;

use std::sync::Arc;
use std::time::{Duration, Instant};

use interweave_human_app_core::Update;
use interweave_human_desktop::daemon;
use interweave_human_desktop::facade_thread::{FacadeThread, FromFacade};
use interweave_human_desktop::ipc::facade_over_ipc;
use interweave_human_desktop::startup::{Launch, Opened, open_store, resolve};
use interweave_human_transport_client::{ClientEvent, SessionState};
use interweave_human_ui_model::{IdentityKey, IdentityState};
use interweave_test_support::e2e::served::{
    PublishHold, ServedRuntime, example_human_advertised, reset_advertise,
};
use interweave_test_support::e2e::{Home, PATIENCE, free_port, human, stranger};

/// The profile every case serves and the desktop opens.
const PROFILE: &str = "human-desktop";

/// How often a wait looks again.
const LOOK: Duration = Duration::from_millis(20);

/// How long a "nothing yet" stretch is watched.
const HELD_FOR: Duration = Duration::from_millis(1_500);

/// A home whose desktop profile authors `human` advertised, with its key,
/// listening on loopback: the desktop's `set_advertise(human, false)` is
/// then a change the runtime writes and publishes.
fn home() -> Home {
    let home = Home::new(PROFILE);
    let listen = format!(
        "/ip4/127.0.0.1/tcp/{}",
        free_port(std::net::Ipv4Addr::LOCALHOST)
    );
    home.write_config(&example_human_advertised(&stranger(), &listen));
    home.write_key();
    home
}

async fn serve(home: &Home) -> ServedRuntime {
    tokio::time::timeout(PATIENCE, ServedRuntime::start(home))
        .await
        .expect("the runtime is served in time")
}

async fn stop(served: ServedRuntime) {
    tokio::time::timeout(PATIENCE, served.stop())
        .await
        .expect("the runtime stops in time");
}

/// Whether `human` is leased, read on the runtime's side, bounded.
async fn leased(served: &ServedRuntime) -> bool {
    tokio::time::timeout(Duration::from_secs(5), served.try_lease_held(&human()))
        .await
        .expect("the runtime's lease read answers")
        .expect("the runtime lists its endpoints")
}

/// The desktop's session code as `window.rs` starts it, and what it told
/// the window about `human`.
struct Desktop {
    thread: Option<FacadeThread>,
    /// Each session state told, with when it was taken off the queue.
    sessions: Vec<(Instant, SessionState)>,
    /// The identity row's state, as last told.
    row: Option<IdentityState>,
}

impl Desktop {
    fn start(home: &Home) -> Self {
        let launch = Launch {
            profile: PROFILE.to_owned(),
            store_max_pages: None,
        };
        let profile = resolve(&launch, &home.roots).expect("the desktop resolves the profile");
        assert_eq!(profile.endpoints.first(), Some(&human()), "human leads");
        let Opened::Ready(store) = open_store(&profile, launch.store_options()) else {
            panic!("the store opens");
        };
        let paths = profile.paths.clone();
        let thread = FacadeThread::spawn(
            facade_over_ipc(&profile, store),
            move || daemon::present(&paths),
            Arc::new(|| {}),
            |_| {},
        )
        .expect("the facade thread");
        Self {
            thread: Some(thread),
            sessions: Vec::new(),
            row: None,
        }
    }

    /// Take what the window was told.
    fn pump(&mut self) {
        let key = IdentityKey::new(human().as_str());
        let thread = self.thread.as_ref().expect("running");
        for message in thread.take() {
            match message {
                FromFacade::Update(identity, update) if identity == human() => {
                    if let Update::Client(ClientEvent::Session(state)) = *update {
                        self.sessions.push((Instant::now(), state));
                    }
                }
                FromFacade::Held(held) => {
                    if let Some(h) = held.iter().find(|h| h.key == key) {
                        self.row = Some(h.state);
                    }
                }
                FromFacade::FacadeFailed(fault) => panic!("the facade failed: {fault:?}"),
                _ => {}
            }
        }
    }

    fn session(&self) -> Option<&SessionState> {
        self.sessions.last().map(|(_, s)| s)
    }

    fn ready(&self) -> bool {
        matches!(self.session(), Some(SessionState::Ready { .. }))
    }

    /// The re-open attempt last told, with when it was taken: 0 before any.
    fn attempt(&self) -> (u32, Option<Instant>) {
        match self.sessions.last() {
            Some((at, SessionState::Reconnecting { attempt, .. })) => (*attempt, Some(*at)),
            _ => (0, None),
        }
    }

    fn told(&self) -> String {
        format!("sessions {:?}, row {:?}", self.sessions, self.row)
    }

    async fn close(mut self) {
        let thread = self.thread.take().expect("running");
        let closed = tokio::task::spawn_blocking(move || thread.close(Duration::from_secs(30)))
            .await
            .expect("the close");
        assert!(closed, "the facade thread closes");
    }
}

impl Drop for Desktop {
    // A case that fails mid-way still closes the facade's session.
    fn drop(&mut self) {
        if let Some(thread) = self.thread.take() {
            let _ = thread.close(Duration::from_secs(10));
        }
    }
}

/// Until `done`, looking on the runtime's side at each look that no lease
/// is held.
async fn no_lease_until(
    desktop: &mut Desktop,
    served: &ServedRuntime,
    what: &str,
    done: impl Fn(&Desktop) -> bool,
) {
    let wait = common::Wait::on(what);
    loop {
        desktop.pump();
        assert!(
            !leased(served).await,
            "no lease while {what}: {}",
            desktop.told()
        );
        assert!(
            !desktop.ready(),
            "not ready while {what}: {}",
            desktop.told()
        );
        if done(desktop) {
            return;
        }
        wait.check_showing(|| desktop.told());
        tokio::time::sleep(LOOK).await;
    }
}

/// Until the desktop's assertion reaches the held publish, looking on
/// the runtime's side at each look that no lease is held meanwhile.
/// `PublishHold::reached` is asked again after each look: it keeps its
/// receiver across a dropped ask.
async fn no_lease_until_reached(
    desktop: &mut Desktop,
    served: &ServedRuntime,
    hold: &mut PublishHold,
) {
    let wait = common::Wait::on("the desktop's assertion reaches its publish");
    loop {
        desktop.pump();
        assert!(
            !leased(served).await,
            "no lease before the assertion reached its publish: {}",
            desktop.told()
        );
        assert!(!desktop.ready(), "not ready: {}", desktop.told());
        if let Ok(reached) = tokio::time::timeout(LOOK, hold.reached()).await {
            reached.expect("the hold is taken");
            return;
        }
        wait.check_showing(|| desktop.told());
    }
}

/// Until the desktop is ready and the runtime holds its lease.
async fn leased_at_last(desktop: &mut Desktop, served: &ServedRuntime) {
    let wait = common::Wait::on("the lease");
    loop {
        desktop.pump();
        if desktop.ready() && leased(served).await {
            break;
        }
        wait.check_showing(|| desktop.told());
        tokio::time::sleep(LOOK).await;
    }
    assert_eq!(
        desktop.session(),
        Some(&SessionState::Ready {
            endpoint: Some(human())
        })
    );
    assert!(
        !served.advertised(&human()).await,
        "the assertion held: unlisted in force"
    );
}

/// The least delay `REOPEN` waits after `attempt` failures (base 500 ms,
/// in `[ceiling / 2, ceiling]`; `backoff.rs`).
fn least_reopen_delay(attempt: u32) -> Duration {
    Duration::from_millis(250 << (attempt - 1))
}

/// The re-open attempt whose timer the restart is made inside: its least
/// delay, 2 s, leaves the start and the hook's arming room before the
/// desktop asks again.
const RESTART_AFTER_ATTEMPT: u32 = 4;

/// The desktop leased on a first runtime, which is then stopped; the
/// desktop's re-opens fail while none serves, and once it is on the
/// timer of [`RESTART_AFTER_ATTEMPT`] the overlay's advertise delta is
/// dropped and the runtime served again on the same home. `arm` is run
/// at once, before the desktop's next attempt can reach it -- a premise
/// this checks rather than assumes.
async fn restarted<T>(
    home: &Home,
    arm: impl AsyncFnOnce(&ServedRuntime) -> T,
) -> (Desktop, ServedRuntime, T) {
    let served = serve(home).await;
    let mut desktop = Desktop::start(home);
    let wait = common::Wait::on("the first lease");
    loop {
        desktop.pump();
        if desktop.ready() && leased(&served).await {
            break;
        }
        wait.check_showing(|| desktop.told());
        tokio::time::sleep(LOOK).await;
    }
    stop(served).await;
    let wait = common::Wait::on("the re-opens while none serves");
    let since = loop {
        desktop.pump();
        if let (attempt, Some(at)) = desktop.attempt()
            && attempt >= RESTART_AFTER_ATTEMPT
        {
            break at;
        }
        wait.check_showing(|| desktop.told());
        tokio::time::sleep(LOOK).await;
    };
    let (attempt, _) = desktop.attempt();
    reset_advertise(home, &human());
    let served = serve(home).await;
    let armed = arm(&served).await;
    let took = since.elapsed();
    assert!(
        took < least_reopen_delay(attempt),
        "the premise: the hook armed {took:?} after attempt {attempt}, inside its timer"
    );
    assert!(
        served.advertised(&human()).await,
        "the restart composed the authored value: the delta was dropped"
    );
    (desktop, served, armed)
}

/// The publish of the desktop's assertion made to fail at the first
/// lease: the runtime grants no lease while every attempt fails, and the
/// desktop is told why -- a re-open on its timer, each attempt counted,
/// its row `Starting` -- with the authored value restored in force. The
/// CONTROL is the failure taken off: the next attempt leases. Mutation:
/// the assertion removed from `tick_session` (the lease taken at once).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_failed_assertion_at_the_first_lease_takes_no_lease() {
    let home = home();
    let served = serve(&home).await;
    served.fail_publishes(usize::MAX).await;
    let mut desktop = Desktop::start(&home);
    no_lease_until(&mut desktop, &served, "the assertion fails twice", |d| {
        d.attempt().0 >= 2
    })
    .await;
    assert_eq!(
        desktop.row,
        Some(IdentityState::Starting {
            after_try_again: false
        }),
        "{}",
        desktop.told()
    );
    assert!(
        served.advertised(&human()).await,
        "the failed publish restored the authored value"
    );

    served.fail_publishes(0).await;
    leased_at_last(&mut desktop, &served).await;
    desktop.close().await;
    stop(served).await;
}

/// The publish of the desktop's assertion held at the first lease: the
/// runtime grants no lease while it is held, the desktop waiting on it
/// (`Reconnecting`, no attempt counted), and leases once it is released.
/// Mutation: the assertion removed from `tick_session` (the lease is
/// taken unheld, read on the runtime's side before anything reaches the
/// publish).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_held_assertion_at_the_first_lease_takes_no_lease_until_released() {
    let home = home();
    let served = serve(&home).await;
    let mut hold = served.hold_next_endpoint_publish().await;
    let mut desktop = Desktop::start(&home);
    no_lease_until_reached(&mut desktop, &served, &mut hold).await;
    let held_since = Instant::now();
    no_lease_until(&mut desktop, &served, "the publish is held", |_| {
        held_since.elapsed() >= HELD_FOR
    })
    .await;
    assert_eq!(desktop.attempt().0, 0, "waited for, not failed");

    hold.release();
    leased_at_last(&mut desktop, &served).await;
    desktop.close().await;
    stop(served).await;
}

/// [`a_failed_assertion_at_the_first_lease_takes_no_lease`] at the
/// re-lease after a restart, the overlay's delta dropped in between: the
/// restarted runtime grants no lease while the assertion fails, and
/// leases once the failure is taken off. Mutation: as there.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_failed_assertion_at_the_release_after_a_restart_takes_no_lease() {
    let home = home();
    let (mut desktop, served, ()) = restarted(&home, async |served| {
        served.fail_publishes(usize::MAX).await;
    })
    .await;
    let (before, _) = desktop.attempt();
    no_lease_until(
        &mut desktop,
        &served,
        "the assertion fails on the restarted runtime",
        |d| d.attempt().0 > before,
    )
    .await;
    assert_eq!(
        desktop.row,
        Some(IdentityState::Starting {
            after_try_again: false
        }),
        "{}",
        desktop.told()
    );
    assert!(
        served.advertised(&human()).await,
        "the failed publish restored the authored value"
    );

    served.fail_publishes(0).await;
    leased_at_last(&mut desktop, &served).await;
    desktop.close().await;
    stop(served).await;
}

/// [`a_held_assertion_at_the_first_lease_takes_no_lease_until_released`]
/// at the re-lease after a restart, the overlay's delta dropped in
/// between. Mutation: as there.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_held_assertion_at_the_release_after_a_restart_takes_no_lease_until_released() {
    let home = home();
    let (mut desktop, served, mut hold) = restarted(&home, async |served| {
        served.hold_next_endpoint_publish().await
    })
    .await;
    let (before, _) = desktop.attempt();
    no_lease_until_reached(&mut desktop, &served, &mut hold).await;
    let held_since = Instant::now();
    no_lease_until(&mut desktop, &served, "the publish is held", |_| {
        held_since.elapsed() >= HELD_FOR
    })
    .await;
    assert_eq!(desktop.attempt().0, before, "waited for, not failed");

    hold.release();
    leased_at_last(&mut desktop, &served).await;
    desktop.close().await;
    stop(served).await;
}
