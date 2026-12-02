// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! What the app needs before any window, and why it may not start: the
//! command line, the profile's paths and configuration, and the store.
//!
//! Every refusal here says what is wrong in words a person can act on,
//! and never carries message content (RETENTION.md §8: no shadow copy in
//! logs or error output).

use std::fmt;
use std::path::{Path, PathBuf};

use interweave_human_app_core::{HeldEntry, held_list, leasable_endpoints};
use interweave_human_store::key_custody::FilesystemCustody;
use interweave_human_store::{HumanStore, StoreError, StoreOptions};
use interweave_human_transport_client::budget_for;
use interweave_profile_config::endpoint_overlay::{EndpointOverlay, EndpointOverlayError};
use interweave_profile_config::{LoadError, PersistError, ProfileConfig, ProfilePaths, XdgRoots};
use interweave_transport_api::{ChannelId, EndpointId};

/// The client kind this app presents, and the one the profile must allow
/// on an endpoint for it to be one this client may lease: app-core's, the
/// rule the command-line client shares.
pub use interweave_human_app_core::CLIENT_KIND;

/// What the command line asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Launch {
    /// The profile whose daemon this client uses.
    pub profile: String,
    /// A page ceiling for the message store, when the person sets a
    /// quota: past it the store is full exactly as a full disk is, and the
    /// client degrades rather than accept unread content it cannot keep.
    pub store_max_pages: Option<u32>,
}

impl Launch {
    /// The store's options this launch asks for.
    #[must_use]
    pub fn store_options(&self) -> StoreOptions {
        StoreOptions {
            max_pages: self.store_max_pages,
        }
    }
}

/// Read the command line: `--profile <name>`, required, as the daemon's
/// is -- nothing names a default profile; and `--store-max-pages <n>`,
/// a positive page ceiling for the store, optional.
///
/// # Errors
/// The usage text, for anything else.
pub fn parse_args(args: impl IntoIterator<Item = String>) -> Result<Launch, Usage> {
    let mut args = args.into_iter();
    let mut profile = None;
    let mut store_max_pages = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--profile" => match args.next() {
                Some(name) if profile.is_none() => profile = Some(name),
                _ => return Err(Usage),
            },
            // Zero is refused here as a usage error: the store refuses it
            // too (`QuotaNotApplied`), but that reaches a person as "the
            // store could not be opened, try again", which is not what
            // is wrong.
            "--store-max-pages" => match args.next().and_then(|n| n.parse::<u32>().ok()) {
                Some(pages) if pages > 0 && store_max_pages.is_none() => {
                    store_max_pages = Some(pages);
                }
                _ => return Err(Usage),
            },
            _ => return Err(Usage),
        }
    }
    profile
        .map(|profile| Launch {
            profile,
            store_max_pages,
        })
        .ok_or(Usage)
}

/// A command line the app does not take.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Usage;

impl fmt::Display for Usage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("usage: human-desktop --profile <name> [--store-max-pages <pages>]")
    }
}

/// Everything the profile decides for this client.
#[derive(Debug, Clone)]
pub struct Profile {
    /// The profile's paths.
    pub paths: ProfilePaths,
    /// The endpoints this client may lease: every profile entry that
    /// allows the `human-client` kind, in the file's order, whatever its
    /// `enabled` says. Configuration, never chosen in the UI (ADR-0032;
    /// architect-cto's Q8 ruling); which of them is enabled is the
    /// daemon's effective state, which an administrator's change kept
    /// across restarts makes differ from the file (ADR-0028 A
    /// 2026-10-11), so the facade's open decides it, never this list.
    pub endpoints: Vec<EndpointId>,
    /// The identities this client holds (app-core's `held_list`): the
    /// first of [`Self::endpoints`], then every entry the endpoint
    /// overlay added that admits this client's kind. A later authored
    /// entry of [`Self::endpoints`] is a route, not an identity, and is
    /// not here.
    pub held: Vec<HeldEntry>,
    /// The profile's effective default -- the endpoint overlay's, else
    /// `config.yaml`'s -- when it is held: in front at start when the
    /// store remembers no identity held (`Roster::new`).
    pub default: Option<EndpointId>,
    /// The channels the profile wants joined.
    pub channels: Vec<ChannelId>,
    /// The data socket.
    pub data_socket: PathBuf,
    /// The admin socket.
    pub admin_socket: PathBuf,
    /// How many admin connections this client opens at once, all its
    /// identities together: `budget_for` the profile's
    /// `ipc.max_admin_clients` (architect-cto's ruling A for j172).
    pub admin_budget: usize,
}

impl Profile {
    /// The store's path: the store's own file name in the profile's human
    /// directory, never among the daemon's files (architect-cto's Q3
    /// ruling, relay seq 11163). For what a refusal names; the store is
    /// opened from the paths, by [`open_store`].
    #[must_use]
    pub fn store_path(&self) -> PathBuf {
        self.paths
            .human_dir()
            .join(interweave_human_store::STORE_FILE)
    }
}

/// Why the app cannot start for this profile.
#[derive(Debug)]
pub enum StartError {
    /// The XDG directories could not be read.
    Directories(PersistError),
    /// The profile's paths could not be resolved.
    Paths(PersistError),
    /// Two of the profile's directories are one, or nest: the store could
    /// land among the daemon's files.
    RolesOverlap,
    /// The profile's configuration could not be loaded.
    Config {
        /// Why.
        error: LoadError,
        /// The profile's paths, for the file a refusal names.
        paths: Box<ProfilePaths>,
    },
    /// No endpoint in the profile allows this client's kind.
    NoHumanEndpoint {
        /// The profile's paths, for the file a refusal names.
        paths: Box<ProfilePaths>,
    },
    /// The endpoint overlay is present and could not be read: the
    /// identities held cannot be known, and are never guessed as the
    /// first alone (identities §6.1, "The list cannot be read at start";
    /// architect-cto's REPLY 01a216b6, item 4).
    IdentitiesUnreadable {
        /// Why.
        error: EndpointOverlayError,
        /// The overlay, which the refusal names.
        path: PathBuf,
    },
    /// The socket paths could not be derived.
    Sockets(PersistError),
}

impl fmt::Display for StartError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Directories(e) => write!(f, "the XDG directories could not be read: {e}"),
            Self::Paths(e) => write!(f, "the profile's paths could not be resolved: {e}"),
            Self::RolesOverlap => f.write_str(
                "two of the profile's directories are the same or nest inside one another; \
                 refusing to put the message store where the daemon's files are",
            ),
            Self::Config { error, .. } => {
                write!(
                    f,
                    "the profile's configuration could not be loaded: {error}"
                )
            }
            Self::NoHumanEndpoint { .. } => write!(
                f,
                "no endpoint in the profile allows the {CLIENT_KIND} client kind"
            ),
            Self::IdentitiesUnreadable { error, path } => write!(
                f,
                "the endpoint overlay at {}, which lists the identities this client holds, \
                 could not be read: {error}",
                path.display()
            ),
            Self::Sockets(e) => write!(f, "the daemon's socket paths could not be derived: {e}"),
        }
    }
}

/// Resolve `launch`'s profile: its paths, the endpoints this client may
/// lease, its channels and its sockets. Nothing is created here.
///
/// # Errors
/// [`StartError`], naming the step that refused.
pub fn resolve(launch: &Launch, roots: &XdgRoots) -> Result<Profile, StartError> {
    let paths = ProfilePaths::resolve(&launch.profile, roots).map_err(StartError::Paths)?;
    if !paths.roles_are_distinct() {
        return Err(StartError::RolesOverlap);
    }
    // The document alone: the window holds no endpoint key, so it reads
    // nothing under `endpoint-keys/` (ENDPOINTS.md, an alias is resolved
    // by the client, A 2026-11-21); a key's header is the daemon's load.
    let config = ProfileConfig::load_document(&paths).map_err(|error| StartError::Config {
        error,
        paths: Box::new(paths.clone()),
    })?;
    let endpoints = leasable_endpoints(&config);
    if endpoints.is_empty() {
        return Err(StartError::NoHumanEndpoint {
            paths: Box::new(paths),
        });
    }
    // Read-only, as the daemon's start reads it: a present overlay that
    // cannot be read stops this start too, never read as no added entry.
    let list = held_list(&paths, &config).map_err(|error| StartError::IdentitiesUnreadable {
        error,
        path: EndpointOverlay::path_for(&paths),
    })?;
    Ok(Profile {
        endpoints,
        held: list.held,
        default: list.default,
        channels: config.channels.desired.clone(),
        data_socket: paths.data_socket().map_err(StartError::Sockets)?,
        admin_socket: paths.admin_socket().map_err(StartError::Sockets)?,
        admin_budget: budget_for(Some(config.ipc.max_admin_clients)),
        paths,
    })
}

/// What opening the store came to.
#[derive(Debug)]
pub enum Opened {
    /// Open, at its current schema. A store over its quota opens too; the
    /// facade reports it degraded on its first turn.
    Ready(HumanStore),
    /// Not usable now: the app shows why on the refusal screen
    /// (`refusal.rs`), holds no session and no lease, and never renames,
    /// moves or deletes the file (architect-cto's Q4 ruling).
    Blocked(Blocked),
}

/// Why the store cannot be used, as a person can act on it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Blocked {
    /// The file needs recovery: it is corrupt, or from a newer version, or
    /// its migration failed. Identity is never touched (STATE.md).
    Recovery {
        /// The file.
        path: PathBuf,
    },
    /// The file, its directory, or an ancestor or link on the
    /// directory's path is not private to this user, or the file is not a
    /// regular file: refused, never repaired.
    NotPrivate {
        /// The file.
        path: PathBuf,
        /// The store's own refusal, which names the file, directory,
        /// ancestor or link that broke the rule and how -- what a person
        /// needs to fix the layout.
        cause: String,
    },
    /// The store could not be opened now; trying again may work.
    Unavailable {
        /// The file.
        path: PathBuf,
    },
}

impl fmt::Display for Blocked {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Recovery { path } => write!(
                f,
                "the message store at {} cannot be read by this version and needs recovery; \
                 it was not renamed, moved or deleted",
                path.display()
            ),
            Self::NotPrivate { path, cause } => write!(
                f,
                "the message store at {} or its directory is not private to this user; \
                 refusing to use it: {cause}",
                path.display()
            ),
            Self::Unavailable { path } => write!(
                f,
                "the message store at {} could not be opened now; try again, and if it \
                 persists check that the file, its -wal and -shm companions and its \
                 directory are writable and that there is space",
                path.display()
            ),
        }
    }
}

/// Open the profile's store, judged under its paths' trust boundary,
/// classifying a failure by what a person can do about it.
#[must_use]
pub fn open_store(profile: &Profile, options: StoreOptions) -> Opened {
    // The store opens as the first identity, the first endpoint the
    // client may lease, whose derived id schema v14 gives every row an
    // older store holds (STATE.md §Migrations); `resolve` refuses a
    // profile with none. It speaks as that one too: the client leases the
    // identity its store speaks as and no other, so the window's session
    // is the first identity's or refused, never another endpoint's
    // (`kept_disable.rs` in the desktop end-to-end suite).
    let Some(identity) = profile.endpoints.first() else {
        return Opened::Blocked(Blocked::Unavailable {
            path: profile.store_path(),
        });
    };
    // The v1 desktop seals the store key at ADR-0038's `filesystem-only`
    // (ADR-0060 decision 3), until SPIKE-007's envelope lands.
    match HumanStore::open_profile(&profile.paths, &FilesystemCustody, identity, options) {
        Ok(store) => Opened::Ready(store),
        Err(error) => Opened::Blocked(classify(&profile.store_path(), &error)),
    }
}

fn classify(path: &Path, error: &StoreError) -> Blocked {
    let path = path.to_path_buf();
    // A filesystem custody reports no invalidation; were one to, the
    // store is as unreadable as with a missing key: recovery mode.
    if error.needs_recovery() || matches!(error, StoreError::KeyInvalidated) {
        return Blocked::Recovery { path };
    }
    match error {
        StoreError::NotAFile { .. }
        | StoreError::PermissionsTooOpen { .. }
        | StoreError::DirectoryNotPrivate { .. } => Blocked::NotPrivate {
            path,
            cause: error.to_string(),
        },
        _ => Blocked::Unavailable { path },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn the_profile_is_required_and_nothing_else_is_taken() {
        assert_eq!(
            parse_args(args(&["--profile", "home"])),
            Ok(Launch {
                profile: "home".to_owned(),
                store_max_pages: None,
            })
        );
        assert_eq!(parse_args(args(&[])), Err(Usage));
        assert_eq!(parse_args(args(&["--profile"])), Err(Usage));
        assert_eq!(
            parse_args(args(&["--profile", "a", "--profile", "b"])),
            Err(Usage)
        );
        assert_eq!(parse_args(args(&["--endpoint", "human"])), Err(Usage));
    }

    #[test]
    fn a_store_quota_is_a_positive_page_count_given_once() {
        let launch =
            parse_args(args(&["--store-max-pages", "64", "--profile", "home"])).expect("parsed");
        assert_eq!(launch.store_max_pages, Some(64));
        assert_eq!(launch.store_options().max_pages, Some(64));
        assert_eq!(
            parse_args(args(&["--profile", "home"]))
                .expect("parsed")
                .store_options()
                .max_pages,
            None,
            "no quota unless asked"
        );
        for bad in [
            &["--profile", "home", "--store-max-pages"][..],
            &["--profile", "home", "--store-max-pages", "0"],
            &["--profile", "home", "--store-max-pages", "-1"],
            &["--profile", "home", "--store-max-pages", "lots"],
            &[
                "--profile",
                "home",
                "--store-max-pages",
                "8",
                "--store-max-pages",
                "9",
            ],
            &["--store-max-pages", "8"],
        ] {
            assert_eq!(parse_args(args(bad)), Err(Usage), "{bad:?}");
        }
    }

    #[test]
    fn a_store_failure_is_classified_by_what_a_person_can_do() {
        let path = Path::new("/x/human.sqlite");
        assert!(matches!(
            classify(path, &StoreError::Migration("newer".to_owned())),
            Blocked::Recovery { .. }
        ));
        assert!(matches!(
            classify(path, &StoreError::Corrupt("bad".to_owned())),
            Blocked::Recovery { .. }
        ));
        assert!(matches!(
            classify(path, &StoreError::Io(std::io::Error::other("busy"))),
            Blocked::Unavailable { .. }
        ));
        assert!(matches!(
            classify(
                path,
                &StoreError::DirectoryNotPrivate {
                    path: "/x".into(),
                    detail: "mode is 0755".to_owned(),
                }
            ),
            Blocked::NotPrivate { ref cause, .. } if cause.contains("/x") && cause.contains("0755")
        ));
    }
}
