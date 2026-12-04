// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The endpoint overlay through the composition (ADR-0028 A 2026-10-11):
//! what `admin.endpoints.set_enabled` and `set_default` changed survives
//! a restart of the runtime -- plan §20 (e)'s evidence -- is on disk
//! before the set is answered, is put back when the set is not answered
//! `ok`, and is normalised and in force from the start; each beside the
//! control that shows the mechanism, not the harness, made the
//! difference.

#![allow(clippy::expect_used, clippy::panic)]

use std::sync::{Arc, Mutex};

use interweave_profile_config::ProfileConfig;
use interweave_transport_api::TransportError;
use interweave_transport_composition::{ComposedRuntime, CompositionError};

mod common;
mod endpoint_common;

use common::{chmod, id};
use endpoint_common::{ep, on_disk, options, row, rows, set_default, set_enabled, start, state};

/// THE GATE (e) EVIDENCE: a composed runtime has its default endpoint
/// disabled -- which clears the default -- and is dropped and rebuilt
/// over the same state directory; it lists the endpoint disabled, no
/// default, and every row `persisted`. A default set to the other
/// endpoint survives the same way. The control is the same sets on a
/// runtime with no overlay: after its restart the configuration alone is
/// in force again, and no row says it persists.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_disable_and_a_default_survive_a_restart_of_the_runtime() {
    for persisted in [true, false] {
        let (_dir, path) = state();
        let overlay = persisted.then_some(path.as_path());
        let runtime = start(overlay).await.expect("composes");
        set_enabled(&runtime, "human", false)
            .await
            .expect("disabled");
        assert_eq!(
            rows(&runtime).await,
            vec![
                row("agent", true, false, persisted),
                row("human", false, false, persisted),
            ],
            "persisted={persisted}: disabling the default cleared it"
        );
        drop(runtime);

        let runtime = start(overlay).await.expect("rebuilt");
        let expected = if persisted {
            vec![
                row("agent", true, false, true),
                row("human", false, false, true),
            ]
        } else {
            vec![
                row("agent", true, false, false),
                row("human", true, true, false),
            ]
        };
        assert_eq!(rows(&runtime).await, expected, "persisted={persisted}");

        set_default(&runtime, Some("agent")).await.expect("set");
        runtime.stop().await.expect("stops");
        let runtime = start(overlay).await.expect("restarts");
        let expected = if persisted {
            vec![
                row("agent", true, true, true),
                row("human", false, false, true),
            ]
        } else {
            vec![
                row("agent", true, false, false),
                row("human", true, true, false),
            ]
        };
        assert_eq!(rows(&runtime).await, expected, "persisted={persisted}");
        assert_eq!(path.exists(), persisted, "the file is the store");
        runtime.stop().await.expect("stops");
    }
}

/// A set answered `ok` is on disk when it is answered: the file the next
/// start would load already holds it, with the runtime still running.
/// The control is the file before the set: the configuration.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_set_is_on_disk_when_it_is_answered() {
    let (_dir, path) = state();
    let runtime = start(Some(&path)).await.expect("composes");
    assert!(!path.exists(), "the control: nothing written yet");
    set_enabled(&runtime, "agent", false)
        .await
        .expect("disabled");
    assert_eq!(
        on_disk(&path),
        vec![
            (
                interweave_test_support::endpoint_keys::endpoint_id("agent")
                    .as_str()
                    .to_owned(),
                false,
                false
            ),
            (
                interweave_test_support::endpoint_keys::endpoint_id("human")
                    .as_str()
                    .to_owned(),
                true,
                true
            )
        ]
    );
    runtime.stop().await.expect("stops");
}

/// A set the overlay refuses -- an endpoint not configured, a default
/// naming a disabled one -- is answered as the runtime answers it and
/// writes nothing.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_refused_set_writes_nothing() {
    let (_dir, path) = state();
    let runtime = start(Some(&path)).await.expect("composes");
    assert_eq!(
        set_enabled(&runtime, "nobody", false).await,
        Err(TransportError::EndpointUnknown)
    );
    assert_eq!(
        set_default(&runtime, Some("nobody")).await,
        Err(TransportError::EndpointUnknown)
    );
    assert!(!path.exists(), "nothing written");
    set_enabled(&runtime, "agent", false)
        .await
        .expect("disabled");
    let before = std::fs::read(&path).expect("the control: written");
    assert_eq!(
        set_default(&runtime, Some("agent")).await,
        Err(TransportError::EndpointDisabled)
    );
    assert_eq!(
        std::fs::read(&path).expect("read"),
        before,
        "nothing written"
    );
    runtime.stop().await.expect("stops");
}

/// A set of the value in effect is answered `ok` with nothing written
/// (LOCAL-IPC.md `set_enabled`): with the state directory read-only, so
/// any write would fail `Internal`, disabling an endpoint already off and
/// enabling one already on are each answered `ok`, the off one with no
/// revoked epoch, and the file and the rows are as they were. The
/// control is a set that moves something under the same directory,
/// answered `Internal`. It still goes to the runtime: with the publish
/// failing as a stopping runtime's does, the disable of the endpoint
/// already off is answered `BackendUnavailable`, nothing written, and
/// the same set with no fault is `ok` again, the control.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_set_of_the_value_in_effect_is_ok_with_nothing_written() {
    use interweave_local_client_api::{AdminBinding as _, AdminCapability, AdminPort as _};

    let (dir, path) = state();
    let runtime = start(Some(&path)).await.expect("composes");
    set_enabled(&runtime, "agent", false)
        .await
        .expect("disabled");
    let before = std::fs::read(&path).expect("written");
    let rows_before = rows(&runtime).await;

    chmod(dir.path(), 0o500);
    let revoked = runtime
        .sessions()
        .admin([AdminCapability::Endpoints].into())
        .await
        .expect("a port")
        .set_endpoint_enabled(ep("agent"), false)
        .await;
    let enabled = set_enabled(&runtime, "human", true).await;
    let control = set_enabled(&runtime, "human", false).await;
    chmod(dir.path(), 0o700);

    assert_eq!(revoked, Ok(None), "already off: ok, nothing revoked");
    assert_eq!(enabled, Ok(()), "already on: ok");
    assert_eq!(control, Err(TransportError::Internal), "the control");
    assert_eq!(
        std::fs::read(&path).expect("read"),
        before,
        "nothing written"
    );
    assert_eq!(rows(&runtime).await, rows_before);

    runtime.fail_publishes(1).await.expect("queued");
    let stopping = runtime
        .sessions()
        .admin([AdminCapability::Endpoints].into())
        .await
        .expect("a port")
        .set_endpoint_enabled(ep("agent"), false)
        .await;
    assert_eq!(
        stopping,
        Err(TransportError::BackendUnavailable),
        "a set of the value in effect still goes to the runtime"
    );
    assert_eq!(
        std::fs::read(&path).expect("read"),
        before,
        "nothing written"
    );
    assert_eq!(
        set_enabled(&runtime, "agent", false).await,
        Ok(()),
        "the control: no fault, ok"
    );
    assert_eq!(rows(&runtime).await, rows_before);
    runtime.stop().await.expect("stops");
}

/// A set whose overlay write fails is answered `Internal` and changes
/// nothing: the endpoint is still enabled, the next read says so, and no
/// file exists. The control is the same set once the state directory is
/// writable again.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_set_whose_write_fails_changes_nothing() {
    let (dir, path) = state();
    let runtime = start(Some(&path)).await.expect("composes");
    chmod(dir.path(), 0o500);
    let refused = set_enabled(&runtime, "agent", false).await;
    chmod(dir.path(), 0o700);
    assert_eq!(refused, Err(TransportError::Internal));
    assert_eq!(rows(&runtime).await[0], row("agent", true, false, true));
    assert!(!path.exists(), "nothing written");

    set_enabled(&runtime, "agent", false)
        .await
        .expect("the control");
    assert_eq!(rows(&runtime).await[0], row("agent", false, false, true));
    runtime.stop().await.expect("stops");
}

/// A disable whose write lands and then fails is put back: answered
/// `Internal`, nothing published, the file the next start loads holding
/// the previous state. A restore that itself lands and then fails has
/// put the previous bytes back too. A restore that fails before its
/// rename leaves the overlay AHEAD -- answered `Internal`, the warning
/// logged, the disable taking effect at the next start, and kept through
/// a later set on another endpoint. No fault is the control.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_set_whose_write_lands_and_then_fails_is_put_back_or_left_ahead() {
    use interweave_transport_composition::OverlayFault::{AfterRename, BeforeRename};

    let _ = logged();
    for (faults, answer, disabled_on_disk) in [
        (vec![AfterRename], Err(TransportError::Internal), false),
        (
            vec![AfterRename, AfterRename],
            Err(TransportError::Internal),
            false,
        ),
        (
            vec![AfterRename, BeforeRename],
            Err(TransportError::Internal),
            true,
        ),
        (Vec::new(), Ok(()), true),
    ] {
        let case = format!("{faults:?}");
        let ahead = faults == [AfterRename, BeforeRename];
        let (_dir, path) = state();
        let runtime = start(Some(&path)).await.expect("composes");
        let warned_before = ahead_warnings();
        runtime
            .fail_overlay_writes(faults.clone())
            .await
            .expect("queued");
        assert_eq!(
            set_enabled(&runtime, "agent", false).await,
            answer,
            "{case}"
        );
        assert_eq!(
            rows(&runtime).await[0].1,
            answer.is_err(),
            "{case}: published only when answered ok"
        );
        assert_eq!(
            ahead_warnings() > warned_before,
            ahead,
            "{case}: the ahead warning"
        );
        // A later set on the other endpoint keeps what the file holds.
        set_default(&runtime, None).await.expect("a later set");
        runtime.stop().await.expect("stops");
        let next = on_disk(&path);
        assert_eq!(
            next[0],
            (
                interweave_test_support::endpoint_keys::endpoint_id("agent")
                    .as_str()
                    .to_owned(),
                !disabled_on_disk,
                false
            ),
            "{case}: what the next start loads"
        );
        assert_eq!(
            next[1],
            (
                interweave_test_support::endpoint_keys::endpoint_id("human")
                    .as_str()
                    .to_owned(),
                true,
                false
            ),
            "{case}"
        );
    }
}

/// A failed publish restores the previous overlay: answered
/// `BackendUnavailable`, nothing published, the next start loads the
/// previous state. The same set once the publish works is the control.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_failed_publish_restores_the_previous_overlay() {
    let (_dir, path) = state();
    let runtime = start(Some(&path)).await.expect("composes");
    set_enabled(&runtime, "agent", false)
        .await
        .expect("a first set");
    runtime.fail_publishes(1).await.expect("queued");
    assert_eq!(
        set_default(&runtime, None).await,
        Err(TransportError::BackendUnavailable)
    );
    assert!(rows(&runtime).await[1].2, "human is still the default");
    assert!(
        on_disk(&path)[1].2,
        "restored: human is the default on disk"
    );

    set_default(&runtime, None).await.expect("the control");
    assert!(!on_disk(&path)[1].2);
    runtime.stop().await.expect("stops");
}

/// A present overlay that cannot be trusted stops the start, never
/// skipped; the same contents, private, start with them in force.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_overlay_that_cannot_be_trusted_stops_the_start() {
    let (_dir, path) = state();
    std::fs::write(
        &path,
        r#"{"enabled":{"12D3KooWEFtocnyKkCXyW3kXvHejTQTV7NBZ8bAhy7jNJU4t2Zq5":false}}"#,
    )
    .expect("written");
    for (mode, starts) in [(0o600, true), (0o644, false)] {
        chmod(&path, mode);
        match start(Some(&path)).await {
            Ok(runtime) => {
                assert!(starts, "mode {mode:o} started");
                assert_eq!(rows(&runtime).await[0], row("agent", false, false, true));
                runtime.stop().await.expect("stops");
            }
            Err(e) => assert!(
                !starts && matches!(e, CompositionError::EndpointOverlay(_)),
                "mode {mode:o}: {e}"
            ),
        }
    }
}

/// An overlay that disables the configured default is normalised at
/// start: the default cleared, the file rewritten to say so, a warning
/// naming the entry, and the runtime started with the endpoint disabled
/// and no default. The control is the same profile with no overlay.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_overlay_is_normalised_and_in_force_from_the_start() {
    let _ = logged();
    let (_dir, path) = state();
    std::fs::write(
        &path,
        r#"{"enabled":{"12D3KooWK26ch85cLfzj6U4MegkVaGjpTcecHrnDX1zeFV3DCycr":false}}"#,
    )
    .expect("written");
    chmod(&path, 0o600);
    let runtime = start(Some(&path)).await.expect("starts");
    assert_eq!(
        rows(&runtime).await,
        vec![
            row("agent", true, false, true),
            row("human", false, false, true)
        ]
    );
    assert_eq!(
        std::fs::read_to_string(&path).expect("read"),
        "{\n  \"enabled\": {\n    \"12D3KooWK26ch85cLfzj6U4MegkVaGjpTcecHrnDX1zeFV3DCycr\": false\n  },\n  \"default\": null\n}"
    );
    assert!(
        logged().contains("the configured default 12D3KooWK26ch85cLfzj6U4MegkVaGjpTcecHrnDX1zeFV3DCycr is disabled"),
        "the warning names the entry"
    );
    runtime.stop().await.expect("stops");

    let runtime = start(None).await.expect("the control");
    assert_eq!(rows(&runtime).await[1], row("human", true, true, false));
    runtime.stop().await.expect("stops");
}

/// `human` and `agent` both advertised, `agent` disabled, at most one
/// advertised: `config.yaml` validates, since only enabled endpoints
/// count toward `directory.max_advertised`.
fn one_advertised() -> ProfileConfig {
    serde_norway::from_str(
        "schema_version: 2
trust:
  policy: static-allowlist
  allowed_peers: []
endpoints:
  directory:
    max_advertised: 1
  entries:
    - key: 12D3KooWK26ch85cLfzj6U4MegkVaGjpTcecHrnDX1zeFV3DCycr.key
      alias: human
      enabled: true
      advertise: true
    - key: 12D3KooWEFtocnyKkCXyW3kXvHejTQTV7NBZ8bAhy7jNJU4t2Zq5.key
      alias: agent
      enabled: false
      advertise: true
discovery:
  providers:
    - type: static-bootstrap
      enabled: true
      priority: 10
      config:
        peers: []
",
    )
    .expect("the document parses")
}

/// A SET THE NEXT START WOULD REFUSE IS REFUSED NOW (#261 review F1):
/// enabling `agent` past `directory.max_advertised` is answered
/// `InvalidArgument`, nothing written, the runtime unchanged -- answered
/// `ok`, the composed profile would fail validation at the next start.
/// The control: with `human` disabled first, the same enable is room
/// under the bound and survives a restart.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_set_the_next_start_would_refuse_is_refused_and_writes_nothing() {
    let (identity, _) = id();
    let (_dir, path) = state();
    let profile = one_advertised();
    let start = || ComposedRuntime::start(&identity, &profile, options(Some(&path)));
    let runtime = start().await.expect("composes");
    assert_eq!(
        set_enabled(&runtime, "agent", true).await,
        Err(TransportError::InvalidArgument)
    );
    assert!(!path.exists(), "nothing written");
    assert_eq!(rows(&runtime).await[0], row("agent", false, false, true));

    set_enabled(&runtime, "human", false)
        .await
        .expect("disabled");
    set_enabled(&runtime, "agent", true)
        .await
        .expect("the control: room under the bound");
    runtime.stop().await.expect("stops");
    let runtime = start().await.expect("the next start composes");
    assert_eq!(
        rows(&runtime).await,
        vec![
            row("agent", true, false, true),
            row("human", false, false, true)
        ]
    );
    runtime.stop().await.expect("stops");
}

/// A file no set could have written -- hand-edited, or left by a
/// `config.yaml` edit lowering the bound -- that composes into a profile
/// failing validation stops the start naming the overlay, never as a
/// `config.yaml` that validates alone. The control: the same
/// `config.yaml` with no overlay starts.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_overlay_the_composed_profile_refuses_stops_the_start_by_name() {
    let (identity, _) = id();
    let (_dir, path) = state();
    std::fs::write(
        &path,
        r#"{"enabled":{"12D3KooWEFtocnyKkCXyW3kXvHejTQTV7NBZ8bAhy7jNJU4t2Zq5":true}}"#,
    )
    .expect("written");
    chmod(&path, 0o600);
    match ComposedRuntime::start(&identity, &one_advertised(), options(Some(&path))).await {
        Err(CompositionError::EndpointOverlayConflicts(errors)) => {
            assert!(!errors.is_empty());
        }
        Err(other) => panic!("refused naming the overlay: {other}"),
        Ok(_) => panic!("refused"),
    }
    ComposedRuntime::start(&identity, &one_advertised(), options(None))
        .await
        .expect("the control")
        .stop()
        .await
        .expect("stops");
}

/// The endpoint dimension of `admin.trust.set` and `admin.trust.seed`
/// audits a write that failed before its rename -- nothing changed --
/// `unwritten`, and a publish that failed after a write that landed (the
/// overlay put back) `failed`, as the trust overlay does (LOCAL-IPC.md,
/// `admin.trust.set`). Each is answered `Internal`; the control is the
/// same call with no fault, audited `seeded` and `changed`.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_failed_endpoint_trust_write_is_audited_unwritten_and_a_failed_publish_failed() {
    use interweave_local_client_api::{
        AdminBinding, AdminCapability, AdminPort, TrustChange, TrustSeed,
    };
    use interweave_transport_composition::OverlayFault::BeforeRename;

    let _ = logged();
    let (_dir, path) = state();
    let runtime = start(Some(&path)).await.expect("composes");
    let admin = runtime
        .sessions()
        .admin([AdminCapability::Trust].into())
        .await
        .expect("a port");
    let agent = ep("agent");
    let (_, peer) = id();

    // The seed: unwritten, failed, then the control.
    runtime
        .fail_overlay_writes(vec![BeforeRename])
        .await
        .expect("queued");
    assert_eq!(
        admin.seed_endpoint_trust(agent.clone()).await,
        Err(TransportError::Internal)
    );
    assert!(!path.exists(), "nothing written");
    runtime.fail_publishes(1).await.expect("queued");
    assert_eq!(
        admin.seed_endpoint_trust(agent.clone()).await,
        Err(TransportError::BackendUnavailable)
    );
    assert_eq!(
        admin.seed_endpoint_trust(agent.clone()).await,
        Ok(TrustSeed::Seeded),
        "the control"
    );

    // The set: unwritten, failed, then the control.
    runtime
        .fail_overlay_writes(vec![BeforeRename])
        .await
        .expect("queued");
    assert_eq!(
        admin
            .set_endpoint_trust(agent.clone(), peer.clone(), true)
            .await,
        Err(TransportError::Internal)
    );
    runtime.fail_publishes(1).await.expect("queued");
    assert_eq!(
        admin
            .set_endpoint_trust(agent.clone(), peer.clone(), true)
            .await,
        Err(TransportError::BackendUnavailable)
    );
    assert_eq!(
        admin
            .set_endpoint_trust(agent.clone(), peer.clone(), true)
            .await,
        Ok(TrustChange::Set),
        "the control"
    );
    runtime.stop().await.expect("stops");

    let text = logged();
    let audit = |what: &str, own: Option<&str>| -> Vec<String> {
        text.lines()
            .filter(|l| {
                l.contains(what)
                    && l.contains("outcome=")
                    && l.contains(agent.as_str())
                    && own.is_none_or(|p| l.contains(p))
            })
            .map(|l| l.rsplit("outcome=").next().expect("an outcome").to_owned())
            .collect()
    };
    let outcome = |line: &String| line.split_whitespace().next().unwrap_or("").to_owned();
    let seeds: Vec<String> = audit("admin.trust.seed", None)
        .iter()
        .map(outcome)
        .collect();
    assert_eq!(
        seeds,
        ["\"unwritten\"", "\"failed\"", "\"seeded\""],
        "{text}"
    );
    let sets: Vec<String> = audit("admin.trust.set", Some(peer.as_str()))
        .iter()
        .map(outcome)
        .collect();
    assert_eq!(
        sets,
        ["\"unwritten\"", "\"failed\"", "\"changed\""],
        "{text}"
    );
}

/// How many ahead warnings the runtimes in this binary have logged.
/// The warning names no runtime, so a count is this case's only while
/// no other test in the binary can log it: the ahead test that does is a
/// binary of its own (`endpoint_overlay_ahead.rs`).
fn ahead_warnings() -> usize {
    logged()
        .matches("the endpoint overlay is ahead of the runtime")
        .count()
}

/// Everything the runtimes in this binary have logged so far, through
/// ONE subscriber installed globally once (`trust_overlay.rs` says why).
fn logged() -> String {
    static LOG: std::sync::OnceLock<Arc<Mutex<Vec<u8>>>> = std::sync::OnceLock::new();
    let log = LOG.get_or_init(|| {
        let log = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&log);
        let subscriber = tracing_subscriber::fmt()
            .with_writer(move || Writer(Arc::clone(&sink)))
            .with_ansi(false)
            .finish();
        tracing::subscriber::set_global_default(subscriber).expect("the one subscriber");
        log
    });
    String::from_utf8(log.lock().expect("lock").clone()).expect("utf-8")
}

struct Writer(Arc<Mutex<Vec<u8>>>);

impl std::io::Write for Writer {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().expect("lock").extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
