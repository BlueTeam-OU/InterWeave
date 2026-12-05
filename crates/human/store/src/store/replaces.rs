// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The replaces record (schema v16, its second mark v17; STATE.md's
//! replacement paragraph, ADR-0067 decision 5, ADR-0061 decision 7): one
//! row saying that the identity with one local `EndpointId` replaces the
//! identity with another, whether the share-again list was carried to the
//! new one, and whether the replacement turned the old one off.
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
    /// Whether the replacement's last step turned `old` off and that
    /// turning off was answered: set by [`HumanStore::mark_turned_off`]
    /// and by nothing else (`the_second_mark_is_set_by_its_call_alone`).
    /// The client sets it for its first identity alone, which a
    /// replacement turns off and never removes (app-core's
    /// `replacing_the_first_turns_it_off_marks_and_keeps_the_record`); the
    /// store does not know which identity that is.
    pub turned_off: bool,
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

    /// Mark the row naming `old` turned off: the replacement's last step
    /// turned `old` off and the turning off was answered (STATE.md's
    /// replacement paragraph, A 2026-12-03). Marking a row already marked
    /// changes nothing and is accepted, so a mark retried after a lost
    /// answer is safe. Nothing else changes: the ids and `carried` stay.
    ///
    /// # Errors
    /// [`StoreError::NoReplacement`], with nothing written, when no row
    /// names `old` (`marking_a_record_no_row_names_writes_nothing`). A
    /// storage error otherwise, a store that refuses writes included
    /// (`a_store_refusing_writes_refuses_the_mark`).
    pub fn mark_turned_off(&mut self, old: &EndpointId) -> Result<(), StoreError> {
        self.lock().mark_turned_off(old)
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
///
/// A v16 file, which the read-only read meets before any open migrated it,
/// has no `turned_off` column: its rows read the mark unset, as migration
/// 17 writes them (`a_v16_store_read_only_reads_the_second_mark_unset`).
pub(crate) fn read(conn: &rusqlite::Connection) -> Result<Vec<Replacement>, StoreError> {
    let marked: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM pragma_table_info('replaces') WHERE name = 'turned_off')",
        [],
        |r| r.get(0),
    )?;
    let sql = if marked {
        "SELECT old_endpoint_id, new_endpoint_id, carried, turned_off FROM replaces ORDER BY rowid"
    } else {
        "SELECT old_endpoint_id, new_endpoint_id, carried, 0 FROM replaces ORDER BY rowid"
    };
    let mut stmt = conn.prepare(sql)?;
    let rows = stmt.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, i64>(2)?,
            r.get::<_, i64>(3)?,
        ))
    })?;
    rows.map(|row| {
        let (old, new, carried, turned_off) = row?;
        let id = |s: String| {
            EndpointId::parse_derived(s).map_err(|e| StoreError::Corrupt(e.to_string()))
        };
        Ok(Replacement {
            old: id(old)?,
            new: id(new)?,
            carried: carried != 0,
            turned_off: turned_off != 0,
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

    pub(crate) fn mark_turned_off(&mut self, old: &EndpointId) -> Result<(), StoreError> {
        let marked = self.conn.execute(
            "UPDATE replaces SET turned_off = 1 WHERE old_endpoint_id = ?1",
            params![old.as_str()],
        );
        match marked {
            Ok(0) => Err(StoreError::NoReplacement),
            Ok(_) => Ok(()),
            Err(e) => Err(self.note_failure(e)),
        }
    }
}
