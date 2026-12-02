// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! `identities create` (plan §30 step 1's command half; ADR-0061 decision
//! 7; `design/2026-11-04-identities.md` §6.2): the add form's engine
//! (`interweave_human_transport_client::FormAdd`), driven as the
//! desktop's roster drives it (`crates/human/app-core/src/roster.rs`'s
//! `add`, `poll_adding` and `ended`), to its end in one run.
//!
//! Every call goes through the engine, polled with this run's clock and
//! never awaited, so each ends within the engine's own wait
//! ([`ADD_WAIT_MS`] a call) and a run never waits without bound
//! (`a_daemon_that_never_answers_ends_each_step_within_its_wait`).

use std::future::Future;
use std::sync::Arc;
use std::time::{Duration, Instant};

use interweave_human_store::identity_key::KeyCipher;
use interweave_human_store::{HumanStore, OwnCard, StoreError};
use interweave_human_transport_client::{
    ADD_WAIT_MS, AddOutcome, AssertingBinding, FirstSeed, FormAdd, Local, PendingAddStore, SeedAsk,
    Settle, Settled,
};
use interweave_local_client_api::AdminCapability;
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
            "identity {} was made and is not finished: its record could not be deleted; \
             the next identities create or remove here, or the desktop client's start, \
             finishes it",
            id.as_str()
        ))),
        CreateEnding::Unknown(id) => Err(Failure::Unknown(format!(
            "whether identity {} was made is not known: its key and its record are kept, \
             and the next identities create or remove here, or the desktop client's start, \
             settles it; identities list does not print it meanwhile",
            id.as_str()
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
