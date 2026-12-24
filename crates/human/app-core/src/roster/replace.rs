// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! "Replace with a new identity", the roster's half
//! (`design/2026-10-24-identity-key.md` §5.3 and §5.4; ADR-0067 decision
//! 5; ADR-0061 decision 7; `STATE.md`'s replacement paragraph;
//! architect-cto's rulings Q1 to Q8 of 2026-12-02): the five steps, the
//! settle of a replaces record, Finish replacing, and what each stop
//! tells. What runs below it is the store's (the record, the carry, the
//! list) and the transport client's (step 1, the settle, the trust copy,
//! which line shows, the default's change, Remove).
//!
//! One act runs at a time, polled at each turn as Add's and Remove's calls
//! are. What each step does and where each stop leads:
//! 1. the new identity ([`Replace::mint`]): its record, its key, its add;
//!    registered, its card is written from the old card where it has none
//!    and it is held as Add's success holds one;
//! 2. what it takes: the share-again list and the copy of contacts in one
//!    carry, skipped once carried (Q2/Q3), then the trust copy, resumed
//!    peer by peer;
//! 3. the old identity's own card rows its client holds and the transport
//!    has not taken are withdrawn ([`FacadeSide::withdraw_own_cards`]);
//! 4. the new identity is made the default where the old one is the
//!    default when the step runs (ADR-0067 decision 5, A 2026-12-04);
//! 5. by its arm ([`StepFive`]): an added identity is removed by Remove's
//!    own order ([`Roster::remove`]; Q1); the first identity, on a roster
//!    that replaces it ([`Roster::replacing_first`]), is turned off as
//!    Turn off turns it off, and once that is answered the record's
//!    second mark is set and the record kept (A 2026-12-03, 2026-12-04).
//!
//! The states told ([`ReplaceState`]): `Failed` only where no record is
//! left (`a_refused_add_ends_failed_with_no_record_left`,
//! `an_add_not_known_is_unknown_and_replace_settles_it_with_no_second_key`);
//! `Unknown` where the record is kept unsettled; `Unfinished` once
//! step 1 registered the new identity and before step 5 is done; and
//! after step 5's rows' delete the result, whatever the administrative
//! remove answers: an unfinished one is Remove's own state on the old
//! identity, told after the result (Q1). For the first identity step 5
//! is done once the mark is set: the result, then `ReplacedBy`, which a
//! marked record is told from the store at the first turn with no call;
//! a marked record's settle runs told `ReplacedBySettling`, not
//! `Running`; one whose settle discards it tells `Offered`, never
//! `Failed`, the person having seen that replacement finish, and one
//! whose settle's add is not known `ReplacedByUnknown`, whose Replace
//! settles it again.
//!
//! [`FacadeSide::withdraw_own_cards`]: crate::FacadeSide

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;

use interweave_human_store::{
    Carried, OwnCard, Replacement, SHARE_AGAIN_CAP, StorageHealth, identity_key,
};
use interweave_human_transport_client::{
    AssertingBinding, CopyEnd, DefaultChange, DefaultEnd, EnabledChange, Local, ReadingOthers,
    RemoveEnd, Replace, ReplaceOutcome, SessionBinding, TrustCopy, TrustFullLine, which_line,
};
use interweave_human_ui_model::RemoveEnding;
use interweave_local_client_api::AdminBinding;
use interweave_transport_api::{EndpointId, TransportIdentity};

use super::Roster;
use crate::protocol::{IdentityAct, IdentityTold, ReplaceState, ShareAgainRow, TrustLine, Update};

/// A point a replacement passes, after which a test build's cut ends the
/// process ([`crate::test_hooks::REPLACE_CUT_VARIABLE`]), in the act's
/// order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReplacePoint {
    /// Step 1: the key pair generated, nothing written.
    KeyGenerated,
    /// Step 1: the record written, the key not sealed.
    Recorded,
    /// Step 1: the key sealed, no add sent.
    Sealed,
    /// Step 1: the add answered, the card not written.
    Added,
    /// Step 2: the list and the copy of contacts written.
    Carried,
    /// Step 2: this many peers of the trust copy written.
    TrustPeer(usize),
    /// Step 3 done.
    CardsWithdrawn,
    /// Step 4: the new identity made the default.
    DefaultSet,
    /// Step 5: the old identity's key path emptied, its rows there.
    OldKeyTaken,
    /// Step 5: the old identity's rows deleted, no remove sent.
    OldRowsDeleted,
    /// Step 5 of the first identity: its turning off answered, the
    /// record's second mark not yet set.
    TurnedOff,
}

/// Where a cut may end the process; nothing without the `test-hooks`
/// feature, which no shipped build turns on
/// (`tools/checks/check_shipped_test_hooks.sh`).
pub(super) fn reached(point: ReplacePoint) {
    #[cfg(feature = "test-hooks")]
    crate::test_hooks::replace_reached(point);
    #[cfg(not(feature = "test-hooks"))]
    let _ = point;
}

/// A trust copy, polled: [`TrustCopy`] wants an asserting binding the
/// roster's type does not name.
type CopyPoll = Box<dyn FnMut(u64) -> Option<CopyEnd> + Send>;

/// How the old identity leaves in step 5, chosen by whether it is the
/// first identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StepFive {
    /// An added identity: Remove's own order, as identities §7's Remove
    /// runs it.
    Remove,
    /// The first identity, which is turned off and never removed
    /// (ADR-0061 decision 7;
    /// `replacing_the_first_turns_it_off_marks_and_keeps_the_record`):
    /// `set_enabled(false)`, sent whether or not the list shows it off --
    /// a value in effect is answered made with nothing written -- then the
    /// record's second mark.
    TurnOff,
}

/// Where a running act is.
enum Phase<A> {
    /// Step 1 (`fresh`), or a settle of the record. `finish` goes on to
    /// steps 2 to 5 once it registers the new identity; a settle alone
    /// stops there.
    Minting {
        replace: Replace<A>,
        finish: bool,
        fresh: bool,
        /// The settle of a first identity's record whose second mark is
        /// set: a finished replacement, told `ReplacedBy` while its record
        /// stays -- `ReplacedByUnknown` where the add is not known -- and
        /// `Offered` once it is discarded.
        marked: bool,
    },
    /// Step 2's trust copy.
    Copying { new: EndpointId, copy: CopyPoll },
    /// "Which line shows", after the copy stopped at the row bound.
    Reading {
        new: EndpointId,
        read: ReadingOthers,
    },
    /// Step 4's change of the default.
    Defaulting {
        new: EndpointId,
        change: DefaultChange<A>,
    },
    /// Step 5, its remove not yet sent.
    Leaving { new: EndpointId },
    /// Step 5: the administrative remove sent, its answer waited for
    /// ([`Roster::poll_removal`]).
    Removing { new: EndpointId },
    /// Step 5 of the first identity: its turning off sent, its answer
    /// waited for.
    TurningOff {
        new: EndpointId,
        change: EnabledChange<A>,
    },
}

/// A Turn off of a finished first identity whose end is held back
/// (identity-key §5.4, "Where the settle starts at the end of that Turn
/// off itself ..., `ConfirmIdentityOff` shows without Undo"; acceptance
/// 47 (d)). The end is a list moment, and its settle starts once that
/// list answers lacking the new identity: told at once, the end would
/// offer an Undo for as long as the read takes, and the settle would then
/// withdraw it. So the end waits for the read the end owed -- one started
/// at or after it -- to answer or fail, and for the settle start that
/// follows, and is told after the settle's standing,
/// `ReplacedBySettling`, and before the settle is advanced, so before its
/// outcome even where it ends in its first poll: its model then offers no
/// Undo (`a_turn_off_whose_settle_starts_at_its_end_is_told_after_it`,
/// `a_turn_off_whose_settle_fails_in_its_first_poll_is_told_before_it_ends`).
/// A Turn off that ended refused or not known offers no Undo, and is told
/// at once, as any change's refusal is
/// (`a_turn_off_end_is_held_only_while_a_list_may_start_its_settle`,
/// which also holds none on a roster that reads no list, and lets one go
/// at a read that failed). A read never answered is dropped at its bound,
/// which lets the end go, and the close tells one still held
/// (`a_held_turn_off_end_is_told_at_the_reads_bound_or_the_close`).
pub(super) struct HeldEnd {
    /// The end, as it is told.
    pub(super) told: IdentityTold,
    /// The Turn ends counted when it ended: a read started at this count
    /// or later is one the end owed.
    at: u64,
    /// That read has answered or failed.
    answered: bool,
}

/// The one act running: whose, the count the person was told, where.
struct Run<A> {
    old: EndpointId,
    /// The matching count a dialog showed; `None` for a Finish replacing
    /// with no dialog, whose list over its bound is asked first.
    told: Option<u64>,
    phase: Phase<A>,
}

/// What one advance of a run came to.
enum Went<A> {
    /// Waiting for a call: kept for the next poll.
    Wait(Run<A>),
    /// Moved on: advanced again now.
    Next(Run<A>),
    /// Ended, its state told.
    Ended,
}

/// The replacements of a roster: the one running, the settles owed, and
/// each old identity's state as last told.
pub(super) struct Replacing<A> {
    run: Option<Run<A>>,
    /// Old identities whose record a settle is owed, in order.
    owed: VecDeque<EndpointId>,
    /// The first turn's settle moment is past.
    started: bool,
    /// Records, as their old and new identities, a settle of which ended
    /// with the record kept (its add not known), for as long as the lack
    /// that settle left: while lists go on lacking the new identity, they
    /// owe that record of the first identity no further settle, and a
    /// Replace pressed and the app's next open settle it (STATE.md A
    /// 2026-12-05 (ii);
    /// `a_kept_settle_of_the_first_is_not_owed_again_by_a_list_this_run`).
    /// A record leaves the set when a settle of it ends otherwise --
    /// added, the new key missing, or discarded -- and when a list holds
    /// its new identity: a later lack is a new one, which a list owes its
    /// settle (`a_kept_record_is_owed_again_once_its_lack_ended`).
    /// Keyed by the record, not the old identity: a later record of the
    /// same old identity, made after this one was discarded, has had no
    /// settle and is owed one
    /// (`a_later_record_of_the_first_is_owed_its_settle_after_one_was_kept`).
    kept: BTreeSet<(EndpointId, EndpointId)>,
    /// Each old identity's state as last told; `Offered` is not kept.
    states: BTreeMap<EndpointId, ReplaceState>,
    /// What step 3's withdrawals told the old identity's model, routed at
    /// the next turn.
    pub(super) updates: Vec<(EndpointId, Vec<Update>)>,
}

impl<A> Replacing<A> {
    pub(super) const fn new() -> Self {
        Self {
            run: None,
            owed: VecDeque::new(),
            started: false,
            kept: BTreeSet::new(),
            states: BTreeMap::new(),
            updates: Vec::new(),
        }
    }

    /// Whether an act runs, its own step 5's remove included.
    pub(super) const fn running(&self) -> bool {
        self.run.is_some()
    }

    /// Whether the act running waits for a change of the default (step
    /// 4) or for the first identity's turning off (step 5): no other
    /// change is asked meanwhile, one at a time.
    pub(super) const fn changing(&self) -> bool {
        matches!(
            self.run,
            Some(Run {
                phase: Phase::Defaulting { .. } | Phase::TurningOff { .. },
                ..
            })
        )
    }

    /// Owe a settle of the record naming `old`, once.
    pub(super) fn owe(&mut self, old: EndpointId) {
        if !self.owed.contains(&old) {
            self.owed.push_back(old);
        }
    }

    /// Whether a settle of the record of `old` by `new` ended with the
    /// record kept, its lack not ended since.
    pub(super) fn kept(&self, old: &EndpointId, new: &EndpointId) -> bool {
        self.kept.contains(&(old.clone(), new.clone()))
    }

    /// Forget what was told of `old`, which left.
    pub(super) fn forget(&mut self, old: &EndpointId) {
        self.states.remove(old);
        self.owed.retain(|e| e != old);
    }
}

impl<A: AssertingBinding> Replacing<A> {
    /// Whether `endpoint` is the old or the new identity of the act
    /// running: the clean-up rule leaves both to it.
    pub(super) fn names(&self, endpoint: &EndpointId) -> bool {
        self.run.as_ref().is_some_and(|run| {
            &run.old == endpoint
                || match &run.phase {
                    Phase::Minting { replace, .. } => replace.new_identity() == Some(endpoint),
                    Phase::Copying { new, .. }
                    | Phase::Reading { new, .. }
                    | Phase::Defaulting { new, .. }
                    | Phase::Leaving { new }
                    | Phase::Removing { new, .. }
                    | Phase::TurningOff { new, .. } => new == endpoint,
                }
        })
    }
}

/// The Replace dialog's count as told: `read` is the matching count, if
/// it was read, and whether pending own card rows were found, where they
/// were read at all, and whether it holds a stored join, where they were
/// read. Every case is told, an unread one included
/// (`a_count_that_cannot_be_read_is_told_as_none`).
fn replace_count(
    identity: EndpointId,
    read: Option<(Option<u64>, bool)>,
    joined: Option<bool>,
) -> IdentityTold {
    let (matching, pending) = match read {
        Some((matching, pending)) => (matching, Some(pending)),
        None => (None, None),
    };
    IdentityTold::ReplaceCount {
        identity,
        matching,
        pending,
        joined,
    }
}

/// The line "Which line shows" decided, as the page names it: none where
/// the read was not answered.
const fn trust_line(line: TrustFullLine) -> Option<TrustLine> {
    match line {
        TrustFullLine::Full { remove_line } => Some(TrustLine::Full { remove_line }),
        TrustFullLine::Outside => Some(TrustLine::Outside),
        TrustFullLine::Inherited => Some(TrustLine::Inherited),
        TrustFullLine::Unread => None,
    }
}

impl<B: SessionBinding, A: AdminBinding> Roster<B, A> {
    /// Carry out a replacement's act ([`Roster::change`] hands these
    /// here), then go as far as it goes without waiting.
    pub(super) async fn replace_act(&mut self, act: IdentityAct, now: u64)
    where
        A: AssertingBinding,
    {
        match act {
            IdentityAct::ReplaceAsked(identity) => self.replace_asked(identity),
            IdentityAct::Replace { identity, told } => {
                if self.replace_refused(&identity, false) {
                    self.refuse_replace(identity, false);
                    return;
                }
                match self.record_of(&identity) {
                    // While a record names it, Replace settles the record
                    // and mints no second key (§5.3).
                    Ok(Some(_)) => self.start_settle(&identity, false, None),
                    Ok(None) => self.start_mint(identity, told),
                    // A record that cannot be read may name a new key:
                    // nothing is minted over it.
                    Err(()) => self.refuse_replace(identity, false),
                }
            }
            IdentityAct::FinishReplacing { identity, told } => {
                if self.replace_refused(&identity, true) {
                    self.refuse_replace(identity, true);
                    return;
                }
                match self.record_of(&identity) {
                    Ok(Some(new)) => {
                        // The key first: a missing one ends it with no
                        // write (§5.3, "The new identity's key is missing").
                        if self.key_file(&new) {
                            self.start_settle(&identity, true, told);
                        } else {
                            self.tell_replace(&identity, ReplaceState::NewKeyMissing { new });
                        }
                    }
                    // No record is left to finish: Replace is offered.
                    Ok(None) => self.tell_replace(&identity, ReplaceState::Offered),
                    Err(()) => self.refuse_replace(identity, true),
                }
            }
            IdentityAct::ShareAgainAsked(new) => self.tell_share_again(&new),
            IdentityAct::ShareAgainDone(new) => {
                // A clear that fails leaves the list as it was, told so.
                let _ = self.store.clear_share_again(&new);
                self.tell_share_again(&new);
            }
            IdentityAct::RemoveAsked(_)
            | IdentityAct::Remove(_)
            | IdentityAct::MakeDefault(_)
            | IdentityAct::SetEnabled { .. }
            | IdentityAct::LeaveAsked { .. }
            | IdentityAct::LeaveChannel { .. } => {}
        }
        self.poll_replace(now).await;
    }

    /// The Replace dialog opened: the Remove list's count, as Remove's
    /// dialog asks it, and the conversations its list would hold, over
    /// the store's one predicate with the pending own card rows the
    /// identity's client holds (Q4). A count that cannot be read is told
    /// as `None`, so the dialog opens without `KeyReplaceListOver` rather
    /// than waiting for a count that will not come (§5.2).
    fn replace_asked(&mut self, identity: EndpointId) {
        if self.closed.contains(&identity) {
            return;
        }
        let Some(side) = self.side_mut(&identity) else {
            return;
        };
        let count = u64::try_from(side.client().may_have_reached_count()).unwrap_or(u64::MAX);
        let pending = side.pending_card_routes();
        self.change_told.push(IdentityTold::RemoveCount {
            identity: identity.clone(),
            count,
        });
        let read = pending.map(|p| {
            let matching = self.store.share_again_matches(&identity, &p).ok();
            (matching, !p.is_empty())
        });
        // The new identity takes none of them (STATE.md); a read that
        // fails says nothing and refuses nothing (A 2026-12-03 (iv)).
        let joined = self
            .store
            .handle_speaking_as(identity.clone())
            .channel_joins()
            .ok()
            .map(|rows| !rows.is_empty());
        self.change_told
            .push(replace_count(identity, read.ok(), joined));
    }

    /// Whether a Replace or Finish replacing of `identity` is refused with
    /// nothing touched: no factory, not held, the first identity on a
    /// roster that does not replace it, partly removed, a Remove or another
    /// replacement running, a store that cannot write or a record that
    /// cannot be read
    /// (`replace_is_refused_on_the_first_identity_and_while_a_remove_runs`).
    /// A Turn running is no cause (`a_replace_is_taken_up_while_a_turn_runs`):
    /// the first identity's step 5 waits on it by ending unfinished
    /// (`a_replace_of_the_first_while_its_turn_waits_ends_unfinished_at_step_five`).
    /// And by the
    /// records (A 2026-12-04): an old identity whose record has its
    /// second mark set, its replacement finished, which is neither
    /// replaced again nor finished, on or off
    /// (`no_second_replacement_of_the_first_while_a_record_names_it`),
    /// except a Replace (never a Finish replacing, `finishing`) while it
    /// stands `ReplacedByUnknown`, which settles the record and mints
    /// nothing (§5.4;
    /// `a_marked_settle_not_known_is_replaced_by_unknown_and_replace_settles_it`);
    /// and the new identity of an unmarked record, while the record names
    /// it. The new identity of a marked record is an added identity and
    /// may be replaced, a replacement being a lost key's one way out.
    fn replace_refused(&self, identity: &EndpointId, finishing: bool) -> bool {
        let settles = !finishing
            && matches!(
                self.replacing.states.get(identity),
                Some(ReplaceState::ReplacedByUnknown { .. })
            );
        self.factory.is_none()
            || self
                .index(identity)
                .is_none_or(|i| i == 0 && !self.replacing_first)
            || self.closed.contains(identity)
            || self.removal.is_some()
            || self.replacing.running()
            || self.store.health() == StorageHealth::Degraded
            || self.store.replaces().map_or(true, |records| {
                records.iter().any(|r| {
                    (&r.old == identity && r.turned_off && !settles)
                        || (&r.new == identity && !r.turned_off)
                })
            })
    }

    /// A Replace (`finishing` false) or Finish replacing of `identity`
    /// refused before step 1 or a settle starts, nothing touched: told
    /// with the action it refused, which `KeyReplaceRefused` names
    /// (identity-key §5.4, "Refused before step 1").
    fn refuse_replace(&mut self, identity: EndpointId, finishing: bool) {
        self.change_told.push(IdentityTold::ReplaceRefused {
            identity,
            finishing,
        });
    }

    /// The new identity the record naming `old` names, if one does.
    fn record_of(&self, old: &EndpointId) -> Result<Option<EndpointId>, ()> {
        self.replacement_of(old).map(|r| r.map(|r| r.new))
    }

    /// The record naming `old`, if one does.
    fn replacement_of(&self, old: &EndpointId) -> Result<Option<Replacement>, ()> {
        self.store
            .replaces()
            .map(|records| records.into_iter().find(|r| &r.old == old))
            .map_err(|_| ())
    }

    /// Whether a key file is at `endpoint`'s key path, as the clean-up
    /// rule reads it.
    fn key_file(&self, endpoint: &EndpointId) -> bool {
        self.factory.as_ref().is_some_and(|factory| {
            std::fs::symlink_metadata(identity_key::key_path(&factory.paths, endpoint))
                .is_ok_and(|m| m.file_type().is_file())
        })
    }

    /// The old card's name the new identity's alias is chosen from: its
    /// card's chosen name, else its alias.
    fn old_name(&self, old: &EndpointId) -> String {
        self.store
            .own_card(old)
            .ok()
            .flatten()
            .as_ref()
            .and_then(crate::cards::chosen_card_name)
            .or_else(|| self.aliases.get(old).cloned())
            .unwrap_or_default()
    }

    /// Start step 1 of the Replace of `old`.
    fn start_mint(&mut self, old: EndpointId, told: u64)
    where
        A: AssertingBinding,
    {
        let Some(factory) = self.factory.as_ref() else {
            return;
        };
        let replace = Replace::mint(
            Arc::clone(&factory.admin),
            vec![self.client_kind.clone()],
            crate::alias::alias_for,
            old.clone(),
            &self.old_name(&old),
        );
        #[cfg(feature = "test-hooks")]
        let replace = replace.observing(Box::new(|point| {
            use interweave_human_transport_client::MintPoint;
            reached(match point {
                MintPoint::KeyGenerated => ReplacePoint::KeyGenerated,
                MintPoint::Recorded => ReplacePoint::Recorded,
                MintPoint::Sealed => ReplacePoint::Sealed,
            });
        }));
        self.tell_replace(&old, ReplaceState::Running);
        self.replacing.run = Some(Run {
            old,
            told: Some(told),
            phase: Phase::Minting {
                replace,
                finish: true,
                fresh: true,
                marked: false,
            },
        });
    }

    /// Start the settle of the record naming `old` (§5.3): `finish` goes
    /// on to steps 2 to 5 once it registers. Nothing starts where no
    /// record names `old`. A marked record's settle never finishes: its
    /// replacement is finished, and the settle runs no step 2 to 5 and
    /// restores no default
    /// (`a_marked_settle_not_known_is_replaced_by_unknown_and_replace_settles_it`).
    fn start_settle(&mut self, old: &EndpointId, finish: bool, told: Option<u64>)
    where
        A: AssertingBinding,
    {
        let Ok(Some(Replacement {
            new, turned_off, ..
        })) = self.replacement_of(old)
        else {
            return;
        };
        let finish = finish && !turned_off;
        let Some(factory) = self.factory.as_ref() else {
            return;
        };
        // A marked record's settle is told as its own standing: the
        // replacement stays finished while it runs, so Turn on stays in the
        // first identity's overflow, disabled, where `Running` would take
        // it away and the overflow button with it (§5.4, §8;
        // `a_marked_settle_not_known_is_replaced_by_unknown_and_replace_settles_it`).
        let running = if turned_off {
            ReplaceState::ReplacedBySettling { new: new.clone() }
        } else {
            ReplaceState::Running
        };
        let replace = Replace::settle(
            Arc::clone(&factory.admin),
            vec![self.client_kind.clone()],
            crate::alias::alias_for,
            new,
            &self.old_name(old),
        );
        self.tell_replace(old, running);
        self.replacing.run = Some(Run {
            old: old.clone(),
            told,
            phase: Phase::Minting {
                replace,
                finish,
                fresh: false,
                marked: turned_off,
            },
        });
    }

    /// A list was read (STATE.md A 2026-12-05 (ii)): every kept record
    /// whose new identity it holds leaves the kept set, its lack ended,
    /// and a first identity told `ReplacedByUnknown` whose new identity it
    /// holds is a finished replacement again, `ReplacedBy`, offering no
    /// Replace. It needs the list alone, so a store that cannot be read at
    /// that moment does not keep it from ending a lack
    /// (`a_list_that_holds_the_new_identity_ends_the_lack_whatever_the_store`).
    pub(super) fn list_holds(&mut self, listed: &dyn Fn(&EndpointId) -> bool)
    where
        A: AssertingBinding,
    {
        self.replacing.kept.retain(|(_, new)| !listed(new));
        let back: Vec<(EndpointId, EndpointId)> = self
            .replacing
            .states
            .iter()
            .filter_map(|(old, state)| match state {
                ReplaceState::ReplacedByUnknown { new } if listed(new) => {
                    Some((old.clone(), new.clone()))
                }
                _ => None,
            })
            .collect();
        for (old, new) in back {
            if !self.replacing.names(&old) {
                self.tell_replace(&old, ReplaceState::ReplacedBy { new });
            }
        }
    }

    /// Tell a Turn's end, or hold it back ([`HeldEnd`]) where it is a Turn
    /// off made of the first identity told `ReplacedBy` -- a finished
    /// replacement whose list moment may start a settle -- on a roster
    /// that reads lists at their moments. Not one told
    /// `ReplacedByUnknown`: while its kept record's new identity is
    /// lacking no list moment settles it, so its Turn off keeps its Undo
    /// (§5.4; acceptance 47 (d)'s last part). An end still held is told
    /// first.
    pub(super) fn end_or_hold(&mut self, told: IdentityTold, now: u64) {
        if let Some(earlier) = self.held_end.take() {
            self.tell_end(earlier.told, now);
        }
        let holds = matches!(
            &told,
            IdentityTold::EnabledEnded {
                identity,
                on: false,
                ending: interweave_human_ui_model::DefaultEnding::Done,
            } if matches!(
                self.replacing.states.get(identity),
                Some(ReplaceState::ReplacedBy { .. })
            )
        ) && self.cleaning
            && self.factory.is_some();
        if holds {
            self.held_end = Some(HeldEnd {
                told,
                at: self.enabled_ends,
                answered: false,
            });
        } else {
            self.tell_end(told, now);
        }
    }

    /// A list read started at Turn end count `enabled_at` answered or
    /// failed: a held end it was owed by may go.
    pub(super) fn end_list_answered(&mut self, enabled_at: u64) {
        if let Some(held) = self.held_end.as_mut().filter(|h| enabled_at >= h.at) {
            held.answered = true;
        }
    }

    /// A held end whose read answered: the settle the read owes is
    /// started first, so its standing, `ReplacedBySettling`, is told
    /// before the end; the end is told before the settle is advanced, so
    /// a settle that ends in its first poll -- every admin call ready at
    /// once, as when the admin socket is gone -- still tells its outcome
    /// after the end, never `ReplacedBy` or `ReplacedByUnknown` ahead of
    /// it, which would offer an Undo
    /// (`a_turn_off_whose_settle_starts_at_its_end_is_told_after_it`,
    /// `a_turn_off_whose_settle_fails_in_its_first_poll_is_told_before_it_ends`).
    /// Where no settle starts the end is told as it is.
    pub(super) async fn release_end(&mut self, now: u64)
    where
        A: AssertingBinding,
    {
        if !self.held_end.as_ref().is_some_and(|h| h.answered) {
            return;
        }
        self.start_owed();
        if let Some(held) = self.held_end.take() {
            self.tell_end(held.told, now);
        }
        self.poll_replace(now).await;
    }

    /// Tell `old`'s state, kept as last told.
    fn tell_replace(&mut self, old: &EndpointId, state: ReplaceState) {
        if state == ReplaceState::Offered {
            self.replacing.states.remove(old);
        } else {
            self.replacing.states.insert(old.clone(), state.clone());
        }
        self.stale = true;
        self.change_told.push(IdentityTold::Replace {
            identity: old.clone(),
            state,
        });
    }

    /// The act ends in `state`.
    fn stop(&mut self, old: &EndpointId, state: ReplaceState) -> Went<A> {
        self.tell_replace(old, state);
        Went::Ended
    }

    /// The act ends unfinished, with no line under it.
    fn unfinished(&mut self, old: &EndpointId, new: EndpointId) -> Went<A> {
        self.stop(
            old,
            ReplaceState::Unfinished {
                new,
                trust_line: None,
            },
        )
    }

    /// The replacement and the settles owed, as far as they go without
    /// waiting; the first turn owes a settle of every record whose old
    /// identity is held (§5.3, "at the app's next open"), but tells a
    /// record whose second mark is set `ReplacedBy` from the store, with
    /// no call: its replacement is finished, and only a list that lacks
    /// its new identity owes it a settle ([`Roster::listed`];
    /// `a_marked_record_is_told_replaced_by_at_the_first_turn_with_no_call`).
    /// What is owed is started first ([`Self::start_owed`]), then the
    /// run is advanced.
    pub(super) async fn poll_replace(&mut self, now: u64)
    where
        A: AssertingBinding,
    {
        if self.factory.is_none() {
            return;
        }
        self.start_owed();
        while let Some(run) = self.replacing.run.take() {
            match self.advance(run, now).await {
                Went::Wait(run) => {
                    self.replacing.run = Some(run);
                    return;
                }
                Went::Next(run) => self.replacing.run = Some(run),
                Went::Ended => return,
            }
        }
    }

    /// The first turn's records, and a settle owed started where no act
    /// runs, without advancing it: a settle started tells its standing
    /// here, before any of its calls is polled, so [`Self::release_end`]
    /// can tell a held end between the two.
    fn start_owed(&mut self)
    where
        A: AssertingBinding,
    {
        if self.factory.is_none() {
            return;
        }
        if !self.replacing.started {
            self.replacing.started = true;
            if let Ok(records) = self.store.replaces() {
                for record in records {
                    if self.index(&record.old).is_none() {
                        continue;
                    }
                    if record.turned_off {
                        self.tell_replace(
                            &record.old,
                            ReplaceState::ReplacedBy { new: record.new },
                        );
                    } else {
                        self.replacing.owe(record.old);
                    }
                }
            }
        }
        while self.replacing.run.is_none() && self.removal.is_none() {
            let Some(old) = self.replacing.owed.pop_front() else {
                break;
            };
            // Held or not: an old identity the endpoint list lacks is not
            // held at start, yet its rows and the record wait on this
            // settle (`Self::listed`), which needs only the record, the
            // factory and the old card's name from the store. Its outcome
            // is told of an identity no model holds, and the next list's
            // rule ends the state
            // (`an_owed_settle_runs_for_an_old_identity_not_held`). The
            // first identity's record is settled as any is
            // (`a_marked_record_whose_new_identity_is_gone_is_discarded_and_offered`).
            if !self.closed.contains(&old) {
                self.start_settle(&old, false, None);
            }
        }
    }

    /// One phase of `run`, as far as it goes now.
    async fn advance(&mut self, run: Run<A>, now: u64) -> Went<A>
    where
        A: AssertingBinding,
    {
        let Run { old, told, phase } = run;
        match phase {
            Phase::Minting {
                mut replace,
                finish,
                fresh,
                marked,
            } => {
                let Some(factory) = self.factory.as_ref() else {
                    return Went::Ended;
                };
                let mut local = Local {
                    store: &mut self.store,
                    paths: &factory.paths,
                    cipher: &*factory.cipher,
                };
                let Some(outcome) = replace.poll(now, &mut local) else {
                    return Went::Wait(Run {
                        old,
                        told,
                        phase: Phase::Minting {
                            replace,
                            finish,
                            fresh,
                            marked,
                        },
                    });
                };
                if fresh && matches!(outcome, ReplaceOutcome::Registered { .. }) {
                    reached(ReplacePoint::Added);
                }
                if !fresh {
                    match &outcome {
                        ReplaceOutcome::Unknown { new } => {
                            self.replacing.kept.insert((old.clone(), new.clone()));
                        }
                        ReplaceOutcome::Registered { new, .. }
                        | ReplaceOutcome::NewKeyMissing { new } => {
                            self.replacing.kept.remove(&(old.clone(), new.clone()));
                        }
                        ReplaceOutcome::Failed => self.replacing.kept.retain(|(o, _)| o != &old),
                    }
                }
                if marked {
                    return self.settled_marked(&old, outcome);
                }
                self.minted(old, told, outcome, finish, now)
            }
            Phase::Copying { new, mut copy } => match copy(now) {
                None => Went::Wait(Run {
                    old,
                    told,
                    phase: Phase::Copying { new, copy },
                }),
                Some(CopyEnd::Copied { .. }) => self.withdraw_then_default(old, told, new, now),
                Some(CopyEnd::Full { .. }) => {
                    let Some(factory) = self.factory.as_ref() else {
                        return Went::Ended;
                    };
                    // Every identity of this client but the two, the first
                    // included (§5.3, "Which line shows").
                    let others: Vec<(EndpointId, bool)> = self
                        .held
                        .iter()
                        .enumerate()
                        .filter(|(_, h)| h.endpoint != old && h.endpoint != new)
                        .filter(|(_, h)| !self.closed.contains(&h.endpoint))
                        .map(|(i, h)| (h.endpoint.clone(), i == 0))
                        .collect();
                    let read =
                        ReadingOthers::new(&factory.admin, others, Some(self.seed.clone()), now);
                    Went::Next(Run {
                        old,
                        told,
                        phase: Phase::Reading { new, read },
                    })
                }
                Some(CopyEnd::Stopped { .. }) => self.unfinished(&old, new),
            },
            Phase::Reading { new, mut read } => match read.poll(now) {
                None => Went::Wait(Run {
                    old,
                    told,
                    phase: Phase::Reading { new, read },
                }),
                Some(others) => {
                    let trust_line = trust_line(which_line(others.as_deref()));
                    self.stop(&old, ReplaceState::Unfinished { new, trust_line })
                }
            },
            Phase::Defaulting { new, mut change } => match change.poll(now) {
                None => Went::Wait(Run {
                    old,
                    told,
                    phase: Phase::Defaulting { new, change },
                }),
                Some(end) => {
                    self.default_ends += 1;
                    self.stale = true;
                    self.list_moment();
                    if end != DefaultEnd::Set {
                        return self.unfinished(&old, new);
                    }
                    self.default = Some(new.clone());
                    reached(ReplacePoint::DefaultSet);
                    Went::Next(Run {
                        old,
                        told,
                        phase: Phase::Leaving { new },
                    })
                }
            },
            Phase::Leaving { new } => self.step_five(old, told, new, now).await,
            // Its end comes from the remove's poll.
            phase @ Phase::Removing { .. } => Went::Wait(Run { old, told, phase }),
            Phase::TurningOff { new, mut change } => match change.poll(now) {
                None => Went::Wait(Run {
                    old,
                    told,
                    phase: Phase::TurningOff { new, change },
                }),
                Some(end) => self.turned_off(&old, new, end, now),
            },
        }
    }

    /// Step 5's turning off of the first identity ended. Made -- answered
    /// so, or an answer lost and read back from the list as off -- it
    /// applies as Turn off's does, and then, and only then, the record's
    /// second mark is set: a mark set before the answer would call a
    /// replacement finished whose first identity may still be on
    /// (`replacing_the_first_turns_it_off_marks_and_keeps_the_record`).
    /// Refused or not known, or a mark that cannot be written, the act is
    /// unfinished with the mark unset
    /// (`a_turning_off_refused_or_not_known_leaves_it_unfinished_and_unmarked`).
    fn turned_off(
        &mut self,
        old: &EndpointId,
        new: EndpointId,
        end: DefaultEnd,
        now: u64,
    ) -> Went<A>
    where
        A: AssertingBinding,
    {
        if self.enabled_ended(old, false, end, now)
            != interweave_human_ui_model::DefaultEnding::Done
        {
            return self.unfinished(old, new);
        }
        reached(ReplacePoint::TurnedOff);
        if self.store.mark_turned_off(old).is_err() {
            return self.unfinished(old, new);
        }
        self.replaced(old, &new);
        // After the result, whose own telling lets go of the run's
        // standing in every model: the first identity stays, replaced.
        self.tell_replace(old, ReplaceState::ReplacedBy { new });
        Went::Ended
    }

    /// The settle of a marked record ended: its replacement is finished.
    /// Registered, or the new identity listed with its key missing, the
    /// record kept is `ReplacedBy`; an add not known keeps it as
    /// `ReplacedByUnknown`, whose Replace settles it again
    /// ([`Roster::replace_refused`]); a record discarded -- the add
    /// refused, the new identity's key gone -- is `Offered`, never
    /// `Failed` (A 2026-12-04, §5.4). Nothing goes on to steps 2 to 5, no
    /// default is restored, and no trust is copied to a new identity the
    /// add gives back with its set empty: a settle copies no trust
    /// (`STATE.md`, architect-cto's Q-settle-trust;
    /// `a_marked_settle_not_known_is_replaced_by_unknown_and_replace_settles_it`).
    fn settled_marked(&mut self, old: &EndpointId, outcome: ReplaceOutcome) -> Went<A>
    where
        A: AssertingBinding,
    {
        match outcome {
            ReplaceOutcome::Registered { new, alias } => {
                self.hold_told(new.clone(), alias);
                self.stop(old, ReplaceState::ReplacedBy { new })
            }
            ReplaceOutcome::NewKeyMissing { new } => {
                self.stop(old, ReplaceState::ReplacedBy { new })
            }
            ReplaceOutcome::Unknown { new } => {
                self.stop(old, ReplaceState::ReplacedByUnknown { new })
            }
            ReplaceOutcome::Failed => self.stop(old, ReplaceState::Offered),
        }
    }

    /// Step 1 or a settle ended.
    fn minted(
        &mut self,
        old: EndpointId,
        told: Option<u64>,
        outcome: ReplaceOutcome,
        finish: bool,
        now: u64,
    ) -> Went<A>
    where
        A: AssertingBinding,
    {
        match outcome {
            ReplaceOutcome::Registered { new, alias } => {
                // As Add's success holds one: at once, the front unchanged.
                self.hold_told(new.clone(), alias);
                if finish {
                    self.finish_from(old, told, new, now)
                } else {
                    self.unfinished(&old, new)
                }
            }
            ReplaceOutcome::NewKeyMissing { new } => {
                self.stop(&old, ReplaceState::NewKeyMissing { new })
            }
            ReplaceOutcome::Failed => self.stop(&old, ReplaceState::Failed),
            ReplaceOutcome::Unknown { new } => self.stop(&old, ReplaceState::Unknown { new }),
        }
    }

    /// The new identity's card, from the old card's name and photo as they
    /// are now, where it has none: a card it has is never rewritten (§5.3;
    /// `the_first_turn_settles_a_record_and_finish_writes_a_card_only_where_none_is`).
    /// An old identity
    /// with no card gives none, and the new one is named by its alias.
    fn card_for(&mut self, old: &EndpointId, new: &EndpointId) -> Result<(), ()> {
        if self.store.own_card(new).map_err(|_| ())?.is_some() {
            return Ok(());
        }
        let Some(card) = self.store.own_card(old).map_err(|_| ())? else {
            return Ok(());
        };
        self.store
            .set_own_card(
                &OwnCard {
                    endpoint: new.clone(),
                    name: card.name,
                    surname: card.surname,
                    photo: card.photo,
                    // The old card's mark with its name: a label the person
                    // never saved stays "No name yet" on the new identity
                    // (`the_new_card_carries_the_old_cards_saved_mark`).
                    person_saved: card.person_saved,
                },
                (self.wall)(),
            )
            .map_err(|_| ())
    }

    /// Steps 2 to 5, from the key's check: the card, the carry unless
    /// carried, then the trust copy.
    fn finish_from(
        &mut self,
        old: EndpointId,
        told: Option<u64>,
        new: EndpointId,
        now: u64,
    ) -> Went<A>
    where
        A: AssertingBinding,
    {
        if !self.key_file(&new) {
            return self.stop(&old, ReplaceState::NewKeyMissing { new });
        }
        if self.card_for(&old, &new).is_err() {
            return self.unfinished(&old, new);
        }
        let carried = match self.store.replaces() {
            Ok(records) => records
                .into_iter()
                .find(|r| r.old == old && r.new == new)
                .map(|r| r.carried),
            Err(_) => return self.unfinished(&old, new),
        };
        // The record went meanwhile: nothing is left to finish.
        let Some(carried) = carried else {
            return self.stop(&old, ReplaceState::Offered);
        };
        if !carried {
            match self.carry(&old, &new, told) {
                Ok(()) => reached(ReplacePoint::Carried),
                Err(Some(matching)) => {
                    // Nothing of step 2 written: the person is asked with
                    // the new count (§5.3).
                    self.change_told.push(IdentityTold::FinishCount {
                        identity: old.clone(),
                        matching,
                    });
                    return self.unfinished(&old, new);
                }
                Err(None) => return self.unfinished(&old, new),
            }
        }
        let Some(factory) = self.factory.as_ref() else {
            return Went::Ended;
        };
        let copy = TrustCopy::new(
            &factory.admin,
            old.clone(),
            new.clone(),
            Some(self.seed.clone()),
            now,
        );
        #[cfg(feature = "test-hooks")]
        let copy = copy.observing(Box::new(|n| reached(ReplacePoint::TrustPeer(n))));
        let mut copy = copy;
        Went::Next(Run {
            old,
            told,
            phase: Phase::Copying {
                new,
                copy: Box::new(move |now| copy.poll(now)),
            },
        })
    }

    /// Step 2's carry: `Err(Some(matching))` where the list would leave a
    /// conversation out that the person was not told of, `Err(None)` on
    /// any other refusal. With no count told (a Finish replacing with no
    /// dialog), more matches than the list holds is asked first.
    fn carry(
        &mut self,
        old: &EndpointId,
        new: &EndpointId,
        told: Option<u64>,
    ) -> Result<(), Option<u64>> {
        let pending = self
            .side_mut(old)
            .ok_or(None)?
            .pending_card_routes()
            .map_err(|_| None)?;
        let cap = u64::try_from(SHARE_AGAIN_CAP).unwrap_or(u64::MAX);
        if told.is_none() {
            let matching = self
                .store
                .share_again_matches(old, &pending)
                .map_err(|_| None)?;
            if matching > cap {
                return Err(Some(matching));
            }
        }
        // No count told and none over the bound: the carry's recount
        // refuses one that grew past it, as against a count of 0.
        match self.store.carry(old, new, &pending, told.unwrap_or(0)) {
            Ok(Carried::Written { .. }) => Ok(()),
            Ok(Carried::Grew { matching }) => Err(Some(matching)),
            Err(_) => Err(None),
        }
    }

    /// Step 3, then step 4 where the old identity is the default, else
    /// step 5.
    fn withdraw_then_default(
        &mut self,
        old: EndpointId,
        told: Option<u64>,
        new: EndpointId,
        now: u64,
    ) -> Went<A>
    where
        A: AssertingBinding,
    {
        let Some(side) = self.side_mut(&old) else {
            return self.unfinished(&old, new);
        };
        let (updates, withdrawn) = side.withdraw_own_cards();
        if !updates.is_empty() {
            self.replacing.updates.push((old.clone(), updates));
        }
        if withdrawn.is_err() {
            return self.unfinished(&old, new);
        }
        reached(ReplacePoint::CardsWithdrawn);
        if self.default.as_ref() != Some(&old) {
            return Went::Next(Run {
                old,
                told,
                phase: Phase::Leaving { new },
            });
        }
        // A change of the default the person asked is waited for: one at
        // a time (Q-B3).
        if self.default_change.is_some() {
            return self.unfinished(&old, new);
        }
        let Some(factory) = self.factory.as_ref() else {
            return Went::Ended;
        };
        let change = DefaultChange::new(Arc::clone(&factory.admin), new.clone(), now);
        Went::Next(Run {
            old,
            told,
            phase: Phase::Defaulting { new, change },
        })
    }

    /// Step 5 by its arm, the first identity's chosen by its place. The
    /// remove sent, the run waits for its answer; stopped before it, the
    /// old identity's rows there, the act is unfinished; stopped with its
    /// rows gone, the result is told and then Remove's own state (Q1).
    /// The first identity's turning off is sent unless a change of the
    /// default or a Turn runs, which leaves the act unfinished: one change
    /// at a time.
    async fn step_five(
        &mut self,
        old: EndpointId,
        told: Option<u64>,
        new: EndpointId,
        now: u64,
    ) -> Went<A>
    where
        A: AssertingBinding,
    {
        let how = if self.index(&old) == Some(0) {
            StepFive::TurnOff
        } else {
            StepFive::Remove
        };
        match how {
            StepFive::TurnOff => {
                if self.default_change.is_some() || self.enabled_change.is_some() {
                    return self.unfinished(&old, new);
                }
                let Some(factory) = self.factory.as_ref() else {
                    return Went::Ended;
                };
                let change =
                    EnabledChange::new(Arc::clone(&factory.admin), old.clone(), false, now);
                Went::Next(Run {
                    old,
                    told,
                    phase: Phase::TurningOff { new, change },
                })
            }
            StepFive::Remove => match self.remove(&old, now, now, true).await {
                None => Went::Wait(Run {
                    old,
                    told,
                    phase: Phase::Removing { new },
                }),
                Some(_) if self.closed.contains(&old) => {
                    self.replaced(&old, &new);
                    self.change_told.push(IdentityTold::RemoveEnded {
                        identity: old,
                        ending: RemoveEnding::UnfinishedRows,
                    });
                    Went::Ended
                }
                Some(_) => self.unfinished(&old, new),
            },
        }
    }

    /// The administrative remove of a replacement's step 5 answered: the
    /// result, then, not finished, Remove's own state (Q1). `false` when
    /// no replacement waits for `identity`'s remove.
    pub(super) fn replace_removal_ended(&mut self, identity: &EndpointId, end: RemoveEnd) -> bool {
        let waits =
            self.replacing.run.as_ref().is_some_and(|run| {
                &run.old == identity && matches!(run.phase, Phase::Removing { .. })
            });
        if !waits {
            return false;
        }
        let Some(Run {
            old,
            phase: Phase::Removing { new, .. },
            ..
        }) = self.replacing.run.take()
        else {
            return false;
        };
        match end {
            RemoveEnd::Done => {
                self.unhold(&old);
                self.replaced(&old, &new);
            }
            RemoveEnd::NotFinished => {
                self.replaced(&old, &new);
                self.change_told.push(IdentityTold::RemoveEnded {
                    identity: old,
                    ending: RemoveEnding::UnfinishedRows,
                });
            }
        }
        true
    }

    /// The result (§5.4): the new identity in front, its last-front row
    /// written, `KeyReplaced` told and its share-again list.
    fn replaced(&mut self, old: &EndpointId, new: &EndpointId) {
        self.replacing.forget(old);
        // The new identity may be in front already -- the default comes
        // in front when Remove takes the old one from there, which wrote
        // the row naming it ([`Roster::unhold`]) -- and the row is written
        // either way. A row that cannot be written leaves the switch
        // done; the next start resolves the front as any start does.
        if self.holds(new) {
            self.front = new.clone();
            self.remember_front();
        }
        self.stale = true;
        self.change_told.push(IdentityTold::Replaced {
            new: new.clone(),
            old: old.clone(),
        });
        self.tell_share_again(new);
    }

    /// The share-again list of `new`, each row titled from `new`'s contact
    /// for its route. A list that cannot be read is not told.
    fn tell_share_again(&mut self, new: &EndpointId) {
        let Ok(routes) = self.store.share_again(new) else {
            return;
        };
        let contacts = self.store.handle_speaking_as(new.clone());
        let rows = routes
            .into_iter()
            .map(|(peer, endpoint): (TransportIdentity, EndpointId)| {
                let title = contacts
                    .contact_for_route(&peer, &endpoint)
                    .ok()
                    .flatten()
                    .map(|c| c.display_name);
                ShareAgainRow {
                    peer,
                    endpoint,
                    title,
                }
            })
            .collect();
        self.change_told.push(IdentityTold::ShareAgain {
            new: new.clone(),
            rows,
        });
    }

    /// After an identity's rows went -- a Remove, the clean-up rule -- an
    /// old identity whose record went with them stands as before: Replace
    /// offered (§5.3, "The new identity's key is missing": "the old
    /// identity's page then shows this state's block with Replace again").
    pub(super) fn records_gone(&mut self) {
        let Ok(records) = self.store.replaces() else {
            return;
        };
        let gone: Vec<EndpointId> = self
            .replacing
            .states
            .iter()
            .filter(|(old, state)| {
                !matches!(
                    state,
                    ReplaceState::Failed
                        | ReplaceState::Running
                        | ReplaceState::ReplacedBySettling { .. }
                ) && !records.iter().any(|r| &r.old == *old)
            })
            .map(|(old, _)| old.clone())
            .collect();
        for old in gone {
            self.tell_replace(&old, ReplaceState::Offered);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// §5.2 as the design owner ruled it (2026-12-02): a count that
    /// cannot be read is told all the same, as `None`, so the dialog
    /// opens as at or under the bound instead of waiting; the pending
    /// rows' answer goes with it. Mutation: the unread case not told (the
    /// build before), or told as 0.
    #[test]
    fn a_count_that_cannot_be_read_is_told_as_none() {
        let id = EndpointId::from_ed25519_public(&[3; 32]);
        let told = |read| match replace_count(id.clone(), read, None) {
            IdentityTold::ReplaceCount {
                identity,
                matching,
                pending,
                ..
            } => {
                assert_eq!(identity, id);
                (matching, pending)
            }
            other => panic!("{other:?}"),
        };
        assert_eq!(told(Some((Some(4_100), true))), (Some(4_100), Some(true)));
        assert_eq!(told(Some((None, false))), (None, Some(false)));
        assert_eq!(told(None), (None, None), "the pending rows unread");
    }
}
