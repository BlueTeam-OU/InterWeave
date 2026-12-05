// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! What the command line needs before a verb runs: the profile's paths,
//! the endpoints a human client may lease and its channels, by the rule
//! the desktop client uses (`interweave_human_app_core::leasable_endpoints`);
//! the identities the profile holds, as the desktop holds them, for
//! `identities list` ([`held`]); the instance lock, so this client and the
//! desktop one never hold the store at once; and the store, opened or
//! refused by class. `identities list` also reads the store's pending-add
//! record, through a read-only read that takes no lock
//! (`interweave_human_store::at_rest::pending_adds_read_only`).

use std::path::PathBuf;
use std::time::Duration;

use interweave_human_app_core::{IdentityRefused, held_list, leasable_endpoints, resolve_identity};
use interweave_human_store::key_custody::{FilesystemCustody, KeyCipher};
use interweave_human_store::{HumanStore, STORE_FILE, StoreError, StoreOptions};
use interweave_profile_config::{
    EndpointSelector, HumanClientLock, PersistError, ProfileConfig, ProfilePaths, XdgRoots,
};
use interweave_transport_api::{ChannelId, EndpointId};

use crate::{Failure, output};

/// The client kind this client leases under: the human client's, the
/// same as the desktop's, since the profile's endpoints allow that kind.
pub(crate) use interweave_human_app_core::CLIENT_KIND;

/// A resolved profile.
#[derive(Debug, Clone)]
pub(crate) struct Profile {
    /// Its paths.
    pub(crate) paths: ProfilePaths,
    /// The endpoints this client may lease, in the file's order: every
    /// entry that allows the `human-client` kind, whatever `enabled` says
    /// (the daemon's effective state decides at open), or the one
    /// `--endpoint` names ([`narrow`]). The first is the identity a run
    /// speaks as: the one its session leases, whose rows its store reads
    /// and writes ([`open_store`]).
    pub(crate) endpoints: Vec<EndpointId>,
    /// The first of the endpoints above as the file lists them, kept when
    /// `--endpoint` narrows `endpoints` to the one a command speaks as: the
    /// store opens as it, and schema v14 gives it to every row an older
    /// store holds (STATE.md §Migrations; the desktop opens as the same one).
    /// Never the identity a run speaks as for that alone.
    pub(crate) store_identity: EndpointId,
    /// The channels it joins.
    pub(crate) channels: Vec<ChannelId>,
    /// The daemon's data socket.
    pub(crate) data_socket: PathBuf,
    /// The daemon's admin socket.
    pub(crate) admin_socket: PathBuf,
    /// The profile document, which an alias resolves over.
    pub(crate) config: ProfileConfig,
}

/// An invalid profile NAME is said without the name: it is argv.
fn paths_refusal(e: &PersistError) -> Failure {
    match e {
        PersistError::InvalidProfileName { .. } => {
            Failure::Refused("the profile name is not a valid one".to_owned())
        }
        other => Failure::Refused(format!("the profile's paths: {other}")),
    }
}

/// Resolve `profile`'s paths, endpoints and channels. Nothing is created.
///
/// # Errors
/// [`Failure::Refused`] naming the step that refused.
pub(crate) fn resolve(profile: &str) -> Result<Profile, Failure> {
    let roots =
        XdgRoots::from_env().map_err(|e| Failure::Refused(format!("the XDG directories: {e}")))?;
    resolve_in(profile, &roots)
}

/// [`resolve`] under `roots`.
fn resolve_in(profile: &str, roots: &XdgRoots) -> Result<Profile, Failure> {
    let paths = ProfilePaths::resolve(profile, roots).map_err(|e| paths_refusal(&e))?;
    if !paths.roles_are_distinct() {
        return Err(Failure::Refused(
            "the profile's configuration, state and runtime directories overlap".to_owned(),
        ));
    }
    // The document alone: a client holds no endpoint key, so it reads
    // nothing under `endpoint-keys/` (ENDPOINTS.md, an alias is resolved
    // by the client, A 2026-11-21); a key's header is the daemon's load.
    let config = ProfileConfig::load_document(&paths)
        .map_err(|e| Failure::Refused(format!("the profile's configuration: {e}")))?;
    let endpoints = leasable_endpoints(&config);
    let Some(store_identity) = endpoints.first().cloned() else {
        return Err(Failure::Refused(format!(
            "profile {:?} configures no endpoint a human client may use",
            paths.profile()
        )));
    };
    let socket = |e: PersistError| Failure::Refused(format!("the daemon's socket paths: {e}"));
    Ok(Profile {
        endpoints,
        store_identity,
        channels: config.channels.desired.clone(),
        data_socket: paths.data_socket().map_err(socket)?,
        admin_socket: paths.admin_socket().map_err(socket)?,
        paths,
        config,
    })
}

/// The id of the identity `selector` names in `profile`: what a session
/// claims and an admin call carries, never the alias
/// (`interweave_human_app_core::resolve_identity`). It resolves within
/// the identities the profile holds ([`held`]): the first authored entry
/// admitting this client kind and the entries the endpoint overlay added
/// for it (plan §30's note of 2026-11-25, its fourth bullet). A later
/// entry `config.yaml` authors for this client kind is a route and no
/// identity (`human-client-ui.md` §13), refused with a sentence of its own
/// by alias and by id
/// (`a_later_authored_entry_is_refused_by_alias_and_by_id_as_no_identity`).
/// An id the overlay added resolves as its alias does
/// (`an_added_identity_resolves_by_its_id_as_by_its_alias`), though
/// `resolve_identity` judges an id against `config.yaml` alone.
///
/// # Errors
/// [`Failure::Refused`] naming what was given and why it names no
/// identity of this client.
pub(crate) fn identity(
    profile: &Profile,
    selector: &EndpointSelector,
) -> Result<EndpointId, Failure> {
    match named(profile, selector)? {
        Named::Identity(id) => Ok(id),
        Named::UnknownId(_, refusal) => Err(refusal),
    }
}

/// What [`named`] made of a selector.
#[derive(Debug)]
pub(crate) enum Named {
    /// One of the identities the profile holds, as [`identity`] gives it.
    Identity(EndpointId),
    /// An id that neither `config.yaml` nor the endpoint overlay names,
    /// beside the refusal [`identity`] gives it: what `identities remove`
    /// asks the pending-add records about (`crate::identities::removable`).
    UnknownId(EndpointId, Failure),
}

/// [`identity`], with an id it refuses as unknown told apart from every
/// other refusal: an alias it does not know, a later authored entry and
/// an overlay that does not read stay errors.
///
/// # Errors
/// As [`identity`], but for an unknown id.
pub(crate) fn named(profile: &Profile, selector: &EndpointSelector) -> Result<Named, Failure> {
    let refused = |e: IdentityRefused| {
        Failure::Refused(match e {
            // The overlay's own text may carry a path: its class is enough
            // to look at the file.
            IdentityRefused::Overlay(_) => format!(
                "{:?} is an alias, and the profile's endpoint overlay could not be read",
                selector.to_string()
            ),
            other => other.to_string(),
        })
    };
    let id = match resolve_identity(&profile.paths, &profile.config, selector) {
        Ok(id) => id,
        Err(e @ IdentityRefused::Unknown(_)) => match selector {
            EndpointSelector::Id(id) if held(profile)?.contains(id) => {
                return Ok(Named::Identity(id.clone()));
            }
            EndpointSelector::Id(id) => return Ok(Named::UnknownId(id.clone(), refused(e))),
            EndpointSelector::Alias(_) => return Err(refused(e)),
        },
        Err(e) => return Err(refused(e)),
    };
    // The first identity needs no overlay read.
    if id == profile.store_identity || held(profile)?.contains(&id) {
        return Ok(Named::Identity(id));
    }
    Err(Failure::Refused(format!(
        "{:?} is an endpoint configured in config.yaml for a human client, and no identity \
         of this client: its identities are the profile's first human endpoint and the \
         ones this client added",
        selector.to_string()
    )))
}

/// The identities `identities list` prints, in their order: the profile's
/// first identity, then every entry the endpoint overlay added for this
/// client kind, as the desktop holds them
/// (`interweave_human_app_core::held_list`). A later entry `config.yaml`
/// authors for this client kind is a route and no identity (§13), so it
/// is not among them (`a_later_authored_human_entry_is_not_listed`), and
/// no verb names it ([`identity`]).
///
/// # Errors
/// [`Failure::Refused`] naming the endpoint overlay when it is there and
/// does not read: never read as "no added identity"
/// (`an_overlay_that_does_not_read_refuses_the_list_by_name`).
pub(crate) fn held(profile: &Profile) -> Result<Vec<EndpointId>, Failure> {
    held_list(&profile.paths, &profile.config)
        .map(|list| list.held.into_iter().map(|entry| entry.endpoint).collect())
        // The overlay's own text may carry a path: its class is enough to
        // look at the file, as for an alias (`identity`).
        .map_err(|_| {
            Failure::Refused(
                "the profile's endpoint overlay could not be read, so which identities \
                 the profile holds is not known"
                    .to_owned(),
            )
        })
}

/// `--endpoint`: one of the identities the profile holds ([`identity`]),
/// by its alias or its id, is the one a run speaks as, in place of the
/// first: the only one its session leases and its store's scope. No
/// endpoint is made here (G2; ENDPOINTS.md, configured only).
///
/// # Errors
/// As [`identity`].
pub(crate) fn narrow(profile: &mut Profile, selector: &EndpointSelector) -> Result<(), Failure> {
    let id = identity(profile, selector)?;
    speak_as(profile, id);
    Ok(())
}

/// Make `id` the one identity a run speaks as. The configuration's
/// channels (`channels.desired`) go with the first identity alone
/// (STATE.md, an identity's joined channels: an added identity joins its
/// rows alone and nothing of `channels.desired`), so a run that speaks as
/// any other identity is given none
/// (`a_run_speaking_as_an_added_identity_joins_none_of_the_configured_channels`).
pub(crate) fn speak_as(profile: &mut Profile, id: EndpointId) {
    if id != profile.store_identity {
        profile.channels.clear();
    }
    profile.endpoints = vec![id];
}

/// Take the human client's instance lock, at once: a second client of the
/// store -- this one again, or the desktop -- is refused, never waited on.
///
/// # Errors
/// [`Failure::Locked`] when another client holds it, else
/// [`Failure::Refused`].
pub(crate) fn lock(profile: &Profile) -> Result<HumanClientLock, Failure> {
    HumanClientLock::acquire(&profile.paths, Duration::ZERO).map_err(|e| match e {
        PersistError::InstanceLocked { .. } => Failure::Locked(format!(
            "another client holds profile {:?}'s message store; close it and try again",
            profile.paths.profile()
        )),
        other => Failure::Refused(format!("the instance lock: {other}")),
    })
}

/// Why the store did not open, by what a person can do about it: the
/// desktop's classes (`apps/human-desktop/src/startup.rs`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Blocked {
    /// Its files or its key cannot be read by this build: recovery, where
    /// discard and recreate is offered (ADR-0060 decision 6).
    Recovery,
    /// It or its directory is not private to this user.
    NotPrivate,
    /// It could not be opened now.
    Unavailable,
}

impl Blocked {
    /// Its token, as `store health` prints it.
    pub(crate) const fn token(self) -> &'static str {
        match self {
            Self::Recovery => "needs-recovery",
            Self::NotPrivate => "not-private",
            Self::Unavailable => "unavailable",
        }
    }
}

/// Open the store, under the lock the caller holds, by the desktop's
/// classes. Nothing here touches the file but the store's open, which
/// leaves a file needing recovery where it was
/// (`crates/human/store/tests/storage_failure.rs`,
/// `a_migration_that_fails_part_way_leaves_the_file_at_its_old_version_with_every_row`).
///
/// It opens as the profile's first identity, the migration's target, and
/// speaks as the one the run leases ([`Profile::endpoints`]' first): the
/// client leases the identity its store speaks as, so a run with
/// `--endpoint` sends that identity's pending rows and commits what it
/// receives under it, never the first's
/// (`a_run_with_endpoint_and_a_plain_run_see_each_others_rows_never`).
///
/// # Errors
/// [`Failure::Store`] saying which.
pub(crate) fn open_store(profile: &Profile) -> Result<HumanStore, Failure> {
    // The store key at the v1 desktop's custody (ADR-0060 decision 3), as
    // the desktop's: a filesystem custody reports no invalidation.
    let store = open_store_at(&profile.paths, &profile.store_identity, &FilesystemCustody)
        .map_err(|(_, failure)| failure)?;
    let speaking = profile
        .endpoints
        .first()
        .unwrap_or(&profile.store_identity)
        .clone();
    Ok(store.speaking_as(speaking))
}

/// Refuse a run that speaks as an id a pending-add record names, before
/// any socket opens (ADR-0061 decision 7: the client "opens no data session
/// and holds no lease for an id a record names and so admits nothing to its
/// store under it"). `--endpoint` resolves any identity the profile
/// holds, an added one included, and a record's id is one the daemon may
/// already hold, so without this a data verb would lease it and write
/// rows under it. Exit 1, as any other
/// refused identity.
///
/// # Errors
/// [`Failure::Store`] when the records cannot be read, else
/// [`Failure::Refused`] naming the identity by its endpoint id.
pub(crate) fn refuse_pending_add(profile: &Profile, store: &HumanStore) -> Result<(), Failure> {
    let Some(speaking) = profile.endpoints.first() else {
        return Ok(());
    };
    refuse_recorded(store, speaking)
}

/// Refuse `speaking`, an id a pending-add record names: what
/// [`refuse_pending_add`] asks of a data verb, and `identities remove`
/// without `--confirm remove` of the id it names, a run that settles
/// nothing and opens no socket: so an id admitted only by its record
/// (`crate::identities::Target::Recorded`) is always refused here
/// (`an_unconfirmed_remove_of_an_id_only_a_record_names_settles_nothing`
/// in `tests/process.rs`). With `--confirm remove` the settle runs first and
/// decides (`crate::identities::remove`).
///
/// # Errors
/// As [`refuse_pending_add`].
pub(crate) fn refuse_recorded(store: &HumanStore, speaking: &EndpointId) -> Result<(), Failure> {
    let records = store.pending_adds().map_err(|e| {
        Failure::Store(format!(
            "the message store's pending adds could not be read: {}",
            output::one_line(&e.to_string())
        ))
    })?;
    if records.contains(speaking) {
        return Err(Failure::Refused(format!(
            "identity {id} is still being added, so this client cannot act as that \
             identity; another identities create, or the desktop client's start, \
             completes or undoes that add, as does identities remove {id} --confirm \
             remove, which then removes it if it was made",
            id = speaking.as_str()
        )));
    }
    Ok(())
}

/// [`open_store`] under `cipher`, as `identity`, with the class it was
/// refused by.
///
/// # Errors
/// The class, and [`Failure::Store`] saying it.
pub(crate) fn open_store_at(
    paths: &ProfilePaths,
    identity: &EndpointId,
    cipher: &dyn KeyCipher,
) -> Result<HumanStore, (Blocked, Failure)> {
    let path = paths.human_dir().join(STORE_FILE);
    HumanStore::open_profile(paths, cipher, identity, StoreOptions::default()).map_err(|error| {
        if error.needs_recovery() || matches!(error, StoreError::KeyInvalidated) {
            (
                Blocked::Recovery,
                Failure::Store(format!(
                    "the message store at {} cannot be read by this version and needs \
                     recovery; it was not renamed, moved or deleted (see store discard)",
                    output::one_line(&path.display().to_string())
                )),
            )
        } else if matches!(
            error,
            StoreError::NotAFile { .. }
                | StoreError::PermissionsTooOpen { .. }
                | StoreError::DirectoryNotPrivate { .. }
        ) {
            (
                Blocked::NotPrivate,
                Failure::Store(format!(
                    "the message store at {} or its directory is not private to this user; \
                     refusing to use it: {}",
                    output::one_line(&path.display().to_string()),
                    output::one_line(&error.to_string())
                )),
            )
        } else {
            (
                Blocked::Unavailable,
                Failure::Store(format!(
                    "the message store at {} could not be opened now: {}",
                    output::one_line(&path.display().to_string()),
                    output::one_line(&error.to_string())
                )),
            )
        }
    })
}

#[cfg(test)]
pub(crate) mod tests {
    #![allow(clippy::expect_used)]

    use std::os::unix::fs::{DirBuilderExt as _, PermissionsExt as _};

    use interweave_profile_config::endpoint_key;
    use interweave_test_support::endpoint_keys::endpoint_id;

    use super::*;

    const PROFILE: &str = "p";

    /// A profile named [`PROFILE`] under private roots in `dir`, its one
    /// entry `human` by key.
    fn profile_in(dir: &std::path::Path) -> XdgRoots {
        profile_with(dir, &[])
    }

    /// As [`profile_in`], with a further human entry for each alias in
    /// `more`, by key.
    fn profile_with(dir: &std::path::Path, more: &[&str]) -> XdgRoots {
        for sub in ["config", "data", "state", "cache", "run"] {
            std::fs::DirBuilder::new()
                .mode(0o700)
                .create(dir.join(sub))
                .expect("an xdg dir");
        }
        let roots = XdgRoots {
            config_home: dir.join("config"),
            data_home: dir.join("data"),
            state_home: dir.join("state"),
            cache_home: dir.join("cache"),
            runtime_dir: Some(dir.join("run")),
        };
        let paths = ProfilePaths::resolve(PROFILE, &roots).expect("paths");
        let file = paths.config_file();
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(file.parent().expect("a parent"))
            .expect("the config dir");
        let text = format!(
            "schema_version: 2
runtime: {{ deployment: daemon-ipc }}
profile: {{ name: {PROFILE} }}
transport:
  backend: libp2p
  listen: {{ addresses: [\"/ip4/127.0.0.1/tcp/0\"] }}
identity: {{ algorithm: ed25519 }}
trust: {{ policy: static-allowlist, allowed_peers: [] }}
endpoints:
  registration_policy: configured-only
  default_direct_endpoint: human
  entries:
    - {{ key: {human}.key, alias: human, enabled: true, advertise: false, allowed_client_kinds: [human-client], inbound: inherit_profile_trust, outbound: inherit_profile_trust }}
{more}ipc: {{ enabled: true, socket_layout: split-data-admin }}
channels: {{ desired: [] }}
",
            human = endpoint_id("human").as_str(),
            more = more.iter().fold(String::new(), |mut out, alias| {
                use std::fmt::Write as _;
                let _ = writeln!(
                    out,
                    "    - {{ key: {}.key, alias: {alias}, enabled: true, advertise: false, \
                     allowed_client_kinds: [human-client], inbound: inherit_profile_trust, \
                     outbound: inherit_profile_trust }}",
                    endpoint_id(alias).as_str()
                );
                out
            }),
        );
        std::fs::write(&file, text).expect("config");
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).expect("a mode");
        roots
    }

    /// The command line reads the profile document alone, nothing under
    /// `endpoint-keys/` (ENDPOINTS.md, an alias is resolved by the client,
    /// A 2026-11-21): a key file whose header derives another id, which the
    /// daemon's load refuses, does not stop it, and the alias resolves to
    /// the entry's id. The control: `load` refuses the same profile.
    /// Mutation: `resolve_in` back on `ProfileConfig::load`.
    #[test]
    fn a_key_file_only_the_daemon_reads_does_not_stop_the_command_line() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o700))
            .expect("private");
        let roots = profile_in(dir.path());
        let paths = ProfilePaths::resolve(PROFILE, &roots).expect("paths");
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
        let profile = resolve_in(PROFILE, &roots).expect("resolves");
        assert_eq!(profile.endpoints, [endpoint_id("human")]);
        let alias = EndpointSelector::parse("human").expect("an alias");
        assert_eq!(
            identity(&profile, &alias).expect("resolves"),
            endpoint_id("human")
        );
    }

    /// A run with `--endpoint` and a plain run each see their own identity's
    /// rows and never the other's (R16-F1): the store opens as the first
    /// identity and speaks as the one the run leases, so a `listen
    /// --endpoint spare` commits what it receives, and leaves what it sends
    /// pending, under `spare`, none of which a plain run lists; and a plain
    /// run's pending send is not listed by a run with `--endpoint`. The
    /// client is composed as `main`'s facade composes it, over the fake
    /// pair. Mutation: `open_store` without its `speaking_as`.
    #[tokio::test]
    async fn a_run_with_endpoint_and_a_plain_run_see_each_others_rows_never() {
        use interweave_human_chat_protocol::{HumanChatV2, MessageKind};
        use interweave_human_store::{AppMessageId, NewOutbound, OutboundDestination};
        use interweave_human_transport_client::{
            ClientConfig, Destination, SessionState, TransportClient,
        };
        use interweave_local_client_api::{
            DataCapability, DataSessionBinding, DataSessionPort, SessionRequest,
        };
        use interweave_local_client_fake::{FakeConfig, FakeEndpoint, FakeNetwork};
        use interweave_profile_identity::ProfileIdentity;
        use interweave_transport_api::{
            DirectDestination, MediaType, MessageId, Payload, TransportError,
        };

        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o700))
            .expect("private");
        let roots = profile_in(dir.path());
        let plain = resolve_in(PROFILE, &roots).expect("resolves");
        add_identity(&plain, "spare");
        assert_eq!(plain.endpoints, [endpoint_id("human")]);
        let mut narrowed = plain.clone();
        narrow(
            &mut narrowed,
            &EndpointSelector::parse("spare").expect("an alias"),
        )
        .expect("narrowed");
        assert_eq!(narrowed.endpoints, [endpoint_id("spare")]);

        let node = |endpoints: Vec<FakeEndpoint>| FakeConfig {
            peer: ProfileIdentity::generate()
                .transport_identity()
                .expect("peer id"),
            endpoints,
            default_endpoint: Some(endpoint_id("remote")),
            queue_bound: 16,
        };
        let (a, b) = FakeNetwork::pair(
            node(vec![FakeEndpoint::open(endpoint_id("remote"), false)]),
            node(vec![
                FakeEndpoint::open(endpoint_id("human"), false),
                FakeEndpoint::open(endpoint_id("spare"), false),
            ]),
        );
        let envelope = |text: &str, n: u128| HumanChatV2 {
            v: 2,
            kind: MessageKind::Text,
            app_message_id: format!("{n:032x}"),
            text: text.to_owned(),
            reply_to: None,
            sent_at_ms: None,
            from_endpoint: None,
        };

        // `listen --endpoint spare`: what it receives, and a send left
        // pending.
        {
            let mut listen = TransportClient::for_command_line(
                b.clone(),
                b.clone(),
                open_store(&narrowed).expect("store"),
                ClientConfig {
                    client_kind: CLIENT_KIND.to_owned(),
                    endpoints: narrowed.endpoints.clone(),
                    channels: Vec::new(),
                    max_payload_bytes: 49_152,
                },
                Box::new(|| 1),
                0,
            )
            .expect("facade");
            listen.tick(0).await;
            assert_eq!(
                listen.session_state(),
                &SessionState::Ready {
                    endpoint: Some(endpoint_id("spare"))
                }
            );
            let from = a
                .open(
                    SessionRequest::new(
                        "raw",
                        Some(endpoint_id("remote")),
                        [DataCapability::Commands, DataCapability::Events],
                    )
                    .expect("bounds"),
                )
                .await
                .expect("opens");
            from.send_direct(
                DirectDestination {
                    peer: b.peer().clone(),
                    endpoint: Some(endpoint_id("spare")),
                },
                MessageId::from_bytes([7; 16]),
                Payload::at_ceiling(
                    Some(
                        MediaType::parse("application/vnd.interweave-human-chat+json;v=2")
                            .expect("valid"),
                    ),
                    serde_json::to_vec(&envelope("to the spare", 1)).expect("json"),
                )
                .expect("fits"),
            )
            .await
            .expect("accepted");
            assert_eq!(listen.drain(16, 1).await.len(), 1, "received");
            b.inject_send(TransportError::Timeout);
            listen
                .send(
                    Destination::Direct {
                        peer: a.peer().clone(),
                        endpoint: None,
                    },
                    &envelope("left pending", 2),
                    1,
                )
                .await
                .expect("committed");
            listen.tick(2).await;
            assert_eq!(
                listen.store_mut().pending_outbound().expect("read").len(),
                1
            );
            listen.close().await;
        }

        // A plain run lists none of it.
        {
            let mut store = open_store(&plain).expect("plain");
            assert!(
                store.unread_inbound().expect("read").is_empty(),
                "the spare's message is not the first's"
            );
            assert!(
                store.pending_outbound().expect("read").is_empty(),
                "the spare's pending send is not the first's"
            );
            // And the reverse: the plain run's own send, left pending.
            store
                .commit_pending_outbound(&NewOutbound {
                    app_message_id: AppMessageId::parse(format!("{:032x}", 3)).expect("an id"),
                    transport_message_id: MessageId::from_bytes([9; 16]),
                    destination: OutboundDestination::Direct(DirectDestination::to_default(
                        a.peer().clone(),
                    )),
                    media_type: None,
                    payload: serde_json::to_vec(&envelope("the first's", 3)).expect("json"),
                    created_at: 3,
                })
                .expect("committed");
        }
        let spare = open_store(&narrowed).expect("narrowed again");
        assert_eq!(spare.unread_inbound().expect("read").len(), 1, "its own");
        let pending: Vec<_> = spare
            .pending_outbound()
            .expect("read")
            .into_iter()
            .map(|r| r.app_message_id.as_str().to_owned())
            .collect();
        assert_eq!(
            pending,
            [format!("{:032x}", 2)],
            "the spare's send alone, not the plain run's"
        );
    }

    /// A private temporary directory holding a profile with the further
    /// authored human entries `more`, resolved.
    pub(crate) fn resolved(more: &[&str]) -> (tempfile::TempDir, Profile) {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o700))
            .expect("private");
        let roots = profile_with(dir.path(), more);
        let profile = resolve_in(PROFILE, &roots).expect("resolves");
        (dir, profile)
    }

    /// `text` as the profile's endpoint overlay, owner-only.
    fn write_overlay(profile: &Profile, text: &str) {
        let file =
            interweave_profile_config::endpoint_overlay::EndpointOverlay::path_for(&profile.paths);
        let state = file.parent().expect("a state dir");
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(state)
            .expect("the state dir");
        std::fs::write(&file, text).expect("the overlay");
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o600)).expect("a mode");
    }

    /// The overlay adds `alias`'s entry for this client kind, by its
    /// test-only key, as the daemon's add writes it.
    pub(crate) fn add_identity(profile: &Profile, alias: &str) {
        let id = endpoint_id(alias);
        write_overlay(
            profile,
            &format!(
                r#"{{"enabled":{{}},"added":[{{"key":"{a}.key","alias":"{alias}","enabled":true,"advertise":false,"allowed_client_kinds":["human-client"]}}],"inbound":{{"{a}":[]}},"outbound":{{"{a}":[]}}}}"#,
                a = id.as_str(),
            ),
        );
    }

    /// The selector `text` names.
    fn selector(text: &str) -> EndpointSelector {
        EndpointSelector::parse(text).expect("a selector")
    }

    /// A later entry `config.yaml` authors for this client kind is no
    /// identity: named by its alias or by its id, by `--endpoint` or an
    /// identity verb, it is refused with the sentence that says so, the
    /// run's endpoints untouched; the first identity, the control, is
    /// not. Mutation: `identity` returning a resolved id with no held
    /// check -- `second` resolves.
    #[test]
    fn a_later_authored_entry_is_refused_by_alias_and_by_id_as_no_identity() {
        let (_dir, profile) = resolved(&["second"]);
        for text in ["second", endpoint_id("second").as_str()] {
            match identity(&profile, &selector(text)) {
                Err(Failure::Refused(why)) => assert!(
                    why.contains("configured in config.yaml")
                        && why.contains("no identity of this client")
                        && why.contains(text),
                    "{text}: {why}"
                ),
                other => panic!("{text}: refused as no identity: {other:?}"),
            }
            let mut narrowed = profile.clone();
            assert!(
                matches!(
                    narrow(&mut narrowed, &selector(text)),
                    Err(Failure::Refused(_))
                ),
                "{text}"
            );
            assert_eq!(narrowed.endpoints, profile.endpoints, "{text}: untouched");
        }
        for text in ["human", endpoint_id("human").as_str()] {
            assert_eq!(
                identity(&profile, &selector(text)).expect("the control"),
                endpoint_id("human"),
                "{text}"
            );
        }
    }

    /// The configuration's channels go with the first identity alone: a
    /// run narrowed to an added identity, by `--endpoint` or a rename,
    /// joins none of them; narrowed to the first, the control, it keeps
    /// them. Mutation: `speak_as` without its clear -- the added run
    /// keeps `general`.
    #[test]
    fn a_run_speaking_as_an_added_identity_joins_none_of_the_configured_channels() {
        let (_dir, mut profile) = resolved(&[]);
        add_identity(&profile, "added");
        let general = ChannelId::parse("general").expect("a channel");
        profile.channels = vec![general.clone()];
        let mut added = profile.clone();
        narrow(&mut added, &selector("added")).expect("an added identity");
        assert_eq!(added.endpoints, vec![endpoint_id("added")]);
        assert!(added.channels.is_empty(), "{:?}", added.channels);
        let mut first = profile.clone();
        narrow(&mut first, &selector("human")).expect("the first identity");
        assert_eq!(first.channels, vec![general]);
    }

    /// `identities remove` refuses the profile's first identity by alias
    /// and by id, saying it is never removed, and takes an added one; a
    /// later authored entry is refused as no identity. Mutation:
    /// `removable` without its first-identity check -- `human` is taken.
    #[test]
    fn the_first_identity_is_refused_by_name_as_never_removed() {
        use crate::identities::{Target, removable};
        let (_dir, profile) = resolved(&["second"]);
        add_identity(&profile, "added");
        let none = || Ok(Vec::new());
        for text in ["human", endpoint_id("human").as_str()] {
            match removable(&profile, &selector(text), none) {
                Err(Failure::Refused(why)) => assert!(why.contains("never removed"), "{why}"),
                other => panic!("{text}: {other:?}"),
            }
        }
        assert!(matches!(
            removable(&profile, &selector("added"), none),
            Ok(Target::Held(id)) if id == endpoint_id("added")
        ));
        assert!(matches!(
            removable(&profile, &selector("second"), none),
            Err(Failure::Refused(why)) if why.contains("no identity of this client")
        ));
    }

    /// An id the profile does not hold is admitted to `identities remove`
    /// only while a pending-add record names it, and then as
    /// `Target::Recorded`, never as a held identity; with no record it is
    /// refused as `identity` refuses it, and with records that cannot be
    /// read it is the store's failure (exit 5), never an unknown id. A
    /// record never admits an alias, a later authored entry or the first
    /// identity, and a held identity's records are not read.
    /// Mutations: `removable` admitting an unknown id with no record read
    /// -- the second case is admitted; refusing every unknown id -- the
    /// first is refused; an unread record refused as unknown -- the third
    /// fails.
    #[test]
    fn an_unknown_id_is_admitted_to_remove_only_by_a_record_naming_it() {
        use crate::identities::{Target, removable};
        let (_dir, profile) = resolved(&["second"]);
        add_identity(&profile, "added");
        let ghost = endpoint_id("ghost");
        let text = ghost.as_str().to_owned();
        let named = || Ok(vec![endpoint_id("ghost")]);
        assert!(matches!(
            removable(&profile, &selector(&text), named),
            Ok(Target::Recorded { id, .. }) if id == ghost
        ));
        let unknown = identity(&profile, &selector(&text)).expect_err("the control");
        match removable(&profile, &selector(&text), || {
            Ok(vec![endpoint_id("other")])
        }) {
            Err(Failure::Refused(why)) => assert_eq!(
                format!("{:?}", Failure::Refused(why)),
                format!("{unknown:?}"),
                "no record"
            ),
            other => panic!("no record: {other:?}"),
        }
        assert!(matches!(
            removable(&profile, &selector(&text), || Err(StoreError::Degraded)),
            Err(Failure::Store(why)) if why.contains("pending adds could not be read")
        ));
        let every = || {
            Ok(vec![
                endpoint_id("ghost"),
                endpoint_id("second"),
                endpoint_id("human"),
                endpoint_id("added"),
            ])
        };
        assert!(removable(&profile, &selector("ghost"), every).is_err());
        assert!(removable(&profile, &selector("second"), every).is_err());
        assert!(removable(&profile, &selector("human"), every).is_err());
        let unread = || -> Result<Vec<EndpointId>, StoreError> { panic!("read for a held id") };
        assert!(matches!(
            removable(&profile, &selector("added"), unread),
            Ok(Target::Held(_))
        ));
    }

    /// An entry the overlay added resolves by its id as by its alias,
    /// though the alias resolution reads the overlay and the id's does
    /// not. Mutation: the `Unknown` arm refusing every selector -- the id
    /// is refused.
    #[test]
    fn an_added_identity_resolves_by_its_id_as_by_its_alias() {
        let (_dir, profile) = resolved(&[]);
        add_identity(&profile, "added");
        for text in ["added", endpoint_id("added").as_str()] {
            assert_eq!(
                identity(&profile, &selector(text)).expect("resolves"),
                endpoint_id("added"),
                "{text}"
            );
        }
        // An id neither authored nor added stays unknown.
        assert!(matches!(
            identity(&profile, &selector(endpoint_id("nobody").as_str())),
            Err(Failure::Refused(_))
        ));
    }

    /// An entry the overlay added for this client is an identity the list
    /// prints, with no `--endpoint` naming it; one added for another
    /// client kind is not. Mutation: `held` walking `profile.endpoints` --
    /// `added` is missing.
    #[test]
    fn an_added_identity_is_listed_with_no_endpoint_flag() {
        let (_dir, profile) = resolved(&[]);
        let (added, bot) = (endpoint_id("added"), endpoint_id("bot"));
        write_overlay(
            &profile,
            &format!(
                r#"{{"enabled":{{}},"added":[{{"key":"{a}.key","alias":"added","enabled":true,"advertise":false,"allowed_client_kinds":["human-client"]}},{{"key":"{b}.key","alias":"bot","enabled":true,"advertise":false,"allowed_client_kinds":["claude-channel"]}}],"inbound":{{"{a}":[],"{b}":[]}},"outbound":{{"{a}":[],"{b}":[]}}}}"#,
                a = added.as_str(),
                b = bot.as_str(),
            ),
        );
        assert_eq!(profile.endpoints, [endpoint_id("human")], "the control");
        assert_eq!(held(&profile).expect("held"), [endpoint_id("human"), added]);
    }

    /// A second human entry `config.yaml` authors is a route, not an
    /// identity: the list does not print it, and no verb names it
    /// (`a_later_authored_entry_is_refused_by_alias_and_by_id_as_no_identity`).
    /// Mutation: `held` as `leasable_endpoints` -- `second` is printed.
    #[test]
    fn a_later_authored_human_entry_is_not_listed() {
        let (_dir, profile) = resolved(&["second"]);
        assert_eq!(
            profile.endpoints,
            [endpoint_id("human"), endpoint_id("second")],
            "the control: config.yaml authors it for this client kind"
        );
        assert_eq!(held(&profile).expect("held"), [endpoint_id("human")]);
    }

    /// An overlay that is there and does not read refuses the list by
    /// naming the overlay, never listing the first identity alone as if
    /// nothing were added; an absent one is no added identity. Mutation:
    /// a failed overlay read as the empty one -- `held` answers `Ok`.
    #[test]
    fn an_overlay_that_does_not_read_refuses_the_list_by_name() {
        let (_dir, profile) = resolved(&[]);
        assert_eq!(held(&profile).expect("no overlay"), [endpoint_id("human")]);
        write_overlay(&profile, "{ not json");
        match held(&profile) {
            Err(Failure::Refused(why)) => {
                assert!(why.contains("endpoint overlay could not be read"), "{why}");
            }
            other => panic!("refused by name: {other:?}"),
        }
    }
}
