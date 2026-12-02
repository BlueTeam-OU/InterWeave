// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The share-again list (schema v16; STATE.md's replacement paragraph,
//! ADR-0067 decision 5 as amended 2026-12-01): the remote routes of the
//! old identity's conversations in which its card was or may have been
//! shared, with their order, stored under the NEW identity's
//! `local_endpoint_id` before the old identity's rows are deleted. No
//! title and no message. Written by a replacement's carry
//! ([`HumanStore::carry`]), with the copy of the old identity's contacts,
//! and by nothing else. A row is deleted when the new card is shared on
//! it ([`HumanStore::mark_card_shared`]), all of them when the person
//! closes the list ([`HumanStore::clear_share_again`]) and with the new
//! identity's Remove ([`HumanStore::remove_identity_rows`]).

use std::fmt::Write as _;

use rusqlite::{Connection, Transaction, params};

use interweave_transport_api::{EndpointId, TransportIdentity};

use super::{Core, HumanStore, sql_timestamp};
use crate::StoreError;

/// At most this many rows for one new identity: STATE.md's bound on the
/// share-again list (A 2026-12-01, ruled by architect-cto, REQUEST
/// 01a230c5-ce7f). The carry takes the first this many candidates
/// (`a_carry_past_the_bound_within_the_count_told_writes_the_first_4096`),
/// and the list's insert refuses a longer list whole, never truncating it
/// (`tests::a_list_over_the_bound_is_refused_and_nothing_is_written`).
pub const SHARE_AGAIN_CAP: usize = 4_096;

impl HumanStore {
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
    /// once. The same predicate as [`Self::share_again_candidates`] and
    /// as the carry's recount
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
        let pending = pending_json(pending)?;
        Ok(count_matches(&self.lock().conn, old, &pending)?)
    }

    /// The routes [`Self::share_again_matches`] counts, most recently
    /// shared first (the latest of a route's `card_shared_at` and its
    /// pending times), then by peer and endpoint, at most `limit` of
    /// them: the carry writes them with `limit` [`SHARE_AGAIN_CAP`]
    /// (`candidates_are_ordered_by_the_latest_share_then_by_route`,
    /// `the_candidates_at_the_bound_are_what_the_carry_writes`).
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
        let pending = pending_json(pending)?;
        candidates(&self.lock().conn, old, &pending, limit)
    }
}

/// THE ONE PREDICATE of a share-again candidate, read by the count, the
/// list and the carry's recount so they never disagree:
/// `candidates(peer_id, endpoint_id, at)`, one row per route, `at` its
/// latest time. `?1` is the old identity, `?2` the pending routes as a
/// JSON array of `[peer, endpoint, at]`. A channel conversation
/// (`channel_id` set, or no `endpoint_id`) is no route; another
/// identity's rows are not read.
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
pub(super) fn pending_json(
    pending: &[(TransportIdentity, EndpointId, u64)],
) -> Result<String, StoreError> {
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

/// How many candidates `old` has, `pending` as [`pending_json`] gives it:
/// on the store's connection for the confirmation's count, inside the
/// carry's transaction for its recount.
pub(super) fn count_matches(
    conn: &Connection,
    old: &EndpointId,
    pending: &str,
) -> rusqlite::Result<u64> {
    let n: i64 = conn.query_row(
        &format!("{CANDIDATES} SELECT COUNT(*) FROM candidates"),
        params![old.as_str(), pending],
        |r| r.get(0),
    )?;
    Ok(u64::try_from(n).unwrap_or(0))
}

/// The first `limit` candidates of `old` in the list's order.
pub(super) fn candidates(
    conn: &Connection,
    old: &EndpointId,
    pending: &str,
    limit: usize,
) -> Result<Vec<(TransportIdentity, EndpointId)>, StoreError> {
    let limit = i64::try_from(limit).unwrap_or(i64::MAX);
    let mut stmt = conn.prepare(&format!(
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

/// Insert `rows` as `new`'s list inside `tx`, the first at position 0:
/// the one statement that writes a list. A list of more than
/// [`SHARE_AGAIN_CAP`] rows is refused before any row is inserted
/// (`tests::a_list_over_the_bound_is_refused_and_nothing_is_written`); a
/// route given twice is refused by the table's key, and the caller's
/// transaction then keeps none of the rows before it
/// (`tests::a_route_given_twice_is_refused_and_nothing_is_written`).
pub(super) fn insert_list(
    tx: &Transaction<'_>,
    new: &EndpointId,
    rows: &[(TransportIdentity, EndpointId)],
) -> Result<(), StoreError> {
    if rows.len() > SHARE_AGAIN_CAP {
        return Err(StoreError::ShareAgainBound);
    }
    let mut insert = tx.prepare(
        "INSERT INTO share_again (local_endpoint_id, position, peer_id, endpoint_id)
         VALUES (?1, ?2, ?3, ?4)",
    )?;
    for (position, (peer, endpoint)) in (0_i64..).zip(rows) {
        insert.execute(params![
            new.as_str(),
            position,
            peer.as_str(),
            endpoint.as_str()
        ])?;
    }
    Ok(())
}

impl Core {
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

/// The list's insert, below the carry: the carry takes at most
/// [`SHARE_AGAIN_CAP`] candidates and each route once, so neither case
/// here is reachable through it, and these are what still holds the
/// insert to the bound and to one row per route.
#[cfg(test)]
mod tests {
    use super::{HumanStore, SHARE_AGAIN_CAP, insert_list};
    use crate::{StorageHealth, StoreError, StoreOptions};
    use interweave_test_support::endpoint_keys::endpoint_id;
    use interweave_transport_api::{EndpointId, TransportIdentity};

    const PEER: &str = "12D3KooWDpJ7As7BWAwRMfu1VU2WCqNjvq387JEYKDBj4kx6nXTN";

    fn routes(n: usize) -> Vec<(TransportIdentity, EndpointId)> {
        let peer = TransportIdentity::parse(PEER).expect("canonical peer");
        (0..n)
            .map(|i| (peer.clone(), endpoint_id(&format!("r{i}"))))
            .collect()
    }

    /// Insert `rows` for `new` in a transaction committed when the insert
    /// answers Ok, as the carry's is.
    fn insert(
        store: &HumanStore,
        rows: &[(TransportIdentity, EndpointId)],
    ) -> Result<(), StoreError> {
        let mut core = store.lock();
        let tx = core.conn.transaction()?;
        insert_list(&tx, &endpoint_id("new"), rows)?;
        tx.commit()?;
        Ok(())
    }

    fn memory() -> HumanStore {
        HumanStore::open_in_memory(&endpoint_id("human"), StoreOptions::default()).expect("opens")
    }

    /// More rows than the bound are refused by their own error, nothing
    /// written, the store neither degraded nor in recovery; the bound
    /// itself is written. Mutations: the cap check removed -- the 4,097
    /// rows are written; the check made after the rows -- they are
    /// inserted and kept.
    #[test]
    fn a_list_over_the_bound_is_refused_and_nothing_is_written() {
        assert_eq!(SHARE_AGAIN_CAP, 4_096);
        let store = memory();
        let list = routes(SHARE_AGAIN_CAP + 1);
        let refused = insert(&store, &list);
        assert!(
            matches!(refused, Err(StoreError::ShareAgainBound)),
            "{refused:?}"
        );
        assert!(!refused.expect_err("refused").needs_recovery());
        assert_eq!(store.health(), StorageHealth::Healthy);
        assert_eq!(
            store.share_again(&endpoint_id("new")).expect("read"),
            Vec::new()
        );

        insert(&store, &list[..SHARE_AGAIN_CAP]).expect("the bound itself");
        assert_eq!(
            store.share_again(&endpoint_id("new")).expect("read"),
            list[..SHARE_AGAIN_CAP]
        );
    }

    /// A route given twice is refused by the table's key, and the
    /// transaction keeps none of the rows before it.
    #[test]
    fn a_route_given_twice_is_refused_and_nothing_is_written() {
        let store = memory();
        let mut list = routes(2);
        list.push(list[0].clone());
        let refused = insert(&store, &list);
        assert!(refused.is_err(), "{refused:?}");
        assert_eq!(store.health(), StorageHealth::Healthy);
        assert_eq!(
            store.share_again(&endpoint_id("new")).expect("read"),
            Vec::new()
        );
    }
}
