// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! Replace with a new identity, the person's half
//! (design/2026-10-24-identity-key.md §5.1 to §5.4, §8, §10): where a
//! replacement stands on an old identity's page, the confirmation and
//! Finish replacing's dialog, the result's line and the share-again list.
//! Presentation state, no I/O: [`crate::Identities`] holds it, the root
//! runs the replacement and tells each change ([`ReplaceStanding`]).
//!
//! Replace is offered on the first identity as on an added one, also
//! with the first held alone (§5.1;
//! `the_first_identity_is_offered_replace_alone_or_among_others`): its
//! replacement turns it off, and the record's second mark, once set,
//! shows as [`ReplaceStanding::ReplacedBy`].

use interweave_transport_api::{EndpointId, TransportIdentity};

use crate::identities::{IdentityKey, Said};
use crate::identity_remove::RemoveList;
use crate::labels::{UiText, by_count, count_text, fill, isolated, placeholder_en, short_peer};
use crate::model::cards::KeyProblem;

/// How many conversations the share-again list holds at most: the store's
/// `SHARE_AGAIN_CAP` (`STATE.md`, Q-bound (a)), which this crate does not
/// depend on; `interweave-human-app-core` asserts the two equal at compile
/// time. Past it the dialogs say `KeyReplaceListOver`.
pub const SHARE_AGAIN_LIMIT: u64 = 4_096;

/// What a confirmed Replace tells the root it counted, `matching` being
/// the count the dialog was told, `None` where it could not be read. THE
/// ONE PLACE this choice is made (the design owner's ruling of
/// 2026-12-02, §5.2): an unread count opens the dialog as at or under the
/// bound and is told as 0, which the store's recount at the write turns
/// into a stop where more match than the list holds, after which Finish
/// replacing asks with the real count
/// (`an_unread_count_opens_the_dialog_with_no_line_and_tells_zero`).
#[must_use]
pub const fn told_of(matching: Option<u64>) -> u64 {
    match matching {
        Some(n) => n,
        None => 0,
    }
}

/// The line under `KeyReplaceUnfinished` where the copy of trust stopped
/// at the overlay's row bound (§5.3, "Which line shows").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrustLineKind {
    /// `KeyReplaceTrustFull`, with `KeyReplaceTrustFullRemove` after it
    /// where `remove_line`.
    Full {
        /// The node holds an added identity other than the two.
        remove_line: bool,
    },
    /// `KeyReplaceTrustFullOutside`.
    Outside,
    /// `KeyReplaceTrustFullInherited`.
    Inherited,
}

/// Where a Replace of an old identity stands, as the root tells it
/// (app-core's `ReplaceState`, by key).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReplaceStanding {
    /// No record names it: Replace is offered and opens its dialog.
    Offered,
    /// Step 1, steps 2 to 5 or a settle runs: `KeyReplacing` in place of
    /// the actions, and no Remove.
    Running,
    /// Step 1 failed, no record left: `KeyReplaceFailed` in `error` under
    /// the actions, Replace offered.
    Failed,
    /// A record kept whose add is not known: `KeyReplaceUnknown` under the
    /// actions, Replace offered, which settles it with no dialog.
    Unknown {
        /// The new identity the kept record names.
        new: IdentityKey,
    },
    /// `new` registered, steps 2 to 5 not all run: `KeyReplaceUnfinished`,
    /// the trust line if any, and Finish replacing.
    Unfinished {
        /// The new identity.
        new: IdentityKey,
        /// The line under `KeyReplaceUnfinished`.
        trust: Option<TrustLineKind>,
    },
    /// `new`'s key is missing: `KeyReplaceNewKeyMissing` and Open {new}.
    NewKeyMissing {
        /// The new identity.
        new: IdentityKey,
    },
    /// The first identity's record with its second mark set: `new` has
    /// replaced it (§5.4). Its block reads `KeyReplacedBy` after the key
    /// kind's lines and offers no action, on or off, while the record
    /// names it; Turn on and a Turn off's Undo are offered again.
    ReplacedBy {
        /// The new identity.
        new: IdentityKey,
    },
    /// The first identity's record with its second mark set, kept by a
    /// settle that could not tell whether `new`, which the list lacked,
    /// is still on the device (§5.4, "A finished replacement whose new
    /// identity the list lacks"): the kind's lines, no `KeyReplacedBy`,
    /// Replace offered, which settles the record again with no dialog,
    /// and `KeyReplacedByUnknown` under the actions. The replacement is
    /// finished: Turn on and a Turn off's Undo stay offered.
    ReplacedByUnknown {
        /// The new identity the kept record names.
        new: IdentityKey,
    },
    /// A settle of the first identity's record with its second mark set
    /// runs (§5.4, "A finished replacement whose new identity the list
    /// lacks"): the block and the overflow are as [`Self::Running`]'s --
    /// `KeyReplacing`, every item shown disabled, Make default among them
    /// -- but the replacement is finished, so Turn on stays in the
    /// overflow, disabled, and the overflow button keeps an item
    /// (`a_marked_settle_keeps_turn_on_disabled_and_withdraws_the_undo`).
    /// A Turn off's Undo is withdrawn as the settle starts, and a Turn
    /// off whose end is told while it runs offers none.
    ReplacedBySettling {
        /// The new identity the record names.
        new: IdentityKey,
    },
}

impl ReplaceStanding {
    /// Whether an act runs on the record: step 1, steps 2 to 5 or a
    /// settle ([`Self::Running`]), or a marked record's settle
    /// ([`Self::ReplacedBySettling`]). `KeyReplacing` shows in place of
    /// the actions, and Remove is not offered.
    pub(crate) const fn runs(&self) -> bool {
        matches!(self, Self::Running | Self::ReplacedBySettling { .. })
    }

    /// The new identity a record names, where the standing says one: its
    /// page offers no Replace, which would make a third identity and
    /// leave the old one unreplaced (§5.3). None for a record whose second
    /// mark is set: that replacement is done, and its new identity is
    /// replaceable as any other (architect-cto, 2026-12-04;
    /// `replaced_by_reads_its_line_and_offers_nothing_on_or_off`).
    pub(crate) const fn new_identity(&self) -> Option<&IdentityKey> {
        match self {
            Self::Unknown { new } | Self::Unfinished { new, .. } | Self::NewKeyMissing { new } => {
                Some(new)
            }
            Self::Offered
            | Self::Running
            | Self::Failed
            | Self::ReplacedBy { .. }
            | Self::ReplacedByUnknown { .. }
            | Self::ReplacedBySettling { .. } => None,
        }
    }

    /// The line the new identity's page shows in `KeyNoNewKey`'s place
    /// while its key cannot be used: `KeyReplaceNewUnknown` while the
    /// record is kept with its add not known -- only a settle on the old
    /// identity answers it, so the line points there and not to a Remove
    /// (§5.3) -- else `KeyReplaceNewRemove`
    /// (`the_new_identity_of_a_not_known_record_says_so_and_offers_no_replace`).
    pub(crate) const fn new_page_line(&self) -> UiText {
        match self {
            Self::Unknown { .. } => UiText::KeyReplaceNewUnknown,
            _ => UiText::KeyReplaceNewRemove,
        }
    }
}

/// Whether an identity is offered Replace by what it is (§5.1), apart
/// from where a replacement of it stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Offer {
    /// Not offered, and no line in its place: a root that does not
    /// replace this identity, a partly removed one (Save is not allowed
    /// there), or a key that opens.
    No,
    /// Offered.
    Yes,
    /// Offered once the card has a name, which it has not:
    /// `KeyReplaceNeedsName` stands where Replace would.
    NeedsName,
}

/// What the block's action does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReplaceActionKind {
    /// Replace with a new identity: its dialog, or a settle with none.
    Replace,
    /// Finish replacing.
    Finish,
    /// Open {new}: the new identity's page.
    OpenNew(IdentityKey),
}

/// The block's one replacement action.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplaceAction {
    /// What it does.
    pub kind: ReplaceActionKind,
    /// Its label.
    pub said: Said,
    /// A text button: after Try again for "temporarily unusable", and
    /// Open {new}; else filled tonal (Save stays the page's one filled
    /// button, §5.1).
    pub text_button: bool,
}

/// One line of the block, and whether it is drawn in `error`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockLine {
    /// The words.
    pub said: Said,
    /// Drawn in `error`: `KeyReplaceFailed` and `KeyReplaceRefused`.
    pub error: bool,
}

/// What a replacement adds to §4.1's key block on one identity's page,
/// in reading order after `KeyCannotShare`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ReplaceBlockView {
    /// `KeyNoNewKey`, or on a new identity a record names whose key
    /// cannot be used, `KeyReplaceNewRemove` -- `KeyReplaceNewUnknown`
    /// while the record's add is not known -- in its place; none for "key
    /// folder not safe", and for "temporarily unusable" none but the
    /// record's line.
    pub no_new_key: Option<Said>,
    /// Lines read before the action: `KeyReplaceUnfinished` and the trust
    /// lines, `KeyReplaceNewKeyMissing`, or `KeyReplacedBy` (text, no stop
    /// of its own, §8).
    pub before: Vec<BlockLine>,
    /// The action, if one is offered.
    pub action: Option<ReplaceAction>,
    /// `KeyReplaceNeedsName`, text and no Tab stop (§8), in Replace's
    /// place -- after `KeyNoNewKey`, or after Try again for "temporarily
    /// unusable" -- exactly where the card has no name and Replace would
    /// stand here if it had one (§5.1;
    /// `a_page_whose_card_has_no_name_says_a_saved_name_brings_replace`).
    pub needs_name: Option<Said>,
    /// `KeyReplacing`, with its progress indicator, in place of every
    /// action of the block (Try again included).
    pub progress: Option<Said>,
    /// `KeyReplaceRefused`, in `error`, its Replace or its Finish
    /// replacing form: under the actions, before [`Self::after`]; the
    /// block's last line where it draws neither action, or no `after`
    /// (§5.4, "Refused before step 1"). A text line, never a Tab stop,
    /// that takes focus as it shows (§8; the view's
    /// `a_refusal_draws_its_line_under_the_action_and_focuses_it`).
    pub refused: Option<BlockLine>,
    /// The line under the actions: `KeyReplaceFailed`,
    /// `KeyReplaceUnknown` or `KeyReplacedByUnknown`. Never
    /// `KeyReplaceFailed` beside [`Self::refused`], which takes its place
    /// (`a_refusal_shows_its_line_and_focuses_it`).
    pub after: Option<BlockLine>,
}

impl ReplaceBlockView {
    /// The block with `KeyReplaceRefused` on `name`'s page: its Finish
    /// replacing form where `finishing`, else its Replace form. It takes
    /// the place of `KeyReplaceFailed` alone -- both answer Replace, and
    /// it answers the later press -- and every other line and the
    /// actions stay as they were, since nothing was written (§5.4).
    #[must_use]
    pub(crate) fn with_refused(mut self, name: &str, finishing: bool) -> Self {
        let text = if finishing {
            UiText::KeyReplaceRefusedFinish
        } else {
            UiText::KeyReplaceRefused
        };
        self.refused = Some(BlockLine {
            said: Said::of(text).with("identity", name.to_owned()),
            error: true,
        });
        self.after
            .take_if(|l| l.said.text == UiText::KeyReplaceFailed);
        self
    }
}

/// Which dialog is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReplaceDialogKind {
    /// §5.2's confirmation.
    Replace,
    /// §5.3's "Finish replacing over the list's bound".
    Finish,
}

/// A dialog as a view draws it, top to bottom.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplaceDialogView {
    /// The identity it is on.
    pub key: IdentityKey,
    /// Which one.
    pub kind: ReplaceDialogKind,
    /// `KeyReplaceTitle` or `KeyReplaceFinishTitle`.
    pub title: Said,
    /// Its lines in §5.2's (or §5.3's) order.
    pub lines: Vec<Said>,
    /// `Cancel`, the first focus.
    pub cancel: UiText,
    /// `KeyReplaceConfirm` or `KeyReplaceFinish`.
    pub confirm: UiText,
    /// The confirm filled in `error`: Replace on an added identity, and
    /// on a "possibly a newer version's" key.
    pub danger: bool,
}

/// What the Replace dialog was told for its opening.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Counted {
    /// Asked, not answered yet: no dialog is drawn.
    Waiting,
    /// Answered: the matching count, `None` where it was not read.
    Told {
        matching: Option<u64>,
        pending: bool,
        /// A stored join of the old identity was read: `KeyReplaceChannels`.
        /// `false` where none was, or the read failed (STATE.md, A
        /// 2026-12-03 (iv)).
        joined: bool,
    },
}

/// Whether the first identity was on or off as its Replace dialog opened
/// (§5.2), which its line is taken from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FirstIs {
    /// On: `KeyReplaceTurnsOff`.
    On,
    /// Already off: `KeyReplaceStaysOff`.
    Off,
}

/// A dialog held by [`crate::Identities`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ReplaceDialog {
    pub(crate) key: IdentityKey,
    /// The old identity's name, isolated, kept from its opening.
    pub(crate) name: String,
    pub(crate) kind: ReplaceDialogKind,
    /// "Possibly a newer version's": `KeyReplaceOldNewer`.
    pub(crate) newer: bool,
    /// The identity replaced is the first, and whether it was on or off
    /// as the dialog opened: `KeyReplaceTurnsOff`, or `KeyReplaceStaysOff`,
    /// in the Remove list's place.
    pub(crate) first: Option<FirstIs>,
    /// The Remove list's count.
    pub(crate) may_have_reached: u64,
    pub(crate) counted: Counted,
}

impl ReplaceDialog {
    pub(crate) const fn replace(
        key: IdentityKey,
        name: String,
        newer: bool,
        first: Option<FirstIs>,
    ) -> Self {
        Self {
            key,
            name,
            kind: ReplaceDialogKind::Replace,
            newer,
            first,
            may_have_reached: 0,
            counted: Counted::Waiting,
        }
    }

    pub(crate) const fn finish(key: IdentityKey, name: String, matching: u64) -> Self {
        Self {
            key,
            name,
            kind: ReplaceDialogKind::Finish,
            newer: false,
            first: None,
            may_have_reached: 0,
            counted: Counted::Told {
                matching: Some(matching),
                pending: false,
                joined: false,
            },
        }
    }

    /// Whether it is drawn: once its count was told.
    pub(crate) const fn shown(&self) -> bool {
        matches!(self.counted, Counted::Told { .. })
    }

    /// The count its confirm tells the root.
    pub(crate) const fn told(&self) -> u64 {
        match self.counted {
            Counted::Told { matching, .. } => told_of(matching),
            Counted::Waiting => 0,
        }
    }

    fn naming(&self, text: UiText) -> Said {
        Said::of(text).with("identity", self.name.clone())
    }

    /// `desired_channels`: the profile's `channels.desired` names a
    /// channel, which the first identity's dialog says
    /// (`KeyReplaceDesired`).
    pub(crate) fn view(&self, desired_channels: bool) -> Option<ReplaceDialogView> {
        let Counted::Told {
            matching,
            pending,
            joined,
        } = self.counted
        else {
            return None;
        };
        let over = list_over(&self.name, matching);
        Some(match self.kind {
            ReplaceDialogKind::Replace => {
                let mut lines = vec![
                    self.naming(UiText::KeyReplaceBody),
                    self.naming(UiText::KeyReplaceCarries),
                ];
                if let Some(first) = self.first {
                    // The first identity is turned off, not removed: its
                    // conversations stay to read, so no Remove list and
                    // nothing said to stay apart from them (§5.2). One
                    // already off stays off, since step 5 leaves it as it
                    // is: "is then turned off" would name an act that
                    // does not happen.
                    lines.push(self.naming(match first {
                        FirstIs::On => UiText::KeyReplaceTurnsOff,
                        FirstIs::Off => UiText::KeyReplaceStaysOff,
                    }));
                } else {
                    lines.push(self.naming(UiText::KeyReplaceRemoves));
                    lines.extend(RemoveList::of(&self.name, self.may_have_reached).lines());
                    lines.push(self.naming(UiText::KeyReplaceKeepsList));
                }
                lines.extend(over);
                if self.newer {
                    lines.push(Said::of(UiText::KeyReplaceOldNewer));
                }
                if pending {
                    lines.push(Said::of(UiText::KeyReplacePending));
                }
                if joined {
                    lines.push(Said::of(UiText::KeyReplaceChannels));
                }
                if self.first.is_some() && desired_channels {
                    lines.push(Said::of(UiText::KeyReplaceDesired));
                }
                ReplaceDialogView {
                    key: self.key.clone(),
                    kind: self.kind,
                    title: self.naming(UiText::KeyReplaceTitle),
                    lines,
                    cancel: UiText::Cancel,
                    confirm: UiText::KeyReplaceConfirm,
                    // An added identity's conversations and contacts are
                    // deleted with no Undo, and a newer version's key may
                    // be one an update could keep; replacing the first
                    // identity otherwise deletes nothing (§5.2).
                    danger: self.first.is_none() || self.newer,
                }
            }
            ReplaceDialogKind::Finish => ReplaceDialogView {
                key: self.key.clone(),
                kind: self.kind,
                title: self.naming(UiText::KeyReplaceFinishTitle),
                lines: over.into_iter().collect(),
                cancel: UiText::Cancel,
                confirm: UiText::KeyReplaceFinish,
                danger: false,
            },
        })
    }
}

/// `KeyReplaceListOver`, only past the list's bound: `{limit}` the bound
/// and `{left}` the count less it, each formatted as a count, `{left}` in
/// its plural form.
fn list_over(name: &str, matching: Option<u64>) -> Option<Said> {
    let left = matching?
        .checked_sub(SHARE_AGAIN_LIMIT)
        .filter(|l| *l > 0)?;
    Some(
        Said::of(by_count(
            left,
            UiText::KeyReplaceListOverOne,
            UiText::KeyReplaceListOver,
        ))
        .with("identity", name.to_owned())
        .with("limit", count_text(SHARE_AGAIN_LIMIT))
        .with("left", count_text(left)),
    )
}

/// One row of a new identity's share-again list, as the root tells it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShareAgainEntry {
    /// The remote peer.
    pub peer: TransportIdentity,
    /// The remote endpoint.
    pub endpoint: EndpointId,
    /// The new identity's contact's name for the route, if it has one.
    pub title: Option<String>,
}

impl ShareAgainEntry {
    /// The row's text: the contact's name, else the route as the client
    /// shows a route (its short `PeerId` and the route's label).
    #[must_use]
    pub fn text(&self) -> String {
        self.title.as_ref().map_or_else(
            || {
                fill(
                    placeholder_en::text(UiText::DirectTitle),
                    &[
                        ("peer", &short_peer(self.peer.as_str())),
                        ("route", self.endpoint.as_str()),
                    ],
                )
            },
            |t| isolated(t),
        )
    }
}

/// The share-again list on a new identity's card page (§5.4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShareAgainView {
    /// `KeyShareAgainTitle`.
    pub title: UiText,
    /// Its rows, most recently shared first.
    pub rows: Vec<ShareAgainEntry>,
    /// `KeyShareAgainDone`.
    pub done: UiText,
}

/// The block on `name`'s page, by its key's kind, whether it is offered
/// Replace (`offers`, [`Offer`]), and where a replacement of it stands. `new_of` is
/// set on a new identity a record names, with the old identity's name.
/// `held_off` is set while another act runs that the root would refuse a
/// Replace or Finish replacing under: the block's lines stay, and neither
/// action is offered (Open {new}, which starts nothing, is).
pub(crate) fn block(
    problem: &KeyProblem,
    name: &str,
    offers: Offer,
    held_off: bool,
    standing: Option<&ReplaceStanding>,
    new_of: Option<(&str, UiText)>,
    name_of: &dyn Fn(&IdentityKey) -> String,
) -> ReplaceBlockView {
    let naming = |text| Said::of(text).with("identity", name.to_owned());
    let not_now = matches!(problem, KeyProblem::NotNow);
    let no_new_key = match (problem, new_of) {
        (KeyProblem::DirUnsafe { .. }, _) | (KeyProblem::NotNow, None) => None,
        // Replacing a new identity would make a third and leave the old
        // one unreplaced (§5.3): the record's own line, in `KeyNoNewKey`'s
        // place, and for "temporarily unusable" in the same place, before
        // Try again.
        (_, Some((old, line))) => Some(Said::of(line).with("old", old.to_owned())),
        _ => Some(Said::of(UiText::KeyNoNewKey)),
    };
    let mut view = ReplaceBlockView {
        no_new_key,
        ..ReplaceBlockView::default()
    };
    // A replaced first identity reads `KeyReplacedBy` after the kind's
    // lines (before Try again where its kind keeps one), with no Replace
    // and no Finish replacing, whether it is on or off and whatever else
    // would offer Replace: no second replacement of it is made while the
    // new identity exists (§5.4).
    if let Some(ReplaceStanding::ReplacedBy { new }) = standing {
        view.before.push(BlockLine {
            said: Said::of(UiText::KeyReplacedBy).with("new", name_of(new)),
            error: false,
        });
        return view;
    }
    if offers == Offer::No || new_of.is_some() || matches!(problem, KeyProblem::DirUnsafe { .. }) {
        return view;
    }
    // No card name to make the new card and alias from (§5.1): the line
    // that a saved name brings Replace, where Replace itself would be
    // drawn -- offered, or offered again after a failure or a kept record
    // -- and not while another act holds Replace off. A standing that
    // draws Finish replacing or Open {new} is left as a nameless card had
    // it before: those name the new identity, not the card's name.
    if offers == Offer::NeedsName {
        let would_draw_replace = !held_off
            && matches!(
                standing.unwrap_or(&ReplaceStanding::Offered),
                ReplaceStanding::Offered
                    | ReplaceStanding::Failed
                    | ReplaceStanding::Unknown { .. }
                    | ReplaceStanding::ReplacedByUnknown { .. }
            );
        if would_draw_replace {
            view.needs_name = Some(Said::of(UiText::KeyReplaceNeedsName));
        }
        return view;
    }
    let replace = ReplaceAction {
        kind: ReplaceActionKind::Replace,
        said: Said::of(UiText::KeyReplace),
        text_button: not_now,
    };
    match standing.unwrap_or(&ReplaceStanding::Offered) {
        ReplaceStanding::Offered => view.action = Some(replace),
        ReplaceStanding::Running | ReplaceStanding::ReplacedBySettling { .. } => {
            view.progress = Some(naming(UiText::KeyReplacing));
        }
        ReplaceStanding::Failed => {
            view.action = Some(replace);
            view.after = Some(BlockLine {
                said: naming(UiText::KeyReplaceFailed),
                error: true,
            });
        }
        ReplaceStanding::Unknown { .. } => {
            view.action = Some(replace);
            view.after = Some(BlockLine {
                said: naming(UiText::KeyReplaceUnknown),
                error: false,
            });
        }
        ReplaceStanding::Unfinished { new, trust } => {
            let new_name = name_of(new);
            let line = |text| BlockLine {
                said: Said::of(text).with("new", new_name.clone()),
                error: false,
            };
            view.before.push(line(UiText::KeyReplaceUnfinished));
            match trust {
                Some(TrustLineKind::Full { remove_line }) => {
                    view.before.push(line(UiText::KeyReplaceTrustFull));
                    if *remove_line {
                        view.before.push(line(UiText::KeyReplaceTrustFullRemove));
                    }
                }
                Some(TrustLineKind::Outside) => {
                    view.before.push(line(UiText::KeyReplaceTrustFullOutside));
                }
                Some(TrustLineKind::Inherited) => {
                    view.before.push(line(UiText::KeyReplaceTrustFullInherited));
                }
                None => {}
            }
            view.action = Some(ReplaceAction {
                kind: ReplaceActionKind::Finish,
                said: Said::of(UiText::KeyReplaceFinish),
                text_button: not_now,
            });
        }
        ReplaceStanding::ReplacedBy { .. } => {}
        // A finished replacement whose new identity could not be checked
        // (§5.4): `KeyReplacedBy` is not shown, since the new identity
        // may be gone, nor `KeyReplaceUnknown`, whose "has not changed"
        // is false of a finished replacement.
        ReplaceStanding::ReplacedByUnknown { new } => {
            view.action = Some(replace);
            view.after = Some(BlockLine {
                said: Said::of(UiText::KeyReplacedByUnknown).with("new", name_of(new)),
                error: false,
            });
        }
        ReplaceStanding::NewKeyMissing { new } => {
            let new_name = name_of(new);
            view.before.push(BlockLine {
                said: Said::of(UiText::KeyReplaceNewKeyMissing).with("new", new_name.clone()),
                error: false,
            });
            view.action = Some(ReplaceAction {
                kind: ReplaceActionKind::OpenNew(new.clone()),
                said: Said::of(UiText::KeyReplaceOpenNew).with("new", new_name),
                text_button: true,
            });
        }
    }
    if held_off
        && view.action.as_ref().is_some_and(|a| {
            matches!(
                a.kind,
                ReplaceActionKind::Replace | ReplaceActionKind::Finish
            )
        })
    {
        view.action = None;
    }
    view
}

/// The line of the block a change of standing focuses (§8): the progress
/// line as a run starts; as one ends, the line it ends on -- the trust
/// line where one shows, else `KeyReplaceUnfinished`; `KeyReplaceNewKeyMissing`;
/// `KeyReplaceFailed`; `KeyReplaceUnknown`; `KeyReplacedByUnknown`. A
/// marked record's settle (§5.4) that ends with the record kept and the
/// new identity listed focuses `KeyReplacedBy`, and one that discards the
/// record focuses Replace, drawn again with no line: the progress line
/// that held focus is gone either way (§8, ux-designer-01's answer to
/// rust-ui-dev-02's j205 question). A finished replacement tells
/// `ReplacedBy` only after its result has let go of the run, so it moves
/// nothing here: `KeyReplaced` takes focus on the new identity's page.
pub(crate) fn focus_on_change(
    was: Option<&ReplaceStanding>,
    now: &ReplaceStanding,
) -> Option<crate::identities::IdentityFocus> {
    use crate::identities::IdentityFocus;
    let was_running = was.is_some_and(ReplaceStanding::runs);
    match now {
        ReplaceStanding::Running | ReplaceStanding::ReplacedBySettling { .. } if !was_running => {
            Some(IdentityFocus::ReplaceProgress)
        }
        _ if !was_running => None,
        // A replacement done is told by `KeyReplaced` on the new
        // identity's page, which takes focus there.
        ReplaceStanding::Running | ReplaceStanding::ReplacedBySettling { .. } => None,
        ReplaceStanding::Offered => Some(IdentityFocus::ReplaceAction),
        ReplaceStanding::Failed
        | ReplaceStanding::Unknown { .. }
        | ReplaceStanding::ReplacedByUnknown { .. } => Some(IdentityFocus::ReplaceAfter),
        ReplaceStanding::Unfinished { trust, .. } => {
            Some(IdentityFocus::ReplaceBefore(usize::from(trust.is_some())))
        }
        ReplaceStanding::NewKeyMissing { .. } | ReplaceStanding::ReplacedBy { .. } => {
            Some(IdentityFocus::ReplaceBefore(0))
        }
    }
}

#[cfg(test)]
mod tests {
    use interweave_test_support::endpoint_keys::endpoint_id;

    use super::*;
    use crate::identities::{
        FrontOutcome, HeldIdentity, Identities, IdentityFocus, IdentityIntent, IdentityState,
        PageItem,
    };
    use crate::identity_profile::{ProfileEndpoint, ProfileFacts};

    fn key(tag: &str) -> IdentityKey {
        IdentityKey::new(endpoint_id(tag).as_str())
    }

    fn name(tag: &str) -> String {
        isolated(&format!("Name {tag}"))
    }

    /// `a` first and default, the others added; `keyless` with a key of
    /// that kind.
    fn holding(tags: &[&str], keyless: &[(&str, KeyProblem)]) -> Vec<HeldIdentity> {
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
                key_problem: keyless.iter().find(|(k, _)| k == t).map(|(_, p)| p.clone()),
            })
            .collect()
    }

    fn model(tags: &[&str], keyless: &[(&str, KeyProblem)]) -> Identities {
        let mut m = Identities::new();
        m.set_changes(true);
        m.set_replaces_first(true);
        m.held_changed(holding(tags, keyless)).unwrap();
        m.start(None);
        m
    }

    /// `b`'s key lost, added beside the first identity `a`.
    fn lost_b() -> Identities {
        model(&["a", "b"], &[("b", KeyProblem::Missing)])
    }

    fn act(m: &mut Identities, intent: IdentityIntent) -> FrontOutcome {
        m.act(intent, false)
    }

    fn focus(m: &Identities) -> Option<IdentityFocus> {
        m.focus_request().map(|(_, f)| f)
    }

    fn english(said: Option<&Said>) -> Option<String> {
        said.map(Said::english)
    }

    /// The dialog open on `b`, its counts told.
    fn opened(m: &mut Identities, matching: Option<u64>, pending: bool) -> ReplaceDialogView {
        assert_eq!(
            act(m, IdentityIntent::ReplaceAction(key("b"))),
            FrontOutcome::ReplaceAsked(key("b"))
        );
        assert_eq!(m.replace_dialog(), None, "not drawn before its count");
        m.remove_count(&key("b"), 0);
        m.replace_count(&key("b"), matching, pending);
        m.replace_dialog().expect("drawn")
    }

    /// The endpoint list naming `tags`, each on but those in `off`, and
    /// `default` the profile's default.
    fn facts(tags: &[&str], off: &[&str], default: &str) -> ProfileFacts {
        ProfileFacts {
            endpoints: tags
                .iter()
                .map(|t| ProfileEndpoint {
                    key: key(t),
                    on: !off.contains(t),
                })
                .collect(),
            default: Some(key(default)),
        }
    }

    /// `a` first with its key `kind`, `b` the new identity a record may
    /// name, `c` the default; the list names `off` turned off.
    fn first_lost(kind: KeyProblem, off: &[&str]) -> Identities {
        let tags = ["a", "b", "c"];
        let mut held = holding(&tags, &[("a", kind)]);
        held[0].is_default = false;
        held[2].is_default = true;
        let mut m = Identities::new();
        m.set_changes(true);
        m.set_replaces_first(true);
        m.held_changed(held).unwrap();
        m.start(None);
        m.profile_told(facts(&tags, off, "c")).unwrap();
        m
    }

    /// The first identity's dialog opened, its counts told.
    fn first_opened(m: &mut Identities, matching: Option<u64>, pending: bool) -> ReplaceDialogView {
        assert_eq!(
            act(m, IdentityIntent::ReplaceAction(key("a"))),
            FrontOutcome::ReplaceAsked(key("a"))
        );
        m.replace_count(&key("a"), matching, pending);
        m.replace_dialog().expect("drawn")
    }

    fn page_of(m: &mut Identities, tag: &str) -> crate::identities::IdentityPageView {
        act(m, IdentityIntent::OpenIdentities);
        act(m, IdentityIntent::OpenRow(key(tag)));
        m.identity_page().unwrap()
    }

    /// §5.1, "Where a client cannot yet finish a replacement, it does not
    /// offer one": a root that changes identities but does not say it
    /// replaces the first one (as Android's root did, before it replaced
    /// the first) offers the first identity part 1's interim,
    /// `KeyNoNewKey` and no action,
    /// held alone or among others, while an added identity is still
    /// offered Replace. Mutation: `offers_replace` without the root's
    /// word -- the first identity offered Replace.
    #[test]
    fn a_root_that_does_not_replace_the_first_offers_it_no_replace() {
        for held in [&["a", "b"][..], &["a"]] {
            let mut m = model(
                held,
                &[("a", KeyProblem::Missing), ("b", KeyProblem::Missing)],
            );
            m.set_replaces_first(false);
            let block = m.replace_block(&key("a")).unwrap();
            assert_eq!(
                block.no_new_key,
                Some(Said::of(UiText::KeyNoNewKey)),
                "{held:?}"
            );
            assert_eq!(block.action, None, "{held:?}: no Replace on the first");
            if held.len() == 2 {
                let added = m.replace_block(&key("b")).unwrap().action.unwrap();
                assert_eq!(added.kind, ReplaceActionKind::Replace);
            }
        }
    }

    /// §5.1 and acceptance 46 (k): the first identity is offered Replace
    /// as an added one is -- after `KeyNoNewKey`, filled tonal -- among
    /// others and held alone, where its page is the one Your card opens
    /// and the dialog opens over it; without a saved card name, held
    /// alone too, it is offered none. Mutations: `!h.is_first` back in
    /// the offer; `shows_identity()` back in it -- the first held alone
    /// offered none.
    #[test]
    fn the_first_identity_is_offered_replace_alone_or_among_others() {
        let m = model(
            &["a", "b"],
            &[("a", KeyProblem::Damaged), ("b", KeyProblem::Damaged)],
        );
        for t in ["a", "b"] {
            let block = m.replace_block(&key(t)).unwrap();
            assert_eq!(block.no_new_key, Some(Said::of(UiText::KeyNoNewKey)), "{t}");
            let action = block.action.unwrap();
            assert_eq!(action.kind, ReplaceActionKind::Replace, "{t}");
            assert_eq!(action.said, Said::of(UiText::KeyReplace));
            assert!(!action.text_button, "filled tonal");
        }
        let mut m = model(&["a", "b"], &[("a", KeyProblem::Damaged)]);
        assert_eq!(
            act(&mut m, IdentityIntent::ReplaceAction(key("a"))),
            FrontOutcome::ReplaceAsked(key("a"))
        );

        let mut alone = model(&["a"], &[("a", KeyProblem::Missing)]);
        assert!(!alone.shows_identity(), "one held: no Your identities");
        let block = alone.replace_block(&key("a")).unwrap();
        assert_eq!(block.action.unwrap().kind, ReplaceActionKind::Replace);
        let d = first_opened(&mut alone, Some(1), false);
        assert_eq!(d.key, key("a"));
        assert_eq!(focus(&alone), Some(IdentityFocus::ReplaceCancel));
        assert_eq!(
            act(&mut alone, IdentityIntent::ReplaceConfirm),
            FrontOutcome::Replacing {
                key: key("a"),
                told: 1
            }
        );

        let mut held = holding(&["a"], &[("a", KeyProblem::Missing)]);
        held[0].card_saved = false;
        let mut m = Identities::new();
        m.set_changes(true);
        m.set_replaces_first(true);
        m.held_changed(held).unwrap();
        assert_eq!(
            m.replace_block(&key("a")).unwrap().action,
            None,
            "no card name"
        );
    }

    /// §5.2 and acceptance 22: the first identity's dialog reads
    /// `KeyReplaceBody`, `KeyReplaceCarries`, `KeyReplaceTurnsOff`, the
    /// list-over line, `KeyReplaceOldNewer` and `KeyReplacePending` where
    /// they apply -- no `KeyReplaceRemoves`, Remove list or
    /// `KeyReplaceKeepsList` -- and its Replace is in `error` only for a
    /// newer version's key. Mutations: the first branch dropped -- the
    /// Remove list; `danger` true for every identity; false for a newer
    /// version's.
    #[test]
    fn the_first_identitys_dialog_turns_it_off_and_is_not_in_error() {
        let a = name("a");
        let naming = |t| Said::of(t).with("identity", a.clone());
        let mut m = first_lost(KeyProblem::Missing, &[]);
        let d = first_opened(&mut m, Some(1), true);
        assert_eq!(
            d.lines,
            vec![
                naming(UiText::KeyReplaceBody),
                naming(UiText::KeyReplaceCarries),
                naming(UiText::KeyReplaceTurnsOff),
                Said::of(UiText::KeyReplacePending),
            ]
        );
        assert!(!d.danger, "nothing is deleted");
        assert_eq!(
            d.lines[2].english(),
            format!(
                "{a} is then turned off. You can still read its conversations and contacts. While {a} is off, it cannot send or receive messages."
            )
        );

        let mut m = first_lost(KeyProblem::NewerVersion, &[]);
        let d = first_opened(&mut m, Some(4_097), false);
        let texts: Vec<UiText> = d.lines.iter().map(|l| l.text).collect();
        assert_eq!(
            texts,
            vec![
                UiText::KeyReplaceBody,
                UiText::KeyReplaceCarries,
                UiText::KeyReplaceTurnsOff,
                UiText::KeyReplaceListOverOne,
                UiText::KeyReplaceOldNewer,
            ]
        );
        assert!(d.danger, "a newer version's key: in error");
    }

    /// §5.2 and acceptance 48 (c): the first identity already off as its
    /// dialog opens reads `KeyReplaceStaysOff` in `KeyReplaceTurnsOff`'s
    /// place, and one on reads `KeyReplaceTurnsOff` and no
    /// `KeyReplaceStaysOff`; the line is the state's at the opening, so
    /// the identity turned on while the dialog shows changes nothing.
    /// Mutations: `FirstIs::Off` drawn as `KeyReplaceTurnsOff`; the
    /// opening reading the identity as on whatever the list says.
    #[test]
    fn the_first_identitys_dialog_says_it_stays_off_where_it_already_is() {
        let a = name("a");
        let mut m = first_lost(KeyProblem::Missing, &["a"]);
        let d = first_opened(&mut m, Some(1), false);
        let texts: Vec<UiText> = d.lines.iter().map(|l| l.text).collect();
        assert_eq!(
            texts,
            vec![
                UiText::KeyReplaceBody,
                UiText::KeyReplaceCarries,
                UiText::KeyReplaceStaysOff,
            ]
        );
        assert!(!d.danger, "nothing is deleted");
        assert_eq!(
            d.lines[2].english(),
            format!(
                "{a} stays turned off. You can still read its conversations and contacts. While {a} is off, it cannot send or receive messages."
            )
        );
        m.profile_told(facts(&["a", "b", "c"], &[], "c")).unwrap();
        assert_eq!(
            m.replace_dialog().unwrap().lines[2].text,
            UiText::KeyReplaceStaysOff,
            "as it opened"
        );

        let mut m = first_lost(KeyProblem::Missing, &[]);
        let texts: Vec<UiText> = first_opened(&mut m, Some(1), false)
            .lines
            .iter()
            .map(|l| l.text)
            .collect();
        assert!(texts.contains(&UiText::KeyReplaceTurnsOff), "on: {texts:?}");
        assert!(
            !texts.contains(&UiText::KeyReplaceStaysOff),
            "on: {texts:?}"
        );
    }

    /// Identity-key §3, §8 and acceptance 48 (b): the key block's
    /// consequence line is `KeyCannotShareOff` while the newest list names
    /// the identity off, and `KeyCannotShare` while it is on, asked again
    /// as a Turn on or a Turn off ends; an identity a list does not name,
    /// or before any list, is on. Mutations: `listed_off` read as
    /// `!is_on` -- an identity the list does not name off; the line fixed
    /// to `KeyCannotShare`.
    #[test]
    fn the_consequence_line_says_off_while_the_list_names_the_identity_off() {
        let mut m = first_lost(KeyProblem::Missing, &["a"]);
        assert_eq!(m.cannot_share_line(&key("a")), UiText::KeyCannotShareOff);
        assert_eq!(m.cannot_share_line(&key("b")), UiText::KeyCannotShare);
        m.profile_told(facts(&["a", "b", "c"], &[], "c")).unwrap();
        assert_eq!(
            m.cannot_share_line(&key("a")),
            UiText::KeyCannotShare,
            "turned on"
        );
        m.profile_told(facts(&["a", "b", "c"], &["a"], "c"))
            .unwrap();
        assert_eq!(
            m.cannot_share_line(&key("a")),
            UiText::KeyCannotShareOff,
            "off again"
        );
        m.profile_told(facts(&["b", "c"], &[], "c")).unwrap();
        assert_eq!(
            m.cannot_share_line(&key("a")),
            UiText::KeyCannotShare,
            "a list that does not name it"
        );
        assert_eq!(
            lost_b().cannot_share_line(&key("b")),
            UiText::KeyCannotShare,
            "no list yet"
        );
        assert_eq!(
            Said::of(UiText::KeyCannotShareOff).english(),
            "This identity is off, so it cannot send or receive messages. You cannot share this card because this identity's key cannot be used."
        );
    }

    /// `a` (first, its key `kind`) and `c` held with one card name, `b`
    /// apart: a replacement's new identity takes the old card's name.
    fn twins(kind: KeyProblem) -> Identities {
        let mut held = holding(&["a", "b", "c"], &[("a", kind)]);
        held[0].is_default = false;
        held[2].is_default = true;
        held[0].card_name = Some("Ada".to_owned());
        held[2].card_name = Some("Ada".to_owned());
        let mut m = Identities::new();
        m.set_changes(true);
        m.set_replaces_first(true);
        m.held_changed(held).unwrap();
        m.start(Some(key("c")));
        m
    }

    fn twin(tag: &str) -> String {
        format!("\u{2068}Ada\u{2069} (\u{2066}{}\u{2069})", key(tag).short())
    }

    /// Identities §6.1 and acceptance 48 (a): the lines of a replacement
    /// that name its other identity name it as `IdentityNameTwin` where
    /// the names are the same -- `KeyReplacedBy` on the old identity's
    /// page and the record's lines naming {new}, `KeyReplaceNewRemove` on
    /// the new one's naming {old} -- each `{short}` the identity's row's
    /// second line; renamed, each by its name alone. Mutation:
    /// `replace_block` passing `isolated_name` as `name_of` -- the name
    /// alone; `named_beside` comparing with the other identity itself.
    #[test]
    fn a_replacements_lines_name_the_other_identity_apart_from_a_twin() {
        let mut m = twins(KeyProblem::Missing);
        m.replace_told(&key("a"), ReplaceStanding::ReplacedBy { new: key("c") });
        let line = m.replace_block(&key("a")).unwrap().before[0].said.english();
        assert_eq!(line, format!("{} has replaced this identity.", twin("c")));
        act(&mut m, IdentityIntent::OpenIdentities);
        assert!(line.contains(&m.your_identities().unwrap().rows[2].second_line));

        let mut m = twins(KeyProblem::Missing);
        m.replace_told(&key("a"), ReplaceStanding::NewKeyMissing { new: key("c") });
        let block = m.replace_block(&key("a")).unwrap();
        assert_eq!(
            block.before[0].said.english(),
            Said::of(UiText::KeyReplaceNewKeyMissing)
                .with("new", twin("c"))
                .english()
        );
        assert_eq!(
            block.action.unwrap().said.english(),
            Said::of(UiText::KeyReplaceOpenNew)
                .with("new", twin("c"))
                .english()
        );

        let mut m = twins(KeyProblem::Missing);
        let mut held = m.held().to_vec();
        held[2].key_problem = Some(KeyProblem::Missing);
        m.held_changed(held).unwrap();
        m.replace_told(
            &key("a"),
            ReplaceStanding::Unfinished {
                new: key("c"),
                trust: None,
            },
        );
        let old = m.replace_block(&key("c")).unwrap().no_new_key.unwrap();
        assert_eq!(old.values, vec![("old", twin("a"))]);

        // Renamed: the names compared as held when the line is drawn.
        let mut m = twins(KeyProblem::Missing);
        let mut held = m.held().to_vec();
        held[2].card_name = Some("Bea".to_owned());
        m.held_changed(held).unwrap();
        m.replace_told(&key("a"), ReplaceStanding::ReplacedBy { new: key("c") });
        assert_eq!(
            m.replace_block(&key("a")).unwrap().before[0].said.values,
            vec![("new", isolated("Bea"))]
        );
    }

    /// Identities §6.1, identity-key §5.4 and acceptance 48 (a):
    /// `KeyReplaced` names both identities, each as `IdentityNameTwin`
    /// where the names are the same, {new} once; named apart, each alone.
    /// Mutation: `replaced_line` naming {old} by the name alone.
    #[test]
    fn replaced_names_both_identities_apart_from_a_twin() {
        let mut m = twins(KeyProblem::Missing);
        m.replaced(&key("c"), &key("a"), "Ada".to_owned());
        assert_eq!(
            m.replaced_line(&key("c")).unwrap().english(),
            format!(
                "{} has replaced {}. Your contacts get the new card only when you share it with them.",
                twin("c"),
                twin("a")
            )
        );
        let mut m = twins(KeyProblem::Missing);
        m.replaced(&key("c"), &key("a"), "Ann".to_owned());
        assert_eq!(
            m.replaced_line(&key("c")).unwrap().values,
            vec![("new", isolated("Ada")), ("old", isolated("Ann"))]
        );
    }

    /// Identities §6.1 and §13, identity-key §5.3 and acceptance 31 (j267):
    /// step 5 stopped after the rows' delete, the snackbar on the new
    /// identity's page names the old identity as `IdentityNameTwin` where
    /// the name read from its card before step 5 and the new identity's
    /// card name are the same, with the short `EndpointId` its row shows,
    /// and by that name alone where they differ -- never compared by the
    /// alias its row falls back to once the card is gone; a plain Remove's
    /// snackbar names it alone. Mutations: the old identity named by its
    /// held name now (`shown_name`, its alias) -- no twin; named alone.
    #[test]
    fn an_unfinished_remove_after_a_replacement_names_the_old_identity_apart_only_from_a_twin() {
        // `a` partly removed: its card gone, so its row reads its alias.
        let partly = |m: &mut Identities| {
            let mut held = m.held().to_vec();
            held[0].card_name = None;
            held[0].state = IdentityState::PartlyRemoved;
            m.held_changed(held).unwrap();
        };
        let mut m = twins(KeyProblem::Missing);
        let old = m.shown_name(&key("a")).unwrap();
        assert_eq!(old, "Ada", "as held, not isolated");
        partly(&mut m);
        assert_eq!(m.shown_name(&key("a")).unwrap(), "alias-a");
        m.replaced(&key("c"), &key("a"), old.clone());
        m.replace_remove_unfinished(&key("a"), &old);
        let snack = m.change_snackbar().unwrap().1.clone();
        assert_eq!(snack.values, vec![("identity", twin("a"))]);
        act(&mut m, IdentityIntent::OpenIdentities);
        assert!(
            snack
                .english()
                .contains(&m.your_identities().unwrap().rows[0].second_line)
        );

        let mut m = twins(KeyProblem::Missing);
        let mut held = m.held().to_vec();
        held[2].card_name = Some("Bea".to_owned());
        m.held_changed(held).unwrap();
        partly(&mut m);
        m.replaced(&key("c"), &key("a"), "Ada".to_owned());
        m.replace_remove_unfinished(&key("a"), "Ada");
        assert_eq!(
            m.change_snackbar().unwrap().1.values,
            vec![("identity", isolated("Ada"))],
            "named apart"
        );
    }

    /// §5.2 and acceptance 42: `KeyReplaceChannels` only where a stored
    /// join of the old identity was read, after `KeyReplacePending` and
    /// before `KeyReplaceDesired`; none where none was, nor where the read
    /// failed, and the dialog opens all the same (STATE.md, A 2026-12-03
    /// (iv)). Mutation: the line said for a failed read (`None`).
    #[test]
    fn the_replace_dialog_names_channels_only_where_a_join_was_read() {
        for (joined, said) in [(Some(true), true), (Some(false), false), (None, false)] {
            let mut m = first_lost(KeyProblem::Missing, &[]);
            m.set_desired_channels(true);
            assert_eq!(
                act(&mut m, IdentityIntent::ReplaceAction(key("a"))),
                FrontOutcome::ReplaceAsked(key("a"))
            );
            m.replace_count_joined(&key("a"), Some(1), true, joined);
            let d = m.replace_dialog().expect("drawn: never refused for it");
            let channels = Said::of(UiText::KeyReplaceChannels);
            assert_eq!(d.lines.contains(&channels), said, "{joined:?}");
            if said {
                assert_eq!(
                    d.lines[d.lines.len() - 3..],
                    [
                        Said::of(UiText::KeyReplacePending),
                        channels,
                        Said::of(UiText::KeyReplaceDesired)
                    ]
                );
            }
        }
        let mut m = lost_b();
        assert_eq!(
            act(&mut m, IdentityIntent::ReplaceAction(key("b"))),
            FrontOutcome::ReplaceAsked(key("b"))
        );
        m.remove_count(&key("b"), 0);
        m.replace_count_joined(&key("b"), Some(1), false, Some(true));
        assert_eq!(
            m.replace_dialog().unwrap().lines.last(),
            Some(&Said::of(UiText::KeyReplaceChannels)),
            "an added identity's too"
        );
    }

    /// §5.2 and acceptance 43: `KeyReplaceDesired` is the first
    /// identity's dialog's last line where `channels.desired` names a
    /// channel; none without one, and none on an added identity's.
    /// Mutations: the told flag ignored; `self.first` dropped from the
    /// condition -- the added identity's dialog says it.
    #[test]
    fn the_first_identitys_dialog_says_desired_only_with_channels() {
        let mut m = first_lost(KeyProblem::Missing, &[]);
        m.set_desired_channels(true);
        let d = first_opened(&mut m, Some(1), true);
        assert_eq!(
            d.lines[d.lines.len() - 2..],
            [
                Said::of(UiText::KeyReplacePending),
                Said::of(UiText::KeyReplaceDesired)
            ]
        );
        assert_eq!(
            d.lines.last().unwrap().english(),
            "This device's settings automatically join some channels as this identity. After the replacement, while this identity is off, the settings do not join these channels as any of your identities. You can join them yourself as the new identity."
        );
        let mut m = first_lost(KeyProblem::Missing, &[]);
        let d = first_opened(&mut m, Some(1), false);
        assert!(!d.lines.contains(&Said::of(UiText::KeyReplaceDesired)));
        let mut m = lost_b();
        m.set_desired_channels(true);
        let d = opened(&mut m, Some(1), false);
        assert!(!d.lines.contains(&Said::of(UiText::KeyReplaceDesired)));
    }

    /// §5.4 and acceptance 23, 46 (a): with the record's second mark set,
    /// the first identity's block reads its kind's lines, then
    /// `KeyReplacedBy` naming the new identity -- for "temporarily
    /// unusable" before Try again, with no `KeyNoNewKey` -- and offers no
    /// Replace and no Finish replacing, whether it is off or turned on
    /// again; the new identity, whose replacement is done, is offered
    /// Replace as any identity is. Mutations: the `ReplacedBy` line built
    /// after the offer's early return -- no line; `new_identity` naming
    /// `new` for `ReplacedBy` -- no Replace on `b`.
    #[test]
    fn replaced_by_reads_its_line_and_offers_nothing_on_or_off() {
        let replaced_by = Said::of(UiText::KeyReplacedBy).with("new", name("b"));
        assert_eq!(
            replaced_by.english(),
            format!("{} has replaced this identity.", name("b"))
        );
        for off in [&["a"][..], &[]] {
            let mut m = first_lost(KeyProblem::Missing, off);
            m.replace_told(&key("a"), ReplaceStanding::ReplacedBy { new: key("b") });
            let block = m.replace_block(&key("a")).unwrap();
            assert_eq!(block.no_new_key, Some(Said::of(UiText::KeyNoNewKey)));
            assert_eq!(
                block.before,
                vec![BlockLine {
                    said: replaced_by.clone(),
                    error: false
                }]
            );
            assert_eq!(
                (block.action, block.progress, block.after),
                (None, None, None)
            );
            assert_eq!(
                act(&mut m, IdentityIntent::ReplaceAction(key("a"))),
                FrontOutcome::Unchanged,
                "off {off:?}: a press asks nothing"
            );
        }
        let mut m = first_lost(KeyProblem::NotNow, &["a"]);
        m.replace_told(&key("a"), ReplaceStanding::ReplacedBy { new: key("b") });
        let block = m.replace_block(&key("a")).unwrap();
        assert_eq!(block.no_new_key, None);
        assert_eq!(block.before[0].said, replaced_by);
        assert_eq!(block.action, None);

        // The new identity of a done replacement is replaceable.
        let tags = ["a", "b", "c"];
        let mut held = holding(
            &tags,
            &[("a", KeyProblem::Missing), ("b", KeyProblem::Missing)],
        );
        held[0].is_default = false;
        held[2].is_default = true;
        let mut m = Identities::new();
        m.set_changes(true);
        m.set_replaces_first(true);
        m.held_changed(held).unwrap();
        m.profile_told(facts(&tags, &["a"], "c")).unwrap();
        m.replace_told(&key("a"), ReplaceStanding::ReplacedBy { new: key("b") });
        let new = m.replace_block(&key("b")).unwrap();
        assert_eq!(new.no_new_key, Some(Said::of(UiText::KeyNoNewKey)));
        assert_eq!(new.action.unwrap().kind, ReplaceActionKind::Replace);
    }

    /// §8's row for a settle of a finished first identity's record, and
    /// acceptance 47 (b): started by Replace and ended `added` or
    /// `unchanged` (told `ReplacedBy` again), focus goes to `KeyReplacedBy`,
    /// the block's first line before its actions; ended `refused` (the
    /// record discarded, told `Offered`), to Replace, drawn again with no
    /// line. The progress line that held focus is gone in both. A finished
    /// replacement's own `ReplacedBy`, told after its result let go of the
    /// run, moves nothing: `KeyReplaced` takes focus on the new identity's
    /// page. Mutations: `ReplacedBy` after a run focusing nothing -- no
    /// `ReplaceBefore(0)`; `Offered` after a run focusing nothing -- no
    /// `ReplaceAction`.
    #[test]
    fn a_marked_settle_focuses_replaced_by_or_replace_as_it_ends() {
        let b = name("b");
        let mut m = first_lost(KeyProblem::Missing, &["a"]);
        let asked = m.focus_request();
        m.replace_told(&key("a"), ReplaceStanding::ReplacedBy { new: key("b") });
        assert_eq!(
            m.focus_request(),
            asked,
            "the result's ReplacedBy moves nothing"
        );
        let settling = ReplaceStanding::ReplacedBySettling { new: key("b") };
        m.replace_pressed_for_test(&key("a"));
        m.replace_told(&key("a"), settling.clone());
        assert_eq!(focus(&m), Some(IdentityFocus::ReplaceProgress));
        m.replace_told(&key("a"), ReplaceStanding::ReplacedBy { new: key("b") });
        let block = m.replace_block(&key("a")).unwrap();
        assert_eq!(
            block.before.first().map(|l| &l.said),
            Some(&Said::of(UiText::KeyReplacedBy).with("new", b.clone()))
        );
        assert_eq!(focus(&m), Some(IdentityFocus::ReplaceBefore(0)));
        assert_eq!(m.replace_focus_page(), Some(&key("a")));

        let mut m = first_lost(KeyProblem::Missing, &["a"]);
        m.replace_told(&key("a"), ReplaceStanding::ReplacedBy { new: key("b") });
        m.replace_pressed_for_test(&key("a"));
        m.replace_told(&key("a"), settling);
        m.replace_told(&key("a"), ReplaceStanding::Offered);
        let block = m.replace_block(&key("a")).unwrap();
        assert_eq!(block.action.unwrap().kind, ReplaceActionKind::Replace);
        assert_eq!((block.before.len(), block.after), (0, None), "no line");
        assert_eq!(focus(&m), Some(IdentityFocus::ReplaceAction));
        assert_eq!(m.replace_focus_page(), Some(&key("a")));
    }

    /// §8, "the old identity's page opened while a settle at the app's
    /// open runs", and the finished first identity's row ("Started by
    /// Replace"): a settle the root runs at the app's open, with nothing
    /// asked, moves no focus as it starts or as it ends, whatever it ends
    /// in; the same settle started by Replace moves focus at both. A press
    /// asked earlier, of a run that then ended, makes no later settle a
    /// pressed one. Mutations: focus asked whatever the press -- the
    /// open's settle moves it; the pressed run never let go of -- the
    /// later settle moves it.
    #[test]
    fn a_settle_at_the_open_moves_no_focus_as_it_starts_or_ends() {
        for (marked, end) in [
            (false, ReplaceStanding::Unknown { new: key("b") }),
            (false, ReplaceStanding::NewKeyMissing { new: key("b") }),
            (false, ReplaceStanding::Failed),
            (true, ReplaceStanding::ReplacedByUnknown { new: key("b") }),
            (true, ReplaceStanding::ReplacedBy { new: key("b") }),
            (true, ReplaceStanding::Offered),
        ] {
            let mut m = first_lost(KeyProblem::Missing, &["a"]);
            // As the root tells each: a marked record's settle runs as
            // `ReplacedBySettling`.
            let running = if marked {
                m.replace_told(&key("a"), ReplaceStanding::ReplacedBy { new: key("b") });
                ReplaceStanding::ReplacedBySettling { new: key("b") }
            } else {
                ReplaceStanding::Running
            };
            let asked = m.focus_request();
            m.replace_told(&key("a"), running.clone());
            m.replace_told(&key("a"), end.clone());
            assert_eq!(m.focus_request(), asked, "at the open, {end:?}");

            m.replace_pressed_for_test(&key("a"));
            m.replace_told(&key("a"), running.clone());
            assert_eq!(focus(&m), Some(IdentityFocus::ReplaceProgress), "{end:?}");
            m.replace_told(&key("a"), end.clone());
            let pressed = m.focus_request();
            assert_ne!(
                pressed.map(|(_, f)| f),
                Some(IdentityFocus::ReplaceProgress),
                "{end:?}"
            );
            assert_ne!(pressed, None, "pressed, {end:?}");

            m.replace_told(&key("a"), running);
            m.replace_told(&key("a"), end.clone());
            assert_eq!(m.focus_request(), pressed, "a later settle, {end:?}");
        }
    }

    /// §5.4 ("A finished replacement whose new identity the list lacks"),
    /// §8 and acceptance 47 (b): a settle of the first identity's marked
    /// record that ends with the record kept draws the kind's lines, no
    /// `KeyReplacedBy` and no `KeyReplaceUnknown`, Replace among the
    /// actions and `KeyReplacedByUnknown` naming the new identity as the
    /// block's last line, under the actions and not in `error`, focused;
    /// Replace pressed settles the record with no dialog. Off or on, the
    /// identity keeps Turn on and `IdentityDefaultNeedsOn` (in
    /// `an_unfinished_first_identity_is_offered_no_turn_on`) and a Turn
    /// off's Undo (in `a_turn_off_of_an_unfinished_first_identity_has_no_undo`).
    /// Mutations: the standing's arm drawing no action -- no Replace;
    /// drawing `KeyReplacedBy` before -- `before` not empty; its focus
    /// `None` -- not `ReplaceAfter`; the press's settle not matching it
    /// -- the dialog is asked.
    #[test]
    fn replaced_by_unknown_offers_replace_that_settles_under_its_line() {
        let b = name("b");
        for off in [&["a"][..], &[]] {
            let mut m = first_lost(KeyProblem::Missing, off);
            m.replace_told(&key("a"), ReplaceStanding::ReplacedBy { new: key("b") });
            m.replace_pressed_for_test(&key("a"));
            m.replace_told(
                &key("a"),
                ReplaceStanding::ReplacedBySettling { new: key("b") },
            );
            m.replace_told(
                &key("a"),
                ReplaceStanding::ReplacedByUnknown { new: key("b") },
            );
            let block = m.replace_block(&key("a")).unwrap();
            assert_eq!(block.no_new_key, Some(Said::of(UiText::KeyNoNewKey)));
            assert_eq!(block.before, Vec::new(), "off {off:?}: no KeyReplacedBy");
            assert_eq!(block.progress, None);
            let action = block.action.unwrap();
            assert_eq!(action.kind, ReplaceActionKind::Replace);
            let after = block.after.unwrap();
            assert!(!after.error, "nothing is known to have failed");
            assert_eq!(
                after.said,
                Said::of(UiText::KeyReplacedByUnknown).with("new", b.clone())
            );
            assert_eq!(
                after.said.english(),
                format!(
                    "{b} has replaced this identity. InterWeave could not check whether {b} is still on this device. Choose Replace with a new identity to check again. Checking again does not make a second new identity."
                )
            );
            assert_eq!(focus(&m), Some(IdentityFocus::ReplaceAfter), "off {off:?}");
            assert_eq!(m.replace_focus_page(), Some(&key("a")));
            assert_eq!(
                act(&mut m, IdentityIntent::ReplaceAction(key("a"))),
                FrontOutcome::Replacing {
                    key: key("a"),
                    told: 0
                },
                "off {off:?}: a settle, no dialog"
            );
            assert_eq!(m.replace_dialog(), None);
        }
        // "temporarily unusable": no `KeyNoNewKey`, Replace a text button.
        let mut m = first_lost(KeyProblem::NotNow, &["a"]);
        m.replace_told(
            &key("a"),
            ReplaceStanding::ReplacedByUnknown { new: key("b") },
        );
        let block = m.replace_block(&key("a")).unwrap();
        assert_eq!(block.no_new_key, None);
        assert!(block.action.unwrap().text_button);
        assert_eq!(block.after.unwrap().said.text, UiText::KeyReplacedByUnknown);
    }

    /// §5.3 (rust-ui-dev-02's Q8) and acceptance 46 (g), (i): while a
    /// record names the first identity with its second mark unset -- the
    /// step running, not known, unfinished, its new key missing -- the
    /// first identity, off, is offered no Turn on and its page shows no
    /// `IdentityDefaultNeedsOn`; with no record, after a failure, and
    /// once the mark is set, both are back. An added identity off with a
    /// standing of its own keeps its Turn on. Mutations: the guard
    /// dropped from `can_turn_on`; from `needs_on_line`; `h.is_first`
    /// dropped from `first_unfinished` -- `c`'s Turn on goes.
    #[test]
    fn an_unfinished_first_identity_is_offered_no_turn_on() {
        let back = |m: &mut Identities| {
            let page = page_of(m, "a");
            (
                page.overflow.iter().any(|i| i.item == PageItem::TurnOn),
                page.needs_on,
            )
        };
        let unfinished = [
            ReplaceStanding::Running,
            ReplaceStanding::Unknown { new: key("b") },
            ReplaceStanding::Unfinished {
                new: key("b"),
                trust: None,
            },
            ReplaceStanding::NewKeyMissing { new: key("b") },
        ];
        for standing in unfinished {
            let mut m = first_lost(KeyProblem::Missing, &["a"]);
            m.replace_told(&key("a"), standing.clone());
            assert!(!m.can_turn_on(&key("a")), "{standing:?}");
            assert_eq!(back(&mut m), (false, None), "{standing:?}");
        }
        for standing in [
            ReplaceStanding::Offered,
            ReplaceStanding::Failed,
            ReplaceStanding::ReplacedBy { new: key("b") },
            ReplaceStanding::ReplacedByUnknown { new: key("b") },
        ] {
            let mut m = first_lost(KeyProblem::Missing, &["a"]);
            m.replace_told(&key("a"), standing.clone());
            assert_eq!(
                back(&mut m),
                (true, Some(UiText::IdentityDefaultNeedsOn)),
                "{standing:?}"
            );
        }
        // An added identity's own standing withholds nothing of the kind.
        let tags = ["a", "b", "c"];
        let mut held = holding(&tags, &[("b", KeyProblem::Missing)]);
        held[0].is_default = false;
        held[2].is_default = true;
        let mut m = Identities::new();
        m.set_changes(true);
        m.set_replaces_first(true);
        m.held_changed(held).unwrap();
        m.profile_told(facts(&tags, &["b"], "c")).unwrap();
        m.replace_told(&key("b"), ReplaceStanding::Unknown { new: key("a") });
        assert!(m.can_turn_on(&key("b")), "an added identity: Turn on");
    }

    /// §5.3 and acceptance 46 (h), (i), (e): Turn off on an unfinished
    /// first identity that is on ends in `ConfirmIdentityOff` with no
    /// Undo, focus on the page's title, its overflow then empty, and
    /// still no Turn on; with the mark set, a Turn off offers its Undo
    /// again. Mutation: the `!unfinished` guard dropped from the Undo.
    #[test]
    fn a_turn_off_of_an_unfinished_first_identity_has_no_undo() {
        let tags = ["a", "b", "c"];
        let turn_off = |standing: ReplaceStanding| {
            let mut m = first_lost(KeyProblem::Missing, &[]);
            m.replace_told(&key("a"), standing);
            page_of(&mut m, "a");
            assert_eq!(
                act(&mut m, IdentityIntent::TurnOff(key("a"))),
                FrontOutcome::SettingEnabled {
                    key: key("a"),
                    on: false
                }
            );
            m.profile_told(facts(&tags, &["a"], "c")).unwrap();
            m.enabled_ended(
                &key("a"),
                false,
                crate::identity_default::DefaultEnding::Done,
            );
            m
        };
        for standing in [
            ReplaceStanding::Unfinished {
                new: key("b"),
                trust: None,
            },
            ReplaceStanding::Unknown { new: key("b") },
            ReplaceStanding::NewKeyMissing { new: key("b") },
        ] {
            let m = turn_off(standing.clone());
            assert_eq!(
                m.change_snackbar().map(|(_, s)| s.english()),
                Some(format!("The identity {} is now turned off", name("a"))),
                "{standing:?}"
            );
            assert_eq!(m.change_undo(), None, "{standing:?}: no Undo");
            assert_eq!(
                focus(&m),
                Some(IdentityFocus::ChangeEnded {
                    button_left: false,
                    undo: false
                })
            );
            assert!(m.overflow(&key("a")).is_empty(), "{standing:?}");
        }
        for standing in [
            ReplaceStanding::ReplacedBy { new: key("b") },
            ReplaceStanding::ReplacedByUnknown { new: key("b") },
        ] {
            let m = turn_off(standing.clone());
            assert!(
                m.change_undo().is_some(),
                "{standing:?}: the mark set, Undo is back"
            );
            assert!(m.can_turn_on(&key("a")), "{standing:?}");
        }
    }

    /// §5.3 (Q12) and acceptance 46 (j): a Turn off's Undo still up when
    /// Replace starts on that identity is withdrawn with its snackbar;
    /// the Turn off stands and the withdrawal asks no focus, which goes
    /// to the progress line as at any run's start. Mutation: the
    /// withdrawal dropped from `replace_told`.
    #[test]
    fn a_turn_offs_undo_is_withdrawn_when_the_replacement_starts() {
        let tags = ["a", "b", "c"];
        let mut m = first_lost(KeyProblem::Missing, &[]);
        page_of(&mut m, "a");
        act(&mut m, IdentityIntent::TurnOff(key("a")));
        m.profile_told(facts(&tags, &["a"], "c")).unwrap();
        m.enabled_ended(
            &key("a"),
            false,
            crate::identity_default::DefaultEnding::Done,
        );
        assert!(m.change_undo().is_some(), "control: Undo offered");
        m.replace_pressed_for_test(&key("a"));
        m.replace_told(&key("a"), ReplaceStanding::Running);
        assert_eq!(m.change_snackbar(), None, "the snackbar withdrawn");
        assert_eq!(m.change_undo(), None);
        // The withdrawal asks no focus of its own: focus goes where any
        // run's start puts it, the progress line (§8).
        assert_eq!(focus(&m), Some(IdentityFocus::ReplaceProgress));
        assert!(!m.can_turn_on(&key("a")), "no Turn on while it runs");
    }

    /// The first identity's overflow item by item: what it holds and
    /// whether each is disabled.
    fn items_of(m: &Identities, tag: &str) -> Vec<(PageItem, bool)> {
        m.overflow(&key(tag))
            .into_iter()
            .map(|i| (i.item, i.disabled))
            .collect()
    }

    /// §5.4 ("Turn on is disabled with the rest of the overflow while the
    /// settle runs"), §8's row for a settle starting at a list moment and
    /// acceptance 47 (d), (e): while a settle of a finished first
    /// identity's record runs, its block shows `KeyReplacing` and no
    /// action, and its overflow, off, still holds Turn on, disabled, so
    /// the button stays and so does the focus on it; the settle, started
    /// at a list moment, asks no focus as it starts or ends. A Turn off's
    /// Undo still up is withdrawn with its snackbar as the settle starts,
    /// asking no focus: it says the Undo went, which moves focus from the
    /// Undo alone, to the button (§5.4; cards §5.2, "When a snackbar goes
    /// while its Undo has focus"). Once it ends, Turn on is enabled again.
    /// Mutations: the settle counted unfinished (`first_unfinished`) --
    /// the overflow is empty; the standing left out of
    /// `replacement_runs` -- Turn on enabled while it runs; the
    /// withdrawal not extended to it -- the Undo stays.
    #[test]
    fn a_marked_settle_keeps_turn_on_disabled_and_withdraws_the_undo() {
        let settling = ReplaceStanding::ReplacedBySettling { new: key("b") };
        let mut m = first_lost(KeyProblem::Missing, &["a"]);
        m.replace_told(&key("a"), ReplaceStanding::ReplacedBy { new: key("b") });
        page_of(&mut m, "a");
        let asked = m.focus_request();
        m.replace_told(&key("a"), settling.clone());
        assert_eq!(items_of(&m, "a"), [(PageItem::TurnOn, true)]);
        let block = m.replace_block(&key("a")).unwrap();
        assert_eq!(
            block.progress.map(|s| s.text),
            Some(UiText::KeyReplacing),
            "as any settle"
        );
        assert_eq!((block.action, block.before.len()), (None, 0));
        assert_eq!(m.focus_request(), asked, "a list moment moves no focus");
        m.replace_told(&key("a"), ReplaceStanding::ReplacedBy { new: key("b") });
        assert_eq!(m.focus_request(), asked, "nor its end");
        assert_eq!(items_of(&m, "a"), [(PageItem::TurnOn, false)]);

        // On, a Turn off done with its Undo up, then a settle at a list
        // moment (a reconnection, 47 (e)).
        let tags = ["a", "b", "c"];
        let mut m = first_lost(KeyProblem::Missing, &[]);
        m.replace_told(&key("a"), ReplaceStanding::ReplacedBy { new: key("b") });
        page_of(&mut m, "a");
        act(&mut m, IdentityIntent::TurnOff(key("a")));
        m.profile_told(facts(&tags, &["a"], "c")).unwrap();
        m.enabled_ended(
            &key("a"),
            false,
            crate::identity_default::DefaultEnding::Done,
        );
        assert!(m.change_undo().is_some(), "control: Undo offered");
        let (asked, went) = (m.focus_request(), m.undo_went());
        m.replace_told(&key("a"), settling);
        assert_eq!(m.change_snackbar(), None, "the snackbar withdrawn");
        assert_eq!(m.change_undo(), None);
        assert_eq!(m.focus_request(), asked, "the withdrawal asks no focus");
        assert!(m.undo_went() > went, "but says the Undo went (cards §5.2)");
        assert_eq!(items_of(&m, "a"), [(PageItem::TurnOn, true)]);
        m.replace_told(&key("a"), ReplaceStanding::ReplacedBy { new: key("b") });
        assert_eq!(items_of(&m, "a"), [(PageItem::TurnOn, false)]);
        assert_eq!(m.change_undo(), None, "the Undo does not come back");
    }

    /// §5.4 ("Where the settle starts at the end of that Turn off itself
    /// ..., `ConfirmIdentityOff` shows without Undo") and acceptance 47
    /// (d): a Turn off of a finished first identity whose end is told
    /// while a settle of its record runs -- the root tells the settle
    /// that the end's list moment started before the end -- says
    /// `ConfirmIdentityOff` with no Undo, and no Undo comes when the
    /// settle ends; the overflow keeps Turn on, so focus is not asked
    /// for the title. Control: the same Turn off told with no settle
    /// running offers its Undo. Mutation: the settling standing dropped
    /// from `change_ended`'s guard -- the Undo is offered.
    #[test]
    fn a_turn_off_ending_under_its_own_settle_has_no_undo() {
        let tags = ["a", "b", "c"];
        for settles in [true, false] {
            let mut m = first_lost(KeyProblem::Missing, &[]);
            m.replace_told(&key("a"), ReplaceStanding::ReplacedBy { new: key("b") });
            page_of(&mut m, "a");
            act(&mut m, IdentityIntent::TurnOff(key("a")));
            let asked = m.focus_request();
            m.profile_told(facts(&tags, &["a"], "c")).unwrap();
            if settles {
                m.replace_told(
                    &key("a"),
                    ReplaceStanding::ReplacedBySettling { new: key("b") },
                );
            }
            m.enabled_ended(
                &key("a"),
                false,
                crate::identity_default::DefaultEnding::Done,
            );
            assert_eq!(
                m.change_snackbar().map(|(_, s)| s.english()),
                Some(format!("The identity {} is now turned off", name("a"))),
                "settles {settles}"
            );
            assert_eq!(m.change_undo().is_some(), !settles, "settles {settles}");
            assert_ne!(m.focus_request(), asked, "settles {settles}: asked");
            assert_eq!(
                focus(&m),
                Some(IdentityFocus::ChangeEnded {
                    button_left: true,
                    undo: !settles
                }),
                "settles {settles}"
            );
            if settles {
                m.replace_told(&key("a"), ReplaceStanding::ReplacedBy { new: key("b") });
                assert_eq!(m.change_undo(), None, "none after the settle");
                assert!(m.change_snackbar().is_some(), "the snackbar stays");
            }
        }
    }

    /// Acceptance 46 (j) on the first identity, on and not the default:
    /// while its Replace runs, and while a settle of its record runs
    /// (Replace pressed with the record kept: unmarked, `KeyReplaceUnknown`;
    /// marked, `KeyReplacedByUnknown`), its overflow shows Make default
    /// and Turn off disabled and no Remove; once the run ends, both are
    /// enabled again. Mutation: `replacing` dropped from `running` in
    /// `overflow` -- both enabled while it runs.
    #[test]
    fn the_first_identitys_overflow_is_disabled_while_its_replace_or_settle_runs() {
        let enabled = [(PageItem::MakeDefault, false), (PageItem::TurnOff, false)];
        let disabled = [(PageItem::MakeDefault, true), (PageItem::TurnOff, true)];
        let mut m = first_lost(KeyProblem::Missing, &[]);
        assert_eq!(items_of(&m, "a"), enabled, "control");
        m.replace_pressed_for_test(&key("a"));
        m.replace_told(&key("a"), ReplaceStanding::Running);
        assert_eq!(items_of(&m, "a"), disabled, "its Replace runs");
        m.replace_told(&key("a"), ReplaceStanding::Unknown { new: key("b") });
        assert_eq!(
            act(&mut m, IdentityIntent::ReplaceAction(key("a"))),
            FrontOutcome::Replacing {
                key: key("a"),
                told: 0
            }
        );
        m.replace_told(&key("a"), ReplaceStanding::Running);
        assert_eq!(items_of(&m, "a"), disabled, "an unmarked settle runs");
        m.replace_told(&key("a"), ReplaceStanding::Offered);
        assert_eq!(items_of(&m, "a"), enabled);

        let mut m = first_lost(KeyProblem::Missing, &[]);
        m.replace_told(
            &key("a"),
            ReplaceStanding::ReplacedByUnknown { new: key("b") },
        );
        assert_eq!(items_of(&m, "a"), enabled, "control, marked");
        assert_eq!(
            act(&mut m, IdentityIntent::ReplaceAction(key("a"))),
            FrontOutcome::Replacing {
                key: key("a"),
                told: 0
            }
        );
        m.replace_told(
            &key("a"),
            ReplaceStanding::ReplacedBySettling { new: key("b") },
        );
        assert_eq!(items_of(&m, "a"), disabled, "a marked settle runs");
        assert_eq!(
            focus(&m),
            Some(IdentityFocus::ReplaceProgress),
            "started by Replace"
        );
        m.replace_told(&key("a"), ReplaceStanding::ReplacedBy { new: key("b") });
        assert_eq!(items_of(&m, "a"), enabled);
        assert_eq!(focus(&m), Some(IdentityFocus::ReplaceBefore(0)));
    }

    /// §8's row "a list holds the new identity while that page is open
    /// with `KeyReplacedByUnknown`" and acceptance 47 (g): a first
    /// identity told `ReplacedBy` straight from `ReplacedByUnknown` -- a
    /// list held its new identity -- asks focus for `KeyReplacedBy` on
    /// that page only where focus was on Replace, `KeyReplacedByUnknown`
    /// or `KeyReplaceRefused` (the view resolves where it was); the
    /// same standing told again, or a marked record's own `ReplacedBy`
    /// at the first turn, asks nothing. Mutation: the request dropped
    /// from `replace_told` -- no focus asked.
    #[test]
    fn a_list_holding_the_new_identity_moves_focus_off_the_block_only_from_it() {
        let mut m = first_lost(KeyProblem::Missing, &["a"]);
        let asked = m.focus_request();
        m.replace_told(&key("a"), ReplaceStanding::ReplacedBy { new: key("b") });
        assert_eq!(m.focus_request(), asked, "the first turn's ReplacedBy");
        m.replace_told(
            &key("a"),
            ReplaceStanding::ReplacedByUnknown { new: key("b") },
        );
        let asked = m.focus_request();
        m.replace_told(&key("a"), ReplaceStanding::ReplacedBy { new: key("b") });
        assert_ne!(m.focus_request(), asked);
        assert_eq!(focus(&m), Some(IdentityFocus::ReplacedByIfOnBlock));
        assert_eq!(m.replace_focus_page(), Some(&key("a")));
        let block = m.replace_block(&key("a")).unwrap();
        assert_eq!(block.before[0].said.text, UiText::KeyReplacedBy);
        assert_eq!((block.action, block.after), (None, None));
        let asked = m.focus_request();
        m.replace_told(&key("a"), ReplaceStanding::ReplacedBy { new: key("b") });
        assert_eq!(m.focus_request(), asked, "told again, nothing");
    }

    /// §5.4's last paragraph and acceptance 47 (f): a finished replacement
    /// whose new identity is listed with its key file missing. The first
    /// identity's page shows `KeyReplacedBy` and no Replace; the new
    /// identity's shows §4.1's missing key -- `KeyNoNewKey`, never
    /// `KeyReplaceNewRemove` -- and Replace, which opens §5.2's dialog
    /// (STATE.md A 2026-12-04). Mutation: `new_identity` naming `new` for
    /// `ReplacedBy` -- `KeyReplaceNewRemove` and no Replace on `b`.
    #[test]
    fn a_finished_replacements_new_identity_with_its_key_missing_opens_the_dialog() {
        let tags = ["a", "b", "c"];
        let mut held = holding(
            &tags,
            &[("a", KeyProblem::Missing), ("b", KeyProblem::Missing)],
        );
        held[0].is_default = false;
        held[2].is_default = true;
        let mut m = Identities::new();
        m.set_changes(true);
        m.set_replaces_first(true);
        m.held_changed(held).unwrap();
        m.start(None);
        m.profile_told(facts(&tags, &["a"], "c")).unwrap();
        m.replace_told(&key("a"), ReplaceStanding::ReplacedBy { new: key("b") });
        let old = m.replace_block(&key("a")).unwrap();
        assert_eq!(old.before[0].said.text, UiText::KeyReplacedBy);
        assert_eq!(old.action, None, "no Replace on the first");

        page_of(&mut m, "b");
        let block = m.replace_block(&key("b")).unwrap();
        assert_eq!(block.no_new_key, Some(Said::of(UiText::KeyNoNewKey)));
        assert!(block.before.is_empty() && block.after.is_none());
        assert_eq!(block.action.unwrap().kind, ReplaceActionKind::Replace);
        assert_eq!(
            act(&mut m, IdentityIntent::ReplaceAction(key("b"))),
            FrontOutcome::ReplaceAsked(key("b"))
        );
        m.remove_count(&key("b"), 0);
        m.replace_count(&key("b"), Some(0), false);
        let dialog = m.replace_dialog().expect("§5.2's dialog");
        assert_eq!(dialog.kind, ReplaceDialogKind::Replace);
        assert_eq!(focus(&m), Some(IdentityFocus::ReplaceCancel));
    }

    /// §5.1 and acceptance 21: every kind that shows `KeyNoNewKey` offers
    /// Replace after it; "temporarily unusable" shows no `KeyNoNewKey`
    /// and Replace as a text button (after Try again, which the view
    /// draws); "key folder not safe" offers none. A usable key has no
    /// block. Mutation: Replace offered for "key folder not safe".
    #[test]
    fn each_kind_that_shows_no_new_key_offers_replace() {
        let kinds = [
            KeyProblem::LostOnDevice,
            KeyProblem::BelowDevice,
            KeyProblem::OtherDevice,
            KeyProblem::NewerVersion,
            KeyProblem::Damaged,
            KeyProblem::Exposed,
            KeyProblem::Missing,
        ];
        for kind in kinds {
            let block = model(&["a", "b"], &[("b", kind.clone())])
                .replace_block(&key("b"))
                .unwrap();
            assert_eq!(
                block.no_new_key,
                Some(Said::of(UiText::KeyNoNewKey)),
                "{kind:?}"
            );
            assert!(block.action.is_some_and(|a| !a.text_button), "{kind:?}");
        }
        let not_now = model(&["a", "b"], &[("b", KeyProblem::NotNow)])
            .replace_block(&key("b"))
            .unwrap();
        assert_eq!(not_now.no_new_key, None);
        assert!(not_now.action.unwrap().text_button, "a text button");
        let unsafe_dir = model(
            &["a", "b"],
            &[(
                "b",
                KeyProblem::DirUnsafe {
                    folder: "/x".to_owned(),
                },
            )],
        )
        .replace_block(&key("b"))
        .unwrap();
        assert_eq!(unsafe_dir, ReplaceBlockView::default(), "nothing of §5");
        assert_eq!(lost_b().replace_block(&key("a")), None, "a usable key");
    }

    /// §5.1: an identity with no card, or partly removed, is offered no
    /// Replace; a root that changes no identity offers none.
    #[test]
    fn no_card_partly_removed_or_no_changes_offers_no_replace() {
        let mut held = holding(&["a", "b"], &[("b", KeyProblem::Missing)]);
        held[1].card_saved = false;
        let mut m = Identities::new();
        m.set_changes(true);
        m.set_replaces_first(true);
        m.held_changed(held.clone()).unwrap();
        assert_eq!(m.replace_block(&key("b")).unwrap().action, None, "no card");
        held[1].card_saved = true;
        held[1].state = IdentityState::PartlyRemoved;
        m.held_changed(held.clone()).unwrap();
        assert_eq!(m.replace_block(&key("b")).unwrap().action, None, "partly");
        held[1].state = IdentityState::Ready;
        m.held_changed(held).unwrap();
        m.set_changes(false);
        assert_eq!(
            m.replace_block(&key("b")).unwrap().action,
            None,
            "no changes"
        );
    }

    /// The model `held` in, its first identity `a` replaced by this root
    /// where `replaces_first`.
    fn holding_model(held: Vec<HeldIdentity>, replaces_first: bool) -> Identities {
        let mut m = Identities::new();
        m.set_changes(true);
        m.set_replaces_first(replaces_first);
        m.held_changed(held).unwrap();
        m.start(None);
        m
    }

    /// The block's `KeyNoNewKey` line, `KeyReplaceNeedsName` line and
    /// action kind on `tag`'s page.
    fn needs_name_parts(
        m: &Identities,
        tag: &str,
    ) -> (Option<UiText>, Option<UiText>, Option<ReplaceActionKind>) {
        let b = m.replace_block(&key(tag)).unwrap();
        (
            b.no_new_key.map(|s| s.text),
            b.needs_name.map(|s| s.text),
            b.action.map(|a| a.kind),
        )
    }

    /// §5.1 and acceptance 21 (j258): a page whose card has no name, where
    /// Replace would otherwise be offered and Save is allowed, shows
    /// `KeyNoNewKey`, then `KeyReplaceNeedsName`, and no Replace -- on an
    /// added identity and on the first identity whose card was never
    /// saved, whatever name its card reads (a replacement's copy of a
    /// label never saved reads as a name) -- and once the card is saved,
    /// the route label kept as the name included (the held row told with
    /// its saved mark, as the page opened again reads it), Replace in the
    /// line's place and no line: the offer reads the mark, never the
    /// name. "temporarily unusable": no `KeyNoNewKey`, the line (after Try
    /// again, which the view draws). No line where Replace would not be
    /// offered with a name either: a root that does not replace the first
    /// identity (before and after a Save), a partly removed identity
    /// (whose page allows no Save), "key folder not safe", a root that
    /// changes no identity, or while another replacement holds Replace
    /// off. Mutations (as run): `Offer::NeedsName` answered `Offer::No` in
    /// `offers_replace` -- no line; the line set whatever the offer
    /// (`offers == Offer::NeedsName` dropped, the line set before the
    /// `Offer::No` return) -- a line on the root that does not replace
    /// the first; the mark check dropped from `offers_replace` (`Yes`
    /// for every replaceable identity) -- Replace with no name;
    /// `offers_replace` asking `card_name` (non-empty) again in place of
    /// the mark -- fails on "a name never saved is none".
    #[test]
    fn a_page_whose_card_has_no_name_says_a_saved_name_brings_replace() {
        assert_eq!(
            placeholder_en::text(UiText::KeyReplaceNeedsName),
            "To replace this identity with a new identity, first save a name for this card."
        );
        let no_new_key = Some(UiText::KeyNoNewKey);
        let line = Some(UiText::KeyReplaceNeedsName);
        let replace = Some(ReplaceActionKind::Replace);
        // The added identity `b`, then the first `a`, each with no card.
        for tag in ["b", "a"] {
            let i = usize::from(tag == "b");
            let mut held = holding(&["a", "b"], &[(tag, KeyProblem::Missing)]);
            held[i].card_saved = false;
            let mut m = holding_model(held.clone(), true);
            assert_eq!(needs_name_parts(&m, tag), (no_new_key, line, None), "{tag}");
            held[i].card_name = Some(format!("Name {tag}"));
            m.held_changed(held.clone()).unwrap();
            assert_eq!(
                needs_name_parts(&m, tag),
                (no_new_key, line, None),
                "{tag}: a name never saved is none"
            );
            held[i].card_name = None;
            held[i].card_saved = true;
            m.held_changed(held.clone()).unwrap();
            assert_eq!(
                needs_name_parts(&m, tag),
                (no_new_key, None, replace.clone()),
                "{tag}: the label saved as the name"
            );
            // "temporarily unusable": Try again, then the line.
            held[i].card_saved = false;
            held[i].key_problem = Some(KeyProblem::NotNow);
            m.held_changed(held).unwrap();
            assert_eq!(needs_name_parts(&m, tag), (None, line, None), "{tag}");
        }
        // The first identity held alone, its page the one Your card opens.
        let mut held = holding(&["a"], &[("a", KeyProblem::Missing)]);
        held[0].card_saved = false;
        let m = holding_model(held, true);
        assert_eq!(needs_name_parts(&m, "a"), (no_new_key, line, None));

        // A root that does not replace the first: neither, before and
        // after a Save of a name; an added identity on it still has the
        // line.
        let mut held = holding(
            &["a", "b"],
            &[("a", KeyProblem::Missing), ("b", KeyProblem::Missing)],
        );
        held[0].card_saved = false;
        held[1].card_saved = false;
        let mut m = holding_model(held.clone(), false);
        assert_eq!(needs_name_parts(&m, "a"), (no_new_key, None, None));
        assert_eq!(needs_name_parts(&m, "b"), (no_new_key, line, None));
        held[0].card_saved = true;
        m.held_changed(held.clone()).unwrap();
        assert_eq!(needs_name_parts(&m, "a"), (no_new_key, None, None), "saved");

        // Partly removed: no Save, no line.
        let mut partly = held.clone();
        partly[1].state = IdentityState::PartlyRemoved;
        let m = holding_model(partly, true);
        assert_eq!(needs_name_parts(&m, "b"), (no_new_key, None, None));
        // A root that changes no identity.
        let mut m = holding_model(held.clone(), true);
        m.set_changes(false);
        assert_eq!(needs_name_parts(&m, "b"), (no_new_key, None, None));
        // "key folder not safe": Try again alone.
        let mut unsafe_dir = held.clone();
        unsafe_dir[1].key_problem = Some(KeyProblem::DirUnsafe {
            folder: "/x/endpoint-keys".to_owned(),
        });
        let m = holding_model(unsafe_dir, true);
        assert_eq!(needs_name_parts(&m, "b"), (None, None, None));
        // Another replacement runs: Replace would be held off, so is the
        // line, and it comes back once that run ends.
        let mut m = holding_model(held, true);
        m.replace_told(&key("a"), ReplaceStanding::Running);
        assert_eq!(
            needs_name_parts(&m, "b"),
            (no_new_key, None, None),
            "held off"
        );
        m.replace_told(&key("a"), ReplaceStanding::Offered);
        assert_eq!(needs_name_parts(&m, "b"), (no_new_key, line, None));
    }

    /// §5.2 and acceptance 22: the lines in the design's order, the Remove
    /// list exactly as Remove's own dialog builds it for the same count,
    /// `KeyReplaceKeepsList` after it, Replace in `error`, focus on Cancel.
    /// Mutation: the list built apart, without `IdentityRemoveKey`.
    #[test]
    fn the_replace_dialogs_remove_list_is_removes_own() {
        let mut m = lost_b();
        assert_eq!(
            act(&mut m, IdentityIntent::ReplaceAction(key("b"))),
            FrontOutcome::ReplaceAsked(key("b"))
        );
        m.remove_count(&key("b"), 2);
        m.replace_count(&key("b"), Some(3), false);
        let d = m.replace_dialog().unwrap();
        assert_eq!(focus(&m), Some(IdentityFocus::ReplaceCancel));
        let b = name("b");
        assert_eq!(
            d.title.english(),
            format!("Replace {b} with a new identity?")
        );
        let mut want = vec![
            Said::of(UiText::KeyReplaceBody).with("identity", b.clone()),
            Said::of(UiText::KeyReplaceCarries).with("identity", b.clone()),
            Said::of(UiText::KeyReplaceRemoves).with("identity", b.clone()),
        ];
        // Remove's own dialog for the same identity and count.
        let mut r = lost_b();
        r.act(IdentityIntent::OpenIdentities, false);
        r.act(IdentityIntent::OpenRow(key("b")), false);
        r.act(IdentityIntent::Remove(key("b")), false);
        r.remove_count(&key("b"), 2);
        let remove = r.remove_dialog().unwrap();
        assert!(remove.may_have_reached.is_some());
        want.extend(remove.loses);
        want.extend(remove.may_have_reached);
        want.push(remove.others_keep);
        want.push(Said::of(UiText::KeyReplaceKeepsList).with("identity", b));
        assert_eq!(d.lines, want);
        assert_eq!(d.cancel, UiText::Cancel);
        assert_eq!(d.confirm, UiText::KeyReplaceConfirm);
        assert!(d.danger, "Replace in error for an added identity");
        assert_eq!(d.kind, ReplaceDialogKind::Replace);
    }

    /// §5.2's lines that show only in their case: `KeyReplaceListOver`
    /// past 4,096 alone, with `{limit}` and `{left}` formatted and `{left}`
    /// in its form; `KeyReplaceOldNewer` for "possibly a newer version's";
    /// `KeyReplacePending` with own card rows pending. Acceptance 35 (a)
    /// to (c), 22. Mutations: the line at 4,096; `{left}` unformatted.
    #[test]
    fn the_dialogs_lines_of_their_own_cases() {
        let over = |n| {
            let mut m = lost_b();
            let d = opened(&mut m, Some(n), false);
            d.lines.last().map(Said::english)
        };
        let keeps = |n: u64| {
            let mut m = lost_b();
            opened(&mut m, Some(n), false).lines.last().cloned()
        };
        assert_eq!(
            keeps(4_096),
            Some(Said::of(UiText::KeyReplaceKeepsList).with("identity", name("b"))),
            "at the bound: no line"
        );
        let b = name("b");
        assert_eq!(
            over(4_100),
            Some(format!(
                "InterWeave then shows a list of the conversations in which to share the new card. The list can show at most 4,096 conversations. It shows the 4,096 conversations where you most recently shared or tried to share the card of {b}, and not the other 4 conversations."
            ))
        );
        assert!(
            over(4_097)
                .unwrap()
                .ends_with("and not the other 1 conversation.")
        );
        assert!(
            over(10_000)
                .unwrap()
                .ends_with("and not the other 5,904 conversations.")
        );

        let mut m = model(&["a", "b"], &[("b", KeyProblem::NewerVersion)]);
        let d = opened(&mut m, Some(1), true);
        let n = d.lines.len();
        assert_eq!(
            d.lines[n - 2..],
            [
                Said::of(UiText::KeyReplaceOldNewer),
                Said::of(UiText::KeyReplacePending)
            ]
        );
        let d = opened(&mut lost_b(), Some(1), false);
        assert!(!d.lines.contains(&Said::of(UiText::KeyReplaceOldNewer)));
        assert!(!d.lines.contains(&Said::of(UiText::KeyReplacePending)));
    }

    /// The design owner's ruling of 2026-12-02 (§5.2, acceptance 35 (i)):
    /// a count that could not be read opens the dialog as at or under the
    /// bound -- no `KeyReplaceListOver` -- and the confirm tells 0. Until
    /// an answer comes, no dialog is drawn and a second press asks
    /// nothing. Mutation: an unread count drawn as 0 past nothing but told
    /// as `u64::MAX`.
    #[test]
    fn an_unread_count_opens_the_dialog_with_no_line_and_tells_zero() {
        let mut m = lost_b();
        act(&mut m, IdentityIntent::ReplaceAction(key("b")));
        assert_eq!(m.replace_dialog(), None);
        assert_eq!(
            act(&mut m, IdentityIntent::ReplaceAction(key("b"))),
            FrontOutcome::Unchanged,
            "waiting: a second press asks nothing"
        );
        assert_eq!(
            act(&mut m, IdentityIntent::ReplaceCancel),
            FrontOutcome::Unchanged
        );
        m.replace_count(&key("b"), None, false);
        let d = m.replace_dialog().unwrap();
        assert_eq!(
            d.lines.last(),
            Some(&Said::of(UiText::KeyReplaceKeepsList).with("identity", name("b")))
        );
        assert_eq!(
            act(&mut m, IdentityIntent::ReplaceConfirm),
            FrontOutcome::Replacing {
                key: key("b"),
                told: 0
            }
        );
        assert_eq!(m.replace_dialog(), None, "closed");
        // The same choice for a count told: the count itself.
        let mut m = lost_b();
        opened(&mut m, Some(4_100), false);
        assert_eq!(
            act(&mut m, IdentityIntent::ReplaceConfirm),
            FrontOutcome::Replacing {
                key: key("b"),
                told: 4_100
            }
        );
        // A refusal drops a dialog still waiting.
        let mut m = lost_b();
        act(&mut m, IdentityIntent::ReplaceAction(key("b")));
        m.replace_refused(&key("b"), false);
        m.replace_count(&key("b"), Some(1), false);
        assert_eq!(m.replace_dialog(), None);
    }

    /// §8: Cancel -- and Enter on it, Escape, Back, the scrim, all one act
    /// -- closes the dialog with nothing asked, focus on the block's
    /// action.
    #[test]
    fn cancel_closes_onto_the_action() {
        let mut m = lost_b();
        opened(&mut m, Some(1), false);
        assert_eq!(
            act(&mut m, IdentityIntent::ReplaceCancel),
            FrontOutcome::Unchanged
        );
        assert_eq!(m.replace_dialog(), None);
        assert_eq!(focus(&m), Some(IdentityFocus::ReplaceAction));
        assert_eq!(m.replace_focus_page(), Some(&key("b")));
    }

    /// §5.3, §5.4, §8: each standing's lines, action and focus. Mutations:
    /// `KeyReplaceFailed` drawn not in `error`; Replace offered while it
    /// runs; the progress line not focused.
    #[test]
    fn each_standing_draws_its_lines_action_and_focus() {
        let mut m = lost_b();
        let b = name("b");
        m.replace_pressed_for_test(&key("b"));
        m.replace_told(&key("b"), ReplaceStanding::Running);
        let block = m.replace_block(&key("b")).unwrap();
        assert_eq!(
            english(block.progress.as_ref()),
            Some(format!("Replacing {b}…"))
        );
        assert_eq!(block.action, None, "not cancellable");
        assert_eq!(focus(&m), Some(IdentityFocus::ReplaceProgress));
        assert_eq!(
            act(&mut m, IdentityIntent::ReplaceAction(key("b"))),
            FrontOutcome::Unchanged
        );

        m.replace_told(&key("b"), ReplaceStanding::Failed);
        let block = m.replace_block(&key("b")).unwrap();
        let after = block.after.unwrap();
        assert!(after.error);
        assert_eq!(after.said.text, UiText::KeyReplaceFailed);
        assert_eq!(block.action.unwrap().kind, ReplaceActionKind::Replace);
        assert_eq!(focus(&m), Some(IdentityFocus::ReplaceAfter));

        m.replace_pressed_for_test(&key("b"));

        m.replace_told(&key("b"), ReplaceStanding::Running);
        m.replace_told(&key("b"), ReplaceStanding::Unknown { new: key("n") });
        let after = m.replace_block(&key("b")).unwrap().after.unwrap();
        assert!(!after.error, "nothing is known to have failed");
        assert_eq!(after.said.text, UiText::KeyReplaceUnknown);
        assert_eq!(focus(&m), Some(IdentityFocus::ReplaceAfter));
        assert_eq!(
            act(&mut m, IdentityIntent::ReplaceAction(key("b"))),
            FrontOutcome::Replacing {
                key: key("b"),
                told: 0
            },
            "a settle: no dialog"
        );
        assert_eq!(m.replace_dialog(), None);

        // Offered again after a run: no line, focus on Replace, drawn
        // again (the progress line that held it is gone).
        m.replace_pressed_for_test(&key("b"));
        m.replace_told(&key("b"), ReplaceStanding::Running);
        m.replace_told(&key("b"), ReplaceStanding::Offered);
        assert_eq!(focus(&m), Some(IdentityFocus::ReplaceAction));
        let block = m.replace_block(&key("b")).unwrap();
        assert_eq!((block.before.len(), block.after), (0, None));
    }

    /// §5.3, "Which line shows", and §8: `KeyReplaceUnfinished` and the
    /// trust line its stop names, then Finish replacing; focus on the
    /// trust line where one shows, else on `KeyReplaceUnfinished`.
    /// Mutation: `KeyReplaceTrustFullRemove` shown with Outside.
    #[test]
    fn unfinished_reads_its_trust_line_then_finish() {
        let lines = |trust| {
            let mut m = model(&["a", "b", "c"], &[("b", KeyProblem::Missing)]);
            m.replace_pressed_for_test(&key("b"));
            m.replace_told(&key("b"), ReplaceStanding::Running);
            m.replace_told(
                &key("b"),
                ReplaceStanding::Unfinished {
                    new: key("c"),
                    trust,
                },
            );
            let block = m.replace_block(&key("b")).unwrap();
            let action = block.action.unwrap();
            assert_eq!(action.kind, ReplaceActionKind::Finish);
            assert_eq!(action.said, Said::of(UiText::KeyReplaceFinish));
            let texts: Vec<UiText> = block.before.iter().map(|l| l.said.text).collect();
            (texts, focus(&m))
        };
        assert_eq!(
            lines(None),
            (
                vec![UiText::KeyReplaceUnfinished],
                Some(IdentityFocus::ReplaceBefore(0))
            )
        );
        assert_eq!(
            lines(Some(TrustLineKind::Full { remove_line: true })),
            (
                vec![
                    UiText::KeyReplaceUnfinished,
                    UiText::KeyReplaceTrustFull,
                    UiText::KeyReplaceTrustFullRemove
                ],
                Some(IdentityFocus::ReplaceBefore(1))
            )
        );
        assert_eq!(
            lines(Some(TrustLineKind::Full { remove_line: false })).0,
            vec![UiText::KeyReplaceUnfinished, UiText::KeyReplaceTrustFull]
        );
        assert_eq!(
            lines(Some(TrustLineKind::Outside)).0,
            vec![
                UiText::KeyReplaceUnfinished,
                UiText::KeyReplaceTrustFullOutside
            ]
        );
        assert_eq!(
            lines(Some(TrustLineKind::Inherited)).0,
            vec![
                UiText::KeyReplaceUnfinished,
                UiText::KeyReplaceTrustFullInherited
            ]
        );
        let mut m = model(&["a", "b", "c"], &[("b", KeyProblem::Missing)]);
        m.replace_told(
            &key("b"),
            ReplaceStanding::Unfinished {
                new: key("c"),
                trust: None,
            },
        );
        let line = &m.replace_block(&key("b")).unwrap().before[0];
        assert_eq!(
            line.said.english(),
            format!(
                "{} was made to replace this identity, but the replacement did not finish.",
                name("c")
            )
        );
    }

    /// §5.3, "Finish replacing over the list's bound", acceptance 35 (e):
    /// Finish asks with no count; the count the root finds opens its
    /// dialog -- its title, `KeyReplaceListOver` with that count, Cancel
    /// focused, Finish replacing not in `error` -- whose confirm tells it,
    /// and whose Cancel returns focus to Finish replacing.
    #[test]
    fn finish_over_the_bound_asks_with_the_new_count() {
        let mut m = model(&["a", "b", "c"], &[("b", KeyProblem::Missing)]);
        m.replace_told(
            &key("b"),
            ReplaceStanding::Unfinished {
                new: key("c"),
                trust: None,
            },
        );
        assert_eq!(
            act(&mut m, IdentityIntent::ReplaceAction(key("b"))),
            FrontOutcome::Finishing {
                key: key("b"),
                told: None
            }
        );
        m.finish_count(&key("b"), 4_097);
        let d = m.replace_dialog().unwrap();
        assert_eq!(focus(&m), Some(IdentityFocus::ReplaceCancel));
        assert_eq!(d.kind, ReplaceDialogKind::Finish);
        assert_eq!(
            d.title.english(),
            format!("Finish replacing {}?", name("b"))
        );
        assert_eq!(d.lines.len(), 1);
        assert!(
            d.lines[0]
                .english()
                .ends_with("not the other 1 conversation.")
        );
        assert_eq!((d.confirm, d.danger), (UiText::KeyReplaceFinish, false));
        act(&mut m, IdentityIntent::ReplaceCancel);
        assert_eq!(focus(&m), Some(IdentityFocus::ReplaceAction));
        m.finish_count(&key("b"), 4_100);
        assert_eq!(
            act(&mut m, IdentityIntent::ReplaceConfirm),
            FrontOutcome::Finishing {
                key: key("b"),
                told: Some(4_100)
            }
        );
    }

    /// §5.3, "The new identity's key is missing", and §8: the old page
    /// shows `KeyReplaceNewKeyMissing` and Open {new}, a text button,
    /// which opens the new identity's page; that page shows
    /// `KeyReplaceNewRemove` in `KeyNoNewKey`'s place and no Replace; Back
    /// returns to the old page, focus on Open {new}. Mutation: Replace
    /// offered on the new identity's page.
    #[test]
    fn the_new_key_missing_opens_the_new_page_and_back_returns() {
        let mut m = model(
            &["a", "b", "c"],
            &[("b", KeyProblem::Missing), ("c", KeyProblem::Missing)],
        );
        m.act(IdentityIntent::OpenIdentities, false);
        m.act(IdentityIntent::OpenRow(key("b")), false);
        m.replace_pressed_for_test(&key("b"));
        m.replace_told(&key("b"), ReplaceStanding::Running);
        m.replace_told(&key("b"), ReplaceStanding::NewKeyMissing { new: key("c") });
        assert_eq!(focus(&m), Some(IdentityFocus::ReplaceBefore(0)));
        let block = m.replace_block(&key("b")).unwrap();
        assert_eq!(block.before[0].said.text, UiText::KeyReplaceNewKeyMissing);
        let open = block.action.unwrap();
        assert!(open.text_button);
        assert_eq!(open.said.english(), format!("Open {}", name("c")));
        assert_eq!(
            act(&mut m, IdentityIntent::ReplaceAction(key("b"))),
            FrontOutcome::OpenPage(key("c"))
        );
        assert_eq!(m.identity_page().unwrap().key, key("c"));
        let new_page = m.replace_block(&key("c")).unwrap();
        assert_eq!(
            english(new_page.no_new_key.as_ref()),
            Some(format!(
                "This identity was made to replace {b}, but the key of this identity is missing, so the replacement cannot finish. Remove this identity, then replace {b} again.",
                b = name("b")
            ))
        );
        assert_eq!(new_page.action, None, "no Replace on the new identity");
        assert_eq!(
            act(&mut m, IdentityIntent::ClosePage),
            FrontOutcome::OpenPage(key("b"))
        );
        assert_eq!(m.identity_page().unwrap().key, key("b"));
        assert_eq!(focus(&m), Some(IdentityFocus::ReplaceAction));
    }

    /// §5.3, "The new identity's page while the record is kept this way",
    /// acceptance 45: while a record naming `c` is kept with its add not
    /// known, `c`'s page -- its card name saved, so nothing else withholds
    /// Replace -- shows `KeyReplaceNewUnknown` naming the old identity in
    /// `KeyNoNewKey`'s place, for "temporarily unusable" in the same
    /// place, and no Replace, for every kind of key problem; "key folder
    /// not safe" keeps §4.1's block. The line follows the record:
    /// discarded, the plain block and Replace; registered, the unfinished
    /// replacement's new identity's line. Mutations: `new_identity` None
    /// for `Unknown` -- `KeyNoNewKey` and Replace; `new_page_line` giving
    /// `KeyReplaceNewRemove` for `Unknown`; giving `KeyReplaceNewUnknown`
    /// for every standing -- the registered case.
    #[test]
    fn the_new_identity_of_a_not_known_record_says_so_and_offers_no_replace() {
        let not_known = |kind: KeyProblem| {
            let mut m = model(&["a", "b", "c"], &[("b", KeyProblem::Missing), ("c", kind)]);
            m.replace_pressed_for_test(&key("b"));
            m.replace_told(&key("b"), ReplaceStanding::Running);
            m.replace_told(&key("b"), ReplaceStanding::Unknown { new: key("c") });
            m
        };
        let unknown_line = Said::of(UiText::KeyReplaceNewUnknown).with("old", name("b"));
        let kinds = [
            KeyProblem::LostOnDevice,
            KeyProblem::BelowDevice,
            KeyProblem::OtherDevice,
            KeyProblem::NewerVersion,
            KeyProblem::Damaged,
            KeyProblem::Exposed,
            KeyProblem::Missing,
            KeyProblem::NotNow,
        ];
        for kind in kinds {
            let block = not_known(kind.clone()).replace_block(&key("c")).unwrap();
            assert_eq!(block.no_new_key.as_ref(), Some(&unknown_line), "{kind:?}");
            assert_eq!(block.action, None, "{kind:?}: no Replace");
            assert_eq!(
                (block.before.len(), block.after, block.progress),
                (0, None, None)
            );
        }
        assert_eq!(
            unknown_line.english(),
            format!(
                "This identity is meant to replace {b}, but InterWeave could not check whether this identity was made. To check again, open {b} and choose Replace with a new identity. This identity cannot be replaced.",
                b = name("b")
            )
        );
        let unsafe_dir = not_known(KeyProblem::DirUnsafe {
            folder: "/x".to_owned(),
        })
        .replace_block(&key("c"))
        .unwrap();
        assert_eq!(unsafe_dir, ReplaceBlockView::default(), "§4.1's block");
        // The old identity's own block is unchanged by it: Replace, which
        // settles, and `KeyReplaceUnknown`.
        let m = not_known(KeyProblem::Missing);
        let old = m.replace_block(&key("b")).unwrap();
        assert_eq!(old.action.unwrap().kind, ReplaceActionKind::Replace);
        assert_eq!(old.after.unwrap().said.text, UiText::KeyReplaceUnknown);

        // Discarded: the record goes, and with it the line.
        let mut m = not_known(KeyProblem::Missing);
        m.replace_pressed_for_test(&key("b"));
        m.replace_told(&key("b"), ReplaceStanding::Running);
        m.replace_told(&key("b"), ReplaceStanding::Failed);
        let block = m.replace_block(&key("c")).unwrap();
        assert_eq!(block.no_new_key, Some(Said::of(UiText::KeyNoNewKey)));
        assert_eq!(block.action.unwrap().kind, ReplaceActionKind::Replace);
        // Registered: the unfinished replacement's new identity's line.
        let mut m = not_known(KeyProblem::Missing);
        m.replace_pressed_for_test(&key("b"));
        m.replace_told(&key("b"), ReplaceStanding::Running);
        m.replace_told(
            &key("b"),
            ReplaceStanding::Unfinished {
                new: key("c"),
                trust: None,
            },
        );
        let block = m.replace_block(&key("c")).unwrap();
        assert_eq!(
            block.no_new_key,
            Some(Said::of(UiText::KeyReplaceNewRemove).with("old", name("b")))
        );
        assert_eq!(block.action, None);
    }

    /// §5.3 and acceptance 46 (j): Remove is not offered on the identity
    /// being replaced while the step or a settle of its record runs, and
    /// Make default is disabled while any runs. Mutations: `replaced_now`
    /// false -- Remove offered while it runs; `replacing` dropped from
    /// `running` -- Make default enabled.
    #[test]
    fn while_a_replacement_runs_remove_is_not_offered() {
        let mut m = model(&["a", "b", "c"], &[("b", KeyProblem::Missing)]);
        let items = |m: &Identities, t| -> Vec<(PageItem, bool)> {
            m.overflow(&key(t))
                .into_iter()
                .map(|i| (i.item, i.disabled))
                .collect()
        };
        assert_eq!(
            items(&m, "b"),
            [(PageItem::MakeDefault, false), (PageItem::Remove, false)]
        );
        m.replace_pressed_for_test(&key("b"));
        m.replace_told(&key("b"), ReplaceStanding::Running);
        assert_eq!(items(&m, "b"), [(PageItem::MakeDefault, true)]);
        assert_eq!(
            items(&m, "c"),
            [(PageItem::MakeDefault, true), (PageItem::Remove, true)]
        );
        m.replace_told(&key("b"), ReplaceStanding::Failed);
        assert_eq!(
            items(&m, "b"),
            [(PageItem::MakeDefault, false), (PageItem::Remove, false)]
        );

        // Acceptance 46 (j), an added identity: the same while a settle
        // of its record runs, Replace pressed with the record kept. Turn
        // off is the first identity's alone (cards §5.2), so `b` has none
        // to disable.
        m.replace_told(&key("b"), ReplaceStanding::Unknown { new: key("n") });
        assert_eq!(
            items(&m, "b"),
            [(PageItem::MakeDefault, false), (PageItem::Remove, false)]
        );
        assert_eq!(
            act(&mut m, IdentityIntent::ReplaceAction(key("b"))),
            FrontOutcome::Replacing {
                key: key("b"),
                told: 0
            }
        );
        m.replace_pressed_for_test(&key("b"));
        m.replace_told(&key("b"), ReplaceStanding::Running);
        assert_eq!(items(&m, "b"), [(PageItem::MakeDefault, true)], "settling");
    }

    /// §5.4 and §8, "replaced": the new identity in front with no switch's
    /// snackbar, its page open with `KeyReplaced` naming both, focused,
    /// until the page is left; a stop after the rows' delete adds Remove's
    /// unfinished snackbar naming the old identity, focus left on
    /// `KeyReplaced`. Mutation: `KeyReplaced` kept after the page is left.
    #[test]
    fn replaced_brings_the_new_identity_in_front_with_its_line() {
        let mut m = model(&["a", "b", "c"], &[("b", KeyProblem::Missing)]);
        let old = m.shown_name(&key("b")).unwrap();
        m.held_changed(holding(&["a", "c"], &[])).unwrap();
        assert_eq!(m.shown_name(&key("b")), Some(old.clone()), "as it left");
        m.replaced(&key("c"), &key("b"), old.clone());
        assert_eq!(m.front(), Some(&key("c")));
        assert_eq!(m.switch_snackbar(), None);
        assert_eq!(m.identity_page().unwrap().key, key("c"));
        assert_eq!(focus(&m), Some(IdentityFocus::KeyReplaced));
        assert_eq!(
            english(m.replaced_line(&key("c")).as_ref()),
            Some(format!(
                "{} has replaced {}. Your contacts get the new card only when you share it with them.",
                name("c"),
                name("b")
            ))
        );
        m.replace_remove_unfinished(&key("b"), &old);
        assert_eq!(
            m.change_snackbar().map(|(_, s)| s.english()),
            Some(format!(
                "Could not finish removing {}. Its key, conversations, contacts and card were removed. If this identity is still listed, choose Remove again.",
                name("b")
            ))
        );
        assert_eq!(focus(&m), Some(IdentityFocus::KeyReplaced), "focus stays");
        act(&mut m, IdentityIntent::ClosePage);
        assert_eq!(
            m.replaced_line(&key("c")),
            None,
            "the session's, until left"
        );
    }

    /// §5.4: the list as told, bounded, its rows titled by the contact or
    /// the route as the client shows one; Done asks its clear, and an
    /// empty list shows nothing.
    #[test]
    fn the_share_again_list_is_drawn_as_told() {
        let mut m = model(&["a", "b"], &[]);
        let peer = interweave_profile_identity::ProfileIdentity::generate()
            .transport_identity()
            .unwrap();
        let route = endpoint_id("route");
        let rows = vec![
            ShareAgainEntry {
                peer: peer.clone(),
                endpoint: route.clone(),
                title: Some("Bea".to_owned()),
            },
            ShareAgainEntry {
                peer: peer.clone(),
                endpoint: route.clone(),
                title: None,
            },
        ];
        assert_eq!(
            act(&mut m, IdentityIntent::ShareAgainDone(key("b"))),
            FrontOutcome::Unchanged,
            "no list"
        );
        m.share_again_told(&key("b"), rows);
        let list = m.share_again(&key("b")).unwrap();
        assert_eq!(list.title, UiText::KeyShareAgainTitle);
        assert_eq!(list.rows[0].text(), isolated("Bea"));
        assert_eq!(
            list.rows[1].text(),
            format!("{} / {}", short_peer(peer.as_str()), route.as_str())
        );
        assert_eq!(m.share_again(&key("a")), None);
        assert_eq!(
            act(&mut m, IdentityIntent::ShareAgainAsk(key("b"))),
            FrontOutcome::ShareAgainAsked(key("b"))
        );
        assert_eq!(
            act(&mut m, IdentityIntent::ShareAgainDone(key("b"))),
            FrontOutcome::ShareAgainDone(key("b"))
        );
        m.share_again_told(&key("b"), Vec::new());
        assert_eq!(m.share_again(&key("b")), None);
        let many: Vec<ShareAgainEntry> = (0..=SHARE_AGAIN_LIMIT)
            .map(|_| ShareAgainEntry {
                peer: peer.clone(),
                endpoint: route.clone(),
                title: None,
            })
            .collect();
        m.share_again_told(&key("b"), many);
        assert_eq!(
            m.share_again(&key("b")).unwrap().rows.len() as u64,
            SHARE_AGAIN_LIMIT
        );
    }

    /// §5.3, step 5 stopped after the rows' delete: the old identity stays
    /// held, partly removed, and no replace state is told for it (ruling
    /// Q1). Once the replacement is told done, it holds no standing: Make
    /// default and Remove are enabled again on every overflow, Remove
    /// offered on the old identity itself, and focus does not move.
    /// Mutation: `replace_done` keeping the standing -- `b` stays running
    /// and Remove is not offered on it.
    #[test]
    fn a_replacement_done_with_its_old_identity_held_lets_go_of_it() {
        let mut m = model(&["a", "b", "c"], &[("b", KeyProblem::Missing)]);
        let items = |m: &Identities, t| -> Vec<(PageItem, bool)> {
            m.overflow(&key(t))
                .into_iter()
                .map(|i| (i.item, i.disabled))
                .collect()
        };
        m.replace_pressed_for_test(&key("b"));
        m.replace_told(&key("b"), ReplaceStanding::Running);
        let mut held = holding(&["a", "b", "c"], &[("b", KeyProblem::Missing)]);
        held[1].state = IdentityState::PartlyRemoved;
        m.held_changed(held).unwrap();
        assert_eq!(
            items(&m, "c"),
            [(PageItem::MakeDefault, true), (PageItem::Remove, true)],
            "held off while it runs"
        );
        let before = m.focus_request();
        m.replace_done(&key("b"));
        assert_eq!(m.replace_block(&key("b")).and_then(|b| b.progress), None);
        assert_eq!(items(&m, "b"), [(PageItem::Remove, false)]);
        assert_eq!(
            items(&m, "c"),
            [(PageItem::MakeDefault, false), (PageItem::Remove, false)]
        );
        assert_eq!(m.focus_request(), before, "focus does not move");
    }

    /// What a replacement shows of an identity goes with it once the held
    /// list drops it: the store's bound is the identities held.
    #[test]
    fn a_replacement_standing_goes_with_its_identity() {
        let mut m = model(&["a", "b"], &[("b", KeyProblem::Missing)]);
        m.replace_told(&key("b"), ReplaceStanding::Failed);
        m.held_changed(holding(&["a"], &[])).unwrap();
        m.held_changed(holding(&["a", "b"], &[("b", KeyProblem::Missing)]))
            .unwrap();
        assert_eq!(m.replace_block(&key("b")).unwrap().after, None);
        m.replace_told(&key("z"), ReplaceStanding::Failed);
        assert_eq!(m.replace_block(&key("z")), None, "not held: not kept");
    }

    /// The root refuses a Replace and a Finish replacing while a
    /// replacement or a settle of any identity, or a Remove, runs (§5.3,
    /// one act at a time): the block of every other identity then offers
    /// neither, its lines left as they are, and a press asks nothing; Open
    /// {new}, which starts nothing, stays. Once the run ends, each is
    /// offered again. Mutation: `held_off` ignored by the block -- `c`
    /// offers Replace while `b` runs.
    #[test]
    fn while_another_replacement_or_a_remove_runs_no_replace_is_offered() {
        let lost = [("b", KeyProblem::Missing), ("c", KeyProblem::Missing)];
        let mut m = model(&["a", "b", "c"], &lost);
        let kind = |m: &Identities, t| m.replace_block(&key(t)).unwrap().action.map(|a| a.kind);
        assert_eq!(kind(&m, "c"), Some(ReplaceActionKind::Replace));
        m.replace_pressed_for_test(&key("b"));
        m.replace_told(&key("b"), ReplaceStanding::Running);
        assert_eq!(kind(&m, "c"), None, "Replace: not while b runs");
        assert_eq!(
            act(&mut m, IdentityIntent::ReplaceAction(key("c"))),
            FrontOutcome::Unchanged
        );
        assert!(m.replace_block(&key("b")).unwrap().progress.is_some());
        let unfinished = ReplaceStanding::Unfinished {
            new: key("a"),
            trust: None,
        };
        m.replace_told(&key("c"), unfinished.clone());
        let block = m.replace_block(&key("c")).unwrap();
        assert_eq!(block.action, None, "Finish replacing: not while b runs");
        assert_eq!(block.before[0].said.text, UiText::KeyReplaceUnfinished);
        m.replace_told(&key("c"), ReplaceStanding::Failed);
        let block = m.replace_block(&key("c")).unwrap();
        assert_eq!(block.action, None);
        assert_eq!(block.after.unwrap().said.text, UiText::KeyReplaceFailed);
        m.replace_told(&key("c"), ReplaceStanding::NewKeyMissing { new: key("a") });
        assert!(
            matches!(kind(&m, "c"), Some(ReplaceActionKind::OpenNew(_))),
            "Open {{new}} starts nothing"
        );
        m.replace_told(&key("c"), unfinished);
        m.replace_told(&key("b"), ReplaceStanding::Failed);
        assert_eq!(kind(&m, "c"), Some(ReplaceActionKind::Finish));
        assert_eq!(kind(&m, "b"), Some(ReplaceActionKind::Replace));

        // A Remove running holds both off the same way.
        let mut m = model(&["a", "b", "c"], &lost);
        act(&mut m, IdentityIntent::OpenIdentities);
        act(&mut m, IdentityIntent::OpenRow(key("c")));
        act(&mut m, IdentityIntent::Remove(key("c")));
        m.remove_count(&key("c"), 0);
        assert_eq!(kind(&m, "b"), Some(ReplaceActionKind::Replace), "asked");
        assert_eq!(
            act(&mut m, IdentityIntent::RemoveConfirm),
            FrontOutcome::Removing(key("c"))
        );
        assert_eq!(kind(&m, "b"), None, "not while the Remove runs");
    }

    /// `KeyReplaceRefused` as `b`'s block holds it: its text and whether
    /// it is drawn in `error`.
    fn refused_line(m: &Identities, tag: &str) -> Option<(UiText, bool)> {
        m.replace_block(&key(tag))
            .unwrap()
            .refused
            .map(|l| (l.said.text, l.error))
    }

    /// §5.4, "Refused before step 1", and §8: a Replace refused after its
    /// confirm shows `KeyReplaceRefused`'s Replace form, in `error`, the
    /// dialog gone, Replace still offered, no `KeyReplacing`, and focus on
    /// the line; refused again, focus moves to it again. Finish
    /// replacing refused shows the Finish replacing form, with
    /// `KeyReplaceUnfinished` and the trust lines still read and Finish
    /// replacing still offered. The line takes `KeyReplaceFailed`'s place
    /// alone: `KeyReplaceUnknown` and `KeyReplacedByUnknown` stay, under
    /// it. Where the block draws no action -- another replacement runs, or
    /// on a record's new identity -- it is the block's last line. A
    /// refusal the model did not ask is answered the same way. Mutations:
    /// the focus request dropped; the form ignoring `finishing`;
    /// `KeyReplaceFailed` kept beside the line; `KeyReplaceUnknown` taken
    /// with it.
    #[test]
    fn a_refusal_shows_its_line_and_focuses_it() {
        let lost = [("b", KeyProblem::Missing), ("c", KeyProblem::Missing)];
        let replace_form = Some((UiText::KeyReplaceRefused, true));
        let finish_form = Some((UiText::KeyReplaceRefusedFinish, true));

        // Confirmed, then refused: the Replace form, naming `b`.
        let mut m = model(&["a", "b", "c"], &lost);
        page_of(&mut m, "b");
        opened(&mut m, Some(1), false);
        act(&mut m, IdentityIntent::ReplaceConfirm);
        m.replace_refused(&key("b"), false);
        assert_eq!(m.replace_dialog(), None);
        let block = m.replace_block(&key("b")).unwrap();
        let line = block.refused.clone().expect("the line");
        assert_eq!(
            line.said.english(),
            format!("Could not replace {}. Nothing was changed.", name("b"))
        );
        assert!(line.error, "in error");
        assert_eq!(
            block.action.map(|a| a.kind),
            Some(ReplaceActionKind::Replace)
        );
        assert_eq!(block.progress, None, "no KeyReplacing");
        assert_eq!(block.after, None);
        assert_eq!(focus(&m), Some(IdentityFocus::ReplaceRefused));
        assert_eq!(m.replace_focus_page(), Some(&key("b")));
        // Refused again -- a press the model did not ask, as one sent to
        // the root directly: shown again, focused again.
        let (seq, _) = m.focus_request().unwrap();
        m.replace_refused(&key("b"), false);
        assert_eq!(refused_line(&m, "b"), replace_form);
        let (again, to) = m.focus_request().unwrap();
        assert!(again != seq && to == IdentityFocus::ReplaceRefused, "again");

        // `KeyReplaceFailed` shown before the press: the line in its place.
        let mut m = model(&["a", "b", "c"], &lost);
        page_of(&mut m, "b");
        m.replace_told(&key("b"), ReplaceStanding::Failed);
        m.replace_refused(&key("b"), false);
        let block = m.replace_block(&key("b")).unwrap();
        assert_eq!(block.after, None, "KeyReplaceFailed gone");
        assert_eq!(refused_line(&m, "b"), replace_form);

        // A record kept: `KeyReplaceUnknown` stays, under the line.
        let mut m = model(&["a", "b", "c"], &lost);
        page_of(&mut m, "b");
        m.replace_told(&key("b"), ReplaceStanding::Unknown { new: key("n") });
        assert_eq!(
            act(&mut m, IdentityIntent::ReplaceAction(key("b"))),
            FrontOutcome::Replacing {
                key: key("b"),
                told: 0
            }
        );
        m.replace_refused(&key("b"), false);
        let block = m.replace_block(&key("b")).unwrap();
        assert_eq!(refused_line(&m, "b"), replace_form);
        assert_eq!(block.after.unwrap().said.text, UiText::KeyReplaceUnknown);
        assert_eq!(
            focus(&m),
            Some(IdentityFocus::ReplaceRefused),
            "never progress"
        );

        // Finish replacing refused: its form, the lines before it and
        // Finish replacing stay.
        let mut m = model(&["a", "b", "c"], &lost);
        page_of(&mut m, "b");
        m.replace_told(
            &key("b"),
            ReplaceStanding::Unfinished {
                new: key("n"),
                trust: Some(TrustLineKind::Full { remove_line: false }),
            },
        );
        assert_eq!(
            act(&mut m, IdentityIntent::ReplaceAction(key("b"))),
            FrontOutcome::Finishing {
                key: key("b"),
                told: None
            }
        );
        m.replace_refused(&key("b"), true);
        let block = m.replace_block(&key("b")).unwrap();
        assert_eq!(refused_line(&m, "b"), finish_form);
        assert_eq!(
            block.refused.unwrap().said.english(),
            format!(
                "Could not finish replacing {}. Nothing was changed.",
                name("b")
            )
        );
        let before: Vec<UiText> = block.before.iter().map(|l| l.said.text).collect();
        assert_eq!(
            before,
            [UiText::KeyReplaceUnfinished, UiText::KeyReplaceTrustFull]
        );
        assert_eq!(
            block.action.map(|a| a.kind),
            Some(ReplaceActionKind::Finish)
        );
        assert_eq!(block.progress, None);
        assert_eq!(focus(&m), Some(IdentityFocus::ReplaceRefused));

        // Another replacement runs: no action drawn, the line the last.
        let mut m = model(&["a", "b", "c"], &lost);
        page_of(&mut m, "b");
        opened(&mut m, Some(1), false);
        m.replace_pressed_for_test(&key("c"));
        m.replace_told(&key("c"), ReplaceStanding::Running);
        act(&mut m, IdentityIntent::ReplaceConfirm);
        m.replace_refused(&key("b"), false);
        let block = m.replace_block(&key("b")).unwrap();
        assert_eq!(
            (block.action, block.progress, block.after),
            (None, None, None)
        );
        assert_eq!(refused_line(&m, "b"), replace_form);
        assert_eq!(focus(&m), Some(IdentityFocus::ReplaceRefused));

        // The new identity of a record, which no page offers Replace: its
        // record's line in `KeyNoNewKey`'s place, then the line.
        let mut m = model(&["a", "b", "c"], &lost);
        m.replace_told(
            &key("b"),
            ReplaceStanding::Unfinished {
                new: key("c"),
                trust: None,
            },
        );
        page_of(&mut m, "c");
        m.replace_refused(&key("c"), false);
        let block = m.replace_block(&key("c")).unwrap();
        assert_eq!(
            block.no_new_key.map(|s| s.text),
            Some(UiText::KeyReplaceNewRemove)
        );
        assert_eq!((block.action, block.after), (None, None));
        assert_eq!(refused_line(&m, "c"), replace_form);
        assert_eq!(focus(&m), Some(IdentityFocus::ReplaceRefused));

        // A replaced first identity kept not known: `KeyReplacedByUnknown`
        // stays, under the line.
        let mut m = model(&["a", "b"], &[("a", KeyProblem::Missing)]);
        page_of(&mut m, "a");
        m.replace_told(
            &key("a"),
            ReplaceStanding::ReplacedByUnknown { new: key("n") },
        );
        m.replace_refused(&key("a"), false);
        let block = m.replace_block(&key("a")).unwrap();
        assert_eq!(refused_line(&m, "a"), replace_form);
        assert_eq!(block.after.unwrap().said.text, UiText::KeyReplacedByUnknown);
    }

    /// §5.4: the line is shown until the next press of Replace or Finish
    /// replacing (gone as that press runs: no line when the dialog opens,
    /// none beside `KeyReplacing` after the confirm), until the block
    /// shows another state (a settle told), or until the page is left;
    /// nothing keeps it, so the page opened again does not show it. The
    /// same standing told again changes nothing. The page left is a page
    /// behind the front or the front's own row page alike: with no page
    /// open, the front's card is not shown either. Mutations: the press
    /// not clearing it; a told standing not clearing it; the page's
    /// leaving not clearing it (the check after each act) or
    /// `shown_page` taking the front's card as shown with no page open --
    /// the page opened again shows it.
    #[test]
    fn a_refusal_line_goes_with_the_next_press_a_standing_or_the_page() {
        let shown = |m: &mut Identities| {
            page_of(m, "b");
            m.replace_refused(&key("b"), false);
            assert!(refused_line(m, "b").is_some(), "control: shown");
        };
        // The next press: gone before the dialog is drawn, and not under
        // `KeyReplacing` after the confirm.
        let mut m = lost_b();
        shown(&mut m);
        assert_eq!(
            act(&mut m, IdentityIntent::ReplaceAction(key("b"))),
            FrontOutcome::ReplaceAsked(key("b"))
        );
        assert_eq!(refused_line(&m, "b"), None, "gone as the press runs");
        m.remove_count(&key("b"), 0);
        m.replace_count(&key("b"), Some(1), false);
        assert!(m.replace_dialog().is_some());
        act(&mut m, IdentityIntent::ReplaceConfirm);
        m.replace_told(&key("b"), ReplaceStanding::Running);
        let block = m.replace_block(&key("b")).unwrap();
        assert!(block.progress.is_some() && block.refused.is_none());

        // Another state told: a settle of the record runs and ends.
        let mut m = lost_b();
        m.replace_told(&key("b"), ReplaceStanding::Unknown { new: key("n") });
        shown(&mut m);
        m.replace_told(&key("b"), ReplaceStanding::Unknown { new: key("n") });
        assert!(refused_line(&m, "b").is_some(), "the same standing again");
        m.replace_told(&key("b"), ReplaceStanding::Running);
        m.replace_told(&key("b"), ReplaceStanding::Unknown { new: key("n") });
        assert_eq!(refused_line(&m, "b"), None, "the settle's outcome alone");

        // The page left and opened again.
        let mut m = lost_b();
        shown(&mut m);
        act(&mut m, IdentityIntent::ClosePage);
        act(&mut m, IdentityIntent::OpenRow(key("b")));
        assert_eq!(m.identity_page().map(|p| p.key), Some(key("b")));
        assert_eq!(refused_line(&m, "b"), None);
        // And Your identities closed from it.
        let mut m = lost_b();
        shown(&mut m);
        act(&mut m, IdentityIntent::CloseIdentities);
        page_of(&mut m, "b");
        assert_eq!(refused_line(&m, "b"), None);

        // The same on the front's own row page, which no longer shows
        // once left though its identity stays in front.
        let lost_a = || model(&["a", "b"], &[("a", KeyProblem::Missing)]);
        let shown_a = |m: &mut Identities| {
            page_of(m, "a");
            m.replace_refused(&key("a"), false);
            assert!(refused_line(m, "a").is_some(), "control: shown on a");
        };
        let mut m = lost_a();
        shown_a(&mut m);
        act(&mut m, IdentityIntent::ClosePage);
        act(&mut m, IdentityIntent::OpenRow(key("a")));
        assert_eq!(m.identity_page().map(|p| p.key), Some(key("a")));
        assert_eq!(refused_line(&m, "a"), None, "the front's page reopened");
        let mut m = lost_a();
        shown_a(&mut m);
        act(&mut m, IdentityIntent::CloseIdentities);
        page_of(&mut m, "a");
        assert_eq!(refused_line(&m, "a"), None, "the list reopened on a");
    }

    /// §5.4 and acceptance 44's last bullet, on the front's own card page
    /// -- Your card, no row's page over it, the one page there is with
    /// one identity held: a refusal there shows the line; the page left
    /// and opened again shows none. A refusal told while that page is not
    /// open -- the person on Chats -- shows nothing and moves no focus,
    /// and the page opened afterwards shows none; nor does a switch leave
    /// the line on the old front's card. Mutations: `shown_page` taking
    /// the front's card as shown with no page open -- the line drawn
    /// again on the reopened page, and kept from the refusal on Chats;
    /// `IdentityIntent::OwnCard` not stored -- no line on the page at all.
    #[test]
    fn a_refusal_on_your_card_goes_with_the_page_and_none_is_kept_for_it_closed() {
        let alone = || model(&["a"], &[("a", KeyProblem::Missing)]);
        let own = |m: &mut Identities, open: bool| {
            act(m, IdentityIntent::OwnCard(open.then(|| key("a"))));
        };

        // Refused on Your card, left, opened again.
        let mut m = alone();
        own(&mut m, true);
        m.replace_refused(&key("a"), false);
        assert!(refused_line(&m, "a").is_some(), "shown on Your card");
        assert_eq!(focus(&m), Some(IdentityFocus::ReplaceRefused));
        own(&mut m, false);
        assert_eq!(refused_line(&m, "a"), None, "gone with the page");
        own(&mut m, true);
        assert_eq!(refused_line(&m, "a"), None, "not on the page reopened");

        // Refused while the page is not open: nothing stored.
        let mut m = alone();
        let before = m.focus_request();
        m.replace_refused(&key("a"), false);
        assert_eq!(m.replace_refused_line(), None, "nothing stored");
        assert_eq!(m.focus_request(), before, "no focus moved");
        own(&mut m, true);
        assert_eq!(refused_line(&m, "a"), None, "Your card opened after");

        // A switch from Your card: the old front's card is not shown.
        let mut m = model(&["a", "b"], &[("a", KeyProblem::Missing)]);
        own(&mut m, true);
        m.replace_refused(&key("a"), false);
        assert!(refused_line(&m, "a").is_some(), "control: shown on a");
        act(&mut m, IdentityIntent::OpenSwitcher);
        act(&mut m, IdentityIntent::Choose(key("b")));
        assert_eq!(m.replace_refused_line(), None, "gone with the switch");
    }

    /// The line is its page's (§5.4, "until the page is left"): a refusal
    /// of `b` while another page is shown shows nothing and moves no
    /// focus, and `b`'s page opened afterwards does not show it; a dialog
    /// still waiting for its count is dropped all the same. Mutation: the
    /// shown-page check dropped from `replace_refused` -- focus is asked
    /// for a line on a page that is not open.
    #[test]
    fn a_refusal_for_a_page_not_shown_shows_nothing_there() {
        let mut m = lost_b();
        page_of(&mut m, "b");
        act(&mut m, IdentityIntent::ReplaceAction(key("b")));
        act(&mut m, IdentityIntent::ClosePage);
        act(&mut m, IdentityIntent::OpenRow(key("a")));
        let before = m.focus_request();
        m.replace_refused(&key("b"), false);
        assert_eq!(m.focus_request(), before, "no focus moved");
        m.replace_count(&key("b"), Some(1), false);
        assert_eq!(m.replace_dialog(), None, "the waiting dialog dropped");
        act(&mut m, IdentityIntent::ClosePage);
        act(&mut m, IdentityIntent::OpenRow(key("b")));
        assert_eq!(refused_line(&m, "b"), None);
    }

    /// §5.4, "until the page is left", through the entry points app-core
    /// calls directly rather than through `act`, whose
    /// `keep_refused_on_its_page` would otherwise hide a missing clear:
    /// `discard_confirmed` going on with a held switch (Your identities
    /// stays open, so the old page's row opened again must show no line)
    /// or a held notification's open, `open_notification` itself, and
    /// `start` -- which keeps the front's own card told open, so only its
    /// own clear drops the line there. Mutations: each of the clears in
    /// `switch_now`, `open_notification` and `start` deleted -- the line
    /// is still held, and for the switch drawn on `a`'s page reopened.
    #[test]
    fn a_refusal_line_goes_with_the_page_left_outside_an_act() {
        use crate::identities::NotificationOpened;

        let lost_a = || model(&["a", "b"], &[("a", KeyProblem::Missing)]);
        let shown_a = |m: &mut Identities| {
            page_of(m, "a");
            m.replace_refused(&key("a"), false);
            assert!(refused_line(m, "a").is_some(), "control: shown on a");
        };

        // A switch held for Close without saving, then answered.
        let mut m = lost_a();
        shown_a(&mut m);
        act(&mut m, IdentityIntent::OpenSwitcher);
        assert_eq!(
            m.act(IdentityIntent::Choose(key("b")), true),
            FrontOutcome::AskDiscard
        );
        assert!(refused_line(&m, "a").is_some(), "control: still on a");
        assert!(matches!(m.discard_confirmed(0), FrontOutcome::Switched(_)));
        assert_eq!(m.replace_refused_line(), None, "gone with the switch");
        act(&mut m, IdentityIntent::OpenRow(key("a")));
        assert_eq!(m.identity_page().map(|p| p.key), Some(key("a")));
        assert_eq!(refused_line(&m, "a"), None, "a's page opened again");

        // A notification's open held for Close without saving, then
        // answered.
        let mut m = lost_a();
        shown_a(&mut m);
        assert_eq!(
            m.open_notification(NotificationOpened::Identity(key("b")), true, 0),
            FrontOutcome::AskDiscard
        );
        assert!(refused_line(&m, "a").is_some(), "control: still on a");
        assert!(matches!(m.discard_confirmed(0), FrontOutcome::Opening(_)));
        assert_eq!(m.replace_refused_line(), None, "gone with the open");

        // A notification opened with nothing held.
        let mut m = lost_a();
        shown_a(&mut m);
        assert!(matches!(
            m.open_notification(NotificationOpened::Identity(key("b")), false, 0),
            FrontOutcome::Opening(_)
        ));
        assert_eq!(m.replace_refused_line(), None, "gone with the open");

        // `start`, on the front's own card told open: the card would
        // still count as shown, so `keep_refused_on_its_page` would keep
        // the line.
        let mut m = lost_a();
        act(&mut m, IdentityIntent::OwnCard(Some(key("a"))));
        m.replace_refused(&key("a"), false);
        assert!(refused_line(&m, "a").is_some(), "control: shown on a");
        m.start(Some(key("a")));
        assert_eq!(m.own_card(), Some(&key("a")), "control: the card told");
        assert_eq!(m.replace_refused_line(), None, "gone with the start");
        assert_eq!(refused_line(&m, "a"), None);
    }

    /// Cards §6.2 beside identity-key §8: Open {new} puts the new
    /// identity's page in the old one's place, which leaves the old
    /// one's page, and a change's snackbar shown there closes; Back to
    /// the old page does not show it again; and so does a replacement
    /// done, whose new identity's page takes the old one's place.
    /// Mutations: `keep_change_snackbar_on_its_page` returning at once --
    /// the snackbar kept over the new identity's page; its call in
    /// `replaced` dropped -- kept over the new page until the next act.
    #[test]
    fn open_new_leaves_the_old_page_and_closes_its_change_snackbar() {
        let lost = [("c", KeyProblem::Missing)];
        let mut m = model(&["a", "b", "c"], &lost);
        page_of(&mut m, "c");
        act(&mut m, IdentityIntent::Remove(key("c")));
        m.remove_count(&key("c"), 0);
        act(&mut m, IdentityIntent::RemoveConfirm);
        m.remove_ended(&key("c"), crate::RemoveEnding::Refused);
        assert!(m.change_snackbar().is_some(), "control: on c's page");
        m.replace_told(&key("c"), ReplaceStanding::NewKeyMissing { new: key("b") });
        assert!(m.change_snackbar().is_some(), "control: told, still on it");
        assert_eq!(
            act(&mut m, IdentityIntent::ReplaceAction(key("c"))),
            FrontOutcome::OpenPage(key("b"))
        );
        assert_eq!(m.change_snackbar(), None, "c's page left: closed");
        assert_eq!(
            act(&mut m, IdentityIntent::ClosePage),
            FrontOutcome::OpenPage(key("c"))
        );
        assert_eq!(m.change_snackbar(), None, "not shown again");

        // A replacement done puts the new identity's page, in front, in
        // the old one's place: the same leaving, with no act after it.
        let mut m = model(&["a", "b", "c"], &lost);
        page_of(&mut m, "c");
        act(&mut m, IdentityIntent::Remove(key("c")));
        m.remove_count(&key("c"), 0);
        act(&mut m, IdentityIntent::RemoveConfirm);
        m.remove_ended(&key("c"), crate::RemoveEnding::Refused);
        assert!(m.change_snackbar().is_some(), "control: on c's page");
        m.replaced(&key("b"), &key("c"), "Name c".to_owned());
        assert_eq!(m.identity_page().map(|p| p.key), Some(key("b")));
        assert_eq!(m.change_snackbar(), None, "replaced: closed");
    }
}
