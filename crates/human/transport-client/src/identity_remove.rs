// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! Remove of an added identity (`design/2026-11-04-identities.md` §7;
//! ADR-0061 decision 7, A 2026-11-23, A 2026-11-24 and A 2026-11-28;
//! ADR-0063 decision 2; `LOCAL-IPC.md`, `admin.endpoints.remove` and
//! `list`).
//!
//! Its order -- the key path, then the platform key, then the store's
//! rows, then the administrative remove last -- is held by the types, not
//! by a comment: [`begin_remove`] takes the key path and retires the platform
//! key and is the one way to a [`KeysTaken`]; [`KeysTaken::delete_rows`]
//! deletes the rows and is the one way to a [`RowsDeleted`];
//! [`RowsDeleted::send`] is the one way to a [`Removal`], the only value
//! that sends the remove
//! (`the_key_path_then_the_platform_key_and_the_remove_only_after_the_rows`).
//!
//! Two parts of Remove are its caller's, the roster's, and the types
//! leave room for each:
//! - the bound on the local steps' wait in the facade's queue: an act
//!   taken up past it calls nothing here, so the key stays at its path
//!   and Remove ends failed (§7, "While Remove runs", Q-B1);
//! - the session's close (`TransportClient::close_for_remove`), made
//!   after the rows are deleted and before the remove is sent: between
//!   [`KeysTaken::delete_rows`] and [`RowsDeleted::send`], which holds no
//!   call and opens no connection, so the remove's wait starts at the
//!   send and not before the close.
//!
//! The remove and the list read back after it go each on an
//! administrative connection of its own, holding `admin.endpoints` alone
//! and closed after its answer, which is kept the moment it arrives
//! (`admin_call::Answering`), polled
//! with the caller's clock and not awaited, as the add's calls are
//! (`identity_add.rs`): a call unanswered within
//! [`ADD_WAIT_MS`](crate::ADD_WAIT_MS) is dropped with its connection,
//! and read as a lost answer
//! (`a_remove_unanswered_for_the_wait_is_dropped_and_read_back`).

use std::sync::Arc;

use interweave_human_store::identity_key::{self, KeyCipher, KeyPathRefused, KeyPathTaken};
use interweave_human_store::{HumanStore, StoreError};
use interweave_local_client_api::EndpointRemoveChange;
use interweave_profile_config::paths::ProfilePaths;
use interweave_transport_api::{EndpointId, TransportError};

use crate::admin_call::{self, Answered, Call, Listing, Removing};
use crate::client::AssertingBinding;
use crate::problem::may_have_reached;

/// The store's rows of one identity, as Remove deletes them:
/// [`HumanStore::remove_identity_rows`], behind a trait so a test can
/// fail it.
pub trait IdentityRows {
    /// Delete every row of `endpoint`'s, in one transaction
    /// ([`HumanStore::remove_identity_rows`]).
    ///
    /// # Errors
    /// The store's: no row was deleted.
    fn remove_identity_rows(&mut self, endpoint: &EndpointId) -> Result<(), StoreError>;
}

impl IdentityRows for HumanStore {
    fn remove_identity_rows(&mut self, endpoint: &EndpointId) -> Result<(), StoreError> {
        Self::remove_identity_rows(self, endpoint)
    }
}

/// Where Remove stopped on this device, before anything was sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stopped {
    /// The key path's unlink or removal failed
    /// ([`KeyPathRefused::Stopped`](identity_key::KeyPathRefused::Stopped)):
    /// this step changed nothing. On an identity whose rows are there the
    /// identity is whole (`IdentityChangeFailed`); on one an earlier
    /// Remove left partly removed, the caller tells it partly removed
    /// still.
    KeyPath,
    /// The key path's entry is gone and the sync of its directory failed
    /// ([`KeyPathRefused::Unsynced`](identity_key::KeyPathRefused::Unsynced)):
    /// the key was removed, so this is never told as nothing changed
    /// (ADR-0063 decision 2, A 2026-11-23). Remove stops here, the
    /// platform key not retired and the rows and the session untouched,
    /// rather than going on as if the key path were taken: an absence
    /// that was not synced may not survive a crash. Not finished
    /// (`IdentityRemoveUnfinished`)
    /// (`a_key_directory_that_cannot_be_synced_stops_remove_after_the_key`).
    /// On an identity an earlier Remove left partly removed its rows and
    /// session are gone already, and the caller tells it partly removed
    /// still.
    KeyPathUnsynced,
    /// The platform key could not be retired: the key path is taken and
    /// Remove is not finished. On an identity whose rows are there they
    /// and the session are untouched (`IdentityRemoveUnfinished`); on one
    /// an earlier Remove left partly removed they are gone already, and
    /// the caller tells it partly removed still.
    PlatformKey,
}

/// The key step of Remove and of the settle's discard of a pending-add
/// record (ADR-0063 decision 2): the key path taken, then the platform
/// key retired. Every [`KeyPathTaken`] is the key path's step completed,
/// a directory that holds anything left where it is included; an unsynced
/// removal is not, and stops before the platform key
/// ([`Stopped::KeyPathUnsynced`]).
pub(crate) fn take_keys(
    paths: &ProfilePaths,
    endpoint: &EndpointId,
    cipher: &dyn KeyCipher,
) -> Result<KeyPathTaken, Stopped> {
    let taken = identity_key::take_key_path(paths, endpoint).map_err(|refused| match refused {
        KeyPathRefused::Stopped(_) => Stopped::KeyPath,
        KeyPathRefused::Unsynced(_) => Stopped::KeyPathUnsynced,
    })?;
    identity_key::retire_platform_key(paths, endpoint, cipher).map_err(|_| Stopped::PlatformKey)?;
    Ok(taken)
}

/// Start the Remove of `endpoint`: its key path taken and its platform
/// key retired, on this device, with nothing sent.
///
/// # Errors
/// [`Stopped`]: where it stopped.
pub fn begin_remove<A: AssertingBinding>(
    binding: Arc<A>,
    endpoint: EndpointId,
    paths: &ProfilePaths,
    cipher: &dyn KeyCipher,
) -> Result<KeysTaken<A>, Stopped> {
    let key_path = take_keys(paths, &endpoint, cipher)?;
    Ok(KeysTaken {
        binding,
        endpoint,
        key_path,
    })
}

/// A Remove whose key path is taken and whose platform key is retired:
/// no one can use the identity again, and its rows are still there --
/// unless an earlier Remove deleted them, leaving it partly removed.
pub struct KeysTaken<A> {
    binding: Arc<A>,
    endpoint: EndpointId,
    key_path: KeyPathTaken,
}

/// The rows' delete failed: every row is kept, and no remove is sent, so
/// Remove is not finished -- `IdentityRemoveUnfinished` on an identity
/// whose rows were there, partly removed still on one an earlier Remove
/// left partly removed, whose rows were gone already.
#[derive(Debug)]
pub struct RowsKept(pub StoreError);

impl<A: AssertingBinding> KeysTaken<A> {
    /// The identity being removed.
    #[must_use]
    pub const fn endpoint(&self) -> &EndpointId {
        &self.endpoint
    }

    /// What the key path's step found there.
    #[must_use]
    pub const fn key_path(&self) -> KeyPathTaken {
        self.key_path
    }

    /// Delete the identity's rows, in one transaction.
    ///
    /// # Errors
    /// [`RowsKept`]: no row was deleted, and no remove can be sent.
    pub fn delete_rows<R: IdentityRows + ?Sized>(
        self,
        rows: &mut R,
    ) -> Result<RowsDeleted<A>, RowsKept> {
        rows.remove_identity_rows(&self.endpoint)
            .map_err(RowsKept)?;
        Ok(RowsDeleted {
            binding: self.binding,
            endpoint: self.endpoint,
        })
    }
}

/// A Remove whose rows are deleted and whose remove is not yet sent: the
/// place for the session's close, which holds no call here.
pub struct RowsDeleted<A> {
    binding: Arc<A>,
    endpoint: EndpointId,
}

impl<A: AssertingBinding> RowsDeleted<A> {
    /// The identity being removed.
    #[must_use]
    pub const fn endpoint(&self) -> &EndpointId {
        &self.endpoint
    }

    /// The remove, waited for from `now`. Nothing is sent until
    /// [`Removal::poll`].
    #[must_use]
    pub fn send(self, now: u64) -> Removal<A> {
        let call = admin_call::remove(&self.binding, self.endpoint.clone(), now);
        Removal {
            binding: self.binding,
            endpoint: self.endpoint,
            state: Some(Step::Removing(call)),
        }
    }
}

/// How a Remove ended once its remove was sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemoveEnd {
    /// Removed: the remove answered `removed`, with or without a
    /// `revoked_epoch`, or a list read back after a lost answer or after
    /// `EndpointUnknown` lacks the id.
    Done,
    /// Not finished, the rows gone (`IdentityRemoveUnfinishedRows`): the
    /// remove was refused (`default`, `authored`), answered `Internal` or
    /// another failure, or the list read back holds the id or did not
    /// answer, since a remove the client stopped waiting for may still be
    /// applied after that list answered.
    NotFinished,
}

/// Where the remove is.
enum Step {
    Removing(Call<Removing>),
    /// The list, read back after a lost answer or `EndpointUnknown`.
    ReadingBack(Call<Listing>),
}

/// The administrative remove of an identity whose key and rows are gone,
/// and what its answer leads to (ADR-0061 decision 7, A 2026-11-24).
///
/// Every failure of the remove is a Remove that did not finish, `Internal`
/// included, which the client does not tell from an overlay left ahead
/// of the running daemon. An answer that was lost -- none within the
/// wait, or an error that says the call may have reached the daemon, as
/// a dropped connection does -- and `EndpointUnknown`, which a Remove
/// again of an id a lost answer already removed meets, are read back from
/// the endpoint list: the id absent is [`RemoveEnd::Done`], present or a
/// list that does not answer [`RemoveEnd::NotFinished`]
/// (`a_lost_answer_is_read_back`,
/// `endpoint_unknown_is_done_only_once_a_list_lacks_the_id`).
pub struct Removal<A> {
    binding: Arc<A>,
    endpoint: EndpointId,
    /// `None` once the remove has ended.
    state: Option<Step>,
}

impl<A: AssertingBinding> Removal<A> {
    /// The identity being removed.
    #[must_use]
    pub const fn endpoint(&self) -> &EndpointId {
        &self.endpoint
    }

    /// Whether the remove is still waited for.
    #[must_use]
    pub const fn is_running(&self) -> bool {
        self.state.is_some()
    }

    /// How the remove ended, once it has; `None` while it is waited for,
    /// and at every poll after it ended.
    pub fn poll(&mut self, now: u64) -> Option<RemoveEnd> {
        loop {
            match self.state.take()? {
                Step::Removing(mut call) => {
                    let Some(answer) = call.poll(now) else {
                        self.state = Some(Step::Removing(call));
                        return None;
                    };
                    // Dropped before the read back opens its own: the
                    // remove's connection is closed whatever came of it.
                    drop(call);
                    match answer {
                        Answered::Answer(Ok(EndpointRemoveChange::Removed { .. })) => {
                            return Some(RemoveEnd::Done);
                        }
                        Answered::Answer(Err(error))
                            if error == TransportError::EndpointUnknown
                                || (may_have_reached(error)
                                    && error != TransportError::Internal) =>
                        {
                            self.read_back(now);
                        }
                        Answered::NoAnswer => self.read_back(now),
                        Answered::Answer(Ok(EndpointRemoveChange::Refused { .. }) | Err(_)) => {
                            return Some(RemoveEnd::NotFinished);
                        }
                    }
                }
                Step::ReadingBack(mut call) => {
                    let Some(answer) = call.poll(now) else {
                        self.state = Some(Step::ReadingBack(call));
                        return None;
                    };
                    drop(call);
                    return Some(match answer {
                        Answered::Answer(Ok(views))
                            if !views.iter().any(|v| v.endpoint == self.endpoint) =>
                        {
                            RemoveEnd::Done
                        }
                        Answered::Answer(_) | Answered::NoAnswer => RemoveEnd::NotFinished,
                    });
                }
            }
        }
    }

    fn read_back(&mut self, now: u64) {
        self.state = Some(Step::ReadingBack(admin_call::list(&self.binding, now)));
    }
}
