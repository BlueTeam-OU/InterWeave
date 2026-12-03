// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The replaces record (schema v16; STATE.md's replacement paragraph,
//! ADR-0067 decision 5, ADR-0061 decision 7): one row saying that the
//! identity with one local `EndpointId` replaces the identity with
//! another, and whether the share-again list was carried to the new one.
//! Written after the client generates the new identity's key pair and
//! before the key file is sealed, the platform key made or the
//! administrative add sent; deleted in the transaction that removes
//! either identity ([`HumanStore::remove_identity_rows`]).
//!
//! The record is the client's, not an identity's, so every handle of one
//! open reads and writes the same rows, as the pending-add record's are.

use rusqlite::{OptionalExtension as _, params};

use interweave_transport_api::EndpointId;

use super::{Core, HumanStore};
use crate::StoreError;

/// One row of the replaces record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Replacement {
    /// The identity replaced.
    pub old: EndpointId,
    /// The identity that replaces it.
    pub new: EndpointId,
    /// Whether the share-again list and the copy of contacts were written
    /// for `new`: set in the transaction that writes both
    /// ([`HumanStore::carry`]), and by nothing else.
    pub carried: bool,
}

impl HumanStore {
    /// Write that `new` replaces `old`, not yet carried. The same pair
    /// again is accepted and changes nothing, `carried` included, so a
    /// write retried after a lost answer is safe
    /// (`the_same_replacement_again_changes_nothing`).
    ///
    /// # Errors
    /// [`StoreError::ReplacesConflict`], with no row changed, when a row
    /// already names `old` with another new id, when another row already
    /// names `new` as its new id, or when `old` and `new` are one id
    /// (`a_second_new_for_one_old_is_refused_and_changes_nothing`,
    /// `one_new_for_two_olds_is_refused`,
    /// `an_identity_never_replaces_itself`). A chain -- an old id that is
    /// another row's new id, or a new id that is another row's old id --
    /// is not refused (`a_chain_of_replacements_is_accepted_both_ways`).
    /// A storage error otherwise.
    pub fn write_replaces(&mut self, old: &EndpointId, new: &EndpointId) -> Result<(), StoreError> {
        self.lock().write_replaces(old, new)
    }

    /// Every row of the replaces record, in the order they were written.
    ///
    /// # Errors
    /// A storage error, or [`StoreError::Corrupt`] for an id that is not a
    /// derived `EndpointId`, which this build does not write.
    pub fn replaces(&self) -> Result<Vec<Replacement>, StoreError> {
        read(&self.lock().conn)
    }
}

/// Every row of the record on `conn`, in the order they were written: the
/// one statement both the open store and the read-only read
/// (`at_rest::replaces_read_only`) run.
pub(crate) fn read(conn: &rusqlite::Connection) -> Result<Vec<Replacement>, StoreError> {
    let mut stmt = conn
        .prepare("SELECT old_endpoint_id, new_endpoint_id, carried FROM replaces ORDER BY rowid")?;
    let rows = stmt.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, i64>(2)?,
        ))
    })?;
    rows.map(|row| {
        let (old, new, carried) = row?;
        let id = |s: String| {
            EndpointId::parse_derived(s).map_err(|e| StoreError::Corrupt(e.to_string()))
        };
        Ok(Replacement {
            old: id(old)?,
            new: id(new)?,
            carried: carried != 0,
        })
    })
    .collect()
}

impl Core {
    pub(crate) fn write_replaces(
        &mut self,
        old: &EndpointId,
        new: &EndpointId,
    ) -> Result<(), StoreError> {
        if old == new {
            return Err(StoreError::ReplacesConflict);
        }
        let written = (|| -> Result<bool, rusqlite::Error> {
            let tx = self.conn.transaction()?;
            // A row naming either id in the place this write would take:
            // the same pair is the one row that is no conflict.
            let held: Option<(String, String)> = tx
                .query_row(
                    "SELECT old_endpoint_id, new_endpoint_id FROM replaces
                      WHERE old_endpoint_id = ?1 OR new_endpoint_id = ?2",
                    params![old.as_str(), new.as_str()],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?;
            match held {
                Some((o, n)) if o == old.as_str() && n == new.as_str() => return Ok(true),
                Some(_) => return Ok(false),
                None => {}
            }
            tx.execute(
                "INSERT INTO replaces (old_endpoint_id, new_endpoint_id, carried)
                 VALUES (?1, ?2, 0)",
                params![old.as_str(), new.as_str()],
            )?;
            tx.commit()?;
            Ok(true)
        })();
        match written {
            Ok(true) => Ok(()),
            Ok(false) => Err(StoreError::ReplacesConflict),
            Err(e) => Err(self.note_failure(e)),
        }
    }
}
