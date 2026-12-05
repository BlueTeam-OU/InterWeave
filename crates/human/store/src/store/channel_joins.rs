// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! An identity's joined channels (schema v18; STATE.md's paragraph on an
//! identity's joined channels, A 2026-12-03; architect-cto's rulings of
//! 2026-12-05 for this build): one row per channel the identity joined by
//! an act of the client, the `ChannelId` and the local time of the
//! person's own Join, nothing of a post, at most [`CHANNEL_JOIN_CAP`] rows
//! under one identity with none evicted.
//!
//! Every call is the handle's identity's: a row is written under it and
//! read, counted and deleted under it alone
//! (`a_join_row_is_its_identitys_and_another_handle_reads_none_of_it`).
//! The rows are one of [`super::identity_rows`]' tables, so Remove takes
//! them and a replacement's new identity holds none of the old one's.

use rusqlite::params;

use interweave_transport_api::ChannelId;

use super::{Core, HumanStore, sql_timestamp};
use crate::StoreError;

/// At most this many join rows under one identity (STATE.md's paragraph on
/// an identity's joined channels): the 65th Join is refused, and a row is
/// never evicted to make room
/// (`the_65th_join_row_is_refused_and_no_row_is_evicted`).
pub const CHANNEL_JOIN_CAP: usize = 64;

/// What [`HumanStore::add_channel_join`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JoinWritten {
    /// The row was written.
    Added,
    /// The identity already held a row of the channel: nothing was
    /// written, the row's time is unchanged, and it is no 65th
    /// (`joining_a_channel_twice_keeps_one_row_and_is_no_65th`).
    Held,
    /// The identity holds [`CHANNEL_JOIN_CAP`] rows of other channels:
    /// nothing was written and no row was evicted.
    Full,
}

/// One join row of the handle's identity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelJoin {
    /// The channel joined.
    pub channel: ChannelId,
    /// The local time of the person's Join at the row's commit, in
    /// milliseconds: the list's order, nothing else.
    pub joined_at: u64,
}

impl HumanStore {
    /// Write the row saying this handle's identity joined `channel` at
    /// `at_ms`. The identity's rows of OTHER channels are counted and the
    /// row inserted in one transaction, so two writes cannot both pass the
    /// bound; a row already held answers [`JoinWritten::Held`], also at
    /// the bound, and keeps its time.
    ///
    /// # Errors
    /// [`StoreError::TimestampOutOfRange`] for a time past `i64::MAX`, or
    /// a storage error, with nothing written.
    pub fn add_channel_join(
        &mut self,
        channel: &ChannelId,
        at_ms: u64,
    ) -> Result<JoinWritten, StoreError> {
        self.lock().add_channel_join(channel, at_ms)
    }

    /// Every join row of this handle's identity, ordered by its time and
    /// then by the channel.
    ///
    /// # Errors
    /// A storage error, or [`StoreError::Corrupt`] for a row whose channel
    /// is not a `ChannelId` or whose time is negative, neither of which
    /// this build writes.
    pub fn channel_joins(&self) -> Result<Vec<ChannelJoin>, StoreError> {
        self.lock().channel_joins()
    }
}

impl Core {
    pub(crate) fn add_channel_join(
        &mut self,
        channel: &ChannelId,
        at_ms: u64,
    ) -> Result<JoinWritten, StoreError> {
        let at = sql_timestamp("at_ms", at_ms)?;
        let local = self.identity.as_str();
        let written = (|| -> Result<JoinWritten, rusqlite::Error> {
            let tx = self.conn.transaction()?;
            // The OTHER rows are counted, so a channel already held is not
            // counted against the bound twice and is answered at it; the
            // count and the insert share one transaction.
            let others: i64 = tx.query_row(
                "SELECT COUNT(*) FROM channel_joins
                  WHERE local_endpoint_id = ?1 AND channel_id <> ?2",
                params![local, channel.as_str()],
                |r| r.get(0),
            )?;
            if usize::try_from(others).map_or(true, |n| n >= CHANNEL_JOIN_CAP) {
                return Ok(JoinWritten::Full);
            }
            let inserted = tx.execute(
                "INSERT INTO channel_joins (local_endpoint_id, channel_id, joined_at)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT(local_endpoint_id, channel_id) DO NOTHING",
                params![local, channel.as_str(), at],
            )?;
            tx.commit()?;
            Ok(if inserted == 0 {
                JoinWritten::Held
            } else {
                JoinWritten::Added
            })
        })();
        written.map_err(|e| self.note_failure(e))
    }

    pub(crate) fn channel_joins(&self) -> Result<Vec<ChannelJoin>, StoreError> {
        let mut stmt = self.conn.prepare(
            "SELECT channel_id, joined_at FROM channel_joins
              WHERE local_endpoint_id = ?1
              ORDER BY joined_at, channel_id",
        )?;
        let rows = stmt.query_map(params![self.identity.as_str()], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
        })?;
        rows.map(|row| {
            let (channel, at) = row?;
            Ok(ChannelJoin {
                channel: ChannelId::parse(channel)
                    .map_err(|e| StoreError::Corrupt(e.to_string()))?,
                joined_at: u64::try_from(at)
                    .map_err(|_| StoreError::Corrupt(format!("a join time of {at}")))?,
            })
        })
        .collect()
    }
}
