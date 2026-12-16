// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! What the profile's endpoint list tells Your identities and the
//! identities' pages (cards §5.1 "At the bound" and "No default", §5.2's
//! two rules; identities §6.2 "At the bound", acceptance 9): how many
//! endpoints the profile holds, identities and routes counted together,
//! which of them are turned on, and which endpoint is the default.
//! Presentation state, no I/O: the root reads the list and tells it
//! ([`crate::Identities::profile_told`]); until a list answers, the
//! identities held are the one count there is and every identity is taken
//! as turned on.

use crate::identities::IdentityKey;

/// One endpoint of the profile, as the endpoint list names it: an
/// identity's, or a route's that is no identity (an agent's), which the
/// client never shows (cards §5.2, "A default that is no identity").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileEndpoint {
    /// Its `EndpointId`, as the root names an identity.
    pub key: IdentityKey,
    /// Whether it is turned on (the list's `enabled`).
    pub on: bool,
}

/// The newest endpoint list that answered.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ProfileFacts {
    /// Every endpoint of the profile, at most the profile's bound
    /// ([`crate::IDENTITY_CAP`]).
    pub endpoints: Vec<ProfileEndpoint>,
    /// The profile's default endpoint, which may be an identity or a
    /// route that is no identity; `None` with no default.
    pub default: Option<IdentityKey>,
}

#[cfg(test)]
mod tests {
    use interweave_test_support::endpoint_keys::endpoint_id;

    use super::*;
    use crate::identities::{
        FrontOutcome, HeldIdentity, HeldProblem, IDENTITY_CAP, Identities, IdentityFocus,
        IdentityIntent, IdentityState, OverflowItem, PageItem,
    };
    use crate::identity_add::AddFrom;
    use crate::labels::UiText;

    fn key(tag: &str) -> IdentityKey {
        IdentityKey::new(endpoint_id(tag).as_str())
    }

    /// `a` first and default, then the others as given, each ready.
    fn holding(tags: &[&str]) -> Vec<HeldIdentity> {
        tags.iter()
            .enumerate()
            .map(|(i, t)| HeldIdentity {
                key: key(t),
                card_name: Some(format!("Name {t}")),
                card_saved: true,
                alias: format!("alias-{t}"),
                state: IdentityState::Ready,
                is_first: i == 0,
                is_default: i == 0,
                unread: 0,
                not_sent: false,
                key_problem: None,
            })
            .collect()
    }

    /// A root that changes identities and can add, `a` in front.
    fn model(held: Vec<HeldIdentity>) -> Identities {
        let mut m = Identities::new();
        m.set_changes(true);
        m.set_adds(true);
        m.held_changed(held).unwrap();
        m.start(None);
        m
    }

    /// The list naming `tags`, each on but those in `off`, `a` the
    /// default.
    fn facts(tags: &[&str], off: &[&str]) -> ProfileFacts {
        ProfileFacts {
            endpoints: tags
                .iter()
                .map(|t| ProfileEndpoint {
                    key: key(t),
                    on: !off.contains(t),
                })
                .collect(),
            default: Some(key("a")),
        }
    }

    fn page_of(m: &mut Identities, tag: &str) -> crate::IdentityPageView {
        m.act(IdentityIntent::OpenIdentities, false);
        m.act(IdentityIntent::OpenRow(key(tag)), false);
        m.identity_page().unwrap()
    }

    fn removes(m: &mut Identities, tag: &str) -> bool {
        page_of(m, tag)
            .overflow
            .iter()
            .any(|i| i.item == PageItem::Remove)
    }

    /// Acceptance 9's first clause, ruled to come with Remove's change:
    /// with 64 endpoints in the profile and two of them held identities,
    /// Add opens nothing, `IdentityLimit` stands under it and takes focus
    /// (cards §5.1, "At the bound": "authored and added counted together,
    /// agent endpoints included"); a list of 63 opens the form. Mutation:
    /// `can_add` counting the identities held, as it did before the list
    /// was told.
    #[test]
    fn add_opens_nothing_at_the_profiles_bound_whatever_the_number_held() {
        let mut m = model(holding(&["a", "b"]));
        let routes: Vec<String> = (0..IDENTITY_CAP - 2).map(|n| format!("r{n}")).collect();
        let mut tags = vec!["a", "b"];
        tags.extend(routes.iter().map(String::as_str));
        m.profile_told(facts(&tags, &[])).expect("64 endpoints");
        m.act(IdentityIntent::OpenIdentities, false);
        let add = m.your_identities().unwrap().add.unwrap();
        assert_eq!(add.limit, Some(UiText::IdentityLimit));
        assert_eq!(m.act(IdentityIntent::Add, false), FrontOutcome::Unchanged);
        assert_eq!(
            m.focus_request().map(|(_, f)| f),
            Some(IdentityFocus::Limit)
        );

        m.profile_told(facts(&tags[..IDENTITY_CAP - 1], &[]))
            .expect("63 endpoints");
        let add = m.your_identities().unwrap().add.unwrap();
        assert_eq!(add.limit, None);
        assert_eq!(
            m.act(IdentityIntent::Add, false),
            FrontOutcome::OpenAdd(AddFrom::Identities)
        );
    }

    /// Before any list answered, the identities held are the count: 63
    /// open the form, 64 do not. A list longer than the profile's bound,
    /// or naming an endpoint twice, is refused and the last one kept.
    /// Mutation: no count at all before a list (0 in its place), which
    /// opens the form with 64 held.
    #[test]
    fn before_a_list_answered_the_held_count_is_the_bound() {
        let tags: Vec<String> = (0..IDENTITY_CAP).map(|n| format!("i{n}")).collect();
        let tags: Vec<&str> = tags.iter().map(String::as_str).collect();
        let mut m = model(holding(&tags[..IDENTITY_CAP - 1]));
        m.act(IdentityIntent::OpenIdentities, false);
        assert!(m.can_add());
        m.held_changed(holding(&tags)).unwrap();
        assert!(!m.can_add(), "64 held, no list yet");
        assert_eq!(m.act(IdentityIntent::Add, false), FrontOutcome::Unchanged);

        let mut over: Vec<&str> = tags.clone();
        over.push("one-more");
        let mut m = model(holding(&["a", "b"]));
        m.profile_told(facts(&["a", "b"], &[])).unwrap();
        assert_eq!(
            m.profile_told(facts(&over, &[])),
            Err(HeldProblem::OverBound)
        );
        assert_eq!(
            m.profile_told(facts(&["a", "b", "a"], &[])),
            Err(HeldProblem::DuplicateKey)
        );
        assert!(m.can_add(), "the two-endpoint list kept");
    }

    /// Cards §5.2's second rule: no action leaves no identity turned on,
    /// so Remove is not offered on an identity whose removal would; a
    /// partly removed identity does not count as on, and its own Remove is
    /// offered whatever else is on (identities §7). Mutation: a partly
    /// removed identity counted as on.
    #[test]
    fn remove_is_not_offered_where_it_would_leave_no_identity_on() {
        // `a` the first, off and not the default (none is); `b` on; `c`
        // partly removed.
        let mut held = holding(&["a", "b", "c"]);
        held[0].is_default = false;
        held[2].state = IdentityState::PartlyRemoved;
        let mut m = model(held);
        let mut list = facts(&["a", "b", "c", "agent"], &["a"]);
        list.default = Some(key("agent"));
        m.profile_told(list.clone()).unwrap();
        assert!(!removes(&mut m, "b"), "b is the one identity on");
        assert!(removes(&mut m, "c"), "the partly removed one's own Remove");
        assert_eq!(
            m.act(IdentityIntent::Remove(key("b")), false),
            FrontOutcome::Unchanged
        );

        // `a` on again: removing `b` leaves it.
        list.endpoints[0].on = true;
        m.profile_told(list).unwrap();
        assert!(removes(&mut m, "b"));

        // No list yet: every identity held but a partly removed one is on.
        let mut held = holding(&["a", "b", "c"]);
        held[0].is_default = false;
        held[2].state = IdentityState::PartlyRemoved;
        let mut m = model(held);
        assert!(removes(&mut m, "b"), "a counts as on");
    }

    /// Cards §5.1, "No default", and §5.2, as identities §13 words it:
    /// with no identity the default -- the default a route that is no
    /// identity included (Q-B3) -- `IdentityNoDefault` stands above the
    /// rows of Your identities; with one identity held its one-identity
    /// form stands under the card's fields, naming no identity; with a
    /// default identity neither; and a root that changes no identity
    /// shows neither. Mutation: the one-identity form on the list.
    #[test]
    fn the_no_default_line_shows_above_the_rows_and_in_its_one_identity_form() {
        let mut m = model(holding(&["a", "b"]));
        m.act(IdentityIntent::OpenIdentities, false);
        assert_eq!(m.your_identities().unwrap().no_default, None);
        assert_eq!(m.editor_no_default(), None);

        let mut held = holding(&["a", "b"]);
        held[0].is_default = false;
        m.held_changed(held.clone()).unwrap();
        let mut list = facts(&["a", "b", "agent"], &[]);
        list.default = Some(key("agent"));
        m.profile_told(list).unwrap();
        assert_eq!(
            m.your_identities().unwrap().no_default,
            Some(UiText::IdentityNoDefault)
        );
        assert_eq!(m.editor_no_default(), None, "the list says it");

        m.set_changes(false);
        assert_eq!(m.your_identities().unwrap().no_default, None);
        m.set_changes(true);

        let mut one = holding(&["a"]);
        one[0].is_default = false;
        let mut m = model(one);
        assert_eq!(m.editor_no_default(), Some(UiText::IdentityNoDefaultOne));
        m.held_changed(holding(&["a"])).unwrap();
        assert_eq!(m.editor_no_default(), None, "a default set");
    }

    /// Cards §5.2: Make default is offered only on an identity that is
    /// turned on; on one that is off the page says
    /// `IdentityDefaultNeedsOn`, and offers no Make default. An identity
    /// the newest list does not name is not taken as on. Mutation: the
    /// line on every page.
    #[test]
    fn an_identity_that_is_off_says_default_needs_on_and_offers_no_make_default() {
        let mut m = model(holding(&["a", "b", "c"]));
        assert_eq!(page_of(&mut m, "b").needs_on, None, "no list: on");
        m.profile_told(facts(&["a", "b"], &["b"])).unwrap();
        let b = page_of(&mut m, "b");
        assert_eq!(b.needs_on, Some(UiText::IdentityDefaultNeedsOn));
        assert!(
            b.overflow
                .iter()
                .all(|i: &OverflowItem| i.item != PageItem::MakeDefault),
            "no Make default"
        );
        assert_eq!(page_of(&mut m, "a").needs_on, None, "on");
        assert_eq!(
            page_of(&mut m, "c").needs_on,
            Some(UiText::IdentityDefaultNeedsOn),
            "a list without it: not on"
        );
        // The card editor of `b` in front is its page.
        m.act(IdentityIntent::CloseIdentities, false);
        m.act(IdentityIntent::OpenSwitcher, false);
        m.act(IdentityIntent::Choose(key("b")), false);
        assert_eq!(
            m.editor_page().unwrap().needs_on,
            Some(UiText::IdentityDefaultNeedsOn)
        );
        m.set_changes(false);
        assert_eq!(page_of(&mut m, "b").needs_on, None, "no change offered");
    }
}
