// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! Move's picker and its confirmation (design/2026-11-04-identities.md
//! section 10, design/2026-10-21-contact-cards.md section 6.3), held by
//! the model: a snapshot of the contacts taken as the picker opens, so the
//! picker's rows and the confirmation's sentence stay what they showed
//! whatever the contacts do meanwhile, and the store decides at Move
//! whether what the confirmation said still holds (`Intent::MoveRoute`,
//! whose `said_last` is what the person was told).

use interweave_transport_api::{EndpointId, TransportIdentity};

use super::{Intent, UiModel};
use crate::labels::{UiText, fill, isolated, placeholder_en, short_peer};
use crate::{ContactView, Said};

/// What the person did with Move's picker or confirmation, judged by
/// [`UiModel::move_input`] against the dialog it names: an input for a
/// dialog that has gone does nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MoveInput {
    /// Move to another contact, chosen in a route's menu: the picker opens
    /// on that route.
    Open {
        /// The contact the route is under.
        source: String,
        /// The route's `PeerId`.
        peer: TransportIdentity,
        /// The route's `EndpointId`.
        endpoint: EndpointId,
    },
    /// A picker row chosen, by its place among the picker's rows, which do
    /// not change while it shows: the confirmation replaces the picker.
    Choose {
        /// The dialog's id ([`MoveDialog::id`]).
        dialog: u64,
        /// The row's place.
        row: usize,
    },
    /// Cancel, Escape or Back, in the picker or in the confirmation: the
    /// Move ends with nothing changed.
    Cancel {
        /// The dialog's id.
        dialog: u64,
    },
    /// The confirmation's Move.
    Move {
        /// The dialog's id.
        dialog: u64,
    },
}

/// One of the picker's rows: a contact as it was when the picker opened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MoveRow {
    /// The contact, whole, for its avatar and its id.
    pub contact: ContactView,
    /// Its title as the Contacts list's own-row rule gives it (cards
    /// section 6.1): the name, isolated, with the short `PeerId` of its
    /// first route beside it when another contact has the same name.
    pub title: String,
    /// How many routes it holds: `ContactRoutes` shows under the title
    /// from two.
    pub routes: usize,
}

/// The confirmation, once a row was chosen: its words, filled when it
/// opened and kept while it shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MoveConfirmation {
    /// The chosen row's place among the picker's rows.
    pub target: usize,
    /// `MoveRouteConfirm`, or its "As" form with two or more identities
    /// held.
    pub sentence: Said,
    /// `MoveRouteLast`, when the route was the source's only one as the
    /// picker opened.
    pub last: Option<Said>,
    /// Move was pressed: the dialog stays, inert, until the facade side
    /// answers.
    pub pressed: bool,
}

/// Move's dialog: the picker, or the confirmation that replaced it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MoveDialog {
    /// Its id, new at each opening of the picker: a view keys its first
    /// focus by it, and an input names it.
    pub id: u64,
    /// The contact the route is under.
    pub source: String,
    /// The route's `PeerId`.
    pub peer: TransportIdentity,
    /// The route's `EndpointId`.
    pub endpoint: EndpointId,
    /// The eligible contacts as the picker opened, in the Contacts list's
    /// order: every other contact that held no route of `peer`.
    pub rows: Vec<MoveRow>,
    /// Whether a contact was left out for holding a route of `peer`:
    /// `MoveRouteNoneSameDevice` stands under the title.
    pub left_out: bool,
    /// The confirmation, once a row was chosen.
    pub confirmation: Option<MoveConfirmation>,
    /// The source's name and whether the route was its only one, as the
    /// picker opened: the sentence's, and what Move says was told.
    source_name: String,
    last: bool,
}

impl MoveDialog {
    /// The route's `PeerId` in full, as the confirmation shows it under
    /// its sentence (contact-cards section 6.3).
    #[must_use]
    pub fn full_peer(&self) -> &str {
        self.peer.as_str()
    }

    /// The intent Move raises: the route, the chosen contact, and what
    /// the sentence said of the source's deletion.
    fn intent(&self, target: usize) -> Option<Intent> {
        let to = self.rows.get(target)?;
        Some(Intent::MoveRoute {
            source: self.source.clone(),
            peer: self.peer.clone(),
            endpoint: self.endpoint.clone(),
            target: to.contact.contact_id.clone(),
            said_last: Some(self.last),
        })
    }
}

/// The dialog the model holds, and the last id given.
#[derive(Debug, Clone, Default)]
pub(super) struct Moving {
    // Boxed: a root holds the model inline in every future it awaits.
    dialog: Option<Box<MoveDialog>>,
    seq: u64,
}

impl UiModel {
    /// Move's dialog, while it shows.
    #[must_use]
    pub fn move_dialog(&self) -> Option<&MoveDialog> {
        self.moving.dialog.as_deref()
    }

    /// Whether Move to another contact is offered on a route of
    /// `contact_id` on `peer` (contact-cards section 6.3): while another
    /// contact of the identity in front holds no route of `peer`
    /// (`move_is_offered_only_while_another_contact_holds_no_route_of_the_peer`).
    pub(super) fn move_offered(&self, contact_id: &str, peer: &TransportIdentity) -> bool {
        self.contacts()
            .iter()
            .any(|c| c.contact_id != contact_id && c.routes.iter().all(|r| &r.peer != peer))
    }

    /// Whether `intent`, a `MoveRoute` the person's confirmation raised
    /// (`said_last` given), is the one the confirmation showing now says:
    /// the root issues it then and at no other time, whatever the
    /// contacts became since, since the store is what decides at Move
    /// (`move_is_offered_only_while_another_contact_holds_no_route_of_the_peer`,
    /// its last assertion;
    /// `the_picker_and_confirmation_keep_what_they_showed_when_contacts_change`).
    pub(super) fn move_confirmed(&self, intent: &Intent) -> bool {
        self.moving.dialog.as_ref().is_some_and(|d| {
            d.confirmation
                .as_ref()
                .and_then(|c| d.intent(c.target))
                .as_ref()
                == Some(intent)
        })
    }

    /// What the person did with Move's picker or confirmation: the
    /// intent to carry out, if any -- Move's, once, as it is pressed.
    pub fn move_input(&mut self, input: MoveInput) -> Vec<Intent> {
        match input {
            MoveInput::Open {
                source,
                peer,
                endpoint,
            } => {
                if self.moving.dialog.is_none()
                    && self.route_actions(&source, &peer, &endpoint).move_
                {
                    self.open_picker(source, peer, endpoint);
                }
                Vec::new()
            }
            MoveInput::Choose { dialog, row } => {
                let identity_held = self.identities.naming_front(UiText::MoveRouteConfirmAs);
                if let Some(d) = self.moving.dialog.as_mut().filter(|d| d.id == dialog)
                    && d.confirmation.is_none()
                    && let Some(to) = d.rows.get(row)
                {
                    let sentence = identity_held
                        .unwrap_or_else(|| Said::of(UiText::MoveRouteConfirm))
                        .with("name", isolated(&d.source_name))
                        .with("other", isolated(&to.contact.name))
                        .with("peer", short_peer(d.peer.as_str()));
                    let last = d.last.then(|| {
                        Said::of(UiText::MoveRouteLast).with("name", isolated(&d.source_name))
                    });
                    d.confirmation = Some(MoveConfirmation {
                        target: row,
                        sentence,
                        last,
                        pressed: false,
                    });
                }
                Vec::new()
            }
            MoveInput::Cancel { dialog } => {
                if let Some(d) = self.moving.dialog.take_if(|d| d.id == dialog) {
                    // F33, judged on the contacts as they are now.
                    let focus = self.route_unchanged_focus(&d.source, &d.peer, &d.endpoint);
                    self.set_focus_outcome(focus);
                }
                Vec::new()
            }
            MoveInput::Move { dialog } => {
                let Some(d) = self.moving.dialog.as_mut().filter(|d| d.id == dialog) else {
                    return Vec::new();
                };
                let Some(c) = d.confirmation.as_mut().filter(|c| !c.pressed) else {
                    return Vec::new();
                };
                c.pressed = true;
                let target = c.target;
                d.intent(target).into_iter().collect()
            }
        }
    }

    /// The facade side answered a Move of this route -- moved, not moved,
    /// or refused by the store: its dialog closes, whichever answer.
    pub(super) fn move_answered(
        &mut self,
        source: &str,
        peer: &TransportIdentity,
        endpoint: &EndpointId,
    ) {
        let _ = self
            .moving
            .dialog
            .take_if(|d| d.source == source && &d.peer == peer && &d.endpoint == endpoint);
    }

    /// The picker opens on the route: the eligible contacts as they are
    /// now, in the list's order, and what the confirmation will say.
    fn open_picker(&mut self, source: String, peer: TransportIdentity, endpoint: EndpointId) {
        let Some(from) = self.contact(&source) else {
            return;
        };
        let source_name = from.name.clone();
        let last = from.routes.len() == 1;
        let mut left_out = false;
        let mut rows = Vec::new();
        for c in self.contacts().iter().filter(|c| c.contact_id != source) {
            if c.routes.iter().any(|r| r.peer == peer) {
                left_out = true;
                continue;
            }
            rows.push(MoveRow {
                title: self.row_title(c),
                routes: c.routes.len(),
                contact: c.clone(),
            });
        }
        self.moving.seq += 1;
        self.moving.dialog = Some(Box::new(MoveDialog {
            id: self.moving.seq,
            source,
            peer,
            endpoint,
            rows,
            left_out,
            confirmation: None,
            source_name,
            last,
        }));
    }

    /// A contact's own row's title (contact-cards section 6.1): its name,
    /// isolated; with `ContactTitle`'s short `PeerId` of its first route in
    /// the list's order when another contact has the same name. The
    /// same-`PeerId` twin's route mark is not built (architect-cto's ruling
    /// of 2026-12-08 on the Move plan's Q1), as for titles elsewhere.
    fn row_title(&self, c: &ContactView) -> String {
        let name = isolated(&c.name);
        let first = c.routes.iter().min_by(|a, b| {
            (a.peer.as_str(), a.endpoint.as_str()).cmp(&(b.peer.as_str(), b.endpoint.as_str()))
        });
        match first {
            Some(r) if self.cards.name_is_shared(&c.contact_id, &c.name) => fill(
                placeholder_en::text(UiText::ContactTitle),
                &[("name", &name), ("peer", &short_peer(r.peer.as_str()))],
            ),
            _ => name,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Confirmation, FocusTarget, RouteView};
    use interweave_test_support::endpoint_keys::endpoint_id;

    const P: &str = "12D3KooWDpJ7As7BWAwRMfu1VU2WCqNjvq387JEYKDBj4kx6nXTN";
    const Q: &str = "12D3KooWK99VoVxNE7XzyBwXEzW7xhK7Gpv85r9F3V3fyKSUKPH5";
    const R: &str = "12D3KooWAkJJFJbqnb5JovQcRRUpVTqX2o8v2P3tg9wHSpnZmYjp";
    const S: &str = "12D3KooW9tHTtS3inCZiYykw4u5G4frbjVFqhkmJX12gSNCVeH3e";

    fn peer(s: &str) -> TransportIdentity {
        TransportIdentity::parse(s).expect("a PeerId")
    }

    fn human() -> EndpointId {
        endpoint_id("human")
    }

    fn contact(id: &str, name: &str, peers: &[&str]) -> ContactView {
        ContactView {
            contact_id: id.to_owned(),
            name: name.to_owned(),
            name_from_card: true,
            name_at: None,
            photo_from_card: None,
            photo_at: None,
            photo: None,
            routes: peers
                .iter()
                .map(|p| RouteView {
                    peer: peer(p),
                    endpoint: human(),
                    fingerprint: None,
                })
                .collect(),
        }
    }

    fn open(model: &mut UiModel, source: &str, p: &str) -> u64 {
        assert!(
            model
                .move_input(MoveInput::Open {
                    source: source.to_owned(),
                    peer: peer(p),
                    endpoint: human(),
                })
                .is_empty()
        );
        model.move_dialog().expect("the picker").id
    }

    fn ids(model: &UiModel) -> Vec<String> {
        model
            .move_dialog()
            .expect("shown")
            .rows
            .iter()
            .map(|r| r.contact.contact_id.clone())
            .collect()
    }

    fn marked(name: &str, p: &str) -> String {
        fill(
            placeholder_en::text(UiText::ContactTitle),
            &[("name", &isolated(name)), ("peer", &short_peer(p))],
        )
    }

    /// Contact-cards section 6.3 and the carried item (a): Move is offered
    /// on a route, and `MoveRoute` from the command line, only while
    /// another contact holds no route of its `PeerId`. Mutation:
    /// `move_offered` asking for another contact alone (the third
    /// contact, which holds Q, then offers it).
    #[test]
    fn move_is_offered_only_while_another_contact_holds_no_route_of_the_peer() {
        let mut model = UiModel::new();
        model.contacts_listed(vec![contact("c1", "Ada", &[Q])]);
        assert!(
            !model.route_actions("c1", &peer(Q), &human()).move_,
            "alone"
        );
        model.contacts_listed(vec![contact("c1", "Ada", &[Q]), contact("c2", "Bea", &[Q])]);
        assert!(
            !model.route_actions("c1", &peer(Q), &human()).move_,
            "the only other holds Q"
        );
        let to = |target: &str, said_last: Option<bool>| Intent::MoveRoute {
            source: "c1".to_owned(),
            peer: peer(Q),
            endpoint: human(),
            target: target.to_owned(),
            said_last,
        };
        assert!(
            !model.offers(&to("c2", None)),
            "the command line's, refused"
        );
        model.contacts_listed(vec![
            contact("c1", "Ada", &[Q]),
            contact("c2", "Bea", &[Q]),
            contact("c3", "Cee", &[R]),
        ]);
        assert!(model.route_actions("c1", &peer(Q), &human()).move_);
        assert!(model.offers(&to("c3", None)));
        assert!(
            !model.offers(&to("c2", None)),
            "never to a contact holding Q"
        );
        assert!(
            !model.offers(&to("c3", Some(true))),
            "a confirmation's, while none shows"
        );
    }

    /// Identities section 10 and acceptance 18: the picker lists every
    /// other contact holding no route of the `PeerId`, in the list's
    /// order, each titled as the list's own row with `ContactRoutes`'
    /// count; one holding a route of it is left out and said so. Two of
    /// one name on two `PeerIds` read `{name} ({peer})` with their own
    /// first route's. Mutation: rows filtered by route instead of
    /// `PeerId` (Dee, on Q from another endpoint, listed).
    #[test]
    fn the_picker_lists_the_contacts_holding_no_route_of_that_peer_in_the_lists_order() {
        let mut model = UiModel::new();
        let mut dee = contact("c4", "Dee", &[]);
        dee.routes.push(RouteView {
            peer: peer(Q),
            endpoint: endpoint_id("other"),
            fingerprint: None,
        });
        model.contacts_listed(vec![
            contact("c1", "Bea", &[Q]),
            contact("c2", "Ana", &[R, S]),
            contact("c3", "Ana", &[P]),
            dee,
        ]);
        open(&mut model, "c1", Q);
        let d = model.move_dialog().expect("shown");
        assert_eq!(
            ids(&model),
            ["c2", "c3"],
            "Ana twice, by first route; no Dee"
        );
        assert!(d.left_out, "Dee left out");
        let smallest = if R < S { R } else { S };
        assert_eq!(d.rows[0].title, marked("Ana", smallest));
        assert_eq!(d.rows[1].title, marked("Ana", P));
        assert_ne!(d.rows[0].title, d.rows[1].title);
        assert_eq!((d.rows[0].routes, d.rows[1].routes), (2, 1));
        assert!(d.confirmation.is_none());

        // With nobody left out, no note; a name of its own, the bare name.
        let mut model = UiModel::new();
        model.contacts_listed(vec![contact("c1", "Bea", &[Q]), contact("c2", "Cee", &[R])]);
        open(&mut model, "c1", Q);
        let d = model.move_dialog().expect("shown");
        assert!(!d.left_out);
        assert_eq!(d.rows[0].title, isolated("Cee"));
    }

    /// Identities section 10: the picker and the confirmation do not
    /// change while they show -- a listed contact deleted, the route's
    /// other route removed, a rename -- and Move still raises what the
    /// confirmation said, for the store to refuse. Mutation: rows read
    /// from the live contacts.
    #[test]
    fn the_picker_and_confirmation_keep_what_they_showed_when_contacts_change() {
        let mut model = UiModel::new();
        model.contacts_listed(vec![
            contact("c1", "Ada", &[P, Q]),
            contact("c2", "Bea", &[R]),
            contact("c3", "Cee", &[S]),
        ]);
        let id = open(&mut model, "c1", Q);
        let shown = model.move_dialog().cloned();
        model.contacts_listed(vec![
            contact("c1", "Ada", &[P, Q]),
            contact("c2", "Bea", &[R]),
        ]);
        assert_eq!(model.move_dialog().cloned(), shown, "Cee stays listed");
        assert!(
            model
                .move_input(MoveInput::Choose { dialog: id, row: 1 })
                .is_empty(),
            "choosing asks nothing of the store"
        );
        let confirmation = model
            .move_dialog()
            .and_then(|d| d.confirmation.clone())
            .expect("the confirmation");
        assert_eq!(confirmation.target, 1);
        assert_eq!(
            confirmation.sentence.english(),
            fill(
                placeholder_en::text(UiText::MoveRouteConfirm),
                &[
                    ("name", &isolated("Ada")),
                    ("other", &isolated("Cee")),
                    ("peer", &short_peer(Q)),
                ]
            )
        );
        assert_eq!(confirmation.last, None, "Ada keeps P");
        // Ada's other route removed and Ada renamed: the sentence stays.
        model.contacts_listed(vec![contact("c1", "Ada Lovelace", &[Q])]);
        assert_eq!(
            model.move_dialog().and_then(|d| d.confirmation.clone()),
            Some(confirmation)
        );
        let moved = model.move_input(MoveInput::Move { dialog: id });
        let intent = Intent::MoveRoute {
            source: "c1".to_owned(),
            peer: peer(Q),
            endpoint: human(),
            target: "c3".to_owned(),
            said_last: Some(false),
        };
        assert_eq!(moved, vec![intent.clone()]);
        assert!(model.offers(&intent), "issued as the confirmation said");
        assert!(
            model.move_input(MoveInput::Move { dialog: id }).is_empty(),
            "a second press raises nothing"
        );
    }

    /// Contact-cards section 6.3: a route that is its contact's only one
    /// is told `MoveRouteLast`, and Move says so to the store.
    #[test]
    fn the_last_route_is_told_and_its_move_says_so() {
        let mut model = UiModel::new();
        model.contacts_listed(vec![contact("c1", "Ada", &[Q]), contact("c2", "Bea", &[R])]);
        let id = open(&mut model, "c1", Q);
        let _ = model.move_input(MoveInput::Choose { dialog: id, row: 0 });
        let c = model
            .move_dialog()
            .and_then(|d| d.confirmation.clone())
            .expect("shown");
        assert_eq!(
            c.last.map(|l| l.english()),
            Some(fill(
                placeholder_en::text(UiText::MoveRouteLast),
                &[("name", &isolated("Ada"))]
            ))
        );
        assert_eq!(
            model.move_input(MoveInput::Move { dialog: id }),
            vec![Intent::MoveRoute {
                source: "c1".to_owned(),
                peer: peer(Q),
                endpoint: human(),
                target: "c2".to_owned(),
                said_last: Some(true),
            }]
        );
    }

    /// Identities section 10: Cancel in the confirmation ends the Move --
    /// no picker comes back -- and an input for a dialog gone does
    /// nothing. Mutation: Cancel in the confirmation taking the dialog
    /// back to the picker.
    #[test]
    fn cancel_in_the_confirmation_shows_no_picker() {
        let mut model = UiModel::new();
        model.contacts_listed(vec![
            contact("c1", "Ada", &[P, Q]),
            contact("c2", "Bea", &[R]),
        ]);
        let id = open(&mut model, "c1", Q);
        let _ = model.move_input(MoveInput::Choose { dialog: id, row: 0 });
        assert!(
            model
                .move_input(MoveInput::Cancel { dialog: id })
                .is_empty()
        );
        assert_eq!(model.move_dialog(), None);
        assert!(
            model.move_input(MoveInput::Move { dialog: id }).is_empty(),
            "gone"
        );
        let again = open(&mut model, "c1", Q);
        assert_ne!(again, id, "a new opening, a new id");
        assert!(
            model
                .move_input(MoveInput::Choose { dialog: id, row: 0 })
                .is_empty()
        );
        assert!(
            model
                .move_dialog()
                .is_some_and(|d| d.confirmation.is_none()),
            "the old id chooses nothing"
        );
    }

    /// Identities section 11, F33: Cancel sends focus to the route's menu
    /// button; when its menu would hold nothing now, to the row's Open
    /// conversation; when the route left the contact, to the page's title.
    /// Judged on the contacts as they are at the Cancel. Mutation: always
    /// the menu button.
    #[test]
    fn cancel_sends_focus_as_f33_on_the_contacts_as_they_are_then() {
        let focus_after = |contacts: Vec<ContactView>| {
            let mut model = UiModel::new();
            model.contacts_listed(vec![
                contact("c1", "Ada", &[P, Q]),
                contact("c2", "Bea", &[R]),
            ]);
            let id = open(&mut model, "c1", Q);
            model.contacts_listed(contacts);
            let _ = model.move_input(MoveInput::Cancel { dialog: id });
            model.outcome().and_then(|o| o.focus.clone())
        };
        let route = |f: fn(String, TransportIdentity, EndpointId) -> FocusTarget| {
            Some(f("c1".to_owned(), peer(Q), human()))
        };
        assert_eq!(
            focus_after(vec![
                contact("c1", "Ada", &[P, Q]),
                contact("c2", "Bea", &[R])
            ]),
            route(|contact_id, peer, endpoint| FocusTarget::RouteMenu {
                contact_id,
                peer,
                endpoint
            })
        );
        assert_eq!(
            focus_after(vec![contact("c1", "Ada", &[Q])]),
            route(|contact_id, peer, endpoint| FocusTarget::RouteOpen {
                contact_id,
                peer,
                endpoint
            }),
            "the only eligible target deleted: no menu"
        );
        assert_eq!(
            focus_after(vec![contact("c1", "Ada", &[P]), contact("c2", "Bea", &[R])]),
            Some(FocusTarget::CardsTitle),
            "the route left the contact"
        );
    }

    /// Identities section 10: each answer of a Move closes its dialog --
    /// moved, not moved (no Undo), or refused by the store (no snackbar).
    /// Mutation: `route_not_moved` leaving the dialog open.
    #[test]
    fn every_answer_to_a_move_closes_its_dialog() {
        for answer in 0..3 {
            let mut model = UiModel::new();
            model.contacts_listed(vec![
                contact("c1", "Ada", &[P, Q]),
                contact("c2", "Bea", &[R]),
            ]);
            let id = open(&mut model, "c1", Q);
            let _ = model.move_input(MoveInput::Choose { dialog: id, row: 0 });
            let intent = model.move_input(MoveInput::Move { dialog: id }).remove(0);
            assert!(
                model
                    .move_dialog()
                    .and_then(|d| d.confirmation.as_ref())
                    .is_some_and(|c| c.pressed),
                "inert until answered"
            );
            match answer {
                0 => model.route_moved("c1".to_owned(), "c2", peer(Q), human(), 1),
                1 => {
                    model.route_not_moved("c1", &peer(Q), &human());
                    let snack = model.snackbar().expect("up");
                    assert_eq!(snack.confirms, Confirmation::RouteNotMoved);
                    assert!(!snack.undo);
                }
                _ => {
                    model.intent_refused(&intent);
                    assert!(model.snackbar().is_none());
                }
            }
            assert_eq!(model.move_dialog(), None, "answer {answer}");
        }
    }
}
