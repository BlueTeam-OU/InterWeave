// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! What the platform posts for the notices (identities §9), decided here
//! so a host test holds it and the Service only renders it: the
//! notification of each identity with news, hidden on the lock screen,
//! and the group's summary, the one public entry the lock screen shows.
//!
//! Every word is a ui-model label, filled by ui-model's own `fill`; the
//! Service holds no English.

use interweave_human_ui_model::{
    HeldIdentity, Identities, IdentityKey, UiText, fill, placeholder_en,
};

use crate::notice::Counts;

/// One notification of an identity with news.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoticeItem {
    /// The identity's key, which opening the notification names; empty
    /// when the counts name no identity the hub holds (no facade has told
    /// its identities yet).
    pub identity: String,
    /// Its title: the count ([`messages_title`]).
    pub title: String,
    /// Its sub-text, the identity's name: only with two or more held.
    pub subtext: Option<String>,
    /// Whether it is hidden on a locked screen outright. True for every
    /// notification of every plan
    /// (`every_identity_notification_is_hidden_on_the_lock_screen`): the
    /// summary is the lock screen's one entry, also with one identity
    /// held, so no identity's count or name is ever shown there.
    pub secret: bool,
}

/// The group's summary, posted with every non-empty plan.
///
/// It carries no title, count or line of its own: its content is the
/// plan's [`NoticePlan::public`] form, so the lock screen and the shade
/// after the unlock both show the app's name and "New messages", naming
/// no identity (`the_summary_names_no_identity_and_no_count`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoticeSummary {
    /// The identities with news, which opening the summary names.
    pub with_news: Vec<String>,
}

/// Everything the platform posts for the notices.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NoticePlan {
    /// The group summary's content, and so the lock screen's one entry:
    /// the app's name, which the platform adds, and this text -- no
    /// count, no name (`LockedEntry`). Empty for an empty plan.
    pub public: String,
    /// The notifications, in held order.
    pub items: Vec<NoticeItem>,
    /// The group's summary: present exactly when there are items.
    pub summary: Option<NoticeSummary>,
    /// Whether the plan follows a message's arrival: the platform alerts
    /// only for such a plan, and posts every other quietly
    /// (`Hub::wait_notice_plan`;
    /// `only_a_plan_after_an_arrival_alerts`).
    pub alert: bool,
}

/// The title a count of messages has: `NewMessage` for one,
/// `NewMessages` for any other count.
#[must_use]
pub fn messages_title(count: u32) -> String {
    let text = if count == 1 {
        UiText::NewMessage
    } else {
        UiText::NewMessages
    };
    fill(placeholder_en::text(text), &[("count", &count.to_string())])
}

impl NoticePlan {
    /// The plan for `counts`, naming identities from `held` when a
    /// facade has told them. A count of an identity not held is not
    /// posted, and a count of none is no notification.
    #[must_use]
    pub fn of(held: Option<&[HeldIdentity]>, counts: &Counts) -> Self {
        let public = fill(placeholder_en::text(Identities::locked_entry().text), &[]);
        let Some(held) = held else {
            // Nothing says who the identities are: one notification with
            // the total, naming no one.
            let total = counts.iter().fold(0_u32, |t, (_, n)| t.saturating_add(*n));
            return if total == 0 {
                Self::default()
            } else {
                Self {
                    public,
                    items: vec![NoticeItem {
                        identity: String::new(),
                        title: messages_title(total),
                        subtext: None,
                        secret: true,
                    }],
                    summary: Some(NoticeSummary {
                        with_news: Vec::new(),
                    }),
                    alert: false,
                }
            };
        };
        let mut identities = Identities::new();
        // A refused list (over the bound, a duplicate) names nothing: the
        // roster has bounded and checked it already, so this is the
        // defensive end, and the notices then name no one.
        let named = identities.held_changed(held.to_vec()).is_ok();
        let news: Vec<(IdentityKey, u32)> = held
            .iter()
            .filter_map(|h| {
                let n = counts
                    .iter()
                    .find(|(key, _)| key == h.key.as_str())
                    .map_or(0, |(_, n)| *n);
                (n > 0).then(|| (h.key.clone(), n))
            })
            .collect();
        if news.is_empty() {
            return Self::default();
        }
        let items = news
            .iter()
            .map(|(key, count)| NoticeItem {
                identity: key.as_str().to_owned(),
                title: messages_title(*count),
                subtext: if named {
                    identities.notification_subtext(key)
                } else {
                    None
                },
                secret: true,
            })
            .collect();
        let summary = Some(NoticeSummary {
            with_news: news.iter().map(|(k, _)| k.as_str().to_owned()).collect(),
        });
        Self {
            public,
            items,
            summary,
            alert: false,
        }
    }

    /// The plan as the platform reads it: one line per part, fields
    /// separated by a tab, any tab or line break inside a field made a
    /// space (`encoding_keeps_a_name_with_a_tab_or_a_newline_in_its_field`).
    ///
    /// `P<TAB>public<TAB>alert` (`1` when the plan follows an arrival),
    /// then `C<TAB>identity<TAB>secret<TAB>title<TAB>subtext`
    /// per item, then `S<TAB>with-news` for the summary, its keys joined
    /// by a unit separator; its content is the `P` line's. The empty plan
    /// is the empty string.
    #[must_use]
    pub fn encode(&self) -> String {
        if self.items.is_empty() {
            return String::new();
        }
        // Every control character: the tab and line break are this
        // format's, and the unit separator joins the keys the summary's
        // intent carries.
        let field = |s: &str| {
            s.chars()
                .map(|c| if c.is_control() { ' ' } else { c })
                .collect::<String>()
        };
        let mut lines = vec![format!(
            "P\t{}\t{}",
            field(&self.public),
            u8::from(self.alert)
        )];
        for item in &self.items {
            lines.push(format!(
                "C\t{}\t{}\t{}\t{}",
                field(&item.identity),
                u8::from(item.secret),
                field(&item.title),
                field(item.subtext.as_deref().unwrap_or("")),
            ));
        }
        if let Some(summary) = &self.summary {
            let keys: Vec<String> = summary.with_news.iter().map(|key| field(key)).collect();
            lines.push(format!("S\t{}", keys.join("\u{1f}")));
        }
        lines.join("\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use interweave_human_ui_model::IdentityState;

    fn held(key: &str, name: &str) -> HeldIdentity {
        HeldIdentity {
            key: IdentityKey::new(key),
            card_name: Some(name.to_owned()),
            card_saved: true,
            alias: String::new(),
            state: IdentityState::Ready,
            is_first: false,
            is_default: false,
            unread: 0,
            not_sent: false,
            key_problem: None,
        }
    }

    fn counts(of: &[(&str, u32)]) -> Counts {
        of.iter().map(|(k, n)| ((*k).to_owned(), *n)).collect()
    }

    const LOCKED: &str = "New messages";

    /// The one public form, whatever was posted.
    #[test]
    fn the_lock_screens_entry_is_the_same_text_in_every_case() {
        let one = [held("a", "Ann")];
        let two = [held("a", "Ann"), held("b", "Bo")];
        let plans = [
            NoticePlan::of(Some(&one), &counts(&[("a", 3)])),
            NoticePlan::of(Some(&two), &counts(&[("b", 1)])),
            NoticePlan::of(Some(&two), &counts(&[("a", 2), ("b", 1)])),
            NoticePlan::of(None, &counts(&[("a", 2)])),
        ];
        for plan in &plans {
            assert_eq!(plan.public, LOCKED);
        }
        for name in ["Ann", "Bo"] {
            assert!(
                plans.iter().all(|p| !p.public.contains(name)),
                "the public form names no one"
            );
        }
    }

    /// Mutations: `subtext` filled while one identity is held fails it;
    /// `secret` and the summary taken from `news.len() >= 2` fail it.
    #[test]
    fn one_identity_held_posts_one_notification_naming_no_identity() {
        let one = [held("a", "Ann")];
        let plan = NoticePlan::of(Some(&one), &counts(&[("a", 3)]));
        assert_eq!(
            plan.items,
            vec![NoticeItem {
                identity: "a".to_owned(),
                title: "New messages: 3".to_owned(),
                subtext: None,
                secret: true,
            }]
        );
        assert_eq!(
            plan.summary,
            Some(NoticeSummary {
                with_news: vec!["a".to_owned()]
            }),
            "the public summary exists for one identity held"
        );
        assert_summary_is_public_only(&plan);
    }

    /// The summary's whole content is the plan's public form: encoded,
    /// its line holds keys and nothing else, and no name, count or
    /// notification line of an identity is anywhere in the public form.
    fn assert_summary_is_public_only(plan: &NoticePlan) {
        let summary = plan.summary.as_ref().expect("a summary");
        assert_eq!(plan.public, LOCKED);
        let encoded = plan.encode();
        let line = encoded
            .lines()
            .find(|l| l.starts_with("S\t"))
            .expect("an S line");
        let fields: Vec<&str> = line.split('\t').collect();
        assert_eq!(fields.len(), 2, "keys only: no title, no line");
        assert_eq!(fields[1], summary.with_news.join("\u{1f}"));
        for text in [&plan.public, line] {
            for name in ["Ann", "Bo"] {
                assert!(!text.contains(name), "{text:?} names {name}");
            }
            assert!(
                !text.chars().any(|c| c.is_ascii_digit()),
                "{text:?} carries a count"
            );
        }
    }

    /// Mutation: `secret` false for two items, or the summary dropped,
    /// fails it.
    #[test]
    fn news_in_both_of_two_posts_two_hidden_notifications_and_a_summary() {
        let two = [held("a", "Ann"), held("b", "Bo")];
        let plan = NoticePlan::of(Some(&two), &counts(&[("b", 1), ("a", 2)]));
        let items: Vec<_> = plan
            .items
            .iter()
            .map(|i| {
                (
                    i.identity.as_str(),
                    i.title.as_str(),
                    i.subtext.as_deref(),
                    i.secret,
                )
            })
            .collect();
        assert_eq!(
            items,
            vec![
                ("a", "New messages: 2", Some("Ann"), true),
                ("b", "New message", Some("Bo"), true),
            ],
            "in held order, the name as sub-text"
        );
        assert_eq!(
            plan.summary.as_ref().map(|s| s.with_news.clone()),
            Some(vec!["a".to_owned(), "b".to_owned()])
        );
        assert_summary_is_public_only(&plan);
    }

    /// With news in one of two the one notification is still hidden on
    /// the lock screen and the public summary is still posted.
    /// Mutation: `secret` taken from `news.len() >= 2` fails it; the
    /// summary made `None` below two items fails it.
    #[test]
    fn news_in_one_of_two_posts_that_one_hidden_and_the_public_summary() {
        let two = [held("a", "Ann"), held("b", "Bo")];
        let plan = NoticePlan::of(Some(&two), &counts(&[("b", 4)]));
        assert_eq!(plan.items.len(), 1);
        assert_eq!(plan.items[0].identity, "b");
        assert_eq!(plan.items[0].subtext.as_deref(), Some("Bo"));
        assert!(plan.items[0].secret);
        assert_eq!(
            plan.summary.as_ref().map(|s| s.with_news.clone()),
            Some(vec!["b".to_owned()])
        );
        assert_summary_is_public_only(&plan);
    }

    /// The lock screen shows no identity's own notification, whatever the
    /// plan. Mutation: `secret: true` made `false` in either constructor
    /// path of `of` fails it.
    #[test]
    fn every_identity_notification_is_hidden_on_the_lock_screen() {
        let one = [held("a", "Ann")];
        let two = [held("a", "Ann"), held("b", "Bo")];
        let plans = [
            NoticePlan::of(Some(&one), &counts(&[("a", 1)])),
            NoticePlan::of(Some(&two), &counts(&[("a", 1)])),
            NoticePlan::of(Some(&two), &counts(&[("a", 1), ("b", 5)])),
            NoticePlan::of(None, &counts(&[("a", 1)])),
        ];
        for plan in &plans {
            assert!(!plan.items.is_empty());
            assert!(plan.items.iter().all(|i| i.secret), "{plan:?}");
            assert!(plan.summary.is_some(), "{plan:?}");
        }
    }

    /// No news, no notification and no summary: the group goes with its
    /// last notification. Mutation: the summary built before the
    /// `news.is_empty()` return fails it.
    #[test]
    fn no_news_posts_nothing_not_even_the_summary() {
        let two = [held("a", "Ann"), held("b", "Bo")];
        let plan = NoticePlan::of(Some(&two), &counts(&[("a", 0)]));
        assert_eq!(plan.summary, None);
        assert!(plan.items.is_empty());
        assert_eq!(plan.encode(), "");
    }

    #[test]
    fn a_count_of_an_identity_not_held_and_a_zero_post_nothing() {
        let two = [held("a", "Ann"), held("b", "Bo")];
        assert_eq!(
            NoticePlan::of(Some(&two), &counts(&[("gone", 2), ("a", 0)])),
            NoticePlan::default()
        );
        assert_eq!(NoticePlan::of(Some(&two), &Vec::new()).encode(), "");
    }

    #[test]
    fn identities_not_yet_told_post_one_total_naming_no_one() {
        let plan = NoticePlan::of(None, &counts(&[("a", 2), ("b", 1)]));
        assert_eq!(plan.items.len(), 1);
        assert_eq!(plan.items[0].title, "New messages: 3");
        assert_eq!(plan.items[0].identity, "");
        assert_eq!(plan.items[0].subtext, None);
        assert!(plan.items[0].secret);
        assert_eq!(
            plan.summary,
            Some(NoticeSummary {
                with_news: Vec::new()
            })
        );
    }

    #[test]
    fn encoding_keeps_a_name_with_a_tab_or_a_newline_in_its_field() {
        let two = [held("a", "An\tn\nx"), held("b", "Bo")];
        let plan = NoticePlan::of(Some(&two), &counts(&[("a", 1), ("b", 1)]));
        let encoded = plan.encode();
        let lines: Vec<Vec<&str>> = encoded.lines().map(|l| l.split('\t').collect()).collect();
        assert_eq!(lines[0], vec!["P", LOCKED, "0"]);
        assert_eq!(lines[1], vec!["C", "a", "1", "New message", "An n x"]);
        assert_eq!(lines[2][0], "C");
        assert_eq!(lines[3][0], "S");
        assert_eq!(lines[3], vec!["S", "a\u{1f}b"]);
        assert_eq!(lines.len(), 4);
    }
}
