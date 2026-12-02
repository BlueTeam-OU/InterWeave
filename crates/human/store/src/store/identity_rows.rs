// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! One identity's rows, deleted together: the store's step of Remove
//! (ADR-0061 decision 7, A 2026-11-28; STATE.md schema v14 and the
//! paragraph on one client process, several identities), and the ids that
//! hold rows, which the clean-up of an identity that cannot come back
//! reads (ADR-0061 decision 7, A 2026-11-24).
//!
//! Every table of an identity's rows is named here, in [`IDENTITY_TABLES`]
//! and `own_cards`, rather than found at run time: a table added later
//! with a `local_endpoint_id` column fails
//! `removing_an_identitys_rows_leaves_no_row_under_its_id_in_any_table`
//! until it is named, so a new table is a decision about Remove and not an
//! accident of a query.
//!
//! The pending-add record is no identity's row (STATE.md's pending-add
//! paragraph): an id it names is not an identity yet, and neither the
//! deletion nor the ids read here take or count it
//! (`a_pending_add_record_is_never_taken`,
//! `the_ids_with_rows_are_each_named_once_and_a_record_names_none`). The
//! replaces record and the share-again list of STATE.md's replacement
//! paragraph are not in the store, so there is no row of them to delete.

use rusqlite::{TransactionBehavior, params};

use interweave_transport_api::EndpointId;

use super::{Core, HumanStore, LAST_FRONT_SETTING};
use crate::StoreError;

/// The tables whose every row is one local identity's, by their
/// `local_endpoint_id` (schema v14). `contact_routes` before `contacts`,
/// so no delete leans on the cascade of the routes' foreign key.
const IDENTITY_TABLES: &[&str] = &[
    "pending_outbound",
    "unread_inbound",
    "kept_inbound",
    "read_pairs",
    "contact_routes",
    "contacts",
    "conversation_index",
    // The share-again list is the NEW identity's (schema v16), deleted
    // with its Remove (STATE.md's replacement paragraph).
    "share_again",
];

impl HumanStore {
    /// Delete every row of the local identity `endpoint`, whichever
    /// handle asks: its pending outbound (attempted no further), its
    /// unread and kept messages, its read pairs, its contacts and their
    /// routes, its conversations' index rows and its own card, and the
    /// `settings` row of the identity last in front when that row names
    /// `endpoint`. All in ONE transaction, so a failure at any statement
    /// leaves every row as it was
    /// (`a_refusal_at_the_last_statement_keeps_every_row_and_the_last_front_row`);
    /// another identity's rows of the same route or channel stay
    /// (`another_identitys_rows_of_the_same_route_and_channel_stay`).
    ///
    /// The transaction takes the write lock at its start and waits for it
    /// once, at most the store's busy timeout; a lock still held then is
    /// the error, and nothing is tried again
    /// (`a_delete_that_meets_a_held_write_lock_waits_once_and_keeps_every_row`).
    /// After the commit the write-ahead log is truncated as a release's
    /// is, so the deleted content is in neither file when the call returns
    /// (`deleted_content_is_in_neither_file_when_the_delete_returns`); a
    /// truncate that fails does not undo the committed delete, and the
    /// next release, open or close truncates again.
    ///
    /// # Errors
    /// A storage error, with no row deleted.
    pub fn remove_identity_rows(&mut self, endpoint: &EndpointId) -> Result<(), StoreError> {
        self.lock().remove_identity_rows(endpoint)
    }

    /// Every local identity that holds a row in any table
    /// [`Self::remove_identity_rows`] deletes from, each once, sorted: what
    /// the clean-up rule asks of the store before it deletes the rows of
    /// an id the endpoint list lacks. An id the pending-add record names
    /// is not counted by that row, and the `settings` row of the identity
    /// last in front is not counted either: the root resolves a row naming
    /// an identity it does not hold to another.
    ///
    /// # Errors
    /// A storage error, or [`StoreError::Corrupt`] for an id that is not a
    /// derived `EndpointId`, which this build does not write.
    pub fn identities_with_rows(&self) -> Result<Vec<EndpointId>, StoreError> {
        self.lock().identities_with_rows()
    }
}

impl Core {
    pub(crate) fn remove_identity_rows(&mut self, endpoint: &EndpointId) -> Result<(), StoreError> {
        let id = endpoint.as_str();
        let deleted = (|| -> Result<(), rusqlite::Error> {
            let tx = self
                .conn
                .transaction_with_behavior(TransactionBehavior::Immediate)?;
            for table in IDENTITY_TABLES {
                tx.execute(
                    &format!("DELETE FROM {table} WHERE local_endpoint_id = ?1"),
                    params![id],
                )?;
            }
            tx.execute("DELETE FROM own_cards WHERE endpoint_id = ?1", params![id])?;
            tx.execute(
                "DELETE FROM settings WHERE key = ?1 AND value = ?2",
                params![LAST_FRONT_SETTING, id],
            )?;
            tx.commit()
        })();
        match deleted {
            Ok(()) => {
                self.release_done();
                Ok(())
            }
            Err(e) => Err(self.note_failure(e)),
        }
    }

    pub(crate) fn identities_with_rows(&self) -> Result<Vec<EndpointId>, StoreError> {
        let union = IDENTITY_TABLES
            .iter()
            .map(|table| format!("SELECT local_endpoint_id FROM {table}"))
            .chain(std::iter::once(
                "SELECT endpoint_id FROM own_cards".to_owned(),
            ))
            .collect::<Vec<_>>()
            .join(" UNION ");
        let mut stmt = self.conn.prepare(&format!("{union} ORDER BY 1"))?;
        let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
        rows.map(|row| {
            EndpointId::parse_derived(row?).map_err(|e| StoreError::Corrupt(e.to_string()))
        })
        .collect()
    }
}
