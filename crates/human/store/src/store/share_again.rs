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

use std::fmt::Write as _;

use rusqlite::{OptionalExtension as _, params};

use interweave_transport_api::{EndpointId, TransportIdentity};

use super::{Core, HumanStore, sql_timestamp};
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

    /// How many routes the old identity `old`'s share-again list would
    /// hold with no bound: the client's count before a replacement's
    /// confirmation (STATE.md's replacement paragraph). A route is one of
    /// `old`'s direct conversations whose card share was recorded
    /// (`card_shared_at`), or one of `pending`, the routes the client
    /// holds a card queued on as `(peer, endpoint, at_ms)`; each route
    /// once. The same predicate as [`Self::share_again_candidates`]
    /// (`the_count_is_the_length_of_the_unbounded_candidates`).
    ///
    /// # Errors
    /// A storage error, or [`StoreError::TimestampOutOfRange`] for a
    /// pending time past `i64::MAX`.
    pub fn share_again_matches(
        &self,
        old: &EndpointId,
        pending: &[(TransportIdentity, EndpointId, u64)],
    ) -> Result<u64, StoreError> {
        self.lock().share_again_matches(old, pending)
    }

    /// The routes [`Self::share_again_matches`] counts, most recently
    /// shared first (the latest of a route's `card_shared_at` and its
    /// pending times), then by peer and endpoint, at most `limit` of
    /// them: the list a replacement writes with `limit`
    /// [`SHARE_AGAIN_CAP`]
    /// (`candidates_are_ordered_by_the_latest_share_then_by_route`).
    ///
    /// # Errors
    /// As [`Self::share_again_matches`]'s, or [`StoreError::Corrupt`] for
    /// a stored route this build does not write.
    pub fn share_again_candidates(
        &self,
        old: &EndpointId,
        pending: &[(TransportIdentity, EndpointId, u64)],
        limit: usize,
    ) -> Result<Vec<(TransportIdentity, EndpointId)>, StoreError> {
        self.lock().share_again_candidates(old, pending, limit)
    }
}

/// THE ONE PREDICATE of a share-again candidate, read by both the count
/// and the list so the two never disagree: `candidates(peer_id,
/// endpoint_id, at)`, one row per route, `at` its latest time. `?1` is the
/// old identity, `?2` the pending routes as a JSON array of `[peer,
/// endpoint, at]`. A channel conversation (`channel_id` set, or no
/// `endpoint_id`) is no route; another identity's rows are not read.
const CANDIDATES: &str = "
    WITH routes(peer_id, endpoint_id, at) AS (
        SELECT peer_id, endpoint_id, card_shared_at FROM conversation_index
         WHERE local_endpoint_id = ?1
           AND channel_id IS NULL
           AND endpoint_id IS NOT NULL
           AND card_shared_at IS NOT NULL
        UNION ALL
        SELECT json_extract(value, '$[0]'), json_extract(value, '$[1]'),
               json_extract(value, '$[2]')
          FROM json_each(?2)
    ),
    candidates(peer_id, endpoint_id, at) AS (
        SELECT peer_id, endpoint_id, MAX(at) FROM routes GROUP BY peer_id, endpoint_id
    )";

/// The pending routes as the JSON array [`CANDIDATES`] reads.
fn pending_json(pending: &[(TransportIdentity, EndpointId, u64)]) -> Result<String, StoreError> {
    let mut out = String::from("[");
    for (i, (peer, endpoint, at)) in pending.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        let at = sql_timestamp("pending at", *at)?;
        out.push('[');
        json_string(&mut out, peer.as_str());
        out.push(',');
        json_string(&mut out, endpoint.as_str());
        out.push(',');
        out.push_str(&at.to_string());
        out.push(']');
    }
    out.push(']');
    Ok(out)
}

/// `text` as a JSON string. The ids are canonical forms, but the escape
/// does not lean on that.
fn json_string(out: &mut String, text: &str) {
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if u32::from(c) < 0x20 => {
                // Writing to a String cannot fail.
                let _ = write!(out, "\\u{:04x}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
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

    pub(crate) fn share_again_matches(
        &self,
        old: &EndpointId,
        pending: &[(TransportIdentity, EndpointId, u64)],
    ) -> Result<u64, StoreError> {
        let pending = pending_json(pending)?;
        let n: i64 = self.conn.query_row(
            &format!("{CANDIDATES} SELECT COUNT(*) FROM candidates"),
            params![old.as_str(), pending],
            |r| r.get(0),
        )?;
        Ok(u64::try_from(n).unwrap_or(0))
    }

    pub(crate) fn share_again_candidates(
        &self,
        old: &EndpointId,
        pending: &[(TransportIdentity, EndpointId, u64)],
        limit: usize,
    ) -> Result<Vec<(TransportIdentity, EndpointId)>, StoreError> {
        let pending = pending_json(pending)?;
        let limit = i64::try_from(limit).unwrap_or(i64::MAX);
        let mut stmt = self.conn.prepare(&format!(
            "{CANDIDATES} SELECT peer_id, endpoint_id FROM candidates
              ORDER BY at DESC, peer_id, endpoint_id LIMIT ?3"
        ))?;
        let rows = stmt.query_map(params![old.as_str(), pending, limit], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })?;
        rows.map(|row| {
            let (peer, endpoint) = row?;
            route(&peer, &endpoint)
        })
        .collect()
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
