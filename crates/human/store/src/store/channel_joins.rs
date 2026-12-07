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
//!
//! A Leave ([`HumanStore::leave_channel`]) deletes the row and cancels the
//! identity's pending posts to the channel in the row's transaction
//! (RETENTION.md's edge for a cancel by the person, which the Leave is once
//! its confirmation said how many there are), and keeps nothing of
//! itself: no tombstone, no unread or kept row changed. It carries both
//! counts the confirmation told ([`LeaveTold`]) and counts both again in
//! that transaction: more posts in all, or more of them holding an
//! attempt, refuses it with nothing deleted (STATE.md, A 2026-12-07).

use rusqlite::{TransactionBehavior, params};

use interweave_transport_api::ChannelId;

use super::{Core, HumanStore, sql_timestamp};
use crate::StoreError;
use crate::records::RowId;

/// What a Leave's confirmation counts for one channel of the handle's
/// identity ([`HumanStore::leave_counts`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LeaveCounts {
    /// Unread rows of the channel, of a kind this build shows: what
    /// [`HumanStore::unread_counts`] counts for it.
    pub unread: u64,
    /// Kept rows of the channel, of a kind this build shows.
    pub kept: u64,
    /// Pending outbound posts to the channel: what the Leave cancels.
    pub pending: u64,
}

/// One pending outbound post to a channel, as a Leave's confirmation reads
/// it ([`HumanStore::channel_pending`]): the row and whether an attempt
/// was made, nothing of the post.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChannelPending {
    /// The pending outbound row.
    pub row_id: RowId,
    /// Whether the row records an attempt (`attempts > 0`).
    pub attempted: bool,
}

/// The two counts a Leave's confirmation told the person, which
/// [`HumanStore::leave_channel`] holds its recount to (STATE.md, A
/// 2026-12-07).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LeaveTold {
    /// The pending posts to the channel, in all.
    pub pending: u64,
    /// Of `pending`, those told as posts an attempt of which may have
    /// reached the channel.
    pub may_have_reached: u64,
}

/// What [`HumanStore::leave_channel`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Left {
    /// The row and the pending posts are deleted, in one transaction:
    /// `cancelled` names the pending rows deleted, in row order.
    Done {
        /// The pending outbound rows the Leave cancelled.
        cancelled: Vec<RowId>,
    },
    /// The identity holds no row of the channel: nothing was deleted.
    NotJoined,
    /// More pending posts stand than the person was told of, or more of
    /// them hold an attempt than were told as posts that may have reached
    /// the channel: nothing was deleted, and both recounts are said.
    MorePending {
        /// The pending posts to the channel at the Leave's transaction.
        pending: u64,
        /// Of `pending`, those holding an attempt (`attempts > 0`) at the
        /// Leave's transaction.
        attempted: u64,
    },
}

/// The three counts of [`LeaveCounts`], the identity `?1` and the channel
/// `?2`; the inbound two from the `_by_kind` indexes, as the badge's are.
const LEAVE_COUNTS: &str =
    "SELECT (SELECT COUNT(*) FROM unread_inbound INDEXED BY unread_inbound_by_kind
              WHERE local_endpoint_id = ?1 AND kind IN ('text', 'card') AND channel_id = ?2),
            (SELECT COUNT(*) FROM kept_inbound INDEXED BY kept_inbound_by_kind
              WHERE local_endpoint_id = ?1 AND kind IN ('text', 'card') AND channel_id = ?2),
            (SELECT COUNT(*) FROM pending_outbound
              WHERE local_endpoint_id = ?1 AND channel_id = ?2)";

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

    /// The counts a Leave of `channel` says to the person, for this
    /// handle's identity alone (`the_leave_counts_are_the_channels_and_the_identitys`).
    ///
    /// # Errors
    /// A storage error.
    pub fn leave_counts(&self, channel: &ChannelId) -> Result<LeaveCounts, StoreError> {
        self.lock().leave_counts(channel)
    }

    /// This handle's identity's pending posts to `channel`, in row order,
    /// each its row and whether an attempt was made: what a Leave's
    /// confirmation needs to say how many may have reached the channel.
    /// No payload is read and no page bound applies, so the identity's
    /// pending rows elsewhere -- in any number -- neither refuse nor
    /// change the read
    /// (`the_channels_pending_rows_are_its_own_and_unbounded_by_the_identitys_others`).
    ///
    /// # Errors
    /// A storage error.
    pub fn channel_pending(&self, channel: &ChannelId) -> Result<Vec<ChannelPending>, StoreError> {
        self.lock().channel_pending(channel)
    }

    /// Leave `channel`: delete this identity's row of it and its pending
    /// posts to it, in ONE immediate transaction that counts the pending
    /// posts again
    /// (`a_leave_refused_at_its_last_statement_keeps_the_row_and_every_pending_post`).
    /// `told` is what the person's confirmation said: where more pending
    /// posts stand now than `told.pending`
    /// (`leave_with_more_pending_than_told_deletes_nothing_and_says_how_many`),
    /// or, the total no higher, more of them hold an attempt than
    /// `told.may_have_reached`
    /// (`a_leave_refused_for_an_attempt_gained_since_the_count_deletes_nothing`),
    /// the Leave deletes nothing and answers [`Left::MorePending`]. Fewer
    /// in either is no refusal, and so is a post without an attempt that
    /// stands where one with an attempt was told, the total no higher (`fewer_attempted_than_told_with_more_unattempted_leaves`,
    /// `fewer_in_both_counts_leaves`).
    /// Without a row it deletes nothing and answers [`Left::NotJoined`]
    /// (`leave_of_a_channel_with_no_row_deletes_nothing`). No unread or
    /// kept row changes (`leave_keeps_the_unread_and_kept_rows_of_the_channel`),
    /// and another identity's row and posts stay
    /// (`leave_under_one_identity_keeps_the_other_identitys_row_and_pending_posts`).
    ///
    /// After the commit the write-ahead log is truncated as a release's
    /// is, so the cancelled posts are in neither file when the call
    /// returns (`a_leaves_cancelled_posts_are_in_neither_file_when_it_returns`);
    /// a truncate that fails does not undo the committed Leave.
    ///
    /// # Errors
    /// A storage error, with nothing deleted.
    pub fn leave_channel(
        &mut self,
        channel: &ChannelId,
        told: LeaveTold,
    ) -> Result<Left, StoreError> {
        self.lock().leave_channel(channel, told)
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

    pub(crate) fn leave_counts(&self, channel: &ChannelId) -> Result<LeaveCounts, StoreError> {
        let (unread, kept, pending): (i64, i64, i64) = self.conn.query_row(
            LEAVE_COUNTS,
            params![self.identity.as_str(), channel.as_str()],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;
        Ok(LeaveCounts {
            unread: u64::try_from(unread).unwrap_or(0),
            kept: u64::try_from(kept).unwrap_or(0),
            pending: u64::try_from(pending).unwrap_or(0),
        })
    }

    pub(crate) fn channel_pending(
        &self,
        channel: &ChannelId,
    ) -> Result<Vec<ChannelPending>, StoreError> {
        let mut stmt = self.conn.prepare(
            "SELECT row_id, attempts > 0 FROM pending_outbound
              WHERE local_endpoint_id = ?1 AND channel_id = ?2
              ORDER BY row_id",
        )?;
        let rows = stmt.query_map(params![self.identity.as_str(), channel.as_str()], |r| {
            Ok(ChannelPending {
                row_id: RowId::from_stored(r.get::<_, i64>(0)?),
                attempted: r.get(1)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub(crate) fn leave_channel(
        &mut self,
        channel: &ChannelId,
        told: LeaveTold,
    ) -> Result<Left, StoreError> {
        let local = self.identity.as_str();
        let left = (|| -> rusqlite::Result<Left> {
            // Immediate, so the pending posts counted here are the ones
            // deleted: no other writer lands between the count and the
            // delete. Every early return drops `tx`, which rolls back.
            let tx = self
                .conn
                .transaction_with_behavior(TransactionBehavior::Immediate)?;
            let joined: bool = tx.query_row(
                "SELECT EXISTS (SELECT 1 FROM channel_joins
                                 WHERE local_endpoint_id = ?1 AND channel_id = ?2)",
                params![local, channel.as_str()],
                |r| r.get(0),
            )?;
            if !joined {
                return Ok(Left::NotJoined);
            }
            let rows: Vec<(RowId, bool)> = {
                let mut stmt = tx.prepare(
                    "SELECT row_id, attempts > 0 FROM pending_outbound
                      WHERE local_endpoint_id = ?1 AND channel_id = ?2
                      ORDER BY row_id",
                )?;
                stmt.query_map(params![local, channel.as_str()], |r| {
                    Ok((RowId::from_stored(r.get::<_, i64>(0)?), r.get(1)?))
                })?
                .collect::<Result<_, _>>()?
            };
            let pending = u64::try_from(rows.len()).unwrap_or(u64::MAX);
            let attempted =
                u64::try_from(rows.iter().filter(|(_, a)| *a).count()).unwrap_or(u64::MAX);
            // Both counts the person was told hold: a post that gained its
            // first attempt while the confirmation stood open was told as
            // unsent, which no post that may have reached is said to be.
            if pending > told.pending || attempted > told.may_have_reached {
                return Ok(Left::MorePending { pending, attempted });
            }
            let cancelled: Vec<RowId> = rows.into_iter().map(|(row, _)| row).collect();
            tx.execute(
                "DELETE FROM pending_outbound WHERE local_endpoint_id = ?1 AND channel_id = ?2",
                params![local, channel.as_str()],
            )?;
            // The row last, where the one-transaction test plants its
            // refusal.
            tx.execute(
                "DELETE FROM channel_joins WHERE local_endpoint_id = ?1 AND channel_id = ?2",
                params![local, channel.as_str()],
            )?;
            tx.commit()?;
            Ok(Left::Done { cancelled })
        })();
        match left {
            Ok(done @ Left::Done { .. }) => {
                self.release_done();
                Ok(done)
            }
            Ok(other) => Ok(other),
            Err(e) => Err(self.note_failure(e)),
        }
    }
}
