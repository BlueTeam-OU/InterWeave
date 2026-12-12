// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The binary as a script runs it, with no daemon: `--help` names every
//! verb and exit code, a usage error is exit 2, and a profile that cannot
//! be resolved is exit 1 before anything is opened. What a verb does
//! against a daemon is `tests/desktop-e2e/tests/human_cli.rs`'s. (Being
//! here also makes cargo build the binary for that suite.)

#![cfg(unix)]
#![allow(clippy::expect_used)]

use interweave_test_support::endpoint_keys::endpoint_id;
use std::process::{Command, Output};

fn human(args: &[&str], xdg: &std::path::Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_interweave-human"))
        .args(args)
        .env_clear()
        .env("XDG_CONFIG_HOME", xdg.join("config"))
        .env("XDG_DATA_HOME", xdg.join("data"))
        .env("XDG_STATE_HOME", xdg.join("state"))
        .env("XDG_CACHE_HOME", xdg.join("cache"))
        .env("XDG_RUNTIME_DIR", xdg.join("run"))
        .output()
        .expect("the binary runs")
}

#[test]
fn help_names_every_verb_and_every_exit_code() {
    let xdg = tempfile::tempdir().expect("tempdir");
    let out = human(&["--help"], xdg.path());
    assert_eq!(out.status.code(), Some(0));
    let help = String::from_utf8(out.stdout).expect("utf-8");
    for verb in [
        "status",
        "conversations",
        "messages",
        "read",
        "send",
        "cancel|retry|unkeep",
        "listen",
        "channels",
        "channels join",
        "channels leave",
        "trust list",
        "trust allow|revoke",
        "identities list",
        "identities enable|disable",
        "identities default",
        "identities create",
        "identities remove",
        "identities rename",
        "store health",
        "store discard",
        "card show",
        "card set",
        "card share",
        "proposals read",
        "contacts show",
        "contacts rename",
        "contacts photo",
        "contacts delete",
        "peers add|remove",
        "peers show",
        "identity show",
        "contacts route delete",
        "peers add -|--file",
    ] {
        assert!(help.contains(verb), "{verb} in --help");
    }
    for code in 0..=9 {
        assert!(
            help.contains(&format!("\n  {code}  ")),
            "exit {code} in --help"
        );
    }
}

#[test]
fn a_usage_error_is_exit_2_and_prints_the_usage() {
    let xdg = tempfile::tempdir().expect("tempdir");
    let out = human(&["--profile", "p", "launch"], xdg.path());
    assert_eq!(out.status.code(), Some(2));
    assert!(out.stdout.is_empty());
    assert!(String::from_utf8_lossy(&out.stderr).contains("usage:"));
}

#[test]
fn batch_fours_flags_out_of_place_are_exit_2() {
    let xdg = tempfile::tempdir().expect("tempdir");
    for args in [
        // No command since ADR-0067 decision 5, its old flag with it.
        &[
            "--profile",
            "p",
            "identity",
            "new-key",
            "--confirm",
            "key-change",
        ][..],
        &[
            "--profile",
            "p",
            "store",
            "discard",
            "--confirm",
            "key-change",
        ][..],
        &["--profile", "p", "read", "#c", "--accept-key-change", "u1"][..],
        &["--profile", "p", "peers", "remove", "--file", "f"][..],
        &["--profile", "p", "contacts", "route", "delete", "c1", "#c"][..],
    ] {
        let out = human(args, xdg.path());
        assert_eq!(out.status.code(), Some(2), "{args:?}: {out:?}");
        assert!(out.stdout.is_empty(), "{args:?}");
    }
}

#[test]
fn a_profile_with_no_configuration_is_refused_with_exit_1() {
    let xdg = tempfile::tempdir().expect("tempdir");
    let out = human(&["--profile", "absent", "status"], xdg.path());
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(out.stdout.is_empty());
    assert!(
        !xdg.path().join("state").exists(),
        "nothing is created for a profile that does not resolve"
    );
}

/// `send ... -` reads stdin to its bound and refuses a text one byte past
/// it with exit 1, naming the bound, before the profile is resolved or
/// anything opened; at the bound the text is taken, and the absent profile
/// is what refuses it (the control). Mutation: the bound not checked.
#[test]
fn a_message_on_stdin_past_its_bound_is_refused_before_anything_opens() {
    use std::io::Write as _;
    // `MAX_SEND_STDIN_BYTES`, 256 KiB, as the README states it.
    const BOUND: usize = 256 * 1024;
    for (size, refused_for_size) in [(BOUND + 1, true), (BOUND, false)] {
        let xdg = tempfile::tempdir().expect("tempdir");
        let mut child = Command::new(env!("CARGO_BIN_EXE_interweave-human"))
            .args([
                "--profile",
                "absent",
                "send",
                &format!(
                    "12D3KooWDpJ7As7BWAwRMfu1VU2WCqNjvq387JEYKDBj4kx6nXTN/{}",
                    endpoint_id("human").as_str()
                ),
                "-",
            ])
            .env_clear()
            .env("XDG_CONFIG_HOME", xdg.path().join("config"))
            .env("XDG_DATA_HOME", xdg.path().join("data"))
            .env("XDG_STATE_HOME", xdg.path().join("state"))
            .env("XDG_CACHE_HOME", xdg.path().join("cache"))
            .env("XDG_RUNTIME_DIR", xdg.path().join("run"))
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .expect("the binary runs");
        let mut stdin = child.stdin.take().expect("stdin");
        // Written whole or until the binary stops reading: a refusal at
        // the bound closes the pipe under the rest.
        let _ = stdin.write_all(&vec![b'a'; size]);
        drop(stdin);
        let out = child.wait_with_output().expect("it ends");
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(1), "{size}: {stderr}");
        assert_eq!(
            stderr.contains("larger than 256 KiB"),
            refused_for_size,
            "{size}: {stderr}"
        );
        assert!(
            !xdg.path().join("state").exists(),
            "nothing is created for {size}"
        );
    }
}

/// A profile `p` under private roots in `xdg` holding two identities, by
/// key: `human`, authored, and `spare`, which the endpoint overlay added
/// (a later authored human entry is no identity a verb may name). The
/// daemon's data socket is returned listening, and counts what connects
/// to it.
fn profile_with_a_listening_socket(
    xdg: &std::path::Path,
) -> (
    interweave_profile_config::ProfilePaths,
    std::sync::Arc<std::sync::atomic::AtomicUsize>,
) {
    use interweave_profile_config::{ProfilePaths, XdgRoots};
    use std::os::unix::fs::{DirBuilderExt as _, PermissionsExt as _};
    for sub in ["config", "data", "state", "cache", "run"] {
        std::fs::DirBuilder::new()
            .mode(0o700)
            .create(xdg.join(sub))
            .expect("an xdg dir");
    }
    let roots = XdgRoots {
        config_home: xdg.join("config"),
        data_home: xdg.join("data"),
        state_home: xdg.join("state"),
        cache_home: xdg.join("cache"),
        runtime_dir: Some(xdg.join("run")),
    };
    let paths = ProfilePaths::resolve("p", &roots).expect("paths");
    let file = paths.config_file();
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(file.parent().expect("a parent"))
        .expect("the config dir");
    let entry = |alias: &str| {
        format!(
            "    - {{ key: {}.key, alias: {alias}, enabled: true, advertise: false, \
             allowed_client_kinds: [human-client], inbound: inherit_profile_trust, \
             outbound: inherit_profile_trust }}\n",
            endpoint_id(alias).as_str()
        )
    };
    let text = format!(
        "schema_version: 2
runtime: {{ deployment: daemon-ipc }}
profile: {{ name: p }}
transport:
  backend: libp2p
  listen: {{ addresses: [\"/ip4/127.0.0.1/tcp/0\"] }}
identity: {{ algorithm: ed25519 }}
trust: {{ policy: static-allowlist, allowed_peers: [] }}
endpoints:
  registration_policy: configured-only
  default_direct_endpoint: human
  entries:
{}ipc: {{ enabled: true, socket_layout: split-data-admin }}
channels: {{ desired: [] }}
",
        entry("human"),
    );
    std::fs::write(&file, text).expect("config");
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).expect("a mode");
    let overlay = interweave_profile_config::endpoint_overlay::EndpointOverlay::path_for(&paths);
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(overlay.parent().expect("a state dir"))
        .expect("the state dir");
    std::fs::write(
        &overlay,
        format!(
            r#"{{"enabled":{{}},"added":[{{"key":"{a}.key","alias":"spare","enabled":true,"advertise":false,"allowed_client_kinds":["human-client"]}}],"inbound":{{"{a}":[]}},"outbound":{{"{a}":[]}}}}"#,
            a = endpoint_id("spare").as_str(),
        ),
    )
    .expect("the overlay");
    std::fs::set_permissions(&overlay, std::fs::Permissions::from_mode(0o600)).expect("a mode");

    let socket = paths.data_socket().expect("socket");
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(socket.parent().expect("a parent"))
        .expect("the run dir");
    let connections = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    for socket in [socket, paths.admin_socket().expect("admin socket")] {
        let listener = std::os::unix::net::UnixListener::bind(socket).expect("bind");
        let counted = connections.clone();
        // Closes each connection at once: the client gets no hello answer
        // and ends, which is all the control needs.
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                counted.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                drop(stream);
            }
        });
    }
    (paths, connections)
}

/// A pending-add record naming an id with its key made, as a create the
/// daemon never applied leaves it: the overlay holds no entry for it.
fn a_record_no_overlay_holds(
    paths: &interweave_profile_config::ProfilePaths,
) -> interweave_transport_api::EndpointId {
    use interweave_human_store::key_custody::FilesystemCustody;
    use interweave_human_store::{HumanStore, StoreOptions};
    let key =
        interweave_human_store::identity_key::create(paths, &FilesystemCustody).expect("a key");
    let id = key.endpoint().clone();
    let mut store = HumanStore::open_profile(
        paths,
        &FilesystemCustody,
        &endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("the store opens");
    store.add_pending_add(&id).expect("the record");
    id
}

/// The records the store holds, read as a client reads them.
fn records(
    paths: &interweave_profile_config::ProfilePaths,
) -> Vec<interweave_transport_api::EndpointId> {
    use interweave_human_store::key_custody::FilesystemCustody;
    use interweave_human_store::{HumanStore, StoreOptions};
    HumanStore::open_profile(
        paths,
        &FilesystemCustody,
        &endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("the store opens")
    .pending_adds()
    .expect("the records")
}

/// A private temporary directory for one run's XDG roots.
fn private_dir() -> tempfile::TempDir {
    let xdg = tempfile::tempdir().expect("tempdir");
    std::fs::set_permissions(
        xdg.path(),
        std::os::unix::fs::PermissionsExt::from_mode(0o700),
    )
    .expect("private");
    xdg
}

/// `identities remove` of an id only a pending-add record names (the
/// overlay holds no entry for it, an add the daemon never applied),
/// without `--confirm remove`: refused with exit 1 as an id still being
/// added, before any socket and with nothing settled -- no listing on
/// stdout, the record and the key where they were. Mutation: the
/// unconfirmed run's `refuse_recorded` dropped -- the listing is printed.
#[test]
fn an_unconfirmed_remove_of_an_id_only_a_record_names_settles_nothing() {
    use std::sync::atomic::Ordering::SeqCst;
    let xdg = private_dir();
    let (paths, connections) = profile_with_a_listening_socket(xdg.path());
    let id = a_record_no_overlay_holds(&paths);
    let out = human(
        &["--profile", "p", "identities", "remove", id.as_str()],
        xdg.path(),
    );
    let stderr = String::from_utf8_lossy(&out.stderr);
    std::thread::sleep(std::time::Duration::from_millis(200));
    assert_eq!(out.status.code(), Some(1), "{stderr}");
    assert!(
        stderr.contains(&format!("identity {} is still being added", id.as_str())),
        "{stderr}"
    );
    assert!(out.stdout.is_empty(), "no listing: {:?}", out.stdout);
    assert_eq!(connections.load(SeqCst), 0, "no socket opened");
    assert_eq!(
        records(&paths),
        std::slice::from_ref(&id),
        "the record kept"
    );
    assert!(
        interweave_human_store::identity_key::key_path(&paths, &id).exists(),
        "the key kept"
    );
}

/// An id no pending-add record names and the profile does not hold is
/// refused as unknown before the lock: with another client holding the
/// lock it is exit 1, not 4. The control, an id a record names, goes on
/// to the lock and is refused there with exit 4. Mutations: the records
/// not read for an unknown id (every one admitted) -- the first run is
/// exit 4; an unknown id never admitted -- the control is exit 1.
#[test]
fn an_unknown_id_no_record_names_is_refused_before_the_lock() {
    let xdg = private_dir();
    let (paths, _connections) = profile_with_a_listening_socket(xdg.path());
    let recorded = a_record_no_overlay_holds(&paths);
    let _lock =
        interweave_profile_config::HumanClientLock::acquire(&paths, std::time::Duration::ZERO)
            .expect("the lock");
    let nobody = endpoint_id("nobody");
    for (id, code) in [(&nobody, 1), (&recorded, 4)] {
        let out = human(
            &[
                "--profile",
                "p",
                "identities",
                "remove",
                id.as_str(),
                "--confirm",
                "remove",
            ],
            xdg.path(),
        );
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(code), "{}: {stderr}", id.as_str());
        if code == 1 {
            assert!(stderr.contains(id.as_str()), "{stderr}");
            assert!(!stderr.contains("another client"), "{stderr}");
        }
    }
}

/// On a profile with no message store at all, an unknown id is refused as
/// unknown (exit 1), before the lock and any socket, and the read of the
/// records before the lock creates nothing: no store reads as no record,
/// never as a store that cannot be read (exit 5). Mutations: the store's
/// read failing on an absent store (`at_rest::pending_adds_read_only`'s
/// `present` guard returning an error) -- exit 5; `removable` admitting
/// every unknown id -- the run goes on past the refusal.
#[test]
fn on_a_profile_with_no_store_an_unknown_id_is_refused_as_unknown() {
    use std::sync::atomic::Ordering::SeqCst;
    let xdg = private_dir();
    let (paths, connections) = profile_with_a_listening_socket(xdg.path());
    assert!(!paths.human_dir().exists(), "the premise: no store");
    let nobody = endpoint_id("nobody");
    let out = human(
        &[
            "--profile",
            "p",
            "identities",
            "remove",
            nobody.as_str(),
            "--confirm",
            "remove",
        ],
        xdg.path(),
    );
    let stderr = String::from_utf8_lossy(&out.stderr);
    std::thread::sleep(std::time::Duration::from_millis(200));
    assert_eq!(out.status.code(), Some(1), "{stderr}");
    assert!(stderr.contains(nobody.as_str()), "{stderr}");
    assert!(!stderr.contains("could not be read"), "{stderr}");
    assert!(
        out.stdout.is_empty(),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    assert_eq!(connections.load(SeqCst), 0, "no socket opened");
    assert!(!paths.human_dir().exists(), "the read created nothing");
}

/// `identities remove <id> --confirm remove` of an id only a pending-add
/// record names, with no daemon answering the settle's list: the settle
/// keeps the record, and the run ends `recorded` (exit 1) with the key
/// where it was. Mutation: `removable` refusing every unknown id -- the
/// run is refused as unknown, with no `recorded` line.
#[test]
fn a_confirmed_remove_of_an_id_only_a_record_names_whose_settle_keeps_it_is_recorded() {
    let xdg = private_dir();
    let (paths, _connections) = profile_with_a_listening_socket(xdg.path());
    let id = a_record_no_overlay_holds(&paths);
    let out = human(
        &[
            "--profile",
            "p",
            "--json",
            "identities",
            "remove",
            id.as_str(),
            "--confirm",
            "remove",
        ],
        xdg.path(),
    );
    let stderr = String::from_utf8_lossy(&out.stderr);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(1), "{stderr}");
    assert!(
        stdout.contains(r#""ending":"recorded""#),
        "{stdout} {stderr}"
    );
    assert_eq!(
        records(&paths),
        std::slice::from_ref(&id),
        "the record kept"
    );
    assert!(
        interweave_human_store::identity_key::key_path(&paths, &id).exists(),
        "the key kept"
    );
}

/// A data verb run as an id a pending-add record names is refused with
/// exit 1 before it connects to the data socket (ADR-0061 decision 7); the
/// same run as the same id with no record connects (the control).
/// Mutation: `refuse_pending_add` not called.
#[test]
fn a_run_naming_an_id_a_pending_add_record_names_is_refused_before_any_socket() {
    use interweave_human_store::key_custody::FilesystemCustody;
    use interweave_human_store::{HumanStore, StoreOptions};
    use std::sync::atomic::Ordering::SeqCst;

    for (record, refused) in [(true, true), (false, false)] {
        let xdg = tempfile::tempdir().expect("tempdir");
        std::fs::set_permissions(
            xdg.path(),
            std::os::unix::fs::PermissionsExt::from_mode(0o700),
        )
        .expect("private");
        let (paths, connections) = profile_with_a_listening_socket(xdg.path());
        if record {
            let mut store = HumanStore::open_profile(
                &paths,
                &FilesystemCustody,
                &endpoint_id("human"),
                StoreOptions::default(),
            )
            .expect("the store opens");
            store
                .add_pending_add(&endpoint_id("spare"))
                .expect("the record");
        }
        let out = human(
            &[
                "--profile",
                "p",
                "send",
                &format!(
                    "12D3KooWDpJ7As7BWAwRMfu1VU2WCqNjvq387JEYKDBj4kx6nXTN/{}",
                    endpoint_id("human").as_str()
                ),
                "hello",
                "--endpoint",
                "spare",
            ],
            xdg.path(),
        );
        let stderr = String::from_utf8_lossy(&out.stderr);
        // The listener counts on its own thread: the run has ended, so what
        // it accepted is settled once it has had a moment to see the close.
        std::thread::sleep(std::time::Duration::from_millis(200));
        assert_eq!(connections.load(SeqCst) == 0, refused, "{record}: {stderr}");
        assert_eq!(
            stderr.contains(&format!("is still being added, so this client cannot act as that identity; another identities create, or the desktop client's start, completes or undoes that add, as does identities remove {} --confirm remove, which then removes it if it was made", endpoint_id("spare").as_str())),
            refused,
            "{record}: {stderr}"
        );
        if refused {
            assert_eq!(out.status.code(), Some(1), "{stderr}");
            assert!(stderr.contains(endpoint_id("spare").as_str()), "{stderr}");
        }
    }
}

/// `n` stored joins of the first identity, `c0` first.
fn stored_joins(paths: &interweave_profile_config::ProfilePaths, n: usize) {
    use interweave_human_store::key_custody::FilesystemCustody;
    use interweave_human_store::{HumanStore, StoreOptions};
    let mut store = HumanStore::open_profile(
        paths,
        &FilesystemCustody,
        &endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("the store opens");
    for i in 0..n {
        let channel =
            interweave_transport_api::ChannelId::parse(format!("c{i}")).expect("a channel");
        store.add_channel_join(&channel, 1).expect("a row");
    }
}

/// Section 4's table as the binary exits: a stored join's
/// `already-joined` is exit 0 with no daemon answering; the 65th is
/// `limit`, exit 1, before any socket is connected to. Mutation: the
/// limit not read from the Join page -- the run connects and exits 3.
#[test]
fn a_held_channel_and_the_65th_are_answered_with_no_daemon() {
    use std::sync::atomic::Ordering::SeqCst;
    let xdg = private_dir();
    let (paths, connections) = profile_with_a_listening_socket(xdg.path());
    stored_joins(&paths, 64);
    let out = human(
        &[
            "--profile",
            "p",
            "channels",
            "join",
            "#late",
            "--wait",
            "1000",
            "--endpoint",
            "human",
        ],
        xdg.path(),
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(stdout.starts_with("limit #late as "), "{stdout}");
    std::thread::sleep(std::time::Duration::from_millis(200));
    assert_eq!(connections.load(SeqCst), 0, "no socket for the 65th");
    let out = human(
        &[
            "--profile",
            "p",
            "channels",
            "join",
            "c5",
            "--wait",
            "1000",
            "--endpoint",
            "human",
        ],
        xdg.path(),
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert!(
        stdout.starts_with(&format!(
            "already-joined #c5 as {}",
            endpoint_id("human").as_str()
        )),
        "{stdout}"
    );
}

/// `channels leave` opens no session (design §7.3): without `--confirm
/// leave` it prints `would-leave` and exits 1, with it the stored join is
/// deleted, `left`, exit 0 -- neither connecting to the daemon's socket.
/// Mutation: the Leave carried out by a full step -- the run connects.
#[test]
fn a_leave_lists_then_leaves_with_no_socket() {
    use std::sync::atomic::Ordering::SeqCst;
    let xdg = private_dir();
    let (paths, connections) = profile_with_a_listening_socket(xdg.path());
    stored_joins(&paths, 1);
    let out = human(
        &[
            "--profile",
            "p",
            "channels",
            "leave",
            "c0",
            "--endpoint",
            "human",
        ],
        xdg.path(),
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(stdout.starts_with("would-leave #c0 as "), "{stdout}");
    let out = human(
        &[
            "--profile",
            "p",
            "channels",
            "leave",
            "#c0",
            "--confirm",
            "leave",
            "--endpoint",
            "human",
        ],
        xdg.path(),
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert!(stdout.starts_with("left #c0 as "), "{stdout}");
    assert!(
        stdout.ends_with("cancelled 0 posts waiting to be sent\n"),
        "{stdout}"
    );
    std::thread::sleep(std::time::Duration::from_millis(200));
    assert_eq!(connections.load(SeqCst), 0, "no socket");
}

/// The stored joins of the first identity, read as a client reads them.
fn first_joins(paths: &interweave_profile_config::ProfilePaths) -> usize {
    use interweave_human_store::key_custody::FilesystemCustody;
    use interweave_human_store::{HumanStore, StoreOptions};
    HumanStore::open_profile(
        paths,
        &FilesystemCustody,
        &endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("the store opens")
    .channel_joins()
    .expect("the rows")
    .len()
}

/// STATE.md (A 2026-12-05): with two identities held, `channels`,
/// `channels join` and `channels leave` naming none are refused: exit 2,
/// a line saying `--endpoint` is needed and naming no identity, before
/// any socket, the stored join untouched. Mutation: the check not asked
/// in `run` -- `channels` runs and exits 0.
#[test]
fn a_channel_verb_naming_no_identity_with_two_held_is_refused() {
    use std::sync::atomic::Ordering::SeqCst;
    let xdg = private_dir();
    let (paths, connections) = profile_with_a_listening_socket(xdg.path());
    stored_joins(&paths, 1);
    for args in [
        &["--profile", "p", "channels"][..],
        &["--profile", "p", "channels", "join", "news"],
        &[
            "--profile",
            "p",
            "channels",
            "leave",
            "c0",
            "--confirm",
            "leave",
        ],
    ] {
        let out = human(args, xdg.path());
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(2), "{args:?}: {stderr}");
        assert!(
            stderr.contains("--endpoint <endpoint> is required"),
            "{stderr}"
        );
        for id in ["human", "spare"] {
            assert!(!stderr.contains(endpoint_id(id).as_str()), "{stderr}");
        }
        assert!(out.stdout.is_empty(), "{args:?}");
    }
    std::thread::sleep(std::time::Duration::from_millis(200));
    assert_eq!(connections.load(SeqCst), 0, "no socket");
    assert_eq!(first_joins(&paths), 1, "the stored join untouched");
}

/// STATE.md (A 2026-12-05), past the channel verbs: with two identities
/// held, a verb that acts as one identity naming none -- its messages,
/// trust, own card, proposals, contacts -- is refused as the channel verbs
/// are: exit 2, the line saying `--endpoint` is required and naming no
/// identity, before any socket and before the store is made. The verbs
/// about the profile as a whole are not: `identities list` and `store
/// health` run on. Mutation: `names_its_identity` asking the channel
/// verbs alone -- `status` connects and exits 0.
#[test]
fn a_verb_acting_as_one_identity_naming_none_with_two_held_is_refused() {
    use std::sync::atomic::Ordering::SeqCst;
    let xdg = private_dir();
    let (paths, connections) = profile_with_a_listening_socket(xdg.path());
    let c = format!(
        "12D3KooWDpJ7As7BWAwRMfu1VU2WCqNjvq387JEYKDBj4kx6nXTN/{}",
        endpoint_id("human").as_str()
    );
    for words in [
        &["status"][..],
        &["conversations"],
        &["send", &c, "hello"],
        &["listen"],
        &["trust", "list"],
        &["card", "show"],
        &["proposals"],
        &["contacts"],
    ] {
        let mut args = vec!["--profile", "p", "--wait", "200"];
        args.extend_from_slice(words);
        let out = human(&args, xdg.path());
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(2), "{words:?}: {stderr}");
        assert!(
            stderr.contains("--endpoint <endpoint> is required"),
            "{stderr}"
        );
        for id in ["human", "spare"] {
            assert!(!stderr.contains(endpoint_id(id).as_str()), "{stderr}");
        }
        assert!(out.stdout.is_empty(), "{words:?}");
    }
    std::thread::sleep(std::time::Duration::from_millis(200));
    assert_eq!(connections.load(SeqCst), 0, "no socket");
    assert!(
        !paths
            .human_dir()
            .join(interweave_human_store::STORE_FILE)
            .exists(),
        "no store made"
    );
    for words in [&["identities", "list"][..], &["store", "health"]] {
        let mut args = vec!["--profile", "p", "--wait", "200"];
        args.extend_from_slice(words);
        let out = human(&args, xdg.path());
        assert_ne!(out.status.code(), Some(2), "{words:?}: {out:?}");
    }
}

/// Overwrites the profile's endpoint overlay with text that does not read.
fn break_overlay(paths: &interweave_profile_config::ProfilePaths) {
    let overlay = interweave_profile_config::endpoint_overlay::EndpointOverlay::path_for(paths);
    std::fs::write(overlay, "{ not json").expect("the overlay");
}

/// With the endpoint overlay there and not reading, a verb that acts as
/// one identity naming none is refused as a state of the profile, never a
/// usage error: exit 1 with `startup::held`'s sentence, before any socket
/// and before the store is made. Mutation (as run): `names_its_identity`
/// reading the overlay's refusal as one identity held
/// (`startup::held(profile).map_or(1, |held| held.len()) < 2`) -- `status`
/// exits 0 ("the identity's key is not usable: missing") where exit 1 and
/// the overlay's sentence were asserted.
#[test]
fn an_unreadable_overlay_refuses_an_acting_verb_naming_none() {
    use std::sync::atomic::Ordering::SeqCst;
    let xdg = private_dir();
    let (paths, connections) = profile_with_a_listening_socket(xdg.path());
    break_overlay(&paths);
    for words in [&["status"][..], &["conversations"], &["trust", "list"]] {
        let mut args = vec!["--profile", "p", "--wait", "200"];
        args.extend_from_slice(words);
        let out = human(&args, xdg.path());
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(1), "{words:?}: {stderr}");
        assert!(
            stderr.contains("endpoint overlay could not be read"),
            "{words:?}: {stderr}"
        );
        assert!(out.stdout.is_empty(), "{words:?}");
    }
    std::thread::sleep(std::time::Duration::from_millis(200));
    assert_eq!(connections.load(SeqCst), 0, "no socket");
    assert!(
        !paths
            .human_dir()
            .join(interweave_human_store::STORE_FILE)
            .exists(),
        "no store made"
    );
}

/// The way out of an unreadable overlay: `--endpoint` with the first
/// identity's id resolves from config.yaml alone and gets past the
/// identity refusal; the same identity by its alias is refused naming the
/// overlay, since an alias is resolved within it.
#[test]
fn an_unreadable_overlay_is_got_past_by_the_first_identitys_id_not_its_alias() {
    let xdg = private_dir();
    let (paths, _connections) = profile_with_a_listening_socket(xdg.path());
    break_overlay(&paths);
    let id = endpoint_id("human");
    let by_id = human(
        &[
            "--profile",
            "p",
            "--wait",
            "200",
            "--endpoint",
            id.as_str(),
            "status",
        ],
        xdg.path(),
    );
    let stderr = String::from_utf8_lossy(&by_id.stderr);
    assert_eq!(by_id.status.code(), Some(0), "{stderr}");
    assert!(stderr.contains("key is not usable"), "{stderr}");
    assert!(
        !stderr.contains("endpoint overlay could not be read"),
        "{stderr}"
    );
    let by_alias = human(
        &[
            "--profile",
            "p",
            "--wait",
            "200",
            "--endpoint",
            "human",
            "status",
        ],
        xdg.path(),
    );
    let stderr = String::from_utf8_lossy(&by_alias.stderr);
    assert_eq!(by_alias.status.code(), Some(1), "{stderr}");
    assert!(
        stderr.contains("is an alias, and the profile's endpoint overlay could not be read"),
        "{stderr}"
    );
}

/// A bad channel ID is a usage error, exit 2, naming the rule and the
/// place and never the id typed; nothing is opened.
#[test]
fn a_bad_id_is_a_usage_error_that_names_the_place_and_never_the_id() {
    let xdg = tempfile::tempdir().expect("tempdir");
    let out = human(
        &["--profile", "p", "channels", "join", "secret room"],
        xdg.path(),
    );
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(2), "{stderr}");
    assert!(stderr.contains("character 7 is a space"), "{stderr}");
    assert!(!stderr.contains("secret"), "{stderr}");
    assert!(out.stdout.is_empty());
}
