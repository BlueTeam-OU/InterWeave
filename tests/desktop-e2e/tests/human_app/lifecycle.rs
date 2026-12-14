// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The desktop client's life against a real daemon, on a real display
//! (plan section 18, batch 4): it takes the `human` endpoint's lease once
//! it can, gives it back when it ends, and never stops the daemon
//! (ADR-0040). What it does NOT prove: anything a person does in the
//! window -- batch 7.

use std::net::Ipv4Addr;
use std::time::Duration;

use crate::common::{Home, example, free_port, lease_request, stranger};
use crate::harness as human_app;
use interweave_local_client_api::{DataSessionBinding as _, DataSessionPort as _};

fn home() -> Home {
    let home = Home::new("human-desktop");
    home.write_key();
    let listen = format!("/ip4/127.0.0.1/tcp/{}", free_port(Ipv4Addr::LOCALHOST));
    home.write_config(&example("human-desktop.yaml", &stranger(), &listen, None));
    home
}

#[tokio::test(flavor = "multi_thread")]
async fn a_signal_ends_the_client_releasing_its_lease_and_leaving_the_daemon_serving() {
    let home = home();
    let mut daemon = home.start(&[]);
    daemon.serving(&home).await;
    let binding = home.binding();

    let mut app = human_app::start(&home);
    human_app::until_lease(&binding, true, &app).await;

    let status = app.terminate();
    assert!(
        status.success(),
        "exit 0 on SIGTERM: {status:?}: {}",
        app.log()
    );
    human_app::until_lease(&binding, false, &app).await;
    assert!(
        daemon.child.try_wait().expect("a status").is_none(),
        "the daemon is still running: {}",
        daemon.log()
    );
    let session = binding
        .open(lease_request())
        .await
        .expect("the human endpoint can be leased again");
    session.close().await.expect("closed");
}

/// SIGINT -- Ctrl-C in the terminal that started it -- ends the client the
/// way SIGTERM does.
#[tokio::test(flavor = "multi_thread")]
async fn an_interrupt_ends_the_client_as_a_terminate_does() {
    let home = home();
    let mut daemon = home.start(&[]);
    daemon.serving(&home).await;
    let binding = home.binding();

    let mut app = human_app::start(&home);
    human_app::until_lease(&binding, true, &app).await;

    let status = app.signal("INT");
    assert!(
        status.success(),
        "exit 0 on SIGINT: {status:?}: {}",
        app.log()
    );
    human_app::until_lease(&binding, false, &app).await;
    assert!(
        daemon.child.try_wait().expect("a status").is_none(),
        "the daemon is still running: {}",
        daemon.log()
    );
}

/// The client this suite starts -- the workspace's test build, or the
/// package's when `INTERWEAVE_PACKAGE_BIN` names one -- carries no
/// write-refusal hook: SIGUSR1 takes its default action and ends the
/// process by that signal. A build whose graph turns the app's
/// `test-hooks` on (a self dev-dependency with the feature, say) installs
/// a handler instead (`apps/human-desktop/src/refuse_writes.rs`), the
/// client keeps running, and this fails on its exit.
#[tokio::test(flavor = "multi_thread")]
async fn the_client_this_suite_starts_has_no_write_refusal_hook() {
    use std::os::unix::process::ExitStatusExt as _;

    let home = home();
    let mut daemon = home.start(&[]);
    daemon.serving(&home).await;
    let binding = home.binding();

    let mut app = human_app::start(&home);
    // The facade asks for the lease from window::run, which run.rs calls
    // after it would have installed the hook.
    human_app::until_lease(&binding, true, &app).await;

    let status = app.signal("USR1");
    assert_eq!(
        status.signal(),
        Some(SIGUSR1),
        "SIGUSR1's default action ended the client: {status:?}: {}",
        app.log()
    );
    assert!(
        !app.log().contains("test-hooks"),
        "no hook spoke: {}",
        app.log()
    );
}

/// SIGUSR1's number on the hosts this suite runs on (Linux, x86-64 and
/// aarch64).
const SIGUSR1: i32 = 10;

/// Nor a relist hook: SIGUSR2 takes its default action too, ending the
/// process by that signal, and no hook speaks. A build that turns the
/// app's `test-hooks` on watches SIGUSR2 instead
/// (`apps/human-desktop/src/relist.rs`), lists the summaries again, says
/// so on standard error and keeps running, and this fails on its exit.
#[tokio::test(flavor = "multi_thread")]
async fn the_client_this_suite_starts_has_no_relist_hook() {
    use std::os::unix::process::ExitStatusExt as _;

    let home = home();
    let mut daemon = home.start(&[]);
    daemon.serving(&home).await;
    let binding = home.binding();

    let mut app = human_app::start(&home);
    // The facade asks for the lease from its own thread, which window.rs
    // starts just before it would have installed the hook.
    human_app::until_lease(&binding, true, &app).await;

    let status = app.signal("USR2");
    assert_eq!(
        status.signal(),
        Some(SIGUSR2),
        "SIGUSR2's default action ended the client: {status:?}: {}",
        app.log()
    );
    assert!(
        !app.log().contains("test-hooks"),
        "no hook spoke: {}",
        app.log()
    );
}

/// SIGUSR2's number on the hosts this suite runs on (Linux, x86-64 and
/// aarch64).
const SIGUSR2: i32 = 12;

#[tokio::test(flavor = "multi_thread")]
async fn started_before_its_daemon_the_client_waits_and_then_connects() {
    let home = home();
    let mut app = human_app::start(&home);
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert!(app.running(), "no daemon is not a crash: {}", app.report());

    let mut daemon = home.start(&[]);
    daemon.serving(&home).await;
    human_app::until_lease(&home.binding(), true, &app).await;

    assert!(app.terminate().success(), "{}", app.log());
}

/// A close that cannot finish -- its daemon stopped, so the lease's
/// release goes unanswered -- is cut short by a second signal, as a
/// second Ctrl-C is anywhere: the client ends at once, reporting the
/// signal as a shell would.
#[tokio::test(flavor = "multi_thread")]
async fn a_second_signal_while_closing_ends_the_client_at_once() {
    let home = home();
    let mut daemon = home.start(&[]);
    daemon.serving(&home).await;
    let binding = home.binding();
    let mut app = human_app::start(&home);
    human_app::until_lease(&binding, true, &app).await;

    human_app::stop(daemon.child.id());
    app.send("TERM");
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(
        app.running(),
        "control: the first close is waiting on the stopped daemon: {}",
        app.report()
    );
    app.send("TERM");
    let status = app.exit_within(Duration::from_secs(2));
    human_app::signal(daemon.child.id(), "CONT");
    assert_eq!(
        status.code(),
        Some(143),
        "ended by the second signal, well before the close's own wait: {}",
        app.log()
    );
}
