// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The graphical client's advertise assertion (ADR-0061 decision 5) on
//! Android: plan §30 exit gate (b)'s Android half, at the first lease and
//! at the re-lease after a restart, and the `advertise` delta on an
//! existing Android profile (the census of 2026-12-02, "On Android").
//!
//! The runtime is the app's own: the embedded host (`EmbeddedHost`, the
//! one the Android Service starts) on a provisioned profile directory,
//! standing in for the device's process (`HostStandIn`), with the
//! composition's `test-hooks` on, reached through
//! `EmbeddedHost::composed_for_test`. Its endpoint overlay is the file
//! under the app data directory, so a failed overlay write and a delta
//! dropped across a restart are the profile's own. The client is the
//! roster the Service composes over the host's binding (`Roster::new` as
//! `service.rs` builds it), and the line is read as the view reads it:
//! the roster's held list given to `ui-model`'s `Identities`. That no
//! lease is held is read on the runtime's side, the runtime's own
//! endpoint list over an admin port of the same binding, never from what
//! the client is told.
//!
//! Three kinds of case, each at the first lease and at the re-lease:
//!
//! - a publish the runtime did not take is RETRIED: answered
//!   `BackendUnavailable`, read as reconnecting, asked again on the
//!   client's timer, no lease at any attempt;
//! - a publish held is waited for: no lease while it is held, read on
//!   the runtime's side during the hold, and the lease once released;
//! - a failed overlay write is REFUSED with the client's line: answered
//!   `Internal`, the row `NotHidden` with its notice and Try again, and
//!   nothing asked again on a timer.
//!
//! THE RE-LEASE ON ANDROID is the lease the Service's next start takes:
//! the runtime runs in the app's process and the Service composes a new
//! client over each runtime it starts (`ServiceHost::start`), so no
//! client outlives the runtime it leased from, as a desktop client
//! outlives a daemon. A re-lease case therefore leases once, closes that
//! client, stops the host, drops the overlay's delta, starts the host
//! again on the same profile directory, and has the new client assert
//! again.
//!
//! What this does NOT prove: the Service's own start and stop around
//! the host and the facade loop and hub between the roster and the view
//! (`ServiceHost` is not in the path, as its runtime's hooks are not
//! reachable through it); the Slint view drawing the line; a device's
//! process and its on-disk store (each client's store here is in
//! memory, which the assertion does not read).
//!
//! Every key here is TEST-ONLY.

#![cfg(target_os = "linux")]
#![allow(clippy::expect_used, clippy::panic)]

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use interweave_android_e2e_tests::{Device as _, HostStandIn, PROFILE};
use interweave_human_app_core::{Command, Roster, RosterConfig, Update};
use interweave_human_store::{HumanStore, StoreOptions};
use interweave_human_transport_client::{ClientEvent, SessionProblem, SessionState};
use interweave_human_ui_model::{
    ComposerLine, HeldIdentity, Identities, IdentityKey, IdentityState, Said, TryAgainControl,
    UiText,
};
use interweave_local_client_api::{AdminBinding as _, AdminCapability, AdminPort as _};
use interweave_profile_config::endpoint_overlay::EndpointOverlay;
use interweave_profile_config::{ProfileConfig, ProfilePaths, TrustBoundary};
use interweave_transport_api::{EndpointId, MAX_PAYLOAD_BYTES};
use interweave_transport_composition::{
    ComposedRuntime, InProcessBinding, OverlayFault, PublishHold,
};

/// How long any one wait may take before the case fails, showing what
/// the client was told.
const PATIENCE: Duration = Duration::from_secs(20);

/// How often a wait looks again.
const LOOK: Duration = Duration::from_millis(20);

/// How long a "nothing yet" stretch is watched: six times the least delay
/// of a first re-open (`least_reopen_delay(1)`), so a refusal that
/// retried, or a hold that leased, shows.
const HELD_FOR: Duration = Duration::from_millis(1_500);

fn human() -> EndpointId {
    interweave_test_support::endpoint_keys::endpoint_id("human")
}

/// AN EXISTING ANDROID PROFILE: `human` authored ADVERTISED, as a
/// profile provisioned before ADR-0061 decision 5 has it (the provisioned
/// one is `advertise: false` since). The assertion's `false` is then a
/// change the runtime writes into the endpoint overlay and publishes, so
/// its write and its publish can be failed or held.
fn existing_profile() -> String {
    let human = human();
    let id = human.as_str();
    format!(
        "schema_version: 2
profile:
  name: {PROFILE}
runtime:
  deployment: embedded-android
  android:
    endpoint: {id}
ipc:
  enabled: false
trust:
  policy: static-allowlist
  allowed_peers: []
endpoints:
  default_direct_endpoint: human
  entries:
    - key: {id}.key
      alias: human
      enabled: true
      advertise: true
transport:
  listen:
    addresses: [\"/ip4/0.0.0.0/tcp/0\"]
observability:
  log_level: warn
"
    )
}

/// The stand-in started on [`existing_profile`].
fn device() -> HostStandIn {
    let mut device = HostStandIn::new();
    device.start(&existing_profile());
    device
}

/// The runtime the stand-in now serves, its hooks reachable.
fn runtime(device: &HostStandIn) -> &ComposedRuntime {
    device
        .host()
        .composed_for_test()
        .expect("the host serves a runtime")
}

/// The profile's paths under the stand-in's app data directory, as the
/// host resolves them.
fn paths(device: &HostStandIn) -> ProfilePaths {
    ProfilePaths::resolve_embedded(
        PROFILE,
        TrustBoundary::new(device.app_data_dir()).expect("a boundary"),
    )
    .expect("the profile's paths")
}

/// `human`'s row in the runtime's own list -- `(leased, advertise)` --
/// over an admin port of the host's binding, bounded: a read that does
/// not answer fails the case rather than reading as "no lease".
async fn row(device: &HostStandIn) -> (bool, bool) {
    let binding = device.binding();
    let rows = tokio::time::timeout(Duration::from_secs(5), async move {
        binding
            .admin([AdminCapability::Endpoints].into())
            .await
            .expect("an admin port")
            .leases()
            .await
            .expect("the runtime lists its endpoints")
    })
    .await
    .expect("the runtime's lease read answers in time");
    let row = rows
        .into_iter()
        .find(|r| r.endpoint == human())
        .expect("human is listed");
    (row.lease.is_some(), row.advertise)
}

async fn leased(device: &HostStandIn) -> bool {
    row(device).await.0
}

async fn advertised(device: &HostStandIn) -> bool {
    row(device).await.1
}

/// The overlay's `advertise` delta for `human` dropped, the host down:
/// what the restart composes is the authored value again. The positive
/// control that a re-lease case asserts again, rather than finding the
/// value already in effect, is the restarted runtime reading it
/// advertised ([`restarted`]).
fn drop_the_delta(device: &HostStandIn) {
    let paths = paths(device);
    let profile = ProfileConfig::load(&paths).expect("the profile");
    let file = EndpointOverlay::path_for(&paths);
    let (overlay, _) = EndpointOverlay::read_within(&file, &profile.endpoints, paths.boundary())
        .expect("the endpoint overlay reads");
    let next = overlay
        .set_advertise(&profile.endpoints, &human(), true)
        .expect("an authored endpoint")
        .expect("the overlay held the client's delta");
    next.write_within(&file, paths.boundary())
        .expect("the endpoint overlay written");
}

/// The client the Service composes over the host's binding
/// (`service.rs`: `Roster::new` over `roster_config`, the host's binding
/// for data and admin), and what it told about `human`.
struct Client {
    roster: Roster<InProcessBinding, InProcessBinding>,
    /// The monotonic clock the roster is driven at, from its start.
    since: Instant,
    /// Each session state told, in order.
    sessions: Vec<SessionState>,
    /// The held identities, as last told.
    held: Option<Vec<HeldIdentity>>,
}

impl Client {
    fn new(device: &HostStandIn) -> Self {
        let binding = device.binding();
        let roster = Roster::new(
            RosterConfig {
                client_kind: interweave_human_android_platform::CLIENT_KIND.to_owned(),
                endpoints: vec![human()],
                channels: Vec::new(),
                max_payload_bytes: MAX_PAYLOAD_BYTES,
                others: Vec::new(),
                default: Some(human()),
                aliases: BTreeMap::from([(human(), "human".to_owned())]),
            },
            HumanStore::open_in_memory(&human(), StoreOptions::default()).expect("a store"),
            move |_| (binding.clone(), binding.clone()),
            || 1_786_600_000_000,
            0,
        )
        .expect("a roster");
        Self {
            roster,
            since: Instant::now(),
            sessions: Vec::new(),
            held: None,
        }
    }

    fn now(&self) -> u64 {
        u64::try_from(self.since.elapsed().as_millis()).expect("in range")
    }

    fn take(&mut self, routed: Vec<(EndpointId, Vec<Update>)>) {
        for update in routed.into_iter().flat_map(|(_, u)| u) {
            if let Update::Client(ClientEvent::Session(state)) = update {
                self.sessions.push(state);
            }
        }
        if let Some(held) = self.roster.held_if_changed() {
            self.held = Some(held);
        }
    }

    /// One turn of the roster at the clock's now, as the facade loop
    /// turns it.
    async fn pump(&mut self) {
        let routed = self.roster.turn(self.now()).await;
        self.take(routed);
    }

    fn session(&self) -> Option<&SessionState> {
        self.sessions.last()
    }

    fn ready(&self) -> bool {
        matches!(self.session(), Some(SessionState::Ready { .. }))
    }

    fn refused(&self) -> bool {
        matches!(self.session(), Some(SessionState::Refused { .. }))
    }

    /// The re-open attempts counted so far.
    fn attempt(&self) -> u32 {
        match self.session() {
            Some(SessionState::Reconnecting { attempt, .. }) => *attempt,
            _ => 0,
        }
    }

    /// `human`'s row state, as last told.
    fn row(&self) -> Option<IdentityState> {
        self.held
            .as_ref()?
            .iter()
            .find(|h| h.key == IdentityKey::new(human().as_str()))
            .map(|h| h.state)
    }

    /// The line the view shows for `human`, as `ui-model` reads the held
    /// list last told: the composer's line and its Try again.
    fn line(&self) -> ComposerLine {
        let mut identities = Identities::new();
        identities
            .held_changed(self.held.clone().expect("the held list was told"))
            .expect("the model takes the held list");
        identities
            .composer(&IdentityKey::new(human().as_str()))
            .expect("human is held")
    }

    /// The person's Try again on `human`'s row.
    async fn try_again(&mut self) {
        let now = self.now();
        let routed = self
            .roster
            .execute(&human(), Command::Reopen, now)
            .await
            .expect("human is held");
        self.take(routed);
    }

    fn told(&self) -> String {
        format!("sessions {:?}, row {:?}", self.sessions, self.row())
    }

    async fn close(mut self) {
        self.roster.close().await;
    }
}

/// Fails the case once [`PATIENCE`] has passed, showing what was told.
struct Wait {
    what: &'static str,
    until: Instant,
}

impl Wait {
    fn on(what: &'static str) -> Self {
        Self {
            what,
            until: Instant::now() + PATIENCE,
        }
    }

    fn check(&self, client: &Client) {
        assert!(
            Instant::now() < self.until,
            "{} not within {PATIENCE:?}: {}",
            self.what,
            client.told()
        );
    }
}

/// Until `done`, looking on the runtime's side at each look that no
/// lease is held, and at the client that it is not ready.
async fn no_lease_until(
    client: &mut Client,
    device: &HostStandIn,
    what: &'static str,
    done: impl Fn(&Client) -> bool,
) {
    let wait = Wait::on(what);
    loop {
        client.pump().await;
        assert!(
            !leased(device).await,
            "no lease while {what}: {}",
            client.told()
        );
        assert!(!client.ready(), "not ready while {what}: {}", client.told());
        if done(client) {
            return;
        }
        wait.check(client);
        tokio::time::sleep(LOOK).await;
    }
}

/// Until the client's assertion reaches the held publish, looking on the
/// runtime's side at each look that no lease is held meanwhile.
async fn no_lease_until_reached(client: &mut Client, device: &HostStandIn, hold: &mut PublishHold) {
    let wait = Wait::on("the assertion reaches its publish");
    loop {
        client.pump().await;
        assert!(
            !leased(device).await,
            "no lease before the assertion reached its publish: {}",
            client.told()
        );
        if let Ok(reached) = tokio::time::timeout(LOOK, hold.reached()).await {
            reached.expect("the hold is taken");
            return;
        }
        wait.check(client);
    }
}

/// Until the client is ready and the runtime holds its lease, `human`
/// unadvertised in force.
async fn leased_at_last(client: &mut Client, device: &HostStandIn) {
    let wait = Wait::on("the lease");
    loop {
        client.pump().await;
        if client.ready() && leased(device).await {
            break;
        }
        wait.check(client);
        tokio::time::sleep(LOOK).await;
    }
    assert_eq!(
        client.session(),
        Some(&SessionState::Ready {
            endpoint: Some(human())
        })
    );
    assert!(
        !advertised(device).await,
        "the assertion held: unadvertised in force"
    );
}

/// The failure of the assertion's publish: retried with no lease, the
/// row `Starting` and no notice owed, at least two attempts counted; the
/// CONTROL is the failure taken off, and the next attempt leases.
async fn retried_then_leased(client: &mut Client, device: &HostStandIn) {
    no_lease_until(client, device, "the publish fails", |c| c.attempt() >= 2).await;
    assert!(
        matches!(client.row(), Some(IdentityState::Starting { .. })),
        "still starting, not refused: {}",
        client.told()
    );
    assert!(
        advertised(device).await,
        "a publish not taken restores the authored value in force"
    );
    runtime(device).fail_publishes(0).await.expect("cleared");
    leased_at_last(client, device).await;
}

/// The hold of the assertion's publish: no lease until it is reached and
/// for [`HELD_FOR`] after, READ ON THE RUNTIME'S SIDE DURING THE HOLD,
/// the session `Reconnecting` with no attempt counted; released, the
/// lease.
async fn held_then_leased(client: &mut Client, device: &HostStandIn, mut hold: PublishHold) {
    no_lease_until_reached(client, device, &mut hold).await;
    let held_since = Instant::now();
    no_lease_until(client, device, "the publish is held", |_| {
        held_since.elapsed() >= HELD_FOR
    })
    .await;
    assert!(
        matches!(
            client.session(),
            Some(SessionState::Reconnecting { attempt: 0, .. })
        ),
        "waited for, not failed: {}",
        client.told()
    );
    hold.release();
    leased_at_last(client, device).await;
}

/// The failure of the assertion's overlay write: refused `NotHidden`,
/// no lease at any look, the row `NotHidden` with the line that says why
/// and Try again, and no re-open told after the refusal for
/// [`HELD_FOR`]; the authored value still in force. The CONTROL is the
/// fault cleared and the person's Try again: it leases.
async fn refused_then_try_again(client: &mut Client, device: &HostStandIn, what: &'static str) {
    no_lease_until(client, device, what, Client::refused).await;
    assert_eq!(
        client.session(),
        Some(&SessionState::Refused {
            problem: SessionProblem::NotHidden
        }),
        "{what}: {}",
        client.told()
    );
    let told = client.sessions.len();
    let since = Instant::now();
    no_lease_until(client, device, "the refusal stands", |_| {
        since.elapsed() >= HELD_FOR
    })
    .await;
    assert!(
        !client.sessions[told..]
            .iter()
            .any(|s| matches!(s, SessionState::Reconnecting { .. })),
        "{what}: no re-open after the refusal: {}",
        client.told()
    );
    assert!(client.refused(), "{what}: still refused: {}", client.told());
    assert_eq!(client.row(), Some(IdentityState::NotHidden), "{what}");
    let line = client.line();
    assert_eq!(
        line.line,
        Some(Said {
            text: UiText::IdentityNotHiddenOne,
            values: Vec::new()
        }),
        "{what}: the client's line says why"
    );
    assert_eq!(
        line.try_again,
        Some(TryAgainControl {
            text: UiText::TryAgain,
            enabled: true,
            progress: false
        }),
        "{what}: Try again is offered"
    );
    assert!(
        advertised(device).await,
        "{what}: the authored value stays in force"
    );

    runtime(device)
        .fail_overlay_writes(Vec::new())
        .await
        .expect("cleared");
    client.try_again().await;
    leased_at_last(client, device).await;
}

/// The stand-in leased once by a first client, which is closed; the host
/// stopped, the overlay's delta dropped, the host started again on the
/// same profile directory, and `arm` run on the restarted runtime before
/// the Service's next client is composed. The premise is checked, not
/// assumed: the first lease wrote the delta, and the restarted runtime
/// reads `human` advertised, so the next client's assertion is a change
/// again.
async fn restarted<T>(arm: impl AsyncFnOnce(&ComposedRuntime) -> T) -> (HostStandIn, Client, T) {
    let mut device = device();
    let mut first = Client::new(&device);
    leased_at_last(&mut first, &device).await;
    first.close().await;
    device.stop();
    drop_the_delta(&device);
    device.restart();
    assert!(
        advertised(&device).await,
        "the restart composed the authored value: the delta was dropped"
    );
    let armed = arm(runtime(&device)).await;
    let client = Client::new(&device);
    (device, client, armed)
}

/// The publish of the assertion made to fail at the first lease, the
/// runtime not taking it: no lease while every attempt fails, the client
/// retrying on its timer with no notice owed; the failure taken off, the
/// next attempt leases. Mutation: the assertion removed from the
/// client's acquisition (`tick_session`): the lease is taken at once.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_publish_not_taken_at_the_first_lease_is_retried_with_no_lease() {
    let mut device = device();
    runtime(&device)
        .fail_publishes(usize::MAX)
        .await
        .expect("armed");
    let mut client = Client::new(&device);
    retried_then_leased(&mut client, &device).await;
    client.close().await;
    device.stop();
}

/// The publish of the assertion held at the first lease: no lease while
/// it is held, read on the runtime's side during the hold; released, the
/// lease. Mutation: as above.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_publish_held_at_the_first_lease_is_waited_for_with_no_lease_until_released() {
    let mut device = device();
    let hold = runtime(&device)
        .hold_next_endpoint_publish()
        .await
        .expect("armed");
    let mut client = Client::new(&device);
    held_then_leased(&mut client, &device, hold).await;
    client.close().await;
    device.stop();
}

/// The overlay write of the assertion made to fail at the first lease,
/// one fault of each kind: answered `Internal`, so the client is refused
/// `NotHidden` with its line and Try again, no lease at any look and
/// nothing asked again on a timer. Mutations: as above; and
/// `classify_assertion` mapping `Internal` to a retry (the timer asks
/// again, the one fault spent, and the lease is read on the runtime's
/// side).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_failed_overlay_write_at_the_first_lease_is_refused_with_its_line_and_not_retried() {
    for (fault, what) in [
        (
            OverlayFault::BeforeRename,
            "the overlay write fails before its rename",
        ),
        (
            OverlayFault::AfterRename,
            "the overlay write fails after its rename",
        ),
    ] {
        let mut device = device();
        runtime(&device)
            .fail_overlay_writes(vec![fault])
            .await
            .expect("armed");
        let mut client = Client::new(&device);
        refused_then_try_again(&mut client, &device, what).await;
        client.close().await;
        device.stop();
    }
}

/// [`a_publish_not_taken_at_the_first_lease_is_retried_with_no_lease`]
/// at the re-lease after a restart, the overlay's delta dropped in
/// between. Mutation: as there.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_publish_not_taken_at_the_re_lease_after_a_restart_is_retried_with_no_lease() {
    let (mut device, mut client, ()) = restarted(async |runtime| {
        runtime.fail_publishes(usize::MAX).await.expect("armed");
    })
    .await;
    retried_then_leased(&mut client, &device).await;
    client.close().await;
    device.stop();
}

/// [`a_publish_held_at_the_first_lease_is_waited_for_with_no_lease_until_released`]
/// at the re-lease after a restart, the overlay's delta dropped in
/// between. Mutation: as there.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_publish_held_at_the_re_lease_after_a_restart_is_waited_for_with_no_lease_until_released()
{
    let (mut device, mut client, hold) =
        restarted(async |runtime| runtime.hold_next_endpoint_publish().await.expect("armed")).await;
    held_then_leased(&mut client, &device, hold).await;
    client.close().await;
    device.stop();
}

/// [`a_failed_overlay_write_at_the_first_lease_is_refused_with_its_line_and_not_retried`]
/// at the re-lease after a restart, the overlay's delta dropped in
/// between. Mutations: as there.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_failed_overlay_write_at_the_re_lease_after_a_restart_is_refused_with_its_line_and_not_retried()
 {
    for (fault, what) in [
        (
            OverlayFault::BeforeRename,
            "the restarted runtime's overlay write fails before its rename",
        ),
        (
            OverlayFault::AfterRename,
            "the restarted runtime's overlay write fails after its rename",
        ),
    ] {
        let (mut device, mut client, ()) = restarted(async |runtime| {
            runtime
                .fail_overlay_writes(vec![fault])
                .await
                .expect("armed");
        })
        .await;
        refused_then_try_again(&mut client, &device, what).await;
        client.close().await;
        device.stop();
    }
}

/// THE DELTA ON AN EXISTING ANDROID PROFILE (plan §30, ADR-0028 A
/// 2026-10-21): `human` authored advertised, the client's first lease
/// turns it off by the `advertise` delta in the endpoint overlay under
/// the app data directory -- the overlay naming `human` unadvertised, and
/// `config.yaml` unrewritten, byte for byte -- and the delta outlives a
/// restart: with no client asserting, the restarted runtime composes
/// `human` unadvertised from it. The CONTROL is the same restart with the
/// delta dropped: advertised, as authored. Mutations: the assertion
/// removed from the client (no delta, the overlay absent); the runtime's
/// set made in memory without its overlay write (unadvertised before the
/// restart, advertised after it).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_delta_on_an_existing_profile_turns_human_off_in_the_overlay_and_leaves_config_yaml() {
    let mut device = device();
    let paths = paths(&device);
    let authored = std::fs::read(paths.config_file()).expect("config.yaml");
    let overlay_file = EndpointOverlay::path_for(&paths);
    assert!(!overlay_file.exists(), "no overlay before the client");
    assert!(advertised(&device).await, "as authored before the client");

    let mut client = Client::new(&device);
    leased_at_last(&mut client, &device).await;
    client.close().await;
    device.stop();

    let profile = ProfileConfig::load(&paths).expect("the profile");
    let (overlay, _) =
        EndpointOverlay::read_within(&overlay_file, &profile.endpoints, paths.boundary())
            .expect("the endpoint overlay reads");
    let composed = overlay.apply(&profile.endpoints);
    let entry = composed
        .entries
        .iter()
        .find(|e| e.id == human())
        .expect("human is composed");
    assert!(!entry.advertise, "the overlay turns human off");
    assert_eq!(
        std::fs::read(paths.config_file()).expect("config.yaml"),
        authored,
        "config.yaml unrewritten"
    );

    device.restart();
    assert!(
        !advertised(&device).await,
        "the delta outlives the restart, with no client asserting"
    );
    device.stop();

    drop_the_delta(&device);
    device.restart();
    assert!(
        advertised(&device).await,
        "the control: the delta dropped, human is advertised as authored"
    );
    device.stop();
}
