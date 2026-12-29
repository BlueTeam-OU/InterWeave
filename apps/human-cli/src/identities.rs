// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! `identities create` and `identities remove` (plan §30 step 1's command
//! half; ADR-0061 decision 7; `design/2026-11-04-identities.md` §6.2 and
//! §7): the add form's engine (`interweave_human_transport_client::FormAdd`)
//! and Remove's (`begin_remove`), driven as the desktop's roster drives
//! them (`crates/human/app-core/src/roster.rs`'s `add`, `poll_adding`,
//! `ended`, `remove` and `poll_removal`), to their end in one run.
//!
//! A call an engine makes is polled with this run's clock and never
//! awaited, so it ends within the engine's own wait ([`ADD_WAIT_MS`] a
//! call) (`a_daemon_that_never_answers_ends_each_step_within_its_wait`).
//! Two calls this module makes itself, outside the engines, are awaited:
//! create's reachability probe, once a seed went unanswered, and
//! remove's admin open and list, which read the default. Each is awaited
//! through [`within`], its own [`ADD_WAIT_MS`] deadline by the same clock
//! (`a_call_outside_the_engines_ends_within_its_wait`). So a run waits
//! a bounded number of those waits.

use std::future::Future;
use std::sync::Arc;
use std::time::{Duration, Instant};

use interweave_human_store::identity_key::KeyCipher;
use interweave_human_store::{HumanStore, OwnCard, StorageHealth, StoreError};
use interweave_human_transport_client::{
    ADD_WAIT_MS, AddOutcome, AssertingBinding, FirstSeed, FormAdd, IdentityRows, Local,
    PendingAddStore, RemoveEnd, SeedAsk, Settle, Settled, Stopped, begin_remove,
};
use interweave_local_client_api::AdminCapability;
use interweave_local_client_api::AdminPort as _;
use interweave_transport_api::{EndpointId, TransportError};
use serde_json::json;

use crate::output;
use crate::startup::CLIENT_KIND;
use crate::{Failure, Outcome};

/// How long a run pauses between two polls of a call on its way.
const POLL: Duration = Duration::from_millis(20);

/// The clock the engines' calls are polled with, and the pause between
/// two polls: the run's own, or a test's that moves on at each pause.
pub(crate) trait Clock {
    /// Milliseconds since some start, never going back.
    fn now(&self) -> u64;
    /// The pause before the next poll.
    fn pause(&self) -> impl Future<Output = ()>;
}

/// The run's clock: milliseconds since it was made, and a short sleep.
pub(crate) struct Monotonic(Instant);

impl Monotonic {
    pub(crate) fn new() -> Self {
        Self(Instant::now())
    }
}

impl Clock for Monotonic {
    fn now(&self) -> u64 {
        u64::try_from(self.0.elapsed().as_millis()).unwrap_or(u64::MAX)
    }

    fn pause(&self) -> impl Future<Output = ()> {
        tokio::time::sleep(POLL)
    }
}

/// Poll `step` at each pause until it gives an answer. It ends when
/// `step` does: each engine polled here ends every call it waits on once
/// [`ADD_WAIT_MS`] has passed by `clock`.
async fn until<T>(clock: &impl Clock, mut step: impl FnMut(u64) -> Option<T>) -> T {
    loop {
        if let Some(answer) = step(clock.now()) {
            return answer;
        }
        clock.pause().await;
    }
}

/// `answer` if it comes within [`ADD_WAIT_MS`] by `clock`, else `None`:
/// a call this module makes itself, outside the engines, waits no longer
/// than theirs do.
pub(crate) async fn within<T>(clock: &impl Clock, answer: impl Future<Output = T>) -> Option<T> {
    let mut answer = std::pin::pin!(answer);
    let since = clock.now();
    loop {
        tokio::select! {
            biased;
            value = &mut answer => return Some(value),
            () = clock.pause() => {}
        }
        if clock.now().saturating_sub(since) >= ADD_WAIT_MS {
            return None;
        }
    }
}

/// What `identities create` writes beside the record: the new identity's
/// own card, as the roster's `ended` writes it.
pub(crate) trait OwnCards {
    /// Write `card` at `at_ms` ([`HumanStore::set_own_card`]).
    ///
    /// # Errors
    /// The store's.
    fn set_own_card(&mut self, card: &OwnCard, at_ms: u64) -> Result<(), StoreError>;
}

impl OwnCards for HumanStore {
    fn set_own_card(&mut self, card: &OwnCard, at_ms: u64) -> Result<(), StoreError> {
        Self::set_own_card(self, card, at_ms)
    }
}

/// Settle every pending-add record the store holds, none excluded: the
/// command line holds no add form open while it settles. A record that
/// cannot be read starts no settle, as the roster's does not.
pub(crate) async fn settle<A, S>(
    binding: &Arc<A>,
    local: &mut Local<'_, S>,
    clock: &impl Clock,
) -> Vec<Settled>
where
    A: AssertingBinding,
    S: PendingAddStore + ?Sized,
{
    let Ok(mut settle) = Settle::of(binding, local, &[]) else {
        return Vec::new();
    };
    until(clock, |now| settle.poll(now, local)).await
}

/// The new identity's card, as the person typed it: its bounds checked
/// (`interweave_human_chat_protocol::check_draft`) and its photo prepared
/// before anything is made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NewCard {
    /// The name.
    pub(crate) name: String,
    /// The surname, if any.
    pub(crate) surname: Option<String>,
    /// The photo, re-encoded, if any.
    pub(crate) photo: Option<Vec<u8>>,
}

/// The card `identities create` makes, from what the command line gave:
/// the photo file read at most [`crate::cards::MAX_PHOTO_FILE`] and
/// re-encoded as the add form's is
/// (`interweave_human_app_core::card_photo::prepare_photo`), then the
/// whole draft held to a card's bounds (`a_card_outside_its_bounds_is_a_usage_error`).
/// `main` calls it before the lock, the store or any socket.
///
/// # Errors
/// [`Failure::Usage`] for a name, surname or photo outside a card's
/// bounds; [`Failure::Refused`] for a photo file that cannot be read or
/// used.
pub(crate) fn new_card(
    name: &str,
    surname: Option<&str>,
    photo: &crate::cli::PhotoArg,
) -> Result<NewCard, Failure> {
    let photo = match photo {
        crate::cli::PhotoArg::File(_) => {
            let interweave_human_ui_model::PhotoEdit::Chosen(bytes) = crate::cards::photo(photo)?
            else {
                return Err(Failure::Refused(
                    "the photo file could not be read".to_owned(),
                ));
            };
            let prepared =
                interweave_human_app_core::card_photo::prepare_photo(&bytes).map_err(|_| {
                    Failure::Refused(
                        "the photo file is not an image this client can put on a card".to_owned(),
                    )
                })?;
            Some(prepared.bytes)
        }
        crate::cli::PhotoArg::Keep | crate::cli::PhotoArg::Remove => None,
    };
    let draft = interweave_human_chat_protocol::CardDraft {
        name,
        surname,
        photo: photo.as_deref().map(|p| ("image/jpeg", p)),
    };
    interweave_human_chat_protocol::check_draft(draft).map_err(|_| {
        Failure::Usage(
            "the name, the surname or the photo is outside a card's bounds; nothing was made"
                .to_owned(),
        )
    })?;
    Ok(NewCard {
        name: name.to_owned(),
        surname: surname.map(str::to_owned),
        photo,
    })
}

/// How `identities create` ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum CreateEnding {
    /// The identity is made: its record deleted, and its card saved or
    /// not.
    Created {
        /// The new identity.
        endpoint: EndpointId,
        /// Whether its card was written.
        card_saved: bool,
    },
    /// The add was refused with nothing created.
    Failed,
    /// The add was refused at the profile's endpoint bound.
    Limit,
    /// The form's key was gone.
    KeyGone,
    /// The endpoint exists and its record could not be deleted: no
    /// identity yet.
    NotFinished(EndpointId),
    /// The outcome is not known: the key and the record are kept for a
    /// later settle.
    Unknown(EndpointId),
    /// No trust seed was answered in the run, so nothing was made; `true`
    /// when no daemon answered.
    NoSeed {
        /// No daemon answered.
        unreachable: bool,
    },
}

/// Create an identity with `card`: the settle, the first identity's seed,
/// the add form's Create to its end, the card on Created, the form left,
/// and the settle again (plan §30's notes of 2026-11-26 (iii) and
/// 2026-11-27). Before a seed is answered nothing is made: no key, no
/// record, no add (`no_seed_answered_makes_no_key_no_record_and_no_add`).
/// What the second settle finds of the form's id decides an ending the
/// Create left open: an identity it finds is created, its card written
/// then; one it discards, failed
/// (`a_settle_after_the_form_decides_an_unknown_ending`).
pub(crate) async fn create<A, S>(
    binding: &Arc<A>,
    first: &EndpointId,
    local: &mut Local<'_, S>,
    card: NewCard,
    wall_ms: u64,
    clock: &impl Clock,
) -> CreateEnding
where
    A: AssertingBinding,
    S: PendingAddStore + OwnCards + ?Sized,
{
    settle(binding, local, clock).await;
    let seed = FirstSeed::new(first.clone());
    let mut ask = SeedAsk::new(binding, &seed, clock.now());
    if !until(clock, |now| ask.poll(now)).await {
        // The seed's own call says only that it was not answered: whether a
        // daemon answers at all is asked once, on a connection of its own.
        let opened = within(clock, binding.admin([AdminCapability::Trust].into())).await;
        let unreachable = matches!(opened, None | Some(Err(TransportError::BackendUnavailable)));
        return CreateEnding::NoSeed { unreachable };
    }
    let mut form = FormAdd::new(
        Arc::clone(binding),
        vec![CLIENT_KIND.to_owned()],
        interweave_human_app_core::alias_for,
    );
    if !form.create(&card.name, &[]) {
        return CreateEnding::Failed;
    }
    let ended = until(clock, |now| form.poll(now, local)).await;
    let mine = form.endpoint().cloned();
    let mut ending = match ended.outcome {
        AddOutcome::Created { endpoint, .. } => CreateEnding::Created {
            endpoint,
            card_saved: false,
        },
        AddOutcome::Failed => CreateEnding::Failed,
        AddOutcome::Limit => CreateEnding::Limit,
        AddOutcome::KeyGone => CreateEnding::KeyGone,
        AddOutcome::NotFinished => mine
            .clone()
            .map_or(CreateEnding::Failed, CreateEnding::NotFinished),
        AddOutcome::Unknown => mine
            .clone()
            .map_or(CreateEnding::Failed, CreateEnding::Unknown),
    };
    // Whatever leaving did, the settle that follows decides what it kept,
    // as the roster's form closing does.
    let _ = form.leave(local);
    let settled = settle(binding, local, clock).await;
    if let (CreateEnding::NotFinished(id) | CreateEnding::Unknown(id), Some(mine)) =
        (&ending, &mine)
        && id == mine
    {
        for s in &settled {
            match s {
                Settled::Identity { endpoint, .. } if endpoint == mine => {
                    ending = CreateEnding::Created {
                        endpoint: endpoint.clone(),
                        card_saved: false,
                    };
                }
                Settled::Discarded(endpoint) if endpoint == mine => ending = CreateEnding::Failed,
                _ => {}
            }
        }
    }
    if let CreateEnding::Created {
        endpoint,
        card_saved,
    } = &mut ending
    {
        // The record is deleted before `Created` is given, so this is the
        // first row written under the id, as the roster's `ended` writes it.
        *card_saved = local
            .store
            .set_own_card(
                &OwnCard {
                    endpoint: endpoint.clone(),
                    name: card.name,
                    surname: card.surname,
                    photo: card.photo,
                    // The name is the command's argument: the person's.
                    person_saved: true,
                },
                wall_ms,
            )
            .is_ok();
    }
    ending
}

/// The token a create's ending is printed by, in text and in JSON.
pub(crate) const fn create_token(ending: &CreateEnding) -> &'static str {
    match ending {
        CreateEnding::Created { .. } => "created",
        CreateEnding::Failed => "failed",
        CreateEnding::Limit => "limit",
        CreateEnding::KeyGone => "key_gone",
        CreateEnding::NotFinished(_) => "not_finished",
        CreateEnding::Unknown(_) => "unknown",
        CreateEnding::NoSeed { .. } => "no_seed",
    }
}

/// What `identities create` prints for `ending`, and its exit: created 0;
/// failed, limit, key gone and no seed 1; no daemon 3; not finished 7;
/// unknown 8 (`each_create_ending_prints_its_token_and_exits_by_its_class`).
/// A card not saved is still created, said on stderr and in the JSON.
pub(crate) fn create_outcome(ending: &CreateEnding, json: bool) -> Outcome {
    let token = create_token(ending);
    let endpoint = match ending {
        CreateEnding::Created { endpoint, .. }
        | CreateEnding::NotFinished(endpoint)
        | CreateEnding::Unknown(endpoint) => Some(endpoint),
        _ => None,
    };
    let card = match ending {
        CreateEnding::Created { card_saved, .. } => {
            Some(if *card_saved { "saved" } else { "not_saved" })
        }
        _ => None,
    };
    let result = match ending {
        CreateEnding::Created { card_saved, .. } => {
            if !card_saved {
                eprintln!(
                    "interweave-human: the identity was created, and its card could not be \
                     saved; the desktop client's page of that identity sets it"
                );
            }
            Ok(())
        }
        CreateEnding::Failed => Err(Failure::Refused(
            "the identity was not created: the daemon refused the add, and nothing was made"
                .to_owned(),
        )),
        CreateEnding::Limit => Err(Failure::Refused(
            "the identity was not created: the profile holds as many endpoints as it may"
                .to_owned(),
        )),
        CreateEnding::KeyGone => Err(Failure::Refused(
            "the identity was not created: its new key was gone before the add".to_owned(),
        )),
        CreateEnding::NotFinished(id) => Err(Failure::Unfinished(format!(
            "identity {id} was made and is not finished: its record could not be deleted; \
             another identities create, or the desktop client's start, finishes it, as \
             does identities remove {id} --confirm remove, which then removes it",
            id = id.as_str()
        ))),
        CreateEnding::Unknown(id) => Err(Failure::Unknown(format!(
            "whether identity {id} was made is not known: its key and its record are kept, \
             and another identities create, or the desktop client's start, settles it, as \
             does identities remove {id} --confirm remove, which then removes it if it was \
             made and else undoes its add; identities list does not print it meanwhile",
            id = id.as_str()
        ))),
        CreateEnding::NoSeed { unreachable: true } => {
            return Failure::Unreachable(
                "no daemon answered, so the trust seed was not answered and no identity was \
                 made"
                    .to_owned(),
            )
            .into();
        }
        CreateEnding::NoSeed { unreachable: false } => Err(Failure::Refused(
            "the trust seed of the profile's first identity was not answered, so no \
             identity was made"
                .to_owned(),
        )),
    };
    let out = if json {
        output::json_line(&json!({
            "ending": token,
            "endpoint": endpoint.map(EndpointId::as_str),
            "card": card,
        }))
    } else if let (CreateEnding::Created { .. }, Some(id)) = (ending, endpoint) {
        format!("created {}\n", id.as_str())
    } else {
        String::new()
    };
    Outcome { out, result }
}

/// `identities create`'s run under the lock the caller holds, over the
/// store it opened: the IPC binding's admin side, the desktop's key
/// custody.
pub(crate) fn run_create(
    runtime: &tokio::runtime::Runtime,
    profile: &crate::startup::Profile,
    store: &mut HumanStore,
    card: NewCard,
    json: bool,
) -> Outcome {
    let binding = Arc::new(interweave_ipc_client::IpcBinding::new(
        interweave_ipc_client::SocketPaths {
            data: profile.data_socket.clone(),
            admin: profile.admin_socket.clone(),
        },
        CLIENT_KIND,
    ));
    let cipher: &dyn KeyCipher = &interweave_human_store::identity_key::FilesystemCustody;
    let mut local = Local {
        store,
        paths: &profile.paths,
        cipher,
    };
    let ending = runtime.block_on(create(
        &binding,
        &profile.store_identity,
        &mut local,
        card,
        crate::wall_ms(),
        &Monotonic::new(),
    ));
    create_outcome(&ending, json)
}

/// The id `identities remove` acts on, by how it was admitted.
#[derive(Debug)]
pub(crate) enum Target {
    /// One of the identities the profile holds.
    Held(EndpointId),
    /// An id the profile does not hold that a pending-add record named
    /// when it was read: an add not known to have landed, which only the
    /// settle decides. Remove's own steps act on it only once the settle
    /// reports it an identity ([`after_settle`]); `unknown` is the
    /// refusal the id gets as no identity, given when no record names it
    /// under the lock ([`recheck`]).
    Recorded {
        /// The id.
        id: EndpointId,
        /// The refusal `startup::identity` gives it.
        unknown: Failure,
    },
}

impl Target {
    /// The id, however it was admitted.
    pub(crate) const fn id(&self) -> &EndpointId {
        match self {
            Self::Held(id) | Self::Recorded { id, .. } => id,
        }
    }
}

/// The identity `selector` names for `identities remove`: one the profile
/// holds (`startup::identity`), and never its first, which is turned off
/// and never removed (ADR-0061 decision 7), refused before any lock or
/// socket (`the_first_identity_is_refused_by_name_as_never_removed`).
///
/// An id `startup::identity` refuses as unknown -- the overlay holds no
/// entry for an add the daemon never applied -- is admitted when a
/// pending-add record names it in `records`, which `main` reads without
/// the lock (`pending_adds_read_only`), so the confirmed remove can settle
/// it; with no record naming it, it is refused as unknown, still before
/// the lock (`an_unknown_id_no_record_names_is_refused_before_the_lock` in
/// `tests/process.rs`). Records that cannot be read are no word that no
/// record names it, so that is the store's failure, as [`recheck`] says
/// it under the lock (`an_unknown_id_is_admitted_to_remove_only_by_a_record_naming_it`):
/// a profile with no store reads as no record and stays an unknown id
/// (`on_a_profile_with_no_store_an_unknown_id_is_refused_as_unknown` in
/// `tests/process.rs`), as a store from before the record's table does
/// (the store's `a_store_with_no_pending_adds_table_reads_no_record`).
/// Under the lock [`recheck`] reads the records again.
///
/// # Errors
/// [`Failure::Refused`]; [`Failure::Store`] when the records cannot be
/// read.
pub(crate) fn removable(
    profile: &crate::startup::Profile,
    selector: &interweave_profile_config::EndpointSelector,
    records: impl FnOnce() -> Result<Vec<EndpointId>, StoreError>,
) -> Result<Target, Failure> {
    let id = match crate::startup::named(profile, selector)? {
        crate::startup::Named::Identity(id) => id,
        crate::startup::Named::UnknownId(id, unknown) => {
            return recheck(Target::Recorded { id, unknown }, records);
        }
    };
    if id == profile.store_identity {
        return Err(Failure::Refused(format!(
            "identity {} is the profile's first identity, which is never removed; \
             identities disable turns it off",
            id.as_str()
        )));
    }
    Ok(Target::Held(id))
}

/// `target` read again under the lock, from the store `main` opened: the
/// authoritative read. A held identity passes unread; an id admitted by
/// its record ([`Target::Recorded`]) passes only while a record still
/// names it, and is otherwise refused as unknown
/// (`a_record_gone_by_the_lock_refuses_the_id_as_unknown`).
///
/// # Errors
/// The refusal of an unknown id; [`Failure::Store`] when the records
/// cannot be read.
pub(crate) fn recheck(
    target: Target,
    records: impl FnOnce() -> Result<Vec<EndpointId>, StoreError>,
) -> Result<Target, Failure> {
    let Target::Recorded { id, unknown } = target else {
        return Ok(target);
    };
    match records() {
        Ok(named) if named.contains(&id) => Ok(Target::Recorded { id, unknown }),
        Ok(_) => Err(unknown),
        Err(e) => Err(Failure::Store(format!(
            "the message store's pending adds could not be read: {}",
            output::one_line(&e.to_string())
        ))),
    }
}

/// The id Remove's own steps -- the default's read, the key step, the
/// rows, the daemon's remove -- may act on after `settled`: a held
/// identity, or an id admitted by its record that the settle reported an
/// identity; else none. It is the only way `remove` comes to an id for
/// [`begin_remove`], so a key no record names is never emptied for an
/// id the profile did not hold
/// (`a_recorded_id_the_settle_did_not_make_an_identity_takes_no_key_step`).
fn after_settle<'a>(target: &'a Target, settled: &[Settled]) -> Option<&'a EndpointId> {
    match target {
        Target::Held(id) => Some(id),
        Target::Recorded { id, .. } => settled
            .iter()
            .any(|s| matches!(s, Settled::Identity { endpoint, .. } if endpoint == id))
            .then_some(id),
    }
}

/// The store as Remove reads and deletes it: the identity's rows
/// (`IdentityRows`) and the store's health, which refuses Remove when
/// degraded, as the roster's does.
pub(crate) trait RemoveStore: IdentityRows {
    /// The store's health ([`HumanStore::health`]).
    fn health(&self) -> StorageHealth;
}

impl RemoveStore for HumanStore {
    fn health(&self) -> StorageHealth {
        Self::health(self)
    }
}

/// Why a Remove was refused with nothing changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RemoveRefusal {
    /// The identity is the profile's default: the default moves first.
    Default,
    /// The store cannot hold writes now.
    Degraded,
    /// The key path's step failed: the key is where it was.
    KeyPath,
    /// The daemon's list, which the default is read from, failed or did
    /// not answer within the wait.
    ListFailed,
}

/// How `identities remove --confirm remove` ended (the roster's
/// `RemoveEnding`, plus a daemon that did not answer and what the settle
/// before Remove decided of an id a pending-add record named).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RemoveEnding {
    /// The identity, its key, its card and its rows are gone, and the
    /// daemon removed its endpoint.
    Removed,
    /// Nothing changed.
    Refused(RemoveRefusal),
    /// Remove stopped on this device after the key's step: run it again.
    Unfinished,
    /// The rows are gone and the daemon's remove did not finish: run it
    /// again.
    UnfinishedRows,
    /// No daemon answered: nothing changed.
    Unreachable,
    /// A pending-add record named the identity, and the settle before
    /// Remove discarded the add: nothing of it is left, and Remove's own
    /// steps did not run.
    Undone,
    /// A pending-add record still names the identity after the settle,
    /// or the records could not be read: Remove's steps did not run, and
    /// the settle may have done part of a discard (the key path taken).
    Recorded,
}

/// Remove `target`, an identity the client added: the settle of the
/// pending-add records, the default read from the daemon's list, then
/// ADR-0061 decision 7's order, which the engine's types hold -- the key
/// path, the platform key, the store's rows, the daemon's remove last.
/// Refused with nothing changed when it is the profile's default or the
/// store is degraded
/// (`the_default_or_a_degraded_store_refuses_remove_with_nothing_changed`).
/// A Remove stopped part way is finished by the next
/// (`a_remove_left_unfinished_is_finished_by_the_next_run`).
///
/// An id a pending-add record names is the settle's to decide, and
/// Remove acts on no id a record names: one the settle finds an identity
/// is removed; one it discards ends `undone`, with no second key step
/// or daemon remove; one whose record it keeps ends `recorded`
/// (`a_remove_of_a_recorded_id_goes_by_what_the_settle_decides`). An id
/// the profile does not hold, admitted by its record
/// ([`Target::Recorded`]), goes the same way, and Remove's own steps run
/// for it only when the settle reported it an identity ([`after_settle`]).
pub(crate) async fn remove<A, S>(
    binding: &Arc<A>,
    target: &Target,
    local: &mut Local<'_, S>,
    clock: &impl Clock,
) -> RemoveEnding
where
    A: AssertingBinding,
    S: PendingAddStore + RemoveStore + ?Sized,
{
    let endpoint = target.id();
    let settled = settle(binding, local, clock).await;
    // A discard has taken the key path and the platform key and had the
    // daemon remove the endpoint: Remove's steps again would repeat them.
    // A record gone under the settle's feet (`Settled::Gone`) is taken as
    // the same, Remove's steps not run: only another settle deletes a
    // record, and the lock this run holds keeps every other settle out,
    // so it is not met here.
    if settled
        .iter()
        .any(|s| matches!(s, Settled::Discarded(id) | Settled::Gone(id) if id == endpoint))
    {
        return RemoveEnding::Undone;
    }
    let Some(endpoint) = after_settle(target, &settled) else {
        return RemoveEnding::Recorded;
    };
    // Read again rather than taken from the report: a settle whose records
    // could not be read reports nothing, and that is no word that no
    // record names the id.
    match local.store.pending_adds() {
        Ok(records) if !records.contains(endpoint) => {}
        _ => return RemoveEnding::Recorded,
    }
    let listed = within(clock, async {
        let port = binding.admin([AdminCapability::Endpoints].into()).await?;
        port.leases().await
    })
    .await;
    match listed {
        Some(Ok(views)) => {
            if views.iter().any(|v| &v.endpoint == endpoint && v.default) {
                return RemoveEnding::Refused(RemoveRefusal::Default);
            }
        }
        Some(Err(TransportError::BackendUnavailable)) => return RemoveEnding::Unreachable,
        Some(Err(_)) | None => return RemoveEnding::Refused(RemoveRefusal::ListFailed),
    }
    if local.store.health() == StorageHealth::Degraded {
        return RemoveEnding::Refused(RemoveRefusal::Degraded);
    }
    let keys = match begin_remove(
        Arc::clone(binding),
        endpoint.clone(),
        local.paths,
        local.cipher,
    ) {
        Ok(keys) => keys,
        Err(Stopped::KeyPath) => return RemoveEnding::Refused(RemoveRefusal::KeyPath),
        Err(Stopped::KeyPathUnsynced | Stopped::PlatformKey) => return RemoveEnding::Unfinished,
    };
    let Ok(deleted) = keys.delete_rows(&mut *local.store) else {
        return RemoveEnding::Unfinished;
    };
    let mut removal = deleted.send(clock.now());
    match until(clock, |now| removal.poll(now)).await {
        RemoveEnd::Done => RemoveEnding::Removed,
        RemoveEnd::NotFinished => RemoveEnding::UnfinishedRows,
    }
}

/// The token a remove's ending is printed by.
pub(crate) const fn remove_token(ending: RemoveEnding) -> &'static str {
    match ending {
        RemoveEnding::Removed => "removed",
        RemoveEnding::Refused(_) => "refused",
        RemoveEnding::Unfinished => "unfinished",
        RemoveEnding::UnfinishedRows => "unfinished_rows",
        RemoveEnding::Unreachable => "unreachable",
        RemoveEnding::Undone => "undone",
        RemoveEnding::Recorded => "recorded",
    }
}

/// What `identities remove --confirm remove` prints for `ending`, and its
/// exit: removed and undone 0; refused and recorded 1; no daemon 3;
/// unfinished and `unfinished_rows` 7
/// (`each_remove_ending_prints_its_token_and_exits_by_its_class`).
pub(crate) fn remove_outcome(ending: RemoveEnding, endpoint: &EndpointId, json: bool) -> Outcome {
    let id = endpoint.as_str();
    let result = match ending {
        RemoveEnding::Removed => Ok(()),
        RemoveEnding::Undone => {
            eprintln!(
                "interweave-human: the add of {id} was not finished and is undone; nothing \
                 of it is left"
            );
            Ok(())
        }
        // Not "nothing changed": a record the settle kept can follow a
        // discard it did part of, the key path taken.
        RemoveEnding::Recorded => Err(Failure::Refused(format!(
            "identity {id} was not removed: a pending-add record still names it, or the \
             records could not be read, so its add is still being decided; run identities \
             remove again later, or start the desktop client, which settles it"
        ))),
        RemoveEnding::Refused(why) => Err(Failure::Refused(format!(
            "identity {id} was not removed, and nothing changed: {}",
            match why {
                RemoveRefusal::Default => {
                    "it is the profile's default; make another identity the default first \
                     (identities default)"
                }
                RemoveRefusal::Degraded => "the message store cannot hold writes now",
                RemoveRefusal::KeyPath => "its key file could not be removed",
                RemoveRefusal::ListFailed => {
                    "the daemon's list of endpoints, which says whether it is the default, \
                     did not answer"
                }
            }
        ))),
        RemoveEnding::Unfinished => Err(Failure::Unfinished(format!(
            "identity {id}'s remove stopped after its key was taken: its rows are kept, and \
             identities remove run again finishes it"
        ))),
        RemoveEnding::UnfinishedRows => Err(Failure::Unfinished(format!(
            "identity {id}'s rows are deleted and the daemon's remove did not finish: \
             identities remove run again finishes it"
        ))),
        RemoveEnding::Unreachable => {
            return Failure::Unreachable(format!(
                "no daemon answered, so identity {id} was not removed and nothing changed"
            ))
            .into();
        }
    };
    let out = if json {
        output::json_line(&json!({
            "ending": remove_token(ending),
            "endpoint": id,
        }))
    } else if ending == RemoveEnding::Removed {
        format!("removed {id}\n")
    } else if ending == RemoveEnding::Undone {
        format!("undone {id}\n")
    } else {
        String::new()
    };
    Outcome { out, result }
}

/// What Remove would delete of `endpoint`, as its dialog says it: how
/// many of its messages wait to be sent, and how many of those may
/// already have arrived (an attempt was made: RETENTION.md's
/// `attempts > 0`). `store` must speak as `endpoint`: a store speaking as
/// another identity reads that one's rows
/// (`the_list_counts_that_identitys_pending_messages_alone`). Counted by
/// the store with no page bound, so more pending messages than one page
/// of `pending_outbound` holds are counted whole, not refused
/// (`the_list_counts_pending_messages_past_one_page`).
///
/// # Errors
/// The store's.
pub(crate) fn pending_counts(store: &HumanStore) -> Result<(u64, u64), StoreError> {
    let counts = store.pending_counts()?;
    Ok((counts.pending, counts.attempted))
}

/// What `identities remove` without `--confirm remove` prints: what
/// Remove deletes, the counts, and what the people who saved the
/// identity as a contact still have (the dialog's
/// `IdentityRemoveOthersKeep`, in the command line's words:
/// `the_list_says_what_the_people_who_saved_the_identity_still_have`),
/// and a refusal (exit 1) saying nothing was removed, as `store discard`
/// without `--confirm` is: a script that left the flag out never reads
/// its run as a remove done
/// (`the_list_counts_that_identitys_pending_messages_alone`,
/// `an_identity_is_created_listed_refused_while_default_and_removed`).
pub(crate) fn listed_outcome(endpoint: &EndpointId, counts: (u64, u64), json: bool) -> Outcome {
    let (pending, reached) = counts;
    let id = endpoint.as_str();
    let out = if json {
        output::json_line(&json!({
            "ending": "listed",
            "endpoint": id,
            "removes": ["identity", "key", "card", "rows"],
            "pending": pending,
            "may_have_reached": reached,
            "others_still_have": ["name", "photo"],
            "removed": false,
        }))
    } else {
        format!(
            "remove {id} deletes the identity, its key, its card and its rows (its \
             messages, contacts and conversations)\n\
             pending {pending}: messages waiting to be sent, deleted unsent; {reached} of \
             them may already have arrived\n\
             people who saved this identity as a contact still have its name and \
             photo; their messages to it reach no one; to them, a new identity you add \
             later is a different one\n"
        )
    };
    Outcome {
        out,
        result: Err(Failure::Refused(format!(
            "nothing was removed: a remove needs the person's word, run it again with \
             --confirm remove ({id})"
        ))),
    }
}

/// `identities remove --confirm remove`'s run under the lock the caller
/// holds, over the store it opened.
pub(crate) fn run_remove(
    runtime: &tokio::runtime::Runtime,
    profile: &crate::startup::Profile,
    store: &mut HumanStore,
    target: &Target,
    json: bool,
) -> Outcome {
    let binding = Arc::new(interweave_ipc_client::IpcBinding::new(
        interweave_ipc_client::SocketPaths {
            data: profile.data_socket.clone(),
            admin: profile.admin_socket.clone(),
        },
        CLIENT_KIND,
    ));
    let cipher: &dyn KeyCipher = &interweave_human_store::identity_key::FilesystemCustody;
    let mut local = Local {
        store,
        paths: &profile.paths,
        cipher,
    };
    let ending = runtime.block_on(remove(&binding, target, &mut local, &Monotonic::new()));
    remove_outcome(ending, target.id(), json)
}

// ---- identities rename ----------------------------------------------------
//
// PLACEHOLDER TEXT: every sentence this section prints or refuses with is
// a placeholder: its English is ux-designer's to place and
// language-culture's to read (architect-cto's REPLY 01a24522; the CLI
// keeps no register of placeholders, so this banner is it). The tokens (`renamed`, `unchanged`,
// `authored`, `alias_taken`, ...) are the contract's own.

use std::fmt::Write as _;

use interweave_local_client_api::{AdminBinding, AliasChange, AliasRefusal};

/// How the alias half of `identities rename` ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AliasEnding {
    /// The daemon renamed it, or its list shows the new alias after an
    /// answer that was lost (`an_unknown_set_alias_is_read_from_the_list`).
    Renamed,
    /// The alias was the one asked for: nothing written, and a success.
    Unchanged,
    /// Refused by the daemon, in its order; nothing written.
    Refused(AliasRefusal),
    /// The daemon knows no such endpoint; nothing written.
    EndpointUnknown,
    /// No daemon answered; nothing was sent.
    Unreachable,
    /// The admin connection could not be used for another reason; nothing
    /// was sent.
    NotAsked,
    /// The call went out and its outcome is not known: Internal, any other
    /// error, or no answer within the wait, and the list read after it did
    /// not show the new alias for this endpoint. Never "not renamed": a
    /// list that lacks the id or cannot be read says nothing
    /// (`an_unknown_set_alias_is_read_from_the_list`).
    NotKnown,
}

/// Send `admin.endpoints.set_alias` for `endpoint`, once, and say how it
/// ended. A refusal is the daemon's own: no check is made here whether
/// the identity is authored, since the daemon orders `EndpointUnknown`
/// before `authored`. An outcome that is not known is read back from
/// `admin.endpoints.list` and upgraded to [`AliasEnding::Renamed`] only
/// when that list shows the endpoint with the new alias; it is never
/// retried (`an_unknown_set_alias_is_read_from_the_list`).
pub(crate) async fn rename_alias<A: AdminBinding>(
    binding: &A,
    endpoint: &EndpointId,
    alias: &str,
    clock: &impl Clock,
) -> AliasEnding {
    let opened = within(clock, binding.admin([AdminCapability::Endpoints].into())).await;
    let port = match opened {
        Some(Ok(port)) => port,
        Some(Err(TransportError::BackendUnavailable)) => return AliasEnding::Unreachable,
        Some(Err(_)) | None => return AliasEnding::NotAsked,
    };
    let asked = within(
        clock,
        port.set_endpoint_alias(endpoint.clone(), alias.to_owned()),
    )
    .await;
    match asked {
        Some(Ok(AliasChange::Renamed)) => return AliasEnding::Renamed,
        Some(Ok(AliasChange::Unchanged)) => return AliasEnding::Unchanged,
        Some(Ok(AliasChange::Refused { reason, .. })) => return AliasEnding::Refused(reason),
        Some(Err(TransportError::EndpointUnknown)) => return AliasEnding::EndpointUnknown,
        Some(Err(_)) | None => {}
    }
    // Unknown: read the list on a connection of its own, since the one the
    // call went out on may be what failed.
    let listed = within(clock, async {
        let port = binding.admin([AdminCapability::Endpoints].into()).await?;
        port.leases().await
    })
    .await;
    match listed {
        Some(Ok(rows))
            if rows
                .iter()
                .any(|r| &r.endpoint == endpoint && r.alias.as_deref() == Some(alias)) =>
        {
            AliasEnding::Renamed
        }
        _ => AliasEnding::NotKnown,
    }
}

/// How a whole `identities rename` ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum RenameEnding {
    /// Done: the alias half (if asked) and the card half (if asked).
    Done {
        alias: Option<AliasEnding>,
        card: bool,
    },
    /// The alias half ended in anything but `Renamed` or `Unchanged`: the
    /// card was not written.
    AliasStopped(AliasEnding),
    /// The card alone was asked and failed, by `card set`'s own class: a
    /// store that cannot be used exits 5 as `card set` does
    /// (`a_card_failing_after_the_alias_is_its_own_ending`).
    CardFailed(Failure),
    /// The alias is as asked (`Renamed` or `Unchanged`) and the card was
    /// not written: exit 9 whatever the card's class, since the alias did
    /// change.
    AliasOnly { alias: AliasEnding, why: String },
}

/// Run `identities rename`: `alias` first, then `card` (a closure that
/// writes the identity's own card as `card set` does, and answers its
/// failure when it cannot). The card is not written after an alias that did not end
/// `Renamed` or `Unchanged` (`a_refused_alias_leaves_the_card_unwritten`).
pub(crate) async fn rename<A, F, Fut>(
    binding: &A,
    endpoint: &EndpointId,
    alias: Option<&str>,
    card: Option<F>,
    clock: &impl Clock,
) -> RenameEnding
where
    A: AdminBinding,
    F: FnOnce() -> Fut,
    Fut: Future<Output = Result<(), Failure>>,
{
    let alias = match alias {
        Some(alias) => {
            let ending = rename_alias(binding, endpoint, alias, clock).await;
            if !matches!(ending, AliasEnding::Renamed | AliasEnding::Unchanged) {
                return RenameEnding::AliasStopped(ending);
            }
            Some(ending)
        }
        None => None,
    };
    let written = match card {
        Some(write) => match write().await {
            Ok(()) => true,
            Err(why) => {
                return match alias {
                    Some(alias) => RenameEnding::AliasOnly {
                        alias,
                        why: why.message().to_owned(),
                    },
                    None => RenameEnding::CardFailed(why),
                };
            }
        },
        None => false,
    };
    RenameEnding::Done {
        alias,
        card: written,
    }
}

/// The token a rename's ending is printed by. No daemon has none: like
/// `identities create` and `remove`, it prints no line and exits 3
/// (`each_rename_ending_prints_its_token_and_exits_by_its_class`).
const fn rename_token(ending: &RenameEnding) -> &'static str {
    match ending {
        RenameEnding::Done { .. } => "renamed",
        RenameEnding::AliasStopped(AliasEnding::Refused(_) | AliasEnding::EndpointUnknown) => {
            "refused"
        }
        RenameEnding::AliasStopped(AliasEnding::NotKnown) => "not_known",
        RenameEnding::AliasStopped(_) | RenameEnding::CardFailed(_) => "failed",
        RenameEnding::AliasOnly { .. } => "alias_only",
    }
}

const fn alias_word(ending: AliasEnding) -> &'static str {
    match ending {
        AliasEnding::Unchanged => "unchanged",
        _ => "renamed",
    }
}

/// What `identities rename` prints for `ending`, and its exit: done 0;
/// refused (by the daemon, or an unknown endpoint) and not asked 1; a
/// card that failed alone by its own class, as `card set` exits; no daemon
/// 3; alias not known 8; alias set and card not written 9
/// (`each_rename_ending_prints_its_token_and_exits_by_its_class`).
/// PLACEHOLDER TEXT throughout.
pub(crate) fn rename_outcome(ending: &RenameEnding, endpoint: &EndpointId, json: bool) -> Outcome {
    let id = endpoint.as_str();
    let alias_field = match ending {
        RenameEnding::Done { alias, .. } => alias.map(alias_word),
        RenameEnding::AliasOnly { alias, .. } => Some(alias_word(*alias)),
        RenameEnding::AliasStopped(AliasEnding::Refused(r)) => Some(r.as_str()),
        RenameEnding::AliasStopped(AliasEnding::EndpointUnknown) => Some("endpoint_unknown"),
        RenameEnding::AliasStopped(AliasEnding::NotKnown) => Some("not_known"),
        _ => None,
    };
    let card_field = match ending {
        RenameEnding::Done { card: true, .. } => "written",
        _ => "not_written",
    };
    let result = match ending {
        RenameEnding::Done { .. } => Ok(()),
        RenameEnding::AliasStopped(AliasEnding::Refused(reason)) => Err(Failure::Refused(format!(
            "identity {id} was not renamed, and nothing was written: the daemon refused the \
             alias: {}",
            reason.as_str()
        ))),
        RenameEnding::AliasStopped(AliasEnding::EndpointUnknown) => Err(Failure::Refused(format!(
            "identity {id} was not renamed, and nothing was written: the daemon does not know \
             that endpoint"
        ))),
        RenameEnding::AliasStopped(AliasEnding::Unreachable) => {
            return Failure::Unreachable(format!(
                "no daemon answered, so identity {id} was not renamed and nothing was written"
            ))
            .into();
        }
        RenameEnding::AliasStopped(AliasEnding::NotAsked) => Err(Failure::Refused(format!(
            "identity {id} was not renamed, and nothing was written: the daemon's admin \
             connection could not be used"
        ))),
        RenameEnding::AliasStopped(AliasEnding::NotKnown) => Err(Failure::Unknown(format!(
            "whether identity {id}'s alias was renamed is not known, and its card was not \
             written; run identities rename again: an alias already renamed answers unchanged"
        ))),
        // Not an ending `rename` stops on; told as a refusal if one is
        // passed here all the same.
        RenameEnding::AliasStopped(AliasEnding::Renamed | AliasEnding::Unchanged) => {
            Err(Failure::Refused("the rename did not finish".to_owned()))
        }
        RenameEnding::CardFailed(failure) => Err(failure.clone()),
        RenameEnding::AliasOnly { alias, why } => Err(Failure::AliasOnly(format!(
            "identity {id}'s alias is {} and its card was not written: {why}",
            alias_word(*alias)
        ))),
    };
    let out = if json {
        output::json_line(&json!({
            "ending": rename_token(ending),
            "endpoint": id,
            "alias": alias_field,
            "card": card_field,
        }))
    } else if let RenameEnding::Done { alias, card } = ending {
        let mut lines = format!("renamed {id}\n");
        if let Some(alias) = alias {
            let _ = writeln!(lines, "alias {}", alias_word(*alias));
        }
        if *card {
            lines.push_str("card written\n");
        }
        lines
    } else {
        String::new()
    };
    Outcome { out, result }
}
