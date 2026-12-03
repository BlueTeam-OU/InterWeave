// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The shipped binary's start-up, run as a process: each refusal exits
//! with its sysexits(3) code and a message. Run with no display, as here,
//! the refusal screen cannot be shown and the stderr line is the whole
//! answer; the screen itself is the desktop end-to-end suite's
//! (`human_app/refusal.rs`). A build with no windowing backend gets as far
//! as the window and says so, with the store created and nothing left
//! held.

#![cfg(unix)]
#![allow(clippy::expect_used, clippy::panic)]

mod common;

use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::Duration;

use interweave_human_desktop::run::{
    EX_CONFIG, EX_DATAERR, EX_IOERR, EX_NOPERM, EX_TEMPFAIL, EX_UNAVAILABLE, EX_USAGE,
};
use interweave_profile_config::{HumanClientLock, ProfilePaths, XdgRoots};
use interweave_profile_identity::ProfileIdentity;
use interweave_test_support::endpoint_keys::endpoint_id;

const PROFILE: &str = "desk";

/// A private XDG tree, as the binary sees it.
struct Home {
    dir: tempfile::TempDir,
}

impl Home {
    fn new() -> Self {
        let dir = common::private_tempdir();
        for sub in ["config", "data", "state", "cache", "run"] {
            std::fs::DirBuilder::new()
                .mode(0o700)
                .create(dir.path().join(sub))
                .expect("xdg dir");
        }
        Self { dir }
    }

    fn root(&self, sub: &str) -> PathBuf {
        self.dir.path().join(sub)
    }

    fn roots(&self) -> XdgRoots {
        XdgRoots {
            config_home: self.root("config"),
            data_home: self.root("data"),
            state_home: self.root("state"),
            cache_home: self.root("cache"),
            runtime_dir: Some(self.root("run")),
        }
    }

    fn paths(&self) -> ProfilePaths {
        ProfilePaths::resolve(PROFILE, &self.roots()).expect("paths")
    }

    /// A valid profile document; `kinds` is the human endpoint's allowed
    /// client kinds.
    fn write_config(&self, kinds: &str) {
        self.write_entries(
            "human",
            &format!(
                "    - {{ key: {human}.key, alias: human, enabled: true, advertise: true, allowed_client_kinds: [{kinds}], inbound: inherit_profile_trust, outbound: inherit_profile_trust }}\n",
                human = endpoint_id("human").as_str(),
            ),
        );
    }

    /// A valid profile document whose endpoint entries are `entries`, one
    /// YAML list item a line, and whose default is `default`.
    fn write_entries(&self, default: &str, entries: &str) {
        let peer = ProfileIdentity::generate()
            .transport_identity()
            .expect("peer");
        let text = format!(
            "schema_version: 2
runtime: {{ deployment: daemon-ipc }}
profile: {{ name: {PROFILE} }}
transport:
  backend: libp2p
  listen: {{ addresses: [\"/ip4/127.0.0.1/tcp/0\"] }}
identity: {{ algorithm: ed25519 }}
trust: {{ policy: static-allowlist, allowed_peers: [\"{peer}\"] }}
endpoints:
  registration_policy: configured-only
  default_direct_endpoint: {default}
  directory: {{ enabled: true }}
  entries:
{entries}ipc: {{ enabled: true, socket_layout: split-data-admin }}
channels: {{ desired: [] }}
",
            peer = peer.as_str()
        );
        let file = self.paths().config_file();
        // Modes set, not left to the umask: the configuration's directory
        // and `config.yaml` are refused when others can change them
        // (ADR-0028 A 2026-10-08), so under umask 002 the run would stop
        // at the configuration rather than at what the test asks.
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(file.parent().expect("parent"))
            .expect("config dir");
        std::fs::write(&file, text).expect("config");
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644))
            .expect("config mode");
    }

    fn run(&self, args: &[&str]) -> Output {
        self.run_with_state(&self.root("state"), args)
    }

    /// [`Home::run`] with the state root at `state`.
    fn run_with_state(&self, state: &Path, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_human-desktop"))
            .args(args)
            .env_clear()
            .env("HOME", self.dir.path())
            .env("XDG_CONFIG_HOME", self.root("config"))
            .env("XDG_DATA_HOME", self.root("data"))
            .env("XDG_STATE_HOME", state)
            .env("XDG_CACHE_HOME", self.root("cache"))
            .env("XDG_RUNTIME_DIR", self.root("run"))
            .output()
            .expect("the binary runs")
    }

    fn store(&self) -> PathBuf {
        self.paths()
            .human_dir()
            .join(interweave_human_store::STORE_FILE)
    }
}

fn code_and_message(out: &Output) -> (i32, String) {
    (
        out.status.code().expect("an exit code"),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn the_command_line_needs_a_profile() {
    let home = Home::new();
    let (code, message) = code_and_message(&home.run(&[]));
    assert_eq!(code, i32::from(EX_USAGE), "{message}");
    assert!(message.contains("--profile"), "{message}");
}

#[test]
fn a_profile_with_no_configuration_is_refused() {
    let home = Home::new();
    let (code, message) = code_and_message(&home.run(&["--profile", PROFILE]));
    assert_eq!(code, i32::from(EX_CONFIG), "{message}");
    assert!(!home.store().exists(), "no store is created");
}

#[test]
fn a_profile_with_no_endpoint_for_this_client_is_refused() {
    let home = Home::new();
    home.write_config("claude-channel");
    let (code, message) = code_and_message(&home.run(&["--profile", PROFILE]));
    assert_eq!(code, i32::from(EX_CONFIG), "{message}");
    assert!(message.contains("human-client"), "{message}");
    assert!(!home.store().exists(), "no store is created");
}

/// Every entry open to this client is offered, in the file's order, a
/// disabled one too: whether it is enabled is the daemon's effective
/// state, which an administrator's kept change makes differ from the file
/// (ADR-0028 A 2026-10-11), and the facade's open asks it.
#[test]
fn every_endpoint_open_to_this_client_is_offered_whatever_the_file_says_of_enabled() {
    let home = Home::new();
    let entry = |id: &str, enabled: bool, kinds: &str| {
        format!(
            "    - {{ key: {key}.key, alias: {id}, enabled: {enabled}, advertise: true, allowed_client_kinds: [{kinds}], inbound: inherit_profile_trust, outbound: inherit_profile_trust }}\n",
            key = endpoint_id(id).as_str(),
        )
    };
    home.write_entries(
        "human-a",
        &[
            entry("human-z", false, "human-client"),
            entry("agent", true, "claude-channel"),
            entry("human-a", true, "human-client"),
        ]
        .concat(),
    );
    let launch = interweave_human_desktop::startup::Launch {
        profile: PROFILE.to_owned(),
        store_max_pages: None,
    };
    let profile =
        interweave_human_desktop::startup::resolve(&launch, &home.roots()).expect("resolves");
    let in_file = [endpoint_id("human-z"), endpoint_id("human-a")];
    // The file's order is not the sorted one, by alias or by id, so a sort
    // would show.
    let mut sorted = in_file.clone();
    sorted.sort();
    assert_ne!(
        sorted, in_file,
        "the names must not sort as the file lists them"
    );
    assert_eq!(profile.endpoints, in_file);
}

/// Plant `text` as the profile's endpoint overlay, under a private state
/// directory, at `mode`.
fn plant_overlay(home: &Home, text: &str, mode: u32) -> PathBuf {
    use interweave_profile_config::endpoint_overlay::EndpointOverlay;
    let file = EndpointOverlay::path_for(&home.paths());
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(file.parent().expect("a state dir"))
        .expect("state dir");
    std::fs::write(&file, text).expect("overlay");
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(mode)).expect("mode");
    file
}

/// A present endpoint overlay that cannot be read refuses the start
/// before the store, `EX_CONFIG` with the overlay named; one others can
/// read, `EX_NOPERM`. Neither is read as "no added identity": no store
/// is created, nothing of the file is changed (identities §6.1).
/// Mutation: `resolve` reading a failed overlay as none -- the run gets
/// as far as the window.
#[test]
fn an_endpoint_overlay_that_cannot_be_read_refuses_the_start() {
    let home = Home::new();
    home.write_config("human-client");
    let file = plant_overlay(&home, "{ not json", 0o600);
    let (code, message) = code_and_message(&home.run(&["--profile", PROFILE]));
    assert_eq!(code, i32::from(EX_CONFIG), "{message}");
    assert!(message.contains(&file.display().to_string()), "{message}");
    assert!(!home.store().exists(), "no store is created");
    assert_eq!(std::fs::read(&file).expect("kept"), b"{ not json");

    let home = Home::new();
    home.write_config("human-client");
    plant_overlay(&home, "{}", 0o644);
    let (code, message) = code_and_message(&home.run(&["--profile", PROFILE]));
    assert_eq!(code, i32::from(EX_NOPERM), "{message}");
    assert!(!home.store().exists(), "no store is created");
}

#[test]
fn a_good_profile_gets_as_far_as_the_window_with_its_store_made_private() {
    let home = Home::new();
    home.write_config("human-client");
    let (code, message) = code_and_message(&home.run(&["--profile", PROFILE]));
    assert_eq!(code, i32::from(EX_UNAVAILABLE), "{message}");
    assert!(message.contains("window"), "{message}");
    let store = home.store();
    assert!(
        store.exists(),
        "the store was opened at {}",
        store.display()
    );
    let mode = |p: &Path| std::fs::metadata(p).expect("meta").permissions().mode() & 0o777;
    assert_eq!(mode(&store), 0o600);
    assert_eq!(mode(&home.paths().human_dir()), 0o700);
    // Nothing is left held: a second run gets just as far.
    let (again, message) = code_and_message(&home.run(&["--profile", PROFILE]));
    assert_eq!(again, i32::from(EX_UNAVAILABLE), "{message}");
}

#[test]
fn a_store_this_version_cannot_read_is_left_alone_and_needs_recovery() {
    let home = Home::new();
    home.write_config("human-client");
    let dir = home.paths().human_dir();
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&dir)
        .expect("human dir");
    let store = home.store();
    std::fs::write(&store, b"this is not a database").expect("garbage");
    std::fs::set_permissions(&store, std::fs::Permissions::from_mode(0o600)).expect("mode");
    let (code, message) = code_and_message(&home.run(&["--profile", PROFILE]));
    assert_eq!(code, i32::from(EX_DATAERR), "{message}");
    assert!(message.contains("recovery"), "{message}");
    assert_eq!(
        std::fs::read(&store).expect("still there"),
        b"this is not a database",
        "never renamed, moved, rewritten or deleted"
    );
}

#[test]
fn a_second_window_on_the_same_profile_is_refused() {
    let home = Home::new();
    home.write_config("human-client");
    let _held = HumanClientLock::acquire(&home.paths(), Duration::ZERO).expect("the first window");
    let (code, message) = code_and_message(&home.run(&["--profile", PROFILE]));
    assert_eq!(code, i32::from(EX_TEMPFAIL), "{message}");
    assert!(message.contains("already open"), "{message}");
    assert!(
        !message.contains("human-desktop.lock"),
        "what, not why: no lock path: {message}"
    );
    assert!(
        !home.store().exists(),
        "the store is not opened without the lock"
    );
}

/// A state directory open to other users is refused before the store: the
/// lock and the store would live under it.
#[test]
fn a_state_directory_open_to_others_is_refused_as_not_private() {
    let home = Home::new();
    home.write_config("human-client");
    let state = home.paths().state_dir().to_path_buf();
    std::fs::create_dir_all(&state).expect("state dir");
    std::fs::set_permissions(&state, std::fs::Permissions::from_mode(0o755)).expect("widen");
    let (code, message) = code_and_message(&home.run(&["--profile", PROFILE]));
    assert_eq!(code, i32::from(EX_NOPERM), "{message}");
    assert!(!home.store().exists(), "no store is created under it");
    assert!(
        !home.paths().human_dir().exists(),
        "a refused start leaves the tree as it found it"
    );
}

/// A private state root under a directory others can write is refused
/// as not private, and the person is told WHICH directory and why
/// (ADR-0028 A 2026-10-08): that ancestor is what they must fix, and the
/// private directory beneath it looks sound. And nothing is created
/// under it: before #228 the lock made the profile's state tree there
/// first and refused after.
#[test]
fn a_state_root_under_a_directory_others_can_write_is_refused_naming_that_directory() {
    let home = Home::new();
    home.write_config("human-client");
    let wide = home.root("wide");
    std::fs::create_dir(&wide).expect("mkdir");
    std::fs::set_permissions(&wide, std::fs::Permissions::from_mode(0o777))
        .expect("writable by others on purpose");
    let state = wide.join("state");
    std::fs::DirBuilder::new()
        .mode(0o700)
        .create(&state)
        .expect("a private state root");

    let (code, message) = code_and_message(&home.run_with_state(&state, &["--profile", PROFILE]));
    assert_eq!(code, i32::from(EX_NOPERM), "{message}");
    assert!(
        message.contains(&wide.display().to_string()) && message.contains("0777"),
        "the ancestor and its mode are named: {message}"
    );
    let made: Vec<_> = std::fs::read_dir(&state).expect("state").collect();
    assert!(
        made.is_empty(),
        "nothing is created under the refused ancestor: {made:?}"
    );
}

/// A lock that cannot be made for an I/O reason -- here a private state
/// directory this user cannot write, so the human directory cannot be
/// made in it -- is "could not be opened now", not "not private".
#[test]
fn a_lock_that_cannot_be_made_is_an_io_failure_not_a_privacy_one() {
    let home = Home::new();
    home.write_config("human-client");
    let state = home.paths().state_dir().to_path_buf();
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&state)
        .expect("state dir");
    std::fs::set_permissions(&state, std::fs::Permissions::from_mode(0o500)).expect("unwritable");
    let (code, message) = code_and_message(&home.run(&["--profile", PROFILE]));
    std::fs::set_permissions(&state, std::fs::Permissions::from_mode(0o700)).expect("restore");
    assert_eq!(code, i32::from(EX_IOERR), "{message}");
}

/// The window reads the profile document alone, nothing under
/// `endpoint-keys/` (ENDPOINTS.md, an alias is resolved by the client, A
/// 2026-11-21): a key file whose header derives another id, which the
/// daemon's load refuses, does not stop it. The control: `load`, which
/// reads the headers, refuses the same profile. Mutation: `resolve`
/// back on `ProfileConfig::load`.
#[test]
fn a_key_file_only_the_daemon_reads_does_not_stop_the_window() {
    use interweave_profile_config::{ProfileConfig, endpoint_key};
    let home = Home::new();
    home.write_config("human-client");
    let paths = home.paths();
    let minted = endpoint_key::mint_filesystem(&paths).expect("minted");
    std::fs::rename(
        endpoint_key::key_path(&paths, &minted),
        endpoint_key::key_path(&paths, &endpoint_id("human")),
    )
    .expect("the minted key under the entry's name");
    let control = ProfileConfig::load(&paths).expect_err("the daemon's load refuses it");
    assert!(
        format!("{control:?}").contains("EndpointKeyMismatch"),
        "the control: {control:?}"
    );
    let launch = interweave_human_desktop::startup::Launch {
        profile: PROFILE.to_owned(),
        store_max_pages: None,
    };
    let profile =
        interweave_human_desktop::startup::resolve(&launch, &home.roots()).expect("resolves");
    assert_eq!(profile.endpoints, [endpoint_id("human")]);
}

/// The profile with its `ipc` block's line replaced by `ipc`, resolved.
fn resolved_with_ipc(ipc: &str) -> interweave_human_desktop::startup::Profile {
    let home = Home::new();
    home.write_config("human-client");
    let file = home.paths().config_file();
    let text = std::fs::read_to_string(&file).expect("config");
    let line = "ipc: { enabled: true, socket_layout: split-data-admin }";
    assert!(text.contains(line), "the premise: the line is there");
    std::fs::write(&file, text.replace(line, ipc)).expect("config");
    let launch = interweave_human_desktop::startup::Launch {
        profile: PROFILE.to_owned(),
        store_max_pages: None,
    };
    interweave_human_desktop::startup::resolve(&launch, &home.roots()).expect("resolves")
}

/// The client's admin budget is the profile's `ipc.max_admin_clients`
/// less one, and the default limit's (4) when the profile names none.
/// Mutation: the budget read from no value (`budget_for(None)`, 3 for
/// both).
#[test]
fn the_admin_budget_follows_the_profiles_admin_client_limit() {
    let named = resolved_with_ipc(
        "ipc: { enabled: true, socket_layout: split-data-admin, max_admin_clients: 6 }",
    );
    assert_eq!(named.admin_budget, 5);
    let default = resolved_with_ipc("ipc: { enabled: true, socket_layout: split-data-admin }");
    assert_eq!(default.admin_budget, 3);
}

/// Every identity's admin side and the add factory's are clones of one
/// budget, of the profile's size. Mutation: `IpcSides::identity` handing
/// out a budget of its own (the two identities' are not one).
#[test]
fn every_identity_and_the_add_draw_on_one_budget() {
    let profile = resolved_with_ipc(
        "ipc: { enabled: true, socket_layout: split-data-admin, max_admin_clients: 6 }",
    );
    let sides = interweave_human_desktop::ipc::IpcSides::new(&profile);
    let (_, first) = sides.identity();
    let (_, second) = sides.identity();
    let add = sides.add_admin();
    assert!(first.shares_budget_with(&second));
    assert!(first.shares_budget_with(&add));
    assert_eq!(first.budget(), 5);
}

/// The roster `facade_over_sides` builds -- every identity's admin side
/// and the add factory's -- holds handles of the one budget it was given,
/// and no other budget is made beside it: every handle the roster holds
/// is one of it, and dropping the roster leaves this test's alone.
/// Mutation: the factory's admin from a budget of its own
/// (`IpcSides::new(profile).add_admin()` in `facade_over_sides`).
#[test]
fn the_built_roster_and_its_add_hold_the_one_budget() {
    use interweave_human_desktop::ipc::{IpcSides, facade_over_sides};
    use interweave_human_store::{HumanStore, StoreOptions};

    let profile = resolved_with_ipc(
        "ipc: { enabled: true, socket_layout: split-data-admin, max_admin_clients: 6 }",
    );
    let sides = IpcSides::new(&profile);
    let (_, witness) = sides.identity();
    assert_eq!(witness.holders(), 2, "the premise: the sides and this test");
    let store = HumanStore::open_in_memory(&profile.held[0].endpoint, StoreOptions::default())
        .expect("store");
    let roster = facade_over_sides(sides, &profile, store)().expect("the roster");
    // This test's handle, the sides the factory's identity maker keeps,
    // the factory's admin binding and the one identity's client.
    assert_eq!(witness.holders(), 4);
    drop(roster);
    assert_eq!(witness.holders(), 1, "the roster held every other handle");
}
