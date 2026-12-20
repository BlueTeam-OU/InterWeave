// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! Versioned, transactional schema migration.
//!
//! Every migration runs inside one transaction and bumps
//! `PRAGMA user_version` in that same transaction, so a migration that
//! fails partway leaves the database at the version it started from. A
//! half-applied schema would be worse than an old one: the store would
//! believe it had columns it does not have.
//!
//! # Migration failure never touches identity
//!
//! Nothing here can regenerate a `PeerId`, rewrite trust policy, or delete
//! a key. The human store is application state and is deletable by
//! design ([`crate`] docs); a failed migration surfaces as
//! [`StoreError::Migration`] and the caller enters recovery/export mode.
//!
//! # There is no history table
//!
//! [`REQUIRED_TABLES`] is every table the store may hold -- the three
//! retention tables and content-free metadata -- and
//! [`verify_shape`] is called on every open. A future migration that
//! added a general `messages` table would fail that check on the next
//! open rather than quietly becoming the archive ADR-0044 forbids.

use interweave_transport_api::EndpointId;
use rusqlite::{Connection, OptionalExtension as _, Transaction, params};

use crate::StoreError;

/// The schema version this build writes and expects.
pub const SCHEMA_VERSION: i64 = 19;

/// The three tables ADR-0044 lets hold content.
const RETENTION_TABLES: &[&str] = &["pending_outbound", "unread_inbound", "kept_inbound"];

/// Every table the store is allowed to contain.
///
/// Checked on open. The three content tables are the retention states of
/// ADR-0044; the rest is content-free metadata that cannot reconstruct a
/// deleted body: `settings`, since v5 the contacts, their routes and
/// the conversation index (`RETENTION.md` §5, plan §17 (4)), since v7
/// the read pairs (STATE.md, plan §18 (5)), and since v9 each identity's
/// own card (STATE.md `own_cards`, plan §29 step 2), the person's own
/// presentation and no one else's content, and since v15 the pending-add
/// record (STATE.md's pending-add paragraph), one `EndpointId` per row and
/// nothing else, and since v16 a replacement's two records (STATE.md's
/// replacement paragraph): the replaces record, two `EndpointId`s and a
/// carried marker per row, since v17 with a second marker, and the
/// share-again list, a remote route and its place per row, and since v18
/// each identity's joined channels (STATE.md's paragraph on an identity's
/// joined channels), a `ChannelId` and the local time of the join per row
/// and nothing of a post.
pub const REQUIRED_TABLES: &[&str] = &[
    "pending_outbound",
    "unread_inbound",
    "kept_inbound",
    "settings",
    "contacts",
    "contact_routes",
    "conversation_index",
    "read_pairs",
    "own_cards",
    "pending_adds",
    "replaces",
    "share_again",
    "channel_joins",
];

/// Table names that would make this a conversation archive.
///
/// Named explicitly rather than inferred, because the failure this
/// guards against is a plausible-sounding addition — "just an index",
/// "just for the UI" — and a rule that names its enemies is one a
/// reviewer can check.
const FORBIDDEN_TABLES: &[&str] = &[
    "messages",
    "message_history",
    "conversation_history",
    "history",
    "sent_messages",
    "read_inbound",
];

/// A SQLite error met while migrating, as the store reports it. A file
/// that is busy, locked, full, read-only or failing I/O may migrate on the
/// next try,
/// so those stay [`StoreError::Sql`]: reported as [`StoreError::Migration`]
/// they would read as "needs recovery" ([`StoreError::needs_recovery`])
/// and a person could move a healthy file away. Anything else is a
/// migration that cannot apply.
fn migration_error(e: rusqlite::Error) -> StoreError {
    use rusqlite::ErrorCode;
    match &e {
        rusqlite::Error::SqliteFailure(failure, _)
            if matches!(
                failure.code,
                ErrorCode::DatabaseBusy
                    | ErrorCode::DatabaseLocked
                    | ErrorCode::DiskFull
                    | ErrorCode::CannotOpen
                    | ErrorCode::SystemIoFailure
                    | ErrorCode::OutOfMemory
                    | ErrorCode::ReadOnly
            ) =>
        {
            StoreError::Sql(e)
        }
        _ => StoreError::Migration(e.to_string()),
    }
}

/// Apply every migration needed to bring `conn` to [`SCHEMA_VERSION`].
///
/// `first_identity` is the first identity's derived `EndpointId`, which
/// schema v14 gives every existing row as its local identity
/// ([`migration_14`]); the client hands it over, since the store reads no
/// configuration.
///
/// # Errors
/// Returns [`StoreError::Migration`] if a migration fails, or if the
/// database was written by a NEWER build — downgrading by running old
/// migrations over a newer schema is how data gets destroyed, so it
/// refuses instead.
pub fn migrate(conn: &mut Connection, first_identity: &EndpointId) -> Result<(), StoreError> {
    let current: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;

    if current > SCHEMA_VERSION {
        return Err(StoreError::Migration(format!(
            "database is at schema version {current}, newer than this build's {SCHEMA_VERSION}; \
             refusing to downgrade"
        )));
    }
    if current == SCHEMA_VERSION {
        return Ok(());
    }

    // v14 rebuilds `contacts` beneath its routes, which SQLite allows only
    // with foreign keys off, and the pragma is a no-op inside a
    // transaction: off before it begins, checked inside it before the
    // commit (`foreign_keys_hold`), and back as it was however it ends.
    let enforced: bool = conn.query_row("PRAGMA foreign_keys", [], |r| r.get(0))?;
    if current < 14 {
        conn.pragma_update(None, "foreign_keys", false)?;
    }
    let result = run_migrations(conn, current, first_identity);
    if current < 14 {
        conn.pragma_update(None, "foreign_keys", enforced)?;
    }
    result
}

fn run_migrations(
    conn: &mut Connection,
    current: i64,
    first_identity: &EndpointId,
) -> Result<(), StoreError> {
    let tx = conn.transaction()?;
    if current < 1 {
        migration_1(&tx)?;
    }
    if current < 2 {
        migration_2(&tx)?;
    }
    if current < 3 {
        migration_3(&tx)?;
    }
    if current < 4 {
        migration_4(&tx)?;
    }
    if current < 5 {
        migration_5(&tx)?;
    }
    if current < 6 {
        migration_6(&tx)?;
    }
    if current < 7 {
        migration_7(&tx)?;
    }
    if current < 8 {
        migration_8(&tx)?;
    }
    if current < 9 {
        migration_9(&tx)?;
    }
    if current < 10 {
        migration_10(&tx)?;
    }
    if current < 11 {
        migration_11(&tx)?;
    }
    if current < 12 {
        migration_12(&tx)?;
    }
    if current < 13 {
        migration_13(&tx)?;
    }
    if current < 14 {
        migration_14(&tx, first_identity, current > 0)?;
        foreign_keys_hold(&tx)?;
    }
    if current < 15 {
        migration_15(&tx)?;
    }
    if current < 16 {
        migration_16(&tx)?;
    }
    if current < 17 {
        migration_17(&tx)?;
    }
    if current < 18 {
        migration_18(&tx)?;
    }
    if current < 19 {
        migration_19(&tx, first_identity)?;
    }
    // The version bump rides the SAME transaction as the DDL above, which
    // is what makes a crashed migration a no-op rather than a schema the
    // store misreads on the next open.
    tx.pragma_update(None, "user_version", SCHEMA_VERSION)?;
    tx.commit()?;
    Ok(())
}

/// The `settings` key of what schema v14 discarded (STATE.md §Migrations):
/// one content-free row, written only when a count is not zero and kept
/// until the person acknowledges it and the client deletes it
/// ([`crate::HumanStore::discarded_at_v14`]), which the client's
/// migration notice reads at each start.
pub(crate) const V14_DISCARDED: &str = "v14_discarded";

/// The scratch table v14 maps each keyed route's `{peer, label}` to the
/// id its key derives in. A table of the store's own file, not a TEMP one,
/// so the map is written under the store's key and its pages under
/// `secure_delete`; created and dropped inside the migration's
/// transaction, so no open ever finds it ([`verify_shape`] would refuse
/// it by name).
const ROUTE_MAP: &str = "v14_route_map";

/// v14 — ADR-0067's clean break reaches the store (STATE.md's v14
/// paragraph and §Migrations, A 2026-11-19; architect-cto's rulings to
/// rust-ui-dev-02's j125). After it no table holds a label, every row
/// holds its local identity, and nothing marks a row as from before.
///
/// - (a) Every row takes `first`, the first identity's derived id, as its
///   `local_endpoint_id`, and the `own_cards` row keyed by a label is
///   rekeyed to it ([`rekey_own_card`]).
/// - (b) A route with an `identity_key` is rebound to the id the key
///   derives, and every row keyed by its `{peer, label}` follows: the
///   index row, the inbound rows' `source_endpoint`, the read pairs, a
///   channel's rows among them (A 2026-11-23).
/// - (c) A `{peer, label}` that no keyed route names is discarded with its
///   index row, its unread, kept and pending rows, its read pairs and
///   every route without a key; a contact the migration leaves with no
///   route is deleted. A channel's row is no part of it: its label, the
///   publisher's assertion, becomes NULL and the row stays, counted
///   nowhere ([`rebound`]).
/// - (d) Two routes of one peer whose keys derive one id are one: the
///   route under the contact created first stays (`created_at`, then
///   `contact_id`) and the other goes, its contact with it when it holds
///   no other; the two index rows become one carrying the later
///   `card_shared_at`; of two inbound rows of one table that then meet on
///   the key the one received earlier stays, an unread row meeting a kept
///   row or a read pair of the same message from the other route is
///   discarded, and of two read pairs the earlier stays. A channel's rows
///   that the rebinding or the NULL bring to one key meet by the same
///   rules. Rows that held one key together before the migration are not
///   a meeting: an unread copy beside its kept row in one conversation
///   stays as it was.
/// - (e) Every pending row is discarded, and every unread row of kind
///   `card`.
///
/// What (c) and (e) discarded is counted into the content-free
/// [`V14_DISCARDED`] row when an existing store is upgraded and a count is
/// not zero, with the contacts (d) combined; what (d) discarded of a
/// message held twice is counted nowhere ([`crate::DiscardedAtV14`]). Stored
/// payloads are not rewritten: the client reads a stored row's
/// `from_endpoint` that does not parse as absent (chat-protocol's
/// `parse_stored`). Runs with foreign keys off, checked before the commit
/// by [`foreign_keys_hold`] in the same transaction ([`migrate`]).
fn migration_14(
    tx: &Transaction<'_>,
    first: &EndpointId,
    existing: bool,
) -> Result<(), StoreError> {
    let local = first.as_str();
    route_map(tx)?;

    let (never_attempted, may_have_reached): (i64, i64) = tx
        .query_row(
            "SELECT COUNT(*) FILTER (WHERE attempts = 0), COUNT(*) FILTER (WHERE attempts > 0)
               FROM pending_outbound",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(migration_error)?;
    let routed: Vec<String> = tx
        .prepare("SELECT DISTINCT contact_id FROM contact_routes")
        .and_then(|mut s| s.query_map([], |r| r.get(0))?.collect())
        .map_err(migration_error)?;

    // (c): what no keyed route names. A conversation is a direct
    // `{peer, endpoint}` the store holds anything of.
    let conversations = count(
        tx,
        &format!(
            "SELECT COUNT(*) FROM (
                 SELECT peer_id AS p, endpoint_id AS e FROM conversation_index
                  WHERE endpoint_id IS NOT NULL
                 UNION SELECT source_peer, source_endpoint FROM unread_inbound
                  WHERE channel_id IS NULL AND source_endpoint IS NOT NULL
                 UNION SELECT source_peer, source_endpoint FROM kept_inbound
                  WHERE channel_id IS NULL AND source_endpoint IS NOT NULL
                 UNION SELECT destination_peer, destination_endpoint FROM pending_outbound
                  WHERE channel_id IS NULL AND destination_endpoint IS NOT NULL)
              WHERE NOT EXISTS (SELECT 1 FROM {ROUTE_MAP} m WHERE m.peer_id = p AND m.old = e)"
        ),
    )?;

    // (e)'s card proposals first, so that (c)'s unread count below is of
    // messages alone: a card is no message, and every unread card goes
    // whatever its pair, counted here by the row. The pending rows were
    // counted above, before (c) or (e) took any of them.
    let card_proposals = i64::try_from(
        tx.execute("DELETE FROM unread_inbound WHERE kind = 'card'", [])
            .map_err(migration_error)?,
    )
    .unwrap_or(i64::MAX);

    let (mut unread, mut kept) = (0_i64, 0_i64);
    for (table, peer, endpoint) in [
        ("unread_inbound", "source_peer", "source_endpoint"),
        ("kept_inbound", "source_peer", "source_endpoint"),
        ("read_pairs", "source_peer", "source_endpoint"),
        ("conversation_index", "peer_id", "endpoint_id"),
    ] {
        let gone = tx
            .execute(
                &format!(
                    "DELETE FROM {table}
                      WHERE channel_id IS NULL AND {endpoint} IS NOT NULL
                        AND NOT EXISTS (SELECT 1 FROM {ROUTE_MAP} m
                                         WHERE m.peer_id = {table}.{peer}
                                           AND m.old = {table}.{endpoint})"
                ),
                [],
            )
            .map_err(migration_error)?;
        let gone = i64::try_from(gone).unwrap_or(i64::MAX);
        match table {
            "unread_inbound" => unread = gone,
            "kept_inbound" => kept = gone,
            _ => {}
        }
    }
    // A route without a key derives no id, whatever pair it names; a
    // contact that held a route and now holds none went with its last
    // route, while one that held none before lost none here.
    tx.execute("DELETE FROM contact_routes WHERE identity_key IS NULL", [])
        .map_err(migration_error)?;
    let contacts = delete_routeless(tx, &routed)?;

    // (e): the bytes were encoded over a label and the store holds no key
    // to encode them again.
    tx.execute("DELETE FROM pending_outbound", [])
        .map_err(migration_error)?;

    // (d): the routes. The one under the contact created first stays; a
    // route of a contact this store does not hold sorts nowhere and is
    // left for the foreign-key check to refuse.
    tx.execute(
        &format!(
            "DELETE FROM contact_routes WHERE rowid IN (
                 SELECT r.rowid FROM contact_routes r
                   JOIN {ROUTE_MAP} m ON m.peer_id = r.peer_id AND m.old = r.endpoint_id
                   LEFT JOIN contacts c ON c.contact_id = r.contact_id
                  WHERE EXISTS (
                        SELECT 1 FROM contact_routes o
                          JOIN {ROUTE_MAP} mo ON mo.peer_id = o.peer_id AND mo.old = o.endpoint_id
                          LEFT JOIN contacts co ON co.contact_id = o.contact_id
                         WHERE o.peer_id = r.peer_id AND mo.new = m.new AND o.rowid <> r.rowid
                           AND (co.created_at, o.contact_id) < (c.created_at, r.contact_id)))"
        ),
        [],
    )
    .map_err(migration_error)?;
    let contacts_combined = delete_routeless(tx, &routed)?;

    // (d): the rows, a channel's with them. Within one table two rows
    // meet only where their endpoints differed, since the table's key kept
    // them apart before; across tables a meeting is only between rows
    // whose endpoints differed, so an unread copy beside its own kept row
    // is none.
    let (new_u, new_w) = (rebound("u", "mu"), rebound("w", "mw"));
    for (table, order) in [
        ("unread_inbound", "received_at, row_id"),
        ("kept_inbound", "received_at, row_id"),
        ("read_pairs", "at, pair_id"),
    ] {
        let id = if table == "read_pairs" {
            "pair_id"
        } else {
            "row_id"
        };
        tx.execute(
            &format!(
                "DELETE FROM {table} WHERE {id} IN (
                     SELECT u.{id} FROM {table} u
                       LEFT JOIN {ROUTE_MAP} mu
                         ON mu.peer_id = u.source_peer AND mu.old = u.source_endpoint
                      WHERE EXISTS (
                            SELECT 1 FROM {table} w
                              LEFT JOIN {ROUTE_MAP} mw
                                ON mw.peer_id = w.source_peer AND mw.old = w.source_endpoint
                             WHERE w.source_peer = u.source_peer
                               AND w.channel_id IS u.channel_id
                               AND ({new_w}) IS ({new_u})
                               AND w.app_message_id = u.app_message_id
                               AND w.{id} <> u.{id}
                               AND ({order_w}) < ({order_u})))",
                order_w = prefixed("w", order),
                order_u = prefixed("u", order),
            ),
            [],
        )
        .map_err(migration_error)?;
    }
    for other in ["kept_inbound", "read_pairs"] {
        tx.execute(
            &format!(
                "DELETE FROM unread_inbound WHERE row_id IN (
                     SELECT u.row_id FROM unread_inbound u
                       LEFT JOIN {ROUTE_MAP} mu
                         ON mu.peer_id = u.source_peer AND mu.old = u.source_endpoint
                      WHERE EXISTS (
                            SELECT 1 FROM {other} w
                              LEFT JOIN {ROUTE_MAP} mw
                                ON mw.peer_id = w.source_peer AND mw.old = w.source_endpoint
                             WHERE w.source_peer = u.source_peer
                               AND w.channel_id IS u.channel_id
                               AND ({new_w}) IS ({new_u})
                               AND w.app_message_id = u.app_message_id
                               AND w.source_endpoint IS NOT u.source_endpoint))"
            ),
            [],
        )
        .map_err(migration_error)?;
    }

    rebuild_v14(tx, local)?;
    rekey_own_card(tx, local)?;
    tx.execute_batch(&format!("DROP TABLE {ROUTE_MAP};"))
        .map_err(migration_error)?;

    let counts = crate::store::DiscardedAtV14 {
        conversations: as_count(conversations),
        unread: as_count(unread),
        kept: as_count(kept),
        pending_never_attempted: as_count(never_attempted),
        pending_may_have_reached: as_count(may_have_reached),
        contacts: as_count(contacts),
        contacts_combined: as_count(contacts_combined),
        card_proposals: as_count(card_proposals),
    };
    // The row exists to be acknowledged: a migration that discarded
    // nothing asks nothing of the person (A 2026-11-22).
    if existing && !counts.is_empty() {
        tx.execute(
            "INSERT OR REPLACE INTO settings (key, value) VALUES (?1, ?2)",
            params![V14_DISCARDED, counts.to_setting()],
        )
        .map_err(migration_error)?;
    }
    Ok(())
}

/// Delete each of `routed` -- the contacts that held a route before the
/// migration -- that now holds none; how many went.
fn delete_routeless(tx: &Transaction<'_>, routed: &[String]) -> Result<i64, StoreError> {
    let mut deleted = 0_i64;
    for contact_id in routed {
        deleted += i64::try_from(
            tx.execute(
                "DELETE FROM contacts WHERE contact_id = ?1
                   AND NOT EXISTS (SELECT 1 FROM contact_routes WHERE contact_id = ?1)",
                params![contact_id],
            )
            .map_err(migration_error)?,
        )
        .unwrap_or(i64::MAX);
    }
    Ok(deleted)
}

/// `order`'s columns, each prefixed by `alias`.
fn prefixed(alias: &str, order: &str) -> String {
    order
        .split(", ")
        .map(|c| format!("{alias}.{c}"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// The `source_endpoint` a row of `alias` holds after v14, `map` being its
/// LEFT JOIN on [`ROUTE_MAP`]. A direct row takes the id its pair maps to;
/// (c) left none unmapped but one with no endpoint, which stays NULL. A
/// channel's row takes the mapped id where a keyed route names its
/// publisher's pair and NULL where none does: the label was a display hint,
/// and a reader taking it as absent would leave it in the row's UNIQUE key
/// and miss the row by the origin it handed out (STATE.md v14 (b)-(c),
/// A 2026-11-23; `a_channel_*` in `tests/schema_v14.rs`).
fn rebound(alias: &str, map: &str) -> String {
    format!(
        "CASE WHEN {alias}.channel_id IS NULL THEN IFNULL({map}.new, {alias}.source_endpoint)
              ELSE {map}.new END"
    )
}

fn count(tx: &Transaction<'_>, sql: &str) -> Result<i64, StoreError> {
    tx.query_row(sql, [], |r| r.get(0)).map_err(migration_error)
}

fn as_count(n: i64) -> u64 {
    u64::try_from(n).unwrap_or(0)
}

/// [`ROUTE_MAP`], one row per keyed route's `{peer, label}`: the id its
/// key derives. One pair under two contacts whose keys differ would map to
/// two ids, which no writer of this store makes (one contact per route,
/// plan §29 step 2): the migration refuses it rather than choose.
fn route_map(tx: &Transaction<'_>) -> Result<(), StoreError> {
    tx.execute_batch(&format!(
        "CREATE TABLE {ROUTE_MAP} (
             peer_id TEXT NOT NULL,
             old     TEXT NOT NULL,
             new     TEXT NOT NULL,
             PRIMARY KEY (peer_id, old)
         ) WITHOUT ROWID;"
    ))
    .map_err(migration_error)?;
    let keyed: Vec<(String, String, Vec<u8>)> = tx
        .prepare(
            "SELECT peer_id, endpoint_id, identity_key FROM contact_routes
              WHERE identity_key IS NOT NULL",
        )
        .and_then(|mut s| {
            s.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
                .collect()
        })
        .map_err(migration_error)?;
    for (peer, old, key) in keyed {
        let key = <[u8; 32]>::try_from(key.as_slice()).map_err(|_| {
            StoreError::Migration("a route's identity key is not 32 bytes".to_owned())
        })?;
        let new = EndpointId::from_ed25519_public(&key);
        tx.execute(
            &format!(
                "INSERT INTO {ROUTE_MAP} (peer_id, old, new) VALUES (?1, ?2, ?3)
                 ON CONFLICT (peer_id, old) DO NOTHING"
            ),
            params![peer, old, new.as_str()],
        )
        .map_err(migration_error)?;
        let mapped: String = tx
            .query_row(
                &format!("SELECT new FROM {ROUTE_MAP} WHERE peer_id = ?1 AND old = ?2"),
                params![peer, old],
                |r| r.get(0),
            )
            .map_err(migration_error)?;
        if mapped != new.as_str() {
            return Err(StoreError::Migration(
                "one route is held under two contacts with two identity keys".to_owned(),
            ));
        }
    }
    Ok(())
}

/// v14's seven tables, built beside the ones they replace ([`rebuild_v14`]).
const V14_TABLES: &str = "
        CREATE TABLE pending_outbound_v14 (
            row_id                INTEGER PRIMARY KEY AUTOINCREMENT,
            local_endpoint_id     TEXT    NOT NULL,
            app_message_id        TEXT    NOT NULL UNIQUE,
            transport_message_id  BLOB    NOT NULL UNIQUE
                                  CHECK (length(transport_message_id) = 16),
            destination_peer      TEXT    NOT NULL,
            destination_endpoint  TEXT,
            channel_id            TEXT,
            media_type            TEXT,
            payload               BLOB    NOT NULL,
            created_at            INTEGER NOT NULL,
            last_attempt_at       INTEGER,
            attempts              INTEGER NOT NULL DEFAULT 0
        );
        CREATE TABLE unread_inbound_v14 (
            row_id            INTEGER PRIMARY KEY AUTOINCREMENT,
            local_endpoint_id TEXT    NOT NULL,
            app_message_id    TEXT    NOT NULL,
            source_peer       TEXT    NOT NULL,
            source_endpoint   TEXT,
            channel_id        TEXT,
            media_type        TEXT,
            payload           BLOB    NOT NULL,
            received_at       INTEGER NOT NULL,
            kind              TEXT    NOT NULL DEFAULT 'other',
            source_endpoint_key TEXT GENERATED ALWAYS AS (IFNULL(source_endpoint, '')) VIRTUAL,
            channel_key         TEXT GENERATED ALWAYS AS (IFNULL(channel_id, '')) VIRTUAL,
            UNIQUE(local_endpoint_id, source_peer, source_endpoint_key, channel_key, app_message_id)
        );
        CREATE TABLE kept_inbound_v14 (
            row_id            INTEGER PRIMARY KEY AUTOINCREMENT,
            local_endpoint_id TEXT    NOT NULL,
            app_message_id    TEXT    NOT NULL,
            source_peer       TEXT    NOT NULL,
            source_endpoint   TEXT,
            channel_id        TEXT,
            media_type        TEXT,
            payload           BLOB    NOT NULL,
            received_at       INTEGER NOT NULL,
            read_at           INTEGER NOT NULL,
            kept_at           INTEGER NOT NULL,
            kind              TEXT    NOT NULL DEFAULT 'other',
            source_endpoint_key TEXT GENERATED ALWAYS AS (IFNULL(source_endpoint, '')) VIRTUAL,
            channel_key         TEXT GENERATED ALWAYS AS (IFNULL(channel_id, '')) VIRTUAL,
            UNIQUE(local_endpoint_id, source_peer, source_endpoint_key, channel_key, app_message_id)
        );
        CREATE TABLE read_pairs_v14 (
            pair_id           INTEGER PRIMARY KEY AUTOINCREMENT,
            local_endpoint_id TEXT    NOT NULL,
            app_message_id    TEXT    NOT NULL,
            source_peer       TEXT    NOT NULL,
            source_endpoint   TEXT,
            channel_id        TEXT,
            at                INTEGER NOT NULL,
            source_endpoint_key TEXT GENERATED ALWAYS AS (IFNULL(source_endpoint, '')) VIRTUAL,
            channel_key         TEXT GENERATED ALWAYS AS (IFNULL(channel_id, '')) VIRTUAL,
            UNIQUE(local_endpoint_id, source_peer, source_endpoint_key, channel_key, app_message_id)
        );
        CREATE TABLE contacts_v14 (
            contact_id        TEXT    NOT NULL PRIMARY KEY,
            local_endpoint_id TEXT    NOT NULL,
            display_name      TEXT    NOT NULL,
            notes             TEXT,
            created_at        INTEGER NOT NULL,
            updated_at        INTEGER NOT NULL,
            name_source       TEXT,
            name_at           INTEGER,
            photo_source      TEXT,
            photo_at          INTEGER,
            photo             BLOB,
            name_key          TEXT    NOT NULL DEFAULT '',
            shape_key         TEXT    NOT NULL DEFAULT '',
            compat_shape_key  TEXT    NOT NULL DEFAULT '',
            UNIQUE(contact_id, local_endpoint_id)
        );
        CREATE TABLE contact_routes_v14 (
            contact_id         TEXT NOT NULL,
            local_endpoint_id  TEXT NOT NULL,
            peer_id            TEXT NOT NULL,
            endpoint_id        TEXT NOT NULL,
            device_label       TEXT,
            verification_note  TEXT,
            last_seen          INTEGER,
            identity_key       BLOB,
            UNIQUE(local_endpoint_id, peer_id, endpoint_id),
            UNIQUE(contact_id, peer_id),
            FOREIGN KEY (contact_id, local_endpoint_id)
                REFERENCES contacts (contact_id, local_endpoint_id) ON DELETE CASCADE
        );
        CREATE TABLE conversation_index_v14 (
            conversation_id   TEXT    NOT NULL,
            local_endpoint_id TEXT    NOT NULL,
            peer_id           TEXT    NOT NULL,
            endpoint_id       TEXT,
            channel_id        TEXT,
            title             TEXT,
            last_activity     INTEGER,
            card_shared_at    INTEGER,
            PRIMARY KEY (local_endpoint_id, conversation_id)
        );
";

/// The swap of v14's tables for the ones they replace, and their indexes
/// ([`rebuild_v14`]): each index as STATE.md's v14 paragraph leads it.
const V14_SWAP: &str = "
        DROP TABLE pending_outbound;
        ALTER TABLE pending_outbound_v14 RENAME TO pending_outbound;
        DROP TABLE unread_inbound;
        ALTER TABLE unread_inbound_v14 RENAME TO unread_inbound;
        DROP TABLE kept_inbound;
        ALTER TABLE kept_inbound_v14 RENAME TO kept_inbound;
        DROP TABLE read_pairs;
        ALTER TABLE read_pairs_v14 RENAME TO read_pairs;
        DROP TABLE contact_routes;
        DROP TABLE contacts;
        ALTER TABLE contacts_v14 RENAME TO contacts;
        ALTER TABLE contact_routes_v14 RENAME TO contact_routes;
        DROP TABLE conversation_index;
        ALTER TABLE conversation_index_v14 RENAME TO conversation_index;

        CREATE INDEX pending_outbound_by_identity
            ON pending_outbound (local_endpoint_id, created_at, row_id);
        CREATE INDEX unread_inbound_by_received ON unread_inbound (received_at, row_id);
        CREATE INDEX unread_inbound_by_conversation
            ON unread_inbound (local_endpoint_id, source_peer, source_endpoint_key, received_at, row_id);
        CREATE INDEX unread_inbound_by_channel
            ON unread_inbound (local_endpoint_id, channel_key, received_at, row_id);
        CREATE INDEX unread_inbound_by_kind
            ON unread_inbound (local_endpoint_id, kind, source_peer, source_endpoint, channel_id,
                               app_message_id);
        CREATE INDEX unread_inbound_by_message
            ON unread_inbound (local_endpoint_id, app_message_id, channel_id, source_peer,
                               source_endpoint, kind);
        CREATE INDEX kept_inbound_by_received ON kept_inbound (received_at, row_id);
        CREATE INDEX kept_inbound_by_conversation
            ON kept_inbound (local_endpoint_id, source_peer, source_endpoint_key, received_at, row_id);
        CREATE INDEX kept_inbound_by_channel
            ON kept_inbound (local_endpoint_id, channel_key, received_at, row_id);
        CREATE INDEX kept_inbound_by_kind
            ON kept_inbound (local_endpoint_id, kind, source_peer, source_endpoint, channel_id);
        CREATE INDEX kept_inbound_by_message
            ON kept_inbound (local_endpoint_id, app_message_id, channel_id, source_peer,
                             source_endpoint, kind);
        CREATE INDEX contacts_by_name_key ON contacts (local_endpoint_id, name_key);
        CREATE INDEX contacts_by_shape_key ON contacts (local_endpoint_id, shape_key);
        CREATE INDEX contacts_by_compat_shape_key ON contacts (local_endpoint_id, compat_shape_key);
        CREATE INDEX contact_routes_by_route ON contact_routes (peer_id, endpoint_id);
        CREATE INDEX contact_routes_by_key ON contact_routes (identity_key);
        CREATE INDEX conversation_index_by_peer
            ON conversation_index (local_endpoint_id, peer_id, endpoint_id);
";

/// Every table that gains `local_endpoint_id`, rebuilt in v14's shape with
/// `local` as every row's identity and each keyed route's pair rebound
/// through [`ROUTE_MAP`]; the AUTOINCREMENT high-water marks carried, as
/// every rebuild here carries them ([`migration_4`]).
fn rebuild_v14(tx: &Transaction<'_>, local: &str) -> Result<(), StoreError> {
    let seqs = [
        ("pending_outbound", sequence_of(tx, "pending_outbound")?),
        ("unread_inbound", sequence_of(tx, "unread_inbound")?),
        ("kept_inbound", sequence_of(tx, "kept_inbound")?),
        ("read_pairs", sequence_of(tx, "read_pairs")?),
    ];
    let routes_before = count(tx, "SELECT COUNT(*) FROM contact_routes")?;

    tx.execute_batch(V14_TABLES).map_err(migration_error)?;

    // The copies. Pending is empty by (e); every route left is keyed by
    // (c), so each is in the map; an inbound row and a read pair take the
    // endpoint [`rebound`] gives it, and an index row of a keyed pair its
    // id.
    let (unread, kept, pair) = (rebound("u", "m"), rebound("k", "m"), rebound("p", "m"));
    for copy in [
        format!(
            "INSERT INTO unread_inbound_v14
                 (row_id, local_endpoint_id, app_message_id, source_peer, source_endpoint,
                  channel_id, media_type, payload, received_at, kind)
             SELECT u.row_id, ?1, u.app_message_id, u.source_peer, {unread}, u.channel_id,
                    u.media_type, u.payload, u.received_at, u.kind
               FROM unread_inbound u LEFT JOIN {ROUTE_MAP} m
                 ON m.peer_id = u.source_peer AND m.old = u.source_endpoint"
        ),
        format!(
            "INSERT INTO kept_inbound_v14
                 (row_id, local_endpoint_id, app_message_id, source_peer, source_endpoint,
                  channel_id, media_type, payload, received_at, read_at, kept_at, kind)
             SELECT k.row_id, ?1, k.app_message_id, k.source_peer, {kept}, k.channel_id,
                    k.media_type, k.payload, k.received_at, k.read_at, k.kept_at, k.kind
               FROM kept_inbound k LEFT JOIN {ROUTE_MAP} m
                 ON m.peer_id = k.source_peer AND m.old = k.source_endpoint"
        ),
        format!(
            "INSERT INTO read_pairs_v14
                 (pair_id, local_endpoint_id, app_message_id, source_peer, source_endpoint,
                  channel_id, at)
             SELECT p.pair_id, ?1, p.app_message_id, p.source_peer, {pair}, p.channel_id, p.at
               FROM read_pairs p LEFT JOIN {ROUTE_MAP} m
                 ON m.peer_id = p.source_peer AND m.old = p.source_endpoint"
        ),
        "INSERT INTO contacts_v14
             (contact_id, local_endpoint_id, display_name, notes, created_at, updated_at,
              name_source, name_at, photo_source, photo_at, photo, name_key, shape_key,
              compat_shape_key)
         SELECT contact_id, ?1, display_name, notes, created_at, updated_at, name_source,
                name_at, photo_source, photo_at, photo, name_key, shape_key, compat_shape_key
           FROM contacts"
            .to_owned(),
        format!(
            "INSERT INTO contact_routes_v14
                 (contact_id, local_endpoint_id, peer_id, endpoint_id, device_label,
                  verification_note, last_seen, identity_key)
             SELECT r.contact_id, ?1, r.peer_id, m.new, r.device_label, r.verification_note,
                    r.last_seen, r.identity_key
               FROM contact_routes r JOIN {ROUTE_MAP} m
                 ON m.peer_id = r.peer_id AND m.old = r.endpoint_id"
        ),
        // One index row per conversation, the two of a merge become one
        // with the later share; `direct/<peer>/<endpoint>` as
        // `direct_conversation_id` writes it.
        format!(
            "INSERT INTO conversation_index_v14
                 (conversation_id, local_endpoint_id, peer_id, endpoint_id, channel_id, title,
                  last_activity, card_shared_at)
             SELECT CASE WHEN e IS NULL THEN conversation_id
                         ELSE 'direct/' || peer_id || '/' || e END AS cid,
                    ?1, peer_id, e, channel_id, MAX(title), MAX(last_activity),
                    MAX(card_shared_at)
               FROM (SELECT c.conversation_id, c.peer_id, c.channel_id, c.title,
                            c.last_activity, c.card_shared_at,
                            IFNULL(m.new, c.endpoint_id) AS e
                       FROM conversation_index c LEFT JOIN {ROUTE_MAP} m
                         ON m.peer_id = c.peer_id AND m.old = c.endpoint_id)
              GROUP BY cid"
        ),
    ] {
        tx.execute(&copy, params![local]).map_err(migration_error)?;
    }
    if count(tx, "SELECT COUNT(*) FROM contact_routes_v14")? != routes_before {
        return Err(StoreError::Migration(
            "a route was not rebound to the id its key derives".to_owned(),
        ));
    }

    tx.execute_batch(V14_SWAP).map_err(migration_error)?;

    for (table, seq) in seqs {
        let id = if table == "read_pairs" {
            "pair_id"
        } else {
            "row_id"
        };
        carry_sequence_of(tx, table, id, seq)?;
    }
    Ok(())
}

/// (a)'s `own_cards` half: the card keyed by a label -- the first
/// identity's, the only one a build before v14 wrote -- rekeyed to
/// `local`. A row already keyed by `local` stays, and a row keyed by a
/// derived id is another identity's and stays. Of several label rows, which
/// no build wrote, the most recently updated is the one rekeyed; every
/// other label row goes, since no table holds a label after v14.
fn rekey_own_card(tx: &Transaction<'_>, local: &str) -> Result<(), StoreError> {
    let rows: Vec<(String, i64)> = tx
        .prepare("SELECT endpoint_id, updated_at FROM own_cards")
        .and_then(|mut s| s.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect())
        .map_err(migration_error)?;
    let has_first = rows.iter().any(|(id, _)| id == local);
    let mut labels: Vec<(String, i64)> = rows
        .into_iter()
        .filter(|(id, _)| EndpointId::parse_derived(id.as_str()).is_err())
        .collect();
    labels.sort_by(|(a, at), (b, bt)| bt.cmp(at).then_with(|| b.cmp(a)));
    let mut labels = labels.into_iter();
    if !has_first && let Some((newest, _)) = labels.next() {
        tx.execute(
            "UPDATE own_cards SET endpoint_id = ?2 WHERE endpoint_id = ?1",
            params![newest, local],
        )
        .map_err(migration_error)?;
    }
    for (label, _) in labels {
        tx.execute(
            "DELETE FROM own_cards WHERE endpoint_id = ?1",
            params![label],
        )
        .map_err(migration_error)?;
    }
    Ok(())
}

/// Every foreign key holds, read before the commit of a migration that ran
/// with them off: a row naming a parent the store does not hold fails the
/// migration, and the transaction is rolled back with the version it
/// started from (STATE.md §Migrations;
/// `an_orphan_route_fails_the_migration_and_leaves_v13`).
fn foreign_keys_hold(tx: &Transaction<'_>) -> Result<(), StoreError> {
    let orphans = tx
        .prepare("PRAGMA foreign_key_check")
        .and_then(|mut s| {
            s.query_map([], |_| Ok(()))?
                .collect::<Result<Vec<()>, _>>()
                .map(|rows| rows.len())
        })
        .map_err(migration_error)?;
    if orphans != 0 {
        return Err(StoreError::Migration(format!(
            "{orphans} rows name a parent row the store does not hold; nothing was migrated"
        )));
    }
    Ok(())
}

/// v15 — the pending-add record (STATE.md's pending-add paragraph,
/// ADR-0061 decision 7, A 2026-11-26): one row per local `EndpointId` the
/// add form asked for and the client does not yet know to be an identity.
/// The id and nothing else -- no alias, no client kinds, no name, no
/// time: the form's values are the session's. Keyed by the id, so two
/// forms cannot write one id twice. A table build only: no row is written.
fn migration_15(tx: &Transaction<'_>) -> Result<(), StoreError> {
    tx.execute_batch(
        "
        CREATE TABLE pending_adds (
            endpoint_id  TEXT  NOT NULL PRIMARY KEY
        );
        ",
    )
    .map_err(migration_error)
}

/// v16 — a replacement's two records (STATE.md's replacement paragraph,
/// ADR-0067 decision 5, ADR-0061 decision 7), both content-free.
///
/// `replaces`: one row saying the identity `new_endpoint_id` replaces the
/// identity `old_endpoint_id`. Keyed by the old id, so at most one row
/// names an old identity; the new id UNIQUE, so one new identity replaces
/// one old one; never an identity replacing itself. `carried`, 0 or 1 and
/// nothing else, says whether the share-again list was written: set to 1
/// in the transaction that writes it, so a replacement finished after a
/// restart knows whether its list was carried (the architecture role's
/// ruling of 2026-12-02 for this build).
///
/// `share_again`: the old identity's remote routes, `{peer_id,
/// endpoint_id}` and their place (`position` 0 the most recently shared),
/// stored under the NEW identity's `local_endpoint_id`. No title and no
/// message. One row per route under an identity, one route per place.
///
/// A table build only: no row is written.
fn migration_16(tx: &Transaction<'_>) -> Result<(), StoreError> {
    tx.execute_batch(
        "
        CREATE TABLE replaces (
            old_endpoint_id  TEXT  NOT NULL PRIMARY KEY,
            new_endpoint_id  TEXT  NOT NULL UNIQUE,
            carried          INTEGER NOT NULL DEFAULT 0 CHECK (carried IN (0, 1)),
            CHECK (old_endpoint_id <> new_endpoint_id)
        );
        CREATE TABLE share_again (
            local_endpoint_id  TEXT     NOT NULL,
            position           INTEGER  NOT NULL,
            peer_id            TEXT     NOT NULL,
            endpoint_id        TEXT     NOT NULL,
            PRIMARY KEY (local_endpoint_id, position),
            UNIQUE (local_endpoint_id, peer_id, endpoint_id)
        );
        ",
    )
    .map_err(migration_error)
}

/// v17 -- the replaces record's second mark (STATE.md's replacement
/// paragraph, ADR-0067 decision 5, A 2026-12-03 and A 2026-12-04).
///
/// `turned_off`, 0 or 1 and nothing else, says that a replacement of the
/// first identity turned it off in its last step: set once that turning
/// off is answered, by [`crate::HumanStore::mark_turned_off`] and nothing
/// else, so a first identity found on with it set is a finished
/// replacement the person turned on again, and one found with it unset is
/// a replacement to finish. The store does not know which identity is the
/// first; the client's engine is the one caller.
///
/// Every row a v16 store holds is written unset: no v16 build wrote a row
/// naming the first identity, whose replacement it refused (the
/// architecture role's ruling Q6 of 2026-12-04;
/// `a_v16_store_gains_the_second_mark_unset_and_keeps_its_records`).
fn migration_17(tx: &Transaction<'_>) -> Result<(), StoreError> {
    tx.execute_batch(
        "
        ALTER TABLE replaces
          ADD COLUMN turned_off INTEGER NOT NULL DEFAULT 0 CHECK (turned_off IN (0, 1));
        ",
    )
    .map_err(migration_error)
}

/// v18 -- an identity's joined channels (STATE.md's paragraph on an
/// identity's joined channels, A 2026-12-03; architect-cto's rulings of
/// 2026-12-05 for this build).
///
/// `channel_joins`: one row per `{local_endpoint_id, channel_id}` the
/// identity joined by an act of the client, keyed by the pair, so one
/// identity holds one row of a channel. `joined_at` is the local time of
/// the person's own Join at the row's commit: read for the list's order
/// alone, changed by no post, sent nowhere. The row holds nothing of a
/// post, and nothing of a Leave is kept: a Leave deletes the row. At most
/// 64 rows under one identity, a bound the insert's transaction checks
/// (`store::channel_joins`), not the table.
///
/// A table build only: no row is written, not for `channels.desired`,
/// which is the configuration's and no row's, and not for a channel
/// conversation the store already holds
/// (`a_v17_store_opens_at_the_current_version_with_an_empty_join_table_and_every_row_kept`).
fn migration_18(tx: &Transaction<'_>) -> Result<(), StoreError> {
    tx.execute_batch(
        "
        CREATE TABLE channel_joins (
            local_endpoint_id  TEXT     NOT NULL,
            channel_id         TEXT     NOT NULL,
            joined_at          INTEGER  NOT NULL,
            PRIMARY KEY (local_endpoint_id, channel_id)
        );
        ",
    )
    .map_err(migration_error)
}

/// v19 -- whether the person has saved an own card (contact-cards design
/// 5.3 and 5.7.6, "No name yet"; architect-cto's ruling of 2026-12-16,
/// REPLY 01a27f24).
///
/// `own_cards.person_saved`, 0 or 1 and nothing else: 0 while the card
/// holds the route label the client made for it and the person has not
/// saved it since, 1 from the first Save, whatever name it holds, the
/// label included. A name alone cannot tell the two apart: a person may
/// save the label as their name. Local to the row: no card that is sent
/// and no log line carries it.
///
/// A row from before takes 0 where it reads as the client made it and
/// the person has not saved it since (STATE.md's Schema v19 paragraph):
/// no surname, no photo, its `updated_at` equal to its `created_at`, and
/// the name the client gave it. That name has two forms. On any row it
/// is the row's own `endpoint_id`. On the first identity's row it is
/// also any name that is not a derived `EndpointId`
/// (`EndpointId::parse_derived` fails on it): a client before v14 named
/// the card it made by the route label, v14's `rekey_own_card` moved
/// that row to the first identity's derived id and left its name, and
/// no table holds the label since. The second form is read on the first
/// identity's row alone: a store before v14 held no other card, and an
/// identity added since by a Create that carried a name was written
/// once, both times equal, with a name that is no id -- the person's,
/// which takes 1. Every other row takes 1, a name that is a derived id
/// other than the row's own included
/// (`a_v18_store_marks_each_card_by_the_rule`).
fn migration_19(tx: &Transaction<'_>, first_identity: &EndpointId) -> Result<(), StoreError> {
    tx.execute(
        "ALTER TABLE own_cards
           ADD COLUMN person_saved INTEGER NOT NULL DEFAULT 0 CHECK (person_saved IN (0, 1))",
        [],
    )
    .map_err(migration_error)?;
    tx.execute(
        "UPDATE own_cards SET person_saved = 1
           WHERE NOT (surname IS NULL
                      AND photo IS NULL
                      AND updated_at = created_at
                      AND (name = endpoint_id OR endpoint_id = ?1))",
        params![first_identity.as_str()],
    )
    .map_err(migration_error)?;
    // The first identity's row, left at 0 under a name not its own id:
    // whether that name is a derived id is asked here, which SQL cannot.
    let name: Option<String> = tx
        .query_row(
            "SELECT name FROM own_cards
               WHERE endpoint_id = ?1 AND person_saved = 0 AND name <> endpoint_id",
            params![first_identity.as_str()],
            |r| r.get(0),
        )
        .optional()
        .map_err(migration_error)?;
    if name.is_some_and(|name| EndpointId::parse_derived(&name).is_ok()) {
        tx.execute(
            "UPDATE own_cards SET person_saved = 1 WHERE endpoint_id = ?1",
            params![first_identity.as_str()],
        )
        .map_err(migration_error)?;
    }
    Ok(())
}

/// v13 — a reply's target by its id (STATE.md's v13 paragraph;
/// `design/2026-10-27-start-window.md` §5.2, architect-cto's DECISION
/// 01a1a081): `_by_message` on each inbound table, so whether a
/// conversation stores a reply's target is one probe of an index entry,
/// never a row read. Led by the id, so one index serves both shapes of
/// conversation: a direct one fixes all five columns, a channel the id
/// and the channel, whoever published (the UNIQUE key leads with the
/// publisher, so it cannot serve a channel). `kind` is in the entry
/// because v10 appended it after `payload`: read from the row, it is
/// read past the body. Over the tables' own columns for v10's reason (a
/// generated column is recomputed from its row). An index build only: no
/// row is written.
fn migration_13(tx: &Transaction<'_>) -> Result<(), StoreError> {
    tx.execute_batch(
        "
        CREATE INDEX unread_inbound_by_message
            ON unread_inbound (app_message_id, channel_id, source_peer, source_endpoint, kind);
        CREATE INDEX kept_inbound_by_message
            ON kept_inbound (app_message_id, channel_id, source_peer, source_endpoint, kind);
        ",
    )
    .map_err(migration_error)
}

/// v12 — the same-name rule's other two keys (STATE.md's v12 paragraph;
/// contact-cards design 5.4.1, architect-cto's DECISION 01a19125-a00a):
/// `contacts.shape_key` and `compat_shape_key` beside `name_key`, which
/// stays the case key, each indexed, so a card's same-name standing is
/// three indexed equalities and never a scan. Both start empty and carry
/// no version row of their own: `name_key_version` moves to 2 with this
/// build, so the first open derives all three keys of every contact
/// (`refresh_name_keys`) before any standing reads one. Derived from the
/// display name alone; no content table gains content.
fn migration_12(tx: &Transaction<'_>) -> Result<(), StoreError> {
    tx.execute_batch(
        "
        ALTER TABLE contacts ADD COLUMN shape_key TEXT NOT NULL DEFAULT '';
        ALTER TABLE contacts ADD COLUMN compat_shape_key TEXT NOT NULL DEFAULT '';
        CREATE INDEX contacts_by_shape_key ON contacts (shape_key);
        CREATE INDEX contacts_by_compat_shape_key ON contacts (compat_shape_key);
        ",
    )
    .map_err(migration_error)
}

/// v11 — the Chats list's conversations from indexes alone (STATE.md's
/// v11 paragraph, #492's review F2): `kept_inbound_by_kind` widened from
/// `(kind)` to `(kind, source_peer, source_endpoint, channel_id)`, the
/// shape `unread_inbound_by_kind` has without its trailing
/// `app_message_id`, over the table's own columns for v10's reason (a
/// generated column is recomputed from its row, never read from the
/// index), so the set of conversations with a kept row this build shows
/// reads no kept row. An index rebuild only: no row is written.
fn migration_11(tx: &Transaction<'_>) -> Result<(), StoreError> {
    tx.execute_batch(
        "
        DROP INDEX kept_inbound_by_kind;
        CREATE INDEX kept_inbound_by_kind
            ON kept_inbound (kind, source_peer, source_endpoint, channel_id);
        ",
    )
    .map_err(migration_error)
}

/// v10 — the start window (`design/2026-10-27-start-window.md`; STATE.md's
/// v10 paragraph, architect-cto's rulings of 2026-10-27 to j68's A1-A5):
/// two derived, content-free columns and the indexes the start's reads
/// need, so that opening the app reads counts and summaries, never every
/// row.
///
/// - `contacts.name_key`: the comparison key of the display name
///   (`name_key`), so a card's standing is indexed queries, not every
///   contact decoded per card.
/// - `kind` on `unread_inbound` and `kept_inbound`: the row's envelope kind
///   as the client classifies it at commit, `text`, `card` or `other` (a
///   row this build cannot show), so the badge is an indexed count.
///
/// Both start as their column default here -- an empty key, `other` -- and
/// carry no version row, so the first open recomputes every key and the
/// client reclassifies every row before anything is counted: one path
/// for this migration and for a later change of normalisation or
/// classification (`refresh_name_keys`, the inbound-kind version). The
/// indexes are on the columns already in the rows, and go with the row
/// they index, two of them (`_by_kind`) covering the badge's and the
/// hidden counts so that no row is read for either. No content table
/// gains content.
fn migration_10(tx: &Transaction<'_>) -> Result<(), StoreError> {
    tx.execute_batch(
        "
        ALTER TABLE contacts ADD COLUMN name_key TEXT NOT NULL DEFAULT '';
        ALTER TABLE unread_inbound ADD COLUMN kind TEXT NOT NULL DEFAULT 'other';
        ALTER TABLE kept_inbound ADD COLUMN kind TEXT NOT NULL DEFAULT 'other';
        CREATE INDEX contacts_by_name_key ON contacts (name_key);
        CREATE INDEX contact_routes_by_route ON contact_routes (peer_id, endpoint_id);
        CREATE INDEX contact_routes_by_key ON contact_routes (identity_key);
        CREATE INDEX unread_inbound_by_conversation
            ON unread_inbound (source_peer, source_endpoint_key, received_at, row_id);
        CREATE INDEX unread_inbound_by_channel
            ON unread_inbound (channel_key, received_at, row_id);
        CREATE INDEX kept_inbound_by_conversation
            ON kept_inbound (source_peer, source_endpoint_key, received_at, row_id);
        CREATE INDEX kept_inbound_by_channel
            ON kept_inbound (channel_key, received_at, row_id);
        CREATE INDEX unread_inbound_by_kind
            ON unread_inbound (kind, source_peer, source_endpoint, channel_id, app_message_id);
        CREATE INDEX kept_inbound_by_kind ON kept_inbound (kind);
        ",
    )
    .map_err(migration_error)
}

/// v9 — contact cards (plan §29 step 2; ADR-0059, ADR-0063; architect-cto's
/// DECISION 01a161b2 Q1): STATE.md's columns for them, added in place.
///
/// - `contacts.name_source`, `name_at`, `photo_source`, `photo_at`: where
///   the name and the photo came from (`card` or `person`) and when, so
///   an accepted card never overwrites a local edit and the contact page
///   says which is which. NULL on every contact from before: those were
///   typed, and a typed value is the person's.
/// - `contacts.photo`: the accepted card's encoded photo as received,
///   within the card's 24,576-byte bound, kept only when it decodes
///   within 256 × 256 at Accept and decoded again at display; and
///   `avatar_ref` dropped, since a photo is bytes and never a reference
///   (ADR-0059 A 2026-10-22 (iv)). No writer ever set it.
/// - `contact_routes.identity_key`: the 32-byte key the first accepted
///   card on the route recorded, NULL until then and on a typed route.
/// - `UNIQUE(contact_id, peer_id)` on `contact_routes`: a contact holds at
///   most one route per `PeerId` (ADR-0061 decision 4). A table constraint,
///   as every unique key of the store is, so the table is rebuilt (no
///   AUTOINCREMENT to carry, its rows copied). No writer made routes
///   before v9, so no row can break it; one that did would fail the
///   migration loudly, never be dropped.
/// - `conversation_index.card_shared_at`: when the conversation's
///   identity last shared its card there -- when its card row reached
///   Accepted by remote transport (cards section 5.3).
/// - `own_cards`: each identity's own card, keyed by its `EndpointId` —
///   what the person writes about themselves, outside ADR-0044's three
///   states, and nobody else's content.
///
/// `local_endpoint_id` and the composite foreign key are schema v14's
/// ([`migration_14`], ADR-0061), not this migration's. No content table changes, and the
/// identity's private key is in a file beside the store and never here.
fn migration_9(tx: &Transaction<'_>) -> Result<(), StoreError> {
    tx.execute_batch(
        "
        ALTER TABLE contacts ADD COLUMN name_source TEXT;
        ALTER TABLE contacts ADD COLUMN name_at INTEGER;
        ALTER TABLE contacts ADD COLUMN photo_source TEXT;
        ALTER TABLE contacts ADD COLUMN photo_at INTEGER;
        ALTER TABLE contacts ADD COLUMN photo BLOB;
        ALTER TABLE contacts DROP COLUMN avatar_ref;
        CREATE TABLE contact_routes_v9 (
            contact_id         TEXT NOT NULL REFERENCES contacts(contact_id) ON DELETE CASCADE,
            peer_id            TEXT NOT NULL,
            endpoint_id        TEXT NOT NULL,
            device_label       TEXT,
            verification_note  TEXT,
            last_seen          INTEGER,
            identity_key       BLOB,
            UNIQUE(contact_id, peer_id, endpoint_id),
            UNIQUE(contact_id, peer_id)
        );
        INSERT INTO contact_routes_v9
            (contact_id, peer_id, endpoint_id, device_label, verification_note, last_seen)
            SELECT contact_id, peer_id, endpoint_id, device_label, verification_note, last_seen
            FROM contact_routes;
        DROP TABLE contact_routes;
        ALTER TABLE contact_routes_v9 RENAME TO contact_routes;
        ALTER TABLE conversation_index ADD COLUMN card_shared_at INTEGER;
        CREATE TABLE own_cards (
            endpoint_id  TEXT    NOT NULL PRIMARY KEY,
            name         TEXT    NOT NULL,
            surname      TEXT,
            photo        BLOB,
            created_at   INTEGER NOT NULL,
            updated_at   INTEGER NOT NULL
        );
        ",
    )
    .map_err(migration_error)
}

/// v8 — the inbound walk's sort key is indexed: `(received_at, row_id)`
/// on each inbound content table (SPIKE-011; architect-cto's ruling,
/// REPLY 01a15f1a).
///
/// The client's start-up walk pages both tables in that order
/// (`read_inbound_table`), and without an index every page was a full
/// scan and a sort of the whole table. Content-free: the index holds the
/// time of receipt and the row id, both already columns of the row, and
/// goes with the row it indexes, so a released message leaves nothing
/// behind in it. No table is rebuilt and none changes shape (STATE.md's
/// logical tables are unchanged); [`verify_shape`] holds the two indexes
/// by name and column, as it holds every other part of the schema.
/// `the_inbound_walk_reads_its_index_not_a_sort` pins the plan.
fn migration_8(tx: &Transaction<'_>) -> Result<(), StoreError> {
    tx.execute_batch(
        "
        CREATE INDEX unread_inbound_by_received ON unread_inbound (received_at, row_id);
        CREATE INDEX kept_inbound_by_received ON kept_inbound (received_at, row_id);
        ",
    )
    .map_err(migration_error)
}

/// v7 — the read pairs: a bounded, content-free record of messages read
/// and not kept (STATE.md `read_pairs`; architect-cto's Q5 ruling, relay
/// seq 11163).
///
/// A pair is the store's own inbound identity -- the source peer, and the
/// endpoint for a direct message or the channel for a broadcast, keyed
/// with the same generated columns as the inbound tables -- and the
/// sender's application id, with the time it was written. NOTHING ELSE:
/// no body, no media type, no times of receipt, so a pair cannot
/// reconstruct a deleted message (RETENTION.md §5). `pair_id` orders the
/// pairs for eviction, oldest first.
fn migration_7(tx: &Transaction<'_>) -> Result<(), StoreError> {
    tx.execute_batch(
        "
        CREATE TABLE read_pairs (
            pair_id         INTEGER PRIMARY KEY AUTOINCREMENT,
            app_message_id  TEXT    NOT NULL,
            source_peer     TEXT    NOT NULL,
            source_endpoint TEXT,
            channel_id      TEXT,
            at              INTEGER NOT NULL,
            source_endpoint_key TEXT GENERATED ALWAYS AS (IFNULL(source_endpoint, '')) VIRTUAL,
            channel_key         TEXT GENERATED ALWAYS AS (IFNULL(channel_id, '')) VIRTUAL,
            UNIQUE(source_peer, source_endpoint_key, channel_key, app_message_id)
        );
        ",
    )
    .map_err(migration_error)
}

/// v6 — a pending row carries the transport `MessageId` its sends use.
///
/// Minted once, by the caller, when the row is committed, and reused by
/// every retry of that row -- across restarts too, which is the point: a
/// retry after restart that minted a fresh id would defeat the
/// receiver's dedup (ADR-0019) and deliver twice. Kept apart from
/// `app_message_id` on purpose (`HUMAN-CHAT.md` §Compression, line 38's
/// separation, A 2026-10-01). Content-free: sixteen random bytes.
///
/// The table is rebuilt because SQLite cannot add a NOT NULL UNIQUE
/// column in place. A row pending before v6 was never sent under a
/// stored id, so a fresh `randomblob(16)` is its id from here on; the
/// AUTOINCREMENT high-water mark is carried, as in [`migration_2`], so
/// no id allocated before the rebuild is allocated again after it.
fn migration_6(tx: &Transaction<'_>) -> Result<(), StoreError> {
    let seq = sequence_of(tx, "pending_outbound")?;
    tx.execute_batch(
        "
        CREATE TABLE pending_outbound_v6 (
            row_id                INTEGER PRIMARY KEY AUTOINCREMENT,
            app_message_id        TEXT    NOT NULL UNIQUE,
            transport_message_id  BLOB    NOT NULL UNIQUE
                                  CHECK (length(transport_message_id) = 16),
            destination_peer      TEXT    NOT NULL,
            destination_endpoint  TEXT,
            channel_id            TEXT,
            media_type            TEXT,
            payload               BLOB    NOT NULL,
            created_at            INTEGER NOT NULL,
            last_attempt_at       INTEGER,
            attempts              INTEGER NOT NULL DEFAULT 0
        );
        INSERT INTO pending_outbound_v6
            (row_id, app_message_id, transport_message_id, destination_peer,
             destination_endpoint, channel_id, media_type, payload, created_at,
             last_attempt_at, attempts)
            SELECT row_id, app_message_id, randomblob(16), destination_peer,
                   destination_endpoint, channel_id, media_type, payload, created_at,
                   last_attempt_at, attempts FROM pending_outbound;
        DROP TABLE pending_outbound;
        ALTER TABLE pending_outbound_v6 RENAME TO pending_outbound;
        ",
    )
    .map_err(migration_error)?;
    carry_sequence(tx, "pending_outbound", seq)
}

/// v5 — the three content-free application tables (plan §17 (4)).
///
/// STATE.md's `contacts`, `contact_routes` and `conversation_index`,
/// column for column, and NOTHING that holds a body: a contact is a
/// display name and a note, a route is a `PeerId` and an `EndpointId`
/// label (ADR-0043: a contact groups routes locally and is not
/// transport-authenticated), and a conversation's `title` is user-set or
/// a contact's display name, never derived from message text, with a
/// `last_activity` timestamp and nothing else (`RETENTION.md` §5,
/// "content-free application metadata"). No trust state is stored: it
/// has no source until Stage 15, and `contact_routes.last_seen` stays
/// NULL until one is decided. Created inside [`migrate`]'s transaction,
/// as every migration is; a route goes with its contact.
fn migration_5(tx: &Transaction<'_>) -> Result<(), StoreError> {
    tx.execute_batch(
        "
        CREATE TABLE contacts (
            contact_id    TEXT    NOT NULL PRIMARY KEY,
            display_name  TEXT    NOT NULL,
            avatar_ref    TEXT,
            notes         TEXT,
            created_at    INTEGER NOT NULL,
            updated_at    INTEGER NOT NULL
        );
        CREATE TABLE contact_routes (
            contact_id         TEXT NOT NULL REFERENCES contacts(contact_id) ON DELETE CASCADE,
            peer_id            TEXT NOT NULL,
            endpoint_id        TEXT NOT NULL,
            device_label       TEXT,
            verification_note  TEXT,
            last_seen          INTEGER,
            UNIQUE(contact_id, peer_id, endpoint_id)
        );
        CREATE TABLE conversation_index (
            conversation_id  TEXT    NOT NULL PRIMARY KEY,
            peer_id          TEXT    NOT NULL,
            endpoint_id      TEXT,
            channel_id       TEXT,
            title            TEXT,
            last_activity    INTEGER
        );
        ",
    )
    .map_err(migration_error)
}

/// v4 — inbound identity is scoped to the channel as well.
///
/// The v3 key was `(source_peer, source_endpoint_key, app_message_id)`,
/// and a broadcast carries no source endpoint, so its endpoint key is the
/// empty string: for broadcast, the effective scope was the publisher
/// and the application id alone, whatever the channel. A publisher
/// sending one envelope to two channels -- which nothing in HumanChat's
/// shape forbids, and which the transport itself keeps apart by
/// publisher, CHANNEL and message id -- had its second delivery refused
/// as a duplicate, and the store could hold only the first channel's
/// record. `keep`'s conflict check refused the mismatch by name rather
/// than keeping the wrong body, but could not keep both.
///
/// `channel_key` collapses NULL to the empty string exactly as
/// `source_endpoint_key` does, and for the same reason (NULLs are
/// DISTINCT in a UNIQUE key): `channel/channel-id.schema.json` gives a
/// `ChannelId` a non-empty grammar, so the empty string aliases no real
/// channel and a direct delivery -- no channel -- keeps a scope of its
/// own. VIRTUAL, verified by expression, exactly as the endpoint key.
///
/// # The rebuild carries the row-id high-water mark
///
/// A rebuild that copies the surviving rows and their ids preserves the
/// ids but NOT the table's `sqlite_sequence` entry: the new table's next
/// id is the largest surviving id plus one, so the id of a message
/// deleted before the migration is handed to a message stored after it,
/// and a row handle held across the boundary -- a second store instance
/// still open -- would address the wrong message. AUTOINCREMENT exists
/// here precisely so an id is never reused (the module note on it).
/// [`carry_sequence`] restores the entry to the larger of the previous
/// high-water mark and the largest copied id; [`migration_2`] and
/// [`migration_3`] carry it the same way, so a v1 or v2 database
/// upgrading through all three keeps it too. Pinned by
/// `a_rebuild_keeps_the_row_id_high_water_mark`.
fn migration_4(tx: &Transaction<'_>) -> Result<(), StoreError> {
    let unread_seq = sequence_of(tx, "unread_inbound")?;
    let kept_seq = sequence_of(tx, "kept_inbound")?;
    tx.execute_batch(
        "
        CREATE TABLE unread_inbound_v4 (
            row_id          INTEGER PRIMARY KEY AUTOINCREMENT,
            app_message_id  TEXT    NOT NULL,
            source_peer     TEXT    NOT NULL,
            source_endpoint TEXT,
            channel_id      TEXT,
            media_type      TEXT,
            payload         BLOB    NOT NULL,
            received_at     INTEGER NOT NULL,
            source_endpoint_key TEXT GENERATED ALWAYS AS (IFNULL(source_endpoint, '')) VIRTUAL,
            channel_key         TEXT GENERATED ALWAYS AS (IFNULL(channel_id, '')) VIRTUAL,
            UNIQUE(source_peer, source_endpoint_key, channel_key, app_message_id)
        );
        INSERT INTO unread_inbound_v4
            (row_id, app_message_id, source_peer, source_endpoint, channel_id,
             media_type, payload, received_at)
            SELECT row_id, app_message_id, source_peer, source_endpoint, channel_id,
                   media_type, payload, received_at FROM unread_inbound;
        DROP TABLE unread_inbound;
        ALTER TABLE unread_inbound_v4 RENAME TO unread_inbound;

        CREATE TABLE kept_inbound_v4 (
            row_id          INTEGER PRIMARY KEY AUTOINCREMENT,
            app_message_id  TEXT    NOT NULL,
            source_peer     TEXT    NOT NULL,
            source_endpoint TEXT,
            channel_id      TEXT,
            media_type      TEXT,
            payload         BLOB    NOT NULL,
            received_at     INTEGER NOT NULL,
            read_at         INTEGER NOT NULL,
            kept_at         INTEGER NOT NULL,
            source_endpoint_key TEXT GENERATED ALWAYS AS (IFNULL(source_endpoint, '')) VIRTUAL,
            channel_key         TEXT GENERATED ALWAYS AS (IFNULL(channel_id, '')) VIRTUAL,
            UNIQUE(source_peer, source_endpoint_key, channel_key, app_message_id)
        );
        INSERT INTO kept_inbound_v4
            (row_id, app_message_id, source_peer, source_endpoint, channel_id,
             media_type, payload, received_at, read_at, kept_at)
            SELECT row_id, app_message_id, source_peer, source_endpoint, channel_id,
                   media_type, payload, received_at, read_at, kept_at FROM kept_inbound;
        DROP TABLE kept_inbound;
        ALTER TABLE kept_inbound_v4 RENAME TO kept_inbound;
        ",
    )
    .map_err(migration_error)?;
    carry_sequence(tx, "unread_inbound", unread_seq)?;
    carry_sequence(tx, "kept_inbound", kept_seq)
}

/// The AUTOINCREMENT high-water mark of `table`, before a rebuild drops
/// it: `None` when the table never allocated an id.
fn sequence_of(tx: &Transaction<'_>, table: &str) -> Result<Option<i64>, StoreError> {
    tx.query_row(
        "SELECT seq FROM sqlite_sequence WHERE name = ?1",
        [table],
        |r| r.get::<_, i64>(0),
    )
    .optional()
    .map_err(migration_error)
}

/// Restore `table`'s AUTOINCREMENT high-water mark after a rebuild to
/// the larger of what it was and the largest id the rebuild copied, so
/// no id allocated before the migration is allocated again after it.
/// `sqlite_sequence` is plain DML for this purpose; the rename carried
/// the new table's own entry, which is replaced.
fn carry_sequence(
    tx: &Transaction<'_>,
    table: &str,
    previous: Option<i64>,
) -> Result<(), StoreError> {
    carry_sequence_of(tx, table, "row_id", previous)
}

/// [`carry_sequence`] for a table whose rowid is the column `id`.
fn carry_sequence_of(
    tx: &Transaction<'_>,
    table: &str,
    id: &str,
    previous: Option<i64>,
) -> Result<(), StoreError> {
    let copied: i64 = tx
        .query_row(
            &format!("SELECT IFNULL(MAX({id}), 0) FROM {table}"),
            [],
            |r| r.get(0),
        )
        .map_err(migration_error)?;
    let high_water = previous.unwrap_or(0).max(copied);
    tx.execute("DELETE FROM sqlite_sequence WHERE name = ?1", [table])
        .map_err(migration_error)?;
    if high_water > 0 {
        tx.execute(
            "INSERT INTO sqlite_sequence (name, seq) VALUES (?1, ?2)",
            rusqlite::params![table, high_water],
        )
        .map_err(migration_error)?;
    }
    Ok(())
}

/// v3 — inbound identity is scoped to the endpoint as well as the peer.
///
/// `ENDPOINTS.md` is explicit about why, and the store was one scope
/// level short of it:
///
/// > Including `source_endpoint` prevents a message ID collision between
/// > two endpoints on the same authenticated peer from suppressing an
/// > independent delivery.
///
/// `direct/dedup-key.schema.json` says the same thing about transport's
/// key. That is a different layer — `app_message_id` is `HumanChatV2`'s
/// application identity, not `DirectContentFingerprintV1` — but the harm
/// is identical here, and it is the harm [`migration_2`] was written to
/// stop: one peer's `human` and `automation` endpoints reusing an id
/// collapsed into one row, and the second message silently never reached
/// durable state while the caller was told it had.
///
/// # Why a generated column and not `UNIQUE(source_peer, source_endpoint, app_message_id)`
///
/// `source_endpoint` is nullable — direct inbound always carries one, but
/// the record type permits `None` and broadcast has no source endpoint at
/// all. SQLite treats NULLs in a UNIQUE key as DISTINCT, so the direct
/// spelling silently removes dedup for every row whose endpoint is NULL:
/// two identical unendpointed messages both insert, and the keep upsert's
/// `ON CONFLICT` never fires. Widening the key that way would have
/// reintroduced, for NULL endpoints, precisely the bug being fixed.
///
/// `source_endpoint_key` collapses NULL to the empty string. That cannot
/// alias a real endpoint: `endpoints/endpoint-id.schema.json` (ADR-0067)
/// gives the grammar as `^12D3KooW[1-9A-HJ-NP-Za-km-z]{44}$` with
/// `minLength: 52`, so an `EndpointId` always begins `12D3KooW` and is
/// fifty-two characters long, and the empty string is outside the language.
/// It is
/// VIRTUAL: it computes on read and stores nothing, so it is not a second
/// place a body can be kept and does not widen the content surface
/// ADR-0044 bounds. `PRAGMA table_info` does not report generated columns
/// at all, so [`EXPECTED_SCHEMA`] does not list it among the columns. The
/// unique key names it, and [`index_key_columns`] reads a key from
/// `PRAGMA index_xinfo` by column NAME, so [`verify_shape`]'s unique-key
/// assertion holds the column this migration wrote. A unique index over
/// `IFNULL(source_endpoint, '')` itself would read as `<expression>`,
/// which names no expression: one over a constant would read the same.
/// `a_unique_key_over_an_expression_is_not_the_generated_column_this_build_wrote`
/// plants both and holds the refusal.
///
/// The NAME alone is still not enough: a column of the same name
/// generated from a constant presents an identical column list and an
/// identical unique key while collapsing every endpoint again. So
/// [`verify_shape`] evaluates what each generated column computes
/// ([`TableShape::generated`], [`generated_columns_compute_what_we_wrote`])
/// rather than reading its declaration text, which a comment can forge:
/// `a_generated_key_with_the_right_name_and_a_different_expression_is_refused`
/// and `a_decoy_comment_carrying_the_expected_declaration_does_not_excuse_a_constant`
/// hold it.
///
/// The copy is a plain `INSERT`: this migration WIDENS the key, and a
/// wider key cannot turn two distinct rows into a collision. A failure
/// here is real corruption, not an expected duplicate, so it is not
/// suppressed with `OR IGNORE`.
fn migration_3(tx: &Transaction<'_>) -> Result<(), StoreError> {
    let unread_seq = sequence_of(tx, "unread_inbound")?;
    let kept_seq = sequence_of(tx, "kept_inbound")?;
    tx.execute_batch(
        "
        CREATE TABLE unread_inbound_v3 (
            row_id          INTEGER PRIMARY KEY AUTOINCREMENT,
            app_message_id  TEXT    NOT NULL,
            source_peer     TEXT    NOT NULL,
            source_endpoint TEXT,
            channel_id      TEXT,
            media_type      TEXT,
            payload         BLOB    NOT NULL,
            received_at     INTEGER NOT NULL,
            source_endpoint_key TEXT GENERATED ALWAYS AS (IFNULL(source_endpoint, '')) VIRTUAL,
            UNIQUE(source_peer, source_endpoint_key, app_message_id)
        );
        INSERT INTO unread_inbound_v3
            (row_id, app_message_id, source_peer, source_endpoint, channel_id,
             media_type, payload, received_at)
            SELECT row_id, app_message_id, source_peer, source_endpoint, channel_id,
                   media_type, payload, received_at FROM unread_inbound;
        DROP TABLE unread_inbound;
        ALTER TABLE unread_inbound_v3 RENAME TO unread_inbound;

        CREATE TABLE kept_inbound_v3 (
            row_id          INTEGER PRIMARY KEY AUTOINCREMENT,
            app_message_id  TEXT    NOT NULL,
            source_peer     TEXT    NOT NULL,
            source_endpoint TEXT,
            channel_id      TEXT,
            media_type      TEXT,
            payload         BLOB    NOT NULL,
            received_at     INTEGER NOT NULL,
            read_at         INTEGER NOT NULL,
            kept_at         INTEGER NOT NULL,
            source_endpoint_key TEXT GENERATED ALWAYS AS (IFNULL(source_endpoint, '')) VIRTUAL,
            UNIQUE(source_peer, source_endpoint_key, app_message_id)
        );
        INSERT INTO kept_inbound_v3
            (row_id, app_message_id, source_peer, source_endpoint, channel_id,
             media_type, payload, received_at, read_at, kept_at)
            SELECT row_id, app_message_id, source_peer, source_endpoint, channel_id,
                   media_type, payload, received_at, read_at, kept_at FROM kept_inbound;
        DROP TABLE kept_inbound;
        ALTER TABLE kept_inbound_v3 RENAME TO kept_inbound;
        ",
    )
    .map_err(migration_error)?;
    carry_sequence(tx, "unread_inbound", unread_seq)?;
    carry_sequence(tx, "kept_inbound", kept_seq)
}

/// v2 — inbound identity is scoped to the peer that asserted it.
///
/// `app_message_id` is `HumanChatV2`'s APPLICATION reply/retention
/// identity. It is chosen by the sender, so on the inbound side it is
/// remote-controlled data and not a dedup identity this store may trust
/// globally — that is transport's `DirectContentFingerprintV1`, at a
/// different layer.
///
/// A `UNIQUE` on it alone meant a peer reusing one of its own prior ids,
/// or two peers happening to pick the same one, collided in the store.
/// The keep upsert would then update the OLDER row's timestamps and
/// leave its body in place, so the newer message quietly never reached
/// durable kept state and the caller was told it had.
///
/// SQLite cannot drop a column constraint, so the tables are rebuilt.
/// They hold only what this build itself wrote, and the rebuild is
/// inside the migration transaction with the version bump.
fn migration_2(tx: &Transaction<'_>) -> Result<(), StoreError> {
    let unread_seq = sequence_of(tx, "unread_inbound")?;
    let kept_seq = sequence_of(tx, "kept_inbound")?;
    tx.execute_batch(
        "
        CREATE TABLE unread_inbound_v2 (
            row_id          INTEGER PRIMARY KEY AUTOINCREMENT,
            app_message_id  TEXT    NOT NULL,
            source_peer     TEXT    NOT NULL,
            source_endpoint TEXT,
            channel_id      TEXT,
            media_type      TEXT,
            payload         BLOB    NOT NULL,
            received_at     INTEGER NOT NULL,
            UNIQUE(source_peer, app_message_id)
        );
        INSERT OR IGNORE INTO unread_inbound_v2
            (row_id, app_message_id, source_peer, source_endpoint, channel_id,
             media_type, payload, received_at)
            SELECT row_id, app_message_id, source_peer, source_endpoint, channel_id,
                   media_type, payload, received_at FROM unread_inbound;
        DROP TABLE unread_inbound;
        ALTER TABLE unread_inbound_v2 RENAME TO unread_inbound;

        CREATE TABLE kept_inbound_v2 (
            row_id          INTEGER PRIMARY KEY AUTOINCREMENT,
            app_message_id  TEXT    NOT NULL,
            source_peer     TEXT    NOT NULL,
            source_endpoint TEXT,
            channel_id      TEXT,
            media_type      TEXT,
            payload         BLOB    NOT NULL,
            received_at     INTEGER NOT NULL,
            read_at         INTEGER NOT NULL,
            kept_at         INTEGER NOT NULL,
            UNIQUE(source_peer, app_message_id)
        );
        INSERT OR IGNORE INTO kept_inbound_v2
            (row_id, app_message_id, source_peer, source_endpoint, channel_id,
             media_type, payload, received_at, read_at, kept_at)
            SELECT row_id, app_message_id, source_peer, source_endpoint, channel_id,
                   media_type, payload, received_at, read_at, kept_at FROM kept_inbound;
        DROP TABLE kept_inbound;
        ALTER TABLE kept_inbound_v2 RENAME TO kept_inbound;
        ",
    )
    .map_err(migration_error)?;
    carry_sequence(tx, "unread_inbound", unread_seq)?;
    carry_sequence(tx, "kept_inbound", kept_seq)
}

/// v1 — the three retention tables plus content-free settings.
///
/// # Why every content table is AUTOINCREMENT
///
/// A bare `INTEGER PRIMARY KEY` reuses the id of the highest row once it
/// is deleted, and deletion is what this store does constantly. Combined
/// with an idempotent `transport_terminal` — a retry reaching terminal
/// twice must not error — a late duplicate event for a finished message
/// would delete whatever message inherited its id, silently losing
/// something the user had just composed. On the inbound side a reused id
/// would hand a caller someone else's body and delete the durable copy
/// of a message nobody had seen.
///
/// AUTOINCREMENT costs one internal `sqlite_sequence` row and makes the
/// hazard unreachable rather than defended against.
fn migration_1(tx: &Transaction<'_>) -> Result<(), StoreError> {
    tx.execute_batch(
        "
        CREATE TABLE pending_outbound (
            row_id                INTEGER PRIMARY KEY AUTOINCREMENT,
            app_message_id        TEXT    NOT NULL UNIQUE,
            destination_peer      TEXT    NOT NULL,
            destination_endpoint  TEXT,
            channel_id            TEXT,
            media_type            TEXT,
            payload               BLOB    NOT NULL,
            created_at            INTEGER NOT NULL,
            last_attempt_at       INTEGER,
            attempts              INTEGER NOT NULL DEFAULT 0
        );

        CREATE TABLE unread_inbound (
            row_id          INTEGER PRIMARY KEY AUTOINCREMENT,
            app_message_id  TEXT    NOT NULL UNIQUE,
            source_peer     TEXT    NOT NULL,
            source_endpoint TEXT,
            channel_id      TEXT,
            media_type      TEXT,
            payload         BLOB    NOT NULL,
            received_at     INTEGER NOT NULL
        );

        CREATE TABLE kept_inbound (
            row_id          INTEGER PRIMARY KEY AUTOINCREMENT,
            app_message_id  TEXT    NOT NULL UNIQUE,
            source_peer     TEXT    NOT NULL,
            source_endpoint TEXT,
            channel_id      TEXT,
            media_type      TEXT,
            payload         BLOB    NOT NULL,
            received_at     INTEGER NOT NULL,
            read_at         INTEGER NOT NULL,
            kept_at         INTEGER NOT NULL
        );

        CREATE TABLE settings (
            key   TEXT PRIMARY KEY,
            value TEXT NOT NULL
        );
        ",
    )?;
    Ok(())
}

/// One column, exactly as `PRAGMA table_info` reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Column {
    name: String,
    /// The DECLARED type. SQLite does not enforce it, which is why it
    /// is checked: a rebuilt table whose `payload` became `TEXT` would
    /// still work and would still be a different schema.
    decl_type: String,
    not_null: bool,
    /// Part of the primary key.
    primary_key: bool,
}

/// `(columns, parent table, parent columns, ON UPDATE, ON DELETE)`, the
/// columns of a composite key in its order and joined by `,`: one key over
/// two columns is not two keys over one each, which reference no unique
/// parent and fail every write
/// (`a_composite_route_key_split_into_two_is_refused`).
type ForeignKey = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
);

/// One table's complete expected shape.
struct TableShape {
    name: &'static str,
    /// Ordered, because `table_info` is ordered and a reordering is a
    /// different table. `(name, declared type, NOT NULL, primary key)`.
    columns: &'static [(&'static str, &'static str, bool, bool)],
    /// Every UNIQUE key, as its ordered column list. Includes the
    /// implicit index behind a `TEXT PRIMARY KEY`.
    unique_keys: &'static [&'static [&'static str]],
    /// Every generated column, described by what it must COMPUTE.
    ///
    /// Neither the name nor the declaration text is enough, and this
    /// guard has now been written both wrong ways. `PRAGMA table_info`
    /// hides generated columns and `PRAGMA index_xinfo` reports only the
    /// NAME of one used in a key, so a `source_endpoint_key` redefined as
    /// the constant `''` presents an identical column list and an
    /// identical unique key while collapsing every endpoint back into
    /// one. Comparing the declaration text instead fails too: SQLite
    /// PRESERVES COMMENTS in `sqlite_master.sql`, so that same constant
    /// column can carry `/* ...the expected declaration... */` and
    /// satisfy any substring test. String literals inside the expression
    /// would do the same.
    ///
    /// So the expression is EVALUATED rather than read. See
    /// [`generated_columns_compute_what_we_wrote`].
    generated: &'static [GeneratedColumn],
    /// Every index the store creates beyond its UNIQUE keys, as `(name,
    /// ordered columns)`. Any other non-unique index on the table -- an
    /// extra one, a partial one, one over an expression -- is refused: an
    /// index is a second copy of the columns it covers, so the set is
    /// part of what the store keeps.
    indexes: &'static [(&'static str, &'static [&'static str])],
    /// Whether the rowid primary key is AUTOINCREMENT.
    ///
    /// Not visible through any pragma, and load-bearing: a bare
    /// `INTEGER PRIMARY KEY` reuses the highest deleted row's id, which
    /// in a store that deletes constantly hands a caller someone else's
    /// body. See [`migration_1`].
    autoincrement: bool,
    /// Every foreign key, as `(column, parent table, parent column, ON
    /// UPDATE action, ON DELETE action)`. Not visible through
    /// `table_info`, and the v5 route table's cascade is what makes "a
    /// route goes with its contact" true: rebuilt without it, deleting a
    /// contact leaves its routes behind; rebuilt with an ON UPDATE that
    /// nulls or defaults the column, a contact's routes can be detached.
    foreign_keys: &'static [ForeignKey],
}

const fn col(
    name: &'static str,
    decl_type: &'static str,
    not_null: bool,
) -> (&'static str, &'static str, bool, bool) {
    (name, decl_type, not_null, false)
}

/// The rowid primary key.
///
/// `not_null` is false because SQLite does not mark a PRIMARY KEY
/// column NOT NULL unless it is declared so. Asserting the truth rather
/// than the tidy answer keeps this a description of the schema.
const fn pk(
    name: &'static str,
    decl_type: &'static str,
) -> (&'static str, &'static str, bool, bool) {
    (name, decl_type, false, true)
}

/// The complete schema this build understands, column by column.
///
/// # Why names were not enough
///
/// [`verify_shape`] used to read `SELECT type, name FROM sqlite_master`
/// and allowlist the names. That refuses a `chat_archive` TABLE and
/// accepts
///
/// ```sql
/// ALTER TABLE unread_inbound ADD COLUMN archive_payload BLOB;
/// ```
///
/// which is the same retention violation inside a permitted name: a
/// second durable content surface, in the table whose whole contract is
/// that its body disappears when the message is read. Under ADR-0044 an
/// unknown column is not forward compatibility, it is a place a body
/// can be kept, so it is refused.
/// One generated column, described by the expression it must agree with.
struct GeneratedColumn {
    /// The column's name.
    name: &'static str,
    /// The column it derives from, which is what the probe varies.
    derived_from: &'static str,
    /// The canonical expression this build wrote.
    ///
    /// Installed as a REFERENCE column beside the stored one and compared
    /// by SQLite, rather than compared as text. See
    /// [`generated_columns_compute_what_we_wrote`].
    expression: &'static str,
    /// The values the probe varies `derived_from` over: chosen against
    /// the grammar of THAT column, since a transformation that is the
    /// identity on one grammar's boundaries need not be on another's.
    probes: &'static [Option<&'static str>],
}

/// The endpoint dedup key, by the expression it must agree with.
const GENERATED_ENDPOINT_KEY: GeneratedColumn = GeneratedColumn {
    name: "source_endpoint_key",
    derived_from: "source_endpoint",
    expression: "IFNULL(source_endpoint, '')",
    probes: ENDPOINT_PROBES,
};

/// The channel half of the inbound key ([`migration_4`]), verified the
/// same way but against ITS grammar: a `ChannelId` is case-sensitive, up
/// to 128 bytes, may start with a digit and may carry `:` and `/`, none
/// of which an `EndpointId` can -- so a truncation at 64, a case fold or
/// a filter of `:` is the identity on every endpoint probe and a
/// collapse on channels. [`CHANNEL_PROBES`] reaches each. Pinned by
/// `a_channel_key_expression_that_collapses_channels_is_refused`.
const GENERATED_CHANNEL_KEY: GeneratedColumn = GeneratedColumn {
    name: "channel_key",
    derived_from: "channel_id",
    expression: "IFNULL(channel_id, '')",
    probes: CHANNEL_PROBES,
};

/// Values the channel probe varies `channel_id` over, against the
/// `ChannelId` grammar `^[A-Za-z0-9][A-Za-z0-9._:/-]{0,127}$`: NULL; the
/// shortest id; a case pair (two channels, by the grammar); ids with
/// `:` and `/` beside the same ids without them; a leading digit; the
/// longest id and its 127-character prefix, so a truncation anywhere
/// below the maximum collapses a pair.
const CHANNEL_PROBES: &[Option<&str>] = &[
    None,
    Some("a"),
    Some("Announcements"),
    Some("announcements"),
    Some("team:eu"),
    Some("teameu"),
    Some("a/b"),
    Some("ab"),
    Some("0lead"),
    Some("a.b-c_d"),
    Some(LONGEST_CHANNEL),
    Some(LONGEST_CHANNEL_PREFIX),
];

/// One hundred and twenty-eight characters, the longest legal `ChannelId`.
const LONGEST_CHANNEL: &str = "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc\
cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccx";
/// Its first hundred and twenty-seven: the pair a truncation collapses.
const LONGEST_CHANNEL_PREFIX: &str = "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc\
ccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc";

const _: () = assert!(LONGEST_CHANNEL.len() == 128 && LONGEST_CHANNEL_PREFIX.len() == 127);

/// Values the probe varies `derived_from` over.
///
/// Chosen against the `EndpointId` grammar, a derived name
/// `^12D3KooW[1-9A-HJ-NP-Za-km-z]{44}$` of exactly fifty-two characters
/// (ADR-0067; transport-api's `a_derived_id_has_the_peer_id_shape_and_round_trips_its_key`
/// and `parse_derived_keeps_the_shape_errors` pin the length), rather than picked for variety, because the expression only
/// has to be right for values that can actually occur:
///
/// - `NULL`, the case the whole NULL collapse exists for;
/// - a derived id at its one legal length, fifty-two characters, the
///   maximum: a truncation defeats a short sample and cannot defeat a
///   maximum-length one, and `substr(x, 1, 52)` IS the identity on every
///   legal id, so it is not a defect to catch;
/// - two derived ids differing only in their LAST character, so a
///   comparison that stops early collapses them;
/// - a prefix of the first, for the same reason from the other side.
///
/// The remaining probes are shapes the grammar before ADR-0067 allowed
/// (`^[a-z][a-z0-9._-]{0,63}$`, up to sixty-four characters). A store
/// migrated by v14 holds none in `source_endpoint`: a direct row takes the
/// id its pair maps to or stays NULL, and a channel row takes the mapped id
/// or NULL (see [`rebound`]). They are kept because the expression acts on
/// text rather than on the grammar, so a truncation below sixty-four
/// characters or a filter dropping `.`, `-`, `_` or a digit still shows up
/// against them.
const ENDPOINT_PROBES: &[Option<&str>] = &[
    None,
    Some("12D3KooWDpJ7As7BWAwRMfu1VU2WCqNjvq387JEYKDBj4kx6nXTN"),
    Some("12D3KooWDpJ7As7BWAwRMfu1VU2WCqNjvq387JEYKDBj4kx6nXTM"),
    Some("12D3KooWDpJ7As7BWAwRMfu1VU2WCqNjvq387JEYKDBj4kx6nXT"),
    Some("a"),
    Some("human"),
    Some("automation"),
    Some("ab"),
    Some("abc"),
    Some("a.b"),
    Some("a-b"),
    Some("a_b"),
    Some("a0b"),
    Some("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"),
    Some("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaab"),
];

const fn probe(i: usize) -> &'static [u8] {
    match ENDPOINT_PROBES[i] {
        Some(id) => id.as_bytes(),
        None => &[], // fails the length assertion below
    }
}

// The derived probes are what their doc says: "the maximum" is otherwise a
// claim about nothing. Probes 1 and 2 are the legal length and differ only in
// the last character; probe 3 is probe 1's first fifty-one. Mutation (as
// run): probe 2's last character made equal to probe 1's fails the build on
// "assertion failed: a[51] != b[51]".
const _: () = {
    let (a, b, c) = (probe(1), probe(2), probe(3));
    assert!(a.len() == 52 && b.len() == 52 && c.len() == 51);
    let mut i = 0;
    while i < 51 {
        assert!(a[i] == b[i] && a[i] == c[i]);
        i += 1;
    }
    assert!(a[51] != b[51]);
};

/// The reference column's name, chosen not to collide with a real one.
const REFERENCE_COLUMN: &str = "__interweave_expected";

/// Names of the columns `PRAGMA table_info` does NOT report, with kind.
///
/// `table_xinfo` adds a `hidden` column: 0 ordinary, 2 VIRTUAL
/// generated, 3 STORED. Anything non-zero is invisible to the column
/// check, which is why it is enumerated here rather than trusted.
fn actual_hidden_columns(conn: &Connection, table: &str) -> Result<Vec<(String, i64)>, StoreError> {
    let mut stmt = conn.prepare(&format!("PRAGMA table_xinfo({table})"))?;
    let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(1)?, r.get::<_, i64>(6)?)))?;
    let mut hidden: Vec<(String, i64)> = rows
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .filter(|(_, kind)| *kind != 0)
        .collect();
    hidden.sort();
    Ok(hidden)
}

/// `table_xinfo`'s `hidden` value for a VIRTUAL generated column.
///
/// STORED is 3, and it is a DIFFERENT SCHEMA rather than a tuning
/// choice: it materialises a value per row, which is content this store
/// did not budget for, and the expression comparison cannot tell the two
/// apart because they compute the same thing.
const HIDDEN_VIRTUAL: i64 = 2;

/// A placeholder value of the right declared type.
fn filler(decl_type: &str) -> &'static str {
    match decl_type {
        "INTEGER" => "0",
        "BLOB" => "x'00'",
        _ => "'x'",
    }
}

/// Prove each generated column agrees with the expression this build wrote.
///
/// # Why the expression is run instead of read
///
/// Every cheaper check has a bypass, and both were tried here first. The
/// NAME is reported identically by a column generated from a constant.
/// The DECLARATION TEXT is defeated by a comment, because SQLite
/// preserves comments in `sqlite_master.sql`: a column computing `''`
/// can carry the expected declaration verbatim inside `/* ... */` and
/// satisfy any substring test. A string literal inside the expression
/// does the same, which makes text comparison the wrong TOOL rather than
/// a wrong pattern.
///
/// # Why SQLite does the comparing
///
/// The canonical expression is installed as a second generated column
/// beside the stored one and the two are compared BY THE DATABASE across
/// [`ENDPOINT_PROBES`]. Two hand-written samples were not enough, and the
/// gap was specific: with only a 14-character id and `NULL`,
/// `IFNULL(substr(source_endpoint, 1, 14), '')` reproduced both and then
/// truncated every longer id into a collision.
///
/// This is a SAMPLE, and it is worth being plain about that: it proves
/// agreement on the probes, not equivalence over all inputs, which needs
/// a SQL parser and an equivalence decision this store has no business
/// carrying. What it does close is every transformation that acts on a
/// legal id — truncation, collapsing, filtering a character class, a
/// constant. An expression agreeing on the grammar's boundaries and
/// diverging elsewhere is a deliberate construction in a database
/// someone already rewrote at will, and this function is not the right
/// last line of defence against that.
///
/// # Why a scratch database
///
/// The table's own DDL is replayed into a private in-memory connection
/// and probed there, so this WRITES NOTHING to the caller's store. A
/// probe against the real file would have to insert, and a full or
/// read-only medium would then fail to open at all — a store that cannot
/// be opened cannot report itself Degraded or release the human
/// endpoint, which is the one thing ADR-0044 requires it to do.
fn generated_columns_compute_what_we_wrote(
    conn: &Connection,
    shape: &TableShape,
) -> Result<(), StoreError> {
    if shape.generated.is_empty() {
        return Ok(());
    }
    let sql: String = conn
        .query_row(
            "SELECT sql FROM sqlite_master WHERE type = 'table' AND name = ?1",
            [shape.name],
            |r| r.get(0),
        )
        .map_err(migration_error)?;

    for generated in shape.generated {
        let scratch = crate::engine::open_in_memory()?;
        scratch.execute_batch(&sql).map_err(|e| {
            StoreError::Migration(format!("table `{}` will not rebuild: {e}", shape.name))
        })?;
        scratch
            .execute_batch(&format!(
                "ALTER TABLE {} ADD COLUMN {REFERENCE_COLUMN} TEXT \
                 GENERATED ALWAYS AS ({}) VIRTUAL",
                shape.name, generated.expression
            ))
            .map_err(migration_error)?;

        for (index, probe) in generated.probes.iter().enumerate() {
            let mut names = Vec::new();
            let mut values = Vec::new();
            for (name, decl_type, _, primary_key) in shape.columns {
                if *primary_key {
                    continue;
                }
                names.push(*name);
                if *name == generated.derived_from {
                    values.push(probe.map_or_else(
                        || "NULL".to_owned(),
                        |v| format!("'{}'", v.replace('\'', "''")),
                    ));
                } else if *name == "app_message_id" {
                    // Distinct per row, so a COLLAPSED key surfaces as a
                    // disagreement below rather than as a constraint
                    // error blaming the wrong thing.
                    values.push(format!("'probe-{index}'"));
                } else {
                    values.push(filler(decl_type).to_owned());
                }
            }
            scratch
                .execute(
                    &format!(
                        "INSERT INTO {} ({}) VALUES ({})",
                        shape.name,
                        names.join(", "),
                        values.join(", ")
                    ),
                    [],
                )
                .map_err(migration_error)?;
        }

        // `IS NOT` rather than `<>`, so a NULL on either side counts as a
        // disagreement instead of an unknown that silently passes.
        let disagreements: i64 = scratch
            .query_row(
                &format!(
                    "SELECT COUNT(*) FROM {} WHERE {} IS NOT {REFERENCE_COLUMN}",
                    shape.name, generated.name
                ),
                [],
                |r| r.get(0),
            )
            .map_err(migration_error)?;

        if disagreements != 0 {
            return Err(StoreError::Migration(format!(
                "table `{}` column `{}` disagrees with `{}` on {disagreements} of {} probed \
                 values; a generated column with the right name and a different \
                 expression is a different schema",
                shape.name,
                generated.name,
                generated.expression,
                generated.probes.len()
            )));
        }
    }
    Ok(())
}

const EXPECTED_SCHEMA: &[TableShape] = &[
    TableShape {
        name: "pending_outbound",
        columns: &[
            pk("row_id", "INTEGER"),
            col("local_endpoint_id", "TEXT", true),
            col("app_message_id", "TEXT", true),
            col("transport_message_id", "BLOB", true),
            col("destination_peer", "TEXT", true),
            col("destination_endpoint", "TEXT", false),
            col("channel_id", "TEXT", false),
            col("media_type", "TEXT", false),
            col("payload", "BLOB", true),
            col("created_at", "INTEGER", true),
            col("last_attempt_at", "INTEGER", false),
            col("attempts", "INTEGER", true),
        ],
        // UNSCOPED, both (schema v14): this node's own mint, and a
        // transport id scoped by identity could be written twice.
        unique_keys: &[&["app_message_id"], &["transport_message_id"]],
        generated: &[],
        autoincrement: true,
        indexes: &[(
            "pending_outbound_by_identity",
            &["local_endpoint_id", "created_at", "row_id"],
        )],
        foreign_keys: &[],
    },
    TableShape {
        name: "unread_inbound",
        columns: &[
            pk("row_id", "INTEGER"),
            col("local_endpoint_id", "TEXT", true),
            col("app_message_id", "TEXT", true),
            col("source_peer", "TEXT", true),
            col("source_endpoint", "TEXT", false),
            col("channel_id", "TEXT", false),
            col("media_type", "TEXT", false),
            col("payload", "BLOB", true),
            col("received_at", "INTEGER", true),
            col("kind", "TEXT", true),
        ],
        // SCOPED TO THE IDENTITY, THE PEER, THE ENDPOINT *AND THE
        // CHANNEL*. A bare UNIQUE on the id alone let one peer collide
        // with another's message (`migration_2`); scoping only to the peer
        // let one peer's two endpoints collide with each other
        // (`migration_3`); scoping without the channel let one publisher's
        // envelope on two channels collide (`migration_4`); scoping
        // without the identity made one message that reached two of this
        // node's identities one row (`migration_14`).
        unique_keys: &[&[
            "local_endpoint_id",
            "source_peer",
            "source_endpoint_key",
            "channel_key",
            "app_message_id",
        ]],
        generated: &[GENERATED_ENDPOINT_KEY, GENERATED_CHANNEL_KEY],
        autoincrement: true,
        indexes: &[
            ("unread_inbound_by_received", &["received_at", "row_id"]),
            (
                "unread_inbound_by_conversation",
                &[
                    "local_endpoint_id",
                    "source_peer",
                    "source_endpoint_key",
                    "received_at",
                    "row_id",
                ],
            ),
            (
                "unread_inbound_by_kind",
                &[
                    "local_endpoint_id",
                    "kind",
                    "source_peer",
                    "source_endpoint",
                    "channel_id",
                    "app_message_id",
                ],
            ),
            (
                "unread_inbound_by_channel",
                &["local_endpoint_id", "channel_key", "received_at", "row_id"],
            ),
            (
                "unread_inbound_by_message",
                &[
                    "local_endpoint_id",
                    "app_message_id",
                    "channel_id",
                    "source_peer",
                    "source_endpoint",
                    "kind",
                ],
            ),
        ],
        foreign_keys: &[],
    },
    TableShape {
        name: "kept_inbound",
        columns: &[
            pk("row_id", "INTEGER"),
            col("local_endpoint_id", "TEXT", true),
            col("app_message_id", "TEXT", true),
            col("source_peer", "TEXT", true),
            col("source_endpoint", "TEXT", false),
            col("channel_id", "TEXT", false),
            col("media_type", "TEXT", false),
            col("payload", "BLOB", true),
            col("received_at", "INTEGER", true),
            col("read_at", "INTEGER", true),
            col("kept_at", "INTEGER", true),
            col("kind", "TEXT", true),
        ],
        unique_keys: &[&[
            "local_endpoint_id",
            "source_peer",
            "source_endpoint_key",
            "channel_key",
            "app_message_id",
        ]],
        generated: &[GENERATED_ENDPOINT_KEY, GENERATED_CHANNEL_KEY],
        autoincrement: true,
        indexes: &[
            ("kept_inbound_by_received", &["received_at", "row_id"]),
            (
                "kept_inbound_by_conversation",
                &[
                    "local_endpoint_id",
                    "source_peer",
                    "source_endpoint_key",
                    "received_at",
                    "row_id",
                ],
            ),
            (
                "kept_inbound_by_kind",
                &[
                    "local_endpoint_id",
                    "kind",
                    "source_peer",
                    "source_endpoint",
                    "channel_id",
                ],
            ),
            (
                "kept_inbound_by_channel",
                &["local_endpoint_id", "channel_key", "received_at", "row_id"],
            ),
            (
                "kept_inbound_by_message",
                &[
                    "local_endpoint_id",
                    "app_message_id",
                    "channel_id",
                    "source_peer",
                    "source_endpoint",
                    "kind",
                ],
            ),
        ],
        foreign_keys: &[],
    },
    TableShape {
        name: "settings",
        columns: &[pk("key", "TEXT"), col("value", "TEXT", true)],
        unique_keys: &[&["key"]],
        generated: &[],
        autoincrement: false,
        indexes: &[],
        foreign_keys: &[],
    },
    // v5's three content-free tables (`migration_5`): shaped column by
    // column like the rest, so an added column -- a `last_message` on the
    // index -- fails the open as an added table would.
    TableShape {
        name: "contacts",
        columns: &[
            // NOT NULL declared: SQLite lets a non-INTEGER primary key
            // hold any number of NULLs otherwise.
            ("contact_id", "TEXT", true, true),
            col("local_endpoint_id", "TEXT", true),
            col("display_name", "TEXT", true),
            col("notes", "TEXT", false),
            col("created_at", "INTEGER", true),
            col("updated_at", "INTEGER", true),
            col("name_source", "TEXT", false),
            col("name_at", "INTEGER", false),
            col("photo_source", "TEXT", false),
            col("photo_at", "INTEGER", false),
            col("photo", "BLOB", false),
            col("name_key", "TEXT", true),
            col("shape_key", "TEXT", true),
            col("compat_shape_key", "TEXT", true),
        ],
        // The second is the parent key the routes' composite foreign key
        // needs (STATE.md `contact_routes`): a route cannot sit under
        // another identity's contact.
        unique_keys: &[&["contact_id"], &["contact_id", "local_endpoint_id"]],
        generated: &[],
        autoincrement: false,
        indexes: &[
            ("contacts_by_name_key", &["local_endpoint_id", "name_key"]),
            ("contacts_by_shape_key", &["local_endpoint_id", "shape_key"]),
            (
                "contacts_by_compat_shape_key",
                &["local_endpoint_id", "compat_shape_key"],
            ),
        ],
        foreign_keys: &[],
    },
    TableShape {
        name: "contact_routes",
        columns: &[
            col("contact_id", "TEXT", true),
            col("local_endpoint_id", "TEXT", true),
            col("peer_id", "TEXT", true),
            col("endpoint_id", "TEXT", true),
            col("device_label", "TEXT", false),
            col("verification_note", "TEXT", false),
            col("last_seen", "INTEGER", false),
            col("identity_key", "BLOB", false),
        ],
        // One contact per route of an identity, and one route per PeerId
        // under a contact (STATE.md `contact_routes`, schema v14).
        unique_keys: &[
            &["local_endpoint_id", "peer_id", "endpoint_id"],
            &["contact_id", "peer_id"],
        ],
        generated: &[],
        autoincrement: false,
        indexes: &[
            ("contact_routes_by_route", &["peer_id", "endpoint_id"]),
            ("contact_routes_by_key", &["identity_key"]),
        ],
        foreign_keys: &[(
            "contact_id,local_endpoint_id",
            "contacts",
            "contact_id,local_endpoint_id",
            "NO ACTION",
            "CASCADE",
        )],
    },
    TableShape {
        name: "conversation_index",
        columns: &[
            ("conversation_id", "TEXT", true, true),
            ("local_endpoint_id", "TEXT", true, true),
            col("peer_id", "TEXT", true),
            col("endpoint_id", "TEXT", false),
            col("channel_id", "TEXT", false),
            col("title", "TEXT", false),
            col("last_activity", "INTEGER", false),
            col("card_shared_at", "INTEGER", false),
        ],
        // Keyed by the identity with the conversation (schema v14): two
        // identities each hold their own conversation with one route.
        unique_keys: &[&["local_endpoint_id", "conversation_id"]],
        generated: &[],
        autoincrement: false,
        // The per-peer bound, counted per identity (STATE.md v14).
        indexes: &[(
            "conversation_index_by_peer",
            &["local_endpoint_id", "peer_id", "endpoint_id"],
        )],
        foreign_keys: &[],
    },
    TableShape {
        name: "own_cards",
        columns: &[
            ("endpoint_id", "TEXT", true, true),
            col("name", "TEXT", true),
            col("surname", "TEXT", false),
            col("photo", "BLOB", false),
            col("created_at", "INTEGER", true),
            col("updated_at", "INTEGER", true),
            col("person_saved", "INTEGER", true),
        ],
        unique_keys: &[&["endpoint_id"]],
        generated: &[],
        autoincrement: false,
        indexes: &[],
        foreign_keys: &[],
    },
    TableShape {
        // CONTENT-FREE BY SHAPE: the id and no other column
        // (`the_pending_add_table_holds_the_id_and_nothing_else`).
        name: "pending_adds",
        columns: &[("endpoint_id", "TEXT", true, true)],
        unique_keys: &[&["endpoint_id"]],
        generated: &[],
        autoincrement: false,
        indexes: &[],
        foreign_keys: &[],
    },
    TableShape {
        // CONTENT-FREE BY SHAPE: the two ids and the two markers, no
        // other column -- no alias, no client kinds
        // (`the_replacement_tables_hold_their_columns_and_nothing_else`).
        name: "replaces",
        columns: &[
            ("old_endpoint_id", "TEXT", true, true),
            col("new_endpoint_id", "TEXT", true),
            col("carried", "INTEGER", true),
            col("turned_off", "INTEGER", true),
        ],
        unique_keys: &[&["old_endpoint_id"], &["new_endpoint_id"]],
        generated: &[],
        autoincrement: false,
        indexes: &[],
        foreign_keys: &[],
    },
    TableShape {
        // CONTENT-FREE BY SHAPE: a route and its place, no title and no
        // message (`the_replacement_tables_hold_their_columns_and_nothing_else`).
        name: "share_again",
        columns: &[
            ("local_endpoint_id", "TEXT", true, true),
            ("position", "INTEGER", true, true),
            col("peer_id", "TEXT", true),
            col("endpoint_id", "TEXT", true),
        ],
        unique_keys: &[
            &["local_endpoint_id", "position"],
            &["local_endpoint_id", "peer_id", "endpoint_id"],
        ],
        generated: &[],
        autoincrement: false,
        indexes: &[],
        foreign_keys: &[],
    },
    TableShape {
        // CONTENT-FREE BY SHAPE: the identity, the channel and the join's
        // time, nothing of a post
        // (`a_join_table_of_another_shape_is_refused_at_open`).
        name: "channel_joins",
        columns: &[
            ("local_endpoint_id", "TEXT", true, true),
            ("channel_id", "TEXT", true, true),
            col("joined_at", "INTEGER", true),
        ],
        unique_keys: &[&["local_endpoint_id", "channel_id"]],
        generated: &[],
        autoincrement: false,
        indexes: &[],
        foreign_keys: &[],
    },
    TableShape {
        name: "read_pairs",
        // CONTENT-FREE BY SHAPE: these columns and no others. A body, a
        // media type or a receipt time here would make the table able to
        // say what a deleted message was (RETENTION.md §5).
        columns: &[
            pk("pair_id", "INTEGER"),
            col("local_endpoint_id", "TEXT", true),
            col("app_message_id", "TEXT", true),
            col("source_peer", "TEXT", true),
            col("source_endpoint", "TEXT", false),
            col("channel_id", "TEXT", false),
            col("at", "INTEGER", true),
        ],
        unique_keys: &[&[
            "local_endpoint_id",
            "source_peer",
            "source_endpoint_key",
            "channel_key",
            "app_message_id",
        ]],
        generated: &[GENERATED_ENDPOINT_KEY, GENERATED_CHANNEL_KEY],
        autoincrement: true,
        indexes: &[],
        foreign_keys: &[],
    },
];

/// Read one table's columns as `PRAGMA table_info` reports them.
fn actual_columns(conn: &Connection, table: &str) -> Result<Vec<Column>, StoreError> {
    // `PRAGMA table_info(?)` does not accept a bound parameter, and the
    // name here is a compile-time constant from EXPECTED_SCHEMA rather
    // than anything a caller supplied.
    let mut stmt = conn.prepare(&format!("PRAGMA table_info({table})"))?;
    let rows = stmt.query_map([], |r| {
        Ok(Column {
            name: r.get::<_, String>(1)?,
            decl_type: r.get::<_, String>(2)?.to_ascii_uppercase(),
            not_null: r.get::<_, i64>(3)? != 0,
            primary_key: r.get::<_, i64>(5)? != 0,
        })
    })?;
    rows.collect::<Result<_, _>>().map_err(StoreError::from)
}

/// Read one table's UNIQUE keys as ordered column lists, each column as
/// [`index_key_columns`] reads it, with `<partial>` appended to a key
/// whose index carries a WHERE clause.
fn actual_unique_keys(conn: &Connection, table: &str) -> Result<Vec<Vec<String>>, StoreError> {
    let mut keys: Vec<Vec<String>> = index_list(conn, table)?
        .into_iter()
        .filter(|ix| ix.unique)
        .map(|ix| index_columns(conn, &ix))
        .collect::<Result<_, _>>()?;
    keys.sort();
    Ok(keys)
}

/// Read one table's non-unique indexes as `(name, ordered columns)`, each
/// column as [`index_key_columns`] reads it, with `<partial>` appended to
/// a partial index.
fn actual_plain_indexes(
    conn: &Connection,
    table: &str,
) -> Result<Vec<(String, Vec<String>)>, StoreError> {
    let mut out: Vec<(String, Vec<String>)> = index_list(conn, table)?
        .into_iter()
        .filter(|ix| !ix.unique)
        .map(|ix| Ok((ix.name.clone(), index_columns(conn, &ix)?)))
        .collect::<Result<_, StoreError>>()?;
    out.sort();
    Ok(out)
}

struct IndexEntry {
    name: String,
    unique: bool,
    partial: bool,
}

fn index_list(conn: &Connection, table: &str) -> Result<Vec<IndexEntry>, StoreError> {
    let mut list = conn.prepare(&format!("PRAGMA index_list({table})"))?;
    let rows = list
        .query_map([], |r| {
            Ok(IndexEntry {
                name: r.get(1)?,
                unique: r.get::<_, i64>(2)? != 0,
                partial: r.get::<_, i64>(4)? != 0,
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(rows)
}

fn index_columns(conn: &Connection, ix: &IndexEntry) -> Result<Vec<String>, StoreError> {
    let mut cols = index_key_columns(conn, &ix.name)?;
    if ix.partial {
        cols.push("<partial>".to_owned());
    }
    Ok(cols)
}

/// One index's key columns, in order, read from `index_xinfo` and not
/// `index_info`: the latter names a column and nothing else, so
/// `received_at DESC`, `received_at COLLATE NOCASE` or an expression read
/// as the key this build wrote (an expression's NULL name was once
/// dropped outright) while the walk sorts again or a UNIQUE key compares
/// differently. A column this build did not write carries its difference:
/// an expression reads as `<expression>`, a descending key has ` DESC`
/// appended, and a collation other than `BINARY` -- matched without case,
/// as SQLite matches collation names -- ` COLLATE <name>`; so none can
/// match a declared column by its name alone.
fn index_key_columns(conn: &Connection, index: &str) -> Result<Vec<String>, StoreError> {
    let mut info = conn.prepare(&format!("PRAGMA index_xinfo(\"{index}\")"))?;
    // (seqno, name, desc, coll) of each key column; the rowid entry
    // `index_xinfo` adds is not a key and is left out.
    let mut cols: Vec<(i64, Option<String>, i64, Option<String>)> = info
        .query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, Option<String>>(2)?,
                r.get::<_, i64>(3)?,
                r.get::<_, Option<String>>(4)?,
                r.get::<_, i64>(5)?,
            ))
        })?
        .filter_map(|row| match row {
            Ok((seq, name, desc, coll, 1)) => Some(Ok((seq, name, desc, coll))),
            Ok(_) => None,
            Err(e) => Some(Err(e)),
        })
        .collect::<Result<_, _>>()?;
    cols.sort_by_key(|(seq, ..)| *seq);
    Ok(cols
        .into_iter()
        .map(|(_, c, desc, coll)| {
            let mut col = c.unwrap_or_else(|| "<expression>".to_owned());
            if desc != 0 {
                col.push_str(" DESC");
            }
            if let Some(coll) = coll.filter(|c| !c.eq_ignore_ascii_case("BINARY")) {
                col.push_str(" COLLATE ");
                col.push_str(&coll);
            }
            col
        })
        .collect())
}

/// Read one table's foreign keys as `[column, parent table, parent
/// column, ON UPDATE action, ON DELETE action]`.
fn actual_foreign_keys(conn: &Connection, table: &str) -> Result<Vec<[String; 5]>, StoreError> {
    let mut stmt = conn.prepare(&format!("PRAGMA foreign_key_list({table})"))?;
    // (id, seq, [from, table, to, on update, on delete]): one row per
    // column, a composite key's columns sharing its id.
    let mut rows: Vec<(i64, i64, [String; 5])> = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                [
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, Option<String>>(4)?.unwrap_or_default(),
                    r.get::<_, String>(5)?,
                    r.get::<_, String>(6)?,
                ],
            ))
        })?
        .collect::<Result<_, _>>()?;
    rows.sort_by_key(|(id, seq, _)| (*id, *seq));
    let mut keys: Vec<(i64, [String; 5])> = Vec::new();
    for (id, _, row) in rows {
        match keys.last_mut() {
            Some((last, key)) if *last == id => {
                key[0].push(',');
                key[0].push_str(&row[0]);
                key[2].push(',');
                key[2].push_str(&row[2]);
            }
            _ => keys.push((id, row)),
        }
    }
    let mut keys: Vec<[String; 5]> = keys.into_iter().map(|(_, key)| key).collect();
    keys.sort();
    Ok(keys)
}

/// Prove the opened database is the store this build understands.
///
/// Two questions, and the second is the one that matters: every required
/// table is present, and NO forbidden table is. A general history table
/// is not a compatibility problem — it is a retention violation, and it
/// is caught here because a store that contains one must not be opened
/// and used as though ADR-0044 held.
///
/// # Errors
/// Returns [`StoreError::Migration`] naming the missing or forbidden
/// table.
pub fn verify_shape(conn: &Connection) -> Result<(), StoreError> {
    let mut stmt = conn.prepare("SELECT type, name FROM sqlite_master")?;
    let objects: Vec<(String, String)> = stmt
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
        .collect::<Result<_, _>>()?;

    let tables: Vec<&String> = objects
        .iter()
        .filter(|(kind, _)| kind == "table")
        .map(|(_, name)| name)
        .collect();

    for required in REQUIRED_TABLES {
        if !tables.iter().any(|n| *n == required) {
            return Err(StoreError::Migration(format!(
                "table `{required}` is missing"
            )));
        }
    }

    // EVERY COLUMN, not merely every table name. Refusing a
    // `chat_archive` table while accepting
    // `ALTER TABLE unread_inbound ADD COLUMN archive_payload BLOB`
    // catches the clumsy version of the retention violation and misses
    // the one that fits inside a permitted name.
    for shape in EXPECTED_SCHEMA {
        let actual = actual_columns(conn, shape.name)?;
        let matches = actual.len() == shape.columns.len()
            && actual.iter().zip(shape.columns).all(|(a, e)| {
                a.name == e.0 && a.decl_type == e.1 && a.not_null == e.2 && a.primary_key == e.3
            });
        if !matches {
            return Err(StoreError::Migration(format!(
                "table `{}` does not have the shape this build wrote: expected {:?}, found {:?}",
                shape.name, shape.columns, actual
            )));
        }

        let mut expected_keys: Vec<Vec<String>> = shape
            .unique_keys
            .iter()
            .map(|k| k.iter().map(|c| (*c).to_owned()).collect())
            .collect();
        expected_keys.sort();
        let actual_keys = actual_unique_keys(conn, shape.name)?;
        if actual_keys != expected_keys {
            return Err(StoreError::Migration(format!(
                "table `{}` has unique keys {actual_keys:?}; this build wrote {expected_keys:?}",
                shape.name
            )));
        }

        let mut expected_fks: Vec<[String; 5]> = shape
            .foreign_keys
            .iter()
            .map(|(from, table, to, on_update, on_delete)| {
                [from, table, to, on_update, on_delete].map(|s| (*s).to_owned())
            })
            .collect();
        expected_fks.sort();
        let actual_fks = actual_foreign_keys(conn, shape.name)?;
        if actual_fks != expected_fks {
            return Err(StoreError::Migration(format!(
                "table `{}` has foreign keys {actual_fks:?}; this build wrote {expected_fks:?}",
                shape.name
            )));
        }

        // THE GENERATED COLUMNS, BY EXPRESSION AND NOT BY NAME.
        //
        // `table_info` above cannot see them at all, and the unique-key
        // check sees only the name — so a `source_endpoint_key` rebuilt
        // as a constant satisfies both while quietly restoring the
        // collision `migration_3` removed. Both halves are checked: the
        // hidden-column set, so an extra or missing one is caught, and
        // what each column computes, evaluated by
        // `generated_columns_compute_what_we_wrote`, so a changed
        // expression is; its declaration text is not read, since a
        // comment can carry the expected one.
        let hidden = actual_hidden_columns(conn, shape.name)?;
        let mut expected_hidden: Vec<(String, i64)> = shape
            .generated
            .iter()
            .map(|g| (g.name.to_owned(), HIDDEN_VIRTUAL))
            .collect();
        expected_hidden.sort();
        if hidden != expected_hidden {
            return Err(StoreError::Migration(format!(
                "table `{}` has generated columns {hidden:?}; this build wrote {expected_hidden:?}",
                shape.name
            )));
        }

        // AUTOINCREMENT is invisible to every pragma and is what stops
        // a deleted row's id being handed to the next insert.
        let sql: Option<String> = conn
            .query_row(
                "SELECT sql FROM sqlite_master WHERE type = 'table' AND name = ?1",
                [shape.name],
                |r| r.get(0),
            )
            .ok()
            .flatten();
        let has = sql
            .as_deref()
            .is_some_and(|q| q.to_ascii_uppercase().contains("AUTOINCREMENT"));
        if has != shape.autoincrement {
            return Err(StoreError::Migration(format!(
                "table `{}` autoincrement is {has}; this build wrote {}",
                shape.name, shape.autoincrement
            )));
        }

        // And what the generated columns COMPUTE, which is the only
        // question a rebuilt schema cannot lie about.
        generated_columns_compute_what_we_wrote(conn, shape)?;

        // Last of the table's checks, so a rebuilt table is refused by
        // the check that names what the rebuild changed, not by the
        // index the rebuild dropped with it.
        let mut expected_indexes: Vec<(String, Vec<String>)> = shape
            .indexes
            .iter()
            .map(|(name, cols)| {
                (
                    (*name).to_owned(),
                    cols.iter().map(|c| (*c).to_owned()).collect(),
                )
            })
            .collect();
        expected_indexes.sort();
        let actual_indexes = actual_plain_indexes(conn, shape.name)?;
        if actual_indexes != expected_indexes {
            return Err(StoreError::Migration(format!(
                "table `{}` has indexes {actual_indexes:?}; this build wrote {expected_indexes:?}",
                shape.name
            )));
        }
    }

    // AN ALLOWLIST, not a list of names someone thought of.
    //
    // The named-enemies list still runs, because a `messages` table
    // deserves the message that says why it is forbidden. But it can only
    // ever catch what it names, and the module doc claims
    // REQUIRED_TABLES is every table the store may hold — a table called
    // `chat_archive` passed while being exactly the archive ADR-0044
    // forbids. Anything not on the list is refused now, so an addition
    // has to be a decision made here rather than one nobody noticed.
    //
    // Views and triggers are refused for the same reason and are worse:
    // a view is a content surface with no storage of its own, and a
    // trigger can copy a row somewhere on its way out.
    for (kind, name) in &objects {
        let lowered = name.to_ascii_lowercase();
        if FORBIDDEN_TABLES.contains(&lowered.as_str()) {
            return Err(StoreError::Migration(format!(
                "table `{name}` is a general message archive; ADR-0044 allows only \
                 pending_outbound, unread_inbound, and kept_inbound to hold content"
            )));
        }
        // SQLite's own bookkeeping, which the store does not create and
        // cannot remove: `sqlite_sequence` exists because the content
        // tables are AUTOINCREMENT, and autoindexes back the UNIQUE
        // constraints those tables declare.
        if lowered.starts_with("sqlite_") {
            continue;
        }
        match kind.as_str() {
            "table" if REQUIRED_TABLES.contains(&name.as_str()) => {}
            // Every index this build writes is declared on its table's
            // shape and checked there, columns and all; any other is
            // refused here, whatever table it names.
            "index"
                if EXPECTED_SCHEMA
                    .iter()
                    .any(|shape| shape.indexes.iter().any(|(n, _)| *n == name.as_str())) => {}
            _ => {
                let metadata = REQUIRED_TABLES
                    .iter()
                    .filter(|t| !RETENTION_TABLES.contains(t))
                    .copied()
                    .collect::<Vec<_>>()
                    .join(", ");
                return Err(StoreError::Migration(format!(
                    "{kind} `{name}` is not part of this store's schema; ADR-0044 allows the \
                     three retention tables ({}) and content-free metadata ({metadata}), and \
                     anything else must be an explicit decision",
                    RETENTION_TABLES.join(", ")
                )));
            }
        }
    }
    Ok(())
}
