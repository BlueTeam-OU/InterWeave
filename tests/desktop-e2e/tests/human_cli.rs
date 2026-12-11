// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The command-line human client against real daemons (j41; plan section
//! 29 step 4's command half): every batch-1 verb run as the shipped
//! binary, as a script runs it, with its exit code and output read back.
//! Two daemons from the shipped desktop example, each the other's trusted
//! peer; B's client is `listen` when B must receive.
//!
//! What this does not show: a person reading the output (nothing here
//! looks at a terminal), and another host. Run with
//! `INTERWEAVE_PACKAGE_BIN` naming an installed package's `bin/`, it
//! runs that package's `interweave-human`.

#![cfg(unix)]
#![allow(clippy::expect_used, clippy::panic)]

mod common;
#[path = "human_cli/fleet.rs"]
mod fleet;
/// The store crate's own undo of schema v14, to fake a file at v13.
#[path = "../../../crates/human/store/tests/common/mod.rs"]
mod store_common;

use std::io::{BufRead as _, BufReader};
use std::process::{Child, Command, Output, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use interweave_test_support::e2e::identities::TwoIdentities;
use interweave_transport_api::{EndpointId, TransportIdentity};
use serde_json::Value;

use common::{
    Daemon, Home, PATIENCE, example, free_port, human as human_endpoint, workspace_binary,
};

/// The derived id (ADR-0067) of the example's endpoint with the alias
/// `name`: a test-only key, `tests/support`'s `endpoint_keys`.
fn id_of(name: &str) -> String {
    interweave_test_support::endpoint_keys::endpoint_id(name)
        .as_str()
        .to_owned()
}

/// The example's `human` endpoint's id, which a daemon's reply and a
/// client's output carry in place of the alias.
fn human_id() -> String {
    human_endpoint().as_str().to_owned()
}

/// The start of the example's `claude` entry, which the cases that add an
/// endpoint put theirs before.
fn claude_row() -> String {
    format!("    - {{ key: {}.key,", id_of("claude"))
}

/// A profile entry keyed by `alias`'s test-only key and carrying the
/// alias, open to a human client.
fn human_entry(alias: &str) -> String {
    format!(
        "    - {{ key: {}.key, alias: {alias}, enabled: true, advertise: true, \
         allowed_client_kinds: [human-client], inbound: inherit_profile_trust, \
         outbound: inherit_profile_trust }}\n",
        id_of(alias)
    )
}

/// The binary under test: the installed package's when
/// `INTERWEAVE_PACKAGE_BIN` names one, as `human_app`'s cases take theirs
/// (`human_app/package.rs`), else the workspace's own. A package without
/// it fails by name, never falls back to the workspace: that would test
/// a build the package does not ship.
fn binary() -> std::path::PathBuf {
    match std::env::var_os("INTERWEAVE_PACKAGE_BIN") {
        Some(dir) => {
            let bin = std::path::Path::new(&dir).join("interweave-human");
            assert!(
                bin.is_file(),
                "INTERWEAVE_PACKAGE_BIN names {}, which holds no interweave-human",
                std::path::Path::new(&dir).display()
            );
            bin
        }
        None => workspace_binary("interweave-human", "interweave-human-cli"),
    }
}

/// `interweave-human` for `home`'s profile, with its environment cleared
/// and the home's XDG roots set, as the harness runs `transportctl`.
fn command(home: &Home, args: &[&str]) -> Command {
    let mut command = Command::new(binary());
    let roots = &home.roots;
    command
        .env_clear()
        .env("XDG_CONFIG_HOME", &roots.config_home)
        .env("XDG_DATA_HOME", &roots.data_home)
        .env("XDG_STATE_HOME", &roots.state_home)
        .env("XDG_CACHE_HOME", &roots.cache_home)
        .env(
            "XDG_RUNTIME_DIR",
            roots.runtime_dir.as_deref().expect("a runtime dir"),
        )
        .args(["--profile", home.paths.profile()])
        .args(args);
    command
}

/// Run a verb to its end, `input` on stdin.
fn human(home: &Home, args: &[&str], input: &str) -> Output {
    use std::io::Write as _;
    let mut child = command(home, args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("interweave-human runs");
    let _ = child
        .stdin
        .take()
        .expect("stdin")
        .write_all(input.as_bytes());
    child.wait_with_output().expect("interweave-human ends")
}

fn code(out: &Output) -> Option<i32> {
    out.status.code()
}

fn said(out: &Output) -> String {
    format!(
        "exit {:?}\nstdout:\n{}\nstderr:\n{}",
        out.status.code(),
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

fn lines(out: &Output) -> Vec<Value> {
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(|l| serde_json::from_str(l).unwrap_or_else(|e| panic!("{l:?}: {e}")))
        .collect()
}

/// `listen --json` running for a profile, its lines read as they come.
struct Listener {
    child: Child,
    lines: mpsc::Receiver<Value>,
}

impl Listener {
    fn start(home: &Home) -> Self {
        Self::with(home, &["listen", "--json"]).0
    }

    /// `listen` with `args`, its stdin piped for `--input` lines.
    fn with(home: &Home, args: &[&str]) -> (Self, std::process::ChildStdin) {
        let mut child = command(home, args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("listen runs");
        let stdin = child.stdin.take().expect("stdin");
        let stdout = child.stdout.take().expect("stdout");
        let (send, lines) = mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let Ok(line) = line else { return };
                let value = serde_json::from_str(&line)
                    .unwrap_or_else(|e| panic!("listen printed {line:?}: {e}"));
                if send.send(value).is_err() {
                    return;
                }
            }
        });
        (Self { child, lines }, stdin)
    }

    /// The first line `matches` takes, within `PATIENCE`.
    fn until(&self, what: &str, matches: impl Fn(&Value) -> bool) -> Value {
        let deadline = Instant::now() + PATIENCE;
        let mut seen = Vec::new();
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            match self.lines.recv_timeout(left) {
                Ok(line) if matches(&line) => return line,
                Ok(line) => seen.push(line),
                Err(e) => panic!("listen never printed {what}: {e}; it printed {seen:?}"),
            }
        }
    }

    /// Stop it as a service manager would, and wait for it: exit 0.
    fn stop(mut self) {
        let pid = self.child.id().to_string();
        let killed = Command::new("kill")
            .args(["-TERM", &pid])
            .status()
            .expect("kill runs");
        assert!(killed.success());
        let status = self.child.wait().expect("listen ends");
        assert_eq!(status.code(), Some(0), "listen ends cleanly on SIGTERM");
    }
}

/// A case that fails before `stop` leaves no `listen` running: it goes on
/// after stdin ends, so nothing else would end it.
impl Drop for Listener {
    fn drop(&mut self) {
        if matches!(self.child.try_wait(), Ok(None)) {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}

/// Two daemons from the shipped desktop example, each with a static
/// route to the other; B started once A's runtime is up, so B's start-up
/// dial finds it listening.
async fn two_daemons() -> (
    Home,
    Daemon,
    TransportIdentity,
    Home,
    Daemon,
    TransportIdentity,
) {
    let (a, a_daemon, a_peer, b, b_daemon, b_peer, _) = two_daemons_keyed(false).await;
    (a, a_daemon, a_peer, b, b_daemon, b_peer)
}

/// `config` with the example's test-only `human` endpoint replaced by a
/// key made in `home`'s `endpoint-keys/`, and that key's id: no client makes
/// a key now (ADR-0067 decision 5), so a case that needs one has it made
/// before the daemon or the client starts.
fn key_the_human_endpoint(home: &Home, config: &str) -> (String, EndpointId) {
    let key = interweave_human_store::identity_key::create(
        &home.paths,
        &interweave_human_store::key_custody::FilesystemCustody,
    )
    .expect("a key for the human endpoint");
    let test_only = human_endpoint();
    assert_eq!(
        config.matches(test_only.as_str()).count(),
        1,
        "its one name, the key file"
    );
    (
        config.replace(test_only.as_str(), key.endpoint().as_str()),
        key.endpoint().clone(),
    )
}

/// [`two_daemons`], and the id of A's first human endpoint: with `key_a`,
/// the id of a key made in A's `endpoint-keys/` before the daemon starts
/// and named by A's profile in place of the example's test-only one, since
/// no client makes a key now (ADR-0067 decision 5).
async fn two_daemons_keyed(
    key_a: bool,
) -> (
    Home,
    Daemon,
    TransportIdentity,
    Home,
    Daemon,
    TransportIdentity,
    EndpointId,
) {
    let ip = interweave_test_support::net::require_private_interface_v4();
    let (a, b) = (Home::new("human-desktop"), Home::new("human-desktop"));
    let (a_peer, b_peer) = (a.write_key(), b.write_key());
    let (a_port, b_port) = (free_port(ip), free_port(ip));
    let at = |port: u16| format!("/ip4/{ip}/tcp/{port}");
    let route_to =
        |port: u16, peer: &TransportIdentity| format!("{}/p2p/{}", at(port), peer.as_str());
    let mut a_config = example(
        "human-desktop.yaml",
        &b_peer,
        &at(a_port),
        Some(&route_to(b_port, &b_peer)),
    );
    let mut a_human = human_endpoint();
    if key_a {
        (a_config, a_human) = key_the_human_endpoint(&a, &a_config);
    }
    a.write_config(&a_config);
    b.write_config(&example(
        "human-desktop.yaml",
        &a_peer,
        &at(b_port),
        Some(&route_to(a_port, &a_peer)),
    ));
    let mut a_daemon = a.start(&[]);
    a_daemon.serving(&a).await;
    let mut b_daemon = b.start(&[]);
    b_daemon.serving(&b).await;
    (a, a_daemon, a_peer, b, b_daemon, b_peer, a_human)
}

/// Send until accepted: the two daemons' connection may still be coming
/// up, and a send that ends `--wait` still on its way is exit 6, with its
/// id to cancel before the next try.
fn send_accepted(a: &Home, to: &str, text: &str) -> String {
    let deadline = Instant::now() + PATIENCE;
    loop {
        let out = human(a, &["--wait", "3000", "send", to, "-"], text);
        let printed = String::from_utf8_lossy(&out.stdout).trim().to_owned();
        if code(&out) == Some(0) {
            let (id, status) = printed.split_once(' ').expect("id and status");
            assert_eq!(status, "accepted", "{}", said(&out));
            return id.to_owned();
        }
        assert_eq!(code(&out), Some(6), "{}", said(&out));
        let id = printed.split_whitespace().next().expect("the id printed");
        let cancelled = human(a, &["cancel", id], "");
        assert_eq!(code(&cancelled), Some(0), "{}", said(&cancelled));
        assert!(Instant::now() < deadline, "never accepted: {}", said(&out));
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn every_batch_one_verb_against_two_daemons() {
    let (a, mut a_daemon, a_peer, b, mut b_daemon, b_peer) = two_daemons().await;
    let to_b = format!("{}/{}", b_peer.as_str(), human_id());

    // status: ready, on the profile's human endpoint.
    let out = human(&a, &["status", "--json"], "");
    assert_eq!(code(&out), Some(0), "{}", said(&out));
    let status = &lines(&out)[0];
    assert_eq!(status["session"], "ready", "{}", said(&out));
    assert_eq!(status["endpoint"], human_id().as_str());

    // identities: the human endpoint, enabled; its disable refused, as the
    // one identity the profile holds and its default (human-client-ui.md
    // §13: turning the first identity off is allowed only once another
    // identity is enabled), so it stays enabled; enabled and made the
    // default again over the admin socket.
    let out = human(&a, &["identities", "list", "--json"], "");
    assert_eq!(code(&out), Some(0), "{}", said(&out));
    let rows = lines(&out);
    assert_eq!(rows.len(), 1, "{}", said(&out));
    assert_eq!(rows[0]["endpoint"], human_id().as_str());
    assert_eq!(rows[0]["enabled"], true);
    let out = human(&a, &["identities", "disable", "human"], "");
    assert_eq!(code(&out), Some(1), "{}", said(&out));
    assert!(said(&out).contains("identity"), "named: {}", said(&out));
    let out = human(&a, &["identities", "list", "--json"], "");
    assert_eq!(lines(&out)[0]["enabled"], true, "{}", said(&out));
    // The alias and the id name the one endpoint: the verbs take either.
    let id = human_id();
    for args in [
        ["identities", "enable", "human"],
        ["identities", "enable", id.as_str()],
        ["identities", "default", "human"],
    ] {
        let out = human(&a, &args, "");
        assert_eq!(code(&out), Some(0), "{args:?}: {}", said(&out));
    }
    let out = human(&a, &["identities", "list", "--json"], "");
    assert_eq!(lines(&out)[0]["enabled"], true, "{}", said(&out));
    assert_eq!(lines(&out)[0]["default"], true, "{}", said(&out));
    // Another client's default is not this client's to clear.
    let set = a.transportctl(&["endpoints", "default", "claude"], "");
    assert!(set.status.success(), "{set:?}");
    let out = human(&a, &["identities", "default", "--none"], "");
    assert_eq!(code(&out), Some(1), "{}", said(&out));
    let listed = a.transportctl(&["endpoints", "list", "--json"], "");
    let listed: Value = serde_json::from_slice(&listed.stdout).expect("the list");
    assert!(
        listed["endpoints"]
            .as_array()
            .expect("rows")
            .iter()
            .any(|row| row["id"] == id_of("claude").as_str() && row["default"] == true),
        "claude is still the default: {listed}"
    );
    let out = human(&a, &["identities", "default", &human_id()], "");
    assert_eq!(code(&out), Some(0), "{}", said(&out));

    // trust: B is in the first identity's set, seeded from the configuration;
    // revoked and allowed again, as that identity.
    let out = human(&a, &["trust", "list", "--json"], "");
    assert_eq!(code(&out), Some(0), "{}", said(&out));
    assert!(
        lines(&out).iter().any(|r| r["peer"] == b_peer.as_str()),
        "{}",
        said(&out)
    );
    for verb in ["revoke", "allow"] {
        let out = human(&a, &["trust", verb, b_peer.as_str()], "");
        assert_eq!(code(&out), Some(0), "{verb}: {}", said(&out));
    }

    // send to B while B's client listens; listen prints it, unread.
    let listener = Listener::start(&b);
    listener.until("the session ready", |l| {
        l["event"] == "session" && l["session"] == "ready"
    });
    // One client of B's store at a time: a second is exit 4.
    let out = human(&b, &["status"], "");
    assert_eq!(code(&out), Some(4), "{}", said(&out));
    send_accepted(&a, &to_b, "hello from the command line");
    let heard = listener.until("the message", |l| l["event"] == "message");
    assert_eq!(heard["text"], "hello from the command line");
    assert_eq!(heard["status"], "unread");
    listener.stop();

    // conversations, messages, read with --keep; unkeep.
    let out = human(&b, &["conversations", "--json"], "");
    assert_eq!(code(&out), Some(0), "{}", said(&out));
    let conversation = lines(&out)[0]["conversation"]
        .as_str()
        .expect("a conversation")
        .to_owned();
    assert_eq!(lines(&out)[0]["unread"], 1);
    let out = human(&b, &["messages", &conversation, "--json"], "");
    assert_eq!(code(&out), Some(0), "{}", said(&out));
    let id = lines(&out)[0]["id"].as_str().expect("id").to_owned();
    assert_eq!(lines(&out)[0]["status"], "unread");
    let out = human(&b, &["read", &conversation, "--keep", &id, "--json"], "");
    assert_eq!(code(&out), Some(0), "{}", said(&out));
    assert_eq!(lines(&out)[0]["status"], "kept", "{}", said(&out));
    let out = human(&b, &["messages", &conversation, "--json"], "");
    let kept = lines(&out)[0]["id"].as_str().expect("id").to_owned();
    assert!(kept.starts_with('k'), "the next run sees it kept: {kept}");
    let out = human(&b, &["unkeep", &kept], "");
    assert_eq!(code(&out), Some(0), "{}", said(&out));
    let out = human(&b, &["messages", &conversation, "--json"], "");
    assert!(lines(&out).is_empty(), "unkept is gone: {}", said(&out));

    // With no client of B's leasing its endpoint, a send stays on its way:
    // exit 6, its id printed; cancel takes it, and retry sends one once B
    // listens again.
    let out = human(&a, &["--wait", "1500", "send", &to_b, "nobody listens"], "");
    assert_eq!(code(&out), Some(6), "{}", said(&out));
    let stuck = String::from_utf8_lossy(&out.stdout)
        .split_whitespace()
        .next()
        .expect("the id")
        .to_owned();
    let out = human(&a, &["cancel", &stuck], "");
    assert_eq!(code(&out), Some(0), "{}", said(&out));
    let out = human(&a, &["--wait", "1500", "send", &to_b, "later"], "");
    assert_eq!(code(&out), Some(6), "{}", said(&out));
    let later = String::from_utf8_lossy(&out.stdout)
        .split_whitespace()
        .next()
        .expect("the id")
        .to_owned();
    let listener = Listener::start(&b);
    listener.until("the session ready", |l| {
        l["event"] == "session" && l["session"] == "ready"
    });
    let out = human(&a, &["--wait", "15000", "retry", &later], "");
    assert_eq!(code(&out), Some(0), "{}", said(&out));
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        format!("{later} accepted\n")
    );
    listener.stop();

    // store health.
    let out = human(&b, &["store", "health", "--json"], "");
    assert_eq!(code(&out), Some(0), "{}", said(&out));
    assert_eq!(lines(&out)[0]["health"], "healthy");

    // A usage error is 2; with A's daemon gone, status says so and a send
    // is exit 3.
    assert_eq!(code(&human(&a, &["launch"], "")), Some(2));
    a_daemon.terminate().await;
    let out = human(&a, &["status", "--json"], "");
    assert_eq!(code(&out), Some(0), "{}", said(&out));
    assert_eq!(lines(&out)[0]["session"], "no-daemon", "{}", said(&out));
    let out = human(&a, &["send", &to_b, "no daemon"], "");
    assert_eq!(code(&out), Some(3), "{}", said(&out));
    let _ = a_peer;
    b_daemon.terminate().await;
}

/// `home`'s daemon's endpoint list, `admin.endpoints.list`, read once on
/// an admin port of its own.
async fn endpoint_views(home: &Home) -> Vec<interweave_local_client_api::EndpointAdminView> {
    use interweave_local_client_api::{AdminBinding as _, AdminCapability, AdminPort as _};
    let admin = home
        .binding()
        .admin([AdminCapability::Endpoints].into())
        .await
        .expect("an admin port");
    let views = admin.leases().await.expect("admin.endpoints.list");
    let _ = admin.close().await;
    views
}

/// `id`'s row in `views`.
fn view<'v>(
    views: &'v [interweave_local_client_api::EndpointAdminView],
    id: &EndpointId,
) -> &'v interweave_local_client_api::EndpointAdminView {
    views
        .iter()
        .find(|v| &v.endpoint == id)
        .unwrap_or_else(|| panic!("{} listed: {views:?}", id.as_str()))
}

/// The command-line client performing turn the first identity off
/// (human-client-ui.md §13: allowed only once another identity is
/// enabled) against the shipped daemon, over `e2e::identities`' profile
/// of two: the first identity and one added. The added one is made the
/// default by this client's own `identities default`, and a `listen
/// --endpoint` holds the first's lease. `identities disable` of the
/// first is then exit 0 and says `disabled <id>, its lease revoked`;
/// the daemon lists the first disabled and unleased, the added one
/// enabled and the default. The control that the list is read live:
/// `identities enable` of the first is exit 0 and the daemon lists it
/// enabled again. Mutation seen to fail it: `admin::may_disable`
/// refusing every call -- the disable is exit 1, "that identity is the
/// default".
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn identities_disable_turns_the_first_off_once_another_is_the_default() {
    let mut world = TwoIdentities::start().await;
    let (a, first, added) = (&world.a, world.first.clone(), world.added.clone());

    let out = human(a, &["identities", "default", added.as_str()], "");
    assert_eq!(code(&out), Some(0), "{}", said(&out));
    let listener = Listener::with(a, &["listen", "--json", "--endpoint", first.as_str()]).0;
    listener.until("the session ready", |l| {
        l["event"] == "session" && l["session"] == "ready"
    });
    let views = endpoint_views(a).await;
    let (on, other) = (view(&views, &first), view(&views, &added));
    assert!(
        on.enabled && on.lease.is_some() && other.enabled && other.default,
        "the premise: the first on and leased, the added one on and the default: {views:?}"
    );

    let out = human(a, &["identities", "disable", first.as_str()], "");
    assert_eq!(code(&out), Some(0), "{}", said(&out));
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        format!("disabled {}, its lease revoked\n", first.as_str()),
        "{}",
        said(&out)
    );
    let views = endpoint_views(a).await;
    let (off, other) = (view(&views, &first), view(&views, &added));
    assert!(!off.enabled && off.lease.is_none(), "{views:?}");
    assert!(other.enabled && other.default, "{views:?}");
    drop(listener);

    let out = human(a, &["identities", "enable", first.as_str()], "");
    assert_eq!(code(&out), Some(0), "{}", said(&out));
    let views = endpoint_views(a).await;
    assert!(view(&views, &first).enabled, "enabled again: {views:?}");

    assert!(
        world.a_daemon.terminate().await.success(),
        "{}",
        world.a_daemon.log()
    );
    assert!(
        world.b_daemon.terminate().await.success(),
        "{}",
        world.b_daemon.log()
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_card_shared_accepted_edited_and_deleted_across_two_daemons() {
    let (a, mut a_daemon, a_peer, b, mut b_daemon, b_peer, a_human) = two_daemons_keyed(true).await;
    let to_b = format!("{}/{}", b_peer.as_str(), human_id());
    let to_a = format!("{}/{}", a_peer.as_str(), a_human.as_str());

    // A's own card, signed by the key A's endpoint was given before the
    // daemon started: no run makes one.
    let out = human(&a, &["card", "set", "Ada", "Lovelace"], "");
    assert_eq!(code(&out), Some(0), "{}", said(&out));
    let out = human(&a, &["card", "show", "--json"], "");
    assert_eq!(code(&out), Some(0), "{}", said(&out));
    let card = &lines(&out)[0];
    assert_eq!(card["name"], "Ada Lovelace");
    let fingerprint = card["fingerprint"]
        .as_str()
        .expect("fingerprint")
        .to_owned();

    // Shared while B listens: B hears it as a proposal, unread.
    let listener = Listener::start(&b);
    listener.until("the session ready", |l| {
        l["event"] == "session" && l["session"] == "ready"
    });
    let deadline = Instant::now() + PATIENCE;
    loop {
        let out = human(
            &a,
            &["--wait", "3000", "card", "share", &to_b, "--json"],
            "",
        );
        if code(&out) == Some(0) {
            assert_eq!(lines(&out)[0]["status"], "accepted", "{}", said(&out));
            break;
        }
        assert_eq!(code(&out), Some(6), "{}", said(&out));
        let id = lines(&out)[0]["id"].as_str().expect("id").to_owned();
        assert_eq!(code(&human(&a, &["cancel", &id], "")), Some(0));
        assert!(Instant::now() < deadline, "never accepted: {}", said(&out));
    }
    let heard = listener.until("the proposal", |l| l["event"] == "proposal");
    assert_eq!(heard["name"], "Ada Lovelace");
    assert_eq!(heard["peer"], a_peer.as_str());
    assert_eq!(heard["fingerprint"], fingerprint.as_str());
    listener.stop();

    // Listed without being read, then read and accepted in one run.
    let out = human(&b, &["proposals", "--json"], "");
    assert_eq!(code(&out), Some(0), "{}", said(&out));
    let id = lines(&out)[0]["id"].as_str().expect("id").to_owned();
    let out = human(
        &b,
        &["proposals", "read", &to_a, "--accept", &id, "--json"],
        "",
    );
    assert_eq!(code(&out), Some(0), "{}", said(&out));
    assert_eq!(lines(&out)[0]["status"], "accepted", "{}", said(&out));
    let out = human(&b, &["proposals", "--json"], "");
    assert!(lines(&out).is_empty(), "decided: {}", said(&out));

    // The contact, its route and key; renamed, then deleted.
    let out = human(&b, &["contacts", "--json"], "");
    let contact = lines(&out)[0]["id"].as_str().expect("id").to_owned();
    let out = human(&b, &["contacts", "show", &contact, "--json"], "");
    let shown = &lines(&out)[0];
    assert_eq!(shown["name"], "Ada Lovelace");
    assert_eq!(shown["routes"][0]["peer"], a_peer.as_str());
    assert_eq!(shown["routes"][0]["fingerprint"], fingerprint.as_str());
    // A second card under another name, declined before any edit of the
    // contact: an accept would make the contact's name the new one.
    let out = human(&a, &["card", "set", "Augusta", "King"], "");
    assert_eq!(code(&out), Some(0), "{}", said(&out));
    let listener = Listener::start(&b);
    listener.until("the session ready", |l| {
        l["event"] == "session" && l["session"] == "ready"
    });
    let out = human(&a, &["--wait", "15000", "card", "share", &to_b], "");
    assert_eq!(code(&out), Some(0), "{}", said(&out));
    listener.until("the second proposal", |l| l["event"] == "proposal");
    listener.stop();
    let out = human(&b, &["proposals", "--json"], "");
    let second = lines(&out)[0]["id"].as_str().expect("id").to_owned();
    let out = human(
        &b,
        &["proposals", "read", &to_a, "--decline", &second, "--json"],
        "",
    );
    assert_eq!(code(&out), Some(0), "{}", said(&out));
    assert_eq!(lines(&out)[0]["status"], "declined", "{}", said(&out));
    let out = human(&b, &["proposals", "--json"], "");
    assert!(
        lines(&out).is_empty(),
        "the declined card is gone: {}",
        said(&out)
    );
    let out = human(&b, &["contacts", "--json"], "");
    assert_eq!(
        lines(&out).len(),
        1,
        "declining made no contact: {}",
        said(&out)
    );
    let out = human(&b, &["contacts", "show", &contact, "--json"], "");
    assert_eq!(
        lines(&out)[0]["routes"][0]["fingerprint"],
        fingerprint.as_str(),
        "nor changed the route: {}",
        said(&out)
    );

    let out = human(&b, &["contacts", "show", &contact, "--json"], "");
    assert_eq!(
        lines(&out)[0]["name"],
        "Ada Lovelace",
        "declined, not accepted: {}",
        said(&out)
    );
    assert_eq!(lines(&out)[0]["name_from"], "card", "{}", said(&out));

    let out = human(&b, &["contacts", "rename", &contact, "Countess"], "");
    assert_eq!(code(&out), Some(0), "{}", said(&out));
    let out = human(&b, &["contacts", "show", &contact, "--json"], "");
    assert_eq!(lines(&out)[0]["name_from"], "own", "{}", said(&out));
    let out = human(&b, &["contacts", "photo", &contact, "--none"], "");
    assert_eq!(code(&out), Some(0), "{}", said(&out));
    let out = human(&b, &["contacts", "show", &contact, "--json"], "");
    assert_eq!(lines(&out)[0]["photo_from"], "own", "{}", said(&out));

    let out = human(&b, &["contacts", "delete", &contact], "");
    assert_eq!(code(&out), Some(0), "{}", said(&out));
    let out = human(&b, &["contacts", "--json"], "");
    assert!(lines(&out).is_empty(), "deleted: {}", said(&out));

    a_daemon.terminate().await;
    b_daemon.terminate().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_peer_added_by_address_is_listed_refused_by_class_and_removed() {
    let (a, mut a_daemon, a_peer, _b, mut b_daemon, b_peer) = two_daemons().await;
    let ip = interweave_test_support::net::require_private_interface_v4();
    let address = format!("/ip4/{ip}/tcp/4999/p2p/{}", b_peer.as_str());

    // This node's own addresses, as transportctl prints them, line for line.
    let out = human(&a, &["peers", "show"], "");
    assert_eq!(code(&out), Some(0), "{}", said(&out));
    let shown = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(!shown.is_empty(), "a listening node has an address");
    assert!(
        shown
            .lines()
            .all(|l| l.ends_with(&format!("/p2p/{}", a_peer.as_str()))),
        "{shown}"
    );
    let ctl = a.transportctl(&["peers", "show"], "");
    assert_eq!(String::from_utf8_lossy(&ctl.stdout), shown, "{ctl:?}");
    let out = human(&a, &["peers", "show", "--json"], "");
    let own = &lines(&out)[0];
    assert_eq!(own["peer"], a_peer.as_str(), "{}", said(&out));
    assert_eq!(own["truncated"], false, "{}", said(&out));

    let out = human(&a, &["peers", "add", &address], "");
    assert_eq!(code(&out), Some(0), "{}", said(&out));
    assert_eq!(String::from_utf8_lossy(&out.stdout), "added\n");
    let out = human(&a, &["peers", "add", &address], "");
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        "unchanged\n",
        "{}",
        said(&out)
    );
    let out = human(&a, &["peers", "--json"], "");
    assert_eq!(code(&out), Some(0), "{}", said(&out));
    assert!(
        lines(&out)
            .iter()
            .any(|row| row["address"] == address.as_str() && row["source"] == "added"),
        "{}",
        said(&out)
    );
    // transportctl lists what the client added, as ADR-0062's gate asks.
    let listed = a.transportctl(&["peers", "addresses", "--json"], "");
    assert!(
        String::from_utf8_lossy(&listed.stdout).contains(&address),
        "{listed:?}"
    );

    let loopback = format!("/ip4/127.0.0.1/tcp/4999/p2p/{}", b_peer.as_str());
    let out = human(&a, &["peers", "add", &loopback], "");
    assert_eq!(code(&out), Some(1), "{}", said(&out));
    let said_err = String::from_utf8_lossy(&out.stderr);
    assert!(said_err.contains("special_use"), "{said_err}");

    let out = human(&a, &["peers", "remove", &address], "");
    assert_eq!(code(&out), Some(0), "{}", said(&out));
    assert_eq!(String::from_utf8_lossy(&out.stdout), "removed\n");
    let out = human(&a, &["peers", "--json"], "");
    assert!(
        !lines(&out)
            .iter()
            .any(|row| row["address"] == address.as_str()),
        "{}",
        said(&out)
    );

    a_daemon.terminate().await;
    b_daemon.terminate().await;
}

/// `peers state` names each peer A trusts, one line each from its dial
/// gate: B, whose daemon runs, connected and seen; C, trusted with no
/// daemon, not connected and never seen -- with no `last_seen` member,
/// since this daemon reports the time (j76, G8). Mutation: the
/// `last_seen` member written whatever the daemon reports.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn peers_state_says_which_trusted_peer_is_connected_and_when_each_was_seen() {
    let (a, mut a_daemon, _a_peer, _b, mut b_daemon, b_peer) = two_daemons().await;
    let c_peer = Home::new("human-desktop").write_key();
    let out = human(&a, &["trust", "allow", c_peer.as_str()], "");
    assert_eq!(code(&out), Some(0), "{}", said(&out));

    let row = |rows: &[Value], peer: &TransportIdentity| {
        rows.iter()
            .find(|r| r["peer"] == peer.as_str())
            .cloned()
            .unwrap_or_else(|| panic!("no row for {}: {rows:?}", peer.as_str()))
    };
    let deadline = Instant::now() + PATIENCE;
    let rows = loop {
        let out = human(&a, &["peers", "state", "--json"], "");
        assert_eq!(code(&out), Some(0), "{}", said(&out));
        let rows = lines(&out);
        if row(&rows, &b_peer)["connected"] == true {
            break rows;
        }
        assert!(Instant::now() < deadline, "B never connected: {rows:?}");
        tokio::time::sleep(Duration::from_millis(200)).await;
    };
    assert_eq!(rows.len(), 2, "one row per trusted peer: {rows:?}");
    let b_row = row(&rows, &b_peer);
    assert!(b_row["last_seen_ms"].is_u64(), "{b_row}");
    assert!(b_row.get("last_seen").is_none(), "{b_row}");
    let c_row = row(&rows, &c_peer);
    assert_eq!(c_row["connected"], false, "{c_row}");
    assert_eq!(c_row["last_seen_ms"], Value::Null, "{c_row}");
    assert!(
        c_row.get("last_seen").is_none(),
        "never, not unreported: {c_row}"
    );

    let out = human(&a, &["peers", "state"], "");
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(
        text.contains(&format!("{}  connected", b_peer.as_str())),
        "{text}"
    );
    assert!(
        text.contains(&format!(
            "{}  not connected, last seen never",
            c_peer.as_str()
        )),
        "{text}"
    );

    a_daemon.terminate().await;
    b_daemon.terminate().await;
}

/// `listen --consume --events` run as the binary consumes only what it
/// prints: B listens for session events alone while A's message arrives,
/// and the message is not printed and is still unread after (j76, G7).
/// Mutation: main handing listen no filter.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_listen_filtered_to_session_events_leaves_a_message_unread() {
    let (a, mut a_daemon, a_peer, b, mut b_daemon, b_peer) = two_daemons().await;
    let to_b = format!("{}/{}", b_peer.as_str(), human_id());
    let (listener, _stdin) = Listener::with(
        &b,
        &["listen", "--json", "--consume", "--events", "session"],
    );
    listener.until("the session ready", |l| {
        l["event"] == "session" && l["session"] == "ready"
    });
    send_accepted(&a, &to_b, "not printed, not read");
    // Long enough for B's client to have been handed the message.
    tokio::time::sleep(Duration::from_secs(2)).await;
    let mut printed = Vec::new();
    while let Ok(line) = listener.lines.try_recv() {
        printed.push(line);
    }
    assert!(
        printed.iter().all(|l| l["event"] == "session"),
        "{printed:?}"
    );
    listener.stop();
    let out = human(
        &b,
        &[
            "messages",
            &format!("{}/{}", a_peer.as_str(), human_id()),
            "--json",
        ],
        "",
    );
    assert_eq!(code(&out), Some(0), "{}", said(&out));
    let rows = lines(&out);
    assert!(
        rows.iter()
            .any(|m| m["text"] == "not printed, not read" && m["status"] == "unread"),
        "{rows:?}"
    );

    a_daemon.terminate().await;
    b_daemon.terminate().await;
}

/// Share A's card to `to_b` until B's daemon accepts it, B listening so
/// its store takes the card: the proposal B hears.
fn share_heard(a: &Home, b: &Home, to_b: &str) -> Value {
    let listener = Listener::start(b);
    listener.until("the session ready", |l| {
        l["event"] == "session" && l["session"] == "ready"
    });
    let deadline = Instant::now() + PATIENCE;
    loop {
        let out = human(a, &["--wait", "3000", "card", "share", to_b, "--json"], "");
        if code(&out) == Some(0) {
            break;
        }
        assert_eq!(code(&out), Some(6), "{}", said(&out));
        let id = lines(&out)[0]["id"].as_str().expect("id").to_owned();
        assert_eq!(code(&human(a, &["cancel", &id], "")), Some(0));
        assert!(Instant::now() < deadline, "never accepted: {}", said(&out));
    }
    let heard = listener.until("the proposal", |l| l["event"] == "proposal");
    listener.stop();
    heard
}

/// ADR-0063 decisions 4 and 6, and ADR-0059 decision 9's route deletion,
/// as a shell runs them across two daemons: A's identity shows its
/// fingerprint, B accepts A's first card (the withdrawn --accept-key-change is a usage error), A's key
/// file is damaged and `identity show` reports it, leaving the file as it
/// was. B's contact has one route, A's, so its deletion is refused as a
/// contact delete and nothing changes (a second route is
/// `route_move_and_route_delete_run_as_the_binary`'s). No verb makes or changes a key now, so the
/// key-change half this case once held is gone with that flow.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_first_card_is_accepted_the_only_route_is_kept_and_a_damaged_key_file_is_shown() {
    let (a, mut a_daemon, a_peer, b, mut b_daemon, b_peer, a_human) = two_daemons_keyed(true).await;
    let to_b = format!("{}/{}", b_peer.as_str(), human_id());
    let to_a = format!("{}/{}", a_peer.as_str(), a_human.as_str());

    let out = human(&a, &["card", "set", "Ada"], "");
    assert_eq!(code(&out), Some(0), "{}", said(&out));
    let out = human(&a, &["identity", "show", "--json"], "");
    assert_eq!(code(&out), Some(0), "{}", said(&out));
    let shown = &lines(&out)[0];
    assert_eq!(shown["endpoint"], a_human.as_str());
    let old = shown["fingerprint"]
        .as_str()
        .expect("fingerprint")
        .to_owned();
    let out = human(&a, &["card", "show", "--json"], "");
    assert_eq!(
        lines(&out)[0]["fingerprint"],
        old.as_str(),
        "one key, one fingerprint"
    );
    let out = human(&a, &["identity", "show", "claude"], "");
    assert_eq!(code(&out), Some(1), "not a human endpoint: {}", said(&out));

    let heard = share_heard(&a, &b, &to_b);
    assert_eq!(heard["key"]["state"], "new");
    let id = heard["id"].as_str().expect("id").to_owned();
    let out = human(
        &b,
        &["proposals", "read", &to_a, "--accept-key-change", &id],
        "",
    );
    assert_eq!(code(&out), Some(2), "the flag is withdrawn: {}", said(&out));
    let out = human(&b, &["proposals", "read", &to_a, "--accept", &id], "");
    assert_eq!(code(&out), Some(0), "{}", said(&out));
    let out = human(&b, &["contacts", "--json"], "");
    let contact = lines(&out)[0]["id"].as_str().expect("id").to_owned();

    // The contact's only route: refused as a contact delete, unchanged.
    let out = human(&b, &["contacts", "route", "delete", &contact, &to_a], "");
    assert_eq!(code(&out), Some(1), "{}", said(&out));
    assert!(
        String::from_utf8_lossy(&out.stderr).contains(&format!("contacts delete {contact}")),
        "{}",
        said(&out)
    );
    let out = human(&b, &["contacts", "show", &contact, "--json"], "");
    let routes = &lines(&out)[0]["routes"];
    assert_eq!(routes.as_array().map(Vec::len), Some(1), "{}", said(&out));
    assert_eq!(routes[0]["fingerprint"], old.as_str());

    // A's key file damaged, where the store keeps it: shown as such, and
    // left as it was.
    let file = interweave_human_store::identity_key::key_path(&a.paths, &a_human);
    assert!(file.is_file(), "control: the key is at {}", file.display());
    std::fs::write(&file, "not a record\n").expect("damaged");
    let damaged = std::fs::read(&file).expect("read");
    let out = human(&a, &["identity", "show", "--json"], "");
    assert_eq!(code(&out), Some(1), "{}", said(&out));
    assert_eq!(lines(&out)[0]["key_problem"], "damaged", "{}", said(&out));
    assert_eq!(
        std::fs::read(&file).expect("read"),
        damaged,
        "nothing removed"
    );

    a_daemon.terminate().await;
    b_daemon.terminate().await;
}

/// Contacts written in A's store while no client holds it, by the store's
/// own Accept, each with one route on the human endpoint: `(name, peer,
/// endpoint)`, keys `[1; 32]`, `[2; 32]`... in order. Their ids, in order.
fn seed_contacts(home: &Home, cards: &[(&str, &TransportIdentity, &EndpointId)]) -> Vec<String> {
    let mut store = interweave_human_store::HumanStore::open_profile(
        &home.paths,
        &interweave_human_store::key_custody::FilesystemCustody,
        &human_endpoint(),
        interweave_human_store::StoreOptions::default(),
    )
    .expect("the store");
    cards
        .iter()
        .zip(1_u8..)
        .map(|((name, peer, endpoint), key)| {
            store
                .accept_card(
                    &interweave_human_store::AcceptedCard {
                        peer,
                        endpoint,
                        name,
                        surname: None,
                        identity_key: [key; 32],
                        photo: None,
                    },
                    1_786_600_000_000,
                )
                .expect("accepted")
                .contact_id
        })
        .collect()
}

/// A contact's routes as `contacts show --json` prints them: each
/// `<peer>/<endpoint>`, sorted.
fn shown_routes(home: &Home, contact: &str) -> Vec<String> {
    let out = human(home, &["contacts", "show", contact, "--json"], "");
    assert_eq!(code(&out), Some(0), "{}", said(&out));
    let mut routes: Vec<String> = lines(&out)[0]["routes"]
        .as_array()
        .expect("routes")
        .iter()
        .map(|r| {
            format!(
                "{}/{}",
                r["peer"].as_str().expect("a peer"),
                r["endpoint"].as_str().expect("an endpoint")
            )
        })
        .collect();
    routes.sort();
    routes
}

/// Plan §4 case 6 of the Move build (architect-cto's ruling M3; cards
/// design §6.3; identities design §10 and acceptance 19's last line), as
/// the binary: `contacts route move` moves at once, prints the move and,
/// when the source's last route went, `<contact> deleted` on its own line;
/// `--json` gives `deleted_contact`; a refusal exits 1 with nothing
/// written; and `contacts route delete` removes a route the move put
/// there. Mutation: the deleted line printed on every move.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn route_move_and_route_delete_run_as_the_binary() {
    let (a, mut a_daemon, _a_peer, _b, mut b_daemon, b_peer) = two_daemons().await;
    // The store made as a run makes it, then the contacts written in it.
    let out = human(&a, &["contacts", "--json"], "");
    assert_eq!(code(&out), Some(0), "{}", said(&out));
    let ep = human_endpoint();
    let other = interweave_test_support::endpoint_keys::endpoint_id("other");
    let p = |s: &str| TransportIdentity::parse(s).expect("a PeerId");
    let (bea_peer, cee_peer) = (
        p("12D3KooWRBy97UB99e3J6hiPesre1MZeuNQvfan4gBziswrRJsNK"),
        p("12D3KooWDpJ7As7BWAwRMfu1VU2WCqNjvq387JEYKDBj4kx6nXTN"),
    );
    let ids = seed_contacts(
        &a,
        &[
            ("Ada", &b_peer, &ep),
            ("Bea", &bea_peer, &ep),
            ("Cee", &cee_peer, &ep),
            // Dan holds Cee's PeerId on another endpoint.
            ("Dan", &cee_peer, &other),
        ],
    );
    let (ada, bea, cee, dan) = (&ids[0], &ids[1], &ids[2], &ids[3]);
    let route = |peer: &TransportIdentity, endpoint: &EndpointId| {
        format!("{}/{}", peer.as_str(), endpoint.as_str())
    };
    let (to_b, to_bea, to_cee) = (
        route(&b_peer, &ep),
        route(&bea_peer, &ep),
        route(&cee_peer, &ep),
    );

    // Bea's only route, to Ada: Bea deleted, on its own line.
    let out = human(&a, &["contacts", "route", "move", bea, &to_bea, ada], "");
    assert_eq!(code(&out), Some(0), "{}", said(&out));
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        format!("{to_bea} moved from {bea} to {ada}\n{bea} deleted\n")
    );
    let mut both = vec![to_b.clone(), to_bea.clone()];
    both.sort();
    assert_eq!(shown_routes(&a, ada), both);
    let out = human(&a, &["contacts", "show", bea, "--json"], "");
    assert_eq!(code(&out), Some(1), "Bea is gone: {}", said(&out));

    // That route on to Cee, as JSON: Ada keeps B's, nothing deleted.
    let out = human(
        &a,
        &["contacts", "route", "move", ada, &to_bea, cee, "--json"],
        "",
    );
    assert_eq!(code(&out), Some(0), "{}", said(&out));
    let line = &lines(&out)[0];
    assert_eq!(line["peer"], bea_peer.as_str());
    assert_eq!(line["endpoint"], ep.as_str());
    assert_eq!(line["from"], ada.as_str());
    assert_eq!(line["to"], cee.as_str());
    assert_eq!(line["deleted_contact"], Value::Null);

    // Refused, exit 1, nothing written: the target holds the PeerId, the
    // route is not in the source, the same contact, no such contact.
    let before: Vec<Vec<String>> = [ada, cee, dan]
        .iter()
        .map(|c| shown_routes(&a, c))
        .collect();
    for (why, args) in [
        (
            "the target holds the PeerId",
            [cee.as_str(), to_cee.as_str(), dan.as_str()],
        ),
        (
            "not in the source",
            [ada.as_str(), to_cee.as_str(), dan.as_str()],
        ),
        (
            "the same contact",
            [ada.as_str(), to_b.as_str(), ada.as_str()],
        ),
        (
            "no such contact",
            [ada.as_str(), to_b.as_str(), "no-such-contact"],
        ),
    ] {
        let mut full = vec!["contacts", "route", "move"];
        full.extend(args);
        let out = human(&a, &full, "");
        assert_eq!(code(&out), Some(1), "{why}: {}", said(&out));
        assert!(out.stdout.is_empty(), "{why}: {}", said(&out));
    }
    let after: Vec<Vec<String>> = [ada, cee, dan]
        .iter()
        .map(|c| shown_routes(&a, c))
        .collect();
    assert_eq!(after, before, "nothing written");

    // The route the move put under Cee, deleted by the command line.
    let out = human(&a, &["contacts", "route", "delete", cee, &to_bea], "");
    assert_eq!(code(&out), Some(0), "{}", said(&out));
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        format!("{to_bea} deleted from {cee}\n")
    );
    assert_eq!(shown_routes(&a, cee), vec![to_cee.clone()]);

    a_daemon.terminate().await;
    b_daemon.terminate().await;
}

/// A list of addresses as a script pipes one in (ADR-0062, IPC 2.9's
/// `add_addresses`): added whole, again unchanged, and a list with one
/// refused line adds none of it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_list_of_addresses_is_added_whole_or_refused_by_its_line() {
    let (a, mut a_daemon, _a_peer, _b, mut b_daemon, b_peer) = two_daemons().await;
    let ip = interweave_test_support::net::require_private_interface_v4();
    let at = |port: u16| format!("/ip4/{ip}/tcp/{port}/p2p/{}", b_peer.as_str());
    let list = format!("{}\n\n  {}\n", at(4997), at(4998));

    let out = human(&a, &["peers", "add", "-"], &list);
    assert_eq!(code(&out), Some(0), "{}", said(&out));
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        format!("added {}\nadded {}\n", at(4997), at(4998))
    );
    let file = a.paths.state_dir().join("list.txt");
    std::fs::write(&file, &list).expect("written");
    let path = file.to_str().expect("a UTF-8 path");
    let out = human(&a, &["peers", "add", "--file", path], "");
    assert_eq!(code(&out), Some(0), "{}", said(&out));
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        format!("unchanged {}\nunchanged {}\n", at(4997), at(4998))
    );

    let loopback = format!("/ip4/127.0.0.1/tcp/4999/p2p/{}", b_peer.as_str());
    let refused = format!("{}\n{loopback}\n", at(4996));
    let out = human(&a, &["peers", "add", "-"], &refused);
    assert_eq!(code(&out), Some(1), "{}", said(&out));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("address 2 of 2") && err.contains("special_use"),
        "{err}"
    );
    let out = human(&a, &["peers", "--json"], "");
    let listed = lines(&out);
    assert!(
        listed.iter().any(|row| row["address"] == at(4997).as_str()),
        "{}",
        said(&out)
    );
    assert!(
        !listed.iter().any(|row| row["address"] == at(4996).as_str()),
        "all or none: {}",
        said(&out)
    );
    let out = human(&a, &["peers", "add", "-"], "\n \n");
    assert_eq!(code(&out), Some(1), "an empty list: {}", said(&out));

    a_daemon.terminate().await;
    b_daemon.terminate().await;
}

/// With no daemon at all: `identity show` names any identity the profile
/// holds -- the one in front by name or not, an added one's key file read
/// and never made -- and refuses a later human endpoint `config.yaml`
/// authors, by alias and by id, as no identity of this client (plan §30,
/// the note of 2026-11-25); a list of addresses this client refuses is
/// refused before any socket, exit 1 rather than 3.
#[test]
fn identity_show_names_any_identity_held_and_a_list_is_judged_before_any_daemon() {
    let home = Home::new("human-desktop");
    let peer = Home::new("human-desktop").write_key();
    home.write_key();
    let ip = interweave_test_support::net::require_private_interface_v4();
    let shipped = example(
        "human-desktop.yaml",
        &peer,
        &format!("/ip4/{ip}/tcp/{}", free_port(ip)),
        None,
    );
    let claude = claude_row();
    assert_eq!(shipped.matches(&claude).count(), 1, "the example's shape");
    let (shipped, _human) = key_the_human_endpoint(&home, &shipped);
    home.write_config(&shipped.replace(
        &claude,
        &format!("{}{claude}", human_entry("human-authored")),
    ));
    let spare = overlay_added(&home, "human-spare");

    let out = human(&home, &["identity", "show", "--json"], "");
    assert_eq!(code(&out), Some(0), "{}", said(&out));
    let front = lines(&out)[0]["fingerprint"].clone();
    assert!(front.is_string(), "{}", said(&out));
    let out = human(&home, &["identity", "show", "human", "--json"], "");
    assert_eq!(
        code(&out),
        Some(0),
        "named, the one in front: {}",
        said(&out)
    );
    assert_eq!(lines(&out)[0]["fingerprint"], front);
    let out = human(&home, &["identity", "show", "human-spare", "--json"], "");
    assert_eq!(code(&out), Some(1), "{}", said(&out));
    assert_eq!(lines(&out)[0]["key_problem"], "absent", "{}", said(&out));
    assert_eq!(lines(&out)[0]["endpoint"], id_of("human-spare").as_str());
    let by_id = human(
        &home,
        &["identity", "show", &id_of("human-spare"), "--json"],
        "",
    );
    assert_eq!(
        by_id.stdout, out.stdout,
        "the id names it as the alias does"
    );
    assert!(
        !interweave_human_store::identity_key::key_path(&home.paths, &spare).exists(),
        "no key is made for it"
    );
    let out = human(&home, &["identity", "show", "claude"], "");
    assert_eq!(code(&out), Some(1), "{}", said(&out));
    for named in ["human-authored".to_owned(), id_of("human-authored")] {
        let out = human(&home, &["identity", "show", &named], "");
        assert_eq!(code(&out), Some(1), "{named}: {}", said(&out));
        assert!(
            said(&out).contains(NO_IDENTITY) && out.stdout.is_empty(),
            "{named}: {}",
            said(&out)
        );
    }

    let list = home.paths.state_dir().join("empty.txt");
    std::fs::write(&list, "\n  \n").expect("written");
    let path = list.to_str().expect("a UTF-8 path");
    let out = human(&home, &["peers", "add", "--file", path], "");
    assert_eq!(
        code(&out),
        Some(1),
        "refused before any daemon: {}",
        said(&out)
    );
    let seventeen = (1..=17)
        .map(|n| format!("/ip4/{ip}/tcp/{n}"))
        .collect::<Vec<_>>()
        .join("\n");
    let out = human(&home, &["peers", "add", "-"], &seventeen);
    assert_eq!(code(&out), Some(1), "{}", said(&out));
    let out = human(&home, &["peers", "add", "-"], &format!("/ip4/{ip}/tcp/1\n"));
    assert_eq!(
        code(&out),
        Some(3),
        "the control: a list it takes needs the daemon: {}",
        said(&out)
    );
}

/// The sentence a later authored human endpoint is refused by, wherever a
/// verb names it (`startup::identity`).
const NO_IDENTITY: &str = "no identity of this client";

/// `alias`'s entry, by its test-only key, written into `home`'s endpoint
/// overlay as one this client added, as the daemon's add writes it: for a
/// case with no daemon, which no add can reach. The overlay is replaced
/// whole, so it holds this one added identity.
fn overlay_added(home: &Home, alias: &str) -> EndpointId {
    use std::os::unix::fs::{DirBuilderExt as _, PermissionsExt as _};
    let id = interweave_test_support::endpoint_keys::endpoint_id(alias);
    let file = interweave_profile_config::endpoint_overlay::EndpointOverlay::path_for(&home.paths);
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(file.parent().expect("a state dir"))
        .expect("the state dir");
    std::fs::write(
        &file,
        format!(
            r#"{{"enabled":{{}},"added":[{{"key":"{a}.key","alias":"{alias}","enabled":true,"advertise":false,"allowed_client_kinds":["human-client"]}}],"inbound":{{"{a}":[]}},"outbound":{{"{a}":[]}}}}"#,
            a = id.as_str(),
        ),
    )
    .expect("the overlay");
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o600)).expect("a mode");
    id
}

/// A profile holding two identities, `human` first and `human-spare` the
/// endpoint overlay added, and no daemon.
fn two_human_endpoints_home() -> Home {
    let home = Home::new("human-desktop");
    let peer = Home::new("human-desktop").write_key();
    home.write_key();
    let ip = interweave_test_support::net::require_private_interface_v4();
    let shipped = example(
        "human-desktop.yaml",
        &peer,
        &format!("/ip4/{ip}/tcp/{}", free_port(ip)),
        None,
    );
    home.write_config(&shipped);
    overlay_added(&home, "human-spare");
    home
}

/// `home`'s store as a build before v14 left it: the file this build makes,
/// faked back to v13 and given an own card keyed by a label, which v14
/// rekeys to the identity the store is opened as (STATE.md §Migrations).
fn plant_v13_store(home: &Home) {
    use interweave_human_store::{HumanStore, STORE_FILE, StoreOptions};
    let path = home.paths.human_dir().join(STORE_FILE);
    drop(HumanStore::open(&path, &human_endpoint(), StoreOptions::default()).expect("a store"));
    let conn = rusqlite::Connection::open(&path).expect("the file");
    conn.execute_batch(store_common::UNDO_V14)
        .expect("back to v13");
    conn.execute(
        "INSERT INTO own_cards (endpoint_id, name, surname, photo, created_at, updated_at)
         VALUES ('human', 'Old', NULL, NULL, 1, 1)",
        [],
    )
    .expect("an own card");
}

/// The endpoints holding the planted own card (named `Old`), and the store version.
fn own_card_owners(home: &Home) -> (Vec<String>, i64) {
    use interweave_human_store::at_rest;
    use interweave_human_store::key_custody::FilesystemCustody;
    let conn = at_rest::open_read_only(&home.paths, &FilesystemCustody)
        .expect("the store opens read-only under its key");
    let owners = conn
        .prepare("SELECT endpoint_id FROM own_cards WHERE name = 'Old' ORDER BY endpoint_id")
        .expect("prepare")
        .query_map([], |r| r.get(0))
        .expect("rows")
        .map(|r| r.expect("a row"))
        .collect();
    let version = conn
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .expect("the version");
    (owners, version)
}

/// Schema v14 gives every row an older store holds to the profile's FIRST
/// identity, as the desktop opens it (STATE.md §Migrations v14 (a)); a
/// `--endpoint` only selects what the command speaks as, so the first run
/// after an upgrade through the second identity migrates as the first.
/// Mutation: opening the store as the narrowed endpoint.
#[test]
fn the_upgrade_gives_the_rows_to_the_first_identity_whatever_endpoint_is_named() {
    // With two identities held a send names its identity (STATE.md, A
    // 2026-12-05); with no daemon it is refused (exit 3) after the store
    // has opened and migrated.
    let to = format!(
        "{}/{}",
        Home::new("human-desktop").write_key().as_str(),
        human_id()
    );
    for (extra, case) in [
        (&["--endpoint", "human"][..], "the control, the first named"),
        (&["--endpoint", "human-spare"][..], "--endpoint the second"),
    ] {
        let home = two_human_endpoints_home();
        plant_v13_store(&home);
        let mut args = vec!["--wait", "200", "send", to.as_str(), "hello"];
        args.extend_from_slice(extra);
        let out = human(&home, &args, "");
        assert_eq!(code(&out), Some(3), "{case}: no daemon: {}", said(&out));
        let (owners, version) = own_card_owners(&home);
        assert_eq!(
            version,
            interweave_human_store::SCHEMA_VERSION,
            "{case}: migrated"
        );
        assert_eq!(owners, [human_id()], "{case}: the first identity's card");
    }
}

/// ADR-0060 decision 6 as a shell runs it: a store whose key is gone is
/// reported needing recovery, its discard is refused without the scope it
/// lists, and the confirmed discard recreates it empty. The daemon is A's
/// alone, so the message A sends to B stays pending in A's store.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_store_without_its_key_is_discarded_only_on_its_confirmed_scope() {
    let ip = interweave_test_support::net::require_private_interface_v4();
    let (a, b) = (Home::new("human-desktop"), Home::new("human-desktop"));
    let (_a_peer, b_peer) = (a.write_key(), b.write_key());
    let (a_port, b_port) = (free_port(ip), free_port(ip));
    a.write_config(&example(
        "human-desktop.yaml",
        &b_peer,
        &format!("/ip4/{ip}/tcp/{a_port}"),
        Some(&format!("/ip4/{ip}/tcp/{b_port}/p2p/{}", b_peer.as_str())),
    ));
    let mut a_daemon = a.start(&[]);
    a_daemon.serving(&a).await;

    // `--wait` also bounds the session's opening (cli.rs), and a debug
    // build's opening under a loaded host can pass 500 ms: the send then
    // exits 3 before it is ever asked. 5 s leaves the open room; the step
    // only needs the message to end not delivered (1) or unanswered (6).
    let out = human(
        &a,
        &["send", b_peer.as_str(), "to nobody yet", "--wait", "5000"],
        "",
    );
    assert!(matches!(code(&out), Some(1 | 6)), "{}", said(&out));
    let out = human(&a, &["store", "health", "--json"], "");
    assert_eq!(code(&out), Some(0), "{}", said(&out));
    assert_eq!(lines(&out)[0]["pending"], 1, "{}", said(&out));

    std::fs::remove_file(a.paths.state_dir().join("human-store.key")).expect("the store key");
    let out = human(&a, &["store", "health", "--json"], "");
    assert_eq!(code(&out), Some(5), "{}", said(&out));
    let report = &lines(&out)[0];
    assert_eq!(report["health"], "needs-recovery", "{}", said(&out));
    assert_eq!(report["key"], "absent", "{}", said(&out));

    let out = human(&a, &["store", "discard"], "");
    assert_eq!(code(&out), Some(1), "{}", said(&out));
    assert!(
        String::from_utf8_lossy(&out.stdout).contains("discard     everything"),
        "{}",
        said(&out)
    );
    let out = human(
        &a,
        &["store", "discard", "--confirm", "unfinished-plaintext"],
        "",
    );
    assert_eq!(code(&out), Some(1), "{}", said(&out));
    let out = human(&a, &["store", "health", "--json"], "");
    assert_eq!(lines(&out)[0]["health"], "needs-recovery", "refused, kept");

    let out = human(
        &a,
        &["store", "discard", "--confirm", "everything", "--json"],
        "",
    );
    assert_eq!(code(&out), Some(0), "{}", said(&out));
    assert_eq!(lines(&out)[0]["recreated"], true, "{}", said(&out));
    let out = human(&a, &["store", "health", "--json"], "");
    assert_eq!(code(&out), Some(0), "{}", said(&out));
    let report = &lines(&out)[0];
    assert_eq!(report["key"], "present", "{}", said(&out));
    assert_eq!(report["pending"], 0, "{}", said(&out));

    a_daemon.terminate().await;
}

/// One direction of one connection, as the tap copied it.
type Stream = std::sync::Arc<std::sync::Mutex<Vec<u8>>>;

/// A data-socket stand-in that passes every byte both ways to the
/// daemon's socket and keeps a copy of each direction of each connection
/// apart, so its frames can be read back whole: what a client sends over
/// IPC, read at the client's own socket path. Stopped by [`Tap::stop`].
struct Tap {
    runtime: tempfile::TempDir,
    seen: std::sync::Arc<std::sync::Mutex<Vec<Stream>>>,
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    at: std::path::PathBuf,
    accept: Option<std::thread::JoinHandle<()>>,
}

impl Tap {
    /// A runtime directory of its own whose data socket for `home`'s
    /// profile is the tap, in front of the daemon's.
    fn start(home: &Home) -> Self {
        use std::os::unix::fs::PermissionsExt as _;
        use std::os::unix::net::{UnixListener, UnixStream};
        use std::sync::atomic::Ordering;
        let upstream = home.paths.data_socket().expect("a data socket");
        let relative = upstream
            .strip_prefix(home.roots.runtime_dir.as_deref().expect("a runtime dir"))
            .expect("the socket under the runtime dir")
            .to_owned();
        let runtime = tempfile::tempdir().expect("a runtime dir");
        std::fs::set_permissions(runtime.path(), std::fs::Permissions::from_mode(0o700))
            .expect("private");
        let at = runtime.path().join(relative);
        let parent = at.parent().expect("a parent");
        std::fs::create_dir_all(parent).expect("the run dir");
        std::fs::set_permissions(parent, std::fs::Permissions::from_mode(0o700)).expect("private");
        let listener = UnixListener::bind(&at).expect("the tap listens");
        let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let (s, st) = (std::sync::Arc::clone(&seen), std::sync::Arc::clone(&stop));
        let accept = std::thread::spawn(move || {
            for client in listener.incoming() {
                if st.load(Ordering::SeqCst) {
                    return;
                }
                let Ok(client) = client else { return };
                let Ok(daemon) = UnixStream::connect(&upstream) else {
                    continue;
                };
                for (mut from, mut to) in [
                    (
                        client.try_clone().expect("clone"),
                        daemon.try_clone().expect("clone"),
                    ),
                    (daemon, client),
                ] {
                    let seen = Stream::default();
                    s.lock().expect("lock").push(std::sync::Arc::clone(&seen));
                    std::thread::spawn(move || {
                        use std::io::{Read as _, Write as _};
                        let mut buf = [0_u8; 16 * 1024];
                        loop {
                            match from.read(&mut buf) {
                                Ok(0) | Err(_) => {
                                    let _ = to.shutdown(std::net::Shutdown::Write);
                                    return;
                                }
                                Ok(n) => {
                                    seen.lock().expect("lock").extend_from_slice(&buf[..n]);
                                    if to.write_all(&buf[..n]).is_err() {
                                        return;
                                    }
                                }
                            }
                        }
                    });
                }
            }
        });
        Self {
            runtime,
            seen,
            stop,
            at,
            accept: Some(accept),
        }
    }

    /// `interweave-human` for `home`'s profile, through the tap.
    fn human(&self, home: &Home, args: &[&str]) -> Output {
        let mut command = command(home, args);
        command.env("XDG_RUNTIME_DIR", self.runtime.path());
        command
            .stdin(Stdio::null())
            .output()
            .expect("interweave-human runs")
    }

    /// Every direction of every connection so far, each as one buffer.
    fn seen(&self) -> Vec<Vec<u8>> {
        self.seen
            .lock()
            .expect("lock")
            .iter()
            .map(|s| s.lock().expect("lock").clone())
            .collect()
    }

    fn stop(mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::SeqCst);
        let _ = std::os::unix::net::UnixStream::connect(&self.at);
        if let Some(accept) = self.accept.take() {
            accept.join().expect("the tap's accept ends");
        }
    }
}

/// A picture larger than the card's 256-pixel bound, as a PNG carrying a
/// text block a camera or an editor might leave.
fn picture_file(dir: &std::path::Path) -> std::path::PathBuf {
    let image = image::RgbImage::from_fn(320, 200, |x, y| {
        image::Rgb([
            u8::try_from(x % 256).unwrap_or(0),
            u8::try_from(y % 256).unwrap_or(0),
            128,
        ])
    });
    let mut png = Vec::new();
    image::DynamicImage::ImageRgb8(image)
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .expect("a PNG");
    let path = dir.join("portrait.png");
    std::fs::write(&path, &png).expect("written");
    path
}

/// The forms the secret of `home`'s `human` identity's key could take
/// anywhere else: its bytes, their base64 and their hex. The record's last
/// 32 bytes are the secret at the desktop's filesystem floor (IDK1).
fn key_forms(home: &Home, human: &EndpointId) -> Vec<Vec<u8>> {
    use base64::Engine as _;
    let line = std::fs::read_to_string(interweave_human_store::identity_key::key_path(
        &home.paths,
        human,
    ))
    .expect("the key file");
    let record = base64::engine::general_purpose::STANDARD
        .decode(line.trim())
        .expect("base64");
    let secret = record[record.len() - 32..].to_vec();
    let hex = secret.iter().fold(String::new(), |mut s, b| {
        use std::fmt::Write as _;
        let _ = write!(s, "{b:02x}");
        s
    });
    vec![
        base64::engine::general_purpose::STANDARD
            .encode(&secret)
            .into_bytes(),
        base64::engine::general_purpose::URL_SAFE_NO_PAD
            .encode(&secret)
            .into_bytes(),
        hex.into_bytes(),
        secret,
    ]
}

/// What one direction of an IPC connection carried, made plain: each
/// frame's JSON body (LOCAL-IPC.md: four bytes of length, then the body),
/// each payload's bytes decoded from their base64url, and each
/// `HumanChatV2` payload decoded as the client decodes it, compressed or
/// not. A secret inside a payload is encoded with the payload, at any
/// alignment, so a grep of the wire alone would not see it there.
fn ipc_plain(stream: &[u8]) -> Vec<u8> {
    use base64::Engine as _;
    fn payloads(value: &Value, out: &mut Vec<u8>) {
        match value {
            Value::Object(map) => {
                if let (Some(Value::String(media)), Some(Value::String(bytes))) =
                    (map.get("media_type"), map.get("bytes"))
                {
                    let raw = base64::engine::general_purpose::URL_SAFE_NO_PAD
                        .decode(bytes.trim_end_matches('='))
                        .expect("a payload's bytes are base64url");
                    if let Ok(info) = interweave_human_chat_protocol::parse_media_type(media) {
                        let text = interweave_human_chat_protocol::decode_envelope_bytes(
                            &raw,
                            info.encoding,
                        )
                        .expect("a HumanChatV2 payload decodes");
                        out.extend_from_slice(text.as_bytes());
                    }
                    out.extend_from_slice(&raw);
                }
                map.values().for_each(|v| payloads(v, out));
            }
            Value::Array(list) => list.iter().for_each(|v| payloads(v, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    let mut rest = stream;
    while rest.len() >= 4 {
        let len = u32::from_be_bytes(rest[..4].try_into().expect("four bytes")) as usize;
        let Some(body) = rest.get(4..4 + len) else {
            break;
        };
        out.extend_from_slice(body);
        if let Ok(value) = serde_json::from_slice::<Value>(body) {
            payloads(&value, &mut out);
        }
        rest = &rest[4 + len..];
    }
    out
}

fn holds(haystack: &[u8], forms: &[Vec<u8>]) -> bool {
    forms
        .iter()
        .any(|f| haystack.windows(f.len()).any(|w| w == f.as_slice()))
}

/// `card set --photo` with a real image file, run once end to end: the
/// photo prepared, shared, proposed with a photo, accepted as the card's;
/// and across that run the identity's private key is in no byte the
/// client sent over IPC, in no log of either daemon and in nothing the
/// client printed (human-client-ui.md section 13; plan section 29's
/// exit gate). The tap's control: it read the share's `direct.send` and,
/// decoded from its payload, the card's name.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_photo_set_from_a_file_reaches_the_contact_and_the_key_stays_in_its_file() {
    let (a, mut a_daemon, a_peer, b, mut b_daemon, b_peer, a_human) = two_daemons_keyed(true).await;
    let to_b = format!("{}/{}", b_peer.as_str(), human_id());
    let to_a = format!("{}/{}", a_peer.as_str(), a_human.as_str());
    let scratch = tempfile::tempdir().expect("scratch");
    let picture = picture_file(scratch.path());
    let picture = picture.to_str().expect("a UTF-8 path");
    let tap = Tap::start(&a);
    let mut printed = Vec::new();
    let mut keep = |out: &Output| {
        printed.extend_from_slice(&out.stdout);
        printed.extend_from_slice(&out.stderr);
    };

    let out = tap.human(&a, &["card", "set", "Ada", "Lovelace", "--photo", picture]);
    keep(&out);
    assert_eq!(code(&out), Some(0), "{}", said(&out));
    let out = tap.human(&a, &["card", "show", "--json"]);
    keep(&out);
    assert_eq!(lines(&out)[0]["has_photo"], true, "{}", said(&out));

    let listener = Listener::start(&b);
    listener.until("the session ready", |l| {
        l["event"] == "session" && l["session"] == "ready"
    });
    let deadline = Instant::now() + PATIENCE;
    loop {
        let out = tap.human(&a, &["--wait", "3000", "card", "share", &to_b, "--json"]);
        keep(&out);
        if code(&out) == Some(0) {
            break;
        }
        assert_eq!(code(&out), Some(6), "{}", said(&out));
        let id = lines(&out)[0]["id"].as_str().expect("id").to_owned();
        keep(&tap.human(&a, &["cancel", &id]));
        assert!(Instant::now() < deadline, "never accepted: {}", said(&out));
    }
    let heard = listener.until("the proposal", |l| l["event"] == "proposal");
    assert_eq!(heard["has_photo"], true, "the card carries the photo");
    listener.stop();

    let out = human(&b, &["proposals", "--json"], "");
    let id = lines(&out)[0]["id"].as_str().expect("id").to_owned();
    let out = human(
        &b,
        &["proposals", "read", &to_a, "--accept", &id, "--json"],
        "",
    );
    assert_eq!(lines(&out)[0]["status"], "accepted", "{}", said(&out));
    let out = human(&b, &["contacts", "--json"], "");
    let contact = lines(&out)[0]["id"].as_str().expect("id").to_owned();
    let out = human(&b, &["contacts", "show", &contact, "--json"], "");
    assert_eq!(
        lines(&out)[0]["photo_from"],
        "card",
        "the accepted photo is the card's: {}",
        said(&out)
    );

    let traffic: Vec<u8> = tap.seen().iter().flat_map(|s| ipc_plain(s)).collect();
    tap.stop();
    a_daemon.terminate().await;
    b_daemon.terminate().await;
    let forms = key_forms(&a, &a_human);
    assert!(
        holds(&traffic, &[b"direct.send".to_vec()]) && holds(&traffic, &[b"Lovelace".to_vec()]),
        "the control: the tap carried the share and its card was read back ({} bytes)",
        traffic.len()
    );
    assert!(!holds(&traffic, &forms), "the key went over IPC");
    assert!(!holds(&printed, &forms), "the client printed the key");
    for (who, log) in [("A", a_daemon.log()), ("B", b_daemon.log())] {
        assert!(
            !holds(log.as_bytes(), &forms),
            "daemon {who} logged the key"
        );
    }
}

/// Each `HumanChatV2` card in what one direction of an IPC connection
/// carried, as its text: the payloads [`ipc_plain`] decodes, kept apart.
fn ipc_cards(stream: &[u8]) -> Vec<String> {
    use base64::Engine as _;
    fn cards(value: &Value, out: &mut Vec<String>) {
        match value {
            Value::Object(map) => {
                if let (Some(Value::String(media)), Some(Value::String(bytes))) =
                    (map.get("media_type"), map.get("bytes"))
                    && let Ok(info) = interweave_human_chat_protocol::parse_media_type(media)
                {
                    let raw = base64::engine::general_purpose::URL_SAFE_NO_PAD
                        .decode(bytes.trim_end_matches('='))
                        .expect("a payload's bytes are base64url");
                    let text =
                        interweave_human_chat_protocol::decode_envelope_bytes(&raw, info.encoding)
                            .expect("a HumanChatV2 payload decodes");
                    if interweave_human_chat_protocol::is_card(&text) {
                        out.push(text);
                    }
                }
                map.values().for_each(|v| cards(v, out));
            }
            Value::Array(list) => list.iter().for_each(|v| cards(v, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    let mut rest = stream;
    while rest.len() >= 4 {
        let len = u32::from_be_bytes(rest[..4].try_into().expect("four bytes")) as usize;
        let Some(body) = rest.get(4..4 + len) else {
            break;
        };
        if let Ok(value) = serde_json::from_slice::<Value>(body) {
            cards(&value, &mut out);
        }
        rest = &rest[4 + len..];
    }
    out
}

/// Plan section 29's exit gate (b): A's card shared into two conversations
/// with B, at B's `human` and at B's `claude` -- two identities of one
/// node, which the fake cannot hold apart (app-core's `cards.rs`) -- is
/// A's `human` identity's card each time, read back where it arrived:
/// from that route, verifying on it and on no other identity of A's node,
/// with A's own card's name and key. And every card A's client handed its
/// daemon over IPC verifies as that identity's and no other. The tap's
/// control: it read both shares. A's other identity, `claude`, holds no
/// key here, so "no other" is shown by the signature, which binds the
/// route it was made for (two identities each with a key are section 30's).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_card_shared_to_two_conversations_is_the_conversations_identitys_each_time() {
    use interweave_human_chat_protocol::{CardRoute, Classified, classify};
    use interweave_human_store::identity_key::{self, FilesystemCustody};
    use interweave_local_client_api::{
        DataCapability, DataSessionBinding as _, DataSessionPort as _, SessionEvent, SessionRequest,
    };

    let (a, mut a_daemon, a_peer, b, mut b_daemon, b_peer, a_human) = two_daemons_keyed(true).await;
    let (b_front, claude_id) = (
        human_endpoint(),
        interweave_test_support::endpoint_keys::endpoint_id("claude"),
    );
    let out = human(&a, &["card", "set", "Ada", "Lovelace"], "");
    assert_eq!(code(&out), Some(0), "{}", said(&out));
    let key = identity_key::open(&a.paths, &a_human, &FilesystemCustody)
        .expect("opens")
        .expect("the key A's endpoint was given before the start");

    // B's two identities, each held by a session of the kind its entry
    // admits, so what arrives at each is read as the daemon handed it over.
    let binding = b.binding();
    let open = |kind: &str, endpoint: &EndpointId| {
        binding.open(
            SessionRequest::new(
                kind,
                Some(endpoint.clone()),
                [DataCapability::Commands, DataCapability::Events],
            )
            .expect("bounds"),
        )
    };
    let human_session = open("human-client", &b_front).await.expect("B's human");
    let claude_session = open("claude-channel", &claude_id)
        .await
        .expect("B's claude");

    let tap = Tap::start(&a);
    let mut arrived = Vec::new();
    for (to, session) in [(&b_front, &human_session), (&claude_id, &claude_session)] {
        let conversation = format!("{}/{}", b_peer.as_str(), to.as_str());
        let deadline = Instant::now() + PATIENCE;
        loop {
            let out = tap.human(
                &a,
                &["--wait", "3000", "card", "share", &conversation, "--json"],
            );
            if code(&out) == Some(0) {
                break;
            }
            assert_eq!(code(&out), Some(6), "{}", said(&out));
            let id = lines(&out)[0]["id"].as_str().expect("id").to_owned();
            assert_eq!(code(&tap.human(&a, &["cancel", &id])), Some(0));
            assert!(Instant::now() < deadline, "never accepted: {}", said(&out));
        }
        let deadline = Instant::now() + PATIENCE;
        let direct = loop {
            let got = session.events(usize::MAX).await.expect("B's events");
            if let Some(d) = got.into_iter().find_map(|e| match e {
                SessionEvent::Direct(d) => Some(d),
                _ => None,
            }) {
                break d;
            }
            assert!(Instant::now() < deadline, "{conversation}: nothing arrived");
            tokio::time::sleep(Duration::from_millis(50)).await;
        };
        assert_eq!(&direct.destination_endpoint, to, "{conversation}");
        arrived.push((conversation, direct));
    }

    let as_identity = |text: &str, endpoint: &EndpointId| {
        classify(
            text,
            CardRoute {
                source_peer: &a_peer,
                source_endpoint: endpoint,
            },
        )
    };
    for (conversation, direct) in &arrived {
        assert_eq!(direct.source_peer, a_peer, "{conversation}");
        assert_eq!(
            direct.source_endpoint, a_human,
            "{conversation}: from the identity A's client holds"
        );
        let media = direct.payload.media_type().expect("a media type");
        let info =
            interweave_human_chat_protocol::parse_media_type(media.as_str()).expect("HumanChatV2");
        let text = interweave_human_chat_protocol::decode_envelope_bytes(
            direct.payload.bytes(),
            info.encoding,
        )
        .expect("decodes");
        let Classified::Card(card) = as_identity(&text, &a_human) else {
            panic!("{conversation}: not A's human card: {text}");
        };
        assert_eq!(card.name, "Ada", "{conversation}");
        assert_eq!(card.surname.as_deref(), Some("Lovelace"), "{conversation}");
        assert_eq!(
            card.identity_key,
            key.public_key(),
            "{conversation}: its key"
        );
        assert!(
            matches!(as_identity(&text, &claude_id), Classified::MalformedCard(_)),
            "{conversation}: it would not pass as A's other identity's"
        );
    }

    let sent: Vec<String> = tap.seen().iter().flat_map(|s| ipc_cards(s)).collect();
    tap.stop();
    assert!(
        sent.len() >= 2,
        "the control: the tap read both shares, {sent:?}"
    );
    for text in &sent {
        assert!(
            matches!(as_identity(text, &a_human), Classified::Card(_)),
            "a card A's client sent is not its human identity's: {text}"
        );
        let envelope: Value = serde_json::from_str(text).expect("JSON");
        assert!(
            envelope
                .get("from_endpoint")
                .is_none_or(|e| e == a_human.as_str()),
            "a card names another identity: {text}"
        );
    }
    a_daemon.terminate().await;
    b_daemon.terminate().await;
}

/// The control-plane carrier (architect-cto's REQUEST of 2026-10-27, the
/// owner's priority), through the binary and two daemons: `listen --json
/// --input --consume` sends a stdin line over its own lease and answers it
/// with its ref (G1), prints a message with the local endpoint that got it
/// (G6) and leaves it read, no unread row in the store (G3); `send
/// --no-pending` that is never accepted is cancelled and leaves nothing
/// pending (G4); and an endpoint the profile does not offer is refused
/// (G2).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_control_plane_carrier_sends_consumes_and_names_its_endpoint() {
    use std::io::Write as _;
    let (a, mut a_daemon, a_peer, b, mut b_daemon, b_peer) = two_daemons().await;
    let to_a = format!("{}/{}", a_peer.as_str(), human_id());
    let to_b = format!("{}/{}", b_peer.as_str(), human_id());

    let (listener, mut input) = Listener::with(&b, &["listen", "--json", "--input", "--consume"]);
    listener.until("the session ready", |l| {
        l["event"] == "session" && l["session"] == "ready"
    });
    // A takes what B sends only while a client of A holds its lease.
    let a_listener = Listener::start(&a);
    a_listener.until("A's session ready", |l| {
        l["event"] == "session" && l["session"] == "ready"
    });
    writeln!(input, "not json").expect("written");
    let refused = listener.until("the refusal", |l| l["event"] == "input-refused");
    assert_eq!(refused["ref"], Value::Null);
    let deadline = Instant::now() + PATIENCE;
    loop {
        writeln!(
            input,
            r#"{{"send":{{"conversation":"{to_a}","text":"over the lease","ref":"r1"}}}}"#
        )
        .expect("written");
        input.flush().expect("flushed");
        let answer = listener.until("the send's answer", |l| {
            l["event"] == "outbound" && l["ref"] == "r1"
        });
        let id = answer["id"].as_str().expect("an id").to_owned();
        let last = listener.until("its last status", |l| {
            l["event"] == "outbound"
                && l["id"] == id.as_str()
                && matches!(l["status"].as_str(), Some("accepted" | "needs-attention"))
        });
        assert_eq!(
            last["ref"], "r1",
            "every outbound event of its row names its ref"
        );
        if last["status"] == "accepted" {
            break;
        }
        assert!(Instant::now() < deadline, "never accepted: {last}");
    }
    a_listener.until("B's line at A", |l| {
        l["event"] == "message" && l["text"] == "over the lease"
    });
    a_listener.stop();

    send_accepted(&a, &to_b, "consumed by the carrier");
    let message = listener.until("the message", |l| {
        l["event"] == "message" && l["text"] == "consumed by the carrier"
    });
    assert_eq!(message["local_endpoint"], human_id().as_str(), "G6");
    // Read as printed, before listen looks at the stop: no wait here.
    drop(input);
    listener.stop();
    let out = human(&b, &["store", "health", "--json"], "");
    assert_eq!(code(&out), Some(0), "{}", said(&out));
    assert_eq!(lines(&out)[0]["unread"], 0, "consumed: {}", said(&out));

    // G4: with B's daemon gone, an ephemeral send to B is never accepted:
    // it is cancelled when its wait ends.
    b_daemon.terminate().await;
    let out = human(
        &a,
        &[
            "--wait",
            "1500",
            "send",
            &to_b,
            "ephemeral",
            "--no-pending",
            "--json",
        ],
        "",
    );
    assert_eq!(code(&out), Some(1), "{}", said(&out));
    assert_eq!(lines(&out)[0]["status"], "cancelled");
    assert_eq!(lines(&out)[0]["pending"], false);
    let out = human(&a, &["store", "health", "--json"], "");
    assert_eq!(
        lines(&out)[0]["pending"],
        0,
        "nothing left to send: {}",
        said(&out)
    );

    // G2: an endpoint the profile does not offer is refused, none made --
    // and refused before the store or a lease is asked for: with another
    // client holding both, the refusal is the endpoint's (exit 1), not the
    // held store's (exit 4). A lease the refused run took would end with
    // it, so only that order shows it took none (#477 F11).
    let holder = Listener::start(&a);
    holder.until("the holder's session ready", |l| {
        l["event"] == "session" && l["session"] == "ready"
    });
    // A configured endpoint of another client's kind is not one a human
    // client may use; an alias no entry carries is refused as unknown.
    let unknown = human(&a, &["listen", "--endpoint", "not-offered"], "");
    assert_eq!(code(&unknown), Some(1), "{}", said(&unknown));
    assert!(
        said(&unknown).contains("no configured endpoint has the alias 'not-offered'"),
        "{}",
        said(&unknown)
    );
    let out = human(&a, &["listen", "--endpoint", "claude"], "");
    assert_eq!(
        code(&out),
        Some(1),
        "the endpoint's refusal: {}",
        said(&out)
    );
    assert!(
        said(&out).contains("not one a human client may use"),
        "{}",
        said(&out)
    );
    holder.stop();
    let listed = a.transportctl(&["endpoints", "list", "--json"], "");
    let listed: Value = serde_json::from_slice(&listed.stdout).expect("the list");
    assert!(
        listed["endpoints"]
            .as_array()
            .expect("rows")
            .iter()
            .all(|row| row["id"] != "not-offered"),
        "none made: {listed}"
    );

    a_daemon.terminate().await;
}

/// G2 through the binary: on a profile holding a second identity, one
/// the daemon's add put in the overlay, `listen --endpoint` leases that
/// one and no other. A later human endpoint `config.yaml` authors is no
/// identity of this client (plan §30, the note of 2026-11-25): named by
/// `send --endpoint` or by `identities enable`, it is refused with exit 1
/// by the sentence that says so. Mutations: `--endpoint` parsed and the
/// profile's first endpoint leased all the same; `startup::identity` with
/// no held check -- neither is refused by that sentence.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn listen_with_endpoint_leases_the_one_named() {
    let ip = interweave_test_support::net::require_private_interface_v4();
    let a = Home::new("human-desktop");
    a.write_key();
    // A peer the profile names, never started.
    let other = Home::new("human-desktop").write_key();
    let claude = claude_row();
    let config = example(
        "human-desktop.yaml",
        &other,
        &format!("/ip4/{ip}/tcp/{}", free_port(ip)),
        None,
    );
    assert!(config.contains(&claude), "the example's claude row");
    a.write_config(&config.replacen(&claude, &format!("{}{claude}", human_entry("control")), 1));
    let mut a_daemon = a.start(&[]);
    a_daemon.serving(&a).await;
    let added = add_identity(&a, "zelinda").await;

    let to = format!("{}/{}", other.as_str(), human_id());
    // `send` and `identities enable`, which end whatever they are given:
    // `listen` with the refusal broken would hold its lease until stopped.
    for args in [
        vec![
            "--wait",
            "200",
            "send",
            to.as_str(),
            "hi",
            "--endpoint",
            "control",
        ],
        vec!["identities", "enable", "control"],
    ] {
        let out = human(&a, &args, "");
        assert_eq!(code(&out), Some(1), "{args:?}: {}", said(&out));
        assert!(said(&out).contains(NO_IDENTITY), "{args:?}: {}", said(&out));
    }
    let listener = Listener::with(&a, &["listen", "--json", "--endpoint", "zelinda"]).0;
    listener.until("the session ready", |l| {
        l["event"] == "session" && l["session"] == "ready"
    });
    let listed = a.transportctl(&["endpoints", "list", "--json"], "");
    let listed: Value = serde_json::from_slice(&listed.stdout).expect("the list");
    let leased: Vec<&Value> = listed["endpoints"]
        .as_array()
        .expect("rows")
        .iter()
        .filter(|row| !row["lease"].is_null())
        .map(|row| &row["id"])
        .collect();
    assert_eq!(leased, [&Value::from(added.as_str())], "{listed}");
    listener.stop();
    a_daemon.terminate().await;
}

/// An identity added to `home`'s serving daemon over the admin socket, as
/// the desktop's add form adds one: its key made in `endpoint-keys/`, the
/// daemon writing the entry, aliased `alias`, to the overlay.
async fn add_identity(home: &Home, alias: &str) -> EndpointId {
    use interweave_human_store::identity_key::FilesystemCustody;
    use interweave_local_client_api::{
        AdminBinding as _, AdminCapability, AdminPort as _, EndpointAddChange,
    };
    let key = interweave_human_store::identity_key::create(&home.paths, &FilesystemCustody)
        .expect("a key, as the form makes it");
    let added = key.endpoint().clone();
    let admin = home
        .binding()
        .admin([AdminCapability::Endpoints].into())
        .await
        .expect("an admin port");
    assert_eq!(
        admin
            .add_endpoint(
                interweave_profile_config::endpoint_key::key_file_name(&added),
                alias.to_owned(),
                vec!["human-client".to_owned()],
            )
            .await,
        Ok(EndpointAddChange::Added(added.clone()))
    );
    added
}

/// A profile whose daemon serves, with an identity added over the admin
/// socket as the desktop's add form adds one -- its key made in
/// `endpoint-keys/`, the daemon writing the entry to the overlay -- and a
/// pending-add record naming it in the store: what an add that was
/// answered `added` leaves when the record's delete then failed. No
/// desktop runs, since its start would settle the record (plan §30's
/// settlement bullet); the store is opened here as the desktop opens it.
async fn added_with_its_record() -> (Home, Daemon, EndpointId) {
    use interweave_human_store::key_custody::FilesystemCustody;

    let home = Home::new("human-desktop");
    let peer = Home::new("human-desktop").write_key();
    home.write_key();
    let ip = interweave_test_support::net::require_private_interface_v4();
    home.write_config(&example(
        "human-desktop.yaml",
        &peer,
        &format!("/ip4/{ip}/tcp/{}", free_port(ip)),
        None,
    ));
    let mut daemon = home.start(&[]);
    daemon.serving(&home).await;

    let added = add_identity(&home, "zelinda").await;
    let mut store = interweave_human_store::HumanStore::open_profile(
        &home.paths,
        &FilesystemCustody,
        &human_endpoint(),
        interweave_human_store::StoreOptions::default(),
    )
    .expect("the store, as the desktop opens it");
    store.add_pending_add(&added).expect("the record");
    drop(store);
    (home, daemon, added)
}

/// The endpoints `identities list --json` printed, in order.
fn listed_ids(out: &Output) -> Vec<String> {
    lines(out)
        .iter()
        .map(|row| row["endpoint"].as_str().expect("an id").to_owned())
        .collect()
}

/// The note `identities list` says when the record could not be read.
const UNCHECKED: &str = "the message store could not be read";

/// Ruling 4 of 2026-11-28, its first half against the shipped daemon:
/// an identity the overlay added, which the daemon lists, is not printed
/// while a pending-add record names it, and no note is said. The control:
/// the record deleted, the same list prints it after the first identity,
/// with no `--endpoint` naming it. Mutation: `admin::listed` without its
/// filter -- the added id is printed with the record there.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn identities_list_prints_no_id_a_pending_add_record_names() {
    let (home, mut daemon, added) = added_with_its_record().await;

    let out = human(&home, &["identities", "list", "--json"], "");
    assert_eq!(code(&out), Some(0), "{}", said(&out));
    assert_eq!(listed_ids(&out), [human_id()], "{}", said(&out));
    assert!(
        !String::from_utf8_lossy(&out.stderr).contains(UNCHECKED),
        "{}",
        said(&out)
    );

    let mut store = interweave_human_store::HumanStore::open_profile(
        &home.paths,
        &interweave_human_store::key_custody::FilesystemCustody,
        &human_endpoint(),
        interweave_human_store::StoreOptions::default(),
    )
    .expect("the store");
    assert!(store.forget_pending_add(&added).expect("deleted"));
    drop(store);
    let out = human(&home, &["identities", "list", "--json"], "");
    assert_eq!(code(&out), Some(0), "{}", said(&out));
    assert_eq!(
        listed_ids(&out),
        [human_id(), added.as_str().to_owned()],
        "the control: the added identity, once no record names it: {}",
        said(&out)
    );
    assert!(daemon.terminate().await.success(), "{}", daemon.log());
}

/// Ruling 4's third condition against the shipped daemon: a store that is
/// there and does not open -- its key file moved away -- is said on
/// stderr, the daemon's rows for the held identities are printed as it
/// holds them, the one case in which an id a record names may be, and the
/// exit is the list's: 0 with the daemon, 3 without it, as before.
/// Mutations: the read's error taken as no record -- the note is missing;
/// the read's error refusing the list -- exit 5 and no rows.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_store_that_does_not_open_prints_a_note_and_the_daemons_list_with_the_exit_unchanged() {
    let (home, mut daemon, added) = added_with_its_record().await;
    let key = interweave_human_store::store_key::key_path(&home.paths);
    std::fs::rename(&key, key.with_extension("moved")).expect("the store key moved away");

    let out = human(&home, &["identities", "list", "--json"], "");
    assert_eq!(code(&out), Some(0), "{}", said(&out));
    assert_eq!(
        listed_ids(&out),
        [human_id(), added.as_str().to_owned()],
        "{}",
        said(&out)
    );
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains(UNCHECKED) && stderr.contains("key file is missing"),
        "{}",
        said(&out)
    );

    assert!(daemon.terminate().await.success(), "{}", daemon.log());
    let out = human(&home, &["identities", "list", "--json"], "");
    assert_eq!(code(&out), Some(3), "no daemon, as before: {}", said(&out));
}

/// The one JSON line a verb printed.
fn line(out: &Output) -> Value {
    let lines = lines(out);
    assert_eq!(lines.len(), 1, "{}", said(out));
    lines[0].clone()
}

/// `identities create` and `identities remove` against the shipped
/// daemon (plan §30 step 1's command half), each ending a real daemon
/// produces: with no daemon a create makes nothing (exit 3); `--endpoint`
/// on create and a name past a card's bound are usage errors (exit 2);
/// a create is `created` (exit 0) and `identities list` prints it; the
/// first identity is never removed (exit 1); a remove without `--confirm
/// remove` lists and removes nothing (exit 1, as `store discard`); the default is refused
/// (exit 1, nothing changed); the confirmed remove is `removed` (exit 0),
/// its key gone and `identities list` no longer printing it. The endings
/// a real daemon cannot be made to produce (`unknown`, `not_finished`,
/// `unfinished`, `unfinished_rows`) are `src/identities_tests.rs`'s, over a
/// scripted admin port. Mutation: `identities::remove` without its
/// default check -- the rows go and the daemon refuses the remove,
/// `unfinished_rows` (exit 7).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_identity_is_created_listed_refused_while_default_and_removed() {
    let home = Home::new("human-desktop");
    let peer = Home::new("human-desktop").write_key();
    home.write_key();
    let ip = interweave_test_support::net::require_private_interface_v4();
    home.write_config(&example(
        "human-desktop.yaml",
        &peer,
        &format!("/ip4/{ip}/tcp/{}", free_port(ip)),
        None,
    ));
    let keys = interweave_human_store::identity_key::key_path(&home.paths, &human_endpoint())
        .parent()
        .expect("endpoint-keys")
        .to_owned();
    let key_files = || std::fs::read_dir(&keys).map_or(0, |d| d.flatten().count());
    let before = key_files();

    let out = human(&home, &["identities", "create", "Ada", "--json"], "");
    assert_eq!(code(&out), Some(3), "no daemon: {}", said(&out));
    assert_eq!(key_files(), before, "nothing made: {}", said(&out));
    let out = human(
        &home,
        &["identities", "create", "Ada", "--endpoint", "human"],
        "",
    );
    assert_eq!(code(&out), Some(2), "{}", said(&out));
    let out = human(&home, &["identities", "create", &"a".repeat(1_000)], "");
    assert_eq!(code(&out), Some(2), "{}", said(&out));

    let mut daemon = home.start(&[]);
    daemon.serving(&home).await;

    let out = human(
        &home,
        &["identities", "create", "Ada", "Lovelace", "--json"],
        "",
    );
    assert_eq!(code(&out), Some(0), "{}", said(&out));
    let made = line(&out);
    assert_eq!(made["ending"], "created", "{}", said(&out));
    assert_eq!(made["card"], "saved", "{}", said(&out));
    let id = made["endpoint"].as_str().expect("its id").to_owned();
    let listed = human(&home, &["identities", "list", "--json"], "");
    assert_eq!(
        listed_ids(&listed),
        [human_id(), id.clone()],
        "{}",
        said(&listed)
    );

    let out = human(
        &home,
        &["identities", "remove", "human", "--confirm", "remove"],
        "",
    );
    assert_eq!(code(&out), Some(1), "the first: {}", said(&out));
    assert!(said(&out).contains("never removed"), "{}", said(&out));

    let out = human(&home, &["identities", "remove", &id, "--json"], "");
    assert_eq!(code(&out), Some(1), "{}", said(&out));
    assert!(said(&out).contains("nothing was removed"), "{}", said(&out));
    let shown = line(&out);
    assert_eq!(shown["ending"], "listed");
    assert_eq!(shown["pending"], 0);
    assert_eq!(shown["removed"], false);
    assert_eq!(
        shown["others_still_have"],
        serde_json::json!(["name", "photo"]),
        "{}",
        said(&out)
    );
    // The text form, as the person reads it: its third line says what
    // the people who saved this identity still have (Stage 22's gate:
    // Remove's confirmation says what counterparties keep).
    let out = human(&home, &["identities", "remove", &id], "");
    assert_eq!(code(&out), Some(1), "{}", said(&out));
    let told = String::from_utf8_lossy(&out.stdout).into_owned();
    assert_eq!(
        told.lines().nth(2),
        Some(
            "people who saved this identity as a contact still have its name and photo; \
             their messages to it reach no one; to them, a new identity you add later is \
             a different one"
        ),
        "{}",
        said(&out)
    );

    let out = human(&home, &["identities", "default", &id], "");
    assert_eq!(code(&out), Some(0), "{}", said(&out));
    let out = human(
        &home,
        &["identities", "remove", &id, "--confirm", "remove", "--json"],
        "",
    );
    assert_eq!(code(&out), Some(1), "the default: {}", said(&out));
    assert_eq!(line(&out)["ending"], "refused");
    let still = human(&home, &["identities", "list", "--json"], "");
    assert_eq!(
        listed_ids(&still),
        [human_id(), id.clone()],
        "{}",
        said(&still)
    );
    let added = EndpointId::parse_derived(&id).expect("an id");
    assert!(
        interweave_human_store::identity_key::key_path(&home.paths, &added).exists(),
        "nothing changed"
    );
    let out = human(&home, &["identities", "default", "human"], "");
    assert_eq!(code(&out), Some(0), "{}", said(&out));

    let out = human(
        &home,
        &["identities", "remove", &id, "--confirm", "remove"],
        "",
    );
    assert_eq!(code(&out), Some(0), "{}", said(&out));
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        format!("removed {id}\n")
    );
    let after = human(&home, &["identities", "list", "--json"], "");
    assert_eq!(listed_ids(&after), [human_id()], "{}", said(&after));
    assert!(
        !interweave_human_store::identity_key::key_path(&home.paths, &added).exists(),
        "its key is gone"
    );
    assert!(daemon.terminate().await.success(), "{}", daemon.log());
}

/// A profile whose daemon serves, the shape the identities cases above
/// build by hand: the example's human endpoint, no desktop.
async fn serving_profile() -> (Home, Daemon) {
    let home = Home::new("human-desktop");
    let peer = Home::new("human-desktop").write_key();
    home.write_key();
    let ip = interweave_test_support::net::require_private_interface_v4();
    home.write_config(&example(
        "human-desktop.yaml",
        &peer,
        &format!("/ip4/{ip}/tcp/{}", free_port(ip)),
        None,
    ));
    let mut daemon = home.start(&[]);
    daemon.serving(&home).await;
    (home, daemon)
}

/// The `name` of the own card `card show --json` prints as `id`.
fn card_name(home: &Home, id: &str) -> String {
    let out = human(home, &["--endpoint", id, "card", "show", "--json"], "");
    assert_eq!(code(&out), Some(0), "{}", said(&out));
    line(&out)["name"].as_str().expect("a name").to_owned()
}

/// `id`'s alias in the daemon's own endpoint list.
async fn daemon_alias(home: &Home, id: &EndpointId) -> Option<String> {
    view(&endpoint_views(home).await, id).alias.clone()
}

/// Stage 22 gate (b) 7b: `identities rename` run as the binary against
/// the shipped daemon, where its unit tests have a scripted admin port.
/// A created identity ("Ada Lovelace") is renamed with `--alias`: exit 0,
/// ending `renamed`, alias `renamed`, card `written`; the daemon's own
/// endpoint list carries the new alias, `card show` as that identity the
/// new name, and `identities list` the same ids as before. The same
/// rename again reports the alias `unchanged`, and a name alone leaves
/// the alias. The refusal a real daemon gives: another identity's alias
/// is `alias_taken`, exit 1, the card unwritten and the alias as it was.
/// Mutation seen to fail it: `identities::rename` skipping the
/// `rename_alias` call, and again skipping the card write.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn identities_rename_sets_the_alias_and_card_name_on_the_daemon_and_is_refused_a_taken_alias()
{
    let (home, mut daemon) = serving_profile().await;
    let taken = add_identity(&home, "zelinda").await;
    let out = human(
        &home,
        &["identities", "create", "Ada", "Lovelace", "--json"],
        "",
    );
    assert_eq!(code(&out), Some(0), "{}", said(&out));
    let id = line(&out)["endpoint"].as_str().expect("its id").to_owned();
    let made = EndpointId::parse_derived(&id).expect("an id");
    assert_ne!(
        daemon_alias(&home, &made).await.as_deref(),
        Some("grace"),
        "the control"
    );
    assert_eq!(card_name(&home, &id), "Ada Lovelace");
    let ids_before = listed_ids(&human(&home, &["identities", "list", "--json"], ""));

    let out = human(
        &home,
        &[
            "identities",
            "rename",
            &id,
            "Grace",
            "Hopper",
            "--alias",
            "grace",
            "--json",
        ],
        "",
    );
    assert_eq!(code(&out), Some(0), "{}", said(&out));
    let done = line(&out);
    assert_eq!(done["ending"], "renamed", "{}", said(&out));
    assert_eq!(done["endpoint"], id.as_str(), "{}", said(&out));
    assert_eq!(done["alias"], "renamed", "{}", said(&out));
    assert_eq!(done["card"], "written", "{}", said(&out));
    assert_eq!(
        daemon_alias(&home, &made).await.as_deref(),
        Some("grace"),
        "the daemon's own alias"
    );
    assert_eq!(card_name(&home, &id), "Grace Hopper");
    let listed = human(&home, &["identities", "list", "--json"], "");
    assert_eq!(listed_ids(&listed), ids_before, "{}", said(&listed));

    // The alias already as asked, then a name alone.
    let out = human(
        &home,
        &[
            "identities",
            "rename",
            &id,
            "Grace",
            "Hopper",
            "--alias",
            "grace",
            "--json",
        ],
        "",
    );
    assert_eq!(code(&out), Some(0), "{}", said(&out));
    assert_eq!(line(&out)["alias"], "unchanged", "{}", said(&out));
    let out = human(&home, &["identities", "rename", &id, "Grace", "Murray"], "");
    assert_eq!(code(&out), Some(0), "a card alone: {}", said(&out));
    assert!(said(&out).contains("renamed"), "{}", said(&out));
    assert_eq!(card_name(&home, &id), "Grace Murray");
    assert_eq!(daemon_alias(&home, &made).await.as_deref(), Some("grace"));

    // The daemon refuses an alias another identity holds: nothing written.
    let out = human(
        &home,
        &[
            "identities",
            "rename",
            &id,
            "Taken",
            "Name",
            "--alias",
            "zelinda",
            "--json",
        ],
        "",
    );
    assert_eq!(code(&out), Some(1), "{}", said(&out));
    let refused = line(&out);
    assert_eq!(refused["ending"], "refused", "{}", said(&out));
    assert_eq!(refused["alias"], "alias_taken", "{}", said(&out));
    assert_eq!(refused["card"], "not_written", "{}", said(&out));
    assert_eq!(card_name(&home, &id), "Grace Murray", "the card untouched");
    assert_eq!(daemon_alias(&home, &made).await.as_deref(), Some("grace"));
    assert_eq!(
        daemon_alias(&home, &taken).await.as_deref(),
        Some("zelinda")
    );
    assert!(daemon.terminate().await.success(), "{}", daemon.log());
}

/// Stage 22 gate (b) 4: `identities create` against a daemon whose
/// profile holds as many endpoints as it may (`MAX_ENDPOINTS`, filled
/// through the admin socket as the add form adds), where the bound's
/// daemon side is composition's and the client side was only over a
/// scripted port. The create is `limit` (exit 1, `endpoint` null), and
/// nothing was written: the daemon still lists the bound's count,
/// `identities list` the same ids, `endpoint-keys/` the same files (the
/// key made for the add is taken back) and no pending-add record is
/// left. Mutation seen to fail it: `create` reading the daemon's bound
/// refusal as `failed`.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn identities_create_at_the_endpoint_bound_ends_limit_and_writes_nothing() {
    use interweave_human_store::key_custody::FilesystemCustody;
    use interweave_profile_config::MAX_ENDPOINTS;
    let (home, mut daemon) = serving_profile().await;
    let mut held = endpoint_views(&home).await.len();
    while held < MAX_ENDPOINTS {
        add_identity(&home, &format!("fill{held}")).await;
        held += 1;
    }
    assert_eq!(endpoint_views(&home).await.len(), MAX_ENDPOINTS, "full");
    let keys = interweave_human_store::identity_key::key_path(&home.paths, &human_endpoint())
        .parent()
        .expect("endpoint-keys")
        .to_owned();
    let key_files = || std::fs::read_dir(&keys).map_or(0, |d| d.flatten().count());
    let before_keys = key_files();
    let before = human(&home, &["identities", "list", "--json"], "");
    assert_eq!(code(&before), Some(0), "{}", said(&before));
    let before_ids = listed_ids(&before);
    assert!(!before_ids.is_empty(), "{}", said(&before));

    let out = human(
        &home,
        &["identities", "create", "Ada", "Lovelace", "--json"],
        "",
    );
    assert_eq!(code(&out), Some(1), "{}", said(&out));
    let refused = line(&out);
    assert_eq!(refused["ending"], "limit", "{}", said(&out));
    assert!(refused["endpoint"].is_null(), "{}", said(&out));

    assert_eq!(endpoint_views(&home).await.len(), MAX_ENDPOINTS);
    let after = human(&home, &["identities", "list", "--json"], "");
    assert_eq!(listed_ids(&after), before_ids, "{}", said(&after));
    assert_eq!(key_files(), before_keys, "no key left behind");
    assert_eq!(
        interweave_human_store::at_rest::pending_adds_read_only(&home.paths, &FilesystemCustody)
            .expect("the record reads"),
        Vec::<EndpointId>::new(),
        "no pending-add record"
    );
    assert!(daemon.terminate().await.success(), "{}", daemon.log());
}

/// Every stored join of `home`'s store, as `(identity, channel)`, read
/// with no lock while no client runs.
fn store_joins(home: &Home) -> std::collections::BTreeSet<(String, String)> {
    let conn = interweave_human_store::at_rest::open_read_only(
        &home.paths,
        &interweave_human_store::key_custody::FilesystemCustody,
    )
    .expect("the store opens read-only under its key");
    let mut stmt = conn
        .prepare("SELECT local_endpoint_id, channel_id FROM channel_joins")
        .expect("a select");
    stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .expect("rows")
        .map(|r| r.expect("a row"))
        .collect()
}

/// How many posts to `#channel` wait under `identity` in `home`'s store.
fn waiting(home: &Home, identity: &EndpointId, channel: &str) -> i64 {
    interweave_human_store::at_rest::open_read_only(
        &home.paths,
        &interweave_human_store::key_custody::FilesystemCustody,
    )
    .expect("the store opens read-only under its key")
    .query_row(
        "SELECT COUNT(*) FROM pending_outbound WHERE local_endpoint_id = ?1 AND channel_id = ?2",
        [identity.as_str(), channel],
        |r| r.get(0),
    )
    .expect("a count")
}

/// A post to `#channel` waiting under `identity` in `home`'s store, as a
/// send that found no daemon would leave one; no client runs.
fn seed_waiting_post(home: &Home, identity: &EndpointId, channel: &str) {
    use interweave_human_store::{
        AppMessageId, HumanStore, NewOutbound, OutboundDestination, StoreOptions,
    };
    HumanStore::open_profile(
        &home.paths,
        &interweave_human_store::key_custody::FilesystemCustody,
        &human_endpoint(),
        StoreOptions::default(),
    )
    .expect("the store")
    .handle_speaking_as(identity.clone())
    .commit_pending_outbound(&NewOutbound {
        app_message_id: AppMessageId::parse(format!("{:032x}", 0x5e4d)).expect("an id"),
        transport_message_id: interweave_transport_api::MessageId::from_bytes(
            0x5e4d_u128.to_be_bytes(),
        ),
        destination: OutboundDestination::Broadcast(
            interweave_transport_api::ChannelId::parse(channel).expect("a channel id"),
        ),
        media_type: None,
        payload: b"waiting to be posted".to_vec(),
        created_at: 1,
    })
    .expect("committed pending");
}

/// One post to `#channel` from `home`'s first identity: published, or,
/// when `--wait` ends with it still on its way, cancelled.
fn post_once(home: &Home, channel: &str, text: &str) {
    let to = format!("#{channel}");
    let out = human(home, &["--wait", "3000", "send", &to, "-"], text);
    match code(&out) {
        Some(0) => {}
        Some(6) => {
            let printed = String::from_utf8_lossy(&out.stdout).into_owned();
            let id = printed.split_whitespace().next().expect("the id printed");
            let cancelled = human(home, &["cancel", id], "");
            assert_eq!(code(&cancelled), Some(0), "{}", said(&cancelled));
        }
        _ => panic!("a post to {to}: {}", said(&out)),
    }
}

/// Post to `#channel` from `peer` until `listener` prints a message, a new
/// post each turn: a broadcast is published once and never retried, and
/// the peer's daemon publishes to the listener's only once it has heard
/// that daemon's subscription. The message printed.
fn heard_a_post(peer: &Home, channel: &str, listener: &Listener) -> Value {
    let deadline = Instant::now() + 2 * PATIENCE;
    let mut n = 0;
    loop {
        n += 1;
        post_once(peer, channel, &format!("post {n}"));
        if let Some(line) = heard_within(listener, Duration::from_secs(3)) {
            return line;
        }
        assert!(Instant::now() < deadline, "no post heard after {n}");
    }
}

/// The first message `listener` prints within `quiet`, if any.
fn heard_within(listener: &Listener, quiet: Duration) -> Option<Value> {
    let until = Instant::now() + quiet;
    loop {
        let left = until.saturating_duration_since(Instant::now());
        match listener.lines.recv_timeout(left) {
            Ok(line) if line["event"] == "message" => return Some(line),
            Ok(_) => {}
            Err(_) => return None,
        }
    }
}

/// `channels --json` for `identity`: each line's channel, standing and
/// unread count.
fn channel_lines(home: &Home, identity: &str) -> Vec<(String, String, u64)> {
    let out = human(home, &["channels", "--endpoint", identity, "--json"], "");
    assert_eq!(code(&out), Some(0), "{}", said(&out));
    lines(&out)
        .iter()
        .map(|l| {
            (
                l["channel"].as_str().expect("a channel").to_owned(),
                l["standing"].as_str().expect("a standing").to_owned(),
                l["unread"].as_u64().expect("a count"),
            )
        })
        .collect()
}

/// human-client-ui.md §13, "the command-line client joins and leaves as
/// the graphical clients do and lists for an identity the channels they
/// list for it, each command naming its identity, a join or a leave that
/// names none being refused while two identities are held, and a
/// confirmed leave being refused where more posts are pending than the
/// count it confirms", against the shipped daemons. With two identities
/// held, `channels`, `channels join` and `channels leave` without
/// `--endpoint` are usage errors (exit 2) naming no identity, and nothing
/// is stored. `channels join '#news' --endpoint zelinda` is `joined` as
/// the added identity (exit 0), its one stored join, then
/// `already-joined`; `channels` lists #news for it and not for the first.
/// A `listen --endpoint zelinda` then takes a post the other daemon
/// publishes: its session joined the stored join. With a post waiting
/// under it, `channels leave` alone is `would-leave` (exit 1) with the
/// counts and the flags to confirm with; `--confirm leave` without the
/// count is `more-pending` (exit 1), nothing changed; with `--pending 1`
/// it is `left` and `cancelled 1` (exit 0), the join and the post gone,
/// the unread posts listed under `not-joined`. A later `listen` as it
/// takes no post: its session joins the channel no more.
/// Mutation: `names_its_identity` admitting every run -- `channels` with
/// no `--endpoint` ends 0, not 2.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_channel_verbs_name_their_identity_and_join_list_and_leave_as_it() {
    let (a, mut a_daemon, _a_peer, b, mut b_daemon, _b_peer) = two_daemons().await;
    let added = add_identity(&a, "zelinda").await;
    let first = human_id();

    for args in [
        vec!["channels"],
        vec!["channels", "join", "news"],
        vec!["channels", "leave", "news"],
    ] {
        let out = human(&a, &args, "");
        assert_eq!(code(&out), Some(2), "{args:?}: {}", said(&out));
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(err.contains("--endpoint"), "{args:?}: {}", said(&out));
        assert!(
            !err.contains(added.as_str()) && !err.contains(&first) && !err.contains("zelinda"),
            "naming no identity: {}",
            said(&out)
        );
    }

    let out = human(
        &a,
        &[
            "channels",
            "join",
            "#news",
            "--endpoint",
            "zelinda",
            "--json",
        ],
        "",
    );
    assert_eq!(code(&out), Some(0), "{}", said(&out));
    let joined = line(&out);
    assert_eq!(joined["ending"], "joined", "{}", said(&out));
    assert_eq!(joined["channel"], "#news");
    assert_eq!(joined["identity"], added.as_str());
    let out = human(
        &a,
        &[
            "channels",
            "join",
            "news",
            "--endpoint",
            "zelinda",
            "--json",
        ],
        "",
    );
    assert_eq!(code(&out), Some(0), "{}", said(&out));
    assert_eq!(line(&out)["ending"], "already-joined", "{}", said(&out));
    assert_eq!(
        store_joins(&a),
        [(added.as_str().to_owned(), "news".to_owned())].into()
    );
    assert_eq!(
        channel_lines(&a, "zelinda"),
        [("#news".to_owned(), "joined".to_owned(), 0)]
    );
    assert!(
        channel_lines(&a, &first).iter().all(|(c, ..)| c != "#news"),
        "the first identity lists no #news"
    );

    let out = human(&b, &["channels", "join", "news"], "");
    assert_eq!(code(&out), Some(0), "the peer joins: {}", said(&out));
    let listener = Listener::with(&a, &["listen", "--json", "--endpoint", "zelinda"]).0;
    listener.until("the session ready", |l| {
        l["event"] == "session" && l["session"] == "ready"
    });
    let heard = tokio::task::block_in_place(|| heard_a_post(&b, "news", &listener));
    assert_eq!(heard["status"], "unread", "{heard}");
    listener.stop();
    let listed = channel_lines(&a, "zelinda");
    assert_eq!(listed.len(), 1, "{listed:?}");
    let (_, standing, unread) = listed[0].clone();
    assert_eq!(standing, "joined");
    assert!(unread >= 1, "{listed:?}");

    seed_waiting_post(&a, &added, "news");
    let out = human(
        &a,
        &[
            "channels",
            "leave",
            "news",
            "--endpoint",
            "zelinda",
            "--json",
        ],
        "",
    );
    assert_eq!(code(&out), Some(1), "{}", said(&out));
    let would = line(&out);
    assert_eq!(would["ending"], "would-leave", "{}", said(&out));
    assert_eq!(would["identity"], added.as_str());
    assert_eq!(would["unread"], unread);
    assert_eq!(would["kept"], 0);
    assert_eq!(would["pending"], 1);
    assert_eq!(would["confirm"], "--confirm leave --pending 1");
    assert_eq!(would["left"], false);

    let out = human(
        &a,
        &[
            "channels",
            "leave",
            "news",
            "--endpoint",
            "zelinda",
            "--confirm",
            "leave",
            "--json",
        ],
        "",
    );
    assert_eq!(code(&out), Some(1), "{}", said(&out));
    let more = line(&out);
    assert_eq!(more["ending"], "more-pending", "{}", said(&out));
    assert_eq!(more["pending"], 1);
    assert_eq!(more["confirmed"], 0);
    assert_eq!(store_joins(&a).len(), 1, "nothing changed");
    assert_eq!(waiting(&a, &added, "news"), 1, "nothing changed");

    let out = human(
        &a,
        &[
            "channels",
            "leave",
            "news",
            "--endpoint",
            "zelinda",
            "--confirm",
            "leave",
            "--pending",
            "1",
            "--json",
        ],
        "",
    );
    assert_eq!(code(&out), Some(0), "{}", said(&out));
    let left = line(&out);
    assert_eq!(left["ending"], "left", "{}", said(&out));
    assert_eq!(left["identity"], added.as_str());
    assert_eq!(left["cancelled"], 1);
    assert!(store_joins(&a).is_empty(), "the join is gone");
    assert_eq!(waiting(&a, &added, "news"), 0, "the post is cancelled");
    assert_eq!(
        channel_lines(&a, "zelinda"),
        [("#news".to_owned(), "not-joined".to_owned(), unread)]
    );

    let listener = Listener::with(&a, &["listen", "--json", "--endpoint", "zelinda"]).0;
    listener.until("the session ready", |l| {
        l["event"] == "session" && l["session"] == "ready"
    });
    for n in 0..4 {
        tokio::task::block_in_place(|| post_once(&b, "news", &format!("after the leave {n}")));
        if let Some(line) = heard_within(&listener, Duration::from_secs(3)) {
            panic!("a post heard after the leave: {line}");
        }
    }
    listener.stop();
    assert!(a_daemon.terminate().await.success(), "{}", a_daemon.log());
    assert!(b_daemon.terminate().await.success(), "{}", b_daemon.log());
}

/// human-client-ui.md §13, "a channel of the profile's `channels.desired`
/// is the first identity's, listed for it before any post, with no Leave
/// offered ..., and no added identity holds it unless that identity
/// joined it", on the command line: `channels` lists #room for the first
/// identity as `settings` before any post, `channels join room` as it is
/// `settings` (exit 0) and writes nothing, `channels leave room` as it is
/// `settings` (exit 1); the added identity lists no #room until its own
/// `channels join room`, which is `joined` and lists it `joined`.
/// Mutation: `startup::speak_as` keeping `channels.desired` for an added
/// identity -- zelinda lists #room before its join.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_configurations_channel_is_the_first_identitys_on_the_command_line() {
    let home = Home::new("human-desktop");
    let peer = Home::new("human-desktop").write_key();
    home.write_key();
    let ip = interweave_test_support::net::require_private_interface_v4();
    let config = example(
        "human-desktop.yaml",
        &peer,
        &format!("/ip4/{ip}/tcp/{}", free_port(ip)),
        None,
    );
    assert!(
        config.contains("channels: { desired: [] }"),
        "the example joins none"
    );
    home.write_config(
        &config.replace("channels: { desired: [] }", "channels: { desired: [room] }"),
    );
    let mut daemon = home.start(&[]);
    daemon.serving(&home).await;
    let added = add_identity(&home, "zelinda").await;
    let first = human_id();

    assert_eq!(
        channel_lines(&home, &first),
        [("#room".to_owned(), "settings".to_owned(), 0)]
    );
    let out = human(
        &home,
        &["channels", "join", "room", "--endpoint", &first, "--json"],
        "",
    );
    assert_eq!(code(&out), Some(0), "{}", said(&out));
    assert_eq!(line(&out)["ending"], "settings", "{}", said(&out));
    assert!(store_joins(&home).is_empty(), "nothing written");
    let out = human(
        &home,
        &[
            "channels",
            "leave",
            "room",
            "--endpoint",
            &first,
            "--confirm",
            "leave",
        ],
        "",
    );
    assert_eq!(code(&out), Some(1), "{}", said(&out));
    assert!(
        String::from_utf8_lossy(&out.stdout).starts_with("settings #room as "),
        "{}",
        said(&out)
    );

    assert!(
        channel_lines(&home, "zelinda").is_empty(),
        "no added identity holds it"
    );
    let out = human(
        &home,
        &[
            "channels",
            "join",
            "room",
            "--endpoint",
            "zelinda",
            "--json",
        ],
        "",
    );
    assert_eq!(code(&out), Some(0), "{}", said(&out));
    assert_eq!(line(&out)["ending"], "joined", "{}", said(&out));
    assert_eq!(
        store_joins(&home),
        [(added.as_str().to_owned(), "room".to_owned())].into()
    );
    assert_eq!(
        channel_lines(&home, "zelinda"),
        [("#room".to_owned(), "joined".to_owned(), 0)]
    );
    assert!(daemon.terminate().await.success(), "{}", daemon.log());
}
