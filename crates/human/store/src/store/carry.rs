// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! A replacement's carry (STATE.md's replacement paragraph, A 2026-12-02;
//! design/2026-10-24-identity-key.md §5.3 step 2): the share-again list
//! of the new identity and the copy of the old identity's contacts,
//! written in ONE transaction that also marks the replaces record
//! carried, whole or not at all. A copy takes new contact ids and nothing
//! in a row says which contact it was copied from, so a copy resumed part
//! way would have no key to match on: the mark says the copy is done, and
//! a carry is never resumed.

use std::collections::HashMap;

use rusqlite::{OptionalExtension as _, Transaction, TransactionBehavior, params};

use interweave_transport_api::{EndpointId, TransportIdentity};

use super::contacts::new_contact_id;
use super::share_again::{SHARE_AGAIN_CAP, candidates, count_matches, insert_list, pending_json};
use super::{Core, HumanStore};
use crate::StoreError;

/// What a carry did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Carried {
    /// The list, the copy of contacts and the mark were written:
    /// `listed` rows in the list, `left` the matching conversations the
    /// list does not hold (the matching count less `listed`).
    Written {
        /// Rows written to the share-again list.
        listed: u64,
        /// Matching conversations past the bound, not listed.
        left: u64,
    },
    /// More conversations match than the list holds AND than the
    /// person's confirmation counted: nothing was written, the record is
    /// not carried, and the person is to be asked again with `matching`.
    Grew {
        /// The conversations that match now.
        matching: u64,
    },
}

impl HumanStore {
    /// Carry the old identity `old` to its replacement `new`: write
    /// `new`'s share-again list, copy `old`'s contacts under `new`, and
    /// mark the replaces record carried, in ONE immediate transaction, so
    /// either all three are in the store or none is
    /// (`a_carry_writes_the_list_the_contacts_and_the_mark_in_one_go`,
    /// `a_carry_refused_inside_its_transaction_writes_nothing`).
    ///
    /// `pending` is the routes the client holds an own-card row of `old`
    /// queued on, as `(peer, endpoint, at_ms)`, and `told` the matching
    /// count the person's confirmation showed (0 where none was shown,
    /// as for a replacement finished after the process ended). The
    /// matching conversations are counted again inside the transaction,
    /// by the predicate [`Self::share_again_matches`] reads. Where more
    /// match than [`SHARE_AGAIN_CAP`] and more than `told`, a row would go
    /// unlisted that the person was not told of: nothing is written and
    /// the answer is [`Carried::Grew`] with the new count
    /// (`a_carry_that_grew_past_the_bound_and_the_count_told_writes_nothing`).
    /// Otherwise the list is the first [`SHARE_AGAIN_CAP`] candidates in
    /// [`Self::share_again_candidates`]' order
    /// (`a_carry_past_the_bound_within_the_count_told_writes_the_first_4096`,
    /// `a_carry_with_fewer_matches_than_told_writes_them_all`).
    ///
    /// The copy: every `contacts` row of `old` becomes a row under `new`
    /// with a fresh `contact_id`, every other column carried as stored --
    /// `display_name`, `name_key`, `shape_key`, `compat_shape_key`,
    /// `name_source`, `name_at`, `photo`, `photo_source`, `photo_at`,
    /// `notes`, `created_at`, `updated_at` -- and every `contact_routes`
    /// row of it a row of the copy under `new`, with `peer_id`,
    /// `endpoint_id`, `identity_key`, `device_label`, `verification_note`
    /// and `last_seen` carried
    /// (`copied_contacts_take_new_ids_and_every_column_but_the_ids`). A
    /// route `new` already holds is not copied, and `new`'s own row of it
    /// is kept; a route that would take `new` past the per-peer endpoint
    /// bound is not copied, routes taken in the copy's stated order (by
    /// peer, then endpoint); a contact left with no route to copy is not
    /// created
    /// (`a_route_the_new_identity_holds_is_not_copied_and_its_row_is_kept`,
    /// `the_copy_skips_past_the_per_peer_bound_in_its_order`).
    /// Every copied route's pair is indexed under `new` as a bare
    /// conversation-index row, as a route `accept_card` creates is
    /// (`every_copied_route_is_indexed_under_the_new_identity`); no
    /// other conversation-index row, and no message or card row, is
    /// copied, and `old`'s rows are not changed
    /// (`a_carry_leaves_the_old_identitys_rows_as_they_were`).
    ///
    /// # Errors
    /// Each with nothing written: [`StoreError::NoReplacement`] when no
    /// replaces row names `old` with `new`
    /// (`a_carry_needs_the_record_naming_both_ids`);
    /// [`StoreError::ShareAgainWritten`] when the record is already
    /// carried or `new` already holds list rows, also after the person
    /// closed the list (`a_list_is_written_once`);
    /// [`StoreError::TimestampOutOfRange`] for a pending time past
    /// `i64::MAX`; a storage error.
    pub fn carry(
        &mut self,
        old: &EndpointId,
        new: &EndpointId,
        pending: &[(TransportIdentity, EndpointId, u64)],
        told: u64,
    ) -> Result<Carried, StoreError> {
        let pending = pending_json(pending)?;
        self.lock().carry(old, new, &pending, told)
    }
}

impl Core {
    pub(crate) fn carry(
        &mut self,
        old: &EndpointId,
        new: &EndpointId,
        pending: &str,
        told: u64,
    ) -> Result<Carried, StoreError> {
        let carried = (|| -> Result<Carried, StoreError> {
            let tx = self
                .conn
                .transaction_with_behavior(TransactionBehavior::Immediate)?;
            let mark: Option<i64> = tx
                .query_row(
                    "SELECT carried FROM replaces
                      WHERE old_endpoint_id = ?1 AND new_endpoint_id = ?2",
                    params![old.as_str(), new.as_str()],
                    |r| r.get(0),
                )
                .optional()?;
            let Some(mark) = mark else {
                return Err(StoreError::NoReplacement);
            };
            let held: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM share_again WHERE local_endpoint_id = ?1)",
                params![new.as_str()],
                |r| r.get(0),
            )?;
            if mark != 0 || held {
                return Err(StoreError::ShareAgainWritten);
            }
            let matching = count_matches(&tx, old, pending)?;
            let cap = u64::try_from(SHARE_AGAIN_CAP).unwrap_or(u64::MAX);
            if matching > cap && matching > told {
                // Dropping `tx` rolls it back; nothing was written yet.
                return Ok(Carried::Grew { matching });
            }
            let list = candidates(&tx, old, pending, SHARE_AGAIN_CAP)?;
            insert_list(&tx, new, &list)?;
            copy_contacts(&tx, old, new)?;
            tx.execute(
                "UPDATE replaces SET carried = 1
                  WHERE old_endpoint_id = ?1 AND new_endpoint_id = ?2",
                params![old.as_str(), new.as_str()],
            )?;
            tx.commit()?;
            let listed = u64::try_from(list.len()).unwrap_or(u64::MAX);
            Ok(Carried::Written {
                listed,
                left: matching.saturating_sub(listed),
            })
        })();
        carried.map_err(|e| self.note_store_failure(e))
    }
}

/// `old`'s routes (`?1`) that no `contact_routes` row of `new` (`?2`)
/// holds, in THE COPY'S ORDER: by peer, then endpoint, as stored. The
/// order decides which routes the per-peer bound skips, so it is the same
/// on every run and on a carry finished after the process ended
/// (architect-cto's ruling of 2026-12-02 on the copy at the bound,
/// condition 2; `the_copy_skips_past_the_per_peer_bound_in_its_order`).
const UNHELD_ROUTES: &str = "
    SELECT r.contact_id, r.peer_id, r.endpoint_id FROM contact_routes r
     WHERE r.local_endpoint_id = ?1
       AND NOT EXISTS (
           SELECT 1 FROM contact_routes held
            WHERE held.local_endpoint_id = ?2
              AND held.peer_id = r.peer_id
              AND held.endpoint_id = r.endpoint_id)
     ORDER BY r.peer_id, r.endpoint_id";

/// Whether `new` (`?1`) already holds `endpoint` (`?3`) of `peer` (`?2`)
/// in its conversation index: an endpoint the per-peer bound counts
/// already, which a route to it does not add to.
const INDEXED: &str = "
    SELECT EXISTS (SELECT 1 FROM conversation_index INDEXED BY conversation_index_by_peer
                    WHERE local_endpoint_id = ?1 AND peer_id = ?2 AND endpoint_id = ?3)";

/// Copy `old`'s contacts under `new` inside `tx`, as [`HumanStore::carry`]
/// says: fresh ids, every other column carried, a route `new` holds
/// skipped, a route past the per-peer bound skipped, and a contact with no
/// route left not created.
///
/// The bound (STATE.md v14: at most `MAX_ENDPOINTS` distinct remote
/// endpoints per remote `PeerId` under one local identity, over its index
/// and routes) is counted HERE, inside the carry's transaction: no
/// transport client stands before this writer, as it stands before a
/// card's or a send's. A route whose endpoint `new` does not hold is
/// copied only while `new` holds fewer than `MAX_ENDPOINTS` endpoints of
/// its peer; the route copied is indexed in the same step, so the next
/// route of that peer is counted with it
/// (`the_copy_skips_past_the_per_peer_bound_in_its_order`). A skipped
/// route takes no index row, the index being what the bound counts.
fn copy_contacts(
    tx: &Transaction<'_>,
    old: &EndpointId,
    new: &EndpointId,
) -> Result<(), StoreError> {
    let routes: Vec<(String, String, String)> = {
        let mut stmt = tx.prepare(UNHELD_ROUTES)?;
        let rows = stmt.query_map(params![old.as_str(), new.as_str()], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })?;
        rows.collect::<rusqlite::Result<_>>()?
    };
    let bound = i64::try_from(interweave_profile_config::MAX_ENDPOINTS).unwrap_or(i64::MAX);
    let mut copies: HashMap<String, String> = HashMap::new();
    for (contact, peer_text, endpoint_text) in routes {
        let indexed: bool = tx.query_row(
            INDEXED,
            params![new.as_str(), peer_text, endpoint_text],
            |r| r.get(0),
        )?;
        if !indexed {
            let held: i64 = tx.query_row(
                super::window::ENDPOINT_COUNT,
                params![new.as_str(), peer_text],
                |r| r.get(0),
            )?;
            if held >= bound {
                continue;
            }
        }
        let copy = if let Some(copy) = copies.get(&contact) {
            copy.clone()
        } else {
            let copy = new_contact_id();
            tx.execute(
                "INSERT INTO contacts
                         (contact_id, local_endpoint_id, display_name, name_key, shape_key,
                          compat_shape_key, name_source, name_at, photo, photo_source,
                          photo_at, notes, created_at, updated_at)
                     SELECT ?3, ?4, display_name, name_key, shape_key,
                            compat_shape_key, name_source, name_at, photo, photo_source,
                            photo_at, notes, created_at, updated_at
                       FROM contacts WHERE contact_id = ?1 AND local_endpoint_id = ?2",
                params![contact, old.as_str(), copy, new.as_str()],
            )?;
            copies.insert(contact.clone(), copy.clone());
            copy
        };
        tx.execute(
            "INSERT INTO contact_routes
                 (contact_id, local_endpoint_id, peer_id, endpoint_id, identity_key,
                  device_label, verification_note, last_seen)
             SELECT ?5, ?4, peer_id, endpoint_id, identity_key,
                    device_label, verification_note, last_seen
               FROM contact_routes
              WHERE contact_id = ?1 AND local_endpoint_id = ?2
                AND peer_id = ?3 AND endpoint_id = ?6",
            params![
                contact,
                old.as_str(),
                peer_text,
                new.as_str(),
                copy,
                endpoint_text
            ],
        )?;
        index_copied_route(tx, new, &peer_text, &endpoint_text)?;
    }
    Ok(())
}

/// Index a route the copy wrote under `new`, as `accept_card` indexes a
/// route it creates: a route's pair is in the index with it, so a later
/// delete of the route forgets nothing and the per-peer bound counts it
/// (STATE.md v14, #492's review F6;
/// `every_copied_route_is_indexed_under_the_new_identity`). The row is
/// bare: no share, no title, no activity.
fn index_copied_route(
    tx: &Transaction<'_>,
    new: &EndpointId,
    peer: &str,
    endpoint: &str,
) -> Result<(), StoreError> {
    let peer = TransportIdentity::parse(peer)
        .map_err(|_| StoreError::Corrupt("a copied route's peer".to_owned()))?;
    let endpoint = EndpointId::parse_derived(endpoint)
        .map_err(|_| StoreError::Corrupt("a copied route's endpoint".to_owned()))?;
    super::window::index_direct(tx, new.as_str(), &peer, &endpoint)?;
    Ok(())
}
