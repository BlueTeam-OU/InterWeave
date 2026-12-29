// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! Make default, Turn off, Turn on and the Undo of each
//! (design/2026-10-21-contact-cards.md §5.2: Make default, "A default
//! that is no identity", Turn off this identity, "When the device
//! refuses", "While a change runs"; design/2026-11-04-identities.md §6.2
//! and §11 F31): what a change of an identity shows while it runs, the
//! snackbar each of its ends shows, and the Undo that takes it back.
//! Presentation state, no I/O: [`crate::Identities`] starts a change,
//! the root makes it and tells how it ended ([`DefaultEnding`], the
//! ending of every one of these changes).

use crate::identities::{IdentityKey, Said};
use crate::labels::UiText;

/// How a change of an identity ended -- a change of the default, a Turn
/// off or a Turn on -- as the root tells it
/// ([`crate::Identities::default_ended`],
/// [`crate::Identities::enabled_ended`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DefaultEnding {
    /// The device made it, or the list read back after a lost answer
    /// shows it made. Told after the held list, or the endpoint list,
    /// that shows it made.
    Done,
    /// The device refused it, or the list read back shows it not made:
    /// nothing was changed.
    Refused,
    /// Its answer was lost and the list read back did not answer either:
    /// whether it was made is not known, and the next list that answers
    /// shows it (cards §5.2, "While a change runs").
    Unknown,
}

/// The Undo of a change's snackbar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SnackbarUndo {
    /// `Undo`.
    pub text: UiText,
    /// Whether it can be chosen: not while a change runs (cards §5.2,
    /// "While a change runs").
    pub enabled: bool,
}

/// The endpoint that was the default before a Make default: an identity,
/// with the name it was shown by, or a route that is no identity, which
/// nothing names (cards §5.2, "A default that is no identity").
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Previous {
    pub(crate) key: IdentityKey,
    /// Its name, isolated; `None` for a route.
    pub(crate) name: Option<String>,
}

/// What a running change does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ChangeKind {
    /// Make default of the page's identity; `previous` is what its Undo
    /// gives back, `None` from no default, which no record can write back.
    Make { previous: Option<Previous> },
    /// The Undo of a Make default of the page's identity: `previous` is
    /// made the default again.
    Undo { previous: Previous },
    /// Turn off of the page's identity, the first (cards §5.2).
    TurnOff,
    /// Turn on of the page's identity, chosen in its overflow.
    TurnOn,
    /// The Undo of a Turn off: the page's identity turned on again.
    UndoOff,
}

/// A change of an identity, from the moment it is chosen until the root
/// tells its end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RunningChange {
    /// The identity whose page it was chosen on: its overflow button shows
    /// the change.
    pub(crate) page: IdentityKey,
    /// That identity's name, isolated, kept from the start.
    pub(crate) name: String,
    pub(crate) kind: ChangeKind,
}

impl RunningChange {
    /// The endpoint a change of the default makes the default; `None`
    /// for a Turn off or a Turn on, which change no default.
    pub(crate) const fn to(&self) -> Option<&IdentityKey> {
        match &self.kind {
            ChangeKind::Make { .. } => Some(&self.page),
            ChangeKind::Undo { previous } => Some(&previous.key),
            ChangeKind::TurnOff | ChangeKind::TurnOn | ChangeKind::UndoOff => None,
        }
    }

    /// The identity the change acts on (cards §5.2 as d6e3be5ce writes it, "When its identity
    /// leaves while it runs"): the page's, but for a default's Undo, the
    /// identity it makes the default again; `None` for an Undo back to a
    /// route that is no identity, which no list can stop holding.
    pub(crate) const fn identity(&self) -> Option<&IdentityKey> {
        match &self.kind {
            ChangeKind::Undo { previous } => match previous.name {
                Some(_) => Some(&previous.key),
                None => None,
            },
            _ => Some(&self.page),
        }
    }

    /// Whether a Turn off or a Turn on turns the page's identity on
    /// (`Some(true)`) or off (`Some(false)`); `None` for a change of the
    /// default.
    pub(crate) const fn turns_on(&self) -> Option<bool> {
        match &self.kind {
            ChangeKind::TurnOff => Some(false),
            ChangeKind::TurnOn | ChangeKind::UndoOff => Some(true),
            ChangeKind::Make { .. } | ChangeKind::Undo { .. } => None,
        }
    }

    /// The overflow button's accessible name while it runs:
    /// `IdentityChanging`, its one-identity form with one held, which a
    /// change of the default alone reaches: Turn off and Turn on are
    /// offered with two or more held.
    pub(crate) fn changing(&self, one_held: bool) -> Said {
        if one_held {
            Said::of(UiText::IdentityChangingOne)
        } else {
            Said::of(UiText::IdentityChanging).with("identity", self.name.clone())
        }
    }

    /// The snackbar of how it ended: an Undo that is done shows none.
    /// A refusal or an unknown end of a default's Undo names the identity
    /// it would have made the default again (identities §6.2, F31), and a
    /// route that is no identity by the form that names none. A Turn off,
    /// a Turn on and a Turn off's Undo name the page's identity in the
    /// text of what was asked: a Turn off's Undo is a Turn on.
    pub(crate) fn end_said(&self, ending: DefaultEnding, one_held: bool) -> Option<Said> {
        if let Some(on) = self.turns_on() {
            let text = match (on, ending) {
                (_, DefaultEnding::Done) if self.kind == ChangeKind::UndoOff => return None,
                (false, DefaultEnding::Done) => UiText::ConfirmIdentityOff,
                (false, DefaultEnding::Refused) => UiText::IdentityChangeFailedOff,
                (false, DefaultEnding::Unknown) => UiText::IdentityChangeUnknownOff,
                (true, DefaultEnding::Done) => UiText::ConfirmIdentityOn,
                (true, DefaultEnding::Refused) => UiText::IdentityChangeFailedOn,
                (true, DefaultEnding::Unknown) => UiText::IdentityChangeUnknownOn,
            };
            return Some(Said::of(text).with("identity", self.name.clone()));
        }
        let (failed_one, failed, unknown_one, unknown) = (
            UiText::IdentityChangeFailedDefaultOne,
            UiText::IdentityChangeFailedDefault,
            UiText::IdentityChangeUnknownDefaultOne,
            UiText::IdentityChangeUnknownDefault,
        );
        let named = match &self.kind {
            ChangeKind::Undo { previous } => previous.name.clone(),
            _ => Some(self.name.clone()),
        }
        .filter(|_| !one_held);
        let said = |one: UiText, many: UiText| {
            Some(named.as_ref().map_or_else(
                || Said::of(one),
                |n| Said::of(many).with("identity", n.clone()),
            ))
        };
        match (ending, &self.kind) {
            (DefaultEnding::Done, ChangeKind::Make { .. }) => {
                said(UiText::ConfirmDefaultSetOne, UiText::ConfirmDefaultSet)
            }
            (DefaultEnding::Done, _) => None,
            (DefaultEnding::Refused, _) => said(failed_one, failed),
            (DefaultEnding::Unknown, _) => said(unknown_one, unknown),
        }
    }
}

/// What an Undo takes back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Undoes {
    /// A Make default: this is made the default again.
    Default(Previous),
    /// A Turn off: the page's identity is turned on again.
    TurnOff,
}

/// The Undo a done Make default or Turn off offers, by its snackbar's id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct UndoOffer {
    pub(crate) snackbar: u64,
    /// The identity the change was made on, and its name, isolated.
    pub(crate) page: IdentityKey,
    pub(crate) name: String,
    /// What the Undo takes back.
    pub(crate) undoes: Undoes,
}

impl UndoOffer {
    /// The endpoint a Make default's Undo makes the default again;
    /// `None` for a Turn off's.
    pub(crate) const fn previous(&self) -> Option<&Previous> {
        match &self.undoes {
            Undoes::Default(previous) => Some(previous),
            Undoes::TurnOff => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use interweave_test_support::endpoint_keys::endpoint_id;

    use super::*;
    use crate::identities::{
        FrontOutcome, HeldIdentity, Identities, IdentityFocus, IdentityIntent, IdentityState,
        OverflowItem, PageItem, SendControl,
    };
    use crate::identity_profile::{ProfileEndpoint, ProfileFacts};
    use crate::labels::isolated;

    fn key(tag: &str) -> IdentityKey {
        IdentityKey::new(endpoint_id(tag).as_str())
    }

    fn name(tag: &str) -> String {
        isolated(&format!("Name {tag}"))
    }

    /// `a` first, the others as given, each ready; `default` the default
    /// identity, if any.
    fn holding(tags: &[&str], default: Option<&str>) -> Vec<HeldIdentity> {
        tags.iter()
            .enumerate()
            .map(|(i, t)| HeldIdentity {
                key: key(t),
                card_name: Some(format!("Name {t}")),
                card_saved: true,
                alias: format!("alias-{t}"),
                state: IdentityState::Ready,
                is_first: i == 0,
                is_default: Some(*t) == default,
                unread: 0,
                not_sent: false,
                key_problem: None,
            })
            .collect()
    }

    /// A root that changes identities, `a` in front.
    fn model(tags: &[&str], default: Option<&str>) -> Identities {
        let mut m = Identities::new();
        m.set_changes(true);
        m.held_changed(holding(tags, default)).unwrap();
        m.start(None);
        m
    }

    /// The list naming `tags` and a route, each on but those in `off`.
    fn facts(tags: &[&str], off: &[&str], default: Option<&str>) -> ProfileFacts {
        ProfileFacts {
            endpoints: tags
                .iter()
                .map(|t| ProfileEndpoint {
                    key: key(t),
                    on: !off.contains(t),
                })
                .collect(),
            default: default.map(key),
        }
    }

    fn open_page(m: &mut Identities, tag: &str) {
        m.act(IdentityIntent::OpenIdentities, false);
        m.act(IdentityIntent::OpenRow(key(tag)), false);
    }

    fn items(m: &mut Identities, tag: &str) -> Vec<PageItem> {
        open_page(m, tag);
        m.identity_page()
            .unwrap()
            .overflow
            .iter()
            .map(|i| i.item)
            .collect()
    }

    fn snackbar(m: &Identities) -> Option<String> {
        m.change_snackbar().map(|(_, s)| s.english())
    }

    fn focus(m: &Identities) -> Option<IdentityFocus> {
        m.focus_request().map(|(_, f)| f)
    }

    /// Make default of `tag` from its page, and its end told after the
    /// held list that shows it the default.
    fn make_default_done(m: &mut Identities, tags: &[&str], tag: &str) {
        open_page(m, tag);
        assert_eq!(
            m.act(IdentityIntent::MakeDefault(key(tag)), false),
            FrontOutcome::SettingDefault(key(tag))
        );
        m.held_changed(holding(tags, Some(tag))).unwrap();
        m.default_ended(&key(tag), DefaultEnding::Done);
    }

    /// Make default of `tag` from its page, Back to Your identities while
    /// it runs, and its end told there: its snackbar is shown on no
    /// identity's page, so opening another identity's page leaves it up
    /// (cards §6.2 closes one shown on a page when that page is left).
    fn make_default_ended_on_the_list(m: &mut Identities, tags: &[&str], tag: &str) {
        open_page(m, tag);
        assert_eq!(
            m.act(IdentityIntent::MakeDefault(key(tag)), false),
            FrontOutcome::SettingDefault(key(tag))
        );
        m.act(IdentityIntent::ClosePage, false);
        m.held_changed(holding(tags, Some(tag))).unwrap();
        m.default_ended(&key(tag), DefaultEnding::Done);
        assert!(m.identity_page().is_none(), "ended on the list");
    }

    /// Cards §5.2: Make default stands first in the overflow of an
    /// identity that is turned on and not the default, beside Remove;
    /// never on the default, on one that is off or on one partly removed;
    /// with one identity held, in the card editor's overflow only while
    /// the profile has no default; nowhere on a root that changes no
    /// identity. Mutation: offered on an identity that is off.
    #[test]
    fn make_default_is_offered_on_an_identity_that_is_on_and_not_the_default() {
        let mut held = holding(&["a", "b", "c", "d"], Some("a"));
        held[3].state = IdentityState::PartlyRemoved;
        let mut m = Identities::new();
        m.set_changes(true);
        m.held_changed(held).unwrap();
        m.start(None);
        m.profile_told(facts(&["a", "b", "c", "d"], &["c"], Some("a")))
            .unwrap();
        assert_eq!(
            items(&mut m, "b"),
            vec![PageItem::MakeDefault, PageItem::Remove]
        );
        assert_eq!(items(&mut m, "a"), vec![], "the default");
        assert_eq!(
            items(&mut m, "c"),
            vec![PageItem::TurnOn, PageItem::Remove],
            "off: Turn on in place of Make default"
        );
        assert_eq!(items(&mut m, "d"), vec![PageItem::Remove], "partly removed");
        assert_eq!(
            m.act(IdentityIntent::MakeDefault(key("c")), false),
            FrontOutcome::Unchanged,
            "an act naming one that is off does nothing"
        );
        m.set_changes(false);
        assert_eq!(items(&mut m, "b"), vec![]);

        let make = OverflowItem {
            item: PageItem::MakeDefault,
            text: UiText::MakeDefault,
            disabled: false,
        };
        let mut one = model(&["a"], None);
        assert_eq!(one.editor_items(), vec![make], "no default");
        let mut one_default = model(&["a"], Some("a"));
        assert_eq!(one_default.editor_items(), vec![]);
        assert_eq!(
            one_default.act(IdentityIntent::MakeDefault(key("a")), false),
            FrontOutcome::Unchanged
        );
        assert_eq!(
            one.act(IdentityIntent::MakeDefault(key("a")), false),
            FrontOutcome::SettingDefault(key("a"))
        );
    }

    /// Cards §5.2: done, the page shows `IdentityIsDefault` with its help,
    /// and `ConfirmDefaultSet` with Undo shows; nothing switches. From no
    /// default there is no Undo; from a default on a route that is no
    /// identity there is (Q-B3), and its Undo names that endpoint by its
    /// id; with one identity held `ConfirmDefaultSetOne`, with Undo only
    /// after such a route. Mutation: Undo from no default.
    #[test]
    fn a_default_set_shows_its_line_and_its_snackbar_with_undo_and_switches_nothing() {
        let ab = ["a", "b"];
        let mut m = model(&ab, Some("a"));
        open_page(&mut m, "b");
        let before = m.identity_page().unwrap();
        assert_eq!(before.is_default, None);
        make_default_done(&mut m, &ab, "b");
        let page = m.identity_page().unwrap();
        assert_eq!(page.is_default, Some(UiText::IdentityIsDefault));
        assert_eq!(page.default_help, Some(UiText::IdentityDefaultHelp));
        assert_eq!(
            snackbar(&m),
            Some(format!("{} is now your default identity", name("b")))
        );
        assert_eq!(
            m.change_undo(),
            Some(SnackbarUndo {
                text: UiText::Undo,
                enabled: true
            })
        );
        assert_eq!(m.front(), Some(&key("a")), "nothing switches");
        assert_eq!(m.switch_snackbar(), None);

        // From no default: no Undo.
        let mut m = model(&ab, None);
        make_default_done(&mut m, &ab, "b");
        assert!(snackbar(&m).is_some());
        assert_eq!(m.change_undo(), None);

        // From a route's default: Undo, which names the route by its id.
        let mut m = model(&ab, None);
        m.profile_told(facts(&["a", "b", "agent"], &[], Some("agent")))
            .unwrap();
        make_default_done(&mut m, &ab, "b");
        let (id, _) = m.change_snackbar().unwrap();
        assert!(m.change_undo().is_some());
        assert_eq!(
            m.act(IdentityIntent::UndoChange(id), false),
            FrontOutcome::SettingDefault(key("agent"))
        );

        // One identity held.
        let mut m = model(&["a"], None);
        m.act(IdentityIntent::MakeDefault(key("a")), false);
        m.held_changed(holding(&["a"], Some("a"))).unwrap();
        m.default_ended(&key("a"), DefaultEnding::Done);
        assert_eq!(
            snackbar(&m),
            Some(
                "From now on, when people write to your PeerId without saying who the message is for, they reach you."
                    .to_owned()
            )
        );
        assert_eq!(m.change_undo(), None);
        assert_eq!(m.editor_no_default(), None, "the line gone");
        let mut m = model(&["a"], None);
        m.profile_told(facts(&["a", "agent"], &[], Some("agent")))
            .unwrap();
        m.act(IdentityIntent::MakeDefault(key("a")), false);
        m.held_changed(holding(&["a"], Some("a"))).unwrap();
        m.default_ended(&key("a"), DefaultEnding::Done);
        assert!(m.change_undo().is_some(), "after a route's default");
    }

    /// F31 and acceptance 14a's first run: Make default leaves the added
    /// identity's overflow with no item, so focus goes to the page's title
    /// (if it is still on the overflow button); its Undo brings Make
    /// default and the button back, focus on the button. Mutation: the
    /// end always asks for the overflow button.
    #[test]
    fn focus_goes_to_the_pages_title_when_the_overflow_is_left_empty() {
        let ab = ["a", "b"];
        let mut m = model(&ab, Some("a"));
        // `a` is the first, never removed: with `b` the default its page
        // offers Make default, so take `b`'s page.
        make_default_done(&mut m, &ab, "b");
        assert!(m.identity_page().unwrap().overflow.is_empty());
        assert_eq!(
            focus(&m),
            Some(IdentityFocus::ChangeEnded {
                button_left: false,
                undo: true
            })
        );
        assert_eq!(m.changed_page(), Some(&key("b")));

        let (id, _) = m.change_snackbar().unwrap();
        assert_eq!(
            m.act(IdentityIntent::UndoChange(id), false),
            FrontOutcome::SettingDefault(key("a"))
        );
        assert_eq!(snackbar(&m), None, "the snackbar closes");
        assert_eq!(focus(&m), Some(IdentityFocus::OverflowButton));
        let asked = m.focus_request();
        m.held_changed(holding(&ab, Some("a"))).unwrap();
        m.default_ended(&key("a"), DefaultEnding::Done);
        assert_eq!(
            m.identity_page()
                .unwrap()
                .overflow
                .iter()
                .map(|i| i.item)
                .collect::<Vec<_>>(),
            vec![PageItem::MakeDefault, PageItem::Remove],
            "the button back"
        );
        assert_ne!(m.focus_request(), asked, "the end asks, the view keeps it");
        assert_eq!(
            focus(&m),
            Some(IdentityFocus::ChangeEnded {
                button_left: true,
                undo: false
            })
        );
        assert_eq!(snackbar(&m), None, "an Undo done says nothing");
    }

    /// Cards §5.2: the Undo is withdrawn, its snackbar closed, as soon as
    /// the previous default is removed or turned off, or, for a route, a
    /// list that answers no longer holds it on. Mutation: keep the Undo
    /// when a held list drops the previous default.
    #[test]
    fn undo_is_withdrawn_when_the_previous_default_is_removed() {
        let abc = ["a", "b", "c"];
        // Removed.
        let mut m = model(&abc, Some("c"));
        make_default_done(&mut m, &abc, "b");
        assert!(m.change_undo().is_some());
        m.held_changed(holding(&["a", "b"], Some("b"))).unwrap();
        assert_eq!(m.change_undo(), None);
        assert_eq!(snackbar(&m), None, "its snackbar closed");

        // Turned off.
        let mut m = model(&abc, Some("c"));
        make_default_done(&mut m, &abc, "b");
        m.profile_told(facts(&abc, &[], Some("b"))).unwrap();
        assert!(m.change_undo().is_some(), "on: kept");
        m.profile_told(facts(&abc, &["c"], Some("b"))).unwrap();
        assert_eq!(m.change_undo(), None);
        assert_eq!(snackbar(&m), None);

        // A route the list no longer holds.
        let ab = ["a", "b"];
        let mut m = model(&ab, None);
        m.profile_told(facts(&["a", "b", "agent"], &[], Some("agent")))
            .unwrap();
        make_default_done(&mut m, &ab, "b");
        assert!(m.change_undo().is_some());
        m.profile_told(facts(&ab, &[], Some("b"))).unwrap();
        assert_eq!(m.change_undo(), None);
    }

    /// Cards §5.2, "When the device refuses", and acceptance 14a's second
    /// run: a refused Make default names its identity, the page as it was;
    /// a refused Undo names the identity it would have made the default
    /// again, the identity made the default stays so, and focus goes to the
    /// page's title, no button drawn. With one held, the form that names
    /// none. Mutation: the Undo's refusal naming the page's identity.
    #[test]
    fn a_refused_change_and_a_refused_undo_each_name_their_identity() {
        let ab = ["a", "b"];
        let mut m = model(&ab, Some("a"));
        open_page(&mut m, "b");
        m.act(IdentityIntent::MakeDefault(key("b")), false);
        m.default_ended(&key("b"), DefaultEnding::Refused);
        assert_eq!(
            snackbar(&m),
            Some(format!(
                "Could not make {} the default. Nothing was changed.",
                name("b")
            ))
        );
        assert_eq!(m.change_undo(), None);
        assert!(
            matches!(
                focus(&m),
                Some(IdentityFocus::ChangeEnded { undo: false, .. })
            ),
            "asked at every end: {:?}",
            focus(&m)
        );
        assert!(m.identity_page().unwrap().changing.is_none(), "ended");

        let mut m = model(&ab, Some("a"));
        make_default_done(&mut m, &ab, "b");
        let (id, _) = m.change_snackbar().unwrap();
        m.act(IdentityIntent::UndoChange(id), false);
        m.default_ended(&key("a"), DefaultEnding::Refused);
        assert_eq!(
            snackbar(&m),
            Some(format!(
                "Could not make {} the default. Nothing was changed.",
                name("a")
            ))
        );
        assert!(m.identity_page().unwrap().overflow.is_empty());
        assert_eq!(
            focus(&m),
            Some(IdentityFocus::ChangeEnded {
                button_left: false,
                undo: false
            })
        );

        let mut m = model(&["a"], None);
        m.act(IdentityIntent::MakeDefault(key("a")), false);
        m.default_ended(&key("a"), DefaultEnding::Refused);
        assert_eq!(
            snackbar(&m),
            Some("Could not set the default. Nothing was changed.".to_owned())
        );
    }

    /// Cards §5.2, "While a change runs" (ux-designer's ruling of Q-B2):
    /// the page's overflow button reads `IdentityChanging`, its items and
    /// Remove on every identity's page are disabled, and so is a shown
    /// snackbar's Undo; Back does not stop the change, whose snackbar
    /// shows where the person then is. Mutation: the items left enabled.
    #[test]
    fn while_a_change_runs_its_items_remove_everywhere_and_undo_are_disabled() {
        let abc = ["a", "b", "c"];
        let mut m = model(&abc, Some("a"));
        make_default_ended_on_the_list(&mut m, &abc, "b");
        assert!(m.change_undo().is_some_and(|u| u.enabled));
        open_page(&mut m, "c");
        assert_eq!(
            m.act(IdentityIntent::MakeDefault(key("c")), false),
            FrontOutcome::SettingDefault(key("c"))
        );
        let page = m.identity_page().unwrap();
        assert_eq!(
            page.changing.map(|s| s.english()),
            Some(format!("Changing {}", name("c")))
        );
        assert!(page.overflow.iter().all(|i| i.disabled), "every item");
        assert!(!page.overflow.is_empty(), "the menu still opens");
        assert_eq!(m.change_undo().map(|u| u.enabled), Some(false));
        let (id, _) = m.change_snackbar().unwrap();
        assert_eq!(
            m.act(IdentityIntent::UndoChange(id), false),
            FrontOutcome::Unchanged
        );
        assert_eq!(
            m.act(IdentityIntent::MakeDefault(key("c")), false),
            FrontOutcome::Unchanged,
            "a second press sends nothing"
        );
        // Another identity's page: Remove disabled, no changing of its own.
        m.act(IdentityIntent::ClosePage, false);
        m.act(IdentityIntent::OpenRow(key("a")), false);
        let a = m.identity_page().unwrap();
        assert!(a.overflow.iter().all(|i| i.disabled));
        assert_eq!(a.changing, None);
        assert_eq!(
            m.act(IdentityIntent::Remove(key("c")), false),
            FrontOutcome::Unchanged
        );
        // Back leaves; the change goes on and ends here.
        m.act(IdentityIntent::ClosePage, false);
        m.act(IdentityIntent::CloseIdentities, false);
        m.held_changed(holding(&abc, Some("c"))).unwrap();
        m.default_ended(&key("c"), DefaultEnding::Done);
        assert_eq!(
            snackbar(&m),
            Some(format!("{} is now your default identity", name("c")))
        );
        assert!(m.change_undo().is_some_and(|u| u.enabled));

        // One identity: the form that names none, and Add another disabled.
        let mut m = model(&["a"], None);
        m.set_adds(true);
        m.act(IdentityIntent::MakeDefault(key("a")), false);
        assert_eq!(
            m.editor_changing().map(|s| s.english()),
            Some("Setting the default".to_owned())
        );
        assert!(m.editor_overflow_disabled());
        assert_eq!(
            m.act(IdentityIntent::AddAnother, false),
            FrontOutcome::Unchanged
        );
    }

    /// Cards §5.2, "While a change runs": an end not known says neither
    /// that nothing was changed nor that it was, names its identity, and
    /// offers no Undo; with one held, its form that names none. Mutation:
    /// the refusal's text for it.
    #[test]
    fn a_change_whose_end_is_not_known_says_so_and_offers_no_undo() {
        let ab = ["a", "b"];
        let mut m = model(&ab, Some("a"));
        open_page(&mut m, "b");
        m.act(IdentityIntent::MakeDefault(key("b")), false);
        m.default_ended(&key("b"), DefaultEnding::Unknown);
        assert_eq!(
            snackbar(&m),
            Some(format!(
                "Could not tell whether {} is now the default. This page shows the result once it is known.",
                name("b")
            ))
        );
        assert_eq!(m.change_undo(), None);
        let mut m = model(&["a"], None);
        m.act(IdentityIntent::MakeDefault(key("a")), false);
        m.default_ended(&key("a"), DefaultEnding::Unknown);
        assert_eq!(
            snackbar(&m),
            Some(
                "Could not tell whether the default was set. This page shows the result once it is known."
                    .to_owned()
            )
        );
    }

    /// What `tag`'s page offers, items alone.
    fn offered(m: &mut Identities, tag: &str) -> Vec<PageItem> {
        items(m, tag)
    }

    /// Turn off of `a` from its page, its end told after the endpoint
    /// list that shows it off.
    fn turn_off_done(m: &mut Identities, tags: &[&str], default: &str) {
        open_page(m, "a");
        assert_eq!(
            m.act(IdentityIntent::TurnOff(key("a")), false),
            FrontOutcome::SettingEnabled {
                key: key("a"),
                on: false
            }
        );
        m.profile_told(facts(tags, &["a"], Some(default))).unwrap();
        m.enabled_ended(&key("a"), false, DefaultEnding::Done);
    }

    /// Cards §5.2 and acceptance 25: Turn off stands in the overflow of
    /// the first identity alone, with two or more held, only while it is
    /// on, is not the default and another identity held is on; never on
    /// an added identity, with one held, or on a root that changes no
    /// identity; an act naming it where it is not offered does nothing.
    /// Mutation: `can_turn_off` without the check that another is on --
    /// offered on `a` while `b` and `c` are off; without `is_first` --
    /// offered on `c`; without `!is_default` -- offered on `a` the
    /// default.
    #[test]
    fn turn_off_is_offered_on_the_first_alone_while_another_is_on_and_not_on_the_default() {
        let abc = ["a", "b", "c"];
        let mut m = model(&abc, Some("b"));
        m.profile_told(facts(&abc, &[], Some("b"))).unwrap();
        assert_eq!(
            offered(&mut m, "a"),
            vec![PageItem::MakeDefault, PageItem::TurnOff]
        );
        assert_eq!(offered(&mut m, "b"), vec![], "the default, added");
        assert_eq!(
            offered(&mut m, "c"),
            vec![PageItem::MakeDefault, PageItem::Remove],
            "an added identity is never turned off here (§5.7.6, §11)"
        );

        // `a` the default: no Turn off.
        let mut m = model(&abc, Some("a"));
        m.profile_told(facts(&abc, &[], Some("a"))).unwrap();
        assert_eq!(offered(&mut m, "a"), vec![]);
        assert_eq!(
            m.act(IdentityIntent::TurnOff(key("a")), false),
            FrontOutcome::Unchanged
        );

        // No other identity on: no Turn off.
        let mut held = holding(&abc, None);
        held[1].state = IdentityState::PartlyRemoved;
        let mut m = Identities::new();
        m.set_changes(true);
        m.held_changed(held).unwrap();
        m.start(None);
        m.profile_told(facts(&abc, &["c"], None)).unwrap();
        assert!(!offered(&mut m, "a").contains(&PageItem::TurnOff));
        assert_eq!(
            m.act(IdentityIntent::TurnOff(key("a")), false),
            FrontOutcome::Unchanged
        );

        // One held: none, whatever the default.
        let mut one = model(&["a"], None);
        assert!(!one.can_turn_off(&key("a")));
        assert_eq!(
            one.act(IdentityIntent::TurnOff(key("a")), false),
            FrontOutcome::Unchanged
        );

        // A root that changes no identity: none.
        let mut m = model(&["a", "b"], Some("b"));
        m.set_changes(false);
        assert_eq!(offered(&mut m, "a"), vec![]);
    }

    /// Cards §5.2: an identity held but not named by the newest endpoint
    /// list is not listed off, so it is offered no Turn on, beside one
    /// the same list names off. Mutation: `listed_off` true for an
    /// identity the list does not name.
    #[test]
    fn an_identity_the_list_does_not_name_is_not_listed_off() {
        let abc = ["a", "b", "c"];
        let mut held = holding(&abc, Some("b"));
        held[2].state = IdentityState::Unavailable;
        let mut m = Identities::new();
        m.set_changes(true);
        m.held_changed(held).unwrap();
        m.start(None);
        m.profile_told(facts(&["a", "b"], &["a"], Some("b")))
            .unwrap();
        assert_eq!(
            offered(&mut m, "a"),
            vec![PageItem::TurnOn],
            "the control: the list's off identity"
        );
        assert!(!offered(&mut m, "c").contains(&PageItem::TurnOn));
    }

    /// Cards §5.2: Turn on stands in the overflow of any identity the
    /// newest endpoint list names off, with two or more held -- the first
    /// alone, an added one beside Remove -- however it came to be off;
    /// never before a list answered, nor on a partly removed one; and Make
    /// default is not offered on one that is off. Mutation: `can_turn_on`
    /// reading `is_on`, which counts a partly removed identity off --
    /// Turn on offered on `d`.
    #[test]
    fn turn_on_is_offered_on_any_identity_that_is_off() {
        let abcd = ["a", "b", "c", "d"];
        let mut held = holding(&abcd, Some("b"));
        held[3].state = IdentityState::PartlyRemoved;
        let mut m = Identities::new();
        m.set_changes(true);
        m.held_changed(held).unwrap();
        m.start(None);
        assert!(
            !offered(&mut m, "a").contains(&PageItem::TurnOn),
            "before a list answered every identity is on"
        );
        m.profile_told(facts(&abcd, &["a", "c"], Some("b")))
            .unwrap();
        assert_eq!(offered(&mut m, "a"), vec![PageItem::TurnOn]);
        assert_eq!(
            offered(&mut m, "c"),
            vec![PageItem::TurnOn, PageItem::Remove],
            "an added one, off in the configuration"
        );
        assert_eq!(offered(&mut m, "d"), vec![PageItem::Remove]);
        assert_eq!(
            m.identity_page().unwrap().needs_on,
            None,
            "a partly removed page is Remove alone"
        );
        open_page(&mut m, "c");
        assert_eq!(
            m.identity_page().unwrap().needs_on,
            Some(UiText::IdentityDefaultNeedsOn)
        );
        assert_eq!(
            m.act(IdentityIntent::TurnOn(key("b")), false),
            FrontOutcome::Unchanged,
            "an act naming one that is on does nothing"
        );
        assert_eq!(
            m.act(IdentityIntent::TurnOn(key("c")), false),
            FrontOutcome::SettingEnabled {
                key: key("c"),
                on: true
            }
        );
    }

    /// Cards §5.2 and §5.7.6, and human-client-ui.md §13: a Turn off done
    /// shows `ConfirmIdentityOff` with Undo, switches nothing, leaves focus
    /// on the overflow button, which now holds Turn on and no Remove; the
    /// identity is listed as off, `IdentityUnavailable` on its row and in
    /// its switcher row, and its composer cannot send, its page still
    /// shown. Mutation: `shown_state` returning the session's state -- the
    /// row of an identity whose session is still leased says nothing.
    #[test]
    fn an_identity_that_is_off_is_listed_as_off_and_cannot_send() {
        let ab = ["a", "b"];
        let mut m = model(&ab, Some("b"));
        m.start(Some(key("a")));
        m.profile_told(facts(&ab, &[], Some("b"))).unwrap();
        open_page(&mut m, "a");
        let asked = m.focus_request();
        m.act(IdentityIntent::TurnOff(key("a")), false);
        m.profile_told(facts(&ab, &["a"], Some("b"))).unwrap();
        m.enabled_ended(&key("a"), false, DefaultEnding::Done);
        assert_eq!(
            snackbar(&m),
            Some(format!("The identity {} is now turned off", name("a")))
        );
        assert_eq!(
            m.change_undo(),
            Some(SnackbarUndo {
                text: UiText::Undo,
                enabled: true
            })
        );
        assert_eq!(m.front(), Some(&key("a")), "it stays in front");
        assert_eq!(m.switch_snackbar(), None);
        assert_ne!(m.focus_request(), asked, "the end asks, the view keeps it");
        assert_eq!(
            focus(&m),
            Some(IdentityFocus::ChangeEnded {
                button_left: true,
                undo: true
            })
        );
        let page = m.identity_page().unwrap();
        assert_eq!(
            page.overflow.iter().map(|i| i.item).collect::<Vec<_>>(),
            vec![PageItem::TurnOn],
            "Turn on, and no Remove"
        );
        assert_eq!(page.changing, None, "ended");

        let off = Some(format!("{} cannot send or receive right now.", name("a")));
        let rows = m.your_identities().unwrap().rows;
        assert_eq!(rows[0].state.as_ref().map(Said::english), off, "listed");
        assert_eq!(rows[1].state, None);
        let switcher = m.switcher().unwrap();
        assert_eq!(switcher.rows[0].state.as_ref().map(Said::english), off);
        let composer = m.composer(&key("a")).unwrap();
        assert_eq!(composer.line.as_ref().map(Said::english), off);
        assert!(
            matches!(&composer.send, SendControl::Disabled { reason: Some(r), .. } if Some(r.english()) == off),
            "{composer:?}"
        );
        assert!(m.front_is_off());
        assert!(
            matches!(
                m.composer(&key("b")).unwrap().send,
                SendControl::Enabled { .. }
            ),
            "the other identity sends"
        );

        // Turned on again by the list: listed as on, sending.
        m.profile_told(facts(&ab, &[], Some("b"))).unwrap();
        assert_eq!(m.your_identities().unwrap().rows[0].state, None);
        assert!(!m.front_is_off());
    }

    /// Cards §5.2: the Undo of a Turn off turns the identity on again,
    /// closes the snackbar, asks focus for the overflow button and, done,
    /// shows nothing; a Turn on done shows `ConfirmIdentityOn` and offers
    /// no Undo. Mutation: a Turn on done offering Undo.
    #[test]
    fn a_turn_offs_undo_turns_it_on_and_a_turn_on_offers_no_undo() {
        let ab = ["a", "b"];
        let mut m = model(&ab, Some("b"));
        m.profile_told(facts(&ab, &[], Some("b"))).unwrap();
        turn_off_done(&mut m, &ab, "b");
        let (id, _) = m.change_snackbar().unwrap();
        assert_eq!(
            m.act(IdentityIntent::UndoChange(id), false),
            FrontOutcome::SettingEnabled {
                key: key("a"),
                on: true
            }
        );
        assert_eq!(snackbar(&m), None, "the snackbar closes");
        assert_eq!(focus(&m), Some(IdentityFocus::OverflowButton));
        assert_eq!(m.changed_page(), Some(&key("a")));
        m.enabled_ended(&key("a"), false, DefaultEnding::Done);
        assert!(
            m.identity_page().unwrap().changing.is_some(),
            "an end of the other direction ends nothing"
        );
        m.profile_told(facts(&ab, &[], Some("b"))).unwrap();
        m.enabled_ended(&key("a"), true, DefaultEnding::Done);
        assert_eq!(snackbar(&m), None, "an Undo done says nothing");
        assert_eq!(
            m.identity_page()
                .unwrap()
                .overflow
                .iter()
                .map(|i| i.item)
                .collect::<Vec<_>>(),
            vec![PageItem::MakeDefault, PageItem::TurnOff]
        );

        turn_off_done(&mut m, &ab, "b");
        assert_eq!(
            m.act(IdentityIntent::TurnOn(key("a")), false),
            FrontOutcome::SettingEnabled {
                key: key("a"),
                on: true
            }
        );
        m.profile_told(facts(&ab, &[], Some("b"))).unwrap();
        m.enabled_ended(&key("a"), true, DefaultEnding::Done);
        assert_eq!(
            snackbar(&m),
            Some(format!("The identity {} is now turned on", name("a")))
        );
        assert_eq!(m.change_undo(), None);
    }

    /// Cards §5.2, "When the device refuses" and "While a change runs": a
    /// refused Turn off or Turn on names its identity with the text for
    /// what was asked, says nothing was changed and offers no Undo; one
    /// whose end is not known says so; a Turn off's refused Undo is a Turn
    /// on's refusal. Mutation: the Turn on forms written as the Turn off
    /// ones.
    #[test]
    fn a_refused_or_unknown_turn_names_its_identity_and_its_direction() {
        let ab = ["a", "b"];
        let cases = [
            (
                false,
                DefaultEnding::Refused,
                "Could not turn off the identity {}. Nothing was changed.",
            ),
            (
                false,
                DefaultEnding::Unknown,
                "Could not tell whether the identity {} is now turned off. This page shows the result once it is known.",
            ),
        ];
        for (on, ending, text) in cases {
            let mut m = model(&ab, Some("b"));
            m.profile_told(facts(&ab, &[], Some("b"))).unwrap();
            open_page(&mut m, "a");
            m.act(IdentityIntent::TurnOff(key("a")), false);
            m.enabled_ended(&key("a"), on, ending);
            assert_eq!(snackbar(&m), Some(text.replace("{}", &name("a"))));
            assert_eq!(m.change_undo(), None);
            assert!(m.identity_page().unwrap().changing.is_none());
        }
        for (ending, text) in [
            (
                DefaultEnding::Refused,
                "Could not turn on the identity {}. Nothing was changed.",
            ),
            (
                DefaultEnding::Unknown,
                "Could not tell whether the identity {} is now turned on. This page shows the result once it is known.",
            ),
        ] {
            let mut m = model(&ab, Some("b"));
            m.profile_told(facts(&ab, &["a"], Some("b"))).unwrap();
            open_page(&mut m, "a");
            m.act(IdentityIntent::TurnOn(key("a")), false);
            m.enabled_ended(&key("a"), true, ending);
            assert_eq!(snackbar(&m), Some(text.replace("{}", &name("a"))));

            let mut m = model(&ab, Some("b"));
            m.profile_told(facts(&ab, &[], Some("b"))).unwrap();
            turn_off_done(&mut m, &ab, "b");
            let (id, _) = m.change_snackbar().unwrap();
            m.act(IdentityIntent::UndoChange(id), false);
            m.enabled_ended(&key("a"), true, ending);
            assert_eq!(
                snackbar(&m),
                Some(text.replace("{}", &name("a"))),
                "the Undo's"
            );
        }
    }

    /// Cards §5.2, "While a change runs": while a Turn off runs its
    /// page's button reads `IdentityChanging`, every identity's Make
    /// default, Turn off, Turn on and Remove are disabled, and acts of
    /// them send nothing. Mutation: Turn on left enabled while a change
    /// runs. The shown Undo is
    /// `while_a_turn_runs_a_make_defaults_shown_undo_is_disabled`'s.
    #[test]
    fn while_a_turn_runs_every_change_item_is_disabled() {
        let abc = ["a", "b", "c"];
        let mut m = model(&abc, Some("c"));
        m.profile_told(facts(&abc, &["b"], Some("c"))).unwrap();
        open_page(&mut m, "a");
        m.act(IdentityIntent::TurnOff(key("a")), false);
        let page = m.identity_page().unwrap();
        assert_eq!(
            page.changing.map(|s| s.english()),
            Some(format!("Changing {}", name("a")))
        );
        assert!(page.overflow.iter().all(|i| i.disabled));
        assert!(!page.overflow.is_empty(), "the menu still opens");
        m.act(IdentityIntent::ClosePage, false);
        m.act(IdentityIntent::OpenRow(key("b")), false);
        let b = m.identity_page().unwrap();
        assert_eq!(
            b.overflow.iter().map(|i| i.item).collect::<Vec<_>>(),
            vec![PageItem::TurnOn, PageItem::Remove]
        );
        assert!(b.overflow.iter().all(|i| i.disabled));
        for act in [
            IdentityIntent::TurnOn(key("b")),
            IdentityIntent::MakeDefault(key("a")),
            IdentityIntent::TurnOff(key("a")),
            IdentityIntent::Remove(key("b")),
        ] {
            assert_eq!(m.act(act, false), FrontOutcome::Unchanged);
        }
    }

    /// Cards §5.2, "While a change runs": the Undo of a Make default
    /// still shown is disabled while a Turn off starts after it, and
    /// enabled before. Mutation: the Undo's `enabled` read from anything
    /// but a change running.
    #[test]
    fn while_a_turn_runs_a_make_defaults_shown_undo_is_disabled() {
        let abc = ["a", "b", "c"];
        let mut m = model(&abc, Some("a"));
        m.profile_told(facts(&abc, &[], Some("a"))).unwrap();
        make_default_ended_on_the_list(&mut m, &abc, "c");
        m.profile_told(facts(&abc, &[], Some("c"))).unwrap();
        assert_eq!(
            m.change_undo().map(|u| u.enabled),
            Some(true),
            "the premise: the Make default's Undo is shown"
        );
        m.act(IdentityIntent::ClosePage, false);
        open_page(&mut m, "a");
        m.act(IdentityIntent::TurnOff(key("a")), false);
        assert!(m.identity_page().unwrap().changing.is_some(), "a Turn runs");
        assert_eq!(m.change_undo().map(|u| u.enabled), Some(false));
    }

    /// Acceptance 25's sequence: Make default `b`, Turn off the first, then
    /// Make default of the first is not offered (it is off) and Remove of
    /// `b` is not offered (the default, and the one identity on): no
    /// sequence leaves a default that is off or no identity on.
    #[test]
    fn no_sequence_leaves_a_default_that_is_off_or_no_identity_on() {
        let ab = ["a", "b"];
        let mut m = model(&ab, Some("a"));
        m.profile_told(facts(&ab, &[], Some("a"))).unwrap();
        make_default_done(&mut m, &ab, "b");
        assert!(m.change_undo().is_some(), "Make default's Undo, to `a`");
        m.profile_told(facts(&ab, &[], Some("b"))).unwrap();
        turn_off_done(&mut m, &ab, "b");
        assert!(m.change_undo().is_some(), "the Turn off's own Undo");
        assert_eq!(offered(&mut m, "a"), vec![PageItem::TurnOn]);
        assert!(!m.can_make_default(&key("a")));
        assert_eq!(offered(&mut m, "b"), vec![], "nor Remove of `b`");
        assert!(!m.can_remove(&key("b")));
    }

    /// Cards §5.2, "While a change runs": a change that ends while a
    /// snackbar's Undo is held asks focus from that Undo, naming whether
    /// the end's snackbar has an Undo of its own (Turn on's has none, Make
    /// default's has) and whether the page's button is left; every end
    /// asks, even with no Undo held and the button left, for the open
    /// menu. Mutations: the ask dropped when the button is left and no
    /// Undo was held; `undo` read before the end's snackbar replaced the
    /// held one.
    #[test]
    fn a_change_ending_under_a_held_undo_asks_focus_from_it() {
        let ab = ["a", "b"];
        for ending in [DefaultEnding::Done, DefaultEnding::Refused] {
            let mut m = model(&ab, Some("b"));
            m.profile_told(facts(&ab, &[], Some("b"))).unwrap();
            turn_off_done(&mut m, &ab, "b");
            assert!(m.change_undo().is_some_and(|u| u.enabled), "control");
            m.act(IdentityIntent::TurnOn(key("a")), false);
            assert_eq!(m.change_undo().map(|u| u.enabled), Some(false), "held");
            let off = if ending == DefaultEnding::Done {
                &[][..]
            } else {
                &["a"][..]
            };
            m.profile_told(facts(&ab, off, Some("b"))).unwrap();
            m.enabled_ended(&key("a"), true, ending);
            assert_eq!(m.change_undo(), None, "{ending:?}: no Undo of its own");
            assert_eq!(
                focus(&m),
                Some(IdentityFocus::ChangeEnded {
                    button_left: true,
                    undo: false
                }),
                "{ending:?}"
            );
        }

        let abc = ["a", "b", "c"];
        let mut m = model(&abc, Some("a"));
        make_default_ended_on_the_list(&mut m, &abc, "b");
        open_page(&mut m, "c");
        m.act(IdentityIntent::MakeDefault(key("c")), false);
        assert_eq!(m.change_undo().map(|u| u.enabled), Some(false), "held");
        m.held_changed(holding(&abc, Some("c"))).unwrap();
        m.default_ended(&key("c"), DefaultEnding::Done);
        assert!(m.change_undo().is_some_and(|u| u.enabled), "its own Undo");
        assert!(
            matches!(
                focus(&m),
                Some(IdentityFocus::ChangeEnded { undo: true, .. })
            ),
            "{:?}",
            focus(&m)
        );

        // No Undo held, the button left: still asked, for the open menu
        // (cards §5.2), naming the button left.
        let mut m = model(&ab, Some("b"));
        m.profile_told(facts(&ab, &[], Some("b"))).unwrap();
        open_page(&mut m, "a");
        m.act(IdentityIntent::TurnOff(key("a")), false);
        m.profile_told(facts(&ab, &["a"], Some("b"))).unwrap();
        m.enabled_ended(&key("a"), false, DefaultEnding::Done);
        assert!(m.change_undo().is_some(), "control: it ended done");
        assert_eq!(
            focus(&m),
            Some(IdentityFocus::ChangeEnded {
                button_left: true,
                undo: true
            })
        );
    }

    /// Cards §5.2, "When a snackbar goes while its Undo has focus": an
    /// Undo's snackbar closing at its 2 minutes says the Undo went, held
    /// (its change running) or not; a snackbar with no Undo closing says
    /// nothing. Mutations: said only while a change runs (the j337 rule);
    /// said for any change snackbar.
    #[test]
    fn an_undos_snackbar_closing_at_its_time_says_it_went_held_or_not() {
        let ab = ["a", "b"];
        for held in [true, false] {
            let mut m = model(&ab, Some("b"));
            m.profile_told(facts(&ab, &[], Some("b"))).unwrap();
            turn_off_done(&mut m, &ab, "b");
            if held {
                m.act(IdentityIntent::TurnOn(key("a")), false);
            }
            assert_eq!(m.change_undo().map(|u| u.enabled), Some(!held));
            let before = m.undo_went();
            let (id, _) = m.change_snackbar().unwrap();
            m.act(IdentityIntent::SnackbarClosed(id), false);
            assert_eq!(m.change_snackbar(), None);
            assert!(m.undo_went() > before, "held {held}");
        }

        // Turn on's snackbar has no Undo: its close says nothing.
        let mut m = model(&ab, Some("b"));
        m.profile_told(facts(&ab, &[], Some("b"))).unwrap();
        turn_off_done(&mut m, &ab, "b");
        m.act(IdentityIntent::TurnOn(key("a")), false);
        m.profile_told(facts(&ab, &[], Some("b"))).unwrap();
        m.enabled_ended(&key("a"), true, DefaultEnding::Done);
        assert_eq!(m.change_undo(), None, "control: no Undo");
        let (before, asked) = (m.undo_went(), m.focus_request());
        let (id, _) = m.change_snackbar().unwrap();
        m.act(IdentityIntent::SnackbarClosed(id), false);
        assert_eq!(m.change_snackbar(), None, "control: closed");
        assert_eq!(m.undo_went(), before, "no Undo: nothing went");
        assert_eq!(m.focus_request(), asked, "nor asked");
    }

    /// Cards §5.2, "When a snackbar goes while its Undo has focus", for
    /// Switch back: a change's end whose snackbar takes the switch's place
    /// -- Make default chosen on `c`'s page, the person back on Chats and
    /// a switch made while it runs -- says the switch's snackbar went.
    /// Mutation: `show_change` closing it without the mark.
    #[test]
    fn a_changes_end_in_the_switch_snackbars_place_says_it_went() {
        let abc = ["a", "b", "c"];
        let mut m = model(&abc, Some("a"));
        open_page(&mut m, "c");
        assert_eq!(
            m.act(IdentityIntent::MakeDefault(key("c")), false),
            FrontOutcome::SettingDefault(key("c"))
        );
        m.act(IdentityIntent::ClosePage, false);
        m.act(IdentityIntent::CloseIdentities, false);
        m.act(IdentityIntent::OpenSwitcher, false);
        assert!(matches!(
            m.act(IdentityIntent::Choose(key("b")), false),
            FrontOutcome::Switched(_)
        ));
        assert!(m.switch_snackbar().is_some(), "control: up");
        assert_eq!(m.switch_went(), None, "control: no going yet");
        m.held_changed(holding(&abc, Some("c"))).unwrap();
        m.default_ended(&key("c"), DefaultEnding::Done);
        assert!(m.change_snackbar().is_some(), "control: the end's");
        assert_eq!(m.switch_snackbar(), None, "in its place");
        assert!(m.switch_went().is_some(), "a going");
    }

    /// Cards §5.2, "When a snackbar goes while its Undo has focus": a Make
    /// default's Undo withdrawn by a held list -- the previous default, in
    /// front, removed outside the app, whose leaving's snackbar then shows
    /// (§5.2, "Where it lands") -- or by an endpoint list that answers
    /// says it went, and so does the leaving's snackbar replacing it while
    /// the Undo still stands. With the list open under the page, the
    /// leaving also marks its row (`row_left`, F22): the going is a mark
    /// of its own too, beside the one focus request, so neither the
    /// leaving nor a request asked in the same update can take it away.
    /// Mutations: dropped from `withdraw_undo`; dropped from
    /// `show_change`.
    #[test]
    fn an_undo_withdrawn_or_replaced_says_it_went() {
        let abc = ["a", "b", "c"];
        // The previous default, in front, removed outside the app: the
        // held list withdraws the Undo, then the leaving's snackbar shows
        // and its focus is asked from the rows.
        let mut m = model(&abc, Some("b"));
        make_default_done(&mut m, &abc, "c");
        assert!(m.change_undo().is_some(), "control");
        let (before, marked) = (m.undo_went(), m.row_left());
        let without_b: Vec<_> = holding(&abc, Some("c"))
            .into_iter()
            .filter(|h| h.key != key("b"))
            .collect();
        m.held_changed(without_b).unwrap();
        m.left(&key("b"));
        assert_eq!(m.change_undo(), None, "withdrawn");
        assert!(m.undo_went() > before, "it went");
        assert!(
            snackbar(&m).is_some_and(|t| t.contains("removed")),
            "replaced"
        );
        assert!(m.row_left() > marked, "F22 marks its row too");
        assert_eq!(
            m.identity_page().map(|p| p.key),
            Some(key("c")),
            "the page stays"
        );

        // Replaced, not withdrawn: the identity in front removed outside
        // the app while the Undo's previous default stays held, so only
        // the leaving's snackbar takes the Undo away.
        // `a` in front and the default; `b` made it, then `c`, whose Undo
        // makes `b` the default again.
        let mut m = model(&abc, Some("a"));
        make_default_done(&mut m, &abc, "b");
        make_default_done(&mut m, &abc, "c");
        assert!(m.change_undo().is_some(), "control");
        let before = m.undo_went();
        let without_a: Vec<_> = holding(&abc, Some("c"))
            .into_iter()
            .filter(|h| h.key != key("a"))
            .collect();
        m.held_changed(without_a).unwrap();
        assert!(m.change_undo().is_some(), "control: not withdrawn");
        m.left(&key("a"));
        assert!(snackbar(&m).is_some_and(|t| t.contains("removed")));
        assert_eq!(m.identity_page().map(|p| p.key), Some(key("c")));
        assert_eq!(m.change_undo(), None, "replaced");
        assert!(m.undo_went() > before, "it went");

        // An endpoint list with the previous default off.
        let mut m = model(&abc, Some("c"));
        make_default_done(&mut m, &abc, "b");
        m.profile_told(facts(&abc, &[], Some("b"))).unwrap();
        let before = m.undo_went();
        assert!(m.change_undo().is_some(), "control: on, kept");
        m.profile_told(facts(&abc, &["c"], Some("b"))).unwrap();
        assert_eq!(m.change_snackbar(), None, "withdrawn");
        assert!(m.undo_went() > before, "it went");
    }

    /// Cards §6.2: a change's snackbar shown on an identity's page lives
    /// while the person stays on it and closes, with the Undo it offers,
    /// when they leave its page -- Back to the list, another row's page,
    /// Your identities closed, the own card left -- and coming back to
    /// the page does not show it again. Leaving is not an Undo gone
    /// (§5.2, "When a snackbar goes while its Undo has focus": focus goes
    /// where the way of leaving puts it), so `undo_went` stays. Mutation:
    /// `keep_change_snackbar_on_its_page` returning at once -- the
    /// snackbar and its Undo kept on the list; its drop marking the Undo
    /// gone -- `undo_went` moved.
    #[test]
    fn leaving_the_page_closes_its_change_snackbar_and_its_undo() {
        let ab = ["a", "b"];
        let leavings: [(&str, &[IdentityIntent]); 3] = [
            ("Back", &[IdentityIntent::ClosePage]),
            ("Your identities closed", &[IdentityIntent::CloseIdentities]),
            (
                "another row's page",
                &[IdentityIntent::ClosePage, IdentityIntent::OpenRow(key("a"))],
            ),
        ];
        for (how, acts) in leavings {
            let mut m = model(&ab, Some("a"));
            make_default_done(&mut m, &ab, "b");
            assert!(m.change_undo().is_some(), "{how}: control");
            assert!(snackbar(&m).is_some(), "{how}: control");
            // Staying: another act on the page keeps it.
            m.act(IdentityIntent::OpenIdentities, false);
            assert!(m.change_undo().is_some(), "{how}: kept while on the page");
            let went = m.undo_went();
            for act in acts {
                m.act(act.clone(), false);
            }
            assert_eq!(m.change_snackbar(), None, "{how}: closed");
            assert_eq!(m.change_undo(), None, "{how}: its Undo with it");
            assert_eq!(m.undo_went(), went, "{how}: leaving decides focus");
            // Back on the page: nothing shown again.
            open_page(&mut m, "b");
            assert_eq!(m.change_snackbar(), None, "{how}: not shown again");
        }

        // The own card: shown while the view says it is open, closed once
        // it says the page was left.
        let mut m = model(&ab, None);
        m.act(IdentityIntent::OwnCard(Some(key("a"))), false);
        assert_eq!(
            m.act(IdentityIntent::MakeDefault(key("a")), false),
            FrontOutcome::SettingDefault(key("a"))
        );
        m.held_changed(holding(&ab, Some("a"))).unwrap();
        m.default_ended(&key("a"), DefaultEnding::Done);
        assert!(snackbar(&m).is_some(), "control: shown on the own card");
        m.held_changed(holding(&ab, Some("a"))).unwrap();
        assert!(snackbar(&m).is_some(), "control: a list told keeps it");
        let went = m.undo_went();
        m.act(IdentityIntent::OwnCard(None), false);
        assert_eq!(m.change_snackbar(), None, "own card left: closed");
        assert_eq!(m.undo_went(), went);
        m.act(IdentityIntent::OwnCard(Some(key("a"))), false);
        assert_eq!(m.change_snackbar(), None, "not shown again");
    }

    /// Cards §5.2: leaving the page does not stop a running change; its
    /// end's snackbar shows where the person then is. Shown on no
    /// identity's page (the list), it is not §6.2's rule's and stays
    /// through acts that open no page; shown on another identity's page,
    /// it is that page's and closes when that one is left. Mutations:
    /// `show_change` recording the page the change ran on, not the page
    /// shown -- the end's snackbar shown on the list dropped at once;
    /// recording no page -- the end's snackbar kept after b's page is
    /// left.
    #[test]
    fn a_change_left_running_shows_its_end_where_the_person_is() {
        let ab = ["a", "b"];
        // Left for the list.
        let mut m = model(&ab, Some("a"));
        open_page(&mut m, "b");
        m.act(IdentityIntent::MakeDefault(key("b")), false);
        m.act(IdentityIntent::ClosePage, false);
        assert!(m.identities_open() && m.identity_page().is_none());
        m.held_changed(holding(&ab, Some("b"))).unwrap();
        m.default_ended(&key("b"), DefaultEnding::Done);
        assert!(snackbar(&m).is_some(), "its end shows on the list");
        assert!(m.change_undo().is_some(), "with its Undo");
        m.act(IdentityIntent::OpenSwitcher, false);
        m.act(IdentityIntent::CloseSwitcher, false);
        assert!(m.change_undo().is_some(), "no page left: kept");

        // Left for another identity's page: that page's.
        let mut m = model(&ab, Some("b"));
        m.profile_told(facts(&ab, &[], Some("b"))).unwrap();
        open_page(&mut m, "a");
        assert_eq!(
            m.act(IdentityIntent::TurnOff(key("a")), false),
            FrontOutcome::SettingEnabled {
                key: key("a"),
                on: false
            }
        );
        m.act(IdentityIntent::ClosePage, false);
        m.act(IdentityIntent::OpenRow(key("b")), false);
        m.profile_told(facts(&ab, &["a"], Some("b"))).unwrap();
        m.enabled_ended(&key("a"), false, DefaultEnding::Done);
        assert!(snackbar(&m).is_some(), "its end shows on b's page");
        let went = m.undo_went();
        m.act(IdentityIntent::ClosePage, false);
        assert_eq!(m.change_snackbar(), None, "b's page left: closed");
        assert_eq!(m.undo_went(), went);
    }

    /// The held list `holding(tags, default)` without `gone`.
    fn without(tags: &[&str], default: Option<&str>, gone: &str) -> Vec<HeldIdentity> {
        holding(tags, default)
            .into_iter()
            .filter(|h| h.key != key(gone))
            .collect()
    }

    /// The change snackbar's template and its `identity` value.
    fn said(m: &Identities) -> Option<(UiText, Option<String>)> {
        m.change_snackbar().map(|(_, s)| {
            (
                s.text,
                s.values
                    .iter()
                    .find(|(k, _)| *k == "identity")
                    .map(|(_, v)| v.clone()),
            )
        })
    }

    /// Cards §5.2 and F22 in one update: Make default of c from c's page,
    /// then, as the root applies one batch, the held list without b and,
    /// in either order, b's leaving by the rule and c's change ended
    /// done -- with Your identities shown (c's page closed) and with c's
    /// page still shown over it. Both survive: the slot holds the end's
    /// `ChangeEnded`, and the leaving's mark (`row_left`) moved, naming b
    /// as the row left and c as the row after; the end's snackbar and its
    /// Undo stay. Mutation: `land` asking the leaving's focus in the slot
    /// again (`ask_focus(IdentityFocus::Row)` in place of the mark) --
    /// `ChangeEnded` is lost where the leaving comes second.
    #[test]
    fn a_leaving_and_a_change_end_in_one_update_both_ask_in_either_order() {
        let abc = ["a", "b", "c"];
        for page_shown in [false, true] {
            for end_first in [false, true] {
                let how = format!("page shown {page_shown}, end first {end_first}");
                let mut m = model(&abc, Some("a"));
                open_page(&mut m, "c");
                assert_eq!(
                    m.act(IdentityIntent::MakeDefault(key("c")), false),
                    FrontOutcome::SettingDefault(key("c"))
                );
                if !page_shown {
                    m.act(IdentityIntent::ClosePage, false);
                }
                let marked = m.row_left();
                m.held_changed(without(&abc, Some("c"), "b")).unwrap();
                if end_first {
                    m.default_ended(&key("c"), DefaultEnding::Done);
                    m.left(&key("b"));
                } else {
                    m.left(&key("b"));
                    m.default_ended(&key("c"), DefaultEnding::Done);
                }
                assert!(
                    matches!(
                        focus(&m),
                        Some(IdentityFocus::ChangeEnded { undo: true, .. })
                    ),
                    "{how}: the end's request: {:?}",
                    focus(&m)
                );
                assert!(m.row_left() > marked, "{how}: the leaving's mark");
                assert_eq!(m.focus_from(), Some(&key("b")), "{how}");
                assert_eq!(m.focus_row(), Some(&key("c")), "{how}");
                assert_eq!(
                    m.identity_page().map(|p| p.key),
                    page_shown.then(|| key("c")),
                    "{how}"
                );
                assert_eq!(
                    said(&m),
                    Some((UiText::ConfirmDefaultSet, Some(name("c")))),
                    "{how}"
                );
                assert!(m.change_undo().is_some(), "{how}: with its Undo");
            }
        }
    }

    /// Cards §5.2 as d6e3be5ce writes it, "When its identity leaves while it runs": whether the
    /// change's identity is held is read once, at its end. Not held then,
    /// whichever end it reaches, Make default and Turn on alike, the end
    /// shows no snackbar, offers no Undo and asks no focus: F22's `Row`,
    /// asked by the leaving, stays the request. Also in the root's
    /// one-turn order, the end told before the leaving. A held Undo of an
    /// earlier snackbar is enabled again. Control: the identity held
    /// again before the end -- `ConfirmDefaultSet` naming it, with its
    /// Undo. Mutation: the check in `change_ended` removed -- the end
    /// shows `ConfirmDefaultSet` naming b, the identity no longer held,
    /// and `ChangeEnded` replaces `Row`.
    #[test]
    fn a_change_whose_identity_left_while_it_ran_ends_with_nothing_shown() {
        let abc = ["a", "b", "c"];
        let endings = [
            DefaultEnding::Done,
            DefaultEnding::Refused,
            DefaultEnding::Unknown,
        ];
        let left_then = |m: &mut Identities, how: &str| {
            assert_eq!(focus(m), Some(IdentityFocus::Row), "{how}: F22's");
            assert!(m.identities_open() && m.identity_page().is_none(), "{how}");
            assert_eq!(m.focus_row(), Some(&key("c")), "{how}");
        };
        for ending in endings {
            let how = format!("Make default, {ending:?}");
            let mut m = model(&abc, Some("a"));
            open_page(&mut m, "b");
            assert_eq!(
                m.act(IdentityIntent::MakeDefault(key("b")), false),
                FrontOutcome::SettingDefault(key("b"))
            );
            m.held_changed(without(&abc, Some("a"), "b")).unwrap();
            m.left(&key("b"));
            left_then(&mut m, &how);
            m.default_ended(&key("b"), ending);
            assert_eq!(said(&m), None, "{how}: no snackbar");
            assert_eq!(m.change_undo(), None, "{how}: no Undo");
            assert_eq!(focus(&m), Some(IdentityFocus::Row), "{how}: not moved");

            let how = format!("Turn on, {ending:?}");
            let mut m = model(&abc, Some("a"));
            m.profile_told(facts(&abc, &["b"], Some("a"))).unwrap();
            open_page(&mut m, "b");
            assert_eq!(
                m.act(IdentityIntent::TurnOn(key("b")), false),
                FrontOutcome::SettingEnabled {
                    key: key("b"),
                    on: true
                }
            );
            m.held_changed(without(&abc, Some("a"), "b")).unwrap();
            m.left(&key("b"));
            left_then(&mut m, &how);
            m.enabled_ended(&key("b"), true, ending);
            assert_eq!(said(&m), None, "{how}: no snackbar");
            assert_eq!(focus(&m), Some(IdentityFocus::Row), "{how}: not moved");
        }

        // The root's one-turn order: the held list, the end, the facts,
        // then the leaving.
        let mut m = model(&abc, Some("a"));
        open_page(&mut m, "b");
        m.act(IdentityIntent::MakeDefault(key("b")), false);
        m.held_changed(without(&abc, None, "b")).unwrap();
        m.default_ended(&key("b"), DefaultEnding::Done);
        assert_eq!(said(&m), None, "one turn: no snackbar");
        let _ = m.profile_told(facts(&["a", "c"], &[], Some("b")));
        m.left(&key("b"));
        assert_eq!(said(&m), None);
        assert_eq!(focus(&m), Some(IdentityFocus::Row));

        // A held Undo: c's Make default ended on the list with its Undo,
        // then Make default of b, which leaves while it runs.
        let mut m = model(&abc, Some("a"));
        make_default_ended_on_the_list(&mut m, &abc, "c");
        let undo = m.change_snackbar().map(|(id, _)| id);
        open_page(&mut m, "b");
        m.act(IdentityIntent::MakeDefault(key("b")), false);
        assert_eq!(
            m.change_undo().map(|u| u.enabled),
            Some(false),
            "control: held while it runs"
        );
        m.held_changed(without(&abc, Some("c"), "b")).unwrap();
        m.left(&key("b"));
        m.default_ended(&key("b"), DefaultEnding::Done);
        assert_eq!(m.change_snackbar().map(|(id, _)| id), undo, "c's stays");
        assert_eq!(
            m.change_undo(),
            Some(SnackbarUndo {
                text: UiText::Undo,
                enabled: true
            }),
            "named Undo again"
        );

        // Control: b held again before the end.
        let mut m = model(&abc, Some("a"));
        open_page(&mut m, "b");
        m.act(IdentityIntent::MakeDefault(key("b")), false);
        m.held_changed(without(&abc, Some("a"), "b")).unwrap();
        m.left(&key("b"));
        m.held_changed(holding(&abc, Some("b"))).unwrap();
        m.default_ended(&key("b"), DefaultEnding::Done);
        assert_eq!(
            said(&m),
            Some((UiText::ConfirmDefaultSet, Some(name("b")))),
            "control: held at the end"
        );
        assert!(m.change_undo().is_some(), "control: with its Undo");
        assert!(matches!(focus(&m), Some(IdentityFocus::ChangeEnded { .. })));
    }

    /// Cards §5.2: a default's Undo acts on the identity it makes the
    /// default again, not on the page it was chosen on. b made the
    /// default from c, then its Undo pressed, which asks c back; while
    /// it runs one identity leaves, and the Undo ends refused. b gone, c
    /// held: `IdentityChangeFailedDefault` names c. c gone: the end shows
    /// nothing, and the leaving's own snackbar (c in front) stays. Mutation: `identity` answering the page for an Undo -- b
    /// gone shows nothing.
    #[test]
    fn a_defaults_undo_is_judged_by_the_identity_it_gives_back() {
        let abc = ["a", "b", "c"];
        for (gone, shown) in [
            (
                "b",
                Some((UiText::IdentityChangeFailedDefault, Some(name("c")))),
            ),
            ("c", None),
        ] {
            let mut m = model(&abc, Some("c"));
            make_default_ended_on_the_list(&mut m, &abc, "b");
            let id = m.change_snackbar().map(|(id, _)| id).unwrap();
            assert_eq!(
                m.act(IdentityIntent::UndoChange(id), false),
                FrontOutcome::SettingDefault(key("c"))
            );
            m.held_changed(without(&abc, Some("b"), gone)).unwrap();
            m.left(&key(gone));
            let before = said(&m);
            m.default_ended(&key("c"), DefaultEnding::Refused);
            // Shown nothing: the leaving's own snackbar, if any, stays.
            assert_eq!(said(&m), shown.or(before), "{gone} gone");
        }
    }
}
