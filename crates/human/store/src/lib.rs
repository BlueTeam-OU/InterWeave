// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! Durable ADR-0044 retention storage for the human client.
//!
//! `interweave-human-core` decides whether content must be durable; this
//! crate is the thing that carries the decision out. Splitting them is
//! what lets the decision be tested by enumeration and the storage be
//! tested against a real file that gets closed and reopened.
//!
//! # Three content tables, and no fourth
//!
//! `pending_outbound`, `unread_inbound`, `kept_inbound`. There is no
//! `messages` table and no `conversation_history` table, because a
//! general archive is precisely the shape ADR-0044 exists to forbid.
//! That is not left to reviewer vigilance: [`schema::verify_shape`] runs
//! on every open and refuses a database containing one, so a migration
//! that added an archive "for the UI" fails at the next startup instead
//! of quietly becoming the thing.
//!
//! # What a remote sender cannot do
//!
//! Reach `kept_inbound`. The only route in is [`HumanStore::keep`],
//! which accepts a [`ReadEphemeral`] and nothing else, and the only way
//! to obtain one of those is [`HumanStore::mark_read`] — a local action
//! on a row the store already held. There is no field, parameter, or
//! envelope value through which remote content could ask to be retained.
//!
//! # What is deliberately absent
//!
//! No transport private key, trust allowlist, endpoint lease, Kademlia
//! bucket, relay reservation, AutoNAT evidence, direct dedup record, or
//! endpoint-directory cache. This database is application state: it is
//! safe to delete, and deleting it changes no `PeerId` and no trust
//! policy. Each identity's own key pair is this crate's too, and it is
//! kept BESIDE the database in a file of its own and never in it
//! ([`identity_key`]), so deleting the database leaves every key.
//!
//! # Degradation is not optional
//!
//! If the medium cannot hold new unread content, the client must stop
//! presenting itself as a durable receiver rather than accept a stream
//! it will lose. [`HumanStore::health`] reports that, and
//! [`StoreError::Degraded`] is returned by every content-committing
//! method while it holds.

#![forbid(unsafe_code)]

pub mod at_rest;
mod engine;
pub mod identity_key;
pub mod key_custody;
pub mod records;
pub mod schema;
pub mod store;
pub mod store_key;

pub use records::{
    AppMessageId, BackupCursor, BackupTable, Cursor, InboundKind, InboundOrigin, NewInbound,
    NewOutbound, OutboundDestination, Page, PageLimits, PageLimitsError, PendingOutbound,
    ReadEphemeral, RowId, StoredInbound,
};
pub use schema::{REQUIRED_TABLES, SCHEMA_VERSION};
pub use store::carry::Carried;
pub use store::channel_joins::{
    CHANNEL_JOIN_CAP, ChannelJoin, ChannelPending, JoinWritten, LeaveCounts, LeaveTold, Left,
};
pub use store::contacts::{
    AcceptUndo, AcceptUndone, Accepted, AcceptedCard, CardStanding, Contact, ContactListing,
    ContactName, ContactRestored, ContactRoute, DeletedContact, KeyStanding, MoveUndone,
    MovedRoute, OwnCard, PhotoAccepted, RemovedPhoto, RemovedRoute, RouteDeleted, RouteMoved,
    RouteRemoved, RouteRestored, ValueSource, direct_conversation_id, name_key,
};
pub use store::pending_adds::PENDING_ADD_CAP;
pub use store::replaces::Replacement;
pub use store::share_again::SHARE_AGAIN_CAP;
pub use store::window::{
    ConversationKept, ConversationUnread, InboundCounts, Order, PageRange, StoreConversation,
    WindowCursor, WindowLimits, WindowPage,
};
pub use store::{
    DiscardedAtV14, HumanStore, PendingCounts, READ_PAIR_CAP, STORE_FILE, StoreOptions,
};

// Re-exported so a caller acting on retention does not need a second
// dependency to name the event it is reporting.
pub use interweave_human_core::retention::{Durability, StorageHealth, TerminalCause};

/// Everything that can go wrong with the human store.
#[derive(Debug)]
pub enum StoreError {
    /// The storage medium cannot hold new content.
    ///
    /// The caller must release or disable the human endpoint and suspend
    /// local broadcast delivery until [`HumanStore::recheck_health`]
    /// reports recovery. Continuing to accept would mean claiming an
    /// unread durability the store cannot provide.
    Degraded,
    /// The row does not exist, or is not in the state the call requires.
    NoSuchRow,
    /// The retention state machine refused the transition.
    KeepRefused(interweave_human_core::retention::KeepRefused),
    /// An `app_message_id` outside the `HumanChatV2` grammar.
    MalformedAppMessageId {
        /// What was supplied.
        got: String,
    },
    /// A convenience read found more rows than it will materialize.
    ///
    /// The unpaged accessors exist for the small case and say so. A
    /// corpus large enough to need a second page must be walked with the
    /// paged API, because turning a bounded per-message design into an
    /// unbounded one-call allocation is exactly what those accessors
    /// would otherwise do — silently, and only in the field.
    TooManyRows {
        /// The paged accessor to use instead.
        use_instead: &'static str,
    },
    /// A timestamp the store cannot represent.
    ///
    /// The public types carry `u64` milliseconds and SQLite stores a
    /// signed 64-bit integer, so the top half of the domain has no
    /// representation. Saturating to `i64::MAX` is what this replaced:
    /// distinct accepted values became one stored value, which is a
    /// public invariant quietly broken rather than a limit enforced. No
    /// real clock reaches it -- `i64::MAX` milliseconds is some 292
    /// million years -- so the only callers that can are a bug or a
    /// hostile input, and both are better told.
    TimestampOutOfRange {
        /// Which field.
        field: &'static str,
        /// What was supplied.
        got: u64,
    },
    /// The page quota asked for is not the one the database enforces.
    ///
    /// SQLite's `max_page_count` pragma ATTEMPTS the change and answers
    /// with the ceiling it actually set: `0` leaves the limit where it
    /// was. Taking a successful pragma as proof of the quota let a store
    /// open with no quota at all (review R5 on fa3eab8). `None` is how to
    /// ask for no quota. (A ceiling below the database's current size is
    /// raised to that size -- looser than asked, though nothing can grow
    /// past it -- and the store opens degraded until it fits, rather
    /// than failing.)
    QuotaNotApplied {
        /// The ceiling asked for, in pages.
        requested: u32,
        /// The ceiling SQLite reports in force.
        effective: i64,
    },
    /// SQLite would not turn `secure_delete` on, so released content could
    /// stay in the database's freed space (`RETENTION.md` §8, A
    /// 2026-10-07). Refused at open rather than run without it.
    SecureDeleteNotApplied,
    /// The write-ahead log could not be truncated: another connection
    /// held a read snapshot past the busy timeout. Released content stays
    /// in the log until a later truncate (`RETENTION.md` §8).
    LogNotTruncated,
    /// The database path is not a regular file.
    ///
    /// A symlink, directory, or device where the store expects its own
    /// file. Refused rather than followed: another local account that
    /// can pre-create the path could otherwise redirect this process,
    /// using its own authority, into opening a database elsewhere.
    NotAFile {
        /// What was found.
        what: &'static str,
    },
    /// A file holding message content -- the database or its `-wal` or
    /// `-shm` companion -- is reachable by someone other than its owner.
    /// Its directory is [`StoreError::DirectoryNotPrivate`]'s.
    ///
    /// Refused rather than repaired, for the reason the identity key is:
    /// content that has been broadly readable should be treated as
    /// exposed, and quietly narrowing the mode would hide that it ever
    /// was.
    PermissionsTooOpen {
        /// Which file.
        what: String,
        /// The mode it carries.
        mode: u32,
    },
    /// The directory holding the store is not private, or its place on
    /// disk is one another account could change (ADR-0028 A 2026-10-08):
    /// a link, a mode wider than owner-only, another owner, or an
    /// ancestor or link on its path that is not root's or this uid's or
    /// that others can write.
    ///
    /// Refused rather than repaired, as [`StoreError::PermissionsTooOpen`]
    /// is; `detail` names what broke the rule and which, which is what a
    /// person needs to fix the layout with `chown`/`chmod`.
    DirectoryNotPrivate {
        /// The directory, ancestor or link that broke the rule.
        path: std::path::PathBuf,
        /// What it is and the rule it broke.
        detail: String,
    },
    /// One peer used an `app_message_id` it had already used, for
    /// different content.
    ///
    /// Inbound identity is `(source_peer, source_endpoint_key,
    /// channel_key, app_message_id)` -- this said `(source_peer,
    /// app_message_id)`, which the conflict target stopped being when the
    /// endpoint column was added, and then omitted the channel, which
    /// joined it in schema v4. `app_message_id` is chosen by the sender.
    /// Repeating a keep for the SAME message is idempotent and succeeds;
    /// repeating the identity with a different body, media type, or
    /// receipt time is a collision, and answering it by silently
    /// selecting one of the two bodies would lose the other -- which is
    /// why this is an error variant rather than an upsert.
    ///
    /// A different ENDPOINT or CHANNEL is not on that list. The tuple
    /// above makes both part of the identity, so neither can differ
    /// while the identity repeats: the same id on a second endpoint or
    /// a second channel is a second row, which `commit_unread_inbound`
    /// pins in `two_endpoints_on_one_peer_may_use_the_same_application_id`
    /// and `the_same_publisher_and_id_on_two_channels_are_two_records_and_both_can_be_kept`;
    /// the second of those covers `keep` too.
    ///
    /// An earlier version of this paragraph listed endpoint as a collision,
    /// three lines under the tuple that contradicts it, and the
    /// correction left the sentence above without its subject. Review
    /// findings on PR #86.
    IdentityConflict {
        /// The reused application id.
        app_message_id: String,
        /// The peer that reused it.
        source_peer: String,
    },
    /// A payload above the transport payload ceiling.
    ///
    /// The store holds the exact wire bytes so a retry can resend them
    /// unchanged, so anything transport could not have carried cannot be
    /// a pending row either.
    PayloadTooLarge {
        /// The supplied length.
        got: usize,
        /// The ceiling.
        max: usize,
    },
    /// A stored row could not be parsed by this build.
    Corrupt(String),
    /// A schema migration failed, or the schema is not one this build
    /// understands.
    Migration(String),
    /// An error from SQLite itself.
    Sql(rusqlite::Error),
    /// The store directory could not be created.
    Io(std::io::Error),
    /// The message was read here and not kept, and its read pair is still
    /// held: a later copy is the same message (STATE.md `read_pairs`), so
    /// it is not committed as unread again. A duplicate, as
    /// [`StoreError::is_duplicate`] says.
    AlreadyRead,
    /// Owner-only permissions, or who owns the store's directory and its
    /// ancestors, cannot be checked on this platform: the uid is read
    /// from `/proc`, so every target but Linux and Android answers this.
    ///
    /// Refusing beats creating a directory of message content this build
    /// cannot protect.
    UnsupportedPlatform,
    /// The platform reports the store key invalidated (ADR-0060 decision
    /// 6): the Android Keystore refuses a key whose wrapped record is
    /// present, after the screen lock was removed or the device's security
    /// changed. Not recovery mode: the client offers Discard and recreate
    /// directly ([`at_rest::plan_discard`]). Never an identity condition:
    /// the store key opens the store, not the identity.
    KeyInvalidated,
    /// The store at rest needs recovery mode, by ADR-0060 decision 6's
    /// names: Quit, Retry, and the confirmed Discard and recreate.
    AtRest(at_rest::AtRestRecovery),
    /// The store key's file could not be read, written or removed, for a
    /// reason that is not the key's: its directory, the medium.
    KeyFile(String),
    /// The profile-format marker could not be raised before the rewrite
    /// (ADR-0028 A 2026-10-20, ADR-0060 A 2026-10-21); nothing was
    /// rewritten.
    ProfileFormat(String),
    /// A confirmed discard found the store no longer as the person saw it
    /// confirmed: nothing was removed, and the client asks again.
    DiscardChanged,
    /// The pending-add record already holds [`PENDING_ADD_CAP`] other
    /// ids: the row was not written and no row was evicted to make room
    /// (STATE.md's pending-add paragraph, A 2026-11-26 (ii)), a row being
    /// the one thing that names its key. Not degradation and not recovery:
    /// the client settles the rows it holds and writes once more
    /// (A 2026-11-26 (iii)).
    PendingAddBound,
    /// The replaces record already names the old identity with another
    /// new one, or the new identity as another's replacement, or the two
    /// ids are one (STATE.md's replacement paragraph: at most one row
    /// names an old identity). No row was changed. Not degradation and
    /// not recovery.
    ReplacesConflict,
    /// A share-again list of more than [`SHARE_AGAIN_CAP`] rows: refused
    /// whole, nothing written and no row truncated (STATE.md's
    /// replacement paragraph, A 2026-12-01). Not degradation and not
    /// recovery. The carry takes at most that many candidates, so it is
    /// the list's insert below the carry that answers it.
    ShareAgainBound,
    /// A carry for an old and a new identity that no replaces row names
    /// together, or a mark for an old identity no row names: nothing
    /// written.
    NoReplacement,
    /// The share-again list of this identity was already written (its
    /// record is carried, or rows are held): the list is written once, and
    /// nothing was written now.
    ShareAgainWritten,
}

impl StoreError {
    /// profile-config's answer about the store's directory `dir`, in the
    /// store's own terms.
    ///
    /// A cause the directory helpers do not answer today is read as a
    /// refusal of `dir`, not as an I/O failure: an `Io` is shown as "try
    /// again", which no wait fixes for a privacy refusal
    /// (`another_persist_cause_is_a_refusal_not_a_retry`).
    pub(crate) fn from_persist(
        dir: &std::path::Path,
        error: interweave_profile_config::PersistError,
    ) -> Self {
        use interweave_profile_config::PersistError as P;
        match error {
            P::DirectoryNotPrivate { path, detail } => Self::DirectoryNotPrivate { path, detail },
            P::Io(e) => Self::Io(e),
            P::UnsupportedPlatform => Self::UnsupportedPlatform,
            other => Self::DirectoryNotPrivate {
                path: dir.to_path_buf(),
                detail: other.to_string(),
            },
        }
    }

    /// Whether the file needs recovery rather than a retry: it is not a
    /// database this build can read -- corrupt, not a database at all, or
    /// from a newer version, or its migration failed. A client then shows
    /// a recovery screen and never renames, moves or deletes the file (STATE.md
    /// Migrations); every other error may pass with time.
    #[must_use]
    pub fn needs_recovery(&self) -> bool {
        match self {
            Self::Migration(_) | Self::Corrupt(_) | Self::AtRest(_) => true,
            Self::Sql(rusqlite::Error::SqliteFailure(e, _)) => matches!(
                e.code,
                rusqlite::ErrorCode::NotADatabase | rusqlite::ErrorCode::DatabaseCorrupt
            ),
            _ => false,
        }
    }

    /// Whether a commit was refused because the row is already held: a
    /// UNIQUE key matched, and nothing else. A caller absorbs it -- the
    /// same message committed twice is one message -- where any other
    /// error is a failure to report. A CHECK or NOT NULL violation is
    /// not a duplicate, and neither is a medium failure.
    #[must_use]
    pub fn is_duplicate(&self) -> bool {
        matches!(self, Self::AlreadyRead)
            || matches!(
                self,
                Self::Sql(rusqlite::Error::SqliteFailure(e, _))
                    if e.extended_code == rusqlite::ffi::SQLITE_CONSTRAINT_UNIQUE
            )
    }
}

impl From<interweave_human_core::ids::MalformedAppMessageId> for StoreError {
    fn from(value: interweave_human_core::ids::MalformedAppMessageId) -> Self {
        Self::MalformedAppMessageId { got: value.got }
    }
}

impl From<rusqlite::Error> for StoreError {
    fn from(value: rusqlite::Error) -> Self {
        Self::Sql(value)
    }
}

impl core::fmt::Display for StoreError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Degraded => write!(
                f,
                "human store is degraded and cannot durably hold new content"
            ),
            Self::NoSuchRow => write!(f, "no such row, or it is not in the required state"),
            Self::KeepRefused(reason) => write!(f, "keep refused: {reason:?}"),
            Self::MalformedAppMessageId { got } => write!(
                f,
                "app_message_id must be 32 lowercase hex characters, got {got:?}"
            ),
            Self::TooManyRows { use_instead } => write!(
                f,
                "more rows than this accessor materializes; walk them with {use_instead}"
            ),
            Self::TimestampOutOfRange { field, got } => write!(
                f,
                "{field} is {got} ms, past the largest timestamp this store can represent"
            ),
            Self::LogNotTruncated => f.write_str(
                "the write-ahead log could not be truncated: another connection held it",
            ),
            Self::SecureDeleteNotApplied => f.write_str(
                "SQLite would not enable secure_delete; released message content could stay in the database file",
            ),
            Self::QuotaNotApplied {
                requested,
                effective,
            } => write!(
                f,
                "asked for a quota of {requested} pages; the database enforces {effective}"
            ),
            Self::NotAFile { what } => write!(f, "{what}"),
            Self::PermissionsTooOpen { what, mode } => write!(
                f,
                "{what} is mode {mode:04o}; message content must be owner-only"
            ),
            Self::DirectoryNotPrivate { path, detail } => write!(
                f,
                "{} must be private to this user and unchangeable by any other: {detail}",
                path.display()
            ),
            Self::IdentityConflict {
                app_message_id,
                source_peer,
            } => write!(
                f,
                "peer {source_peer} reused app_message_id {app_message_id} for different content"
            ),
            Self::PayloadTooLarge { got, max } => {
                write!(f, "payload is {got} bytes; the limit is {max}")
            }
            Self::Corrupt(detail) => write!(f, "stored row is unreadable: {detail}"),
            Self::Migration(detail) => write!(f, "schema migration failed: {detail}"),
            Self::Sql(e) => write!(f, "sqlite: {e}"),
            Self::Io(e) => write!(f, "human store directory: {e}"),
            Self::AlreadyRead => write!(f, "this message was already read here and not kept"),
            Self::KeyInvalidated => f.write_str(
                "the platform has invalidated the key that opens the message store",
            ),
            Self::AtRest(why) => write!(f, "the message store needs recovery: {why}"),
            Self::KeyFile(e) => write!(f, "the message store's key: {e}"),
            Self::ProfileFormat(e) => write!(f, "the profile's format marker: {e}"),
            Self::DiscardChanged => f.write_str(
                "the message store changed since the discard was confirmed; nothing was removed",
            ),
            Self::PendingAddBound => write!(
                f,
                "the store already holds {PENDING_ADD_CAP} identities being added; nothing was written"
            ),
            Self::ReplacesConflict => f.write_str(
                "the store already records another replacement of one of these identities; \
                 nothing was written",
            ),
            Self::ShareAgainBound => write!(
                f,
                "the list of conversations to share the new card on holds at most \
                 {SHARE_AGAIN_CAP}; nothing was written"
            ),
            Self::NoReplacement => f.write_str(
                "no replacement in the store names this identity; nothing was written",
            ),
            Self::ShareAgainWritten => f.write_str(
                "the list of conversations to share the new card on was already written; \
                 nothing was written",
            ),
            Self::UnsupportedPlatform => write!(
                f,
                "owner-only directory permissions cannot be checked on this platform"
            ),
        }
    }
}

impl core::error::Error for StoreError {
    fn source(&self) -> Option<&(dyn core::error::Error + 'static)> {
        match self {
            Self::Sql(e) => Some(e),
            Self::Io(e) => Some(e),
            _ => None,
        }
    }
}

#[cfg(test)]
mod persist_tests {
    use super::StoreError;
    use interweave_profile_config::PersistError;
    use std::path::Path;

    #[test]
    fn another_persist_cause_is_a_refusal_not_a_retry() {
        let dir = Path::new("/state/human");
        let mapped = StoreError::from_persist(
            dir,
            PersistError::FileNotPrivate {
                path: dir.join("x"),
            },
        );
        match mapped {
            StoreError::DirectoryNotPrivate { path, .. } => assert_eq!(path, dir),
            other => panic!("expected a refusal of the directory, got {other:?}"),
        }
    }
}
