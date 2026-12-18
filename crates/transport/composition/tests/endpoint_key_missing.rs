// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The key-missing line, written where the start composes the endpoint
//! set (`ENDPOINTS.md` §Configured endpoint set, ADR-0067 A 2026-12-13):
//! a start writes one `warn` for each endpoint it loads in the key-missing
//! state -- `config.yaml`'s and the overlay's
//! added alike -- with the `EndpointId`, the alias and the cause's class,
//! no path, and starts anyway.
//!
//! Its own test binary: a GLOBAL subscriber, since the runtime logs from
//! its worker threads. Each case names ids it minted itself, so its
//! lines are its own whatever else the binary logs.

#![cfg(unix)]
#![allow(clippy::expect_used, clippy::panic)]

use std::os::unix::fs::PermissionsExt as _;
use std::sync::{Arc, Mutex};

use interweave_profile_config::{ProfileConfig, endpoint_key};
use interweave_transport_api::EndpointId;
use interweave_transport_composition::ComposedRuntime;

mod endpoint_set_common;

use endpoint_set_common::{Profile, add_minted, admin, id, mint, options, paths};

/// A document whose entries are `(key file name, alias)`, its keys read
/// as `ProfileConfig::load` reads them (the daemon's and the embedded
/// host's load).
fn authored(p: &Profile, entries: &[(&str, &str)]) -> ProfileConfig {
    let entries: String = entries.iter().fold(String::new(), |mut doc, (key, alias)| {
        use std::fmt::Write as _;
        let _ = write!(
            doc,
            "    - key: {key}\n      alias: {alias}\n      enabled: true\n      advertise: false\n"
        );
        doc
    });
    let doc = format!(
        "schema_version: 2
trust:
  policy: static-allowlist
  allowed_peers: []
endpoints:
  entries:
{entries}discovery:
  providers:
    - type: static-bootstrap
      enabled: true
      priority: 10
      config:
        peers: []
"
    );
    let mut profile: ProfileConfig = serde_norway::from_str(&doc).expect("the document parses");
    assert!(
        profile.read_endpoint_keys(&p.paths).is_empty(),
        "no refusal"
    );
    profile
}

fn chmod(p: &Profile, endpoint: &EndpointId, mode: u32) {
    std::fs::set_permissions(
        endpoint_key::key_path(&p.paths, endpoint),
        std::fs::Permissions::from_mode(mode),
    )
    .expect("chmod");
}

/// The key-missing lines logged so far that name `endpoint`.
fn lines_for(endpoint: &EndpointId) -> Vec<String> {
    logged()
        .lines()
        .filter(|l| {
            l.contains("key-missing state")
                && l.contains(&format!("endpoint={}", endpoint.as_str()))
        })
        .map(str::to_owned)
        .collect()
}

/// A key at 0644 under `config.yaml` is warned once, `not_private`, with
/// its alias and no path, and the start goes on; one at 0600 beside it --
/// the control, read by the same load -- is not; an absent one is
/// `absent`.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_key_open_to_another_account_is_warned_at_load_with_its_cause() {
    let _ = logged();
    let p = paths();
    let (identity, _) = id();
    let (open, open_key) = mint(&p);
    let (private, private_key) = mint(&p);
    let absent = interweave_test_support::endpoint_keys::endpoint_id("absent-one");
    chmod(&p, &open, 0o644);
    let profile = authored(
        &p,
        &[
            (&open_key, "open"),
            (&private_key, "private"),
            (&endpoint_key::key_file_name(&absent), "gone"),
        ],
    );
    let runtime = ComposedRuntime::start(&identity, &profile, options(&p))
        .await
        .expect("the start stands");

    let open_lines = lines_for(&open);
    assert_eq!(open_lines.len(), 1, "{open_lines:?}");
    let line = &open_lines[0];
    assert!(line.contains("WARN"), "{line}");
    assert!(line.contains("alias=\"open\""), "{line}");
    assert!(line.contains("cause=\"not_private\""), "{line}");
    let state = p.paths.state_dir().display().to_string();
    assert!(
        !line.contains(&state) && !line.contains(endpoint_key::ENDPOINT_KEYS_DIR),
        "no path: {line}"
    );
    assert!(lines_for(&private).is_empty(), "the 0600 control is read");
    let absent_lines = lines_for(&absent);
    assert_eq!(absent_lines.len(), 1, "{absent_lines:?}");
    assert!(
        absent_lines[0].contains("cause=\"absent\""),
        "{absent_lines:?}"
    );
    assert!(
        absent_lines[0].contains("alias=\"gone\""),
        "{absent_lines:?}"
    );

    runtime.stop().await.expect("stops");
}

/// An entry the overlay added is read at the next start as an authored
/// one is: added at 0600 (no line at that start), opened to 0644, and the
/// next start warns it `not_private`.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_added_key_opened_after_the_add_is_warned_at_the_next_start() {
    let _ = logged();
    let p = paths();
    let (identity, _) = id();
    let profile = authored(&p, &[]);
    let runtime = ComposedRuntime::start(&identity, &profile, options(&p))
        .await
        .expect("composes");
    let port = admin(&runtime).await;
    let added = add_minted(&p, &port, "later").await;
    drop(port);
    runtime.stop().await.expect("stops");

    let runtime = ComposedRuntime::start(&identity, &profile, options(&p))
        .await
        .expect("composes again");
    runtime.stop().await.expect("stops");
    assert!(
        lines_for(&added).is_empty(),
        "the control: the added key at 0600 is read at a start"
    );

    chmod(&p, &added, 0o644);
    let runtime = ComposedRuntime::start(&identity, &profile, options(&p))
        .await
        .expect("the start stands");
    runtime.stop().await.expect("stops");
    let lines = lines_for(&added);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].contains("cause=\"not_private\""), "{lines:?}");
    assert!(lines[0].contains("alias=\"later\""), "{lines:?}");
}

/// An added entry whose key file is replaced, after the add, by one whose
/// header derives another id loads key-missing with the line, cause
/// `mismatch`, and the start goes on (architect-cto's ruling of
/// 2026-12-13); so does one whose header names an id its own key does not
/// derive (a label, `RecordError::HeaderNotDerived`), the other shape
/// `config.yaml`'s load refuses as `EndpointKeyMismatch`. A correct added
/// key beside them -- the control, read by the same start -- is not named.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_added_key_replaced_after_the_add_is_warned_mismatch() {
    let _ = logged();
    let p = paths();
    let (identity, _) = id();
    let profile = authored(&p, &[]);
    let runtime = ComposedRuntime::start(&identity, &profile, options(&p))
        .await
        .expect("composes");
    let port = admin(&runtime).await;
    let swapped = add_minted(&p, &port, "swapped").await;
    let kept = add_minted(&p, &port, "kept").await;
    let labelled = add_minted(&p, &port, "labelled").await;
    drop(port);
    runtime.stop().await.expect("stops");

    // `kept`'s record under `swapped`'s name: a private regular file whose
    // header derives `kept`.
    let swapped_path = endpoint_key::key_path(&p.paths, &swapped);
    std::fs::remove_file(&swapped_path).expect("removed");
    std::fs::copy(endpoint_key::key_path(&p.paths, &kept), &swapped_path).expect("copied");
    chmod(&p, &swapped, 0o600);
    // A record whose header names the label `human`, as a release before
    // Stage 22's wrote, under `labelled`'s name.
    let label =
        endpoint_key::header_bytes(endpoint_key::Custody::FilesystemOnly, b"human", &[7; 32])
            .expect("a header");
    let labelled_path = endpoint_key::key_path(&p.paths, &labelled);
    std::fs::remove_file(&labelled_path).expect("removed");
    std::fs::write(
        &labelled_path,
        endpoint_key::encode_record(&label, &[1; 32]).as_bytes(),
    )
    .expect("written");
    chmod(&p, &labelled, 0o600);

    let runtime = ComposedRuntime::start(&identity, &profile, options(&p))
        .await
        .expect("the start stands");
    runtime.stop().await.expect("stops");
    let lines = lines_for(&swapped);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].contains("cause=\"mismatch\""), "{lines:?}");
    assert!(lines[0].contains("alias=\"swapped\""), "{lines:?}");
    assert!(
        !lines[0].contains(&format!("endpoint={}", kept.as_str())),
        "not the id the header derives: {lines:?}"
    );
    let lines = lines_for(&labelled);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].contains("cause=\"mismatch\""), "{lines:?}");
    assert!(lines[0].contains("alias=\"labelled\""), "{lines:?}");
    assert!(
        lines_for(&kept).is_empty(),
        "the control: the correct key is read"
    );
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
