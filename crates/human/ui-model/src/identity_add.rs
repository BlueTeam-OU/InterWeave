// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The add form (design/2026-11-04-identities.md §6.2, §11 F5, F7, F8,
//! F24-F27; cards §5.2's editor for a card that does not exist yet):
//! where it was opened from, whether the first identity's seed was
//! answered, a Create running, the line above Create, what stands in
//! Create's place, and the focus it asks. Presentation state, no I/O:
//! the root asks the seed and runs the add, and tells the form what came
//! of each.

use crate::identities::{IdentityKey, Said, TryAgainControl};
use crate::labels::{UiText, isolated};
use crate::model::cards::{NameProblem, Photo, name_problem};

/// How long Create, inert while the form asks the seed or prepares its
/// photo, waits before it shows its progress indicator (cards §7.2's
/// threshold, which identities §6.2 takes). The view times it, from when
/// it draws Create named `IdentityAddChecking` or
/// `IdentityAddPhotoPreparing`; the form keeps no clock (ui-slint's
/// `create_waits_for_a_photo_being_prepared`,
/// `create_shows_its_progress_after_the_threshold_of_the_seeds_ask`).
pub const PROGRESS_AFTER_MS: u64 = 300;

/// Where the add form was opened from, which its back arrow names
/// (identities §6.2, "A back arrow names where it leads").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddFrom {
    /// Your identities' Add an identity: `BackToIdentities`.
    Identities,
    /// The card editor's Add another identity, one identity held:
    /// `BackToCard`.
    Card,
}

/// How a Create ended, as the root tells it (identities §6.2's outcomes).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AddEnding {
    /// Done: `key` is an identity from now on; `card_saved` whether its
    /// card was written.
    Done {
        /// The new identity.
        key: IdentityKey,
        /// Whether its card was written.
        card_saved: bool,
    },
    /// Refused, with nothing created: the client knows that nothing was.
    Failed,
    /// Whether the identity was created is not known.
    Unknown,
    /// Created, not finished: the endpoint exists, the record stands.
    NotFinished,
    /// The add was refused at the profile's bound.
    Limit,
    /// The form's key is gone.
    KeyGone,
}

/// A control of the form that focus can be on, or that the form asks
/// focus to go to (identities §11's add form row and F5-F8, F24-F27).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddFocus {
    /// The Name field.
    Name,
    /// The Family name field.
    Surname,
    /// Create.
    Create,
    /// The line above Create: `IdentityAddFailed`, `IdentityAddUnknown`
    /// or `IdentityAddNotFinished`.
    LineAbove,
    /// The line in Create's place: `IdentityLimit`, `IdentityAddKeyGone`
    /// or `IdentityAddWaitsSeed`.
    InPlace,
    /// Try again under `IdentityAddWaitsSeed`.
    TryAgain,
    /// Any other control of the form.
    Other,
}

/// What a way of leaving the form does (identities §6.2, "Leaving asks
/// first").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Leave {
    /// Nothing: Create runs, and Back and Escape are inert.
    Inert,
    /// `CardDiscardChanges` opens first.
    Ask,
    /// The form is left.
    Go,
}

/// A person's act on the add form, as a view returns it; the root
/// carries it out on the one form open (app-core's model side).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AddIntent {
    /// The Name or the Family name field changed: what both hold now.
    Edited {
        /// The Name field.
        name: String,
        /// The Family name field.
        surname: String,
    },
    /// The view's focus moved to a control of the form.
    Focused(AddFocus),
    /// A photo was chosen: the file, as read.
    ChoosePhoto(Vec<u8>),
    /// The photo was removed.
    RemovePhoto,
    /// Create, or Enter in a field.
    Create,
    /// Try again under `IdentityAddWaitsSeed`.
    TryAgain,
    /// The back arrow, Escape or Back.
    Leave,
    /// `CardDiscardChanges` answered: Close without saving when `true`,
    /// Continue editing when `false`.
    Discard(bool),
}

/// A prepared photo: the bytes a Create carries, and what is shown.
#[derive(Debug, Clone, PartialEq, Eq)]
struct HeldPhoto {
    bytes: Vec<u8>,
    shown: Photo,
}

/// The form's photo. While a choice is prepared, and once it proves
/// unusable, `before` is the prepared photo the form held before that
/// choice: shown, with its Change photo and Remove photo, while the
/// choice is prepared, and the form's photo again when it is unusable
/// (cards §5.2's photo step, "The buttons stay as they were before the
/// choice"; identities §6.2, "the form is as it was before that
/// picture"; the own editor's `own_photo_before`).
#[derive(Debug, Clone, PartialEq, Eq)]
enum FormPhoto {
    None,
    /// Chosen, its preparation numbered `seq` running.
    Preparing {
        seq: u64,
        before: Option<HeldPhoto>,
    },
    /// Prepared.
    Prepared(HeldPhoto),
    /// The file chosen cannot go on a card.
    Unusable {
        before: Option<HeldPhoto>,
    },
}

impl FormPhoto {
    /// The prepared photo the form holds: the one prepared, or, while a
    /// later choice is prepared or after it proved unusable, the one
    /// before it.
    const fn held(&self) -> Option<&HeldPhoto> {
        match self {
            Self::Prepared(held)
            | Self::Preparing {
                before: Some(held), ..
            }
            | Self::Unusable { before: Some(held) } => Some(held),
            Self::None | Self::Preparing { before: None, .. } | Self::Unusable { before: None } => {
                None
            }
        }
    }
}

/// Create as the form draws it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreateControl {
    /// `CreateIdentity`.
    pub text: UiText,
    /// Its accessible name in place of its text: `IdentityAddChecking`
    /// while the seed is asked, `IdentityAddPhotoPreparing` while the
    /// form's photo is prepared and no seed is asked, `IdentityCreating`
    /// while it runs. The view draws its progress indicator from it:
    /// while it runs, and past [`PROGRESS_AFTER_MS`] of the other two.
    pub name: Option<Said>,
    /// Choosing it does nothing.
    pub inert: bool,
}

/// What stands in Create's place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InPlace {
    /// `IdentityLimit`, `IdentityAddKeyGone` or `IdentityAddWaitsSeed`.
    pub said: Said,
    /// Try again under `IdentityAddWaitsSeed` alone.
    pub try_again: Option<TryAgainControl>,
}

/// The form as a view draws it, top to bottom.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddFormView {
    /// `AddIdentityTitle`.
    pub title: UiText,
    /// The back arrow's accessible name.
    pub back: UiText,
    /// `IdentityNewNote`.
    pub note: UiText,
    /// The fields take no input: Create runs.
    pub fields_inert: bool,
    /// The photo shown, prepared: while a later choice is prepared, under
    /// its progress, or after it proved unusable, the one held before
    /// that choice. Change photo and Remove photo are offered with it.
    pub photo: Option<Photo>,
    /// The photo's line: `CardPhotoPreparing` while it is prepared,
    /// `PhotoUnusable` for a file a card cannot carry.
    pub photo_line: Option<UiText>,
    /// What the Name field says is wrong, after a Create on it.
    pub name_problem: Option<UiText>,
    /// What the Family name field says is wrong, after a Create on it.
    pub surname_problem: Option<UiText>,
    /// `CardDiscardChanges`, while a leaving asks it.
    pub discard: Option<UiText>,
    /// The line above Create.
    pub line_above: Option<Said>,
    /// Create, or `None` when something stands in its place.
    pub create: Option<CreateControl>,
    /// What stands in Create's place.
    pub in_place: Option<InPlace>,
}

/// What the form's fields hold.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AddValues {
    /// The Name field.
    pub name: String,
    /// The Family name field.
    pub surname: String,
    /// Whether the form holds a photo, or one is on its way.
    pub photo: bool,
}

impl AddValues {
    /// Unsaved changes: the form's saved card is an empty one (§6.2,
    /// "Leaving asks first").
    #[must_use]
    pub fn changed(&self) -> bool {
        !self.name.is_empty() || !self.surname.is_empty() || self.photo
    }

    /// The name as the row will show it, name and family name (Q-A6).
    fn shown(&self) -> String {
        if self.surname.is_empty() {
            self.name.clone()
        } else {
            format!("{} {}", self.name, self.surname)
        }
    }
}

/// Done: the form has closed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddDone {
    /// The new identity, whose row Your identities focuses (F6, F9).
    pub key: IdentityKey,
    /// `ConfirmIdentityAdded`, with the card saved. With the card not
    /// saved the row and its `IdentityCardNotSaved` are the status, and
    /// nothing is shown (the plan's answer to Q-U4).
    pub snackbar: Option<Said>,
    /// The form's values, with the card not saved: the identity's page
    /// opens with them for this session.
    pub kept: Option<AddValues>,
}

/// The seed's state for this form.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Seed {
    /// Asked; `again` when Try again asked it.
    Asking { again: bool },
    /// The ask ended unanswered.
    NotAnswered,
    /// Answered in this run.
    Answered,
}

/// The line the last Create left.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shown {
    Failed,
    Unknown,
    NotFinished,
    Limit,
    KeyGone,
}

/// One add form, from its opening to Done or its leaving.
#[derive(Debug, Clone)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each flag is one fact of the design's form, read apart"
)]
pub struct AddForm {
    from: AddFrom,
    seed: Seed,
    running: bool,
    shown: Option<Shown>,
    values: AddValues,
    closed: bool,
    /// Where the view's focus is, as it last said.
    focus_at: AddFocus,
    focus: Option<(u64, AddFocus)>,
    photo: FormPhoto,
    /// The last photo choice's number: counted on from the number the
    /// form was opened after, so no two forms of a run share one
    /// ([`Self::open`]).
    photo_seq: u64,
    /// The fields' problems a Create found, until the field changes.
    problems: (Option<UiText>, Option<UiText>),
    /// `CardDiscardChanges` is asked.
    asking: bool,
    /// A Create was chosen on this form, so the root holds its key and the
    /// seed was answered when it was made. A stop keeps a seed still
    /// answered on such a form and ends one asked again since (a Create
    /// the roster refused for the seed, [`Self::create_refused_for_seed`]),
    /// so that Try again is there ([`Self::service_stopped`]).
    keyed: bool,
    /// What `keyed` was before the Create now running was chosen, so a
    /// Create no facade took leaves the form as it was
    /// ([`Self::create_unsent`]).
    keyed_before: bool,
    /// An add of the form's key ended unknown: a Create that cannot reach
    /// the daemon ends unknown again, not refused
    /// ([`Self::create_unreached`]).
    unknown: bool,
}

impl AddForm {
    /// The form opens, focus on the Name field (F5). When no seed was
    /// answered in this run the form asks one, and the root asks it
    /// ([`Self::asks_seed`]). Its photo choices are numbered after
    /// `photo_after`, the last number any earlier form of the run gave
    /// ([`Self::photo_chosen`]), so an answer for an earlier form's
    /// choice never matches this one's.
    #[must_use]
    pub fn open(from: AddFrom, seed_answered: bool, photo_after: u64) -> Self {
        let mut form = Self {
            from,
            seed: if seed_answered {
                Seed::Answered
            } else {
                Seed::Asking { again: false }
            },
            running: false,
            shown: None,
            values: AddValues::default(),
            closed: false,
            focus_at: AddFocus::Name,
            focus: None,
            photo: FormPhoto::None,
            photo_seq: photo_after,
            problems: (None, None),
            asking: false,
            keyed: false,
            keyed_before: false,
            unknown: false,
        };
        form.ask_focus(AddFocus::Name);
        form
    }

    /// Whether the form is asking the seed now.
    #[must_use]
    pub const fn asks_seed(&self) -> bool {
        matches!(self.seed, Seed::Asking { .. })
    }

    /// Whether a Create runs.
    #[must_use]
    pub const fn running(&self) -> bool {
        self.running
    }

    /// Whether the form closed at Done.
    #[must_use]
    pub const fn closed(&self) -> bool {
        self.closed
    }

    /// What the fields hold.
    #[must_use]
    pub const fn values(&self) -> &AddValues {
        &self.values
    }

    fn ask_focus(&mut self, to: AddFocus) {
        let seq = self.focus.map_or(1, |(seq, _)| seq.wrapping_add(1));
        self.focus = Some((seq, to));
    }

    /// The newest focus request, by its count: a view moves focus once
    /// per count.
    #[must_use]
    pub const fn focus_request(&self) -> Option<(u64, AddFocus)> {
        self.focus
    }

    /// The view's focus moved to `at`: a seed's answer moves it only from
    /// where F25 says.
    pub const fn focused(&mut self, at: AddFocus) {
        self.focus_at = at;
    }

    /// The person changed the fields. Refused while Create runs, when
    /// the fields take no input (§6.2 step 1).
    pub fn edit(&mut self, values: AddValues) -> bool {
        if self.running || self.closed {
            return false;
        }
        // A field's problem stands until that field changes.
        if values.name != self.values.name {
            self.problems.0 = None;
        }
        if values.surname != self.values.surname {
            self.problems.1 = None;
        }
        self.values = values;
        true
    }

    /// Where the form was opened from.
    #[must_use]
    pub const fn from(&self) -> AddFrom {
        self.from
    }

    /// A photo was chosen: its preparation's number, for the root to
    /// prepare it by, or `None` while Create runs or once closed. A later
    /// choice replaces an earlier one still being prepared; the prepared
    /// photo the form held before it is kept, to show while it is
    /// prepared and to fall back to should it be unusable
    /// (`a_picture_found_unusable_over_a_prepared_photo_keeps_that_photo`).
    pub fn photo_chosen(&mut self) -> Option<u64> {
        if self.running || self.closed {
            return None;
        }
        self.photo_seq += 1;
        let before = match std::mem::replace(&mut self.photo, FormPhoto::None) {
            FormPhoto::Prepared(held) => Some(held),
            FormPhoto::Preparing { before, .. } | FormPhoto::Unusable { before } => before,
            FormPhoto::None => None,
        };
        self.photo = FormPhoto::Preparing {
            seq: self.photo_seq,
            before,
        };
        // A photo on its way is a change whatever it comes to.
        self.values.photo = true;
        Some(self.photo_seq)
    }

    /// The preparation numbered `seq` ended: the bytes and what is shown,
    /// or `None` for a file a card cannot carry, which leaves the form
    /// with the photo it held before that choice. One a later choice
    /// replaced, or a removal, changes nothing
    /// (`a_photo_answer_for_a_replaced_choice_changes_nothing`).
    pub fn photo_prepared(&mut self, seq: u64, prepared: Option<(Vec<u8>, Photo)>) {
        let FormPhoto::Preparing { seq: waits, before } = &mut self.photo else {
            return;
        };
        if *waits != seq {
            return;
        }
        self.photo = match prepared {
            Some((bytes, shown)) => FormPhoto::Prepared(HeldPhoto { bytes, shown }),
            None => FormPhoto::Unusable {
                before: before.take(),
            },
        };
        self.values.photo = self.photo.held().is_some();
    }

    /// The photo was removed, or a choice still prepared let go: no
    /// photo, the one held before that choice included, and the choice's
    /// answer changes nothing
    /// (`remove_photo_while_a_second_picture_is_prepared_cancels_it`).
    pub fn photo_removed(&mut self) -> bool {
        if self.running || self.closed {
            return false;
        }
        self.photo = FormPhoto::None;
        self.values.photo = false;
        true
    }

    /// Create was chosen: cards §5.2's input rules are checked first, as
    /// on any card, and a field they refuse says why and takes focus
    /// with nothing started; otherwise as [`Self::create`]. Inert too
    /// while the photo is still prepared, so a Create never leaves a
    /// chosen photo behind, and focus stays where it was (F32;
    /// `a_create_refused_by_the_input_rules_names_the_field_and_starts_nothing`,
    /// `create_waits_for_the_photo_being_prepared_named_and_unbounded`).
    pub fn create_checked(&mut self) -> bool {
        if self.closed || self.running || matches!(self.photo, FormPhoto::Preparing { .. }) {
            return false;
        }
        let name = name_problem(&self.values.name).map(NameProblem::text);
        let surname = if self.values.surname.trim().is_empty() {
            None
        } else {
            name_problem(&self.values.surname).map(NameProblem::text)
        };
        if name.is_some() || surname.is_some() {
            self.problems = (name, surname);
            self.ask_focus(if name.is_some() {
                AddFocus::Name
            } else {
                AddFocus::Surname
            });
            return false;
        }
        self.create()
    }

    /// The card a Create carries: the name, the family name when one was
    /// given, and the prepared photo's bytes -- after a picture found
    /// unusable, the photo held before it.
    #[must_use]
    pub fn card(&self) -> (String, Option<String>, Option<Vec<u8>>) {
        let surname = (!self.values.surname.trim().is_empty()).then(|| self.values.surname.clone());
        let photo = self.photo.held().map(|held| held.bytes.clone());
        (self.values.name.clone(), surname, photo)
    }

    /// A way of leaving was chosen, as [`Self::leave`] decides it; when
    /// that asks, `CardDiscardChanges` shows until it is answered.
    pub fn ask_leave(&mut self) -> Leave {
        let leave = self.leave();
        self.asking = leave == Leave::Ask;
        leave
    }

    /// `CardDiscardChanges` answered: whether the form is left -- Close
    /// without saving -- or stays as it was. Nothing when it was not
    /// asked.
    pub fn discard_answered(&mut self, close: bool) -> bool {
        if !std::mem::take(&mut self.asking) {
            return false;
        }
        close
    }

    /// The seed's ask ended: `answered` when it was answered `seeded` or
    /// `present`, here or on any other connection of the run.
    pub fn seed_told(&mut self, answered: bool) {
        let was = self.seed;
        if answered {
            self.seed = Seed::Answered;
            // F25's second case and F27's last: from the line or its Try
            // again, focus goes to Create, which takes their place. The
            // first ask's answer moves nothing: the line never showed.
            let from_line = matches!(self.focus_at, AddFocus::InPlace | AddFocus::TryAgain);
            let line_showed = matches!(was, Seed::NotAnswered | Seed::Asking { again: true, .. });
            if line_showed && from_line {
                self.ask_focus(AddFocus::Create);
            }
            return;
        }
        if let Seed::Asking { again, .. } = was {
            self.seed = Seed::NotAnswered;
            // F25's first case: from the inert Create to the line. After
            // Try again, focus stays on Try again (F27).
            if !again && self.focus_at == AddFocus::Create {
                self.ask_focus(AddFocus::InPlace);
            }
        }
    }

    /// Try again under `IdentityAddWaitsSeed`: the root asks the seed
    /// again when this answers `true`. Inert while it asks, focus staying
    /// on it (F27).
    pub fn try_again(&mut self) -> bool {
        if self.seed != Seed::NotAnswered || self.closed {
            return false;
        }
        self.seed = Seed::Asking { again: true };
        true
    }

    /// Create was chosen on a valid form -- [`Self::create_checked`]
    /// checks cards §5.2's input rules first, as on any card: the root
    /// runs the add when this answers
    /// `true`, once (`create_runs_once_and_back_and_escape_do_nothing_while_it_runs`).
    /// Inert while the seed is asked or unanswered, while one runs, and
    /// when something stands in its place.
    pub fn create(&mut self) -> bool {
        if self.closed
            || self.running
            || self.seed != Seed::Answered
            || matches!(self.shown, Some(Shown::Limit | Shown::KeyGone))
        {
            return false;
        }
        self.running = true;
        self.keyed_before = self.keyed;
        self.keyed = true;
        self.shown = None;
        true
    }

    /// The Create that runs was never sent: the hub handed it back
    /// because no facade took it. No add began, so none ended unknown and
    /// the root holds no key for it: the form is not running and not
    /// keyed by it, Create offered again as it was before the press, and
    /// a stop that follows finds nothing to end
    /// (`a_create_no_facade_took_is_not_running_and_ends_nothing`).
    pub fn create_unsent(&mut self) {
        if !self.running || self.closed {
            return;
        }
        self.running = false;
        self.keyed = self.keyed_before;
    }

    /// The running Create was answered that no add began because the
    /// first identity's seed is not answered on the roster's side: the
    /// form is not running and not keyed by it, as
    /// [`Self::create_unsent`], and its seed state follows the roster's
    /// -- asked again when `asked` (the roster's `CreateWaitsSeed`:
    /// `Offered` or `NoSeed` follows), not answered otherwise (its
    /// `CreateNoSeed`: Try again asks it).
    /// A form not running is left as it was
    /// (`a_create_told_the_seed_is_not_answered_is_not_running_and_waits_for_it`).
    pub fn create_refused_for_seed(&mut self, asked: bool) {
        if !self.running || self.closed {
            return;
        }
        self.create_unsent();
        self.seed = Seed::Asking { again: false };
        if !asked {
            self.seed_told(false);
        }
    }

    /// Whether the photo being prepared is the choice numbered `seq`:
    /// what a root that handed the preparation back asks before sending
    /// it again once a facade runs.
    #[must_use]
    pub const fn photo_waits(&self, seq: u64) -> bool {
        matches!(self.photo, FormPhoto::Preparing { seq: waits, .. } if waits == seq)
    }

    /// Whether a Create was chosen on this form: the root holds its key.
    #[must_use]
    pub const fn keyed(&self) -> bool {
        self.keyed
    }

    /// The network service stopped under the open form (identities §6.2,
    /// "When the network service stops or starts under the form"). No
    /// Create chosen yet: the seed counts as not answered, so
    /// `IdentityAddWaitsSeed` and Try again take Create's place, offered
    /// or inert, and focus goes to the line when it was on Create (F25;
    /// after a Try again that was being answered, it stays, F27). A
    /// Create chosen: a seed answered is kept, the line stays, and a Create
    /// that was running ends unknown, as when the daemon's connection
    /// drops; a seed asked at the stop, on a form keyed by an earlier
    /// Create whose later Create the roster refused for the seed, is not
    /// answered by it, so the line and Try again show. Nothing else of the form changes.
    pub fn service_stopped(&mut self) {
        if self.closed {
            return;
        }
        if self.running {
            self.ended(AddEnding::Unknown);
            return;
        }
        match self.seed {
            Seed::Asking { .. } => {}
            Seed::Answered if !self.keyed => {}
            Seed::Answered | Seed::NotAnswered => return,
        }
        self.seed = Seed::NotAnswered;
        if self.focus_at == AddFocus::Create {
            self.ask_focus(AddFocus::InPlace);
        }
    }

    /// The network service runs again under the open form: whether the
    /// root asks the seed, once, as Try again does -- no Create chosen
    /// and the line showing. Not a timer: once per start, since a seed
    /// not answered leaves the line and nothing asks again
    /// (`a_start_asks_the_seed_once_only_while_the_line_shows`). A form
    /// keyed by a Create whose seed is answered at the stop keeps it and
    /// asks none; one whose later Create the roster refused for the seed
    /// shows the line and is asked
    /// (`a_stop_ends_the_ask_a_refused_create_left_on_a_keyed_form`).
    pub fn service_started(&mut self) -> bool {
        self.try_again()
    }

    /// A Create chosen while the network service does not run: its
    /// connection does not open, so it stops before its add and ends
    /// "Refused, with nothing created" -- unknown again after an add that
    /// ended unknown, as the form's own add ends it. Whether it ran.
    pub fn create_unreached(&mut self) -> bool {
        if !self.create_checked() {
            return false;
        }
        let ending = if self.unknown {
            AddEnding::Unknown
        } else {
            AddEnding::Failed
        };
        self.ended(ending);
        true
    }

    /// The running Create ended. Done closes the form and answers what
    /// the root shows next; every other ending keeps the form, its line
    /// shown and focused (F7, F8, F24).
    pub fn ended(&mut self, ending: AddEnding) -> Option<AddDone> {
        if !self.running || self.closed {
            return None;
        }
        self.running = false;
        self.unknown |= ending == AddEnding::Unknown;
        let (shown, focus) = match ending {
            AddEnding::Done { key, card_saved } => {
                self.closed = true;
                return Some(AddDone {
                    key,
                    snackbar: card_saved.then(|| self.named(UiText::ConfirmIdentityAdded)),
                    kept: (!card_saved).then(|| self.values.clone()),
                });
            }
            AddEnding::Failed => (Shown::Failed, AddFocus::LineAbove),
            AddEnding::Unknown => (Shown::Unknown, AddFocus::LineAbove),
            AddEnding::NotFinished => (Shown::NotFinished, AddFocus::LineAbove),
            AddEnding::Limit => (Shown::Limit, AddFocus::InPlace),
            AddEnding::KeyGone => (Shown::KeyGone, AddFocus::InPlace),
        };
        self.shown = Some(shown);
        self.ask_focus(focus);
        None
    }

    /// A way of leaving was chosen: Back, Escape, or any other of cards
    /// §5.2's. Only unsaved changes decide whether `CardDiscardChanges`
    /// opens, whatever line shows, except at the limit and with the key
    /// gone, where no Create can save the fields any more; while Create
    /// runs, leaving does nothing
    /// (`leaving_asks_only_with_unsaved_changes_and_never_at_the_limit_key_gone_or_while_running`).
    #[must_use]
    pub fn leave(&self) -> Leave {
        if self.running {
            Leave::Inert
        } else if matches!(self.shown, Some(Shown::Limit | Shown::KeyGone)) {
            Leave::Go
        } else if self.values.changed() {
            Leave::Ask
        } else {
            Leave::Go
        }
    }

    fn named(&self, text: UiText) -> Said {
        Said::of(text).with("name", isolated(&self.values.shown()))
    }

    /// The form as it is drawn.
    #[must_use]
    pub fn view(&self) -> AddFormView {
        let line_above = match self.shown {
            Some(Shown::Failed) => Some(Said::of(UiText::IdentityAddFailed)),
            Some(Shown::Unknown) => Some(self.named(UiText::IdentityAddUnknown)),
            Some(Shown::NotFinished) => Some(self.named(UiText::IdentityAddNotFinished)),
            Some(Shown::Limit | Shown::KeyGone) | None => None,
        };
        let in_place = match (self.shown, self.seed) {
            (Some(Shown::Limit), _) => Some(InPlace {
                said: Said::of(UiText::IdentityLimit),
                try_again: None,
            }),
            (Some(Shown::KeyGone), _) => Some(InPlace {
                said: self.named(UiText::IdentityAddKeyGone),
                try_again: None,
            }),
            (_, Seed::NotAnswered) => Some(InPlace {
                said: Said::of(UiText::IdentityAddWaitsSeed),
                try_again: Some(TryAgainControl {
                    text: UiText::TryAgain,
                    enabled: true,
                    progress: false,
                }),
            }),
            (_, Seed::Asking { again: true, .. }) => Some(InPlace {
                said: Said::of(UiText::IdentityAddWaitsSeed),
                try_again: Some(TryAgainControl {
                    text: UiText::TryAgain,
                    enabled: false,
                    progress: true,
                }),
            }),
            _ => None,
        };
        let create = in_place.is_none().then(|| match self.seed {
            Seed::Asking { .. } => CreateControl {
                text: UiText::CreateIdentity,
                name: Some(Said::of(UiText::IdentityAddChecking)),
                inert: true,
            },
            _ if self.running => CreateControl {
                text: UiText::CreateIdentity,
                name: Some(self.named(UiText::IdentityCreating)),
                inert: true,
            },
            // §6.2, "A photo still being prepared": inert with no bound,
            // until the preparation ends in any of its three ways.
            _ if matches!(self.photo, FormPhoto::Preparing { .. }) => CreateControl {
                text: UiText::CreateIdentity,
                name: Some(Said::of(UiText::IdentityAddPhotoPreparing)),
                inert: true,
            },
            _ => CreateControl {
                text: UiText::CreateIdentity,
                name: None,
                inert: false,
            },
        });
        AddFormView {
            title: UiText::AddIdentityTitle,
            back: match self.from {
                AddFrom::Identities => UiText::BackToIdentities,
                AddFrom::Card => UiText::BackToCard,
            },
            note: UiText::IdentityNewNote,
            fields_inert: self.running,
            photo: self.photo.held().map(|held| held.shown.clone()),
            photo_line: match self.photo {
                FormPhoto::Preparing { .. } => Some(UiText::CardPhotoPreparing),
                FormPhoto::Unusable { .. } => Some(UiText::PhotoUnusable),
                FormPhoto::None | FormPhoto::Prepared { .. } => None,
            },
            name_problem: self.problems.0,
            surname_problem: self.problems.1,
            discard: self.asking.then_some(UiText::CardDiscardChanges),
            line_above,
            create,
            in_place,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::identities::{HeldIdentity, Identities, IdentityFocus, IdentityState};

    fn key(tag: &str) -> IdentityKey {
        IdentityKey::new(format!("12D3KooWtest{tag}"))
    }

    fn focus(form: &AddForm) -> Option<AddFocus> {
        form.focus_request().map(|(_, f)| f)
    }

    fn seq(form: &AddForm) -> Option<u64> {
        form.focus_request().map(|(s, _)| s)
    }

    fn ada() -> AddValues {
        AddValues {
            name: "Ada".to_owned(),
            surname: "Lovelace".to_owned(),
            photo: false,
        }
    }

    /// A form that offers Create, holding Ada Lovelace.
    fn ready() -> AddForm {
        let mut form = AddForm::open(AddFrom::Identities, true, 0);
        assert!(form.edit(ada()));
        form
    }

    /// A form whose seed's first ask ended unanswered.
    fn unanswered() -> AddForm {
        let mut form = AddForm::open(AddFrom::Identities, false, 0);
        form.seed_told(false);
        form
    }

    fn ended(form: &mut AddForm, ending: AddEnding) {
        assert!(form.create(), "Create runs");
        assert_eq!(form.ended(ending), None, "the form stays");
    }

    /// F5: the add form opens on its Name field, under its title and
    /// above its note, with Create offered once a seed was answered in
    /// this run (identities §6.2, "The form").
    #[test]
    fn the_form_opens_on_the_name_field() {
        let form = AddForm::open(AddFrom::Identities, true, 0);
        assert_eq!(focus(&form), Some(AddFocus::Name));
        let view = form.view();
        assert_eq!(view.title, UiText::AddIdentityTitle);
        assert_eq!(view.note, UiText::IdentityNewNote);
        assert!(!view.fields_inert);
        assert_eq!(view.line_above, None);
        assert_eq!(view.in_place, None);
        assert_eq!(
            view.create,
            Some(CreateControl {
                text: UiText::CreateIdentity,
                name: None,
                inert: false,
            })
        );
        assert!(!form.asks_seed());
        let asking = AddForm::open(AddFrom::Identities, false, 0);
        assert_eq!(focus(&asking), Some(AddFocus::Name), "whether or not");
    }

    /// Identities §6.2, "The form asks": with no seed answered in this
    /// run the form asks one; Create shows, inert, read
    /// `IdentityAddChecking`, whose progress the view times (cards §7.2).
    /// Mutation: Create let through while the seed is asked.
    #[test]
    fn create_is_inert_and_reads_checking_while_the_seed_is_asked() {
        let mut form = AddForm::open(AddFrom::Identities, false, 0);
        assert!(form.edit(ada()));
        assert!(form.asks_seed());
        let at_once = form.view().create.expect("Create shows");
        assert!(at_once.inert);
        assert_eq!(
            at_once.name.map(|s| s.text),
            Some(UiText::IdentityAddChecking)
        );
        assert!(!form.create(), "choosing it does nothing");
        assert!(!form.running());
    }

    /// F25's first case: the seed not answered, `IdentityAddWaitsSeed`
    /// and Try again stand in Create's place, and focus moves to the line
    /// only when it was on the inert Create. Mutation: focus always
    /// moved.
    #[test]
    fn an_unanswered_seed_puts_the_line_and_try_again_in_creates_place() {
        let mut on_create = AddForm::open(AddFrom::Identities, false, 0);
        on_create.focused(AddFocus::Create);
        on_create.seed_told(false);
        let view = on_create.view();
        assert_eq!(view.create, None);
        let in_place = view.in_place.expect("in Create's place");
        assert_eq!(in_place.said.text, UiText::IdentityAddWaitsSeed);
        assert_eq!(
            in_place.try_again,
            Some(TryAgainControl {
                text: UiText::TryAgain,
                enabled: true,
                progress: false,
            })
        );
        assert_eq!(focus(&on_create), Some(AddFocus::InPlace));
        assert!(!on_create.create());
        assert!(on_create.edit(ada()), "the fields take input throughout");

        let mut on_name = AddForm::open(AddFrom::Identities, false, 0);
        let before = seq(&on_name);
        on_name.focused(AddFocus::Name);
        on_name.seed_told(false);
        assert_eq!(seq(&on_name), before, "focus stays where it was");
    }

    /// F27: Try again asks the seed again, inert with its progress while
    /// it asks, focus staying on it; unanswered again, it is enabled
    /// again and focus still stays. Mutation: Try again taken while it
    /// asks.
    #[test]
    fn try_again_keeps_focus_and_is_inert_while_it_asks() {
        let mut form = unanswered();
        form.focused(AddFocus::TryAgain);
        let before = seq(&form);
        assert!(form.try_again());
        assert!(form.asks_seed());
        let again = form.view().in_place.expect("the line stays");
        assert_eq!(again.said.text, UiText::IdentityAddWaitsSeed);
        assert_eq!(
            again.try_again,
            Some(TryAgainControl {
                text: UiText::TryAgain,
                enabled: false,
                progress: true,
            })
        );
        assert!(!form.try_again(), "inert while it asks");
        assert_eq!(seq(&form), before);

        form.seed_told(false);
        assert_eq!(
            form.view()
                .in_place
                .and_then(|p| p.try_again)
                .map(|t| t.enabled),
            Some(true)
        );
        assert_eq!(seq(&form), before, "still on Try again");
    }

    /// F25's second case: a seed answered while the line shows -- on
    /// this form's Try again or on another connection -- puts Create in
    /// its place, and focus moves to Create only from the line or Try
    /// again; the first ask's answer moves nothing. The model announces
    /// nothing: it has no announcement to give. Mutation: focus moved to
    /// Create whatever it was on.
    #[test]
    fn a_seed_answered_while_the_line_shows_brings_create_back() {
        let mut elsewhere = unanswered();
        elsewhere.focused(AddFocus::InPlace);
        elsewhere.seed_told(true);
        let view = elsewhere.view();
        assert_eq!(view.in_place, None);
        assert!(view.create.is_some_and(|c| !c.inert));
        assert_eq!(focus(&elsewhere), Some(AddFocus::Create));

        let mut retried = unanswered();
        retried.focused(AddFocus::TryAgain);
        assert!(retried.try_again());
        retried.seed_told(true);
        assert_eq!(focus(&retried), Some(AddFocus::Create));

        let mut on_name = unanswered();
        on_name.focused(AddFocus::Name);
        let before = seq(&on_name);
        on_name.seed_told(true);
        assert_eq!(seq(&on_name), before, "focus stays where it was");
        assert!(on_name.create(), "Create offered");

        let mut first = AddForm::open(AddFrom::Identities, false, 0);
        first.focused(AddFocus::Create);
        let before = seq(&first);
        first.seed_told(true);
        assert_eq!(seq(&first), before, "no line showed");
    }

    /// Identities §6.2 step 1: Create runs once, read `IdentityCreating`
    /// (the view's progress in itself), the fields inert, and Back and Escape
    /// do nothing while it runs. Mutation: leaving while it runs.
    #[test]
    fn create_runs_once_and_back_and_escape_do_nothing_while_it_runs() {
        let mut form = ready();
        assert!(form.create());
        assert!(!form.create(), "once");
        assert!(form.running());
        assert_eq!(form.leave(), Leave::Inert);
        assert!(!form.edit(AddValues::default()), "no input");
        let view = form.view();
        assert!(view.fields_inert);
        let create = view.create.expect("Create shows");
        assert!(create.inert);
        let name = create.name.expect("its accessible name");
        assert_eq!(name.text, UiText::IdentityCreating);
        assert_eq!(name.values, [("name", isolated("Ada Lovelace"))]);
    }

    /// F7, F8 and F24: each ending other than Done keeps the form, its
    /// values kept, and shows its own line -- above Create for refused,
    /// unknown and not finished, in Create's place at the limit and with
    /// the key gone -- which takes focus.
    #[test]
    fn each_ending_shows_its_own_line_and_takes_focus_there() {
        for (ending, above, place) in [
            (AddEnding::Failed, Some(UiText::IdentityAddFailed), None),
            (AddEnding::Unknown, Some(UiText::IdentityAddUnknown), None),
            (
                AddEnding::NotFinished,
                Some(UiText::IdentityAddNotFinished),
                None,
            ),
            (AddEnding::Limit, None, Some(UiText::IdentityLimit)),
            (AddEnding::KeyGone, None, Some(UiText::IdentityAddKeyGone)),
        ] {
            let mut form = ready();
            ended(&mut form, ending.clone());
            let view = form.view();
            assert_eq!(view.line_above.map(|s| s.text), above, "{ending:?}");
            assert_eq!(view.in_place.map(|p| p.said.text), place, "{ending:?}");
            assert_eq!(
                focus(&form),
                Some(if above.is_some() {
                    AddFocus::LineAbove
                } else {
                    AddFocus::InPlace
                }),
                "{ending:?}"
            );
            assert_eq!(form.values(), &ada(), "{ending:?}: kept");
            assert!(!form.closed());
        }
    }

    /// Identities §6.2, "The outcome is unknown": `IdentityAddUnknown`
    /// naming the identity, the form open and Create offered again --
    /// never `IdentityAddFailed`, never Done. Mutation: Unknown shown as
    /// Failed.
    #[test]
    fn an_unknown_outcome_is_never_shown_as_failed_or_as_done() {
        let mut form = ready();
        ended(&mut form, AddEnding::Unknown);
        let line = form.view().line_above.expect("a line");
        assert_eq!(line.text, UiText::IdentityAddUnknown);
        assert_ne!(line.text, UiText::IdentityAddFailed);
        assert_eq!(line.values, [("name", isolated("Ada Lovelace"))]);
        assert!(!form.closed(), "not Done");
        assert!(form.create(), "Create tries again");
    }

    /// Identities §6.2: at the limit and with the key gone no Create on
    /// the form can succeed, so none is offered and choosing where it
    /// stood does nothing; `IdentityAddKeyGone` names the identity.
    #[test]
    fn key_gone_and_the_limit_take_creates_place_and_offer_no_create() {
        for ending in [AddEnding::Limit, AddEnding::KeyGone] {
            let mut form = ready();
            ended(&mut form, ending.clone());
            let view = form.view();
            assert_eq!(view.create, None, "{ending:?}");
            let place = view.in_place.expect("in Create's place");
            assert_eq!(place.try_again, None, "{ending:?}");
            if ending == AddEnding::KeyGone {
                assert_eq!(place.said.values, [("name", isolated("Ada Lovelace"))]);
            }
            assert!(!form.create(), "{ending:?}");
        }
    }

    /// Identities §6.2, "Leaving asks first", and F26: only unsaved
    /// changes decide whether `CardDiscardChanges` opens, whatever line
    /// shows; it never opens at the limit, with the key gone or while
    /// Create runs. Mutation: asked whenever a line shows.
    #[test]
    fn leaving_asks_only_with_unsaved_changes_and_never_at_the_limit_key_gone_or_while_running() {
        let blank = AddForm::open(AddFrom::Identities, true, 0);
        assert_eq!(blank.leave(), Leave::Go);
        for values in [
            ada(),
            AddValues {
                surname: "L".to_owned(),
                ..AddValues::default()
            },
            AddValues {
                photo: true,
                ..AddValues::default()
            },
        ] {
            let mut form = AddForm::open(AddFrom::Identities, true, 0);
            assert!(form.edit(values));
            assert_eq!(form.leave(), Leave::Ask);
        }
        for ending in [
            AddEnding::Failed,
            AddEnding::Unknown,
            AddEnding::NotFinished,
        ] {
            let mut changed = ready();
            ended(&mut changed, ending.clone());
            assert_eq!(changed.leave(), Leave::Ask, "{ending:?}");
            let mut unchanged = AddForm::open(AddFrom::Identities, true, 0);
            ended(&mut unchanged, ending.clone());
            assert_eq!(unchanged.leave(), Leave::Go, "{ending:?}: a line alone");
        }
        for ending in [AddEnding::Limit, AddEnding::KeyGone] {
            let mut form = ready();
            ended(&mut form, ending.clone());
            assert_eq!(form.leave(), Leave::Go, "{ending:?}");
        }
        let mut waits = unanswered();
        assert!(waits.edit(ada()));
        assert_eq!(
            waits.leave(),
            Leave::Ask,
            "the seed's line alone decides nothing"
        );
        let mut running = ready();
        assert!(running.create());
        assert_eq!(running.leave(), Leave::Inert);
    }

    /// F6, identities §6.2 step 4: Done closes the form, names the new
    /// row -- which Your identities opens on -- and gives
    /// `ConfirmIdentityAdded` once; with the card not saved there is no
    /// snackbar, the row is marked (F9) and the form's values are kept
    /// for its page. Mutation: a second ending answered again.
    #[test]
    fn done_names_the_new_row_and_announces_once() {
        let held = |tag: &str| HeldIdentity {
            key: key(tag),
            card_name: None,
            card_saved: false,
            alias: format!("alias-{tag}"),
            state: IdentityState::Ready,
            is_first: tag == "a",
            is_default: tag == "a",
            unread: 0,
            not_sent: false,
            key_problem: None,
        };
        let mut ids = Identities::new();
        ids.held_changed(vec![held("a"), held("n")]).expect("held");
        ids.start(None);

        let mut form = ready();
        assert!(form.create());
        let done = form
            .ended(AddEnding::Done {
                key: key("n"),
                card_saved: true,
            })
            .expect("Done");
        assert_eq!(done.key, key("n"));
        let snackbar = done.snackbar.expect("announced");
        assert_eq!(snackbar.text, UiText::ConfirmIdentityAdded);
        assert_eq!(snackbar.values, [("name", isolated("Ada Lovelace"))]);
        assert_eq!(done.kept, None);
        assert!(form.closed());
        assert_eq!(
            form.ended(AddEnding::Done {
                key: key("n"),
                card_saved: true,
            }),
            None,
            "once"
        );
        assert!(!form.create(), "closed");
        ids.added(&done.key, done.kept.clone());
        assert_eq!(
            ids.focus_request().map(|(_, f)| f),
            Some(IdentityFocus::Row)
        );
        assert_eq!(ids.focus_row(), Some(&key("n")));

        let mut unsaved = ready();
        assert!(unsaved.create());
        let done = unsaved
            .ended(AddEnding::Done {
                key: key("n"),
                card_saved: false,
            })
            .expect("Done");
        assert_eq!(done.snackbar, None);
        assert_eq!(done.kept, Some(ada()));
        ids.added(&done.key, done.kept.clone());
        let page = ids.your_identities().expect("the list");
        let row = page.rows.iter().find(|r| r.key == key("n")).expect("row");
        assert_eq!(row.card_not_saved, Some(UiText::IdentityCardNotSaved));
        assert_eq!(row.name, "alias-n");
    }

    /// Identities §6.2, "A back arrow names where it leads": the list's
    /// form returns to the list, the card editor's to the card.
    #[test]
    fn the_back_arrow_names_where_it_leads() {
        assert_eq!(
            AddForm::open(AddFrom::Identities, true, 0).view().back,
            UiText::BackToIdentities
        );
        assert_eq!(
            AddForm::open(AddFrom::Card, true, 0).view().back,
            UiText::BackToCard
        );
    }

    fn photo(side: u32) -> Photo {
        Photo {
            width: side,
            height: side,
            rgba: vec![0; 4],
        }
    }

    /// Cards §5.2's input rules, on the form as on any card: an empty
    /// name, or a family name the card refuses, says why under its field,
    /// takes focus there and starts nothing; the field's change clears
    /// it, and a valid form's Create runs. While the photo is still being
    /// prepared Create starts nothing either, so no chosen photo is left
    /// behind. Mutation: the check skipped -- an empty name runs.
    #[test]
    fn a_create_refused_by_the_input_rules_names_the_field_and_starts_nothing() {
        let mut form = AddForm::open(AddFrom::Identities, true, 0);
        assert!(!form.create_checked(), "an empty name");
        assert!(!form.running());
        assert_eq!(form.view().name_problem, Some(UiText::CardNameNeeded));
        assert_eq!(focus(&form), Some(AddFocus::Name));

        assert!(form.edit(AddValues {
            name: "Ada".to_owned(),
            surname: "Love\u{2028}lace".to_owned(),
            photo: false,
        }));
        assert_eq!(form.view().name_problem, None, "its field changed");
        assert!(!form.create_checked(), "a family name refused");
        let view = form.view();
        assert_eq!(view.name_problem, None);
        assert_eq!(view.surname_problem, Some(UiText::CardNameBadCharacters));
        assert_eq!(focus(&form), Some(AddFocus::Surname));

        assert!(form.edit(ada()));
        let seq = form.photo_chosen().expect("a choice");
        assert!(!form.create_checked(), "the photo is being prepared");
        assert!(!form.running());
        form.photo_prepared(seq, None);
        assert!(form.create_checked(), "a valid form");
        assert!(form.running());
        assert_eq!(
            form.card(),
            ("Ada".to_owned(), Some("Lovelace".to_owned()), None)
        );
    }

    /// The form's photo (cards §5.2's editor): a choice shows
    /// `CardPhotoPreparing` until its answer; prepared, the photo shows
    /// and a Create carries its bytes; a file a card cannot carry shows
    /// `PhotoUnusable` and leaves the form as it was before it, the
    /// photo prepared earlier shown and carried; an answer for a choice
    /// a later one replaced, or after a removal, changes nothing. A photo
    /// is an unsaved change. Mutation: the answer taken whatever its
    /// number.
    #[test]
    fn a_photo_answer_for_a_replaced_choice_changes_nothing() {
        let mut form = AddForm::open(AddFrom::Identities, true, 0);
        let first = form.photo_chosen().expect("a choice");
        assert_eq!(form.view().photo_line, Some(UiText::CardPhotoPreparing));
        assert!(form.values().changed(), "a photo is a change");
        let second = form.photo_chosen().expect("another");
        form.photo_prepared(first, Some((vec![1], photo(1))));
        assert_eq!(form.view().photo, None, "the replaced choice's answer");
        form.photo_prepared(second, Some((vec![2], photo(2))));
        let view = form.view();
        assert_eq!(view.photo, Some(photo(2)));
        assert_eq!(view.photo_line, None);
        assert_eq!(form.card().2, Some(vec![2]));

        let third = form.photo_chosen().expect("a third");
        assert_eq!(form.view().photo, Some(photo(2)), "shown while prepared");
        form.photo_prepared(third, None);
        assert_eq!(form.view().photo_line, Some(UiText::PhotoUnusable));
        assert_eq!(form.view().photo, Some(photo(2)), "as before that picture");
        assert_eq!(form.card().2, Some(vec![2]));
        assert!(form.values().changed(), "the earlier photo still held");

        let fourth = form.photo_chosen().expect("a fourth");
        assert!(form.photo_removed());
        form.photo_prepared(fourth, Some((vec![4], photo(4))));
        assert_eq!(form.view().photo, None, "removed before its answer");
    }

    /// Cards §5.2's photo step and identities §6.2, "the form is as it
    /// was before that picture": a second picture chosen over a prepared
    /// one shows the first under its progress, with Change photo and
    /// Remove photo (`photo` drawn), and found unusable leaves the first
    /// shown, carried by Create and counted a change. Mutation: the
    /// first dropped at the second choice.
    #[test]
    fn a_picture_found_unusable_over_a_prepared_photo_keeps_that_photo() {
        let mut form = ready();
        let first = form.photo_chosen().expect("a first picture");
        form.photo_prepared(first, Some((vec![1], photo(1))));
        let second = form.photo_chosen().expect("a second picture");
        let view = form.view();
        assert_eq!(view.photo, Some(photo(1)), "the buttons as before");
        assert_eq!(view.photo_line, Some(UiText::CardPhotoPreparing));
        form.photo_prepared(second, None);
        let view = form.view();
        assert_eq!(view.photo, Some(photo(1)));
        assert_eq!(view.photo_line, Some(UiText::PhotoUnusable));
        assert_eq!(form.card().2, Some(vec![1]));
        assert!(form.values().photo);
        assert!(form.create_checked(), "Create carries the first");
    }

    /// Cards §5.2, "Remove photo cancels the preparation": Remove photo
    /// while a second picture is prepared over a first drops both -- no
    /// photo, none carried, no change left -- and the second's later
    /// answer changes nothing. Mutation: the first kept on a removal.
    #[test]
    fn remove_photo_while_a_second_picture_is_prepared_cancels_it() {
        let mut form = AddForm::open(AddFrom::Identities, true, 0);
        let first = form.photo_chosen().expect("a first picture");
        form.photo_prepared(first, Some((vec![1], photo(1))));
        let second = form.photo_chosen().expect("a second picture");
        assert!(form.photo_removed());
        let view = form.view();
        assert_eq!(view.photo, None);
        assert_eq!(view.photo_line, None);
        assert_eq!(form.card().2, None);
        assert!(!form.values().changed());
        form.photo_prepared(second, Some((vec![2], photo(2))));
        assert_eq!(form.view().photo, None, "its answer changes nothing");
        assert_eq!(form.card().2, None);
        assert!(form.view().create.is_some_and(|c| !c.inert));
    }

    /// A form numbers its photo choices after the number it was opened
    /// after, so an answer numbered for an earlier form's choice --
    /// whose first choice was 1 -- is not this form's. Mutation: each
    /// form numbering from one.
    #[test]
    fn a_form_numbers_its_photo_choices_after_the_number_it_opened_after() {
        let mut form = AddForm::open(AddFrom::Identities, true, 7);
        let chosen = form.photo_chosen().expect("a choice");
        assert_eq!(chosen, 8);
        form.photo_prepared(1, Some((vec![1], photo(1))));
        assert_eq!(form.view().photo, None, "an earlier form's answer");
        assert_eq!(form.view().photo_line, Some(UiText::CardPhotoPreparing));
        form.photo_prepared(chosen, Some((vec![8], photo(8))));
        assert_eq!(form.view().photo, Some(photo(8)));
    }

    /// Identities §6.2, "A photo still being prepared", and F32
    /// (acceptance 11e as the form holds it): while the form's photo is
    /// prepared Create shows, inert, read `IdentityAddPhotoPreparing`,
    /// with no time bound; choosing it starts nothing and moves no focus.
    /// Each of the three ends -- prepared, unusable, Remove photo -- lets
    /// Create run again; a second picture keeps it inert until it is
    /// ready. With the seed also asked Create reads `IdentityAddChecking`
    /// first and `IdentityAddPhotoPreparing` once a seed is answered; an
    /// unanswered seed puts `IdentityAddWaitsSeed` in its place whatever
    /// the photo does. Mutations: the name not given while preparing;
    /// Create let through while preparing; focus moved to Create.
    #[test]
    fn create_waits_for_the_photo_being_prepared_named_and_unbounded() {
        type End = fn(&mut AddForm, u64);
        let preparing = Some(CreateControl {
            text: UiText::CreateIdentity,
            name: Some(Said::of(UiText::IdentityAddPhotoPreparing)),
            inert: true,
        });
        let takes_input = Some(CreateControl {
            text: UiText::CreateIdentity,
            name: None,
            inert: false,
        });
        let ends: [(&str, End); 3] = [
            ("prepared", |f, s| {
                f.photo_prepared(s, Some((vec![1], photo(1))));
            }),
            ("unusable", |f, s| f.photo_prepared(s, None)),
            ("removed", |f, _| assert!(f.photo_removed())),
        ];
        for (end, finish) in ends {
            let mut form = ready();
            form.focused(AddFocus::Create);
            let asked = form.focus_request();
            let seq = form.photo_chosen().expect("a choice");
            assert_eq!(form.view().create, preparing, "{end}");
            // No bound: an hour on, it still waits.
            assert!(!form.create_checked(), "{end}: choosing it");
            assert!(!form.running(), "{end}");
            assert_eq!(form.focus_request(), asked, "{end}: F32");
            finish(&mut form, seq);
            assert_eq!(form.view().create, takes_input, "{end}");
            assert_eq!(form.focus_request(), asked, "{end}: F32 after");
            assert!(form.create_checked(), "{end}: Create runs then");
        }

        let mut two = ready();
        let first = two.photo_chosen().expect("a first picture");
        let second = two.photo_chosen().expect("a second picture");
        two.photo_prepared(first, Some((vec![1], photo(1))));
        assert_eq!(two.view().create, preparing, "the last chosen waits");
        assert!(!two.create_checked());
        two.photo_prepared(second, Some((vec![2], photo(2))));
        assert_eq!(two.view().create, takes_input);

        let mut held = AddForm::open(AddFrom::Identities, false, 0);
        assert!(held.edit(ada()));
        let seq = held.photo_chosen().expect("a choice");
        let name = |f: &AddForm| f.view().create.and_then(|c| c.name).map(|n| n.text);
        assert_eq!(name(&held), Some(UiText::IdentityAddChecking));
        held.seed_told(true);
        assert_eq!(name(&held), Some(UiText::IdentityAddPhotoPreparing));
        held.photo_prepared(seq, None);
        assert_eq!(name(&held), None);

        let mut unanswered = AddForm::open(AddFrom::Identities, false, 0);
        let _seq = unanswered.photo_chosen().expect("a choice");
        unanswered.seed_told(false);
        let view = unanswered.view();
        assert_eq!(view.create, None);
        assert_eq!(
            view.in_place.map(|p| p.said.text),
            Some(UiText::IdentityAddWaitsSeed)
        );
    }

    /// Identities §6.2, "Leaving asks first", as the form holds it: a
    /// leaving that asks shows `CardDiscardChanges` until it is answered;
    /// Continue editing keeps the form, Close without saving leaves it,
    /// and an answer with nothing asked does nothing. Mutation: the
    /// question not held.
    #[test]
    fn a_leaving_that_asks_holds_the_question_until_it_is_answered() {
        let mut form = ready();
        assert_eq!(form.ask_leave(), Leave::Ask);
        assert_eq!(form.view().discard, Some(UiText::CardDiscardChanges));
        assert!(!form.discard_answered(false), "Continue editing");
        assert_eq!(form.view().discard, None);
        assert!(!form.discard_answered(true), "nothing asked now");
        assert_eq!(form.ask_leave(), Leave::Ask);
        assert!(form.discard_answered(true), "Close without saving");

        let mut empty = AddForm::open(AddFrom::Card, true, 0);
        assert_eq!(empty.ask_leave(), Leave::Go);
        assert_eq!(empty.view().discard, None);
        assert_eq!(empty.from(), AddFrom::Card);
    }

    /// §6.2, "When the network service stops or starts under the form",
    /// no Create chosen: a stop is a seed not answered, from Create
    /// offered or inert alike, focus moving to the line from Create only
    /// (F25); the fields, the photo and the values stay. Mutations run,
    /// each failing it: `service_stopped` ignoring an answered seed --
    /// the in-place assert fails; the focus request made from any
    /// control -- the Name-focus assert fails; the form dropped -- the
    /// values assert fails.
    #[test]
    fn a_stop_with_no_create_chosen_is_a_seed_not_answered() {
        for seeded in [true, false] {
            let mut form = AddForm::open(AddFrom::Identities, seeded, 0);
            assert!(form.edit(ada()));
            form.focused(AddFocus::Create);
            form.service_stopped();
            let view = form.view();
            assert_eq!(view.create, None, "seeded {seeded}");
            assert_eq!(
                view.in_place
                    .map(|p| (p.said.text, p.try_again.map(|t| t.enabled))),
                Some((UiText::IdentityAddWaitsSeed, Some(true))),
                "seeded {seeded}"
            );
            assert_eq!(focus(&form), Some(AddFocus::InPlace), "seeded {seeded}");
            assert_eq!(form.values(), &ada());
        }
        let mut elsewhere = AddForm::open(AddFrom::Identities, true, 0);
        let before = seq(&elsewhere);
        elsewhere.focused(AddFocus::Name);
        elsewhere.service_stopped();
        assert_eq!(seq(&elsewhere), before, "focus stays off Create");
        assert!(elsewhere.view().in_place.is_some());
    }

    /// A Try again being answered when the service stops is the line
    /// again with focus staying on Try again (F27). Mutation: focus asked
    /// from Try again -- the seq assert fails.
    #[test]
    fn a_stop_during_try_again_leaves_focus_on_it() {
        let mut form = unanswered();
        form.focused(AddFocus::TryAgain);
        assert!(form.try_again());
        let before = seq(&form);
        form.service_stopped();
        assert_eq!(seq(&form), before);
        assert!(
            form.view()
                .in_place
                .is_some_and(|p| p.try_again.is_some_and(|t| t.enabled)),
            "Try again is enabled again"
        );
    }

    /// The start asks the seed once, only while the line shows, with Try
    /// again inert and showing progress; a form keyed by a Create, whose
    /// seed stays answered through the stop, shows no line and is not
    /// asked. A seed answered puts Create back with focus (F25), one not
    /// answered leaves the line and a second start-ask is not made
    /// without another start. Mutations run, each failing it:
    /// `service_stopped` dropping the answered seed of a keyed form (the
    /// `Seed::Answered if !self.keyed` arm) -- the keyed assert fails;
    /// asking while the seed is answered -- the first assert fails.
    #[test]
    fn a_start_asks_the_seed_once_only_while_the_line_shows() {
        let mut offered = ready();
        assert!(!offered.service_started(), "nothing shows the line");

        let mut form = ready();
        form.focused(AddFocus::Create);
        form.service_stopped();
        form.focused(AddFocus::TryAgain);
        assert!(form.service_started(), "one ask");
        assert!(!form.service_started(), "not twice for one start");
        assert!(form.asks_seed());
        let progress = form.view().in_place.and_then(|p| p.try_again);
        assert_eq!(
            progress.map(|t| (t.enabled, t.progress)),
            Some((false, true))
        );
        form.seed_told(true);
        assert_eq!(focus(&form), Some(AddFocus::Create));
        assert!(form.view().create.is_some_and(|c| !c.inert));

        let mut refused = ready();
        refused.service_stopped();
        assert!(refused.service_started());
        refused.seed_told(false);
        assert!(refused.view().in_place.is_some(), "the line is left");
        assert!(!refused.asks_seed());

        let mut keyed = ready();
        assert!(keyed.create());
        assert_eq!(keyed.ended(AddEnding::Failed), None);
        keyed.service_stopped();
        assert!(
            !keyed.service_started(),
            "a form holding a key asks no seed"
        );
        assert_eq!(keyed.view().in_place, None, "no line of the seed");
        assert!(keyed.view().line_above.is_some(), "its line stays");
    }

    /// A Create running at the stop ends unknown; one chosen while
    /// stopped ends refused with nothing created, and unknown again
    /// after an add that ended unknown. Mutations run, each failing it:
    /// `service_stopped` leaving the Create running -- the first assert
    /// fails; `create_unreached` not reading `unknown` -- the last fails.
    #[test]
    fn a_create_at_a_stop_ends_unknown_and_one_while_stopped_is_refused() {
        let mut form = ready();
        assert!(form.create());
        form.service_stopped();
        assert!(!form.running());
        assert_eq!(
            form.view().line_above.map(|s| s.text),
            Some(UiText::IdentityAddUnknown)
        );

        assert!(form.create_unreached(), "Create chosen while stopped");
        assert_eq!(
            form.view().line_above.map(|s| s.text),
            Some(UiText::IdentityAddUnknown),
            "unknown again"
        );

        let mut fresh = ready();
        assert!(fresh.create_unreached());
        assert_eq!(
            fresh.view().line_above.map(|s| s.text),
            Some(UiText::IdentityAddFailed)
        );
        assert!(fresh.keyed());
        assert!(!fresh.running());
    }

    /// A Create no facade took ran no add: the form is not running, as
    /// before the press -- keyed or not as it was -- so a stop ends
    /// nothing unknown and Create is offered again; one that ran is
    /// ended by the stop as before. Mutations: `create_unsent` leaving
    /// the form running -- the first assert fails and the stop ends it
    /// unknown; leaving it keyed -- the keyed assert fails.
    #[test]
    fn a_create_no_facade_took_is_not_running_and_ends_nothing() {
        let mut form = ready();
        assert!(form.create());
        form.create_unsent();
        assert!(!form.running());
        assert!(!form.keyed(), "no key was made for it");
        form.service_stopped();
        assert_eq!(form.view().line_above, None, "no add ended unknown");
        assert!(form.view().in_place.is_some(), "the seed is asked again");

        // A form keyed by an earlier Create stays keyed.
        let mut earlier = ready();
        assert!(earlier.create());
        assert_eq!(earlier.ended(AddEnding::Failed), None);
        assert!(earlier.create());
        earlier.create_unsent();
        assert!(earlier.keyed());
        assert!(!earlier.running());
    }

    /// A Create the roster refused for the seed began no add: the form is
    /// not running, Create waits for the seed (inert until `Offered`) or
    /// Try again takes its place, and leaving is not inert. Mutations:
    /// `create_refused_for_seed` leaving the form running -- the first
    /// `running` assert fails; leaving the seed answered -- `asks_seed`
    /// fails first.
    #[test]
    fn a_create_told_the_seed_is_not_answered_is_not_running_and_waits_for_it() {
        let mut waits = ready();
        assert!(waits.create());
        waits.create_refused_for_seed(true);
        assert!(!waits.running());
        assert!(waits.asks_seed());
        assert!(waits.view().create.is_some_and(|c| c.inert));
        assert!(!waits.create(), "inert until Offered");
        assert_ne!(waits.leave(), Leave::Inert);
        waits.seed_told(true);
        assert!(waits.create(), "offered again");

        let mut none = ready();
        assert!(none.create());
        none.create_refused_for_seed(false);
        assert!(!none.running());
        assert!(!none.keyed(), "no key was made for it");
        assert!(none.view().create.is_none());
        assert!(none.view().in_place.is_some_and(|p| p.try_again.is_some()));
        assert!(none.try_again(), "Try again asks the seed");
        none.seed_told(true);
        assert!(none.create());

        let mut keyed = ready();
        assert!(keyed.create());
        assert_eq!(keyed.ended(AddEnding::Failed), None);
        assert!(keyed.create());
        keyed.create_refused_for_seed(true);
        assert!(keyed.keyed(), "keyed by the earlier Create as before");
        let mut idle = ready();
        idle.create_refused_for_seed(true);
        assert!(!idle.asks_seed(), "nothing running: nothing changes");
    }

    /// A form keyed by an earlier Create whose next Create the roster
    /// refused for the seed holds an ask the stop ends: the line and Try
    /// again show, and a start asks the seed again. Mutation:
    /// `service_stopped` returning early on `keyed` -- the `!asks_seed`
    /// assert fails first.
    #[test]
    fn a_stop_ends_the_ask_a_refused_create_left_on_a_keyed_form() {
        let mut form = ready();
        assert!(form.create());
        assert_eq!(form.ended(AddEnding::Failed), None);
        assert!(form.create());
        form.create_refused_for_seed(true);
        assert!(form.keyed());
        assert!(form.asks_seed());
        form.service_stopped();
        assert!(!form.asks_seed());
        assert!(form.view().in_place.is_some_and(|p| p.try_again.is_some()));
        assert!(form.view().create.is_none());
        assert!(form.service_started(), "a start asks the seed again");
    }

    /// The photo being prepared is the one a choice numbered: a root
    /// that handed its preparation back asks before it sends it again.
    /// Mutation: `photo_waits` ignoring the number -- the replaced
    /// choice's number answers true.
    #[test]
    fn photo_waits_names_the_choice_being_prepared() {
        let mut form = ready();
        assert!(!form.photo_waits(1), "no photo");
        let first = form.photo_chosen().expect("chosen");
        let second = form.photo_chosen().expect("chosen again");
        assert!(!form.photo_waits(first), "replaced");
        assert!(form.photo_waits(second));
        form.photo_prepared(second, None);
        assert!(!form.photo_waits(second), "no longer prepared");
    }
}
