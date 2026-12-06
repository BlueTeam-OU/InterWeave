// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The start window's reads (`design/2026-10-27-start-window.md`; STATE.md
//! schema v10): one conversation's shown rows a page at a time, newest
//! first, and the counts the Chats list needs, so that opening the app
//! reads counts and pages, never every row. Each is served by a v10 index:
//! `the_window_reads_use_their_indexes` reads the pages' plans and
//! `the_counts_read_a_covering_index_alone` the counts'.

use rusqlite::params;

use interweave_transport_api::{ChannelId, EndpointId, TransportIdentity};

use super::{Core, HumanStore, InboundRow, sql_timestamp};
use crate::StoreError;
use crate::records::{BackupTable, Page, PageLimits, RowId, StoredInbound};

/// A conversation as the store's rows name it: a direct one by the peer and
/// the endpoint it asserted, a channel by its id alone, whoever published.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum StoreConversation {
    /// A peer's endpoint.
    Direct {
        /// The peer.
        peer: TransportIdentity,
        /// The endpoint it sent from.
        endpoint: EndpointId,
    },
    /// A broadcast channel.
    Channel(ChannelId),
}

/// Where a conversation's page ended: the next page is the rows older than
/// this one. The table is named because unread and kept rows have row ids
/// of their own (as a [`crate::BackupCursor`] names it).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowCursor {
    received_at: u64,
    table: BackupTable,
    row_id: RowId,
}

/// The order a page is read in: newest first from a point downward, or
/// oldest first from a point upward (a gap read from above, design §5.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Order {
    /// Newest first.
    NewestFirst,
    /// Oldest first.
    OldestFirst,
}

/// The rows a page may come from: older than one cursor, newer than
/// another, either unbounded at `None`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PageRange {
    /// Rows older than this one.
    pub older_than: Option<WindowCursor>,
    /// Rows newer than this one.
    pub newer_than: Option<WindowCursor>,
}

/// What one page of a conversation may hold: its records and bytes, and
/// at most `unread` unread rows when it is set -- a page shortened to the
/// room the session has left (design §7.1). Kept rows are not counted
/// there: reading them makes nothing session-only.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowLimits {
    /// Records and bytes.
    pub page: PageLimits,
    /// Unread rows, when bounded.
    pub unread: Option<usize>,
}

impl WindowCursor {
    /// The place of `row`, a row a page gave: kept when it has a keep time.
    #[must_use]
    pub const fn of(row: &StoredInbound) -> Self {
        Self::at(row.received_at, row.kept_at.is_some(), row.row_id)
    }

    /// The place of a row a page gave, from what a holder of the row
    /// keeps of it -- its time, whether it was kept, its id -- once the
    /// row itself is gone from memory (a gap's bound, design §5.1): the
    /// same cursor [`Self::of`] gives
    /// (`a_cursor_rebuilt_from_its_parts_continues_the_page`).
    #[must_use]
    pub const fn at(received_at: u64, kept: bool, row_id: RowId) -> Self {
        Self {
            received_at,
            table: if kept {
                BackupTable::Kept
            } else {
                BackupTable::Unread
            },
            row_id,
        }
    }
}

/// A cursor as a bound in `table`'s own terms, `(received_at, row_id)`
/// compared strictly: a row of a table ranked below the cursor's is on the
/// cursor's side at its instant too, one ranked above only past it -- the
/// same whichever side the bound is on.
fn bound(table: BackupTable, cursor: WindowCursor) -> Result<(i64, i64), StoreError> {
    let at = sql_timestamp("cursor received_at", cursor.received_at)?;
    Ok(match rank(table).cmp(&rank(cursor.table)) {
        std::cmp::Ordering::Equal => (at, cursor.row_id.get()),
        std::cmp::Ordering::Less => (at, i64::MAX),
        std::cmp::Ordering::Greater => (at, 0),
    })
}

/// A page of a conversation, and why it stopped
/// ([`HumanStore::conversation_window`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowPage {
    /// The rows, and the cursor of the next page when more remain.
    pub page: Page<StoredInbound, WindowCursor>,
    /// The page stopped because its unread room was used: the next row is
    /// unread. Never true when nothing remains.
    pub room_used: bool,
}

/// A conversation's unread count as the badge counts it (STATE.md schema
/// v10, A 2026-10-27 (ii)): its unread rows of a kind this build shows,
/// one per row. The table's key already makes two rows of one direct
/// conversation two messages, and two publishers reusing one id on a
/// channel are two items, so no distinct count is taken.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConversationUnread {
    /// The conversation.
    pub conversation: StoreConversation,
    /// Its unread messages and cards.
    pub unread: u64,
}

/// A conversation's kept count, counted as [`ConversationUnread`] is: its
/// kept rows of a kind this build shows, one per row. What tells a channel
/// conversation the identity left from one it still lists (STATE.md's
/// paragraph on an identity's joined channels).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConversationKept {
    /// The conversation.
    pub conversation: StoreConversation,
    /// Its kept messages and cards.
    pub kept: u64,
}

/// The inbound counts no conversation's summary carries, read in one
/// query from the kind indexes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct InboundCounts {
    /// Unread rows of a kind this build cannot show, counted apart: never
    /// an item, never in a badge; the hidden-rows line's count, with
    /// `hidden_kept` and the pending rows that do not decode.
    pub hidden_unread: u64,
    /// Kept rows of a kind this build cannot show.
    pub hidden_kept: u64,
    /// Kept rows of a kind this build shows: the command line's `status`
    /// says it, read with the summaries rather than from a listing
    /// (architect-cto's 01a18ecf Q1).
    pub kept: u64,
}

/// Shown rows of one table, by conversation, between two bounds, in
/// `order`. `{table}`, `{read}` and `{direction}` are literals of this
/// module; `{conversation}` is one of the two filters below, each of the
/// identity `?8` (schema v14).
fn page_sql(table: &str, conversation: &str, order: Order) -> String {
    let direction = match order {
        Order::NewestFirst => "DESC",
        Order::OldestFirst => "ASC",
    };
    let read = if table == "kept_inbound" {
        "read_at, kept_at"
    } else {
        "NULL, NULL"
    };
    format!(
        "SELECT row_id, app_message_id, source_peer, source_endpoint, channel_id,
                media_type, payload, received_at, {read}, kind
           FROM {table}
          WHERE {conversation} AND kind IN ('text', 'card')
            AND (received_at, row_id) < (?3, ?4)
            AND (received_at, row_id) > (?5, ?6)
          ORDER BY received_at {direction}, row_id {direction}
          LIMIT ?7"
    )
}

/// A direct conversation: the peer and its endpoint key, served by the
/// `_by_conversation` index. A broadcast row's endpoint key is empty, and a
/// direct row's never is, so no channel row matches.
const DIRECT: &str = "local_endpoint_id = ?8 AND source_peer = ?1 AND source_endpoint_key = ?2";

/// A channel: its key alone, served by the `_by_channel` index. `?2` is
/// unused and bound empty so both filters take the same parameters.
const CHANNEL: &str = "local_endpoint_id = ?8 AND channel_key = ?1 AND ?2 = ''";

/// The badge's count of direct conversations, and of channels, and the
/// hidden counts: each read from a `_by_kind` index alone, no row read
/// (schema v10), over the tables' own columns rather than their generated
/// `_key` forms, which SQLite recomputes from the row and so never reads
/// from an index alone, and named rather than left to the planner, which with no
/// statistics picks a narrower index and reads the rows. A kind this build
/// does not know -- a newer build's -- is
/// neither text nor card, so it is hidden rather than counted. Each of the
/// identity `?1`, which leads every `_by_kind` index (schema v14).
const DIRECT_COUNTS: &str = "SELECT source_peer, source_endpoint, COUNT(*)
   FROM unread_inbound INDEXED BY unread_inbound_by_kind
  WHERE local_endpoint_id = ?1 AND channel_id IS NULL AND source_endpoint IS NOT NULL
    AND kind IN ('text', 'card')
  GROUP BY source_peer, source_endpoint";
const CHANNEL_COUNTS: &str = "SELECT channel_id, COUNT(*)
   FROM unread_inbound INDEXED BY unread_inbound_by_kind
  WHERE local_endpoint_id = ?1 AND channel_id IS NOT NULL AND kind IN ('text', 'card')
  GROUP BY channel_id";
const KEPT_DIRECT_COUNTS: &str = "SELECT source_peer, source_endpoint, COUNT(*)
   FROM kept_inbound INDEXED BY kept_inbound_by_kind
  WHERE local_endpoint_id = ?1 AND channel_id IS NULL AND source_endpoint IS NOT NULL
    AND kind IN ('text', 'card')
  GROUP BY source_peer, source_endpoint";
const KEPT_CHANNEL_COUNTS: &str = "SELECT channel_id, COUNT(*)
   FROM kept_inbound INDEXED BY kept_inbound_by_kind
  WHERE local_endpoint_id = ?1 AND channel_id IS NOT NULL AND kind IN ('text', 'card')
  GROUP BY channel_id";
const INBOUND_COUNTS: &str =
    "SELECT (SELECT COUNT(*) FROM unread_inbound INDEXED BY unread_inbound_by_kind
              WHERE local_endpoint_id = ?1 AND kind NOT IN ('text', 'card')),
            (SELECT COUNT(*) FROM kept_inbound INDEXED BY kept_inbound_by_kind
              WHERE local_endpoint_id = ?1 AND kind NOT IN ('text', 'card')),
            (SELECT COUNT(*) FROM kept_inbound INDEXED BY kept_inbound_by_kind
              WHERE local_endpoint_id = ?1 AND kind IN ('text', 'card'))";

/// The conversations with a shown row: a direct one by its peer and
/// endpoint, a channel by its id, from each inbound table's kind index.
const SHOWN_CONVERSATIONS: &str = "SELECT DISTINCT
        CASE WHEN channel_id IS NULL THEN source_peer END,
        CASE WHEN channel_id IS NULL THEN source_endpoint END,
        channel_id
   FROM unread_inbound INDEXED BY unread_inbound_by_kind
  WHERE local_endpoint_id = ?1 AND kind IN ('text', 'card')
 UNION
 SELECT DISTINCT
        CASE WHEN channel_id IS NULL THEN source_peer END,
        CASE WHEN channel_id IS NULL THEN source_endpoint END,
        channel_id
   FROM kept_inbound INDEXED BY kept_inbound_by_kind
  WHERE local_endpoint_id = ?1 AND kind IN ('text', 'card')";

/// Whether a direct conversation stores a shown row of an id, unread or
/// kept: each table probed on its `_by_message` index (schema v13, led by
/// the identity `?4` since v14) at all six columns, the row never read, so
/// no payload is.
const REPLY_TARGET_DIRECT: &str = "SELECT EXISTS (
     SELECT 1 FROM unread_inbound INDEXED BY unread_inbound_by_message
      WHERE local_endpoint_id = ?4 AND app_message_id = ?1 AND channel_id IS NULL
        AND source_peer = ?2 AND source_endpoint = ?3 AND kind IN ('text', 'card'))
  OR EXISTS (
     SELECT 1 FROM kept_inbound INDEXED BY kept_inbound_by_message
      WHERE local_endpoint_id = ?4 AND app_message_id = ?1 AND channel_id IS NULL
        AND source_peer = ?2 AND source_endpoint = ?3 AND kind IN ('text', 'card'))";

/// The same for a channel, whoever published: the identity `?3`, the id
/// and the channel, the kind read from the index entry.
const REPLY_TARGET_CHANNEL: &str = "SELECT EXISTS (
     SELECT 1 FROM unread_inbound INDEXED BY unread_inbound_by_message
      WHERE local_endpoint_id = ?3 AND app_message_id = ?1 AND channel_id = ?2
        AND kind IN ('text', 'card'))
  OR EXISTS (
     SELECT 1 FROM kept_inbound INDEXED BY kept_inbound_by_message
      WHERE local_endpoint_id = ?3 AND app_message_id = ?1 AND channel_id = ?2
        AND kind IN ('text', 'card'))";

/// A peer's distinct endpoints under the identity `?1` (schema v14: each
/// identity counted alone): its conversations by the index on `(identity,
/// peer)`, never the text of a conversation id, and its contacts' routes by
/// the routes' key on the same, never a scan of either
/// (`the_endpoint_count_reads_its_indexes`).
pub(super) const ENDPOINT_COUNT: &str = "SELECT COUNT(*) FROM (
     SELECT endpoint_id FROM conversation_index INDEXED BY conversation_index_by_peer
      WHERE local_endpoint_id = ?1 AND peer_id = ?2
     UNION
     SELECT endpoint_id FROM contact_routes WHERE local_endpoint_id = ?1 AND peer_id = ?2)";

/// The rank of a table among rows received at one instant: kept rows rank
/// above unread ones, so in a newest-first page a kept row comes first
/// (`a_conversation_is_paged_newest_first_with_every_row_once`), and a
/// cursor names one place.
const fn rank(table: BackupTable) -> u8 {
    match table {
        BackupTable::Unread => 0,
        BackupTable::Kept => 1,
    }
}

/// Index `local`'s direct conversation with `peer`'s `endpoint`, if it is
/// not already: written with the conversation's first row, in its
/// transaction (STATE.md, the per-peer endpoint bound).
pub(crate) fn index_direct(
    tx: &rusqlite::Connection,
    local: &str,
    peer: &TransportIdentity,
    endpoint: &EndpointId,
) -> rusqlite::Result<()> {
    tx.execute(
        "INSERT OR IGNORE INTO conversation_index
             (conversation_id, local_endpoint_id, peer_id, endpoint_id)
         VALUES (?1, ?2, ?3, ?4)",
        params![
            crate::direct_conversation_id(peer, endpoint),
            local,
            peer.as_str(),
            endpoint.as_str()
        ],
    )?;
    Ok(())
}

/// The version of the index's backfill, kept in `settings` as
/// `conversation_index_version` (STATE.md): a store without it, or with
/// an earlier one, has its stored rows and routes indexed at open, once.
/// Version 2 adds every contact route's pair, which version 1 left to the
/// routes table alone, so deleting a route forgot its endpoint (#492's
/// review F6).
const CONVERSATION_INDEX_VERSION: &str = "2";

/// At open: index the direct conversation of every stored pending, unread
/// and kept row, and the pair of every contact route, once per version, in
/// one transaction with the version row. Read from the rows' own columns,
/// never their payloads.
///
/// # Errors
/// A storage error; the open then fails as a migration's would.
pub(crate) fn backfill_conversation_index(
    conn: &mut rusqlite::Connection,
) -> Result<(), StoreError> {
    use rusqlite::OptionalExtension as _;
    let stored: Option<String> = conn
        .query_row(
            "SELECT value FROM settings WHERE key = 'conversation_index_version'",
            [],
            |r| r.get(0),
        )
        .optional()?;
    if stored.as_deref() == Some(CONVERSATION_INDEX_VERSION) {
        return Ok(());
    }
    let tx = conn.transaction()?;
    // `direct/<peer>/<endpoint>`, as `direct_conversation_id` writes it.
    for (table, peer, endpoint, channel) in [
        (
            "unread_inbound",
            "source_peer",
            "source_endpoint",
            "channel_id",
        ),
        (
            "kept_inbound",
            "source_peer",
            "source_endpoint",
            "channel_id",
        ),
        (
            "pending_outbound",
            "destination_peer",
            "destination_endpoint",
            "channel_id",
        ),
    ] {
        tx.execute(
            &format!(
                "INSERT OR IGNORE INTO conversation_index
                     (conversation_id, local_endpoint_id, peer_id, endpoint_id)
                 SELECT DISTINCT 'direct/' || {peer} || '/' || {endpoint}, local_endpoint_id,
                        {peer}, {endpoint}
                   FROM {table}
                  WHERE {channel} IS NULL AND {endpoint} IS NOT NULL"
            ),
            [],
        )?;
    }
    tx.execute(
        "INSERT OR IGNORE INTO conversation_index
             (conversation_id, local_endpoint_id, peer_id, endpoint_id)
         SELECT DISTINCT 'direct/' || peer_id || '/' || endpoint_id, local_endpoint_id, peer_id,
                endpoint_id
           FROM contact_routes",
        [],
    )?;
    tx.execute(
        "INSERT OR REPLACE INTO settings (key, value) VALUES ('conversation_index_version', ?1)",
        params![CONVERSATION_INDEX_VERSION],
    )?;
    tx.commit()?;
    Ok(())
}

impl HumanStore {
    /// How many distinct endpoints of `peer` this identity holds: its
    /// indexed direct conversations and the routes kept under its
    /// contacts, together (HUMAN-CHAT.md's malformed rule; STATE.md), each
    /// identity counted alone from schema v14
    /// (`the_endpoint_bound_is_counted_per_identity`). Two indexed reads.
    ///
    /// # Errors
    /// A storage error.
    pub fn remote_endpoints(&self, peer: &TransportIdentity) -> Result<u64, StoreError> {
        self.lock().remote_endpoints(peer)
    }

    /// Whether this identity already holds `endpoint` of `peer`, as an
    /// indexed conversation or a contact's route.
    ///
    /// # Errors
    /// A storage error.
    pub fn holds_endpoint(
        &self,
        peer: &TransportIdentity,
        endpoint: &EndpointId,
    ) -> Result<bool, StoreError> {
        self.lock().holds_endpoint(peer, endpoint)
    }

    /// Whether `conversation` stores a row of `app_message_id` this build
    /// shows, unread or kept: a reply's target the person can page to
    /// (`design/2026-10-27-start-window.md` §5.2). A row of the id in
    /// another conversation, or of a kind this build cannot show, is not
    /// one; a pending row is never asked about, since the model holds every
    /// one. Read from two index entries, never a row
    /// (`a_reply_target_is_read_from_an_index_alone`).
    ///
    /// # Errors
    /// A storage error.
    pub fn reply_target_present(
        &self,
        conversation: &StoreConversation,
        app_message_id: &str,
    ) -> Result<bool, StoreError> {
        self.lock()
            .reply_target_present(conversation, app_message_id)
    }

    /// One page of `conversation`'s rows of a kind this build shows, unread
    /// and kept together, newest first, older than `before` (the newest at
    /// `None`): within `limits`, and the cursor of the next page when there
    /// are older rows. A row this build cannot show is never in a page
    /// ([`Self::inbound_counts`] counts it).
    ///
    /// # Errors
    /// A storage error, or a row this build cannot read back.
    pub fn conversation_page(
        &self,
        conversation: &StoreConversation,
        before: Option<WindowCursor>,
        limits: PageLimits,
    ) -> Result<Page<StoredInbound, WindowCursor>, StoreError> {
        self.lock().conversation_page(conversation, before, limits)
    }

    /// One page of `conversation`'s shown rows within `range`, in `order`,
    /// unread and kept together: within `limits`, and the cursor of the
    /// next page in the same order when the range holds more. A page holds
    /// at least one row, unless its unread room is used up and the next
    /// row is unread: then it holds none, and the cursor says more rows
    /// remain (design §7.1).
    ///
    /// # Errors
    /// A storage error, or a row this build cannot read back.
    pub fn conversation_range(
        &self,
        conversation: &StoreConversation,
        range: PageRange,
        order: Order,
        limits: WindowLimits,
    ) -> Result<Page<StoredInbound, WindowCursor>, StoreError> {
        self.lock()
            .conversation_range(conversation, range, order, limits)
    }

    /// [`Self::conversation_range`], saying whether the page stopped
    /// because its unread room was used -- the next row unread, and no room
    /// for it -- rather than at its records or bytes: the limit row is
    /// shown only then (design section 7.1).
    ///
    /// # Errors
    /// A storage error, or a row this build cannot read back.
    pub fn conversation_window(
        &self,
        conversation: &StoreConversation,
        range: PageRange,
        order: Order,
        limits: WindowLimits,
    ) -> Result<WindowPage, StoreError> {
        self.lock()
            .conversation_window(conversation, range, order, limits)
    }

    /// Every conversation's unread count, as the badge counts it
    /// ([`ConversationUnread`]): one grouped count per table filter, no row
    /// decoded. A conversation with no unread row it shows is absent.
    ///
    /// # Errors
    /// A storage error, or a row this build cannot read back.
    pub fn unread_counts(&self) -> Result<Vec<ConversationUnread>, StoreError> {
        self.lock().unread_counts()
    }

    /// Every conversation's kept count ([`ConversationKept`]), read as
    /// [`Self::unread_counts`] reads: one grouped count per table filter,
    /// no row decoded. A conversation with no kept row it shows is absent
    /// (`the_kept_counts_name_each_conversation_holding_a_kept_row`).
    ///
    /// # Errors
    /// A storage error, or a row this build cannot read back.
    pub fn kept_counts(&self) -> Result<Vec<ConversationKept>, StoreError> {
        self.lock().kept_counts()
    }

    /// Every conversation with a row this build shows, unread or kept: the
    /// conversations the Chats list holds from the store, a kept-only one
    /// included, which [`Self::unread_counts`] does not name. Read from the
    /// two kind indexes alone, no row of either table touched since v11
    /// (`the_counts_read_a_covering_index_alone`).
    ///
    /// # Errors
    /// A storage error, or a row this build cannot read back.
    pub fn shown_conversations(&self) -> Result<Vec<StoreConversation>, StoreError> {
        self.lock().shown_conversations()
    }

    /// The inbound rows of a kind this build cannot show, unread and kept,
    /// and the kept rows of a kind it shows
    /// (`the_kept_count_is_of_the_kinds_shown`).
    ///
    /// # Errors
    /// A storage error.
    pub fn inbound_counts(&self) -> Result<InboundCounts, StoreError> {
        self.lock().inbound_counts()
    }

    /// The highest row id the unread table ever gave, `None` before its
    /// first row: every row committed unread so far has an id at or below
    /// it, read or not, since the table's ids are `AUTOINCREMENT` and never
    /// given twice. Read with the counts at a start, it tells a row the
    /// counts already hold from one committed after them, whenever either
    /// is handed over (design section 3: a badge counts each row once).
    ///
    /// # Errors
    /// A storage error.
    pub fn unread_high_water(&self) -> Result<Option<RowId>, StoreError> {
        self.lock().unread_high_water()
    }

    /// One unread row by its id, if it is still unread.
    ///
    /// # Errors
    /// A storage error, or a row this build cannot read back.
    pub fn unread_inbound_row(&self, row_id: RowId) -> Result<Option<StoredInbound>, StoreError> {
        self.lock().unread_inbound_row(row_id)
    }
}

impl Core {
    pub(crate) fn remote_endpoints(&self, peer: &TransportIdentity) -> Result<u64, StoreError> {
        let count: i64 = self.conn.query_row(
            ENDPOINT_COUNT,
            params![self.identity.as_str(), peer.as_str()],
            |r| r.get(0),
        )?;
        Ok(u64::try_from(count).unwrap_or(0))
    }

    pub(crate) fn holds_endpoint(
        &self,
        peer: &TransportIdentity,
        endpoint: &EndpointId,
    ) -> Result<bool, StoreError> {
        Ok(self.conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM conversation_index INDEXED BY conversation_index_by_peer
                             WHERE local_endpoint_id = ?1 AND peer_id = ?2 AND endpoint_id = ?3)
                 OR EXISTS (SELECT 1 FROM contact_routes
                             WHERE local_endpoint_id = ?1 AND peer_id = ?2 AND endpoint_id = ?3)",
            params![self.identity.as_str(), peer.as_str(), endpoint.as_str()],
            |r| r.get(0),
        )?)
    }

    pub(crate) fn reply_target_present(
        &self,
        conversation: &StoreConversation,
        app_message_id: &str,
    ) -> Result<bool, StoreError> {
        let local = self.identity.as_str();
        Ok(match conversation {
            StoreConversation::Direct { peer, endpoint } => self.conn.query_row(
                REPLY_TARGET_DIRECT,
                params![app_message_id, peer.as_str(), endpoint.as_str(), local],
                |r| r.get(0),
            )?,
            StoreConversation::Channel(channel) => self.conn.query_row(
                REPLY_TARGET_CHANNEL,
                params![app_message_id, channel.as_str(), local],
                |r| r.get(0),
            )?,
        })
    }

    pub(crate) fn conversation_page(
        &self,
        conversation: &StoreConversation,
        before: Option<WindowCursor>,
        limits: PageLimits,
    ) -> Result<Page<StoredInbound, WindowCursor>, StoreError> {
        self.conversation_range(
            conversation,
            PageRange {
                older_than: before,
                newer_than: None,
            },
            Order::NewestFirst,
            WindowLimits {
                page: limits,
                unread: None,
            },
        )
    }

    pub(crate) fn conversation_range(
        &self,
        conversation: &StoreConversation,
        range: PageRange,
        order: Order,
        limits: WindowLimits,
    ) -> Result<Page<StoredInbound, WindowCursor>, StoreError> {
        self.conversation_window(conversation, range, order, limits)
            .map(|window| window.page)
    }

    pub(crate) fn conversation_window(
        &self,
        conversation: &StoreConversation,
        range: PageRange,
        order: Order,
        limits: WindowLimits,
    ) -> Result<WindowPage, StoreError> {
        let (filter, first, second) = match conversation {
            StoreConversation::Direct { peer, endpoint } => {
                (DIRECT, peer.as_str(), endpoint.as_str())
            }
            StoreConversation::Channel(channel) => (CHANNEL, channel.as_str(), ""),
        };
        let fetch = i64::try_from(limits.page.max_records().saturating_add(1)).unwrap_or(i64::MAX);
        let mut merged: Vec<(BackupTable, StoredInbound, usize)> = Vec::new();
        for table in [BackupTable::Unread, BackupTable::Kept] {
            let name = match table {
                BackupTable::Unread => "unread_inbound",
                BackupTable::Kept => "kept_inbound",
            };
            let (older_at, older_row) = match range.older_than {
                None => (i64::MAX, i64::MAX),
                Some(c) => bound(table, c)?,
            };
            let (newer_at, newer_row) = match range.newer_than {
                None => (i64::MIN, i64::MIN),
                Some(c) => bound(table, c)?,
            };
            let mut stmt = self.conn.prepare(&page_sql(name, filter, order))?;
            let rows = stmt.query_map(
                params![
                    first,
                    second,
                    older_at,
                    older_row,
                    newer_at,
                    newer_row,
                    fetch,
                    self.identity.as_str()
                ],
                InboundRow::read,
            )?;
            for row in rows {
                let row = row?;
                let bytes = row.payload.len();
                merged.push((table, row.parse()?, bytes));
            }
        }
        merged.sort_by(|(ta, a, _), (tb, b, _)| {
            let ka = (a.received_at, rank(*ta), a.row_id.get());
            let kb = (b.received_at, rank(*tb), b.row_id.get());
            match order {
                Order::NewestFirst => kb.cmp(&ka),
                Order::OldestFirst => ka.cmp(&kb),
            }
        });
        let mut items = Vec::new();
        let mut bytes = 0usize;
        let mut unread = 0usize;
        let mut last: Option<WindowCursor> = None;
        let mut more = false;
        let mut room_used = false;
        for (table, row, size) in merged {
            let past_room =
                table == BackupTable::Unread && limits.unread.is_some_and(|room| unread >= room);
            if past_room && items.is_empty() {
                // Nothing taken: the next page starts at this row, so the
                // cursor stands just before it in the page's order -- a
                // first page has no bound to hand back, and no cursor
                // would read as a finished conversation (#492 review F1).
                last = Some(WindowCursor {
                    received_at: row.received_at,
                    table,
                    row_id: RowId::from_stored(match order {
                        Order::NewestFirst => row.row_id.get().saturating_add(1),
                        Order::OldestFirst => row.row_id.get().saturating_sub(1),
                    }),
                });
            }
            if past_room
                || (!items.is_empty()
                    && (items.len() >= limits.page.max_records()
                        || bytes.saturating_add(size) > limits.page.max_bytes()))
            {
                more = true;
                room_used = past_room;
                break;
            }
            bytes = bytes.saturating_add(size);
            if table == BackupTable::Unread {
                unread += 1;
            }
            last = Some(WindowCursor {
                received_at: row.received_at,
                table,
                row_id: row.row_id,
            });
            items.push(row);
        }
        Ok(WindowPage {
            page: Page {
                items,
                next: if more { last } else { None },
            },
            room_used,
        })
    }

    pub(crate) fn unread_counts(&self) -> Result<Vec<ConversationUnread>, StoreError> {
        Ok(self
            .conversation_counts(DIRECT_COUNTS, CHANNEL_COUNTS)?
            .into_iter()
            .map(|(conversation, unread)| ConversationUnread {
                conversation,
                unread,
            })
            .collect())
    }

    pub(crate) fn kept_counts(&self) -> Result<Vec<ConversationKept>, StoreError> {
        Ok(self
            .conversation_counts(KEPT_DIRECT_COUNTS, KEPT_CHANNEL_COUNTS)?
            .into_iter()
            .map(|(conversation, kept)| ConversationKept { conversation, kept })
            .collect())
    }

    /// One table's grouped counts: `direct` grouped by peer and endpoint,
    /// `channel` by channel, each of the identity `?1`.
    fn conversation_counts(
        &self,
        direct: &str,
        channel: &str,
    ) -> Result<Vec<(StoreConversation, u64)>, StoreError> {
        let mut out = Vec::new();
        let local = self.identity.as_str();
        let mut direct = self.conn.prepare(direct)?;
        let rows = direct.query_map(params![local], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
            ))
        })?;
        for row in rows {
            let (peer, endpoint, count) = row?;
            out.push((
                StoreConversation::Direct {
                    peer: TransportIdentity::parse(peer)
                        .map_err(|e| StoreError::Corrupt(e.to_string()))?,
                    endpoint: EndpointId::parse_derived(endpoint)
                        .map_err(|e| StoreError::Corrupt(e.to_string()))?,
                },
                u64::try_from(count).unwrap_or(0),
            ));
        }
        let mut channels = self.conn.prepare(channel)?;
        let rows = channels.query_map(params![local], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
        })?;
        for row in rows {
            let (channel, count) = row?;
            out.push((
                StoreConversation::Channel(
                    ChannelId::parse(channel).map_err(|e| StoreError::Corrupt(e.to_string()))?,
                ),
                u64::try_from(count).unwrap_or(0),
            ));
        }
        Ok(out)
    }

    pub(crate) fn shown_conversations(&self) -> Result<Vec<StoreConversation>, StoreError> {
        let mut out = std::collections::BTreeSet::new();
        let mut stmt = self.conn.prepare(SHOWN_CONVERSATIONS)?;
        let rows = stmt.query_map(params![self.identity.as_str()], |r| {
            Ok((
                r.get::<_, Option<String>>(0)?,
                r.get::<_, Option<String>>(1)?,
                r.get::<_, Option<String>>(2)?,
            ))
        })?;
        for row in rows {
            let conversation = match row? {
                (Some(peer), Some(endpoint), None) => StoreConversation::Direct {
                    peer: TransportIdentity::parse(peer)
                        .map_err(|e| StoreError::Corrupt(e.to_string()))?,
                    endpoint: EndpointId::parse_derived(endpoint)
                        .map_err(|e| StoreError::Corrupt(e.to_string()))?,
                },
                (_, _, Some(channel)) => StoreConversation::Channel(
                    ChannelId::parse(channel).map_err(|e| StoreError::Corrupt(e.to_string()))?,
                ),
                // Neither an endpoint nor a channel: no row the client wrote.
                _ => continue,
            };
            out.insert(conversation);
        }
        Ok(out.into_iter().collect())
    }

    pub(crate) fn inbound_counts(&self) -> Result<InboundCounts, StoreError> {
        let (hidden_unread, hidden_kept, kept): (i64, i64, i64) =
            self.conn
                .query_row(INBOUND_COUNTS, params![self.identity.as_str()], |r| {
                    Ok((r.get(0)?, r.get(1)?, r.get(2)?))
                })?;
        Ok(InboundCounts {
            hidden_unread: u64::try_from(hidden_unread).unwrap_or(0),
            hidden_kept: u64::try_from(hidden_kept).unwrap_or(0),
            kept: u64::try_from(kept).unwrap_or(0),
        })
    }

    pub(crate) fn unread_high_water(&self) -> Result<Option<RowId>, StoreError> {
        use rusqlite::OptionalExtension as _;
        Ok(self
            .conn
            .query_row(
                "SELECT seq FROM sqlite_sequence WHERE name = 'unread_inbound'",
                [],
                |r| r.get::<_, i64>(0),
            )
            .optional()?
            .map(RowId::from_stored))
    }

    pub(crate) fn unread_inbound_row(
        &self,
        row_id: RowId,
    ) -> Result<Option<StoredInbound>, StoreError> {
        use rusqlite::OptionalExtension as _;
        self.conn
            .query_row(
                "SELECT row_id, app_message_id, source_peer, source_endpoint, channel_id,
                        media_type, payload, received_at, NULL, NULL, kind
                   FROM unread_inbound WHERE row_id = ?1 AND local_endpoint_id = ?2",
                params![row_id.get(), self.identity.as_str()],
                InboundRow::read,
            )
            .optional()?
            .map(InboundRow::parse)
            .transpose()
    }
}

#[cfg(test)]
mod tests {
    use super::{
        CHANNEL, CHANNEL_COUNTS, DIRECT, DIRECT_COUNTS, ENDPOINT_COUNT, INBOUND_COUNTS,
        KEPT_CHANNEL_COUNTS, KEPT_DIRECT_COUNTS, REPLY_TARGET_CHANNEL, REPLY_TARGET_DIRECT,
        SHOWN_CONVERSATIONS, page_sql,
    };
    use crate::{HumanStore, StoreOptions};

    /// Each window read is planned on its v10 index, never a scan of an
    /// inbound table. Mutation: the conversation index dropped from
    /// migration 10.
    #[test]
    fn the_window_reads_use_their_indexes() {
        let store = HumanStore::open_in_memory(
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        )
        .expect("store");
        for (table, filter, index) in [
            ("unread_inbound", DIRECT, "unread_inbound_by_conversation"),
            ("kept_inbound", DIRECT, "kept_inbound_by_conversation"),
            ("unread_inbound", CHANNEL, "unread_inbound_by_channel"),
            ("kept_inbound", CHANNEL, "kept_inbound_by_channel"),
        ] {
            let plan: Vec<String> = store
                .lock()
                .conn
                .prepare(&format!(
                    "EXPLAIN QUERY PLAN {}",
                    page_sql(table, filter, super::Order::NewestFirst)
                ))
                .expect("plan")
                .query_map(rusqlite::params!["p", "e", 1, 1, 0, 0, 1, "me"], |r| {
                    r.get::<_, String>(3)
                })
                .expect("rows")
                .collect::<Result<_, _>>()
                .expect("plan rows");
            assert!(
                plan.iter().any(|step| step.contains(index)),
                "{table} {filter}: {index} not used: {plan:?}"
            );
        }
    }

    /// The badge's and the hidden counts read an index alone, never a row:
    /// each plan names a covering `_by_kind` index, and no step of it
    /// touches an inbound table otherwise (#489 review F1, #492 review F5);
    /// so does the Chats list's set of conversations, since v11 (#492
    /// review F2). Mutations: the unread kind index dropped from migration
    /// 10; a subquery of `INBOUND_COUNTS` reading a kept column its index lacks;
    /// migration 11 not run, the kept kind index narrow. The kept counts
    /// by conversation (schema v18's Leave) read the kept kind index the
    /// same way.
    #[test]
    fn the_counts_read_a_covering_index_alone() {
        let store = HumanStore::open_in_memory(
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        )
        .expect("store");
        for (sql, indexes) in [
            (
                DIRECT_COUNTS,
                &["COVERING INDEX unread_inbound_by_kind"][..],
            ),
            (
                KEPT_DIRECT_COUNTS,
                &["COVERING INDEX kept_inbound_by_kind"][..],
            ),
            (
                KEPT_CHANNEL_COUNTS,
                &["COVERING INDEX kept_inbound_by_kind"][..],
            ),
            (
                CHANNEL_COUNTS,
                &["COVERING INDEX unread_inbound_by_kind"][..],
            ),
            (
                INBOUND_COUNTS,
                &[
                    "COVERING INDEX unread_inbound_by_kind",
                    "COVERING INDEX kept_inbound_by_kind",
                ][..],
            ),
            (
                SHOWN_CONVERSATIONS,
                &[
                    "COVERING INDEX unread_inbound_by_kind",
                    "COVERING INDEX kept_inbound_by_kind",
                ][..],
            ),
        ] {
            let plan: Vec<String> = store
                .lock()
                .conn
                .prepare(&format!("EXPLAIN QUERY PLAN {sql}"))
                .expect("plan")
                .query_map(["me"], |r| r.get::<_, String>(3))
                .expect("rows")
                .collect::<Result<_, _>>()
                .expect("plan rows");
            for index in indexes {
                assert!(
                    plan.iter().any(|step| step.contains(index)),
                    "{index} not used: {plan:?}"
                );
            }
            // Any step on either inbound table that is not a covering index
            // reads its rows, a SEARCH through an index as much as a SCAN
            // (#492 review F2, F5).
            assert!(
                !plan.iter().any(|step| {
                    (step.starts_with("SCAN ") || step.starts_with("SEARCH "))
                        && (step.contains("unread_inbound") || step.contains("kept_inbound"))
                        && !step.contains("COVERING INDEX")
                }),
                "a row read: {plan:?}"
            );
        }
    }

    /// Both reply-target probes read a covering `_by_message` index of each
    /// inbound table and never a row, so never a payload: every step on an
    /// inbound table is a SEARCH through a covering index, and the SELECT
    /// names no column of a row (design §5.2, schema v13). Mutations:
    /// `kind` dropped from either index in migration 13; the channel probe
    /// bound by `channel_key`, the generated form.
    #[test]
    fn a_reply_target_is_read_from_an_index_alone() {
        let store = HumanStore::open_in_memory(
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        )
        .expect("store");
        for (sql, params) in [
            (REPLY_TARGET_DIRECT, &["m", "p", "e", "me"][..]),
            (REPLY_TARGET_CHANNEL, &["m", "c", "me"][..]),
        ] {
            let plan: Vec<String> = store
                .lock()
                .conn
                .prepare(&format!("EXPLAIN QUERY PLAN {sql}"))
                .expect("plan")
                .query_map(rusqlite::params_from_iter(params), |r| {
                    r.get::<_, String>(3)
                })
                .expect("rows")
                .collect::<Result<_, _>>()
                .expect("plan rows");
            for index in [
                "SEARCH unread_inbound USING COVERING INDEX unread_inbound_by_message",
                "SEARCH kept_inbound USING COVERING INDEX kept_inbound_by_message",
            ] {
                assert!(
                    plan.iter().any(|step| step.contains(index)),
                    "{index} not used: {plan:?}"
                );
            }
            assert!(
                !plan.iter().any(|step| {
                    (step.contains("unread_inbound") || step.contains("kept_inbound"))
                        && !step.contains("COVERING INDEX")
                }),
                "a row read: {plan:?}"
            );
            assert!(!sql.contains("payload"), "{sql}");
        }
    }

    /// A peer's endpoint count reads the conversation index by its
    /// `(identity, peer)` index and the routes by their key on the same,
    /// never a scan of either table (schema v14). Mutation: the index
    /// rows' filter on the identity dropped. That the count is the
    /// identity's alone is `the_endpoint_bound_is_counted_per_identity`'s.
    #[test]
    fn the_endpoint_count_reads_its_indexes() {
        let store = HumanStore::open_in_memory(
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        )
        .expect("store");
        let plan: Vec<String> = store
            .lock()
            .conn
            .prepare(&format!("EXPLAIN QUERY PLAN {ENDPOINT_COUNT}"))
            .expect("plan")
            .query_map(rusqlite::params!["me", "p"], |r| r.get::<_, String>(3))
            .expect("rows")
            .collect::<Result<_, _>>()
            .expect("plan rows");
        assert!(
            plan.iter()
                .any(|s| s.starts_with("SEARCH conversation_index USING")),
            "{plan:?}"
        );
        assert!(
            plan.iter()
                .any(|s| s.starts_with("SEARCH contact_routes USING")),
            "{plan:?}"
        );
        assert!(
            !plan.iter().any(|s| s.starts_with("SCAN conversation_index")
                || s.starts_with("SCAN contact_routes")),
            "{plan:?}"
        );
    }
}
