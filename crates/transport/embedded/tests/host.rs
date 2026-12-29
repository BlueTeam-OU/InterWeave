// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The embedded host on the host machine (plan §20 step 1): started under
//! an app data directory whose parent every walk to `/` refuses -- the
//! stand-in for Android's `system`-owned `/data/data` -- serving its
//! binding, keeping its state under its own root, holding the profile
//! against a second start, and refusing each cause by name. Each refusal
//! runs beside the start that succeeds.

#![allow(clippy::expect_used, clippy::panic)]
#![cfg(target_os = "linux")]

use std::collections::BTreeSet;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::time::Duration;

use interweave_local_client_api::{AdminBinding, AdminCapability, AdminPort, TrustChange};
use interweave_profile_config::endpoint_overlay::EndpointOverlay;
use interweave_profile_config::profile_format::{self, PROFILE_FORMAT};
use interweave_profile_config::sections::LogLevel;
use interweave_profile_config::trust_overlay::TrustOverlay;
use interweave_profile_config::{ProfilePaths, TrustBoundary, create_private_dir_within};
use interweave_profile_identity::ProfileIdentity;
use interweave_transport_embedded::{EmbeddedHost, EmbeddedLaunch, EmbeddedRefused, Ended};

const PROFILE: &str = "work";

/// `T/open/app`: `open` other-writable and not sticky, `app` ours and
/// `0700`.
struct App {
    _root: tempfile::TempDir,
    dir: PathBuf,
}

fn app() -> App {
    let root = tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()
        .expect("tempdir");
    let open = root.path().join("open");
    let dir = open.join("app");
    for (path, mode) in [(&open, 0o777), (&dir, 0o700)] {
        std::fs::create_dir(path).expect("mkdir");
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).expect("chmod");
    }
    App { _root: root, dir }
}

fn document(deployment: &str, ipc: bool) -> String {
    format!(
        "schema_version: 2
profile:
  name: {PROFILE}
runtime:
  deployment: {deployment}
  # By id: the field takes a derived id and has no default (ADR-0067).
  android:
    endpoint: 12D3KooWK26ch85cLfzj6U4MegkVaGjpTcecHrnDX1zeFV3DCycr
ipc:
  enabled: {ipc}
trust:
  policy: static-allowlist
  allowed_peers: []
endpoints:
  entries:
    - key: 12D3KooWK26ch85cLfzj6U4MegkVaGjpTcecHrnDX1zeFV3DCycr.key
      alias: human
      enabled: true
      advertise: false
transport:
  listen:
    addresses: [\"/ip4/0.0.0.0/tcp/0\"]
observability:
  log_level: warn
"
    )
}

/// [`document`] for an embedded-android profile with a second authored
/// entry, `agent`, enabled before `human`: a ROUTE, never an identity
/// (ADR-0061 decision 1), since it is neither the entry
/// `runtime.android.endpoint` names nor one the overlay added.
fn agent_document() -> String {
    document("embedded-android", false).replace(
        "endpoints:\n  entries:\n",
        "endpoints:\n  entries:\n    - key: 12D3KooWEFtocnyKkCXyW3kXvHejTQTV7NBZ8bAhy7jNJU4t2Zq5.key\n      alias: agent\n      enabled: true\n      advertise: false\n",
    )
}

/// Provision `config.yaml` under the host's configuration root, as the
/// app does before its first start.
fn provision(app: &Path, text: &str) -> ProfilePaths {
    let paths =
        ProfilePaths::resolve_embedded(PROFILE, TrustBoundary::new(app).expect("a boundary"))
            .expect("paths");
    create_private_dir_within(paths.config_dir(), paths.boundary()).expect("config dir");
    std::fs::write(paths.config_file(), text).expect("write");
    std::fs::set_permissions(paths.config_file(), std::fs::Permissions::from_mode(0o644))
        .expect("chmod");
    paths
}

fn launch(app: &Path) -> EmbeddedLaunch {
    EmbeddedLaunch {
        app_data_dir: app.to_path_buf(),
        profile: PROFILE.to_owned(),
        identity: ProfileIdentity::generate(),
    }
}

fn admin(host: &EmbeddedHost) -> impl AdminPort {
    let capabilities: BTreeSet<AdminCapability> = [
        AdminCapability::Status,
        AdminCapability::Trust,
        AdminCapability::Shutdown,
    ]
    .into_iter()
    .collect();
    host.runtime()
        .block_on(host.binding().admin(capabilities))
        .expect("an admin port")
}

/// The host starts under the refused ancestor, serves its binding as the
/// launched identity, creates its root owner-only, and keeps a trust
/// change in the overlay under that root; its paths carry the boundary
/// and the root.
#[test]
fn the_host_serves_under_its_root() {
    let app = app();
    provision(&app.dir, &document("embedded-android", false));
    let launched = launch(&app.dir);
    let peer = launched.identity.transport_identity().expect("peer");
    let host = EmbeddedHost::start(launched).expect("starts");
    let port = admin(&host);
    let status = host.runtime().block_on(port.status()).expect("status");
    assert_eq!(status.peer, peer);
    let listening = host.listening();
    assert_eq!(listening.len(), 1, "{listening:?}");
    // A wildcard listener, as an embedded profile must name: what it
    // reports first is one of the host's IPv4 addresses.
    assert!(listening[0].starts_with("/ip4/"), "{listening:?}");
    assert!(
        !listening[0].ends_with("/tcp/0"),
        "the bound port: {listening:?}"
    );

    let root = app.dir.join("interweave");
    assert_eq!(
        std::fs::metadata(&root)
            .expect("the root")
            .permissions()
            .mode()
            & 0o777,
        0o700
    );
    assert_eq!(host.paths().boundary().path(), app.dir);
    assert_eq!(
        host.log_level(),
        LogLevel::Warn,
        "the profile's, not the default"
    );
    assert_eq!(host.paths().boundary().runtime_root(), Some(root.as_path()));

    let other = ProfileIdentity::generate()
        .transport_identity()
        .expect("peer");
    assert_eq!(
        host.runtime().block_on(port.set_trust(other.clone(), true)),
        Ok(TrustChange::Set),
        "set and persisted"
    );
    let overlay = TrustOverlay::path_for(host.paths());
    assert!(overlay.starts_with(&root), "{}", overlay.display());
    let (_, effective) =
        TrustOverlay::load_within(&overlay, &BTreeSet::new(), host.paths().boundary())
            .expect("the overlay reads back");
    assert!(effective.contains(&other));
    drop(port);
    host.stop(Duration::from_secs(1)).expect("stops");
}

/// THE EMBEDDED RUNTIME BINDS THE ENDPOINT OVERLAY RULE (ADR-0028 A
/// 2026-10-11): Android has no admin surface, so nothing writes the file
/// and the load finds none -- a no-op, the configured endpoint enabled,
/// no file created -- while the store is supplied all the same, under the
/// host's root, so each row says it persists. The control that the file
/// is read where the binding says: one written there disabling the
/// endpoint is in force at the next start.
#[test]
fn the_endpoint_overlay_loads_absent_as_a_no_op_under_the_root() {
    let app = app();
    // A second endpoint, so the one the overlay disables is not the
    // endpoint the embedded profile must lease.
    let text = agent_document();
    assert!(text.contains("alias: agent"), "{text}");
    let paths = provision(&app.dir, &text);
    let rows = |host: &EmbeddedHost| {
        let port = host
            .runtime()
            .block_on(host.binding().admin([AdminCapability::Endpoints].into()))
            .expect("an admin port");
        host.runtime()
            .block_on(port.leases())
            .expect("the endpoints")
            .into_iter()
            .map(|r| (r.endpoint.as_str().to_owned(), r.enabled, r.persisted))
            .collect::<Vec<_>>()
    };

    let host = EmbeddedHost::start(launch(&app.dir)).expect("starts");
    let overlay = EndpointOverlay::path_for(host.paths());
    assert!(
        overlay.starts_with(app.dir.join("interweave")),
        "{}",
        overlay.display()
    );
    assert_eq!(
        rows(&host),
        vec![
            (
                interweave_test_support::endpoint_keys::endpoint_id("agent")
                    .as_str()
                    .to_owned(),
                true,
                true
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
    assert!(!overlay.exists(), "loaded absent, and not created");
    host.stop(Duration::from_secs(1)).expect("stops");

    std::fs::write(
        &overlay,
        r#"{"enabled":{"12D3KooWEFtocnyKkCXyW3kXvHejTQTV7NBZ8bAhy7jNJU4t2Zq5":false}}"#,
    )
    .expect("written");
    std::fs::set_permissions(&overlay, std::fs::Permissions::from_mode(0o600)).expect("chmod");
    let host = EmbeddedHost::start(launch(&app.dir)).expect("restarts");
    assert_eq!(
        rows(&host),
        vec![
            (
                interweave_test_support::endpoint_keys::endpoint_id("agent")
                    .as_str()
                    .to_owned(),
                false,
                true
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
    host.stop(Duration::from_secs(1)).expect("stops");

    // Readable by others: refused by its named cause, the overlay, never
    // skipped; 0600 again is the control above.
    std::fs::set_permissions(&overlay, std::fs::Permissions::from_mode(0o644)).expect("chmod");
    match EmbeddedHost::start(launch(&app.dir)) {
        Err(EmbeddedRefused::DirectoryRefused(detail)) => {
            assert!(detail.contains("endpoint overlay"), "{detail}");
        }
        other => panic!("refused as not private: {:?}", other.map(|_| ())),
    }
    // The named endpoint disabled beside an enabled AUTHORED route,
    // `agent`: a route is no identity (ADR-0061 decision 1), so the
    // composed set holds none to start as.
    std::fs::write(
        &overlay,
        r#"{"enabled":{"12D3KooWK26ch85cLfzj6U4MegkVaGjpTcecHrnDX1zeFV3DCycr":false}}"#,
    )
    .expect("written");
    std::fs::set_permissions(&overlay, std::fs::Permissions::from_mode(0o600)).expect("chmod");
    match EmbeddedHost::start(launch(&app.dir)) {
        Err(EmbeddedRefused::NoIdentity(
            interweave_profile_config::ConfigError::AndroidNoIdentity,
        )) => {}
        other => panic!("an authored route alone: {:?}", other.map(|_| ())),
    }
    // The same, with an entry the overlay ADDED enabled beside them,
    // starts: any enabled identity will do, the named one included or
    // not (decision 7) -- the control for the refusal above. The key is
    // TEST-ONLY, minted at filesystem custody under a tempdir.
    let added = interweave_profile_config::endpoint_key::mint_filesystem(&paths).expect("a key");
    std::fs::write(
        &overlay,
        format!(
            r#"{{"enabled":{{"12D3KooWK26ch85cLfzj6U4MegkVaGjpTcecHrnDX1zeFV3DCycr":false}},"added":[{{"key":"{key}","alias":"other","enabled":true,"advertise":false}}],"inbound":{{"{id}":[]}},"outbound":{{"{id}":[]}}}}"#,
            key = interweave_profile_config::endpoint_key::key_file_name(&added),
            id = added.as_str(),
        ),
    )
    .expect("written");
    std::fs::set_permissions(&overlay, std::fs::Permissions::from_mode(0o600)).expect("chmod");
    EmbeddedHost::start(launch(&app.dir))
        .expect("an added identity is enabled")
        .stop(Duration::from_secs(1))
        .expect("stops");
    // Both disabled: config.yaml validates alone, and the composed set
    // holds no enabled identity to start as -- the start's rule
    // (`ENDPOINTS.md`, A 2026-11-21).
    std::fs::write(
        &overlay,
        r#"{"enabled":{"12D3KooWK26ch85cLfzj6U4MegkVaGjpTcecHrnDX1zeFV3DCycr":false,"12D3KooWEFtocnyKkCXyW3kXvHejTQTV7NBZ8bAhy7jNJU4t2Zq5":false}}"#,
    )
    .expect("written");
    std::fs::set_permissions(&overlay, std::fs::Permissions::from_mode(0o600)).expect("chmod");
    match EmbeddedHost::start(launch(&app.dir)) {
        Err(EmbeddedRefused::NoIdentity(
            interweave_profile_config::ConfigError::AndroidNoIdentity,
        )) => {}
        other => panic!("refused AndroidNoIdentity: {:?}", other.map(|_| ())),
    }
}

/// An admin set that would leave no identity enabled is refused, as the
/// next start would refuse the composed profile (`ENDPOINTS.md`,
/// A 2026-11-21), and nothing is written; the same set re-enabling it is
/// the control that the port answers sets at all.
#[test]
fn an_endpoint_set_leaving_no_identity_enabled_is_refused() {
    let app = app();
    provision(&app.dir, &document("embedded-android", false));
    let host = EmbeddedHost::start(launch(&app.dir)).expect("starts");
    let overlay = EndpointOverlay::path_for(host.paths());
    let port = host
        .runtime()
        .block_on(host.binding().admin([AdminCapability::Endpoints].into()))
        .expect("an admin port");
    let human = interweave_test_support::endpoint_keys::endpoint_id("human");
    assert_eq!(
        host.runtime()
            .block_on(port.set_endpoint_enabled(human.clone(), false)),
        Err(interweave_transport_api::TransportError::InvalidArgument),
        "the only identity, disabled"
    );
    assert!(!overlay.exists(), "nothing written");
    assert!(
        host.runtime()
            .block_on(port.set_endpoint_enabled(human, true))
            .is_ok(),
        "the control: a set the next start accepts is answered"
    );
    drop(port);
    host.stop(Duration::from_secs(1)).expect("stops");
}

/// An admin set that would leave only an authored ROUTE enabled -- the
/// named identity disabled beside `agent`, which is neither it nor an
/// added entry -- is refused `InvalidArgument` with nothing written, by
/// the start's own predicate (ADR-0061 decision 1). The control: once an
/// identity is added, the same disable is answered and written.
#[test]
fn an_endpoint_set_leaving_only_an_authored_route_enabled_is_refused() {
    let app = app();
    let paths = provision(&app.dir, &agent_document());
    let host = EmbeddedHost::start(launch(&app.dir)).expect("starts");
    let overlay = EndpointOverlay::path_for(host.paths());
    let port = host
        .runtime()
        .block_on(host.binding().admin([AdminCapability::Endpoints].into()))
        .expect("an admin port");
    let human = interweave_test_support::endpoint_keys::endpoint_id("human");
    assert_eq!(
        host.runtime()
            .block_on(port.set_endpoint_enabled(human.clone(), false)),
        Err(interweave_transport_api::TransportError::InvalidArgument),
        "the named identity disabled beside an authored route"
    );
    assert!(!overlay.exists(), "nothing written");
    let added = interweave_profile_config::endpoint_key::mint_filesystem(&paths).expect("a key");
    let key = interweave_profile_config::endpoint_key::key_file_name(&added);
    assert!(
        matches!(
            host.runtime()
                .block_on(port.add_endpoint(key, "other".to_owned(), vec![])),
            Ok(interweave_local_client_api::EndpointAddChange::Added(_))
        ),
        "the add"
    );
    assert!(
        host.runtime()
            .block_on(port.set_endpoint_enabled(human, false))
            .is_ok(),
        "the control: the disable beside an added identity"
    );
    assert!(overlay.exists(), "the disable is written");
    drop(port);
    host.stop(Duration::from_secs(1)).expect("stops");
}

/// PLAN §30 EXIT GATE (b), WITH THE OTHER IDENTITY ADDED: the first
/// identity may be turned off once another is enabled, and the other is
/// one `admin.endpoints.add` made -- the Android case, where nothing is
/// authored beside `human`. Each claim is the assertion naming it:
/// "the only identity, disabled" -- refused `InvalidArgument` with no
/// overlay written (the control); "the add" -- `Added`; "the disable
/// beside an added identity" -- answered `Ok` and the overlay written;
/// "the restart" -- the composed-profile check passes with the authored
/// entry disabled and the added one enabled (`host` starts); "rows" --
/// `human` listed disabled, the added endpoint enabled; "leases" -- the
/// added endpoint is granted and `human` refused `EndpointDisabled`.
/// The key is TEST-ONLY, minted at filesystem custody under a tempdir.
#[test]
fn the_first_identity_is_turned_off_beside_an_added_one() {
    use interweave_local_client_api::{DataCapability, DataSessionBinding as _, SessionRequest};
    use interweave_transport_api::TransportError;
    let app = app();
    let paths = provision(&app.dir, &document("embedded-android", false));
    let bounded = Duration::from_secs(5);
    let human = interweave_test_support::endpoint_keys::endpoint_id("human");
    let lease = |host: &EmbeddedHost, endpoint: &interweave_transport_api::EndpointId| {
        let request = SessionRequest::new(
            "human-client",
            Some(endpoint.clone()),
            [DataCapability::Events],
        )
        .expect("in bounds");
        host.runtime()
            .block_on(async { tokio::time::timeout(bounded, host.binding().open(request)).await })
            .expect("a lease answers within the bound")
            .map(drop)
    };
    let admin_port = |host: &EmbeddedHost| {
        host.runtime()
            .block_on(host.binding().admin([AdminCapability::Endpoints].into()))
            .expect("an admin port")
    };

    let host = EmbeddedHost::start(launch(&app.dir)).expect("starts");
    let overlay = EndpointOverlay::path_for(host.paths());
    let port = admin_port(&host);
    assert_eq!(
        host.runtime()
            .block_on(port.set_endpoint_enabled(human.clone(), false)),
        Err(TransportError::InvalidArgument),
        "the only identity, disabled"
    );
    assert!(!overlay.exists(), "nothing written");

    let added = interweave_profile_config::endpoint_key::mint_filesystem(&paths).expect("a key");
    let key = interweave_profile_config::endpoint_key::key_file_name(&added);
    assert_eq!(
        host.runtime()
            .block_on(port.add_endpoint(key, "agent".to_owned(), vec![])),
        Ok(interweave_local_client_api::EndpointAddChange::Added(
            added.clone()
        )),
        "the add"
    );
    assert!(
        host.runtime()
            .block_on(port.set_endpoint_enabled(human.clone(), false))
            .is_ok(),
        "the disable beside an added identity"
    );
    assert!(overlay.exists(), "the disable is written");
    drop(port);
    host.stop(Duration::from_secs(1)).expect("stops");

    let host = EmbeddedHost::start(launch(&app.dir))
        .expect("the restart: the composed profile holds an enabled identity");
    let port = admin_port(&host);
    let mut rows = host
        .runtime()
        .block_on(port.leases())
        .expect("the endpoints")
        .into_iter()
        .map(|r| (r.endpoint, r.enabled))
        .collect::<Vec<_>>();
    rows.sort_by(|a, b| a.0.as_str().cmp(b.0.as_str()));
    let mut expected = vec![(human.clone(), false), (added.clone(), true)];
    expected.sort_by(|a, b| a.0.as_str().cmp(b.0.as_str()));
    assert_eq!(rows, expected, "rows");
    lease(&host, &added).expect("the added endpoint is granted");
    assert!(
        matches!(lease(&host, &human), Err(TransportError::EndpointDisabled)),
        "the disabled authored endpoint is refused"
    );
    drop(port);
    host.stop(Duration::from_secs(1)).expect("stops");
}

/// A FRESH INSTALL: nothing has written `config.yaml`, so the start is
/// refused naming the read, until the Service provisions the profile
/// (`profile-config`'s `provision_embedded`, the seam agreed with
/// rust-ui-dev). Form 1 beside no key file has no identity: its start is refused
/// `AndroidNoIdentity` by name, with nothing under the root written --
/// the profile-format marker not raised, `config.yaml` as it was. Once
/// onboarding has sealed the first identity (a key minted at filesystem
/// custody here) and `provision_identity` wrote form 2 -- the positive
/// control -- the same start serves.
#[test]
fn a_start_on_form_1_is_refused_no_identity() {
    use interweave_profile_config::ConfigError;
    use interweave_profile_config::provision::{provision_embedded, provision_identity};
    let app = app();
    assert!(
        matches!(
            EmbeddedHost::start(launch(&app.dir)),
            Err(EmbeddedRefused::ProfileInvalid(_))
        ),
        "nothing provisioned: refused"
    );
    let paths =
        ProfilePaths::resolve_embedded(PROFILE, TrustBoundary::new(&app.dir).expect("a boundary"))
            .expect("paths");
    provision_embedded(&paths).expect("form 1");
    let form_1 = std::fs::read(paths.config_file()).expect("form 1");
    assert_eq!(
        EmbeddedHost::start(launch(&app.dir)).map(|_| ()),
        Err(EmbeddedRefused::NoIdentity(ConfigError::AndroidNoIdentity)),
        "form 1: no identity"
    );
    assert_eq!(
        profile_format::read_within(&profile_format::path_for(&paths), paths.boundary())
            .expect("reads"),
        0,
        "a refused start raised no marker"
    );
    assert_eq!(std::fs::read(paths.config_file()).expect("kept"), form_1);

    let id = interweave_profile_config::endpoint_key::mint_filesystem(&paths).expect("a key");
    provision_identity(&paths, &id).expect("form 2");
    let launched = launch(&app.dir);
    let peer = launched.identity.transport_identity().expect("peer");
    let host = EmbeddedHost::start(launched).expect("starts on the provisioned profile");
    let status = host
        .runtime()
        .block_on(admin(&host).status())
        .expect("status");
    assert_eq!(status.peer, peer);
    host.stop(Duration::from_secs(1)).expect("stops");
}

/// M3, the start's half (ENDPOINTS.md): form 1 beside one sealed key
/// whose header reads and names its file starts, writes form 2 for that
/// id first, and a second start finds nothing left to finish.
#[test]
fn a_start_finishes_m3_beside_one_sealed_key() {
    use interweave_profile_config::endpoint_key::{key_path, mint_filesystem};
    use interweave_profile_config::provision::{embedded_identity_document, provision_embedded};
    let app = app();
    let paths =
        ProfilePaths::resolve_embedded(PROFILE, TrustBoundary::new(&app.dir).expect("a boundary"))
            .expect("paths");
    provision_embedded(&paths).expect("form 1");
    let id = mint_filesystem(&paths).expect("a key");
    let key = std::fs::read(key_path(&paths, &id)).expect("key");
    for _ in 0..2 {
        EmbeddedHost::start(launch(&app.dir))
            .expect("form 1 beside one sealed key starts")
            .stop(Duration::from_secs(1))
            .expect("stops");
        assert_eq!(
            std::fs::read_to_string(paths.config_file()).expect("config"),
            embedded_identity_document(PROFILE, &id),
            "form 2 for the key's id"
        );
        assert_eq!(
            std::fs::read(key_path(&paths, &id)).expect("key"),
            key,
            "the key is as it was"
        );
    }
}

/// A writer's temporary beside the one key (`<id>.key.<pid>.<n>.<hash>.tmp`)
/// and a pending key are no keys: the finish is not stopped by them.
#[test]
fn a_temporary_and_a_pending_key_beside_the_key_do_not_stop_m3() {
    use interweave_profile_config::endpoint_key::{key_path, mint_filesystem};
    use interweave_profile_config::provision::provision_embedded;
    let app = app();
    let paths =
        ProfilePaths::resolve_embedded(PROFILE, TrustBoundary::new(&app.dir).expect("a boundary"))
            .expect("paths");
    provision_embedded(&paths).expect("form 1");
    let id = mint_filesystem(&paths).expect("a key");
    let dir = key_path(&paths, &id).parent().expect("dir").to_path_buf();
    std::fs::write(dir.join(format!("{}.key.123.0.abc.tmp", id.as_str())), "t").expect("tmp");
    std::fs::write(dir.join(".pending-claude.key"), "p").expect("pending");
    EmbeddedHost::start(launch(&app.dir))
        .expect("starts")
        .stop(Duration::from_secs(1))
        .expect("stops");
}

/// Control: form 1 and no key file is still refused `AndroidNoIdentity`;
/// two key files refuse by name, and a key naming another id than its
/// file refuses by name -- each leaving the document form 1 and the
/// files as they were.
#[test]
fn a_start_on_form_1_refuses_what_it_cannot_finish() {
    use interweave_profile_config::ConfigError;
    use interweave_profile_config::endpoint_key::{key_path, mint_filesystem};
    use interweave_profile_config::provision::provision_embedded;
    let app = app();
    let paths =
        ProfilePaths::resolve_embedded(PROFILE, TrustBoundary::new(&app.dir).expect("a boundary"))
            .expect("paths");
    provision_embedded(&paths).expect("form 1");
    let form_1 = std::fs::read(paths.config_file()).expect("form 1");
    let unchanged = || {
        assert_eq!(std::fs::read(paths.config_file()).expect("config"), form_1);
    };
    assert_eq!(
        EmbeddedHost::start(launch(&app.dir)).map(|_| ()),
        Err(EmbeddedRefused::NoIdentity(ConfigError::AndroidNoIdentity)),
        "no key file"
    );
    unchanged();

    let a = mint_filesystem(&paths).expect("a key");
    let b = mint_filesystem(&paths).expect("another");
    assert!(matches!(
        EmbeddedHost::start(launch(&app.dir)).map(|_| ()),
        Err(EmbeddedRefused::EndpointKeys(ref d)) if d.contains("2 key files")
    ));
    unchanged();

    // One file left, named for `a` and holding `b`'s record.
    std::fs::remove_file(key_path(&paths, &a)).expect("rm");
    let b_record = std::fs::read(key_path(&paths, &b)).expect("b");
    std::fs::remove_file(key_path(&paths, &b)).expect("rm");
    std::fs::write(key_path(&paths, &a), &b_record).expect("swap");
    std::fs::set_permissions(key_path(&paths, &a), std::fs::Permissions::from_mode(0o600))
        .expect("chmod");
    assert!(matches!(
        EmbeddedHost::start(launch(&app.dir)).map(|_| ()),
        Err(EmbeddedRefused::EndpointKeys(_))
    ));
    unchanged();
    assert_eq!(std::fs::read(key_path(&paths, &a)).expect("kept"), b_record);
}

/// An overlay a release before Stage 22 keyed by the label `human` does
/// not turn the form-1 refusal into an overlay one: form 1 has no entry,
/// so no alias matches and the member is dropped in memory (the start
/// only READS the overlay), and the start is refused `AndroidNoIdentity`
/// as without it. The overlay file is left as it was, for
/// `provision_identity`'s carry. Control: the same overlay beside an
/// entry aliased `human` -- form 2 -- is refused for the label.
#[test]
fn a_label_overlay_beside_form_1_is_still_no_identity() {
    use interweave_profile_config::ConfigError;
    use interweave_profile_config::endpoint_overlay::EndpointOverlay;
    use interweave_profile_config::provision::{provision_embedded, provision_identity};
    let app = app();
    let paths =
        ProfilePaths::resolve_embedded(PROFILE, TrustBoundary::new(&app.dir).expect("a boundary"))
            .expect("paths");
    provision_embedded(&paths).expect("form 1");
    let overlay = EndpointOverlay::path_for(&paths);
    let text = br#"{"enabled":{"human":false}}"#;
    interweave_profile_config::write_private_atomic_within(&overlay, text, paths.boundary())
        .expect("planted");
    assert_eq!(
        EmbeddedHost::start(launch(&app.dir)).map(|_| ()),
        Err(EmbeddedRefused::NoIdentity(ConfigError::AndroidNoIdentity)),
        "form 1 beside a label overlay: no identity, not an overlay refusal"
    );
    assert_eq!(std::fs::read(&overlay).expect("kept"), text);

    // The control: with an entry aliased `human` the same overlay is
    // refused for its label. A hand-written form 2, with no carry run.
    let id = interweave_profile_config::endpoint_key::mint_filesystem(&paths).expect("a key");
    std::fs::remove_file(&overlay).expect("removed");
    provision_identity(&paths, &id).expect("form 2");
    interweave_profile_config::write_private_atomic_within(&overlay, text, paths.boundary())
        .expect("planted");
    let refused = EmbeddedHost::start(launch(&app.dir)).map(|_| ());
    assert!(
        matches!(&refused, Err(EmbeddedRefused::Internal(m)) if m.contains("'human'")),
        "{refused:?}"
    );
}

/// A second start in the same process while a host holds the profile is
/// refused `LockHeld`, and the first keeps serving; once the first has
/// stopped, a start succeeds -- the lock went with it.
#[test]
fn a_second_start_is_refused_while_the_first_serves() {
    let app = app();
    provision(&app.dir, &document("embedded-android", false));
    let first = EmbeddedHost::start(launch(&app.dir)).expect("the first starts");
    match EmbeddedHost::start(launch(&app.dir)) {
        Err(EmbeddedRefused::LockHeld(_)) => {}
        Err(other) => panic!("refused as held: {other:?}"),
        Ok(_) => panic!("refused as held, not started"),
    }
    let port = admin(&first);
    first
        .runtime()
        .block_on(port.status())
        .expect("the first still serves");
    drop(port);
    first.stop(Duration::from_secs(1)).expect("stops");
    EmbeddedHost::start(launch(&app.dir))
        .expect("starts once the first has stopped")
        .stop(Duration::from_secs(1))
        .expect("stops");
}

/// An admin port's shutdown reaches the Service as a request carrying
/// the grace asked for: the runtime does not stop itself.
#[test]
fn a_shutdown_request_reaches_the_owner() {
    let app = app();
    provision(&app.dir, &document("embedded-android", false));
    let host = EmbeddedHost::start(launch(&app.dir)).expect("starts");
    let port = admin(&host);
    host.runtime()
        .block_on(port.shutdown(Duration::from_millis(250)))
        .expect("asked");
    let Ended::ShutdownRequested(request) = host.wait_shutdown_requested() else {
        panic!("a request, not an end");
    };
    assert_eq!(request.grace, Duration::from_millis(250));
    host.runtime()
        .block_on(port.status())
        .expect("still serving until stopped");
    drop(port);
    host.stop(request.grace).expect("stops");
}

/// Each refusal, by its cause: a daemon profile, a missing or invalid
/// document, an app directory that is absent or itself refused -- named
/// as the trust boundary. Nothing is left holding the profile: the
/// control after them starts, under the same refused `open` above.
#[test]
fn each_refusal_names_its_cause() {
    let app = app();
    let refused = |dir: &Path| match EmbeddedHost::start(launch(dir)) {
        Err(e) => e,
        Ok(_) => panic!("refused"),
    };

    assert!(matches!(
        refused(&app.dir),
        EmbeddedRefused::ProfileInvalid(_)
    ));
    provision(&app.dir, &document("daemon-ipc", true));
    assert_eq!(refused(&app.dir), EmbeddedRefused::NotEmbedded);
    provision(&app.dir, &document("embedded-android", true));
    assert!(matches!(
        refused(&app.dir),
        EmbeddedRefused::ProfileInvalid(_)
    ));

    assert!(matches!(
        refused(&app.dir.join("absent")),
        EmbeddedRefused::DirectoryRefused(_)
    ));
    // A valid document, so what refuses is the boundary itself: the
    // configuration directory's walk reaches it and stops there.
    provision(&app.dir, &document("embedded-android", false));
    std::fs::set_permissions(&app.dir, std::fs::Permissions::from_mode(0o757)).expect("chmod");
    match refused(&app.dir) {
        EmbeddedRefused::DirectoryRefused(detail) => {
            assert!(detail.contains("the trust boundary"), "{detail}");
        }
        other => panic!("refused at the boundary: {other:?}"),
    }
    std::fs::set_permissions(&app.dir, std::fs::Permissions::from_mode(0o700)).expect("chmod");
    EmbeddedHost::start(launch(&app.dir))
        .expect("the control starts")
        .stop(Duration::from_secs(1))
        .expect("stops");
}

/// The profile-format marker (ADR-0028 A 2026-10-20): the host raises it
/// to this build's format, owner-only, once its runtime has started and
/// before the binding is handed out; a
/// marker above it refuses the start as `ProfileInvalid`, naming the file
/// and both formats, with nothing written -- no lock, the marker as it
/// was; put back, the same profile starts.
#[test]
fn the_host_raises_the_marker_and_a_newer_one_refuses_it() {
    let app = app();
    let paths = provision(&app.dir, &document("embedded-android", false));
    let marker = profile_format::path_for(&paths);
    assert!(!marker.exists(), "a fresh install has none");

    let host = EmbeddedHost::start(launch(&app.dir)).expect("starts");
    assert_eq!(
        profile_format::read_within(&marker, paths.boundary()).expect("reads"),
        PROFILE_FORMAT
    );
    assert_eq!(
        std::fs::metadata(&marker)
            .expect("present")
            .permissions()
            .mode()
            & 0o777,
        0o600
    );
    host.stop(Duration::from_secs(1)).expect("stops");

    // A newer app's marker: refused, and nothing written.
    let newer = format!("{{\"profile_format\":{}}}", PROFILE_FORMAT + 1);
    std::fs::write(&marker, &newer).expect("planted");
    let lock = paths.state_dir().join("profile.lock");
    let lock_before = std::fs::metadata(&lock)
        .expect("the first start's lock")
        .modified()
        .expect("mtime");
    let listing = |dir: &Path| {
        let mut names: Vec<_> = std::fs::read_dir(dir)
            .expect("readdir")
            .map(|e| e.expect("entry").file_name())
            .collect();
        names.sort();
        names
    };
    let state_before = listing(paths.state_dir());
    match EmbeddedHost::start(launch(&app.dir)) {
        Err(EmbeddedRefused::ProfileInvalid(detail)) => {
            for part in [
                marker.display().to_string(),
                format!("format {}", PROFILE_FORMAT + 1),
                format!("this build's {PROFILE_FORMAT}"),
            ] {
                assert!(detail.contains(&part), "names {part:?}: {detail}");
            }
        }
        Err(other) => panic!("refused as a newer profile: {other:?}"),
        Ok(_) => panic!("a newer profile is refused"),
    }
    assert_eq!(std::fs::read_to_string(&marker).expect("read"), newer);
    assert_eq!(listing(paths.state_dir()), state_before, "nothing created");
    assert_eq!(
        std::fs::metadata(&lock)
            .expect("lock")
            .modified()
            .expect("mtime"),
        lock_before,
        "the lock untouched"
    );

    // THE CONTROL: this build's format starts.
    std::fs::write(&marker, format!("{{\"profile_format\":{PROFILE_FORMAT}}}")).expect("put back");
    EmbeddedHost::start(launch(&app.dir))
        .expect("the control starts")
        .stop(Duration::from_secs(1))
        .expect("stops");
}

/// A listener the platform refuses a socket is `NetworkDenied`, a cause
/// distinct from every other start refusal: on this host a wildcard
/// listener on port 80 without the privilege, refused with EACCES as an
/// ungranted INTERNET permission is with EPERM on Android 17. The
/// control: the same profile on port 0 starts. Needs an unprivileged
/// runner, as the port's refusal does.
#[test]
fn a_listener_the_platform_refuses_is_network_denied() {
    let app = app();
    let paths = provision(
        &app.dir,
        &document("embedded-android", false).replacen("/tcp/0", "/tcp/80", 1),
    );
    match EmbeddedHost::start(launch(&app.dir)) {
        Err(EmbeddedRefused::NetworkDenied(detail)) => {
            assert!(
                detail.contains("(os error "),
                "the OS's own words: {detail}"
            );
        }
        Err(other) => panic!("a refused listener is NetworkDenied: {other:?}"),
        Ok(_) => panic!("port 80 bound: this test needs an unprivileged runner"),
    }
    // No profile-format marker (ADR-0028 A 2026-10-20): it is raised
    // only once the runtime has started, so a refused start writes none.
    assert!(
        !profile_format::path_for(&paths).exists(),
        "a refused start writes no marker"
    );
    provision(&app.dir, &document("embedded-android", false));
    EmbeddedHost::start(launch(&app.dir))
        .expect("the control starts")
        .stop(Duration::from_secs(1))
        .expect("stops");
}

/// The platform stops the Service while a thread of it waits for a
/// shutdown request: the owner's own request releases that thread with
/// the grace it named, the host then stops, and a start in the same
/// process succeeds -- the lock went with it.
#[test]
fn a_platform_stop_releases_the_waiter() {
    let app = app();
    provision(&app.dir, &document("embedded-android", false));
    let host = std::sync::Arc::new(EmbeddedHost::start(launch(&app.dir)).expect("starts"));
    let (tx, rx) = std::sync::mpsc::channel();
    let waiting = std::sync::Arc::clone(&host);
    let waiter = std::thread::spawn(move || {
        let _ = tx.send(waiting.wait_shutdown_requested());
    });
    host.request_shutdown(Duration::from_millis(300))
        .expect("asked");
    // Bounded, so a request that releases nothing fails here rather than
    // hanging the run.
    let Ended::ShutdownRequested(request) = rx
        .recv_timeout(Duration::from_secs(10))
        .expect("the waiter returns within 10 s")
    else {
        panic!("a request, not an end");
    };
    waiter.join().expect("the waiter ends");
    assert_eq!(request.grace, Duration::from_millis(300));
    let host = std::sync::Arc::into_inner(host).expect("the only holder");
    host.stop(request.grace).expect("stops");
    EmbeddedHost::start(launch(&app.dir))
        .expect("starts again in the same process")
        .stop(Duration::from_secs(1))
        .expect("stops");
}

/// A runtime that ends on its own -- its substrate gone -- releases the
/// Service's waiter as `RuntimeEnded`, where the request-only wait would
/// have left a dead runtime in the foreground; `stop` then releases the
/// lock and a fresh host starts. (`a_platform_stop_releases_the_waiter`
/// is the control: a request is a request.)
#[test]
fn a_runtime_that_ends_on_its_own_releases_the_waiter() {
    let app = app();
    provision(&app.dir, &document("embedded-android", false));
    let host = std::sync::Arc::new(EmbeddedHost::start(launch(&app.dir)).expect("starts"));
    let (tx, rx) = std::sync::mpsc::channel();
    let waiting = std::sync::Arc::clone(&host);
    let waiter = std::thread::spawn(move || {
        let _ = tx.send(waiting.wait_shutdown_requested());
    });
    host.end_runtime_for_test();
    assert_eq!(
        rx.recv_timeout(Duration::from_secs(10))
            .expect("the waiter returns within 10 s"),
        Ended::RuntimeEnded
    );
    waiter.join().expect("the waiter ends");
    let host = std::sync::Arc::into_inner(host).expect("the only holder");
    // `RuntimeEnded` was the failure's report; `stop` after it answers
    // the dropped count, not an error.
    host.stop(Duration::from_secs(1))
        .expect("stop after RuntimeEnded answers Ok");
    EmbeddedHost::start(launch(&app.dir))
        .expect("a fresh host starts after the end")
        .stop(Duration::from_secs(1))
        .expect("stops");
}

/// A host dropped without `stop`, inside another runtime's async
/// context: the drop does not panic, and the lock is released, so the
/// next start in the same process succeeds (#241 review part 2 R1).
#[test]
fn a_host_dropped_in_an_async_context_releases_the_profile() {
    let app = app();
    provision(&app.dir, &document("embedded-android", false));
    let host = EmbeddedHost::start(launch(&app.dir)).expect("starts");
    tokio::runtime::Builder::new_current_thread()
        .build()
        .expect("a runtime")
        .block_on(async move { drop(host) });
    EmbeddedHost::start(launch(&app.dir))
        .expect("starts after the drop")
        .stop(Duration::from_secs(1))
        .expect("stops");
}

/// A KILLED HOST RUNS NO SHUTDOWN, as a dead process runs none
/// (`EmbeddedHost::kill_for_test`, j128): with the peer cache on, a kill
/// leaves no cache file, at its return or after. A drop in its place ran
/// the driver's shutdown, whose flush writes the file whatever the
/// debounce says, on a worker the drop did not wait for: the file
/// appeared after the drop returned in 3 kills of 40 on this host. The
/// rounds are many because that race is: with the kill replaced by a
/// drop this test failed (measured, j128).
#[test]
fn a_killed_host_writes_no_peer_cache_after_it_returns() {
    let cached = document("embedded-android", false).replace(
        "transport:\n",
        "discovery:\n  providers:\n    - { type: peer-cache, enabled: true, priority: 10, \
         config: { ttl: 7d, max_entries: 1024 } }\ntransport:\n",
    );
    for round in 0..60 {
        let app = app();
        let paths = provision(&app.dir, &cached);
        let host = EmbeddedHost::start(launch(&app.dir)).expect("starts");
        host.kill_for_test();
        // A run this short reaches nothing, so nothing dirties the cache
        // and only a shutdown's flush writes the file: absent at the
        // kill's return, no shutdown ran before it; absent after, none
        // runs after it (#740 review F1).
        let file = paths.peer_cache_file();
        assert!(
            !file.exists(),
            "round {round}: {} was written before the kill returned",
            file.display()
        );
        std::thread::sleep(Duration::from_millis(200));
        assert!(
            !file.exists(),
            "round {round}: {} was written after the kill returned",
            file.display()
        );
        // THE POSITIVE CONTROL: a stop runs the shutdown the kill does
        // not, and its flush writes the file this test reads, at this
        // path -- so an absent file above is the kill's, not a wrong path
        // or a cache that never writes.
        EmbeddedHost::start(launch(&app.dir))
            .expect("starts after the kill: the lock was released")
            .stop(Duration::from_secs(1))
            .expect("stops");
        assert!(
            file.exists(),
            "round {round}: a stop's shutdown flush did not write {}",
            file.display()
        );
    }
}

/// THE EMBEDDED HOST'S ADD (ADR-0062): the seam that writes the other
/// overlays reaches the same function the daemon's `admin.peers` methods
/// serve -- the special-use floor applied there, a private address
/// admitted and kept in the overlay under the host's own root, listed as
/// added, and still there after a restart, with no provider authored.
#[test]
fn the_host_adds_an_address_through_its_binding_and_keeps_it_under_its_root() {
    use interweave_local_client_api::{AddressChange, AddressRefusal, AddressSource};
    use interweave_profile_config::bootstrap_overlay::BootstrapOverlay;
    const PEER: &str = "12D3KooWDpJ7As7BWAwRMfu1VU2WCqNjvq387JEYKDBj4kx6nXTN";
    let app = app();
    let paths = provision(&app.dir, &document("embedded-android", false));
    let private = format!("/ip4/192.168.1.20/tcp/4001/p2p/{PEER}");
    let peers = |host: &EmbeddedHost| {
        host.runtime()
            .block_on(host.binding().admin([AdminCapability::Peers].into()))
            .expect("a port")
    };

    let host = EmbeddedHost::start(launch(&app.dir)).expect("starts");
    let port = peers(&host);
    let refused = host
        .runtime()
        .block_on(port.add_bootstrap_address(format!("/ip4/127.0.0.1/tcp/4001/p2p/{PEER}")))
        .expect("an answer");
    assert!(
        matches!(
            refused,
            AddressChange::Refused {
                reason: AddressRefusal::SpecialUse,
                ..
            }
        ),
        "{refused:?}"
    );
    assert_eq!(
        host.runtime()
            .block_on(port.add_bootstrap_address(private.clone()))
            .expect("an answer"),
        AddressChange::Added
    );
    let file = BootstrapOverlay::path_for(&paths);
    assert!(file.starts_with(&app.dir), "{}", file.display());
    assert_eq!(
        BootstrapOverlay::load_within(&file, &[], paths.boundary())
            .expect("loads")
            .peers(),
        std::slice::from_ref(&private)
    );
    drop(port);
    host.stop(Duration::from_secs(1)).expect("stops");

    let host = EmbeddedHost::start(launch(&app.dir)).expect("starts again");
    let listed = host
        .runtime()
        .block_on(peers(&host).bootstrap_addresses())
        .expect("the list");
    assert_eq!(listed.len(), 1, "{listed:?}");
    assert_eq!(listed[0].address, private);
    assert_eq!(listed[0].source, AddressSource::Added);
    assert!(listed[0].dialled);
    host.stop(Duration::from_secs(1)).expect("stops");
}

/// THE EMBEDDED HOST'S SHOW SIDE (ADR-0062 decision 4): the same seam
/// reaches `admin.peers.own_addresses`. Its wildcard listener shows as
/// the host's interface addresses, each ending in the host's own `PeerId`,
/// the private one among them and the loopback one not (the control:
/// the wildcard binds loopback too). Reading it needs `admin.peers`.
#[test]
fn the_host_shows_its_own_addresses_through_its_binding() {
    use interweave_local_client_api::OwnAddressKind;
    use interweave_transport_api::TransportError;
    let private = {
        let socket = std::net::UdpSocket::bind("0.0.0.0:0").expect("a socket");
        socket.connect("10.255.255.255:9").expect("a route");
        match socket.local_addr().expect("an address").ip() {
            std::net::IpAddr::V4(ip) if ip.is_private() && !ip.is_loopback() => ip,
            other => panic!(
                "this host has no private-range IPv4 interface ({other}); the show side \
                 omits loopback, so the test cannot produce its evidence here"
            ),
        }
    };
    let app = app();
    provision(&app.dir, &document("embedded-android", false));
    let launched = launch(&app.dir);
    let peer = launched.identity.transport_identity().expect("peer");
    let host = EmbeddedHost::start(launched).expect("starts");

    let refused = host.runtime().block_on(async {
        host.binding()
            .admin([AdminCapability::Status].into())
            .await
            .expect("a port")
            .own_addresses()
            .await
    });
    assert_eq!(refused, Err(TransportError::CapabilityDenied));

    let port = host
        .runtime()
        .block_on(host.binding().admin([AdminCapability::Peers].into()))
        .expect("a port");
    // The wildcard's interface addresses arrive as the Swarm reports
    // them, so wait for the private one rather than read once.
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    let own = loop {
        let own = host
            .runtime()
            .block_on(port.own_addresses())
            .expect("an answer");
        if own
            .addresses
            .iter()
            .any(|r| r.address.starts_with(&format!("/ip4/{private}/tcp/")))
            || std::time::Instant::now() > deadline
        {
            break own;
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    assert_eq!(own.peer, peer);
    assert!(
        own.addresses
            .iter()
            .any(|r| r.address.starts_with(&format!("/ip4/{private}/tcp/"))),
        "{own:?}"
    );
    let shown = own
        .addresses
        .iter()
        .find(|r| r.address.starts_with(&format!("/ip4/{private}/tcp/")))
        .expect("the private row");
    let port_number: u16 = shown
        .address
        .split('/')
        .nth(4)
        .expect("a port")
        .parse()
        .expect("a port");
    assert!(
        std::net::TcpStream::connect(("127.0.0.1", port_number)).is_ok(),
        "the control: the wildcard is bound on loopback too, yet not shown"
    );
    for row in &own.addresses {
        assert_eq!(row.kind, OwnAddressKind::Listen, "{row:?}");
        assert!(
            row.address.ends_with(&format!("/p2p/{}", peer.as_str())),
            "{row:?}"
        );
        assert!(!row.address.starts_with("/ip4/127."), "{row:?}");
        assert!(!row.address.starts_with("/ip4/0.0.0.0/"), "{row:?}");
    }
    drop(port);
    host.stop(Duration::from_secs(1)).expect("stops");
}

/// THE EMBEDDED HOST'S ALL-OR-NONE ADD (ADR-0062 decision 4): the same
/// seam reaches `admin.peers.add_addresses`. A scan with one special-use
/// line is refused naming that line and writes nothing under the root;
/// the control, the scan without it, is added whole and kept there.
#[test]
fn the_host_adds_a_scan_all_or_none_through_its_binding() {
    use interweave_local_client_api::{AddressRefusal, AddressesChange, LineChange};
    use interweave_profile_config::bootstrap_overlay::BootstrapOverlay;
    const PEER: &str = "12D3KooWDpJ7As7BWAwRMfu1VU2WCqNjvq387JEYKDBj4kx6nXTN";
    let app = app();
    let paths = provision(&app.dir, &document("embedded-android", false));
    let scan = vec![
        format!("/ip4/192.168.1.20/tcp/4001/p2p/{PEER}"),
        format!("/ip4/10.0.0.7/tcp/4001/p2p/{PEER}"),
    ];
    let host = EmbeddedHost::start(launch(&app.dir)).expect("starts");
    let port = host
        .runtime()
        .block_on(host.binding().admin([AdminCapability::Peers].into()))
        .expect("a port");
    let file = BootstrapOverlay::path_for(&paths);

    let mut with_loopback = scan.clone();
    with_loopback.push(format!("/ip4/127.0.0.1/tcp/4001/p2p/{PEER}"));
    let refused = host
        .runtime()
        .block_on(port.add_bootstrap_addresses(with_loopback))
        .expect("an answer");
    assert!(
        matches!(
            refused,
            AddressesChange::Refused {
                reason: AddressRefusal::SpecialUse,
                line: Some(2),
                ..
            }
        ),
        "{refused:?}"
    );
    assert!(!file.exists(), "nothing written for a refused scan");

    assert_eq!(
        host.runtime()
            .block_on(port.add_bootstrap_addresses(scan.clone()))
            .expect("an answer"),
        AddressesChange::Added(vec![LineChange::Added, LineChange::Added])
    );
    assert!(file.starts_with(&app.dir), "{}", file.display());
    assert_eq!(
        BootstrapOverlay::load_within(&file, &[], paths.boundary())
            .expect("loads")
            .peers(),
        scan.as_slice()
    );
    drop(port);
    host.stop(Duration::from_secs(1)).expect("stops");
}
