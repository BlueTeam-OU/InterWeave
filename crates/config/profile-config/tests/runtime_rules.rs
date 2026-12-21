// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton

//! The schema's `# Runtime cross-field validation`, the rules the model
//! makes checkable (`runtime.rs`'s module note names all seven): an
//! embedded-android profile leases an enabled configured endpoint, runs
//! no infrastructure server, and listens on wildcard addresses only. Each refusal beside its control -- the
//! same document as a daemon, or with the endpoint enabled -- so a
//! refusal is the rule's and not the document's.

#![allow(clippy::expect_used)]

use interweave_profile_config::endpoint_overlay::EndpointOverlay;
use interweave_profile_config::{ConfigError, EndpointsConfig, ProfileConfig, TrustBoundary};

/// The leased endpoint's id: the entry below, named by id, since
/// `runtime.android.endpoint` takes a derived id and never an alias
/// (ADR-0067).
const LEASED: &str = "12D3KooWK26ch85cLfzj6U4MegkVaGjpTcecHrnDX1zeFV3DCycr";

fn profile(deployment: &str, endpoint_enabled: bool, extra: &str) -> ProfileConfig {
    let doc = format!(
        "schema_version: 2
runtime:
  deployment: {deployment}
  android:
    endpoint: {LEASED}
trust:
  policy: static-allowlist
  allowed_peers: []
endpoints:
  entries:
    - key: 12D3KooWK26ch85cLfzj6U4MegkVaGjpTcecHrnDX1zeFV3DCycr.key
      alias: human
      enabled: {endpoint_enabled}
      advertise: false
{extra}"
    );
    serde_norway::from_str(&doc).expect("the document parses")
}

/// No endpoint overlay: the authored set is the composed one.
fn no_overlay() -> EndpointOverlay {
    EndpointOverlay::default()
}

/// `file` as an endpoint overlay loaded against `config`, as a start
/// loads one.
fn overlay(config: &EndpointsConfig, file: &serde_json::Value) -> EndpointOverlay {
    use std::os::unix::fs::PermissionsExt as _;
    let dir = tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()
        .expect("a temporary directory");
    let path = dir.path().join("endpoint-overlay.json");
    std::fs::write(&path, file.to_string()).expect("written");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).expect("chmod");
    EndpointOverlay::load_within(&path, config, &TrustBoundary::root())
        .expect("the overlay loads")
        .0
}

fn android_errors(profile: &ProfileConfig) -> Vec<ConfigError> {
    profile
        .validate()
        .into_iter()
        .filter(|e| {
            matches!(
                e,
                ConfigError::AndroidEndpointNotEnabled { .. }
                    | ConfigError::AndroidServesInfrastructure { .. }
                    | ConfigError::AndroidListenerNotWildcard { .. }
            )
        })
        .collect()
}

#[test]
fn an_android_profile_with_its_endpoint_enabled_is_accepted() {
    assert!(android_errors(&profile("embedded-android", true, "")).is_empty());
}

/// Rule 3's split (`ENDPOINTS.md`, A 2026-11-21): at load the named
/// endpoint must be configured, and whether it is enabled is the start's.
#[test]
fn an_android_profile_must_lease_an_enabled_configured_endpoint() {
    let disabled = profile("embedded-android", false, "");
    assert!(
        android_errors(&disabled).is_empty(),
        "a configured endpoint, disabled, loads"
    );
    assert_eq!(
        disabled
            .runtime
            .require_android_identity(&disabled.endpoints, &no_overlay()),
        Err(ConfigError::AndroidNoIdentity),
        "and its start is refused: no identity is enabled"
    );
    let mut named = profile("embedded-android", true, "");
    let pager = interweave_test_support::endpoint_keys::endpoint_id("pager");
    named.runtime.android.endpoint = Some(pager.clone());
    assert_eq!(
        android_errors(&named),
        vec![ConfigError::AndroidEndpointNotEnabled {
            endpoint: pager.as_str().to_owned()
        }],
        "an endpoint that is not configured at all"
    );
    assert!(
        android_errors(&profile("daemon-ipc", false, "")).is_empty(),
        "the control: a daemon leases nothing at start"
    );
}

#[test]
fn an_android_profile_runs_no_infrastructure_server() {
    for (extra, field) in [
        (
            "transport:\n  connectivity:\n    relay:\n      server:\n        enabled: true\n",
            "transport.connectivity.relay.server.enabled",
        ),
        (
            "transport:\n  connectivity:\n    autonat:\n      server:\n        enabled: true\n",
            "transport.connectivity.autonat.server.enabled",
        ),
        (
            "discovery:\n  providers:\n    - type: kademlia\n      enabled: true\n      priority: 40\n      config:\n        mode: server\n        network_id: interweave-test\n",
            "discovery.providers[kademlia].config.mode",
        ),
    ] {
        assert_eq!(
            android_errors(&profile("embedded-android", true, extra)),
            vec![ConfigError::AndroidServesInfrastructure { field }],
            "{field}"
        );
        assert!(
            android_errors(&profile("daemon-ipc", true, extra)).is_empty(),
            "the control: a daemon may serve {field}"
        );
    }
}

#[test]
fn an_android_profile_listens_on_wildcard_addresses_only() {
    let listening = |addresses: &[&str]| {
        let quoted: Vec<String> = addresses.iter().map(|a| format!("\"{a}\"")).collect();
        format!(
            "transport:\n  listen:\n    addresses: [{}]\n",
            quoted.join(", ")
        )
    };
    let wildcards = listening(&[
        "/ip4/0.0.0.0/tcp/0",
        "/ip6/::/tcp/4001",
        "/ip4/0.0.0.0/udp/0/quic-v1",
    ]);
    assert!(
        android_errors(&profile("embedded-android", true, &wildcards)).is_empty(),
        "the control: every wildcard is accepted"
    );
    for refused in [
        "/ip4/127.0.0.1/tcp/0",
        "/ip4/192.168.1.5/tcp/4001",
        "/ip6/::1/tcp/0",
        "/ip6/0.0.0.0/tcp/0",
        "/ip4/::/tcp/0",
        "/dns4/localhost/tcp/0",
        "ip4/0.0.0.0/tcp/0",
    ] {
        let extra = listening(&["/ip4/0.0.0.0/tcp/0", refused]);
        assert_eq!(
            android_errors(&profile("embedded-android", true, &extra)),
            vec![ConfigError::AndroidListenerNotWildcard {
                address: refused.to_owned()
            }],
            "{refused}"
        );
        assert!(
            !android_errors(&profile("daemon-ipc", true, &extra))
                .iter()
                .any(|e| matches!(e, ConfigError::AndroidListenerNotWildcard { .. })),
            "the control: a daemon may listen on {refused}"
        );
    }
}

/// The field takes an id, NEVER AN ALIAS: `human` is the entry's alias
/// and not a derived id, so the document is refused as it parses, naming
/// the field -- beside the same entry named by its id, accepted.
#[test]
fn an_android_endpoint_named_by_alias_is_refused() {
    let doc = format!(
        "schema_version: 2
runtime:
  deployment: embedded-android
  android:
    endpoint: human
trust:
  policy: static-allowlist
  allowed_peers: []
endpoints:
  entries:
    - key: {LEASED}.key
      alias: human
      enabled: true
      advertise: false
"
    );
    let by_alias = serde_norway::from_str::<ProfileConfig>(&doc)
        .expect_err("an alias is not an EndpointId")
        .to_string();
    assert!(
        by_alias.contains("runtime.android") && by_alias.contains("exactly 52"),
        "{by_alias}"
    );
    let by_id: ProfileConfig =
        serde_norway::from_str(&doc.replace("endpoint: human", &format!("endpoint: {LEASED}")))
            .expect("parses");
    assert!(android_errors(&by_id).is_empty(), "the control: by id");
}

/// Rule 3 BINDS THE START (j185): an embedded-android profile with no
/// `runtime.android.endpoint` validates -- the first-run document before
/// onboarding loads -- and its start's check refuses it
/// `AndroidNoIdentity`; so does one whose composed set enables no
/// IDENTITY, the named entry or one the endpoint overlay added (ADR-0061
/// decision 1). An enabled authored entry that is neither -- a route --
/// does not satisfy it; an enabled added entry does, the named one
/// disabled or not (decision 7). The controls: the same profile naming
/// its enabled endpoint passes both, and a daemon is asked nothing.
#[test]
fn an_android_start_needs_an_identity() {
    let mut absent = profile("embedded-android", true, "");
    absent.runtime.android.endpoint = None;
    assert!(
        android_errors(&absent).is_empty(),
        "absent is no load refusal"
    );
    assert_eq!(
        absent
            .runtime
            .require_android_identity(&absent.endpoints, &no_overlay()),
        Err(ConfigError::AndroidNoIdentity)
    );
    let named = profile("embedded-android", true, "");
    assert_eq!(
        named
            .runtime
            .require_android_identity(&named.endpoints, &no_overlay()),
        Ok(()),
        "the control: named and enabled"
    );
    let leased = named.endpoints.entries[0].id.clone();
    // The named entry disabled beside an enabled AUTHORED route: a
    // route is no identity, so none is enabled.
    let mut routed = named.endpoints.clone();
    let mut route = routed.entries[0].clone();
    route.id = interweave_test_support::endpoint_keys::endpoint_id("agent");
    route.alias = None;
    routed.entries[0].enabled = false;
    routed.entries.push(route);
    assert_eq!(
        named
            .runtime
            .require_android_identity(&routed, &no_overlay()),
        Err(ConfigError::AndroidNoIdentity),
        "the named endpoint disabled beside an enabled authored route"
    );
    // The named entry disabled by the overlay beside an enabled entry the
    // overlay ADDED: an identity to start as (ADR-0061 decision 7).
    let other = interweave_test_support::endpoint_keys::endpoint_id("other");
    let added = |enabled: bool| {
        serde_json::json!({
            "enabled": { leased.as_str(): false },
            "added": [{
                "key": format!("{}.key", other.as_str()),
                "alias": "other",
                "enabled": enabled,
                "advertise": false,
            }],
            "inbound": { other.as_str(): [] },
            "outbound": { other.as_str(): [] },
        })
    };
    assert_eq!(
        named
            .runtime
            .require_android_identity(&named.endpoints, &overlay(&named.endpoints, &added(true))),
        Ok(()),
        "the named endpoint disabled beside an enabled added one"
    );
    // The same beside the authored route: the added one is what counts.
    assert_eq!(
        named
            .runtime
            .require_android_identity(&routed, &overlay(&routed, &added(true))),
        Ok(()),
        "an added identity beside an authored route"
    );
    // The added entry disabled too: the composed set enables none.
    assert_eq!(
        named
            .runtime
            .require_android_identity(&named.endpoints, &overlay(&named.endpoints, &added(false))),
        Err(ConfigError::AndroidNoIdentity),
        "the named and the added endpoint both disabled"
    );
    // The composed set (an overlay disabling the one entry) enables none.
    assert_eq!(
        named.runtime.require_android_identity(
            &named.endpoints,
            &overlay(
                &named.endpoints,
                &serde_json::json!({"enabled": { leased.as_str(): false }})
            )
        ),
        Err(ConfigError::AndroidNoIdentity)
    );
    let mut daemon = profile("daemon-ipc", true, "");
    daemon.runtime.android.endpoint = None;
    assert_eq!(
        daemon
            .runtime
            .require_android_identity(&daemon.endpoints, &no_overlay()),
        Ok(()),
        "a daemon leases nothing at start"
    );
    assert!(
        ConfigError::AndroidNoIdentity
            .to_string()
            .contains("onboarding seals the first identity"),
        "{}",
        ConfigError::AndroidNoIdentity
    );
}

#[test]
fn a_disabled_kademlia_entry_in_server_mode_runs_nothing_and_is_not_refused() {
    let extra = "discovery:\n  providers:\n    - type: kademlia\n      enabled: false\n      priority: 40\n      config:\n        mode: server\n        network_id: interweave-test\n";
    assert!(android_errors(&profile("embedded-android", true, extra)).is_empty());
}

#[test]
fn an_unknown_deployment_is_refused_at_parse() {
    let doc = "schema_version: 2
runtime:
  deployment: bare-metal
trust:
  policy: static-allowlist
  allowed_peers: []
endpoints:
  entries: []
";
    assert!(serde_norway::from_str::<ProfileConfig>(doc).is_err());
}

fn ipc_errors(profile: &ProfileConfig) -> Vec<ConfigError> {
    profile
        .validate()
        .into_iter()
        .filter(|e| matches!(e, ConfigError::IpcContradictsDeployment { .. }))
        .collect()
}

/// Rules 1 and 2: a daemon runs its IPC boundary and an embedded Android
/// runtime does not -- each refusal beside the deployment it suits.
#[test]
fn ipc_enabled_follows_the_deployment() {
    assert!(
        ipc_errors(&profile("daemon-ipc", true, "")).is_empty(),
        "the default"
    );
    assert!(
        ipc_errors(&profile(
            "embedded-android",
            true,
            "ipc:\n  enabled: false\n"
        ))
        .is_empty(),
        "android without IPC"
    );
    assert_eq!(
        ipc_errors(&profile("daemon-ipc", true, "ipc:\n  enabled: false\n")),
        vec![ConfigError::IpcContradictsDeployment {
            deployment: "daemon-ipc",
            ipc_enabled: false,
        }]
    );
    assert_eq!(
        ipc_errors(&profile("embedded-android", true, "")),
        vec![ConfigError::IpcContradictsDeployment {
            deployment: "embedded-android",
            ipc_enabled: true,
        }],
        "the default ipc.enabled is a daemon's"
    );
}
