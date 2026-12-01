// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! Make default and its Undo (design/2026-10-21-contact-cards.md §5.2:
//! Make default, "A default that is no identity", "When the device
//! refuses", "While a change runs"; design/2026-11-04-identities.md §6.2
//! and §11 F31): what a change of the default shows while it runs, the
//! snackbar each of its ends shows, and the Undo that moves the default
//! back. Presentation state, no I/O: [`crate::Identities`] starts a
//! change, the root sets the default and tells how it ended
//! ([`DefaultEnding`]).

use crate::identities::{IdentityKey, Said};
use crate::labels::UiText;

/// How a change of the default ended, as the root tells it
/// ([`crate::Identities::default_ended`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DefaultEnding {
    /// The device made it, or the list read back after a lost answer
    /// shows it made. Told after the held list that shows the new
    /// default.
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
}

/// A change of the default, from the moment it is chosen until the root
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
    /// The endpoint the change makes the default.
    pub(crate) const fn to(&self) -> &IdentityKey {
        match &self.kind {
            ChangeKind::Make { .. } => &self.page,
            ChangeKind::Undo { previous } => &previous.key,
        }
    }

    /// The overflow button's accessible name while it runs:
    /// `IdentityChanging`, its one-identity form with one held.
    pub(crate) fn changing(&self, one_held: bool) -> Said {
        if one_held {
            Said::of(UiText::IdentityChangingOne)
        } else {
            Said::of(UiText::IdentityChanging).with("identity", self.name.clone())
        }
    }

    /// The snackbar of how it ended: an Undo that is done shows none.
    /// A refusal or an unknown end of an Undo names the identity it would
    /// have made the default again (identities §6.2, F31), and a route
    /// that is no identity by the form that names none.
    pub(crate) fn end_said(&self, ending: DefaultEnding, one_held: bool) -> Option<Said> {
        let (failed_one, failed, unknown_one, unknown) = (
            UiText::IdentityChangeFailedDefaultOne,
            UiText::IdentityChangeFailedDefault,
            UiText::IdentityChangeUnknownDefaultOne,
            UiText::IdentityChangeUnknownDefault,
        );
        let named = match &self.kind {
            ChangeKind::Make { .. } => Some(self.name.clone()),
            ChangeKind::Undo { previous } => previous.name.clone(),
        }
        .filter(|_| !one_held);
        let said = |one: UiText, many: UiText| {
            Some(named.as_ref().map_or_else(
                || Said::of(one),
                |n| Said::of(many).with("identity", n.clone()),
            ))
        };
        match (ending, &self.kind) {
            (DefaultEnding::Done, ChangeKind::Undo { .. }) => None,
            (DefaultEnding::Done, ChangeKind::Make { .. }) => {
                said(UiText::ConfirmDefaultSetOne, UiText::ConfirmDefaultSet)
            }
            (DefaultEnding::Refused, _) => said(failed_one, failed),
            (DefaultEnding::Unknown, _) => said(unknown_one, unknown),
        }
    }
}

/// The Undo a done Make default offers, by its snackbar's id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct UndoOffer {
    pub(crate) snackbar: u64,
    /// The identity made the default, and its name, isolated.
    pub(crate) page: IdentityKey,
    pub(crate) name: String,
    /// What the Undo makes the default again.
    pub(crate) previous: Previous,
}

#[cfg(test)]
mod tests {
    use interweave_test_support::endpoint_keys::endpoint_id;

    use super::*;
    use crate::identities::{
        FrontOutcome, HeldIdentity, Identities, IdentityFocus, IdentityIntent, IdentityState,
        OverflowItem, PageItem,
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
        assert_eq!(items(&mut m, "c"), vec![PageItem::Remove], "off");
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
        assert_eq!(focus(&m), Some(IdentityFocus::TitleIfOnOverflow));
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
        assert_eq!(m.focus_request(), asked, "focus stays on it");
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
        let asked = m.focus_request();
        m.default_ended(&key("b"), DefaultEnding::Refused);
        assert_eq!(
            snackbar(&m),
            Some(format!(
                "Could not make {} the default. Nothing was changed.",
                name("b")
            ))
        );
        assert_eq!(m.change_undo(), None);
        assert_eq!(m.focus_request(), asked, "on the overflow button, kept");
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
        assert_eq!(focus(&m), Some(IdentityFocus::TitleIfOnOverflow));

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
        make_default_done(&mut m, &abc, "b");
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
}
