// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The share-again list (schema v16; STATE.md's replacement paragraph,
//! ADR-0067 decision 5 as amended 2026-12-01): the remote routes of the
//! old identity's conversations in which its card was or may have been
//! shared, with their order, stored under the NEW identity's
//! `local_endpoint_id` before the old identity's rows are deleted. No
//! title and no message. A row is deleted when the new card is shared on
//! it ([`HumanStore::mark_card_shared`]), all of them when the person
//! closes the list ([`HumanStore::clear_share_again`]) and with the new
//! identity's Remove ([`HumanStore::remove_identity_rows`]).

use rusqlite::{OptionalExtension as _, params};

use interweave_transport_api::{EndpointId, TransportIdentity};

use super::{Core, HumanStore};
use crate::StoreError;

/// At most this many rows for one new identity: STATE.md's bound on the
/// share-again list (A 2026-12-01, ruled by architect-cto, REQUEST
/// 01a230c5-ce7f). A longer list is refused whole, never truncated
/// (`a_list_over_the_bound_is_refused_and_nothing_is_written`).
pub const SHARE_AGAIN_CAP: usize = 4_096;

impl HumanStore {
    /// Write the share-again list of the new identity `new`, `rows` in
    /// their order (the first the most recently shared), and mark the
    /// replaces record naming `new` carried, all in ONE transaction: the
    /// list is there exactly when the record says carried
    /// (`a_written_list_is_read_in_order_and_the_record_is_carried`).
    ///
    /// # Errors
    /// Each with nothing written and the record left uncarried:
    /// [`StoreError::ShareAgainBound`] for more than [`SHARE_AGAIN_CAP`]
    /// rows, the store neither degraded nor in recovery
    /// (`a_list_over_the_bound_is_refused_and_nothing_is_written`);
    /// [`StoreError::NoReplacement`] when no replaces record names `new`
    /// as its new identity (`a_list_with_no_record_naming_its_identity_is_refused`);
    /// [`StoreError::ShareAgainWritten`] when the record is already
    /// carried or `new` already holds a list -- the list is written once,
    /// also after the person closed it
    /// (`a_list_is_written_once`); a storage error, a route given twice
    /// among them (`a_route_given_twice_is_refused_and_nothing_is_written`).
    pub fn write_share_again(
        &mut self,
        new: &EndpointId,
        rows: &[(TransportIdentity, EndpointId)],
    ) -> Result<(), StoreError> {
        self.lock().write_share_again(new, rows)
    }

    /// The share-again list of `new`, in its order.
    ///
    /// # Errors
    /// A storage error, or [`StoreError::Corrupt`] for a row this build
    /// does not write.
    pub fn share_again(
        &self,
        new: &EndpointId,
    ) -> Result<Vec<(TransportIdentity, EndpointId)>, StoreError> {
        self.lock().share_again(new)
    }

    /// Delete every row of `new`'s list: the person's Done. The record
    /// stays carried, so the list is not written again. Answers how many
    /// rows went.
    ///
    /// # Errors
    /// A storage error.
    pub fn clear_share_again(&mut self, new: &EndpointId) -> Result<u64, StoreError> {
        self.lock().clear_share_again(new)
    }
}

/// Why a list write did not happen, inside its transaction.
enum Refused {
    NoReplacement,
    Written,
}

impl Core {
    pub(crate) fn write_share_again(
        &mut self,
        new: &EndpointId,
        rows: &[(TransportIdentity, EndpointId)],
    ) -> Result<(), StoreError> {
        if rows.len() > SHARE_AGAIN_CAP {
            return Err(StoreError::ShareAgainBound);
        }
        let id = new.as_str();
        let written = (|| -> Result<Result<(), Refused>, rusqlite::Error> {
            let tx = self.conn.transaction()?;
            let carried: Option<i64> = tx
                .query_row(
                    "SELECT carried FROM replaces WHERE new_endpoint_id = ?1",
                    params![id],
                    |r| r.get(0),
                )
                .optional()?;
            let Some(carried) = carried else {
                return Ok(Err(Refused::NoReplacement));
            };
            let held: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM share_again WHERE local_endpoint_id = ?1)",
                params![id],
                |r| r.get(0),
            )?;
            if carried != 0 || held {
                return Ok(Err(Refused::Written));
            }
            {
                let mut insert = tx.prepare(
                    "INSERT INTO share_again (local_endpoint_id, position, peer_id, endpoint_id)
                     VALUES (?1, ?2, ?3, ?4)",
                )?;
                for (position, (peer, endpoint)) in (0_i64..).zip(rows) {
                    insert.execute(params![id, position, peer.as_str(), endpoint.as_str()])?;
                }
            }
            tx.execute(
                "UPDATE replaces SET carried = 1 WHERE new_endpoint_id = ?1",
                params![id],
            )?;
            tx.commit()?;
            Ok(Ok(()))
        })();
        match written {
            Ok(Ok(())) => Ok(()),
            Ok(Err(Refused::NoReplacement)) => Err(StoreError::NoReplacement),
            Ok(Err(Refused::Written)) => Err(StoreError::ShareAgainWritten),
            Err(e) => Err(self.note_failure(e)),
        }
    }

    pub(crate) fn share_again(
        &self,
        new: &EndpointId,
    ) -> Result<Vec<(TransportIdentity, EndpointId)>, StoreError> {
        let mut stmt = self.conn.prepare(
            "SELECT peer_id, endpoint_id FROM share_again
              WHERE local_endpoint_id = ?1 ORDER BY position",
        )?;
        let rows = stmt.query_map(params![new.as_str()], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })?;
        rows.map(|row| {
            let (peer, endpoint) = row?;
            route(&peer, &endpoint)
        })
        .collect()
    }

    pub(crate) fn clear_share_again(&mut self, new: &EndpointId) -> Result<u64, StoreError> {
        let deleted = self
            .conn
            .execute(
                "DELETE FROM share_again WHERE local_endpoint_id = ?1",
                params![new.as_str()],
            )
            .map_err(|e| self.note_failure(e))?;
        Ok(u64::try_from(deleted).unwrap_or(u64::MAX))
    }
}

/// A stored route, read back.
fn route(peer: &str, endpoint: &str) -> Result<(TransportIdentity, EndpointId), StoreError> {
    Ok((
        TransportIdentity::parse(peer)
            .map_err(|_| StoreError::Corrupt("a share-again row's peer".to_owned()))?,
        EndpointId::parse_derived(endpoint)
            .map_err(|_| StoreError::Corrupt("a share-again row's endpoint".to_owned()))?,
    ))
}
