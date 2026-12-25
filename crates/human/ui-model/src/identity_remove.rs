// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The identity Remove dialog (design/2026-11-04-identities.md §7, §11
//! F10 and F29; cards §5.2's Remove, as identities §7 changes its dialog
//! for ADR-0067): what it lists, in the design's order, the count of
//! messages that may already have arrived, and the dialog while Remove
//! runs. Presentation state, no I/O: [`crate::Identities`] opens and
//! closes it, the root runs Remove and tells how it ended
//! ([`RemoveEnding`]).

use crate::identities::{IdentityKey, Said};
use crate::labels::{UiText, by_count};

/// How a Remove ended, as the root tells it
/// ([`crate::Identities::remove_ended`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemoveEnding {
    /// Done: the device removed the endpoint, or a list that answered
    /// lacks its id. Told after the held list without the identity.
    Done,
    /// Nothing was changed: a guard refused it, the key path's unlink or
    /// removal failed on an identity whose rows are there, or --
    /// architect-cto's ruling of Q-B1, option (b) -- the act was taken up
    /// past its 5 s bound in the facade's queue and stopped before its
    /// first step. `IdentityChangeFailed`'s Remove text, whose "Nothing
    /// was changed" is then true.
    Refused,
    /// Stopped once the key file was removed, also when its directory
    /// could not then be synced, and before the rows were deleted:
    /// `IdentityRemoveUnfinished`.
    Unfinished,
    /// Stopped after the rows were deleted, before the device was known
    /// to have removed the endpoint: `IdentityRemoveUnfinishedRows`. The
    /// root tells the identity [`crate::IdentityState::PartlyRemoved`].
    /// Also how a Remove asked again on a partly removed identity ends
    /// when any of its steps stops, the key path's included: its rows are
    /// already gone (identities §7).
    UnfinishedRows,
}

impl RemoveEnding {
    /// The snackbar this ending shows, other than Done's, whose text
    /// depends on what is left.
    pub(crate) const fn snackbar(self) -> Option<UiText> {
        match self {
            Self::Done => None,
            Self::Refused => Some(UiText::IdentityChangeFailedRemove),
            Self::Unfinished => Some(UiText::IdentityRemoveUnfinished),
            Self::UnfinishedRows => Some(UiText::IdentityRemoveUnfinishedRows),
        }
    }
}

/// The dialog's Cancel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DialogCancel {
    /// `Cancel`.
    pub text: UiText,
    /// Whether it can be chosen: not while Remove runs.
    pub enabled: bool,
    /// Whether Tab and Shift+Tab reach it: not while Remove runs (F29).
    pub in_tab_order: bool,
}

/// The dialog's Remove, filled in `error`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DialogRemove {
    /// `IdentityRemoveConfirm`, its visible label.
    pub text: UiText,
    /// Its accessible name while Remove runs, `IdentityRemoving` with the
    /// name the dialog shows; `None` for its visible label.
    pub running_name: Option<Said>,
    /// The progress indicator in it, while Remove runs.
    pub progress: bool,
}

/// The dialog as a view draws it, top to bottom.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoveDialogView {
    /// The identity it removes.
    pub key: IdentityKey,
    /// `IdentityRemoveTitle`.
    pub title: Said,
    /// What goes, one line each, in identities §7's order:
    /// `IdentityRemoveLoses`, its conversations, the channels it joined
    /// (`IdentityRemoveLosesChannels`, channel join §12), its contacts, its trusted
    /// peers, its card, its key (`IdentityRemoveKey`), and that people who
    /// write to it are no longer reached.
    pub loses: Vec<Said>,
    /// `IdentityRemoveMayHaveReached` in its form for the count, when
    /// messages waiting to be sent were already tried.
    pub may_have_reached: Option<Said>,
    /// `IdentityRemoveOthersKeep`.
    pub others_keep: Said,
    /// Cancel, the first focus (F10).
    pub cancel: DialogCancel,
    /// Remove.
    pub remove: DialogRemove,
}

/// Identities §7's Remove list: what goes, the may-have-reached line when
/// its count is not zero, and what others keep. The one builder of it, so
/// the Replace dialog's removal says exactly what Remove's says
/// (identity-key §5.2;
/// `the_replace_dialogs_remove_list_is_removes_own`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RemoveList {
    pub(crate) loses: Vec<Said>,
    pub(crate) may_have_reached: Option<Said>,
    pub(crate) others_keep: Said,
}

impl RemoveList {
    /// The list naming `name` (isolated), with `may_have_reached` the
    /// messages waiting to be sent that may already have arrived.
    pub(crate) fn of(name: &str, may_have_reached: u64) -> Self {
        let naming = |text| Said::of(text).with("identity", name.to_owned());
        Self {
            loses: vec![
                Said::of(UiText::IdentityRemoveLoses),
                naming(UiText::IdentityRemoveLosesConversations),
                naming(UiText::IdentityRemoveLosesChannels),
                naming(UiText::IdentityRemoveLosesContacts),
                naming(UiText::IdentityRemoveLosesTrust),
                naming(UiText::IdentityRemoveLosesCard),
                naming(UiText::IdentityRemoveKey),
                naming(UiText::IdentityRemoveLosesReach),
            ],
            may_have_reached: (may_have_reached > 0).then(|| {
                Said::of(by_count(
                    may_have_reached,
                    UiText::IdentityRemoveMayHaveReachedOne,
                    UiText::IdentityRemoveMayHaveReached,
                ))
                .with("n", may_have_reached.to_string())
            }),
            others_keep: naming(UiText::IdentityRemoveOthersKeep),
        }
    }

    /// Its lines in the order they are read.
    pub(crate) fn lines(self) -> impl Iterator<Item = Said> {
        self.loses
            .into_iter()
            .chain(self.may_have_reached)
            .chain(std::iter::once(self.others_keep))
    }
}

/// The dialog open on one identity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RemoveDialog {
    key: IdentityKey,
    /// The name it shows, isolated, kept from its opening: every text of
    /// the dialog and of its end names the identity so (identities §7).
    name: String,
    /// The same name as it was held, not isolated: what the snackbar that
    /// names it beside the identity in front compares
    /// (`crate::identities::named_beside`).
    held_name: String,
    /// The messages waiting to be sent that may already have arrived, as
    /// the root told it; 0 until told.
    may_have_reached: u64,
    /// Remove was chosen and has not ended.
    running: bool,
}

impl RemoveDialog {
    /// The dialog on `key`, held by `held_name`, which it shows isolated.
    pub(crate) fn open(key: IdentityKey, held_name: String) -> Self {
        Self {
            key,
            name: crate::labels::isolated(&held_name),
            held_name,
            may_have_reached: 0,
            running: false,
        }
    }

    pub(crate) const fn key(&self) -> &IdentityKey {
        &self.key
    }

    pub(crate) fn name(&self) -> &str {
        &self.name
    }

    pub(crate) fn held_name(&self) -> &str {
        &self.held_name
    }

    pub(crate) const fn is_running(&self) -> bool {
        self.running
    }

    pub(crate) const fn run(&mut self) {
        self.running = true;
    }

    pub(crate) const fn count(&mut self, count: u64) {
        self.may_have_reached = count;
    }

    fn naming(&self, text: UiText) -> Said {
        Said::of(text).with("identity", self.name.clone())
    }

    pub(crate) fn view(&self) -> RemoveDialogView {
        let list = RemoveList::of(&self.name, self.may_have_reached);
        RemoveDialogView {
            key: self.key.clone(),
            title: self.naming(UiText::IdentityRemoveTitle),
            loses: list.loses,
            may_have_reached: list.may_have_reached,
            others_keep: list.others_keep,
            cancel: DialogCancel {
                text: UiText::Cancel,
                enabled: !self.running,
                in_tab_order: !self.running,
            },
            remove: DialogRemove {
                text: UiText::IdentityRemoveConfirm,
                running_name: self.running.then(|| self.naming(UiText::IdentityRemoving)),
                progress: self.running,
            },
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
    use crate::identity_add::AddValues;
    use crate::labels::isolated;

    fn key(tag: &str) -> IdentityKey {
        IdentityKey::new(endpoint_id(tag).as_str())
    }

    fn name(tag: &str) -> String {
        isolated(&format!("Name {tag}"))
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

    fn without(tags: &[&str], gone: &str) -> Vec<HeldIdentity> {
        holding(tags)
            .into_iter()
            .filter(|h| h.key != key(gone))
            .collect()
    }

    /// A root that changes identities, `a` in front.
    fn model(tags: &[&str]) -> Identities {
        let mut m = Identities::new();
        m.set_changes(true);
        m.held_changed(holding(tags)).unwrap();
        m.start(None);
        m
    }

    fn act(m: &mut Identities, intent: IdentityIntent) -> FrontOutcome {
        m.act(intent, false)
    }

    /// Your identities, and `tag`'s page over it.
    fn open_page(m: &mut Identities, tag: &str) {
        act(m, IdentityIntent::OpenIdentities);
        assert_eq!(
            act(m, IdentityIntent::OpenRow(key(tag))),
            FrontOutcome::OpenPage(key(tag))
        );
    }

    /// Remove of `tag` from its page, pressed.
    fn run_remove(m: &mut Identities, tag: &str) {
        open_page(m, tag);
        assert_eq!(
            act(m, IdentityIntent::Remove(key(tag))),
            FrontOutcome::RemoveAsked(key(tag))
        );
        assert_eq!(
            act(m, IdentityIntent::RemoveConfirm),
            FrontOutcome::Removing(key(tag))
        );
    }

    fn focus(m: &Identities) -> Option<IdentityFocus> {
        m.focus_request().map(|(_, f)| f)
    }

    fn snackbar(m: &Identities) -> Option<String> {
        m.change_snackbar().map(|(_, s)| s.english())
    }

    const REMOVE: OverflowItem = OverflowItem {
        item: PageItem::Remove,
        text: UiText::RemoveIdentity,
        disabled: false,
    };

    /// Make default, first in the overflow of an identity on and not the
    /// default.
    const MAKE: OverflowItem = OverflowItem {
        item: PageItem::MakeDefault,
        text: UiText::MakeDefault,
        disabled: false,
    };

    #[test]
    fn the_defaults_page_says_why_and_the_firsts_says_nothing() {
        let mut held = holding(&["a", "b", "c"]);
        held[0].is_default = false;
        held[1].is_default = true;
        let mut m = Identities::new();
        m.set_changes(true);
        m.held_changed(held).unwrap();
        m.start(None);
        let page = |m: &mut Identities, tag: &str| {
            open_page(m, tag);
            m.identity_page().unwrap()
        };
        let first = page(&mut m, "a");
        assert_eq!(
            first.overflow.iter().map(|i| i.item).collect::<Vec<_>>(),
            vec![PageItem::MakeDefault, PageItem::TurnOff],
            "the first: no Remove, Turn off in its place (cards §5.2)"
        );
        assert_eq!(first.remove_default, None, "and no line");
        let default = page(&mut m, "b");
        assert!(default.overflow.is_empty(), "the default: no Remove");
        assert_eq!(default.remove_default, Some(UiText::IdentityRemoveDefault));
        let added = page(&mut m, "c");
        assert_eq!(added.overflow, vec![MAKE, REMOVE]);
        assert_eq!(added.remove_default, None);
        assert_eq!(
            act(&mut m, IdentityIntent::Remove(key("b"))),
            FrontOutcome::Unchanged,
            "an act naming the default opens nothing"
        );
        assert_eq!(m.remove_dialog(), None);
    }

    #[test]
    fn a_root_that_changes_no_identity_draws_no_overflow_item() {
        let mut m = Identities::new();
        m.held_changed(holding(&["a", "b"])).unwrap();
        m.start(None);
        open_page(&mut m, "b");
        let page = m.identity_page().unwrap();
        assert!(page.overflow.is_empty());
        assert_eq!(page.remove_default, None);
        assert!(m.editor_items().is_empty());
        assert_eq!(
            act(&mut m, IdentityIntent::Remove(key("b"))),
            FrontOutcome::Unchanged
        );
        assert_eq!(m.remove_dialog(), None, "no dialog opens");
        m.set_changes(true);
        assert_eq!(m.identity_page().unwrap().overflow, vec![MAKE, REMOVE]);
    }

    #[test]
    fn the_card_editor_of_an_added_identity_in_front_offers_remove() {
        let mut m = model(&["a", "b"]);
        assert!(m.editor_items().is_empty(), "the first in front");
        act(&mut m, IdentityIntent::OpenSwitcher);
        act(&mut m, IdentityIntent::Choose(key("b")));
        assert_eq!(m.editor_items(), vec![MAKE, REMOVE]);
        assert_eq!(
            act(&mut m, IdentityIntent::Remove(key("b"))),
            FrontOutcome::RemoveAsked(key("b"))
        );
    }

    /// Identities §7's list, with channel join §12's "the channels it
    /// joined" after its conversations (acceptance 12). Mutation: the
    /// channels' line left out of `RemoveList::of`.
    #[test]
    fn the_dialog_lists_what_goes_in_the_designs_order_with_the_key_and_what_others_keep() {
        let mut m = model(&["a", "b"]);
        open_page(&mut m, "b");
        act(&mut m, IdentityIntent::Remove(key("b")));
        let d = m.remove_dialog().unwrap();
        let b = name("b");
        assert_eq!(d.key, key("b"));
        assert_eq!(d.title.english(), format!("Remove {b}?"));
        let lines: Vec<String> = d.loses.iter().map(Said::english).collect();
        assert_eq!(
            lines,
            vec![
                "This deletes from this device:".to_owned(),
                format!(
                    "The conversations of {b}, with their unread and kept messages and the messages waiting to be sent"
                ),
                format!("The channels that {b} joined"),
                format!("The contacts of {b}"),
                format!("The list of peers that {b} trusts"),
                format!("The card of {b}, with its name and photo"),
                format!("The key of {b}. No one can use this identity again."),
                format!("People who write to {b} will no longer reach you. This cannot be undone."),
            ]
        );
        assert_eq!(
            d.others_keep.english(),
            format!(
                "People who saved {b} as a contact still have its name and photo. Their messages to it reach no one. To them, an identity that you add later is a different one."
            )
        );
        assert_eq!(d.remove.text, UiText::IdentityRemoveConfirm);
        assert_eq!(d.cancel.text, UiText::Cancel);
    }

    #[test]
    fn the_may_have_reached_line_shows_only_with_a_count_and_in_its_form() {
        let mut m = model(&["a", "b"]);
        open_page(&mut m, "b");
        act(&mut m, IdentityIntent::Remove(key("b")));
        assert_eq!(m.remove_dialog().unwrap().may_have_reached, None, "untold");
        m.remove_count(&key("b"), 0);
        assert_eq!(m.remove_dialog().unwrap().may_have_reached, None, "none");
        m.remove_count(&key("a"), 4);
        assert_eq!(
            m.remove_dialog().unwrap().may_have_reached,
            None,
            "another identity's count is not this dialog's"
        );
        m.remove_count(&key("b"), 1);
        assert_eq!(
            m.remove_dialog()
                .unwrap()
                .may_have_reached
                .map(|s| s.english()),
            Some(
                "1 of the messages waiting to be sent may already have arrived. Deleting it does not take it back."
                    .to_owned()
            )
        );
        m.remove_count(&key("b"), 3);
        assert_eq!(
            m.remove_dialog()
                .unwrap()
                .may_have_reached
                .map(|s| s.english()),
            Some(
                "3 of the messages waiting to be sent may already have arrived. Deleting them does not take them back."
                    .to_owned()
            )
        );
    }

    #[test]
    fn first_focus_is_cancel_and_enter_escape_and_back_cancel_to_the_overflow_button() {
        let mut m = model(&["a", "b"]);
        open_page(&mut m, "b");
        // Enter on Cancel, Escape, Back and a press outside are each the
        // one act a view returns for them.
        for _ in 0..4 {
            act(&mut m, IdentityIntent::Remove(key("b")));
            assert_eq!(focus(&m), Some(IdentityFocus::RemoveCancel), "F10");
            let d = m.remove_dialog().unwrap();
            assert!(d.cancel.enabled && d.cancel.in_tab_order);
            assert_eq!(
                act(&mut m, IdentityIntent::RemoveCancel),
                FrontOutcome::Unchanged
            );
            assert_eq!(m.remove_dialog(), None, "closed");
            assert_eq!(focus(&m), Some(IdentityFocus::OverflowButton));
            assert!(m.identity_page().is_some(), "on the page, nothing changed");
            assert_eq!(m.held().len(), 2);
        }
    }

    #[test]
    fn while_remove_runs_cancel_escape_back_and_a_second_press_change_nothing() {
        let mut m = model(&["a", "b"]);
        run_remove(&mut m, "b");
        let running = m.remove_dialog().unwrap();
        assert!(!running.cancel.enabled, "Cancel disabled");
        assert!(!running.cancel.in_tab_order, "and out of the order (F29)");
        assert!(running.remove.progress);
        assert_eq!(
            running.remove.running_name.as_ref().map(Said::english),
            Some(format!("Removing {}", name("b")))
        );
        let asked = m.focus_request();
        assert_eq!(
            act(&mut m, IdentityIntent::RemoveCancel),
            FrontOutcome::Unchanged
        );
        assert_eq!(
            act(&mut m, IdentityIntent::RemoveConfirm),
            FrontOutcome::Unchanged,
            "a second press sends nothing"
        );
        assert_eq!(m.remove_dialog(), Some(running), "the dialog as it was");
        assert_eq!(m.focus_request(), asked, "focus stays on Remove");
    }

    #[test]
    fn a_remove_done_lands_by_what_is_left() {
        // Two or more left, the removed one behind: the list, the next row.
        let mut m = model(&["a", "b", "c"]);
        run_remove(&mut m, "b");
        m.held_changed(without(&["a", "b", "c"], "b")).unwrap();
        m.remove_ended(&key("b"), RemoveEnding::Done);
        assert_eq!(m.remove_dialog(), None);
        assert!(m.identities_open() && m.identity_page().is_none());
        assert_eq!(focus(&m), Some(IdentityFocus::Row));
        assert_eq!(m.focus_row(), Some(&key("c")), "the next row");
        assert_eq!(snackbar(&m), Some(format!("{} removed", name("b"))));
        assert_eq!(m.change_undo(), None, "a Remove has no Undo");
        assert_eq!(m.switch_snackbar(), None);

        // The last row: the previous.
        let mut m = model(&["a", "b", "c"]);
        run_remove(&mut m, "c");
        m.held_changed(without(&["a", "b", "c"], "c")).unwrap();
        m.remove_ended(&key("c"), RemoveEnding::Done);
        assert_eq!(m.focus_row(), Some(&key("b")), "else the previous");

        // The one in front: the default comes in front, one snackbar
        // naming both, no switch's.
        let mut m = model(&["a", "b", "c"]);
        act(&mut m, IdentityIntent::OpenSwitcher);
        act(&mut m, IdentityIntent::Choose(key("c")));
        run_remove(&mut m, "c");
        m.held_changed(without(&["a", "b", "c"], "c")).unwrap();
        m.remove_ended(&key("c"), RemoveEnding::Done);
        assert_eq!(m.front(), Some(&key("a")));
        assert_eq!(
            snackbar(&m),
            Some(format!(
                "{} removed. You are now using {}.",
                name("c"),
                name("a")
            ))
        );
        assert_eq!(m.switch_snackbar(), None, "no Switch back to nothing");
        assert_eq!(focus(&m), Some(IdentityFocus::Row), "the list's rule");

        // One left: Chats, its title, the removed one named alone.
        let mut m = model(&["a", "b"]);
        run_remove(&mut m, "b");
        m.held_changed(without(&["a", "b"], "b")).unwrap();
        m.remove_ended(&key("b"), RemoveEnding::Done);
        assert!(!m.identities_open() && m.identity_page().is_none());
        assert!(m.switch_view().is_none(), "no switch");
        assert_eq!(focus(&m), Some(IdentityFocus::ChatsTitle));
        assert_eq!(snackbar(&m), Some(format!("{} removed", name("b"))));
    }

    #[test]
    fn each_end_has_its_own_snackbar_and_focus_on_the_overflow_button() {
        let b = name("b");
        for (ending, text) in [
            (
                RemoveEnding::Refused,
                format!("Could not remove {b}. Nothing was changed."),
            ),
            (
                RemoveEnding::Unfinished,
                format!(
                    "Could not finish removing {b}. Its key was removed, but the identity is still here. Choose Remove again to finish."
                ),
            ),
            (
                RemoveEnding::UnfinishedRows,
                format!(
                    "Could not finish removing {b}. Its key, conversations, contacts and card were removed. If this identity is still listed, choose Remove again."
                ),
            ),
        ] {
            let mut m = model(&["a", "b"]);
            run_remove(&mut m, "b");
            m.remove_ended(&key("b"), ending);
            assert_eq!(m.remove_dialog(), None, "{ending:?}: closed");
            assert_eq!(snackbar(&m), Some(text), "{ending:?}");
            assert_eq!(focus(&m), Some(IdentityFocus::OverflowButton), "{ending:?}");
            assert!(m.identity_page().is_some(), "{ending:?}: on its page");
        }
        // An end of no Remove running does nothing.
        let mut m = model(&["a", "b"]);
        open_page(&mut m, "b");
        act(&mut m, IdentityIntent::Remove(key("b")));
        m.remove_ended(&key("b"), RemoveEnding::Refused);
        assert!(m.remove_dialog().is_some(), "not pressed: not ended");
        assert_eq!(snackbar(&m), None);
    }

    /// Cards §6.2 beside "Where it lands": a Remove's end shown on the
    /// identity's page closes when the page is left, and a Remove done,
    /// whose snackbar is shown as it lands, lives where it lands -- also
    /// where the page shown as it ended was another than the list it
    /// lands on. Shown on the list, on no identity's page, it is not
    /// §6.2's rule's: opening a row's page then leaves it up. Mutations:
    /// `keep_change_snackbar_on_its_page` returning at once -- the
    /// refusal kept on the list; `land` without its record of where it
    /// landed -- the snackbar of a Remove done ended while another page
    /// showed dropped on the list.
    #[test]
    fn a_removes_snackbar_lives_on_its_page_and_a_done_where_it_lands() {
        // Refused, on b's page: Back closes it.
        let mut m = model(&["a", "b"]);
        run_remove(&mut m, "b");
        m.remove_ended(&key("b"), RemoveEnding::Refused);
        assert!(snackbar(&m).is_some(), "control: on its page");
        act(&mut m, IdentityIntent::ClosePage);
        assert_eq!(snackbar(&m), None, "the page left: closed");

        // Done: on the list it lands on, kept while acts open no page.
        let mut m = model(&["a", "b", "c"]);
        run_remove(&mut m, "b");
        m.held_changed(without(&["a", "b", "c"], "b")).unwrap();
        m.remove_ended(&key("b"), RemoveEnding::Done);
        assert!(m.identities_open() && m.identity_page().is_none());
        assert_eq!(snackbar(&m), Some(format!("{} removed", name("b"))));
        act(&mut m, IdentityIntent::OpenSwitcher);
        act(&mut m, IdentityIntent::CloseSwitcher);
        assert!(snackbar(&m).is_some(), "kept on the list");
        act(&mut m, IdentityIntent::OpenRow(key("c")));
        assert!(snackbar(&m).is_some(), "shown on no page: not this rule's");

        // Done while another page showed: the model lets c's page open
        // over the dialog's; the landing moves to the list and its
        // snackbar is the list's.
        let mut m = model(&["a", "b", "c"]);
        run_remove(&mut m, "b");
        act(&mut m, IdentityIntent::OpenRow(key("c")));
        assert_eq!(m.identity_page().map(|p| p.key), Some(key("c")));
        m.held_changed(without(&["a", "b", "c"], "b")).unwrap();
        m.remove_ended(&key("b"), RemoveEnding::Done);
        assert!(m.identities_open() && m.identity_page().is_none());
        assert_eq!(
            snackbar(&m),
            Some(format!("{} removed", name("b"))),
            "where it landed"
        );
    }

    /// `tags` held, `twins` all named "Ada".
    fn named_ada(tags: &[&str], twins: &[&str]) -> Vec<HeldIdentity> {
        let mut held = holding(tags);
        for h in &mut held {
            if twins.iter().any(|t| key(t) == h.key) {
                h.card_name = Some("Ada".to_owned());
            }
        }
        held
    }

    fn twin(tag: &str) -> String {
        format!("\u{2068}Ada\u{2069} (\u{2066}{}\u{2069})", key(tag).short())
    }

    /// Cards §10 and identities §6.1: `ConfirmIdentityRemovedSwitched`
    /// names the identity removed and the one now in front each as
    /// `IdentityNameTwin` where their names are the same, each `{short}`
    /// the identity's row's second line, and each by its name alone where
    /// they differ. Mutation: `land` naming both by the name alone.
    #[test]
    fn removed_switched_names_two_identities_of_one_name_apart() {
        for (twins, want) in [
            (
                &["a", "c"][..],
                format!("{} removed. You are now using {}.", twin("c"), twin("a")),
            ),
            (
                &["c"][..],
                format!(
                    "{} removed. You are now using {}.",
                    isolated("Ada"),
                    name("a")
                ),
            ),
        ] {
            let mut m = Identities::new();
            m.set_changes(true);
            m.held_changed(named_ada(&["a", "b", "c"], twins)).unwrap();
            m.start(Some(key("c")));
            run_remove(&mut m, "c");
            m.held_changed(
                named_ada(&["a", "b", "c"], twins)
                    .into_iter()
                    .filter(|h| h.key != key("c"))
                    .collect(),
            )
            .unwrap();
            m.remove_ended(&key("c"), RemoveEnding::Done);
            assert_eq!(snackbar(&m), Some(want), "{twins:?}");
        }
    }

    /// Identities §13 (j267): after a plain Remove, whose snackbar is
    /// shown on the page of the identity it names, `IdentityRemoveUnfinishedRows`
    /// names it alone, whatever other identity shares its name. Mutation:
    /// `remove_ended` naming it beside the identity in front.
    #[test]
    fn a_plain_removes_unfinished_snackbar_names_the_identity_alone() {
        let mut m = Identities::new();
        m.set_changes(true);
        m.held_changed(named_ada(&["a", "b"], &["a", "b"])).unwrap();
        m.start(None);
        run_remove(&mut m, "b");
        m.remove_ended(&key("b"), RemoveEnding::UnfinishedRows);
        assert_eq!(
            m.change_snackbar().map(|(_, s)| s.values.clone()),
            Some(vec![("identity", isolated("Ada"))])
        );
    }

    fn partly(tags: &[&str], tag: &str) -> Vec<HeldIdentity> {
        let mut held = holding(tags);
        for h in &mut held {
            if h.key == key(tag) {
                h.state = IdentityState::PartlyRemoved;
            }
        }
        held
    }

    #[test]
    fn a_partly_removed_identity_reads_so_on_its_row_the_switcher_and_the_composer_and_cannot_send()
    {
        let mut m = model(&["a", "b"]);
        m.held_changed(partly(&["a", "b"], "b")).unwrap();
        let line = format!(
            "{} was only partly removed. It cannot send or receive.",
            name("b")
        );
        act(&mut m, IdentityIntent::OpenIdentities);
        let row = m.your_identities().unwrap().rows.remove(1);
        assert_eq!(row.state.map(|s| s.english()), Some(line.clone()));
        assert_eq!(row.try_again, None, "no Try again");
        let switcher_row = m.switcher().unwrap().rows.remove(1);
        assert_eq!(switcher_row.state.map(|s| s.english()), Some(line.clone()));
        assert_eq!(switcher_row.try_again, None);
        let composer = m.composer(&key("b")).unwrap();
        assert_eq!(composer.line.map(|s| s.english()), Some(line.clone()));
        let SendControl::Disabled { reason, .. } = composer.send else {
            panic!("Send enabled");
        };
        assert_eq!(reason.map(|s| s.english()), Some(line));
        assert_eq!(composer.try_again, None);
    }

    #[test]
    fn its_page_is_the_app_bar_key_missing_the_alias_and_remove_alone() {
        let mut m = model(&["a", "b"]);
        let mut held = partly(&["a", "b"], "b");
        held[1].card_name = None;
        m.held_changed(held).unwrap();
        // A card Done did not write, whose values a card editor would
        // open holding.
        m.added(
            &key("b"),
            Some(AddValues {
                name: "Bea".to_owned(),
                ..AddValues::default()
            }),
        );
        open_page(&mut m, "b");
        let page = m.identity_page().unwrap();
        assert_eq!(page.subtitle, "alias-b", "named by its alias");
        assert_eq!(page.key_missing, Some(UiText::KeyMissing));
        assert!(page.alias.is_some(), "the alias line and its Copy");
        assert_eq!(page.overflow, vec![REMOVE], "Remove alone");
        assert_eq!(page.unsaved, None, "no card field to hold them");
        assert_eq!(
            page.not_in_front.map(|s| s.english()),
            Some(format!(
                "You are using {}. What you change on this page applies to {}.",
                name("a"),
                isolated("alias-b")
            )),
            "behind: IdentityNotInFront"
        );
        // An identity whose Remove has not begun keeps its card fields.
        let mut m = model(&["a", "b"]);
        open_page(&mut m, "b");
        assert_eq!(m.identity_page().unwrap().key_missing, None);
    }

    #[test]
    fn an_identity_that_leaves_by_the_rule_moves_focus_as_f22_says() {
        let abc = ["a", "b", "c"];
        // From its page: as after a Remove done, with no snackbar.
        let mut m = model(&abc);
        open_page(&mut m, "c");
        m.held_changed(without(&abc, "c")).unwrap();
        m.left(&key("c"));
        assert!(m.identities_open() && m.identity_page().is_none());
        assert_eq!(focus(&m), Some(IdentityFocus::Row));
        assert_eq!(m.focus_row(), Some(&key("b")));
        assert_eq!(snackbar(&m), None, "no snackbar of its own");

        // The switcher open, a row after it: the next, if focus was on it.
        let mut m = model(&abc);
        act(&mut m, IdentityIntent::OpenSwitcher);
        let (asked, marked) = (m.focus_request(), m.row_left());
        m.held_changed(without(&abc, "b")).unwrap();
        m.left(&key("b"));
        assert!(m.row_left() > marked, "the leaving's mark");
        assert_eq!(m.focus_request(), asked, "no request of the slot");
        assert_eq!(m.focus_row(), Some(&key("c")));
        assert_eq!(m.focus_from(), Some(&key("b")));
        assert!(m.switcher_open(), "the switcher stays");
        assert_eq!(snackbar(&m), None);

        // Its row the switcher's last: the previous.
        let mut m = model(&abc);
        act(&mut m, IdentityIntent::OpenSwitcher);
        let marked = m.row_left();
        m.held_changed(without(&abc, "c")).unwrap();
        m.left(&key("c"));
        assert!(m.row_left() > marked, "the leaving's mark");
        assert_eq!(m.focus_row(), Some(&key("b")));

        // Two held, one left, the switcher open: Chats, its title.
        let mut m = model(&["a", "b"]);
        act(&mut m, IdentityIntent::OpenSwitcher);
        m.held_changed(without(&["a", "b"], "b")).unwrap();
        m.left(&key("b"));
        assert!(!m.switcher_open());
        assert_eq!(focus(&m), Some(IdentityFocus::ChatsTitle));
        assert_eq!(snackbar(&m), None);

        // In front: the one snackbar, naming the one now in use.
        let mut m = model(&abc);
        act(&mut m, IdentityIntent::OpenSwitcher);
        act(&mut m, IdentityIntent::Choose(key("c")));
        let (asked, marked) = (m.focus_request(), m.row_left());
        m.held_changed(without(&abc, "c")).unwrap();
        m.left(&key("c"));
        assert_eq!(
            snackbar(&m),
            Some(format!(
                "{} removed. You are now using {}.",
                name("c"),
                name("a")
            ))
        );
        assert_eq!(m.focus_request(), asked, "nothing shown of it: focus stays");
        assert_eq!(m.row_left(), marked, "nor its rows");
    }

    #[test]
    fn remove_is_disabled_while_the_store_is_degraded_and_opens_no_dialog() {
        let mut m = model(&["a", "b"]);
        m.set_store_degraded(true);
        open_page(&mut m, "b");
        assert_eq!(
            m.identity_page().unwrap().overflow,
            vec![
                MAKE,
                OverflowItem {
                    disabled: true,
                    ..REMOVE
                }
            ],
            "drawn, disabled; Make default writes no store and stays"
        );
        let asked = m.focus_request();
        assert_eq!(
            act(&mut m, IdentityIntent::Remove(key("b"))),
            FrontOutcome::Unchanged
        );
        assert_eq!(m.remove_dialog(), None);
        assert_eq!(m.focus_request(), asked, "no focus moves");
        m.set_store_degraded(false);
        assert_eq!(
            act(&mut m, IdentityIntent::Remove(key("b"))),
            FrontOutcome::RemoveAsked(key("b"))
        );
    }

    #[test]
    fn remove_opens_its_own_dialog_and_never_card_discard_changes() {
        let mut m = model(&["a", "b"]);
        open_page(&mut m, "b");
        let unsaved_edit = true;
        assert_eq!(
            m.act(IdentityIntent::Remove(key("b")), unsaved_edit),
            FrontOutcome::RemoveAsked(key("b"))
        );
        assert!(m.remove_dialog().is_some());
        assert_eq!(
            m.discard_confirmed(0),
            FrontOutcome::Unchanged,
            "nothing was held for CardDiscardChanges"
        );
    }
}
