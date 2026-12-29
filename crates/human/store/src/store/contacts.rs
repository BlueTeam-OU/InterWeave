// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! Contacts built from accepted cards, and each identity's own card
//! (plan §29 step 2; ADR-0059 decisions 2-4, ADR-0061 decision 4,
//! ADR-0063 decision 4; STATE.md's `contacts`, `contact_routes`, `own_cards`).
//!
//! Content-free metadata, outside ADR-0044's three states: what a person
//! accepted about someone, and what they wrote about themselves. The
//! rules a writer keeps, which no constraint can:
//!
//! - a card names only its own route (`{source_peer, source_endpoint}`);
//!   the contact holding that exact route is updated, and no other;
//! - a card on another endpoint of a `PeerId` a contact holds makes a
//!   contact of its own, since a contact holds at most one route per
//!   `PeerId` (the table's `UNIQUE(contact_id, peer_id)`);
//! - a value the person wrote is never overwritten by a card: a name or
//!   photo whose source is the person's, or unknown (every contact from
//!   before v9 was typed), stays;
//! - a route's identity key is recorded by the first accepted card and
//!   never replaced: an `EndpointId` derives from its key (ADR-0067
//!   decision 5, which withdrew ADR-0063 decision 4's key change), so a
//!   card with another key is another route, and a recorded key that
//!   differs from its own route's card is a damaged row, refused as
//!   [`StoreError::Corrupt`] with nothing written
//!   (`a_recorded_key_that_differs_from_its_routes_card_is_refused_and_nothing_is_written`).

use rusqlite::{OptionalExtension as _, params};

use interweave_human_core::NameKeys;
use interweave_transport_api::{EndpointId, TransportIdentity};

use super::{Core, HumanStore, sql_timestamp, stored_ms};
use crate::StoreError;

/// Where a contact's value came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueSource {
    /// An accepted card.
    Card,
    /// The person: typed, or edited after a card.
    Person,
}

impl ValueSource {
    const fn as_sql(self) -> &'static str {
        match self {
            Self::Card => "card",
            Self::Person => "person",
        }
    }

    /// A NULL source is a value from before v9, which was typed.
    fn from_sql(value: Option<&str>) -> Self {
        match value {
            Some("card") => Self::Card,
            _ => Self::Person,
        }
    }
}

/// One route of a contact: a remote identity of one node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContactRoute {
    /// The authenticated `PeerId`.
    pub peer: TransportIdentity,
    /// The remote identity's `EndpointId`.
    pub endpoint: EndpointId,
    /// The identity key the route's accepted card recorded, if any.
    pub identity_key: Option<[u8; 32]>,
}

/// A contact and its routes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contact {
    /// The store's id for it.
    pub contact_id: String,
    /// The name, then a space and the surname when there is one.
    pub display_name: String,
    /// Where the name came from.
    pub name_source: ValueSource,
    /// When the name was last set, if known.
    pub name_at: Option<u64>,
    /// Where the photo came from, if there is one.
    pub photo_source: Option<ValueSource>,
    /// When the photo was last set or removed, if known.
    pub photo_at: Option<u64>,
    /// The photo's encoded bytes as accepted or set. The store never
    /// decodes them: Accept passes a card's photo only when it decodes
    /// within 256 × 256, and the view decodes it again to show it.
    pub photo: Option<Vec<u8>>,
    /// Its routes.
    pub routes: Vec<ContactRoute>,
}

/// A contact as the Contacts list reads it: everything a [`Contact`]
/// holds but its photo's bytes, which [`HumanStore::contact_photo`] reads
/// when the photo is shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContactListing {
    /// The store's id for it.
    pub contact_id: String,
    /// The name, then a space and the surname when there is one.
    pub display_name: String,
    /// Where the name came from.
    pub name_source: ValueSource,
    /// When the name was last set, if known.
    pub name_at: Option<u64>,
    /// Where the photo came from, if there is one.
    pub photo_source: Option<ValueSource>,
    /// When the photo was last set or removed, if known.
    pub photo_at: Option<u64>,
    /// Whether it has a photo.
    pub has_photo: bool,
    /// Its routes.
    pub routes: Vec<ContactRoute>,
}

/// A contact as a proposal names it: its id and its name, read without
/// its photo or its routes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContactName {
    /// The store's id for it.
    pub contact_id: String,
    /// Its display name.
    pub display_name: String,
}

/// What [`HumanStore::delete_route`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RouteDeleted {
    /// The route and its recorded key are gone; the contact stays.
    Deleted,
    /// The contact's only route: nothing was written.
    LastRoute,
    /// The contact holds no such route, or there is no such contact.
    NoSuchRoute,
}

/// A route the person removed from its contact, as it was stored, kept
/// by the caller for the person's Undo (identities design section 10,
/// Remove from this contact): its row, every column as read, so the Undo
/// writes back the same key and values. Held in memory only, like
/// [`DeletedContact`]: a process that ends inside the window leaves the
/// route removed.
#[derive(Clone, PartialEq)]
pub struct RemovedRoute {
    contact_id: String,
    row: StoredRow,
}

impl RemovedRoute {
    /// The contact the route was removed from.
    #[must_use]
    pub fn contact_id(&self) -> &str {
        &self.contact_id
    }
}

// The row holds the route's recorded key: a log line says which contact
// only (held by
// `the_debug_of_a_removed_or_moved_route_names_no_key_name_or_photo`).
impl std::fmt::Debug for RemovedRoute {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RemovedRoute")
            .field("contact_id", &self.contact_id)
            .finish_non_exhaustive()
    }
}

/// What [`HumanStore::delete_route_for_undo`] did.
#[derive(Debug, Clone, PartialEq)]
pub enum RouteRemoved {
    /// The route and its recorded key are gone; the contact stays. What
    /// was deleted, for the Undo.
    Removed(RemovedRoute),
    /// The contact's only route: nothing was written.
    LastRoute,
    /// The contact holds no such route, or there is no such contact.
    NoSuchRoute,
}

/// What [`HumanStore::restore_route`] found. Every answer but
/// `Restored` wrote nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RouteRestored {
    /// The route is back under its contact with its key.
    Restored,
    /// The route is under a contact again (another, by an Accept or a
    /// Move): one route is never under two contacts
    /// (`a_removed_routes_undo_is_refused_once_it_is_under_another_contact`).
    RouteTaken,
    /// The contact holds another route of the route's `PeerId` now: a
    /// contact holds one route per `PeerId`.
    PeerHeld,
    /// The contact was deleted since.
    ContactGone,
}

/// A route the person moved to another contact, kept by the caller for
/// the person's Undo (contact-cards design section 6.3): which row moved,
/// from where to where, and the source contact's row, every column as
/// read, when the Move deleted it. Held in memory only, like
/// [`DeletedContact`]: a process that ends inside the window leaves the
/// Move done.
#[derive(Clone, PartialEq)]
pub struct MovedRoute {
    source: String,
    target: String,
    local: String,
    peer: String,
    endpoint: String,
    deleted_source: Option<StoredRow>,
}

impl MovedRoute {
    /// The contact the route left.
    #[must_use]
    pub fn source(&self) -> &str {
        &self.source
    }

    /// The contact the route is under now.
    #[must_use]
    pub fn target(&self) -> &str {
        &self.target
    }

    /// The moved route's `PeerId`, as stored.
    #[must_use]
    pub fn peer(&self) -> &str {
        &self.peer
    }

    /// The moved route's `EndpointId`, as stored.
    #[must_use]
    pub fn endpoint(&self) -> &str {
        &self.endpoint
    }

    /// Whether the Move deleted the source contact, its last route gone.
    #[must_use]
    pub fn source_deleted(&self) -> bool {
        self.deleted_source.is_some()
    }
}

// A deleted source's row holds its name and photo: a log line says which
// contacts only (held by
// `the_debug_of_a_removed_or_moved_route_names_no_key_name_or_photo`).
impl std::fmt::Debug for MovedRoute {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MovedRoute")
            .field("source", &self.source)
            .field("target", &self.target)
            .field("source_deleted", &self.deleted_source.is_some())
            .finish_non_exhaustive()
    }
}

/// What [`HumanStore::move_route`] did. Every answer but `Moved` wrote
/// nothing.
#[derive(Debug, Clone, PartialEq)]
pub enum RouteMoved {
    /// The route is under the target, every column as it was but its
    /// contact; the source was deleted when the route was its last
    /// ([`MovedRoute::source_deleted`]). What moved, for the Undo.
    Moved(MovedRoute),
    /// The source holds no such route, or is no contact of this identity.
    NoSuchRoute,
    /// The target is no contact of this identity.
    NoSuchTarget,
    /// The source is the target.
    SameContact,
    /// The target holds a route of the route's `PeerId`: a contact holds
    /// one route per `PeerId`.
    PeerHeld,
    /// Whether the route is the source's last is not what the caller
    /// said: the Move would delete a contact it did not name, or not
    /// delete the one it named (identities design section 10).
    LastChanged,
}

/// What [`HumanStore::undo_move`] found. Every answer but `Restored`
/// wrote nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveUndone {
    /// The route is back under the source, which is written back first
    /// with its values and their sources when the Move deleted it.
    Restored,
    /// The route is not under the target any more (removed, moved on, or
    /// the target deleted).
    RouteGone,
    /// The source, which the Move did not delete, was deleted since.
    SourceGone,
    /// The source holds a route of the route's `PeerId` now: a contact
    /// holds one route per `PeerId`.
    PeerHeld,
    /// A contact of the deleted source's id exists.
    Exists,
    /// The route is all the target holds now: moving it back would leave
    /// a contact with no route.
    TargetLeftEmpty,
}

/// A card the person accepted, as the parser gave it.
#[derive(Debug, Clone, Copy)]
pub struct AcceptedCard<'a> {
    /// The route it arrived on: the authenticated source peer.
    pub peer: &'a TransportIdentity,
    /// The route it arrived on: the source endpoint.
    pub endpoint: &'a EndpointId,
    /// The card's name, after NFC.
    pub name: &'a str,
    /// The card's surname, after NFC.
    pub surname: Option<&'a str>,
    /// The card's identity key.
    pub identity_key: [u8; 32],
    /// The card's photo as received, if it carried one its caller found
    /// decodes within the card's bounds; the store writes it as given.
    pub photo: Option<&'a [u8]>,
}

impl AcceptedCard<'_> {
    /// `display_name`: the name, then a space and the surname.
    #[must_use]
    pub fn display_name(&self) -> String {
        self.surname
            .map_or_else(|| self.name.to_owned(), |s| format!("{} {s}", self.name))
    }
}

/// How a card's key stands against its route's recorded one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyStanding {
    /// The route records no key: a new route, a typed one, or one from
    /// before ADR-0063.
    Unrecorded,
    /// The card carries the recorded key: the same identity.
    Same,
}

/// How `card_key` stands against the key its route records.
///
/// No third standing exists: the card's endpoint derives from its key,
/// checked before a card reaches the store (chat-protocol's
/// `a_card_whose_key_does_not_derive_its_endpoint_is_malformed`,
/// transport-client's
/// `a_card_under_another_endpoints_key_is_counted_and_never_stored`), so
/// a route recording another key is a damaged row, never a key change to
/// offer (ADR-0067 decision 5), and is refused
/// (`a_recorded_key_that_differs_from_its_routes_card_is_refused_and_nothing_is_written`).
fn key_standing(
    recorded: Option<[u8; 32]>,
    card_key: &[u8; 32],
) -> Result<KeyStanding, StoreError> {
    match recorded {
        None => Ok(KeyStanding::Unrecorded),
        Some(k) if &k == card_key => Ok(KeyStanding::Same),
        Some(_) => Err(StoreError::Corrupt(
            "a route records an identity key its endpoint does not derive from".to_owned(),
        )),
    }
}

/// What a received card would do, for its proposal (`human-client-ui.md`
/// §3): the contact it would update, the contacts that share its node,
/// the contacts with its name on other nodes, and how its key stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardStanding {
    /// The contact holding the card's exact route, which Accept updates.
    pub updates: Option<Contact>,
    /// Contacts holding another endpoint of the card's `PeerId`: Accept
    /// makes a contact of its own, and the proposal names these.
    pub shares_node: Vec<ContactName>,
    /// Contacts on other `PeerIds` whose display name is the card's by
    /// [`name_key`], a lookalike spelling included: the same-name note.
    pub same_name: Vec<ContactName>,
    /// The key against the route's record.
    pub key: KeyStanding,
    /// A contact holding this card's key on another `PeerId`: the same
    /// identity on another node, which the proposal says (ADR-0063
    /// decision 4) and which groups nothing on its own.
    pub key_matches: Vec<ContactName>,
}

/// What Accept did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Accepted {
    /// The contact it created or updated.
    pub contact_id: String,
    /// Whether it created one.
    pub created: bool,
    /// Whether the contact's name was the person's and stayed.
    pub name_kept: bool,
    /// The contact's display name as it stands after the write: its
    /// previous one when `name_kept`, else the card's.
    pub name: String,
    /// What became of the contact's photo.
    pub photo: PhotoAccepted,
    /// How the key stood before.
    pub key: KeyStanding,
    /// What [`HumanStore::undo_accept`] writes back.
    pub undo: AcceptUndo,
}

/// What an Accept did to the contact's photo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhotoAccepted {
    /// The card's photo, or its absence over none, is the contact's.
    Written,
    /// The contact's photo was the person's and stayed.
    Kept,
    /// The contact held a photo that was not the person's and the card,
    /// carrying none, took it away (contact-cards design 5.4.2:
    /// `CardPhotoNotUsedRemoved` when the card's photo was unusable).
    Removed,
}

/// What an Accept changed, kept by the caller for the person's Undo
/// (contact-cards design section 5.4.2): a created contact is deleted
/// with its route while that route is all it holds, an updated one gets
/// back the values it had and its route the key it had. Held in memory
/// only: a process that ends inside the window leaves the Accept as it
/// was.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AcceptUndo(UndoOf);

#[derive(Debug, Clone, PartialEq, Eq)]
enum UndoOf {
    Created {
        contact_id: String,
        // The route the Accept wrote: the Undo deletes the contact only
        // while this is the one route it holds (held by
        // `an_accepts_undo_never_deletes_a_route_the_accept_did_not_write`).
        peer: String,
        endpoint: String,
    },
    Updated {
        contact_id: String,
        peer: String,
        endpoint: String,
        before: Box<ContactValues>,
        key: Option<Vec<u8>>,
    },
}

/// A contact the person deleted, as it was stored, kept by the caller for
/// the person's Undo (contact-cards design section 6.3): its row and its
/// routes' rows, every column as read, so the Undo writes back the same
/// values and provenance. Held in memory only, like [`AcceptUndo`]: a
/// process that ends inside the window leaves the contact deleted.
#[derive(Clone, PartialEq)]
pub struct DeletedContact {
    contact_id: String,
    contact: StoredRow,
    routes: Vec<StoredRow>,
}

impl DeletedContact {
    /// The deleted contact's id.
    #[must_use]
    pub fn contact_id(&self) -> &str {
        &self.contact_id
    }
}

// Names and photos are the person's: a log line says which contact only.
impl std::fmt::Debug for DeletedContact {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DeletedContact")
            .field("contact_id", &self.contact_id)
            .field("routes", &self.routes.len())
            .finish_non_exhaustive()
    }
}

/// What [`HumanStore::restore_contact`] found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContactRestored {
    /// The contact and its routes are back as they were.
    Restored,
    /// A route it held is under another contact now: nothing is written,
    /// since one route is never under two contacts.
    RouteTaken,
    /// A contact of its id exists: nothing is written.
    Exists,
}

/// What [`HumanStore::undo_accept_outcome`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AcceptUndone {
    /// The Accept is undone: the contact it created is deleted with its
    /// route, or the contact it updated has its values and key back.
    Undone,
    /// The contact is gone since: nothing is written, and nothing is
    /// made again.
    Gone,
    /// The contact the Accept created holds a route the Accept did not
    /// write (a Move put one under it): deleting the contact would
    /// delete that route too, so nothing is written and the caller
    /// answers the Undo as withdrawn (architect-cto's ruling M5,
    /// `an_accepts_undo_never_deletes_a_route_the_accept_did_not_write`);
    /// or the contact the Accept updated no longer holds the route whose
    /// first key the Accept recorded (a Move put it under another
    /// contact, where it keeps that key), so nothing is written and the
    /// contact's values are not given back either
    /// (`an_accepts_undo_is_withheld_once_a_move_took_its_route_to_another_contact`).
    Withheld,
}

/// A contact's photo the person removed, as it was stored, for the
/// person's Undo (design section 6.3): the bytes, where they came from
/// and when, and the time the removal wrote. Held in memory only.
#[derive(Clone, PartialEq, Eq)]
pub struct RemovedPhoto {
    contact_id: String,
    photo: Vec<u8>,
    photo_source: Option<String>,
    photo_at: Option<i64>,
    updated_at: i64,
    removed_at: i64,
}

impl RemovedPhoto {
    /// The contact whose photo it was.
    #[must_use]
    pub fn contact_id(&self) -> &str {
        &self.contact_id
    }
}

impl std::fmt::Debug for RemovedPhoto {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RemovedPhoto")
            .field("contact_id", &self.contact_id)
            .finish_non_exhaustive()
    }
}

/// One stored row, every column as read: what an Undo writes back.
#[derive(Debug, Clone, PartialEq)]
struct StoredRow {
    columns: Vec<String>,
    values: Vec<rusqlite::types::Value>,
}

impl StoredRow {
    /// The rows of `table` whose `key` column is `id`.
    fn read(
        tx: &rusqlite::Transaction<'_>,
        table: &str,
        key: &str,
        id: &str,
    ) -> rusqlite::Result<Vec<Self>> {
        let mut stmt = tx.prepare(&format!("SELECT * FROM {table} WHERE {key} = ?1"))?;
        let columns: Vec<String> = stmt.column_names().map(str::to_owned).collect();
        let rows = stmt.query_map(params![id], |row| {
            (0..columns.len())
                .map(|i| row.get::<_, rusqlite::types::Value>(i))
                .collect::<rusqlite::Result<Vec<_>>>()
        })?;
        rows.map(|values| {
            values.map(|values| Self {
                columns: columns.clone(),
                values,
            })
        })
        .collect()
    }

    /// Insert it into `table` as it was.
    fn insert(&self, tx: &rusqlite::Transaction<'_>, table: &str) -> rusqlite::Result<()> {
        let marks = vec!["?"; self.columns.len()].join(", ");
        tx.execute(
            &format!(
                "INSERT INTO {table} ({}) VALUES ({marks})",
                self.columns.join(", ")
            ),
            rusqlite::params_from_iter(self.values.iter()),
        )?;
        Ok(())
    }

    /// The text value of `column`, if it has one.
    fn text(&self, column: &str) -> Option<&str> {
        let i = self.columns.iter().position(|c| c == column)?;
        match &self.values[i] {
            rusqlite::types::Value::Text(t) => Some(t.as_str()),
            _ => None,
        }
    }
}

/// A contact's values an Accept may overwrite, as stored.
#[derive(Debug, Clone, PartialEq, Eq)]
struct ContactValues {
    display_name: String,
    name_source: Option<String>,
    name_at: Option<i64>,
    photo: Option<Vec<u8>>,
    photo_source: Option<String>,
    photo_at: Option<i64>,
    updated_at: i64,
}

impl AcceptUndo {
    /// The contact the Accept created or updated.
    #[must_use]
    pub fn contact_id(&self) -> &str {
        match &self.0 {
            UndoOf::Created { contact_id, .. } | UndoOf::Updated { contact_id, .. } => contact_id,
        }
    }
}

/// An identity's own card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnCard {
    /// The identity.
    pub endpoint: EndpointId,
    /// The name.
    pub name: String,
    /// The surname, if any.
    pub surname: Option<String>,
    /// The photo, re-encoded and stripped, if any.
    pub photo: Option<Vec<u8>>,
    /// Whether the person has saved this card (schema v19,
    /// `own_cards.person_saved`): `false` while it holds the route label
    /// [`HumanStore::ensure_own_card`] made it with and was never saved
    /// since -- contact-cards design 5.3's "No name yet" -- `true` from the
    /// first write of a name the person typed, whatever the name, the
    /// label included. Local: never a member of the card as sent
    /// (app-core's `the_card_as_sent_is_the_same_whatever_the_saved_mark`).
    pub person_saved: bool,
}

/// The `conversation_index` id of a direct conversation: one per route.
#[must_use]
pub fn direct_conversation_id(peer: &TransportIdentity, endpoint: &EndpointId) -> String {
    format!("direct/{}/{}", peer.as_str(), endpoint.as_str())
}

/// The case key of `name`, the one of contact-cards design 5.4.1's three
/// keys that `contacts.name_key` holds (STATE.md, schema v10): NFKC, each
/// run of whitespace one space and the ends trimmed, full case folding,
/// then Unicode TS #39's confusable skeleton. A peer naming itself "Аnna"
/// with a Cyrillic А, "Anna Rossi" with a no-break space or "Ａnna" in
/// fullwidth letters meets the same warning as "Anna". The other two keys
/// are schema v12's columns beside it ([`NameKeys`]); whether two names
/// are the same asks all three. A key is for comparison, never a name to
/// show or store: every read of a contact returns its `display_name`
/// (`a_contacts_name_reads_back_as_written_not_as_its_keys`).
#[must_use]
pub fn name_key(name: &str) -> String {
    interweave_human_core::names::case_key(name)
}

/// A card's standing, read by name (schema v10): the contacts on the
/// card's `PeerId` by the route index, those whose name is the card's by
/// any one of the three name-key indexes (schema v12: each key against
/// its own kind, design 5.4.1), and those holding its key on another `PeerId`
/// by the identity-key index, each but the contact Accept updates.
/// `the_standing_reads_use_their_indexes` reads their plans. Each in the
/// store's id order, which no person sees: SQLite cannot collate a name,
/// so the model orders what a proposal names (human-client-ui.md
/// section 3, "How contacts are ordered").
/// Each is of one identity's contacts alone (schema v14): another
/// identity's are never consulted (ADR-0061 decision 9). The same-name read
/// is three indexed equalities joined, each on its key's `(identity, key)`
/// index (v12's three, widened by v14).
const SHARES_NODE: &str = "SELECT DISTINCT c.contact_id, c.display_name
               FROM contact_routes r JOIN contacts c ON c.contact_id = r.contact_id
              WHERE r.local_endpoint_id = ?3 AND r.peer_id = ?1 AND c.contact_id IS NOT ?2
              ORDER BY c.contact_id";
const SAME_NAME: &str = "SELECT c.contact_id, c.display_name FROM contacts c
              WHERE c.contact_id IN (
                    SELECT contact_id FROM contacts WHERE local_endpoint_id = ?6 AND name_key = ?1
                    UNION
                    SELECT contact_id FROM contacts WHERE local_endpoint_id = ?6 AND shape_key = ?4
                    UNION
                    SELECT contact_id FROM contacts
                     WHERE local_endpoint_id = ?6 AND compat_shape_key = ?5)
                AND c.contact_id IS NOT ?2
                AND NOT EXISTS (SELECT 1 FROM contact_routes r
                                 WHERE r.contact_id = c.contact_id AND r.peer_id = ?3)
              ORDER BY c.contact_id";
const KEY_MATCHES: &str = "SELECT DISTINCT c.contact_id, c.display_name
               FROM contact_routes r JOIN contacts c ON c.contact_id = r.contact_id
              WHERE r.identity_key = ?1 AND r.local_endpoint_id = ?4 AND r.peer_id <> ?2
                AND c.contact_id IS NOT ?3
              ORDER BY c.contact_id";

/// The version of the three name keys' output ([`NameKeys`]), kept in
/// `settings` as `name_key_version` (STATE.md, schemas v10 and v12). A
/// build whose keys differ for any name -- a new Unicode version in
/// `interweave-human-core`'s `unicode-normalization`, `caseless` or
/// `unicode-security`, or a change to any one key -- bumps it, and the first open recomputes all three
/// keys of every contact before any standing reads one. Version 2 is
/// schema v12's: the first version with the shape keys, whose columns
/// start empty. `the_name_keys_are_pinned` fails when an output moves and
/// this did not.
pub(crate) const NAME_KEY_VERSION: &str = "2";

/// The `settings` key [`NAME_KEY_VERSION`] is kept under.
const NAME_KEY_SETTING: &str = "name_key_version";

/// Contacts recomputed per statement batch: the open holds this many names
/// at a time, never every contact.
const NAME_KEY_BATCH: i64 = 256;

/// At open: every contact's three name keys recomputed when the store's
/// keys were made by another version of [`NameKeys`] -- or by none, as
/// after the v10 and v12 migrations, which leave them empty -- in one
/// transaction with
/// the version row, so a crash leaves the old version and the next open
/// starts over.
///
/// # Errors
/// A storage error; the open then fails as a migration's would.
pub(crate) fn refresh_name_keys(conn: &mut rusqlite::Connection) -> Result<(), StoreError> {
    let stored: Option<String> = conn
        .query_row(
            "SELECT value FROM settings WHERE key = ?1",
            params![NAME_KEY_SETTING],
            |r| r.get(0),
        )
        .optional()?;
    if stored.as_deref() == Some(NAME_KEY_VERSION) {
        return Ok(());
    }
    let tx = conn.transaction()?;
    let mut after = String::new();
    loop {
        let batch: Vec<(String, String)> = tx
            .prepare(
                "SELECT contact_id, display_name FROM contacts
                  WHERE contact_id > ?1 ORDER BY contact_id LIMIT ?2",
            )?
            .query_map(params![after, NAME_KEY_BATCH], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })?
            .collect::<Result<_, _>>()?;
        let Some((last, _)) = batch.last() else {
            break;
        };
        after.clone_from(last);
        for (contact_id, display_name) in &batch {
            let keys = NameKeys::of(display_name);
            tx.execute(
                "UPDATE contacts SET name_key = ?2, shape_key = ?3, compat_shape_key = ?4
                  WHERE contact_id = ?1",
                params![contact_id, keys.case, keys.shape, keys.compat_shape],
            )?;
        }
    }
    tx.execute(
        "INSERT OR REPLACE INTO settings (key, value) VALUES (?1, ?2)",
        params![NAME_KEY_SETTING, NAME_KEY_VERSION],
    )?;
    tx.commit()?;
    Ok(())
}

pub(super) fn new_contact_id() -> String {
    format!("{:032x}", rand::random::<u128>())
}

fn key_of(blob: Option<Vec<u8>>) -> Result<Option<[u8; 32]>, StoreError> {
    blob.map(|b| {
        <[u8; 32]>::try_from(b.as_slice())
            .map_err(|_| StoreError::Corrupt("a route's identity key is not 32 bytes".to_owned()))
    })
    .transpose()
}

impl HumanStore {
    /// Every contact, with its routes, in the store's id order: a person
    /// sees them in the model's collated order (human-client-ui.md
    /// section 3), which no SQL here can give.
    ///
    /// # Errors
    /// A storage error, or [`StoreError::Corrupt`] for an unreadable row.
    pub fn contacts(&self) -> Result<Vec<Contact>, StoreError> {
        self.lock().contacts()
    }

    /// One contact by id.
    ///
    /// # Errors
    /// A storage error, or [`StoreError::Corrupt`] for an unreadable row.
    pub fn contact(&self, contact_id: &str) -> Result<Option<Contact>, StoreError> {
        self.lock().contact(contact_id)
    }

    /// The contact holding exactly this route, if any.
    ///
    /// # Errors
    /// A storage error.
    pub fn contact_for_route(
        &self,
        peer: &TransportIdentity,
        endpoint: &EndpointId,
    ) -> Result<Option<Contact>, StoreError> {
        self.lock().contact_for_route(peer, endpoint)
    }

    /// One page of the contacts, `max` at most, after `after` in id order
    /// (the first at `None`), each with its routes and whether it has a
    /// photo, never the photo's bytes: the Contacts list and every
    /// conversation title need every contact's name, and a photo is read
    /// when it is shown ([`Self::contact_photo`]). The cursor of the next
    /// page is the last contact's id. Id order is no order a person sees
    /// (human-client-ui.md section 3): a caller reads every page before
    /// anything is shown, and the model orders the whole
    /// (`UiModel::contacts_listed`). The windowed start pages them
    /// (app-core's `FacadeSide::start`).
    ///
    /// # Errors
    /// A storage error, or a row this build cannot read back.
    pub fn contact_directory_page(
        &self,
        after: Option<&str>,
        max: usize,
    ) -> Result<crate::Page<ContactListing, String>, StoreError> {
        self.lock().contact_directory_page(after, max)
    }

    /// One contact's photo, as [`Contact::photo`] holds it: read when it
    /// is shown, one at a time.
    ///
    /// # Errors
    /// A storage error.
    pub fn contact_photo(&self, contact_id: &str) -> Result<Option<Vec<u8>>, StoreError> {
        self.lock().contact_photo(contact_id)
    }

    /// What `card` would do if accepted, for its proposal.
    ///
    /// # Errors
    /// A storage error, or [`StoreError::Corrupt`] when the card's route
    /// records another key, which only a damaged row can (see
    /// `key_standing` for the tests that hold both halves).
    pub fn card_standing(&self, card: &AcceptedCard<'_>) -> Result<CardStanding, StoreError> {
        self.lock().card_standing(card)
    }

    /// Accept `card`: update the contact holding its route, or create one.
    ///
    /// The person accepted what [`HumanStore::card_standing`] showed them.
    /// A route that records no key records the card's; a recorded key is
    /// never replaced
    /// (`a_recorded_key_that_differs_from_its_routes_card_is_refused_and_nothing_is_written`).
    /// A name or photo the person wrote stays.
    ///
    /// # Errors
    /// A storage error, or [`StoreError::Corrupt`] when the card's route
    /// records another key, which only a damaged row can (see
    /// `key_standing`); nothing is written then, the transaction being
    /// dropped uncommitted.
    pub fn accept_card(
        &mut self,
        card: &AcceptedCard<'_>,
        at_ms: u64,
    ) -> Result<Accepted, StoreError> {
        self.lock().accept_card(card, at_ms)
    }

    /// Undo an Accept: delete the contact it created, with its route, or
    /// write back the values the contact it updated had and the key its
    /// route had. Whether it was undone: a contact deleted since is not
    /// made again, a created contact that holds another route now is
    /// not deleted, and an updated contact whose route, with the first key
    /// the Accept recorded, a Move took to another contact is not given
    /// its values back ([`HumanStore::undo_accept_outcome`] says which).
    ///
    /// # Errors
    /// A storage error; nothing is written then.
    pub fn undo_accept(&mut self, undo: &AcceptUndo) -> Result<bool, StoreError> {
        Ok(self.undo_accept_outcome(undo)? == AcceptUndone::Undone)
    }

    /// [`HumanStore::undo_accept`], saying what it did. An Undo deletes
    /// only what its Accept wrote: a contact the Accept created is
    /// deleted only while the route that Accept wrote is the one route it
    /// holds, and is otherwise [`AcceptUndone::Withheld`], nothing written
    /// (`an_accepts_undo_never_deletes_a_route_the_accept_did_not_write`).
    /// The Undo of an Accept that updated a contact is likewise withheld
    /// once a Move took the route whose first key that Accept recorded to
    /// another contact: the route keeps that key, which the Undo cannot
    /// reset there, so the contact's values stay too (an Accept that
    /// found the key already recorded wrote none, and its Undo commits)
    /// (`an_accepts_undo_is_withheld_once_a_move_took_its_route_to_another_contact`).
    ///
    /// # Errors
    /// A storage error; nothing is written then.
    pub fn undo_accept_outcome(&mut self, undo: &AcceptUndo) -> Result<AcceptUndone, StoreError> {
        self.lock().undo_accept(undo)
    }

    /// The person's own edit of a contact's name: it is theirs from now
    /// on, and no card overwrites it.
    ///
    /// # Errors
    /// A storage error. Whether there was such a contact.
    pub fn set_contact_name(
        &mut self,
        contact_id: &str,
        name: &str,
        at_ms: u64,
    ) -> Result<bool, StoreError> {
        self.lock().set_contact_name(contact_id, name, at_ms)
    }

    /// The person's own photo for a contact, or its removal: theirs from
    /// now on, and no card replaces it.
    ///
    /// # Errors
    /// A storage error. Whether there was such a contact.
    pub fn set_contact_photo(
        &mut self,
        contact_id: &str,
        photo: Option<&[u8]>,
        at_ms: u64,
    ) -> Result<bool, StoreError> {
        self.lock().set_contact_photo(contact_id, photo, at_ms)
    }

    /// Delete a contact: its row and its routes, and with them the name,
    /// the photo and every identity key its routes recorded -- the person
    /// removes a contact only by deleting it (ADR-0059 decision 3). The
    /// routes are deleted by name as well as by the cascade, so the rule
    /// does not rest on the connection's pragma. What was deleted leaves
    /// the log as released content does (`release_done`): before this
    /// returns (`a_deleted_contact_leaves_both_files_before_the_call_returns`),
    /// unless another reader holds the log then, and at the next release,
    /// open or close if so. A card from one of its routes is a new
    /// proposal afterwards, its key unrecorded.
    ///
    /// # Errors
    /// A storage error. Whether there was such a contact.
    pub fn delete_contact(&mut self, contact_id: &str) -> Result<bool, StoreError> {
        self.lock().delete_contact(contact_id)
    }

    /// [`HumanStore::delete_contact`], returning what it deleted for the
    /// person's Undo ([`HumanStore::restore_contact`]): the rows are read
    /// in the transaction that deletes them, so the Undo writes back what
    /// was deleted and nothing else. `None` when there was no such
    /// contact.
    ///
    /// # Errors
    /// A storage error; nothing is deleted then.
    pub fn delete_contact_for_undo(
        &mut self,
        contact_id: &str,
    ) -> Result<Option<DeletedContact>, StoreError> {
        self.lock().delete_contact_for_undo(contact_id)
    }

    /// The person's Undo of a delete (design section 6.3): the contact
    /// and its routes written back with the values and provenance they
    /// had, in one transaction -- unless a route it held is under another
    /// contact now, or a contact of its id exists, when nothing is
    /// written.
    ///
    /// # Errors
    /// A storage error; nothing is written then.
    pub fn restore_contact(
        &mut self,
        deleted: &DeletedContact,
    ) -> Result<ContactRestored, StoreError> {
        self.lock().restore_contact(deleted)
    }

    /// The person's removal of a contact's photo, as
    /// [`HumanStore::set_contact_photo`] with no photo writes it, returning
    /// what it removed for the person's Undo
    /// ([`HumanStore::restore_contact_photo`]). `None` when there was no
    /// such contact or it had no photo, and nothing is written then.
    ///
    /// # Errors
    /// A storage error; nothing is written then.
    pub fn remove_contact_photo(
        &mut self,
        contact_id: &str,
        at_ms: u64,
    ) -> Result<Option<RemovedPhoto>, StoreError> {
        self.lock().remove_contact_photo(contact_id, at_ms)
    }

    /// The person's Undo of a photo removal (design section 6.3): the
    /// bytes written back with where they came from and when -- only
    /// while the contact still shows the removal, so an Undo never
    /// overwrites a photo set since. Whether it was written.
    ///
    /// # Errors
    /// A storage error; nothing is written then.
    pub fn restore_contact_photo(&mut self, removed: &RemovedPhoto) -> Result<bool, StoreError> {
        self.lock().restore_contact_photo(removed)
    }

    /// Delete one route of a contact, with the identity key it recorded
    /// (ADR-0059 decision 9: deleting a contact's routes): the contact
    /// stays with its others. A contact's last route is refused in the
    /// same transaction and nothing is written, since a contact with no
    /// route is a delete of the contact, which is the person's
    /// [`HumanStore::delete_contact`]. What was deleted leaves the log as a
    /// deleted contact does
    /// (`a_deleted_route_leaves_both_files_and_the_last_is_refused`). A
    /// card from the route is a new proposal afterwards, its key
    /// unrecorded.
    ///
    /// # Errors
    /// A storage error; nothing is written then.
    pub fn delete_route(
        &mut self,
        contact_id: &str,
        peer: &TransportIdentity,
        endpoint: &EndpointId,
    ) -> Result<RouteDeleted, StoreError> {
        Ok(
            match self
                .lock()
                .delete_route_for_undo(contact_id, peer, endpoint)?
            {
                RouteRemoved::Removed(_) => RouteDeleted::Deleted,
                RouteRemoved::LastRoute => RouteDeleted::LastRoute,
                RouteRemoved::NoSuchRoute => RouteDeleted::NoSuchRoute,
            },
        )
    }

    /// [`HumanStore::delete_route`], returning what it deleted for the
    /// person's Undo ([`HumanStore::restore_route`]): the row is read in
    /// the transaction that deletes it, by the one statement
    /// [`HumanStore::delete_route`] runs, so the command line's delete and
    /// the window's Remove from this contact leave the same rows
    /// (identities design acceptance 19).
    ///
    /// # Errors
    /// A storage error; nothing is written then.
    pub fn delete_route_for_undo(
        &mut self,
        contact_id: &str,
        peer: &TransportIdentity,
        endpoint: &EndpointId,
    ) -> Result<RouteRemoved, StoreError> {
        self.lock()
            .delete_route_for_undo(contact_id, peer, endpoint)
    }

    /// The person's Undo of a route's removal (identities design section
    /// 10): the row written back whole, key included, under the contact
    /// it left -- unless that contact is gone, the route is under a
    /// contact again, or the contact holds another route of its `PeerId`,
    /// when the answer says which and nothing is written
    /// (`a_removed_routes_undo_is_refused_once_it_is_under_another_contact`
    /// and its two siblings).
    ///
    /// # Errors
    /// A storage error; nothing is written then.
    pub fn restore_route(&mut self, removed: &RemovedRoute) -> Result<RouteRestored, StoreError> {
        self.lock().restore_route(removed)
    }

    /// Move a route to another contact of this identity (ADR-0059
    /// decision 4, contact-cards design section 6.3): the route's row
    /// changes its `contact_id` and nothing else, so its key, label, note
    /// and last-seen time go with it
    /// (`a_moved_route_keeps_every_column_but_its_contact`); trust is the
    /// route's and is not touched. When the route was the source's last,
    /// the source contact is deleted in the same transaction, and its
    /// content leaves the log as a deleted contact's does.
    ///
    /// `said_last` is what the person's confirmation said: `Some(true)`
    /// when it said the Move deletes the source, `Some(false)` when it did
    /// not; `None` asks nothing (the command line moves at once). Every
    /// check is made in the transaction that moves, and a refusal is a
    /// typed answer with nothing written
    /// (`a_move_is_refused_and_writes_nothing`).
    ///
    /// # Errors
    /// A storage error; nothing is written then.
    pub fn move_route(
        &mut self,
        source: &str,
        peer: &TransportIdentity,
        endpoint: &EndpointId,
        target: &str,
        said_last: Option<bool>,
    ) -> Result<RouteMoved, StoreError> {
        self.lock()
            .move_route(source, peer, endpoint, target, said_last)
    }

    /// The person's Undo of a Move (contact-cards design section 6.3):
    /// the source written back first with its values and sources when the
    /// Move deleted it, then the route's `contact_id` set back to it, in
    /// one transaction -- unless what that needs no longer holds, when the
    /// answer says which and nothing is written
    /// (`a_moves_undo_is_refused_once_what_it_needs_has_changed`).
    ///
    /// # Errors
    /// A storage error; nothing is written then.
    pub fn undo_move(&mut self, moved: &MovedRoute) -> Result<MoveUndone, StoreError> {
        self.lock().undo_move(moved)
    }

    /// Record that the conversation on this route shared its identity's
    /// card at `at_ms` (`conversation_index.card_shared_at`): the caller's
    /// to call when the card's row reached Accepted by remote transport
    /// (cards section 5.3), never when it is queued. The identity's
    /// share-again row of the route, if it holds one, is deleted in the
    /// same transaction
    /// (`sharing_the_card_on_a_listed_route_takes_that_row_alone`,
    /// `a_mark_refused_at_the_share_again_delete_keeps_the_index_as_it_was`).
    ///
    /// # Errors
    /// A storage error, with nothing written.
    pub fn mark_card_shared(
        &mut self,
        peer: &TransportIdentity,
        endpoint: &EndpointId,
        at_ms: u64,
    ) -> Result<(), StoreError> {
        self.lock().mark_card_shared(peer, endpoint, at_ms)
    }

    /// Whether any conversation ever recorded a share of the identity's
    /// card. `card_shared_at` is cleared by nothing short of a discard of
    /// the whole store. Until ADR-0067 decision 5, app-core read it to
    /// tell a first start, where it then made a key, from a key file lost
    /// after a share; a missing key file is now the key-missing state
    /// whatever this says, and no client reads it for that.
    ///
    /// # Errors
    /// A storage error.
    pub fn card_ever_shared(&self) -> Result<bool, StoreError> {
        self.lock().card_ever_shared()
    }

    /// Every direct conversation that recorded a share of the identity's
    /// card, most recently shared first: whose counterparts may hold its
    /// key (design/2026-10-24-identity-key.md section 5.3).
    ///
    /// # Errors
    /// A storage error, or [`StoreError::Corrupt`] for an unreadable row.
    pub fn cards_shared(&self) -> Result<Vec<(TransportIdentity, EndpointId, u64)>, StoreError> {
        self.lock().cards_shared()
    }

    /// When the conversation on this route last shared its card.
    ///
    /// # Errors
    /// A storage error.
    pub fn card_shared_at(
        &self,
        peer: &TransportIdentity,
        endpoint: &EndpointId,
    ) -> Result<Option<u64>, StoreError> {
        self.lock().card_shared_at(peer, endpoint)
    }

    /// An identity's own card, if it has one.
    ///
    /// # Errors
    /// A storage error, or [`StoreError::Corrupt`] for an unreadable row.
    pub fn own_card(&self, endpoint: &EndpointId) -> Result<Option<OwnCard>, StoreError> {
        self.lock().own_card(endpoint)
    }

    /// When an identity's own card was made, if it has one: the held
    /// list's order after the first identity (`human-client-ui.md` §13,
    /// A 2026-11-25). An edit of the card leaves it as it was
    /// (`an_own_cards_creation_time_is_its_first_write`).
    ///
    /// # Errors
    /// A storage error, or [`StoreError::Corrupt`] for a negative time.
    pub fn own_card_created_at(&self, endpoint: &EndpointId) -> Result<Option<u64>, StoreError> {
        self.lock().own_card_created_at(endpoint)
    }

    /// Write an identity's own card. Its `person_saved` is the row's
    /// mark on an insert; on an existing row a `true` sets the mark and a
    /// `false` leaves it as it was, so a mark once set is never cleared
    /// while the row lives (`a_saved_mark_is_never_cleared_by_a_later_write`).
    ///
    /// # Errors
    /// A storage error.
    pub fn set_own_card(&mut self, card: &OwnCard, at_ms: u64) -> Result<(), StoreError> {
        self.lock().set_own_card(card, at_ms)
    }

    /// The identity's own card, made with its route label as its name if
    /// it has none (STATE.md: a store recreated after a discard makes one
    /// per identity this way), unsaved; a card it has is returned as it
    /// is, its mark with it
    /// (`ensure_makes_an_unsaved_card_and_leaves_a_saved_one_alone`).
    ///
    /// # Errors
    /// A storage error.
    pub fn ensure_own_card(
        &mut self,
        endpoint: &EndpointId,
        at_ms: u64,
    ) -> Result<OwnCard, StoreError> {
        self.lock().ensure_own_card(endpoint, at_ms)
    }
}

impl Core {
    pub(crate) fn contacts(&self) -> Result<Vec<Contact>, StoreError> {
        let ids: Vec<String> = self
            .conn
            .prepare(
                "SELECT contact_id FROM contacts WHERE local_endpoint_id = ?1 ORDER BY contact_id",
            )?
            .query_map(params![self.identity.as_str()], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        ids.iter()
            .map(|id| {
                self.contact(id)?
                    .ok_or_else(|| StoreError::Corrupt("a contact vanished".to_owned()))
            })
            .collect()
    }

    pub(crate) fn contact(&self, contact_id: &str) -> Result<Option<Contact>, StoreError> {
        #[cfg(test)]
        self.contact_loads.set(self.contact_loads.get() + 1);
        let row = self
            .conn
            .query_row(
                "SELECT display_name, name_source, name_at, photo_source, photo, photo_at
                   FROM contacts WHERE contact_id = ?1 AND local_endpoint_id = ?2",
                params![contact_id, self.identity.as_str()],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, Option<String>>(1)?,
                        r.get::<_, Option<i64>>(2)?,
                        r.get::<_, Option<String>>(3)?,
                        r.get::<_, Option<Vec<u8>>>(4)?,
                        r.get::<_, Option<i64>>(5)?,
                    ))
                },
            )
            .optional()?;
        let Some((display_name, name_source, name_at, photo_source, photo, photo_at)) = row else {
            return Ok(None);
        };
        let routes = self.routes_of(contact_id)?;
        Ok(Some(Contact {
            contact_id: contact_id.to_owned(),
            display_name,
            name_source: ValueSource::from_sql(name_source.as_deref()),
            name_at: name_at.map(|t| stored_ms("name_at", t)).transpose()?,
            photo_source: photo_source
                .as_deref()
                .map(|s| ValueSource::from_sql(Some(s))),
            photo_at: photo_at.map(|t| stored_ms("photo_at", t)).transpose()?,
            photo,
            routes,
        }))
    }

    pub(crate) fn contact_for_route(
        &self,
        peer: &TransportIdentity,
        endpoint: &EndpointId,
    ) -> Result<Option<Contact>, StoreError> {
        let id: Option<String> = self
            .conn
            .query_row(
                "SELECT contact_id FROM contact_routes
                  WHERE local_endpoint_id = ?3 AND peer_id = ?1 AND endpoint_id = ?2",
                params![peer.as_str(), endpoint.as_str(), self.identity.as_str()],
                |r| r.get(0),
            )
            .optional()?;
        id.map_or(Ok(None), |id| self.contact(&id))
    }

    /// `contact_id`'s routes, by `PeerId` then endpoint.
    fn routes_of(&self, contact_id: &str) -> Result<Vec<ContactRoute>, StoreError> {
        self.conn
            .prepare(
                "SELECT peer_id, endpoint_id, identity_key FROM contact_routes
                  WHERE contact_id = ?1 AND local_endpoint_id = ?2 ORDER BY peer_id, endpoint_id",
            )?
            .query_map(params![contact_id, self.identity.as_str()], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, Option<Vec<u8>>>(2)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .map(|(peer, endpoint, key)| {
                Ok(ContactRoute {
                    peer: TransportIdentity::parse(&peer).map_err(|_| {
                        StoreError::Corrupt("a route's PeerId does not parse".to_owned())
                    })?,
                    endpoint: EndpointId::parse_derived(&endpoint).map_err(|_| {
                        StoreError::Corrupt("a route's EndpointId does not parse".to_owned())
                    })?,
                    identity_key: key_of(key)?,
                })
            })
            .collect()
    }

    pub(crate) fn contact_directory_page(
        &self,
        after: Option<&str>,
        max: usize,
    ) -> Result<crate::Page<ContactListing, String>, StoreError> {
        let max = max.max(1);
        let fetch = i64::try_from(max.saturating_add(1)).unwrap_or(i64::MAX);
        let rows = self
            .conn
            .prepare(
                "SELECT contact_id, display_name, name_source, name_at, photo_source, photo_at,
                        photo IS NOT NULL
                   FROM contacts WHERE local_endpoint_id = ?3 AND contact_id > ?1
                  ORDER BY contact_id LIMIT ?2",
            )?
            .query_map(
                params![after.unwrap_or(""), fetch, self.identity.as_str()],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, Option<String>>(2)?,
                        r.get::<_, Option<i64>>(3)?,
                        r.get::<_, Option<String>>(4)?,
                        r.get::<_, Option<i64>>(5)?,
                        r.get::<_, bool>(6)?,
                    ))
                },
            )?
            .collect::<Result<Vec<_>, _>>()?;
        let more = rows.len() > max;
        let mut items = Vec::new();
        for (contact_id, display_name, name_source, name_at, photo_source, photo_at, has_photo) in
            rows.into_iter().take(max)
        {
            let routes = self.routes_of(&contact_id)?;
            items.push(ContactListing {
                contact_id,
                display_name,
                name_source: ValueSource::from_sql(name_source.as_deref()),
                name_at: name_at.map(|t| stored_ms("name_at", t)).transpose()?,
                photo_source: photo_source
                    .as_deref()
                    .map(|s| ValueSource::from_sql(Some(s))),
                photo_at: photo_at.map(|t| stored_ms("photo_at", t)).transpose()?,
                has_photo,
                routes,
            });
        }
        let next = if more {
            items.last().map(|c| c.contact_id.clone())
        } else {
            None
        };
        Ok(crate::Page { items, next })
    }

    pub(crate) fn contact_photo(&self, contact_id: &str) -> Result<Option<Vec<u8>>, StoreError> {
        Ok(self
            .conn
            .query_row(
                "SELECT photo FROM contacts WHERE contact_id = ?1 AND local_endpoint_id = ?2",
                params![contact_id, self.identity.as_str()],
                |r| r.get::<_, Option<Vec<u8>>>(0),
            )
            .optional()?
            .flatten())
    }

    pub(crate) fn card_standing(
        &self,
        card: &AcceptedCard<'_>,
    ) -> Result<CardStanding, StoreError> {
        let updates = self.contact_for_route(card.peer, card.endpoint)?;
        let key = key_standing(
            updates
                .as_ref()
                .and_then(|c| {
                    c.routes
                        .iter()
                        .find(|r| &r.peer == card.peer && &r.endpoint == card.endpoint)
                })
                .and_then(|r| r.identity_key),
            &card.identity_key,
        )?;
        // Three indexed reads of names, never every contact decoded per
        // card (schema v10): by the route index, the three name-key
        // indexes (v12) and the identity-key index, each excluding the contact Accept
        // updates. `a_cards_standing_reads_no_contact_but_the_one_it_updates`
        // counts the statements.
        let excluded = updates.as_ref().map(|u| u.contact_id.as_str());
        let local = self.identity.as_str();
        let shares_node =
            self.contact_names(SHARES_NODE, params![card.peer.as_str(), excluded, local])?;
        let keys = NameKeys::of(&card.display_name());
        let same_name = self.contact_names(
            SAME_NAME,
            params![
                keys.case,
                excluded,
                card.peer.as_str(),
                keys.shape,
                keys.compat_shape,
                local
            ],
        )?;
        let key_matches = self.contact_names(
            KEY_MATCHES,
            params![
                card.identity_key.as_slice(),
                card.peer.as_str(),
                excluded,
                local
            ],
        )?;
        Ok(CardStanding {
            updates,
            shares_node,
            same_name,
            key,
            key_matches,
        })
    }

    /// The `(contact_id, display_name)` rows `sql` selects.
    fn contact_names(
        &self,
        sql: &str,
        params: impl rusqlite::Params,
    ) -> Result<Vec<ContactName>, StoreError> {
        Ok(self
            .conn
            .prepare(sql)?
            .query_map(params, |r| {
                Ok(ContactName {
                    contact_id: r.get(0)?,
                    display_name: r.get(1)?,
                })
            })?
            .collect::<Result<_, _>>()?)
    }

    pub(crate) fn accept_card(
        &mut self,
        card: &AcceptedCard<'_>,
        at_ms: u64,
    ) -> Result<Accepted, StoreError> {
        let at = sql_timestamp("at", at_ms)?;
        let display = card.display_name();
        let keys = NameKeys::of(&display);
        let local = self.identity.as_str();
        let result = (|| -> Result<Accepted, StoreError> {
            let tx = self.conn.transaction()?;
            let held: Option<(String, Option<Vec<u8>>)> = tx
                .query_row(
                    "SELECT contact_id, identity_key FROM contact_routes
                      WHERE local_endpoint_id = ?3 AND peer_id = ?1 AND endpoint_id = ?2",
                    params![card.peer.as_str(), card.endpoint.as_str(), local],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?;
            let accepted = if let Some((contact_id, recorded)) = held {
                // A refused key returns before the commit, so the dropped
                // transaction leaves every row as it was.
                let key = key_standing(key_of(recorded.clone())?, &card.identity_key)?;
                let before: ContactValues = tx.query_row(
                    "SELECT display_name, name_source, name_at, photo, photo_source, photo_at, updated_at
                       FROM contacts WHERE contact_id = ?1",
                    params![contact_id],
                    |r| {
                        Ok(ContactValues {
                            display_name: r.get(0)?,
                            name_source: r.get(1)?,
                            name_at: r.get(2)?,
                            photo: r.get(3)?,
                            photo_source: r.get(4)?,
                            photo_at: r.get(5)?,
                            updated_at: r.get(6)?,
                        })
                    },
                )?;
                let had_photo = before.photo.is_some();
                let previous_name = before.display_name.clone();
                let undo = AcceptUndo(UndoOf::Updated {
                    contact_id: contact_id.clone(),
                    peer: card.peer.as_str().to_owned(),
                    endpoint: card.endpoint.as_str().to_owned(),
                    before: Box::new(before),
                    key: recorded,
                });
                let (name_source, photo_source): (Option<String>, Option<String>) = tx.query_row(
                    "SELECT name_source, photo_source FROM contacts WHERE contact_id = ?1",
                    params![contact_id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )?;
                let name_kept =
                    ValueSource::from_sql(name_source.as_deref()) == ValueSource::Person;
                if !name_kept {
                    tx.execute(
                        "UPDATE contacts SET display_name = ?2, name_key = ?4, shape_key = ?5,
                                compat_shape_key = ?6, name_at = ?3, updated_at = ?3
                          WHERE contact_id = ?1",
                        params![
                            contact_id,
                            display,
                            at,
                            keys.case,
                            keys.shape,
                            keys.compat_shape
                        ],
                    )?;
                }
                // A photo the person set stays. Unlike a name, a contact
                // may hold no photo at all, so one with no recorded source
                // is no person's choice, and the card's photo, or its
                // absence, is the contact's.
                let photo_kept = photo_source.as_deref() == Some(ValueSource::Person.as_sql());
                if !photo_kept {
                    tx.execute(
                        "UPDATE contacts SET photo = ?2, photo_source = ?3, photo_at = ?4, updated_at = ?5
                          WHERE contact_id = ?1",
                        params![
                            contact_id,
                            card.photo,
                            card.photo.map(|_| ValueSource::Card.as_sql()),
                            card.photo.map(|_| at),
                            at
                        ],
                    )?;
                }
                // The first card records the key; a recorded one is the
                // card's already, and is never written over
                // (`a_recorded_key_that_differs_from_its_routes_card_is_refused_and_nothing_is_written`,
                // `the_first_card_on_an_unrecorded_route_records_its_key_and_its_undo_writes_back_none`).
                if key == KeyStanding::Unrecorded {
                    tx.execute(
                        "UPDATE contact_routes SET identity_key = ?3
                          WHERE local_endpoint_id = ?4 AND peer_id = ?1 AND endpoint_id = ?2",
                        params![
                            card.peer.as_str(),
                            card.endpoint.as_str(),
                            card.identity_key.as_slice(),
                            local
                        ],
                    )?;
                }
                Accepted {
                    contact_id,
                    created: false,
                    name_kept,
                    name: if name_kept {
                        previous_name
                    } else {
                        display.clone()
                    },
                    photo: if photo_kept {
                        PhotoAccepted::Kept
                    } else if card.photo.is_none() && had_photo {
                        PhotoAccepted::Removed
                    } else {
                        PhotoAccepted::Written
                    },
                    key,
                    undo,
                }
            } else {
                let contact_id = new_contact_id();
                tx.execute(
                    "INSERT INTO contacts (contact_id, display_name, name_key, shape_key,
                                           compat_shape_key, name_source, name_at, photo,
                                           photo_source, photo_at, created_at, updated_at,
                                           local_endpoint_id)
                     VALUES (?1, ?2, ?8, ?9, ?10, ?3, ?4, ?5, ?6, ?7, ?4, ?4, ?11)",
                    params![
                        contact_id,
                        display,
                        ValueSource::Card.as_sql(),
                        at,
                        card.photo,
                        card.photo.map(|_| ValueSource::Card.as_sql()),
                        card.photo.map(|_| at),
                        keys.case,
                        keys.shape,
                        keys.compat_shape,
                        local
                    ],
                )?;
                tx.execute(
                    "INSERT INTO contact_routes
                         (contact_id, local_endpoint_id, peer_id, endpoint_id, identity_key)
                     VALUES (?1, ?5, ?2, ?3, ?4)",
                    params![
                        contact_id,
                        card.peer.as_str(),
                        card.endpoint.as_str(),
                        card.identity_key.as_slice(),
                        local
                    ],
                )?;
                // The route's pair is indexed with it, so deleting the
                // route later forgets nothing: the per-peer bound counts it
                // until a discard (STATE.md, #492's review F6).
                super::window::index_direct(&tx, local, card.peer, card.endpoint)?;
                Accepted {
                    name: display.clone(),
                    undo: AcceptUndo(UndoOf::Created {
                        contact_id: contact_id.clone(),
                        peer: card.peer.as_str().to_owned(),
                        endpoint: card.endpoint.as_str().to_owned(),
                    }),
                    contact_id,
                    created: true,
                    name_kept: false,
                    photo: PhotoAccepted::Written,
                    key: KeyStanding::Unrecorded,
                }
            };
            tx.commit()?;
            Ok(accepted)
        })();
        result.map_err(|e| self.note_store_failure(e))
    }

    pub(crate) fn undo_accept(&mut self, undo: &AcceptUndo) -> Result<AcceptUndone, StoreError> {
        let (contact_id, peer, endpoint, before, key) = match &undo.0 {
            UndoOf::Created {
                contact_id,
                peer,
                endpoint,
            } => return self.undo_created(contact_id, peer, endpoint),
            UndoOf::Updated {
                contact_id,
                peer,
                endpoint,
                before,
                key,
            } => (contact_id, peer, endpoint, before, key),
        };
        let keys = NameKeys::of(&before.display_name);
        let local = self.identity.as_str();
        let result = (|| -> Result<AcceptUndone, StoreError> {
            let tx = self.conn.transaction()?;
            let restored = tx.execute(
                "UPDATE contacts SET display_name = ?2, name_key = ?9, shape_key = ?10,
                        compat_shape_key = ?11, name_source = ?3, name_at = ?4,
                        photo = ?5, photo_source = ?6, photo_at = ?7, updated_at = ?8
                  WHERE contact_id = ?1",
                params![
                    contact_id,
                    before.display_name,
                    before.name_source,
                    before.name_at,
                    before.photo,
                    before.photo_source,
                    before.photo_at,
                    before.updated_at,
                    keys.case,
                    keys.shape,
                    keys.compat_shape
                ],
            )?;
            let reset = tx.execute(
                "UPDATE contact_routes SET identity_key = ?4
                  WHERE contact_id = ?1 AND peer_id = ?2 AND endpoint_id = ?3",
                params![contact_id, peer, endpoint, key],
            )?;
            if restored == 1 && reset == 0 && key.is_none() {
                // The route is not under this contact and the Accept
                // recorded its first key (an Accept that found the key
                // already recorded wrote nothing to the route, so the
                // contact's values alone are an exact Undo): a route
                // deleted since has no key to reset, but one under
                // another contact (a Move) keeps the key the Accept
                // recorded, so the Undo is withheld and the transaction,
                // dropped uncommitted, writes nothing
                // (`an_accepts_undo_is_withheld_once_a_move_took_its_route_to_another_contact`,
                // `an_accepts_undo_of_a_recorded_key_commits_once_a_move_took_its_route`).
                let elsewhere: bool = tx.query_row(
                    "SELECT EXISTS(SELECT 1 FROM contact_routes
                                    WHERE local_endpoint_id = ?1 AND peer_id = ?2 AND endpoint_id = ?3)",
                    params![local, peer, endpoint],
                    |r| r.get(0),
                )?;
                if elsewhere {
                    return Ok(AcceptUndone::Withheld);
                }
            }
            tx.commit()?;
            Ok(if restored == 1 {
                AcceptUndone::Undone
            } else {
                AcceptUndone::Gone
            })
        })();
        let undone = result.map_err(|e| self.note_store_failure(e))?;
        if undone == AcceptUndone::Undone {
            // The card's photo, overwritten, leaves the log as a deleted
            // contact's does.
            self.release_done();
        }
        Ok(undone)
    }

    /// The Undo of an Accept that created `contact_id` with the route
    /// (`peer`, `endpoint`): the contact and that route are deleted in one
    /// transaction that reads the contact's routes first, and only while
    /// that route is the one route the contact holds
    /// (`an_accepts_undo_never_deletes_a_route_the_accept_did_not_write`).
    fn undo_created(
        &mut self,
        contact_id: &str,
        peer: &str,
        endpoint: &str,
    ) -> Result<AcceptUndone, StoreError> {
        let local = self.identity.as_str();
        let result = (|| -> Result<AcceptUndone, StoreError> {
            let tx = self.conn.transaction()?;
            let ours: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM contacts
                                WHERE contact_id = ?1 AND local_endpoint_id = ?2)",
                params![contact_id, local],
                |r| r.get(0),
            )?;
            if !ours {
                return Ok(AcceptUndone::Gone);
            }
            let routes: Vec<(String, String)> = {
                let mut stmt = tx.prepare(
                    "SELECT peer_id, endpoint_id FROM contact_routes WHERE contact_id = ?1",
                )?;
                stmt.query_map(params![contact_id], |r| Ok((r.get(0)?, r.get(1)?)))?
                    .collect::<rusqlite::Result<_>>()?
            };
            if routes != [(peer.to_owned(), endpoint.to_owned())] {
                return Ok(AcceptUndone::Withheld);
            }
            tx.execute(
                "DELETE FROM contact_routes WHERE contact_id = ?1",
                params![contact_id],
            )?;
            tx.execute(
                "DELETE FROM contacts WHERE contact_id = ?1",
                params![contact_id],
            )?;
            tx.commit()?;
            Ok(AcceptUndone::Undone)
        })();
        let undone = result.map_err(|e| self.note_store_failure(e))?;
        if undone == AcceptUndone::Undone {
            self.release_done();
        }
        Ok(undone)
    }

    pub(crate) fn set_contact_name(
        &mut self,
        contact_id: &str,
        name: &str,
        at_ms: u64,
    ) -> Result<bool, StoreError> {
        let at = sql_timestamp("at", at_ms)?;
        let keys = NameKeys::of(name);
        let changed = self
            .conn
            .execute(
                "UPDATE contacts SET display_name = ?2, name_key = ?5, shape_key = ?6,
                        compat_shape_key = ?7, name_source = ?3, name_at = ?4, updated_at = ?4
                  WHERE contact_id = ?1 AND local_endpoint_id = ?8",
                params![
                    contact_id,
                    name,
                    ValueSource::Person.as_sql(),
                    at,
                    keys.case,
                    keys.shape,
                    keys.compat_shape,
                    self.identity.as_str()
                ],
            )
            .map_err(StoreError::from)
            .map_err(|e| self.note_store_failure(e))?;
        Ok(changed == 1)
    }

    pub(crate) fn set_contact_photo(
        &mut self,
        contact_id: &str,
        photo: Option<&[u8]>,
        at_ms: u64,
    ) -> Result<bool, StoreError> {
        let at = sql_timestamp("at", at_ms)?;
        let changed = self
            .conn
            .execute(
                "UPDATE contacts SET photo = ?2, photo_source = ?3, photo_at = ?4, updated_at = ?4
                  WHERE contact_id = ?1 AND local_endpoint_id = ?5",
                params![
                    contact_id,
                    photo,
                    ValueSource::Person.as_sql(),
                    at,
                    self.identity.as_str()
                ],
            )
            .map_err(StoreError::from)
            .map_err(|e| self.note_store_failure(e))?;
        Ok(changed == 1)
    }

    pub(crate) fn delete_contact(&mut self, contact_id: &str) -> Result<bool, StoreError> {
        Ok(self.delete_contact_for_undo(contact_id)?.is_some())
    }

    pub(crate) fn delete_contact_for_undo(
        &mut self,
        contact_id: &str,
    ) -> Result<Option<DeletedContact>, StoreError> {
        let local = self.identity.as_str();
        let result = (|| -> Result<Option<DeletedContact>, StoreError> {
            let tx = self.conn.transaction()?;
            // Another identity's contact is not this one's to delete.
            let ours: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM contacts
                                WHERE contact_id = ?1 AND local_endpoint_id = ?2)",
                params![contact_id, local],
                |r| r.get(0),
            )?;
            if !ours {
                return Ok(None);
            }
            let contact = StoredRow::read(&tx, "contacts", "contact_id", contact_id)?;
            let routes = StoredRow::read(&tx, "contact_routes", "contact_id", contact_id)?;
            tx.execute(
                "DELETE FROM contact_routes WHERE contact_id = ?1",
                params![contact_id],
            )?;
            let deleted = tx.execute(
                "DELETE FROM contacts WHERE contact_id = ?1",
                params![contact_id],
            )?;
            tx.commit()?;
            Ok(contact
                .into_iter()
                .next()
                .filter(|_| deleted == 1)
                .map(|contact| DeletedContact {
                    contact_id: contact_id.to_owned(),
                    contact,
                    routes,
                }))
        })();
        let deleted = result.map_err(|e| self.note_store_failure(e))?;
        if deleted.is_some() {
            self.release_done();
        }
        Ok(deleted)
    }

    pub(crate) fn restore_contact(
        &mut self,
        deleted: &DeletedContact,
    ) -> Result<ContactRestored, StoreError> {
        let result = (|| -> Result<ContactRestored, StoreError> {
            let tx = self.conn.transaction()?;
            let exists: Option<i64> = tx
                .query_row(
                    "SELECT 1 FROM contacts WHERE contact_id = ?1",
                    params![deleted.contact_id],
                    |r| r.get(0),
                )
                .optional()?;
            if exists.is_some() {
                return Ok(ContactRestored::Exists);
            }
            for route in &deleted.routes {
                let taken: Option<i64> = tx
                    .query_row(
                        "SELECT 1 FROM contact_routes
                          WHERE local_endpoint_id = ?3 AND peer_id = ?1 AND endpoint_id = ?2",
                        params![
                            route.text("peer_id"),
                            route.text("endpoint_id"),
                            route.text("local_endpoint_id")
                        ],
                        |r| r.get(0),
                    )
                    .optional()?;
                if taken.is_some() {
                    return Ok(ContactRestored::RouteTaken);
                }
            }
            deleted.contact.insert(&tx, "contacts")?;
            for route in &deleted.routes {
                route.insert(&tx, "contact_routes")?;
            }
            tx.commit()?;
            Ok(ContactRestored::Restored)
        })();
        result.map_err(|e| self.note_store_failure(e))
    }

    pub(crate) fn remove_contact_photo(
        &mut self,
        contact_id: &str,
        at_ms: u64,
    ) -> Result<Option<RemovedPhoto>, StoreError> {
        let at = sql_timestamp("at", at_ms)?;
        let local = self.identity.as_str();
        let result = (|| -> Result<Option<RemovedPhoto>, StoreError> {
            let tx = self.conn.transaction()?;
            let before = tx
                .query_row(
                    "SELECT photo, photo_source, photo_at, updated_at FROM contacts
                      WHERE contact_id = ?1 AND local_endpoint_id = ?2 AND photo IS NOT NULL",
                    params![contact_id, local],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
                )
                .optional()?;
            let Some((photo, photo_source, photo_at, updated_at)) = before else {
                return Ok(None);
            };
            tx.execute(
                "UPDATE contacts SET photo = NULL, photo_source = ?2, photo_at = ?3, updated_at = ?3
                  WHERE contact_id = ?1",
                params![contact_id, ValueSource::Person.as_sql(), at],
            )?;
            tx.commit()?;
            Ok(Some(RemovedPhoto {
                contact_id: contact_id.to_owned(),
                photo,
                photo_source,
                photo_at,
                updated_at,
                removed_at: at,
            }))
        })();
        let removed = result.map_err(|e| self.note_store_failure(e))?;
        if removed.is_some() {
            // The removed bytes leave the log as a deleted contact's do
            // (`a_removed_photo_leaves_both_files_before_the_call_returns`);
            // what the Undo needs is the caller's, in memory.
            self.release_done();
        }
        Ok(removed)
    }

    pub(crate) fn restore_contact_photo(
        &mut self,
        removed: &RemovedPhoto,
    ) -> Result<bool, StoreError> {
        let changed = self
            .conn
            .execute(
                "UPDATE contacts SET photo = ?2, photo_source = ?3, photo_at = ?4, updated_at = ?5
                  WHERE contact_id = ?1 AND photo IS NULL AND photo_at = ?6",
                params![
                    removed.contact_id,
                    removed.photo,
                    removed.photo_source,
                    removed.photo_at,
                    removed.updated_at,
                    removed.removed_at
                ],
            )
            .map_err(StoreError::from)
            .map_err(|e| self.note_store_failure(e))?;
        Ok(changed == 1)
    }

    pub(crate) fn delete_route_for_undo(
        &mut self,
        contact_id: &str,
        peer: &TransportIdentity,
        endpoint: &EndpointId,
    ) -> Result<RouteRemoved, StoreError> {
        let local = self.identity.as_str();
        let result = (|| -> Result<RouteRemoved, StoreError> {
            let tx = self.conn.transaction()?;
            let routes: i64 = tx.query_row(
                "SELECT COUNT(*) FROM contact_routes WHERE contact_id = ?1",
                params![contact_id],
                |r| r.get(0),
            )?;
            let row = {
                let mut stmt = tx.prepare(
                    "SELECT * FROM contact_routes
                      WHERE contact_id = ?1 AND local_endpoint_id = ?4
                        AND peer_id = ?2 AND endpoint_id = ?3",
                )?;
                let columns: Vec<String> = stmt.column_names().map(str::to_owned).collect();
                stmt.query_row(
                    params![contact_id, peer.as_str(), endpoint.as_str(), local],
                    |row| {
                        (0..columns.len())
                            .map(|i| row.get::<_, rusqlite::types::Value>(i))
                            .collect::<rusqlite::Result<Vec<_>>>()
                    },
                )
                .optional()?
                .map(|values| StoredRow { columns, values })
            };
            let Some(row) = row else {
                return Ok(RouteRemoved::NoSuchRoute);
            };
            if routes <= 1 {
                return Ok(RouteRemoved::LastRoute);
            }
            tx.execute(
                "DELETE FROM contact_routes
                  WHERE contact_id = ?1 AND peer_id = ?2 AND endpoint_id = ?3",
                params![contact_id, peer.as_str(), endpoint.as_str()],
            )?;
            tx.commit()?;
            Ok(RouteRemoved::Removed(RemovedRoute {
                contact_id: contact_id.to_owned(),
                row,
            }))
        })();
        let removed = result.map_err(|e| self.note_store_failure(e))?;
        if matches!(removed, RouteRemoved::Removed(_)) {
            self.release_done();
        }
        Ok(removed)
    }

    pub(crate) fn restore_route(
        &mut self,
        removed: &RemovedRoute,
    ) -> Result<RouteRestored, StoreError> {
        let result = (|| -> Result<RouteRestored, StoreError> {
            let tx = self.conn.transaction()?;
            let local = removed.row.text("local_endpoint_id");
            let peer = removed.row.text("peer_id");
            // Each answer is checked before the insert, so a refusal is a
            // typed answer and never a constraint's error on a healthy
            // store (held by
            // `a_removed_routes_undo_is_refused_once_it_is_under_another_contact`,
            // `a_removed_routes_undo_is_refused_once_its_contact_is_deleted`
            // and
            // `a_removed_routes_undo_is_refused_once_its_contact_holds_a_route_of_that_peer`).
            let contact: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM contacts
                                WHERE contact_id = ?1 AND local_endpoint_id = ?2)",
                params![removed.contact_id, local],
                |r| r.get(0),
            )?;
            if !contact {
                return Ok(RouteRestored::ContactGone);
            }
            let taken: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM contact_routes
                                WHERE local_endpoint_id = ?1 AND peer_id = ?2 AND endpoint_id = ?3)",
                params![local, peer, removed.row.text("endpoint_id")],
                |r| r.get(0),
            )?;
            if taken {
                return Ok(RouteRestored::RouteTaken);
            }
            let held: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM contact_routes
                                WHERE contact_id = ?1 AND peer_id = ?2)",
                params![removed.contact_id, peer],
                |r| r.get(0),
            )?;
            if held {
                return Ok(RouteRestored::PeerHeld);
            }
            removed.row.insert(&tx, "contact_routes")?;
            tx.commit()?;
            Ok(RouteRestored::Restored)
        })();
        result.map_err(|e| self.note_store_failure(e))
    }

    pub(crate) fn move_route(
        &mut self,
        source: &str,
        peer: &TransportIdentity,
        endpoint: &EndpointId,
        target: &str,
        said_last: Option<bool>,
    ) -> Result<RouteMoved, StoreError> {
        let local = self.identity.as_str();
        let result = (|| -> Result<RouteMoved, StoreError> {
            let tx = self.conn.transaction()?;
            // Each refusal is checked before the write, so it is a typed
            // answer and never a constraint's error on a healthy store
            // (held by `a_move_is_refused_and_writes_nothing`).
            if source == target {
                return Ok(RouteMoved::SameContact);
            }
            let held: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM contact_routes
                                WHERE contact_id = ?1 AND local_endpoint_id = ?2
                                  AND peer_id = ?3 AND endpoint_id = ?4)",
                params![source, local, peer.as_str(), endpoint.as_str()],
                |r| r.get(0),
            )?;
            if !held {
                return Ok(RouteMoved::NoSuchRoute);
            }
            let target_ours: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM contacts
                                WHERE contact_id = ?1 AND local_endpoint_id = ?2)",
                params![target, local],
                |r| r.get(0),
            )?;
            if !target_ours {
                return Ok(RouteMoved::NoSuchTarget);
            }
            let peer_held: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM contact_routes
                                WHERE contact_id = ?1 AND peer_id = ?2)",
                params![target, peer.as_str()],
                |r| r.get(0),
            )?;
            if peer_held {
                return Ok(RouteMoved::PeerHeld);
            }
            let routes: i64 = tx.query_row(
                "SELECT COUNT(*) FROM contact_routes WHERE contact_id = ?1",
                params![source],
                |r| r.get(0),
            )?;
            let last = routes == 1;
            if said_last.is_some_and(|said| said != last) {
                return Ok(RouteMoved::LastChanged);
            }
            let source_row = if last {
                StoredRow::read(&tx, "contacts", "contact_id", source)?
                    .into_iter()
                    .next()
            } else {
                None
            };
            // The route moves first: deleting a source that still held it
            // would take it with the cascade.
            tx.execute(
                "UPDATE contact_routes SET contact_id = ?5
                  WHERE contact_id = ?1 AND local_endpoint_id = ?2
                    AND peer_id = ?3 AND endpoint_id = ?4",
                params![source, local, peer.as_str(), endpoint.as_str(), target],
            )?;
            if last {
                tx.execute(
                    "DELETE FROM contacts WHERE contact_id = ?1 AND local_endpoint_id = ?2",
                    params![source, local],
                )?;
            }
            tx.commit()?;
            Ok(RouteMoved::Moved(MovedRoute {
                source: source.to_owned(),
                target: target.to_owned(),
                local: local.to_owned(),
                peer: peer.as_str().to_owned(),
                endpoint: endpoint.as_str().to_owned(),
                deleted_source: source_row,
            }))
        })();
        let moved = result.map_err(|e| self.note_store_failure(e))?;
        if matches!(&moved, RouteMoved::Moved(m) if m.source_deleted()) {
            // The deleted source's name and photo leave the log as a
            // deleted contact's do.
            self.release_done();
        }
        Ok(moved)
    }

    pub(crate) fn undo_move(&mut self, moved: &MovedRoute) -> Result<MoveUndone, StoreError> {
        let result = (|| -> Result<MoveUndone, StoreError> {
            let tx = self.conn.transaction()?;
            let MovedRoute {
                source,
                target,
                local,
                peer,
                endpoint,
                deleted_source,
            } = moved;
            let at_target: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM contact_routes
                                WHERE contact_id = ?1 AND local_endpoint_id = ?2
                                  AND peer_id = ?3 AND endpoint_id = ?4)",
                params![target, local, peer, endpoint],
                |r| r.get(0),
            )?;
            if !at_target {
                return Ok(MoveUndone::RouteGone);
            }
            let target_routes: i64 = tx.query_row(
                "SELECT COUNT(*) FROM contact_routes WHERE contact_id = ?1",
                params![target],
                |r| r.get(0),
            )?;
            if target_routes <= 1 {
                return Ok(MoveUndone::TargetLeftEmpty);
            }
            let source_exists: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM contacts WHERE contact_id = ?1)",
                params![source],
                |r| r.get(0),
            )?;
            if let Some(row) = deleted_source {
                if source_exists {
                    return Ok(MoveUndone::Exists);
                }
                row.insert(&tx, "contacts")?;
            } else {
                let ours: bool = tx.query_row(
                    "SELECT EXISTS(SELECT 1 FROM contacts
                                    WHERE contact_id = ?1 AND local_endpoint_id = ?2)",
                    params![source, local],
                    |r| r.get(0),
                )?;
                if !ours {
                    return Ok(MoveUndone::SourceGone);
                }
                let peer_held: bool = tx.query_row(
                    "SELECT EXISTS(SELECT 1 FROM contact_routes
                                    WHERE contact_id = ?1 AND peer_id = ?2)",
                    params![source, peer],
                    |r| r.get(0),
                )?;
                if peer_held {
                    return Ok(MoveUndone::PeerHeld);
                }
            }
            tx.execute(
                "UPDATE contact_routes SET contact_id = ?1
                  WHERE contact_id = ?2 AND local_endpoint_id = ?3
                    AND peer_id = ?4 AND endpoint_id = ?5",
                params![source, target, local, peer, endpoint],
            )?;
            tx.commit()?;
            Ok(MoveUndone::Restored)
        })();
        result.map_err(|e| self.note_store_failure(e))
    }

    pub(crate) fn mark_card_shared(
        &mut self,
        peer: &TransportIdentity,
        endpoint: &EndpointId,
        at_ms: u64,
    ) -> Result<(), StoreError> {
        let at = sql_timestamp("at", at_ms)?;
        let identity = self.identity.as_str().to_owned();
        let marked = (|| -> Result<(), rusqlite::Error> {
            let tx = self.conn.transaction()?;
            tx.execute(
                "INSERT INTO conversation_index
                     (conversation_id, local_endpoint_id, peer_id, endpoint_id, card_shared_at)
                 VALUES (?1, ?5, ?2, ?3, ?4)
                 ON CONFLICT(local_endpoint_id, conversation_id)
                 DO UPDATE SET card_shared_at = excluded.card_shared_at",
                params![
                    direct_conversation_id(peer, endpoint),
                    peer.as_str(),
                    endpoint.as_str(),
                    at,
                    identity
                ],
            )?;
            // The card shared on a route of the share-again list ends that
            // row, in the same transaction (STATE.md's replacement
            // paragraph; `sharing_the_card_on_a_listed_route_takes_that_row_alone`).
            tx.execute(
                "DELETE FROM share_again
                  WHERE local_endpoint_id = ?1 AND peer_id = ?2 AND endpoint_id = ?3",
                params![identity, peer.as_str(), endpoint.as_str()],
            )?;
            tx.commit()
        })();
        marked
            .map_err(StoreError::from)
            .map_err(|e| self.note_store_failure(e))?;
        Ok(())
    }

    pub(crate) fn card_ever_shared(&self) -> Result<bool, StoreError> {
        Ok(self.conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM conversation_index
                            WHERE local_endpoint_id = ?1 AND card_shared_at IS NOT NULL)",
            params![self.identity.as_str()],
            |r| r.get(0),
        )?)
    }

    pub(crate) fn cards_shared(
        &self,
    ) -> Result<Vec<(TransportIdentity, EndpointId, u64)>, StoreError> {
        let rows: Vec<(String, String, i64)> = self
            .conn
            .prepare(
                "SELECT peer_id, endpoint_id, card_shared_at FROM conversation_index
                  WHERE local_endpoint_id = ?1 AND card_shared_at IS NOT NULL
                  ORDER BY card_shared_at DESC, conversation_id",
            )?
            .query_map(params![self.identity.as_str()], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?))
            })?
            .collect::<Result<_, _>>()?;
        rows.into_iter()
            .map(|(peer, endpoint, at)| {
                Ok((
                    TransportIdentity::parse(&peer)
                        .map_err(|_| StoreError::Corrupt("a shared card's peer".to_owned()))?,
                    EndpointId::parse_derived(&endpoint)
                        .map_err(|_| StoreError::Corrupt("a shared card's endpoint".to_owned()))?,
                    stored_ms("card_shared_at", at)?,
                ))
            })
            .collect()
    }

    pub(crate) fn card_shared_at(
        &self,
        peer: &TransportIdentity,
        endpoint: &EndpointId,
    ) -> Result<Option<u64>, StoreError> {
        let at: Option<Option<i64>> = self
            .conn
            .query_row(
                "SELECT card_shared_at FROM conversation_index
                  WHERE local_endpoint_id = ?2 AND conversation_id = ?1",
                params![
                    direct_conversation_id(peer, endpoint),
                    self.identity.as_str()
                ],
                |r| r.get(0),
            )
            .optional()?;
        at.flatten()
            .map(|t| stored_ms("card_shared_at", t))
            .transpose()
    }

    pub(crate) fn own_card(&self, endpoint: &EndpointId) -> Result<Option<OwnCard>, StoreError> {
        Ok(self
            .conn
            .query_row(
                "SELECT name, surname, photo, person_saved FROM own_cards WHERE endpoint_id = ?1",
                params![endpoint.as_str()],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, Option<String>>(1)?,
                        r.get::<_, Option<Vec<u8>>>(2)?,
                        r.get::<_, bool>(3)?,
                    ))
                },
            )
            .optional()?
            .map(|(name, surname, photo, person_saved)| OwnCard {
                endpoint: endpoint.clone(),
                name,
                surname,
                photo,
                person_saved,
            }))
    }

    pub(crate) fn own_card_created_at(
        &self,
        endpoint: &EndpointId,
    ) -> Result<Option<u64>, StoreError> {
        self.conn
            .query_row(
                "SELECT created_at FROM own_cards WHERE endpoint_id = ?1",
                params![endpoint.as_str()],
                |r| r.get::<_, i64>(0),
            )
            .optional()?
            .map(|t| stored_ms("created_at", t))
            .transpose()
    }

    pub(crate) fn set_own_card(&mut self, card: &OwnCard, at_ms: u64) -> Result<(), StoreError> {
        let at = sql_timestamp("at", at_ms)?;
        self.conn
            .execute(
                "INSERT INTO own_cards
                    (endpoint_id, name, surname, photo, created_at, updated_at, person_saved)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?5, ?6)
                 ON CONFLICT(endpoint_id) DO UPDATE SET
                    name = excluded.name, surname = excluded.surname, photo = excluded.photo,
                    updated_at = excluded.updated_at,
                    person_saved = MAX(person_saved, excluded.person_saved)",
                params![
                    card.endpoint.as_str(),
                    card.name,
                    card.surname,
                    card.photo,
                    at,
                    card.person_saved
                ],
            )
            .map_err(StoreError::from)
            .map_err(|e| self.note_store_failure(e))?;
        Ok(())
    }

    pub(crate) fn ensure_own_card(
        &mut self,
        endpoint: &EndpointId,
        at_ms: u64,
    ) -> Result<OwnCard, StoreError> {
        if let Some(card) = self.own_card(endpoint)? {
            return Ok(card);
        }
        let card = OwnCard {
            endpoint: endpoint.clone(),
            name: endpoint.as_str().to_owned(),
            surname: None,
            photo: None,
            person_saved: false,
        };
        self.set_own_card(&card, at_ms)?;
        Ok(card)
    }
}

#[cfg(test)]
mod tests {
    use super::{
        AcceptedCard, HumanStore, KEY_MATCHES, NAME_KEY_VERSION, NameKeys, SAME_NAME, SHARES_NODE,
        name_key,
    };
    use interweave_transport_api::{EndpointId, TransportIdentity};

    /// Peer `n`: an Ed25519 `PeerId` over the key bytes `[n; 32]`, the
    /// identity multihash of its protobuf public key in base58btc.
    fn peer(n: u8) -> TransportIdentity {
        const ALPHABET: &[u8] = b"123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz";
        let mut bytes = vec![0x00, 0x24, 0x08, 0x01, 0x12, 0x20];
        bytes.extend([n; 32]);
        let mut digits: Vec<u8> = Vec::new();
        for byte in &bytes {
            let mut carry = u32::from(*byte);
            for digit in &mut digits {
                carry += u32::from(*digit) << 8;
                *digit = u8::try_from(carry % 58).expect("a digit");
                carry /= 58;
            }
            while carry > 0 {
                digits.push(u8::try_from(carry % 58).expect("a digit"));
                carry /= 58;
            }
        }
        let zeros = bytes.iter().take_while(|b| **b == 0).count();
        let text: String = std::iter::repeat_n('1', zeros)
            .chain(
                digits
                    .iter()
                    .rev()
                    .map(|d| char::from(ALPHABET[usize::from(*d)])),
            )
            .collect();
        TransportIdentity::parse(text).expect("a PeerId")
    }

    fn card<'a>(
        peer: &'a TransportIdentity,
        endpoint: &'a EndpointId,
        name: &'a str,
    ) -> AcceptedCard<'a> {
        AcceptedCard {
            peer,
            endpoint,
            name,
            surname: None,
            identity_key: [7; 32],
            photo: None,
        }
    }

    /// The three name keys' output, pinned: stored keys are compared with
    /// keys computed now, so an output that moves -- a Unicode update in a
    /// dependency -- must move [`NAME_KEY_VERSION`] with it, and the open
    /// recomputes every key. When this fails, bump the version and the
    /// pins together. The case key's pins are version 1's, unchanged.
    /// Mutations: the case folding dropped from either key; the shape
    /// key's second skeleton dropped.
    #[test]
    fn the_name_keys_are_pinned() {
        assert_eq!(NAME_KEY_VERSION, "2", "the pins below are version 2's");
        for (name, key) in [
            ("Ada", "ada"),
            ("  Ada   Lovelace ", "ada lovelace"),
            ("\u{ff21}da", "ada"),
            ("\u{410}da", "ada"),
            ("ADA", "ada"),
            ("Stra\u{df}e", "strasse"),
            ("\u{fb01}le", "file"),
            ("Ada\u{a0}L", "ada l"),
            ("\u{1c4}emal", "dz\u{306}ernal"),
            ("\u{130}stanbul", "i\u{307}stanbul"),
            ("\u{3a9}mega", "\u{3c9}rnega"),
            ("\u{1fbc}", "ai"),
            ("m", "rn"),
            ("0O", "Oo"),
            ("\u{661}\u{662}\u{663}", "l\u{662}\u{663}"),
        ] {
            assert_eq!(name_key(name), key, "{name:?}");
            assert_eq!(NameKeys::of(name).case, key, "{name:?}: the column's key");
        }
        for (name, shape, compat) in [
            ("ADA", "ada", "ada"),
            ("\u{130}stanbul", "l\u{307}stanbul", "l\u{307}stanbul"),
            ("\u{1fbc}", "a\u{328}", "a\u{328}"),
            ("0O", "oo", "oo"),
            ("Ian", "lan", "lan"),
            ("\u{392}ob", "bob", "bob"),
            ("Al\u{17f}ie", "alfie", "alsie"),
            ("J\u{ff10}hn", "j\u{ff10}hn", "john"),
        ] {
            let keys = NameKeys::of(name);
            assert_eq!(keys.shape, shape, "{name:?}: the shape key");
            assert_eq!(
                keys.compat_shape, compat,
                "{name:?}: the compatibility shape key"
            );
        }
    }

    /// A card's standing loads no whole contact but the one Accept would
    /// update, however many contacts there are: the rest are read by name
    /// (schema v10), so K unread cards cost K standings of a few indexed
    /// reads, not K x C contacts decoded with their photos. Mutation: the
    /// standing reading `contacts()` again.
    #[test]
    fn a_cards_standing_reads_no_contact_but_the_one_it_updates() {
        let mut store = HumanStore::open_in_memory(
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            crate::StoreOptions::default(),
        )
        .expect("store");
        let human = interweave_test_support::endpoint_keys::endpoint_id("human");
        let peers: Vec<TransportIdentity> = (0..40).map(peer).collect();
        for (n, peer) in peers.iter().enumerate() {
            store
                .accept_card(&card(peer, &human, &format!("Contact {n}")), 10)
                .expect("a contact");
        }
        // An update of one of them, and a card from a stranger.
        for (peer, expected) in [(&peers[3], 1), (&peers[39], 1)] {
            store.lock().contact_loads.set(0);
            let standing = store
                .card_standing(&card(peer, &human, "Contact 1"))
                .expect("standing");
            assert!(standing.updates.is_some(), "control: an update");
            assert_eq!(standing.same_name.len(), 1, "control: the same name, read");
            assert_eq!(
                store.lock().contact_loads.get(),
                expected,
                "the updated contact alone"
            );
        }
        let stranger = peer(200);
        store.lock().contact_loads.set(0);
        let standing = store
            .card_standing(&card(&stranger, &human, "Contact 1"))
            .expect("standing");
        assert!(standing.updates.is_none());
        assert_eq!(
            store.lock().contact_loads.get(),
            0,
            "no contact loaded at all"
        );
    }

    /// Each standing read is planned on its indexes, never a scan of the
    /// contacts: the same-name read on all three name-key indexes, one
    /// equality each (schema v12), each led by the identity since v14.
    /// Mutations: the name-key index dropped from migration 14; the
    /// shape-key index from it; the same-name read's identity term dropped
    /// from one arm.
    #[test]
    fn the_standing_reads_use_their_indexes() {
        let store = HumanStore::open_in_memory(
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            crate::StoreOptions::default(),
        )
        .expect("store");
        for (sql, index, params) in [
            (SHARES_NODE, "sqlite_autoindex_contact_routes_1 ", 3),
            (SAME_NAME, "contacts_by_name_key ", 6),
            (SAME_NAME, "contacts_by_shape_key ", 6),
            (SAME_NAME, "contacts_by_compat_shape_key ", 6),
            (KEY_MATCHES, "contact_routes_by_key ", 4),
        ] {
            let values = ["x", "y", "z", "u", "v", "w"];
            let plan: Vec<String> = store
                .lock()
                .conn
                .prepare(&format!("EXPLAIN QUERY PLAN {sql}"))
                .expect("plan")
                .query_map(rusqlite::params_from_iter(&values[..params]), |r| {
                    r.get::<_, String>(3)
                })
                .expect("rows")
                .collect::<Result<_, _>>()
                .expect("plan rows");
            assert!(
                plan.iter().any(|step| step.contains(index)),
                "{index} not used: {plan:?}"
            );
            assert!(
                !plan
                    .iter()
                    .any(|step| step.starts_with("SCAN c") || step == "SCAN contacts"),
                "a scan of the contacts: {plan:?}"
            );
        }
    }

    /// Every statement of this file that writes a contact's display name
    /// writes its three name keys too (schemas v10 and v12): a key left
    /// behind by a rename makes the same-name standing compare against a
    /// name the contact no longer has. Read from the source, so a writer
    /// added later is held as well; `every_writer_of_a_name_keeps_its_name_keys`
    /// holds the values. Mutation: one writer without `shape_key`.
    #[test]
    fn every_statement_writing_a_display_name_writes_its_name_keys() {
        let source = include_str!("contacts.rs");
        // Built here, so this test's own text does not match itself.
        let writes = [
            ["INSERT INTO ", "contacts ("].concat(),
            ["UPDATE contacts SET ", "display_name"].concat(),
        ];
        let statements: Vec<&str> = source
            .split('"')
            .skip(1)
            .step_by(2)
            .filter(|literal| writes.iter().any(|w| literal.contains(w.as_str())))
            .collect();
        assert!(statements.len() >= 4, "control: the writers are found");
        for statement in statements {
            // Whole column names: `compat_shape_key` holds `shape_key`.
            let words: Vec<&str> = statement
                .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                .collect();
            for key in ["name_key", "shape_key", "compat_shape_key"] {
                assert!(
                    words.contains(&key),
                    "writes a display name without its {key}: {statement}"
                );
            }
        }
    }
}
