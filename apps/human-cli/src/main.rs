// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! `interweave-human`: the command-line human client (ADR-0059 decision
//! 9, plan section 29 step 4's command half). The same facade, store and
//! model as the desktop client, over the daemon's data socket, with no
//! display: a person at a shell, or a script.
//!
//! Exit codes: 0 done; 1 refused, by this tool, the store or the daemon;
//! 2 a usage error; 3 no daemon answered; 4 another client holds the
//! profile's message store; 5 the message store cannot be used; 6 a
//! message is still on its way when `--wait` ends; 7 an identity's
//! create or remove did not finish; 8 whether an identity was created is
//! not known. `--help` prints the same.

#![cfg(unix)]
#![forbid(unsafe_code)]

mod admin;
mod cards;
#[cfg(test)]
mod cards_tests;
mod channels;
#[cfg(test)]
mod channels_tests;
mod cli;
mod identities;
#[cfg(test)]
mod identities_tests;
mod identity;
#[cfg(test)]
mod listen_stops;
mod output;
mod reading;
mod session;
mod startup;
mod store;
mod verbs;
#[cfg(test)]
mod verbs_tests;
mod walk;
#[cfg(test)]
mod walk_tests;

use std::io::{Read as _, Write as _};
use std::process::ExitCode;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use interweave_human_app_core::FacadeSide;
use interweave_human_store::key_custody::FilesystemCustody;
use interweave_human_store::{HumanStore, StoreError};
use interweave_human_transport_client::{ClientConfig, TransportClient};
use interweave_ipc_client::{IpcBinding, SocketPaths};
use interweave_profile_config::{EndpointSelector, ProfileLock};
use interweave_transport_api::MAX_PAYLOAD_BYTES;

/// The workspace version with the commit as build metadata (ADR-0065
/// decision 6; `tools/stamp/commit_stamp.rs`).
const VERSION: &str = concat!(env!("CARGO_PKG_VERSION"), "+", env!("INTERWEAVE_COMMIT"));

/// Why a verb did not complete, each with its exit code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Failure {
    /// Refused: by this tool, by the store or by the daemon. Exit 1.
    Refused(String),
    /// No daemon answered for the profile. Exit 3.
    Unreachable(String),
    /// Another client holds the profile's message store. Exit 4.
    Locked(String),
    /// The message store cannot be used. Exit 5.
    Store(String),
    /// A message is still on its way when the wait ended: it stays
    /// pending in the store. Exit 6.
    Pending(String),
    /// What the command line gave is outside a bound the verb checks
    /// once the profile is read: a usage error. Exit 2.
    Usage(String),
    /// An identity's create or remove did not finish: run it again.
    /// Exit 7.
    Unfinished(String),
    /// Whether an identity was created, or an alias renamed, is not
    /// known. Exit 8.
    Unknown(String),
    /// `identities rename` set the alias and did not write the card: its
    /// own exit, since a plain refusal (1) leaves nothing changed. Exit 9.
    AliasOnly(String),
}

impl Failure {
    const fn code(&self) -> u8 {
        match self {
            Self::Refused(_) => 1,
            Self::Usage(_) => 2,
            Self::Unreachable(_) => 3,
            Self::Locked(_) => 4,
            Self::Store(_) => 5,
            Self::Pending(_) => 6,
            Self::Unfinished(_) => 7,
            Self::Unknown(_) => 8,
            Self::AliasOnly(_) => 9,
        }
    }

    pub(crate) fn message(&self) -> &str {
        match self {
            Self::Refused(m)
            | Self::Usage(m)
            | Self::Unreachable(m)
            | Self::Locked(m)
            | Self::Store(m)
            | Self::Pending(m)
            | Self::Unfinished(m)
            | Self::Unknown(m)
            | Self::AliasOnly(m) => m,
        }
    }
}

/// What a verb prints on stdout: all of it when it completes, and what a
/// script still needs when it does not -- the id of a message that did
/// not finish.
struct Outcome {
    out: String,
    result: Result<(), Failure>,
}

impl From<Failure> for Outcome {
    fn from(failure: Failure) -> Self {
        Self {
            out: String::new(),
            result: Err(failure),
        }
    }
}

/// Unix milliseconds, for what the store and the envelope record.
fn wall_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

/// The facade side over the IPC binding, as the desktop builds it
/// (`apps/human-desktop/src/ipc.rs`): building opens nothing, the first
/// turn opens the session.
fn facade(
    profile: &startup::Profile,
    store: HumanStore,
) -> Result<FacadeSide<IpcBinding, IpcBinding>, StoreError> {
    let binding = IpcBinding::new(
        SocketPaths {
            data: profile.data_socket.clone(),
            admin: profile.admin_socket.clone(),
        },
        startup::CLIENT_KIND,
    );
    let config = ClientConfig {
        client_kind: startup::CLIENT_KIND.to_owned(),
        endpoints: profile.endpoints.clone(),
        channels: profile.channels.clone(),
        max_payload_bytes: MAX_PAYLOAD_BYTES,
    };
    let mut facade = side(
        binding.clone(),
        binding,
        store,
        config,
        &profile.store_identity,
    )?;
    // The identity's own key, by the desktop's rule: a file this build
    // refuses is said by its kind and left as it is, and the client runs
    // with no key, so nothing is signed and no card is shared.
    if let Some(endpoint) = profile.endpoints.first() {
        facade.set_key_source(interweave_human_app_core::KeySource::new(
            profile.paths.clone(),
            endpoint.clone(),
            Box::new(interweave_human_store::identity_key::FilesystemCustody),
        ));
        if let Some(problem) = facade.key_problem() {
            eprintln!(
                "interweave-human: the identity's key is not usable: {}",
                cards::key_problem_name(problem)
            );
        }
    }
    Ok(facade)
}

/// The facade side a run drives, as the roster builds each identity's
/// (`interweave_human_app_core::Roster::new`): its client joins the
/// stored joins of the identity the store speaks as and no other's, read
/// before the client is built
/// (`tests::a_run_joins_the_stored_joins_of_the_identity_it_speaks_as_and_no_others`),
/// beside `config.channels`, which the caller gives the first identity
/// alone ([`startup::speak_as`]); and the side is told those same
/// channels, so a Join of one is answered as the configuration's and a
/// Leave of one is refused
/// (`tests::the_configurations_channels_are_the_sides_and_go_with_the_first_identity_alone`).
///
/// # Errors
/// The store's, when the stored joins or the pending rows cannot be
/// read: joining nothing would drop a joined channel's posts unseen.
fn side<B, A>(
    data: B,
    admin: A,
    store: HumanStore,
    config: ClientConfig,
    first: &interweave_transport_api::EndpointId,
) -> Result<FacadeSide<B, A>, StoreError>
where
    B: interweave_human_transport_client::SessionBinding,
    A: interweave_human_transport_client::AssertingBinding,
{
    let rows = store.channel_joins()?;
    let configured = config.channels.clone();
    let client =
        client(data, admin, store, config, first)?.joining(rows.into_iter().map(|row| row.channel));
    Ok(FacadeSide::new(client, wall_ms).with_configured_channels(configured))
}

/// This client's facade: the one built with no advertise assertion
/// (`TransportClient::for_command_line`). Plan §30's note: a run leases
/// the one identity `--endpoint` names, the first authored or an added
/// one, with no assertion, so a deployed profile that authors an entry
/// advertised on purpose stays as authored however often a script runs; the graphical
/// clients assert before every lease (ADR-0061 decision 5)
/// (`tests::the_command_line_facade_leases_with_no_advertise_assertion`).
///
/// Each trust connection it opens asks `first`'s seed before its read or
/// write -- the profile's first identity, the one the store opens as,
/// whichever identity the run speaks as (ADR-0067 decision 6) -- and
/// the run's trust acts name the identity it speaks as
/// (`tests::the_command_line_facade_seeds_the_first_identity_before_trust`).
fn client<B, A>(
    data: B,
    admin: A,
    store: HumanStore,
    config: ClientConfig,
    first: &interweave_transport_api::EndpointId,
) -> Result<TransportClient<B, A>, StoreError>
where
    B: interweave_human_transport_client::SessionBinding,
    A: interweave_human_transport_client::AssertingBinding,
{
    Ok(
        TransportClient::for_command_line(data, admin, store, config, Box::new(wall_ms), 0)?
            .seeding(interweave_human_transport_client::FirstSeed::new(
                first.clone(),
            )),
    )
}

/// What stops `listen`: an interrupt or a terminate. Registered when it is
/// made, not when first polled, so a signal that arrives while the
/// session is still opening ends `listen` as cleanly as a later one.
fn stopped() -> std::io::Result<impl std::future::Future<Output = ()>> {
    use tokio::signal::unix::{SignalKind, signal};
    let mut term = signal(SignalKind::terminate())?;
    let mut interrupt = signal(SignalKind::interrupt())?;
    Ok(async move {
        tokio::select! {
            _ = term.recv() => {}
            _ = interrupt.recv() => {}
        }
    })
}

/// What `identities rename` does, resolved before the lock.
struct Renaming {
    id: interweave_transport_api::EndpointId,
    alias: Option<String>,
    card: Option<(String, Option<String>)>,
}

/// The admin side of the profile's daemon.
fn admin_binding(profile: &startup::Profile) -> IpcBinding {
    IpcBinding::new(
        SocketPaths {
            data: profile.data_socket.clone(),
            admin: profile.admin_socket.clone(),
        },
        startup::CLIENT_KIND,
    )
}

/// Resolve `identities rename`: the identity within the held list, and
/// its card held to a card's bounds, before the lock, the store or any
/// socket. The run then speaks as that identity, as `--endpoint` does:
/// its store scope, its key and its card are the named one's, never the
/// first's (`a_card_written_as_a_narrowed_identity_lands_under_it`).
fn renaming_of(
    profile: &mut startup::Profile,
    verb: &cli::Verb,
) -> Result<Option<Renaming>, Failure> {
    let cli::Verb::IdentityRename {
        endpoint,
        card,
        alias,
    } = verb
    else {
        return Ok(None);
    };
    let id = startup::identity(profile, endpoint)?;
    if let Some((name, surname)) = card {
        identities::new_card(name, surname.as_deref(), &cli::PhotoArg::Keep)?;
    }
    startup::speak_as(profile, id.clone());
    Ok(Some(Renaming {
        id,
        alias: alias.clone(),
        card: card.clone(),
    }))
}

/// `identities rename` with a card: the alias first when given, then the
/// card through the session by `card set`'s own verb, as the narrowed
/// identity -- what the graphical editor's `SetOwnCard` writes.
async fn rename_in(
    session: &mut session::Session<IpcBinding, IpcBinding>,
    profile: &startup::Profile,
    renaming: &Renaming,
    json: bool,
) -> Outcome {
    let binding = admin_binding(profile);
    let ending = Box::pin(identities::rename(
        &binding,
        &renaming.id,
        renaming.alias.as_deref(),
        renaming.card.as_ref().map(|(name, surname)| {
            move || async move {
                let mut scratch = String::new();
                cards::card_set(
                    session,
                    name,
                    surname.as_deref(),
                    &cli::PhotoArg::Keep,
                    &mut scratch,
                )
                .await
            }
        }),
        &identities::Monotonic::new(),
    ))
    .await;
    identities::rename_outcome(&ending, &renaming.id, json)
}

/// `identities rename --alias <alias>` alone: the one admin call, no
/// lock and no store.
fn rename_alone(
    runtime: &tokio::runtime::Runtime,
    profile: &startup::Profile,
    renaming: &Renaming,
    json: bool,
) -> Outcome {
    let ending = runtime.block_on(identities::rename(
        &admin_binding(profile),
        &renaming.id,
        renaming.alias.as_deref(),
        None::<fn() -> std::future::Ready<Result<(), Failure>>>,
        &identities::Monotonic::new(),
    ));
    identities::rename_outcome(&ending, &renaming.id, json)
}

/// The identity the run speaks as: the one `--endpoint` names
/// ([`startup::narrow`]), else the first, a verb that acts as one with
/// none named refused where two or more are held ([`names_its_identity`]).
///
/// # Errors
/// Either's.
fn speaking_as(
    profile: &mut startup::Profile,
    verb: &cli::Verb,
    endpoint: Option<&EndpointSelector>,
) -> Result<(), Failure> {
    if let Some(selector) = endpoint {
        startup::narrow(profile, selector)?;
    }
    names_its_identity(profile, verb, endpoint)
}

/// STATE.md (A 2026-12-05): the command line's commands name their
/// identity -- with two identities held a run that names none is refused,
/// and with one held it acts as that one. For a verb that acts as one
/// identity ([`cli::acts_as_one_identity`], the same test that admits its
/// `--endpoint`) with no `--endpoint`: a usage error (exit 2) where the
/// profile holds two or more identities, naming none of them, before the
/// lock, the store or any socket. "Held" is [`startup::held`], the list
/// `--endpoint` resolves within, so the two never disagree
/// (`tests::endpoint_resolves_within_the_held_list_the_refusal_counts`).
/// A verb that does not act as one -- the `identities` verbs, `identity
/// show`, `store` and `peers` -- is not asked.
///
/// # Errors
/// [`Failure::Usage`] as above; the overlay's refusal where which
/// identities are held cannot be read.
fn names_its_identity(
    profile: &startup::Profile,
    verb: &cli::Verb,
    endpoint: Option<&EndpointSelector>,
) -> Result<(), Failure> {
    if endpoint.is_some() || !cli::acts_as_one_identity(verb) || startup::held(profile)?.len() < 2 {
        return Ok(());
    }
    Err(Failure::Usage(
        "this profile holds two or more identities, so --endpoint <endpoint> is required: \
         name the identity to act as (run identities list to see them)"
            .to_owned(),
    ))
}

/// The admin `identities` verb `verb` asks for, with its identity
/// resolved within the held list, if it is one.
fn identities_change(
    profile: &startup::Profile,
    verb: &cli::Verb,
) -> Option<Result<admin::Identities, Failure>> {
    match verb {
        cli::Verb::IdentitiesList => Some(startup::held(profile).map(admin::Identities::List)),
        cli::Verb::SetEnabled(selector, on) => Some(
            startup::identity(profile, selector).map(|id| admin::Identities::SetEnabled(id, *on)),
        ),
        cli::Verb::SetDefault(selector) => Some(
            selector
                .as_ref()
                .map(|s| startup::identity(profile, s))
                .transpose()
                .map(admin::Identities::SetDefault),
        ),
        _ => None,
    }
}

fn run(
    profile: &str,
    verb: &cli::Verb,
    json: bool,
    wait: Duration,
    endpoint: Option<&EndpointSelector>,
) -> Outcome {
    let until = Instant::now() + wait;
    let mut profile = match startup::resolve(profile) {
        Ok(profile) => profile,
        Err(failure) => return failure.into(),
    };
    if let Err(failure) = speaking_as(&mut profile, verb, endpoint) {
        return failure.into();
    }
    // The new identity's card is read and held to its bounds before the
    // lock, the store or any socket.
    let new_card = match verb {
        cli::Verb::IdentityCreate {
            name,
            surname,
            photo,
        } => match identities::new_card(name, surname.as_deref(), photo) {
            Ok(card) => Some(card),
            Err(failure) => return failure.into(),
        },
        _ => None,
    };
    // The identity to rename resolves within the held list, and its card
    // is held to a card's bounds, before the lock, the store or any
    // socket. The run then speaks as that identity, as `--endpoint` does:
    // its store scope, its key and its card are the named one's, never
    // the first's (`a_card_written_as_a_narrowed_identity_lands_under_it`).
    let renaming = match renaming_of(&mut profile, verb) {
        Ok(renaming) => renaming,
        Err(failure) => return failure.into(),
    };
    // The identity to remove resolves within the held list, and the
    // first is refused, before the lock, the store or any socket. An id
    // the profile does not hold goes on to the lock only when a pending-add
    // record names it, read here without the lock as `identities list`
    // reads it, so an id no record names is still refused before the lock.
    let removed = match verb {
        cli::Verb::IdentityRemove { endpoint, confirm } => {
            match identities::removable(&profile, endpoint, || {
                interweave_human_store::at_rest::pending_adds_read_only(
                    &profile.paths,
                    &FilesystemCustody,
                )
            }) {
                Ok(target) => Some((target, *confirm)),
                Err(failure) => return failure.into(),
            }
        }
        _ => None,
    };
    // One worker, as the desktop's facade runtime: the IPC client's reader
    // task runs there, so a store call blocking this thread cannot starve
    // the session's keepalive.
    let runtime = match tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(e) => return Failure::Refused(format!("the runtime: {e}")).into(),
    };
    // Before the lock: from here a signal is `listen`'s to answer.
    let stop = if matches!(verb, cli::Verb::Listen { .. }) {
        let _entered = runtime.enter();
        match stopped() {
            Ok(stop) => Some(stop),
            Err(e) => return Failure::Refused(format!("the signal handlers: {e}")).into(),
        }
    } else {
        None
    };
    let mut out = String::new();
    // The admin verbs take no lease, write no store row and take no lock,
    // so they run before the lock, beside a desktop that holds it, and an
    // id a pending-add record names is not refused to them. `identities
    // list` prints no id a record names: it reads the record through a
    // read-only read of the store that takes no lock (`admin::listed`;
    // plan §30's note of 2026-11-28). One limit stays (that note):
    // `identities default` on such an id makes the settle's remove answer
    // `default`.
    let change = identities_change(&profile, verb);
    if let Some(change) = change {
        let result = match change {
            Ok(change) => runtime.block_on(admin::identities(&profile, &change, json, &mut out)),
            Err(failure) => Err(failure),
        };
        return Outcome { out, result };
    }
    // An alias alone is an admin call: no lease, no store row, no lock.
    if let Some(renaming @ Renaming { card: None, .. }) = &renaming {
        return rename_alone(&runtime, &profile, renaming, json);
    }
    if matches!(
        verb,
        cli::Verb::PeersList
            | cli::Verb::PeersShow
            | cli::Verb::PeersState
            | cli::Verb::PeerAdd(_)
            | cli::Verb::PeerAddList(_)
            | cli::Verb::PeerRemove(_)
    ) {
        let result = runtime.block_on(admin::peers(&profile, verb, json, &mut out));
        return Outcome { out, result };
    }
    let lock = match startup::lock(&profile) {
        Ok(lock) => lock,
        Err(failure) => return failure.into(),
    };
    // `identities create` writes the pending-add record and the new
    // identity's card, so it holds the lock and the store; it opens no
    // data session and takes no lease.
    if let Some(card) = new_card {
        let (_lock, mut store) = match startup::open_store(&profile) {
            Ok(store) => (lock, store),
            Err(failure) => return failure.into(),
        };
        return identities::run_create(&runtime, &profile, &mut store, card, json);
    }
    // `identities remove` deletes the identity's rows: the lock and the
    // store, opened speaking as that identity so its own pending rows are
    // the ones counted.
    if let Some((target, confirm)) = removed {
        let (_lock, mut store) = match startup::open_store_at(
            &profile.paths,
            &profile.store_identity,
            &FilesystemCustody,
        ) {
            Ok(store) => (lock, store.speaking_as(target.id().clone())),
            Err((_, failure)) => return failure.into(),
        };
        // An id admitted by its record is admitted again, or refused as
        // unknown, by the records read under the lock.
        let target = match identities::recheck(target, || store.pending_adds()) {
            Ok(target) => target,
            Err(failure) => return failure.into(),
        };
        let endpoint = target.id().clone();
        // Without the person's word nothing is settled and no socket
        // opens, so an id a pending-add record names -- every id admitted
        // by its record -- is refused here; with it, `identities::remove`
        // settles the records first and decides by what the settle left
        // of that id.
        if !confirm {
            if let Err(failure) = startup::refuse_recorded(&store, &endpoint) {
                return failure.into();
            }
            return match identities::pending_counts(&store) {
                Ok(counts) => identities::listed_outcome(&endpoint, counts, json),
                Err(e) => Failure::Store(format!(
                    "the message store's pending messages could not be read: {}",
                    output::one_line(&e.to_string())
                ))
                .into(),
            };
        }
        return identities::run_remove(&runtime, &profile, &mut store, &target, json);
    }
    if matches!(verb, cli::Verb::StoreHealth | cli::Verb::StoreDiscard(_)) {
        let identity = &profile.store_identity;
        match verb {
            cli::Verb::StoreHealth => {
                return store::health(&profile.paths, identity, &FilesystemCustody, json);
            }
            cli::Verb::StoreDiscard(confirm) => {
                return store::discard(
                    &profile.paths,
                    identity,
                    &FilesystemCustody,
                    *confirm,
                    json,
                );
            }
            _ => {}
        }
    }
    // Another identity than the one in front has no model: its key file
    // is read, under the lock, as the store's files are.
    if let cli::Verb::IdentityShow(Some(selector)) = verb {
        let endpoint = match startup::identity(&profile, selector) {
            Ok(endpoint) => endpoint,
            Err(failure) => return failure.into(),
        };
        if profile.endpoints.first() != Some(&endpoint) {
            let result = identity::show_file(&profile.paths, &endpoint, json, &mut out);
            return Outcome { out, result };
        }
    }
    let (_lock, store) = match startup::open_store(&profile) {
        Ok(store) => (lock, store),
        Err(failure) => return failure.into(),
    };
    if let Err(failure) = startup::refuse_pending_add(&profile, &store) {
        return failure.into();
    }
    let name = profile.paths.profile().to_owned();
    let paths = profile.paths.clone();
    let result = runtime.block_on(async {
        let facade = facade(&profile, store).map_err(|e| {
            Failure::Store(format!(
                "the message store's pending messages or joined channels could not be read: {e}"
            ))
        })?;
        let mut session = session::Session::new(facade, move || ProfileLock::is_held(&paths).ok())?;
        if let Some(renaming) = &renaming {
            let outcome = Box::pin(rename_in(&mut session, &profile, renaming, json)).await;
            session.close().await;
            out.push_str(&outcome.out);
            return outcome.result;
        }
        let result = if let Some(stop) = stop {
            let (input, consume, filter) = match verb {
                cli::Verb::Listen {
                    input,
                    consume,
                    filter,
                } => (*input, *consume, filter.clone()),
                _ => (false, false, cli::ListenFilter::default()),
            };
            let mode = verbs::ListenMode {
                json,
                consume,
                input: input.then(stdin_lines),
                filter,
            };
            verbs::listen(&mut session, mode, &mut std::io::stdout(), stop).await
        } else {
            let r = verbs::Run {
                profile: &name,
                json,
                until,
            };
            if matches!(verb, cli::Verb::Messages(_) | cli::Verb::Read { .. }) {
                verbs::stream(&mut session, verb, &r, &mut std::io::stdout()).await
            } else {
                verbs::run(&mut session, verb, &r, &mut out).await
            }
        };
        session.close().await;
        result
    });
    Outcome { out, result }
}

/// `listen --input`'s lines, read from stdin on a thread of its own so a
/// blocked read never holds the session's turns (G1), and a full channel
/// holds the read rather than the session.
fn stdin_lines() -> tokio::sync::mpsc::Receiver<verbs::InputLine> {
    let (send, lines) = tokio::sync::mpsc::channel(verbs::INPUT_QUEUE);
    std::thread::spawn(move || verbs::read_input(std::io::stdin().lock(), &send));
    lines
}

/// The most bytes `send ... -` reads from stdin, derived so it moves with
/// the envelope: a message's text is at most the envelope's decompressed
/// ceiling, the envelope carrying it at a byte a byte at best, and the
/// room is the shell's newline and slack -- 262,144 bytes (256 KiB)
/// today, the figure the README states (#495 review F4).
const MAX_SEND_STDIN_BYTES: usize =
    interweave_human_chat_protocol::MAX_DECOMPRESSED_BYTES + SEND_ROOM_BYTES;

/// The room beside the text in what `send ... -` reads.
const SEND_ROOM_BYTES: usize = 64 << 10;

// The README states this figure: a ceiling that moves fails here until it
// is changed there too.
const _: () = assert!(MAX_SEND_STDIN_BYTES == 262_144);

/// The text `send ... -` reads: stdin, at most [`MAX_SEND_STDIN_BYTES`],
/// less the one trailing newline the shell adds. Read before the profile
/// or the session: a text past the bound opens nothing. Refused with the
/// exit code and why: past the bound or unreadable, refused (1); not
/// UTF-8, a usage error (2), as it was before the bound.
fn stdin_text(reader: impl std::io::Read) -> Result<String, (u8, String)> {
    let mut bytes = Vec::new();
    reader
        .take(MAX_SEND_STDIN_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| (1, format!("the message on stdin could not be read: {e}")))?;
    if bytes.len() > MAX_SEND_STDIN_BYTES {
        return Err((
            1,
            format!(
                "the message on stdin is larger than {} KiB",
                MAX_SEND_STDIN_BYTES / 1024
            ),
        ));
    }
    let mut read = String::from_utf8(bytes)
        .map_err(|_| (2, "the message on stdin is not UTF-8 text".to_owned()))?;
    if read.ends_with('\n') {
        read.pop();
        if read.ends_with('\r') {
            read.pop();
        }
    }
    Ok(read)
}

fn main() -> ExitCode {
    let command = match cli::parse(std::env::args().skip(1)) {
        Ok(command) => command,
        Err(message) => {
            eprintln!(
                "interweave-human: {}\n{}",
                output::one_line(&message),
                cli::USAGE
            );
            return ExitCode::from(2);
        }
    };
    let Outcome { out, result } = match command {
        cli::Command::Help => {
            println!("{}", cli::USAGE);
            return ExitCode::SUCCESS;
        }
        cli::Command::Version => {
            println!("interweave-human {VERSION}");
            return ExitCode::SUCCESS;
        }
        cli::Command::Run {
            profile,
            mut verb,
            json,
            wait,
            endpoint,
        } => {
            if let cli::Verb::Send {
                text: text @ None, ..
            } = &mut verb
            {
                match stdin_text(std::io::stdin().lock()) {
                    Ok(read) => *text = Some(read),
                    Err((code, why)) => {
                        eprintln!("interweave-human: {why}");
                        return ExitCode::from(code);
                    }
                }
            }
            run(&profile, &verb, json, wait, endpoint.as_ref())
        }
    };
    let mut stdout = std::io::stdout().lock();
    let written = stdout
        .write_all(out.as_bytes())
        .and_then(|()| stdout.flush());
    match result {
        Err(failure) => {
            eprintln!("interweave-human: {}", output::one_line(failure.message()));
            ExitCode::from(failure.code())
        }
        Ok(()) if written.is_err() => ExitCode::from(1),
        Ok(()) => ExitCode::SUCCESS,
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]

    use std::time::Duration;

    /// The facade this client composes leases an entry authored
    /// advertised and leaves it so: no `set_advertise` is asked, and a
    /// trusted peer's directory query lists it, on the first open and
    /// after a daemon restart (plan §30's note). Mutation: `client` built
    /// with `TransportClient::new`.
    #[tokio::test]
    async fn the_command_line_facade_leases_with_no_advertise_assertion() {
        use interweave_human_store::{HumanStore, StoreOptions};
        use interweave_human_transport_client::{ClientConfig, SessionState};
        use interweave_local_client_api::{
            DataCapability, DataSessionBinding as _, DataSessionPort as _, SessionRequest,
        };
        use interweave_local_client_fake::{FakeConfig, FakeEndpoint, FakeNetwork};
        let human = interweave_test_support::endpoint_keys::endpoint_id("human");
        let authored = || FakeConfig {
            peer: interweave_profile_identity::ProfileIdentity::generate()
                .transport_identity()
                .expect("peer id"),
            endpoints: vec![FakeEndpoint::open(human.clone(), true)],
            default_endpoint: Some(human.clone()),
            queue_bound: 16,
        };
        let (a, b) = FakeNetwork::pair(authored(), authored());
        let mut client = super::client(
            a.clone(),
            a.clone(),
            HumanStore::open_in_memory(&human, StoreOptions::default()).expect("store"),
            ClientConfig {
                client_kind: super::startup::CLIENT_KIND.to_owned(),
                endpoints: vec![human.clone()],
                channels: Vec::new(),
                max_payload_bytes: super::MAX_PAYLOAD_BYTES,
            },
            &human,
        )
        .expect("an empty store")
        .without_status();
        client.tick(0).await;
        a.restart();
        let _ = client.drain(16, 1).await;
        let SessionState::Reconnecting { next_at, .. } = client.session_state().clone() else {
            panic!(
                "the restart ended the session: {:?}",
                client.session_state()
            );
        };
        client.tick(next_at).await;
        assert!(
            matches!(client.session_state(), SessionState::Ready { .. }),
            "{:?}",
            client.session_state()
        );
        assert!(a.advertise_sets().is_empty(), "{:?}", a.advertise_sets());
        let asker = b
            .open(
                SessionRequest::new("human-client", None, [DataCapability::EndpointsQuery])
                    .expect("a request"),
            )
            .await
            .expect("a session");
        let listed = asker
            .query_endpoints(a.peer().clone())
            .await
            .expect("the directory");
        assert_eq!(listed.endpoints, [human], "as authored");
    }

    /// The facade this client composes asks the first identity's trust
    /// seed on each trust connection before its read or write, though the
    /// run speaks as another identity, and every read and write names the
    /// identity the run speaks as; the operator's list is never asked.
    /// Mutation: `client` built without `seeding`.
    #[tokio::test]
    async fn the_command_line_facade_seeds_the_first_identity_before_trust() {
        use interweave_human_store::{HumanStore, StoreOptions};
        use interweave_human_transport_client::ClientConfig;
        use interweave_local_client_fake::{FakeConfig, FakeEndpoint, FakeNetwork, FakeTrustCall};
        let human = interweave_test_support::endpoint_keys::endpoint_id("human");
        let second = interweave_test_support::endpoint_keys::endpoint_id("second");
        let config = || FakeConfig {
            peer: interweave_profile_identity::ProfileIdentity::generate()
                .transport_identity()
                .expect("peer id"),
            endpoints: vec![
                FakeEndpoint::open(human.clone(), false),
                FakeEndpoint::open(second.clone(), false),
            ],
            default_endpoint: Some(human.clone()),
            queue_bound: 16,
        };
        let (a, b) = FakeNetwork::pair(config(), config());
        let store = HumanStore::open_in_memory(&human, StoreOptions::default())
            .expect("store")
            .speaking_as(second.clone());
        let client = super::client(
            a.clone(),
            a.clone(),
            store,
            ClientConfig {
                client_kind: super::startup::CLIENT_KIND.to_owned(),
                endpoints: vec![second.clone()],
                channels: Vec::new(),
                max_payload_bytes: super::MAX_PAYLOAD_BYTES,
            },
            &human,
        )
        .expect("an empty store")
        .without_status();
        let _ = client.identity_trust().await.expect("read");
        let _ = client
            .set_identity_trust(b.peer().clone(), false)
            .await
            .expect("revoked");
        let log = a.trust_log();
        let ports: std::collections::BTreeSet<u64> = log.iter().map(|(port, _)| *port).collect();
        assert_eq!(ports.len(), 2, "{log:?}");
        for port in ports {
            let first = log.iter().find(|(on, _)| *on == port).map(|(_, call)| call);
            assert_eq!(first, Some(&FakeTrustCall::Seed(human.clone())), "{log:?}");
        }
        assert!(
            log.iter().all(|(_, call)| match call {
                FakeTrustCall::Seed(endpoint) => *endpoint == human,
                FakeTrustCall::EndpointRead(endpoint, _)
                | FakeTrustCall::EndpointSet(endpoint, ..) => *endpoint == second,
                FakeTrustCall::OperatorRead | FakeTrustCall::OperatorSet(..) => false,
            }),
            "{log:?}"
        );
        assert_eq!(a.operator_list(), [b.peer().clone()]);
    }

    /// A run narrowed to an added identity, as `identities rename` narrows
    /// it, writes `card set`'s save under THAT identity's id and leaves
    /// the first identity with no card: the rows are the same ones the
    /// graphical editor's `SetOwnCard` writes for it. Mutation: the rename
    /// not narrowing `profile.endpoints` -- the card lands under the
    /// first identity.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_card_written_as_a_narrowed_identity_lands_under_it() {
        let (_dir, mut profile) = super::startup::tests::resolved(&[]);
        super::startup::tests::add_identity(&profile, "added");
        let added = interweave_test_support::endpoint_keys::endpoint_id("added");
        let first = profile.store_identity.clone();
        assert_ne!(added, first);
        let selector = super::EndpointSelector::parse(added.as_str()).expect("a selector");
        let verb = super::cli::Verb::IdentityRename {
            endpoint: selector,
            card: Some(("Ada".to_owned(), Some("Lovelace".to_owned()))),
            alias: None,
        };
        let renaming = super::renaming_of(&mut profile, &verb)
            .expect("resolved")
            .expect("a rename");
        assert_eq!(renaming.id, added);
        let store = super::startup::open_store(&profile).expect("store");
        let facade = super::facade(&profile, store).expect("facade");
        let mut session = super::session::Session::new(facade, || Some(false)).expect("a session");
        let mut out = String::new();
        // The card's save is the verb's; its echo needs the identity's key,
        // which this profile does not hold, so its result is not the test.
        let _ = super::cards::card_set(
            &mut session,
            "Ada",
            Some("Lovelace"),
            &super::cli::PhotoArg::Keep,
            &mut out,
        )
        .await;
        session.close().await;
        let store = super::startup::open_store_at(
            &profile.paths,
            &profile.store_identity,
            &super::FilesystemCustody,
        )
        .map_err(|(_, f)| f)
        .expect("reopened");
        let card = store.own_card(&added).expect("read").expect("a card");
        assert_eq!(
            (card.name.as_str(), card.surname.as_deref()),
            ("Ada", Some("Lovelace"))
        );
        assert!(store.own_card(&first).expect("read").is_none());
    }

    /// STATE.md, an identity's joined channels: "When an identity's
    /// session opens it joins that identity's rows", and an added identity
    /// "joins its rows alone". A run speaking as an added identity, whose
    /// store holds a stored join of `x` under it and one of `y` under the
    /// first identity, takes a post to `x` and none to `y`. Mutation:
    /// `side` without `joining` -- the post to `x` is not taken.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_run_joins_the_stored_joins_of_the_identity_it_speaks_as_and_no_others() {
        use interweave_human_store::{HumanStore, StoreOptions};
        use interweave_human_transport_client::ClientConfig;
        use interweave_human_ui_model::ConversationKey;
        use interweave_local_client_fake::{FakeConfig, FakeEndpoint, FakeNetwork};
        use interweave_transport_api::ChannelId;
        use std::time::Instant;
        let human = interweave_test_support::endpoint_keys::endpoint_id("human");
        let added = interweave_test_support::endpoint_keys::endpoint_id("added");
        let (own, firsts) = (
            ChannelId::parse("x").expect("a channel"),
            ChannelId::parse("y").expect("a channel"),
        );
        let node = |endpoints: &[&interweave_transport_api::EndpointId]| FakeConfig {
            peer: interweave_profile_identity::ProfileIdentity::generate()
                .transport_identity()
                .expect("peer id"),
            endpoints: endpoints
                .iter()
                .map(|e| FakeEndpoint::open((*e).clone(), false))
                .collect(),
            default_endpoint: Some(human.clone()),
            queue_bound: 16,
        };
        let (a, b) = FakeNetwork::pair(node(&[&human, &added]), node(&[&human]));
        let config = |speaks: &interweave_transport_api::EndpointId, channels: Vec<ChannelId>| {
            ClientConfig {
                client_kind: super::startup::CLIENT_KIND.to_owned(),
                endpoints: vec![speaks.clone()],
                channels,
                max_payload_bytes: super::MAX_PAYLOAD_BYTES,
            }
        };
        let mut store = HumanStore::open_in_memory(&human, StoreOptions::default()).expect("store");
        store.add_channel_join(&firsts, 1).expect("the first's row");
        let mut store = store.speaking_as(added.clone());
        store
            .add_channel_join(&own, 1)
            .expect("the added one's row");
        let side = super::side(
            a.clone(),
            a.clone(),
            store,
            config(&added, Vec::new()),
            &human,
        )
        .expect("the side");
        let mut taker = super::session::Session::new(side, || Some(true)).expect("a session");
        let until = Instant::now() + Duration::from_secs(5);
        assert_eq!(taker.open(until).await, super::session::Opening::Ready);

        let sender = HumanStore::open_in_memory(&human, StoreOptions::default()).expect("store");
        let side = super::side(
            b.clone(),
            b.clone(),
            sender,
            config(&human, vec![own.clone(), firsts.clone()]),
            &human,
        )
        .expect("the side");
        let mut poster = super::session::Session::new(side, || Some(true)).expect("a session");
        let run = super::verbs::Run {
            profile: "test",
            json: false,
            until,
        };
        for channel in [&own, &firsts] {
            let verb = super::cli::Verb::Send {
                conversation: ConversationKey::Channel(channel.clone()),
                text: Some("a post".to_owned()),
                pending: true,
            };
            let mut out = String::new();
            super::verbs::run(&mut poster, &verb, &run, &mut out)
                .await
                .expect("posted");
        }
        poster.close().await;
        taker.settle(until).await;
        let unread = |channel: &ChannelId| {
            taker
                .model()
                .conversations()
                .iter()
                .find(|c| c.key == ConversationKey::Channel(channel.clone()))
                .map(|c| c.unread)
        };
        assert_eq!(unread(&own), Some(1), "its own stored join");
        assert_eq!(unread(&firsts), None, "the first identity's is not joined");
        taker.close().await;
    }

    /// STATE.md: the configuration's channels are the first identity's,
    /// "Leave is not offered for one". A run speaking as the first
    /// identity lists `general` as the configuration's; one speaking as an
    /// added identity does not. Mutation: `side` without
    /// `with_configured_channels` -- the first run's `general` is no
    /// channel of the configuration.
    #[tokio::test(flavor = "multi_thread")]
    async fn the_configurations_channels_are_the_sides_and_go_with_the_first_identity_alone() {
        use interweave_human_ui_model::ChannelStanding;
        use interweave_transport_api::ChannelId;
        let (_dir, mut profile) = super::startup::tests::resolved(&[]);
        super::startup::tests::add_identity(&profile, "added");
        let general = ChannelId::parse("general").expect("a channel");
        profile.channels = vec![general.clone()];
        let standing = |profile: &super::startup::Profile| {
            let store = super::startup::open_store(profile).expect("store");
            let facade = super::facade(profile, store).expect("facade");
            let session = super::session::Session::new(facade, || Some(false)).expect("a session");
            session.model().channel_standing(&general)
        };
        assert_eq!(standing(&profile), Some(ChannelStanding::Settings));
        let mut added = profile.clone();
        super::startup::narrow(
            &mut added,
            &super::EndpointSelector::parse("added").expect("a selector"),
        )
        .expect("an added identity");
        assert_eq!(standing(&added), Some(ChannelStanding::NotHeld));
    }

    /// STATE.md (A 2026-12-05): with two identities held, every verb that
    /// acts as one identity, naming none, is refused as a usage error
    /// naming no identity; named, or with one identity held, it acts. A
    /// verb that does not act as one -- `identities`, `identity show`,
    /// `store`, `peers` -- is admitted with two held and none named. The
    /// verbs and their classes are `cli::every_verbs_line`'s, written from
    /// the documents. Mutations: the bound raised past two -- the two-held
    /// run is admitted; `send` dropped from `cli::acts_as_one_identity` --
    /// it is admitted with two held.
    #[test]
    fn a_verb_acting_as_one_identity_naming_none_is_refused_with_two_held() {
        let verbs: Vec<(super::cli::Verb, bool)> = super::cli::every_verbs_line()
            .into_iter()
            .map(|(words, acts)| {
                let args = ["--profile", "p"]
                    .into_iter()
                    .map(str::to_owned)
                    .chain(words.iter().cloned());
                match super::cli::parse(args) {
                    Ok(super::cli::Command::Run { verb, .. }) => (verb, acts),
                    other => panic!("{words:?}: {other:?}"),
                }
            })
            .collect();
        let (_dir, profile) = super::startup::tests::resolved(&[]);
        for (verb, _) in &verbs {
            super::names_its_identity(&profile, verb, None).expect("one held: acts as it");
        }
        super::startup::tests::add_identity(&profile, "added");
        let named = super::EndpointSelector::parse("added").expect("a selector");
        for (verb, acts) in &verbs {
            match super::names_its_identity(&profile, verb, None) {
                Err(super::Failure::Usage(why)) if *acts => {
                    assert!(why.contains("--endpoint"), "{why}");
                    for id in ["human", "added"] {
                        let id = interweave_test_support::endpoint_keys::endpoint_id(id);
                        assert!(!why.contains(id.as_str()), "{why}");
                    }
                }
                Ok(()) if !*acts => {}
                other => panic!("{verb:?}: {other:?}"),
            }
            if *acts {
                super::names_its_identity(&profile, verb, Some(&named)).expect("named");
            }
        }
    }

    /// `--endpoint` resolves within `startup::held`, the list
    /// `names_its_identity` counts: through `speaking_as`, the path a run
    /// takes, every identity `held` lists, by its alias and by its id, is
    /// the one the run speaks as; a further human endpoint `config.yaml`
    /// authors, which `held` lacks, is refused by alias and by id, as are
    /// an alias and an id nothing names, the run's endpoints untouched.
    /// Mutations: `startup::named` admitting any id `config.yaml` resolves
    /// -- `second` is spoken as; admitting the first identity alone, the
    /// overlay's skipped -- `added` is refused; admitting any id
    /// `config.yaml` does not know -- `nobody`'s id is spoken as.
    #[test]
    fn endpoint_resolves_within_the_held_list_the_refusal_counts() {
        use interweave_test_support::endpoint_keys::endpoint_id;
        let (_dir, profile) = super::startup::tests::resolved(&["second"]);
        super::startup::tests::add_identity(&profile, "added");
        let held = super::startup::held(&profile).expect("held");
        assert_eq!(held, [endpoint_id("human"), endpoint_id("added")]);
        let verb = super::cli::Verb::Status;
        let selector = |text: &str| super::EndpointSelector::parse(text).expect("a selector");
        for (alias, id) in ["human", "added"].into_iter().zip(&held) {
            for text in [alias, id.as_str()] {
                let mut run = profile.clone();
                super::speaking_as(&mut run, &verb, Some(&selector(text))).expect(text);
                assert_eq!(run.endpoints, std::slice::from_ref(id), "{text}");
            }
        }
        let (second, nobody) = (endpoint_id("second"), endpoint_id("nobody"));
        for text in ["second", second.as_str(), "nobody", nobody.as_str()] {
            let mut run = profile.clone();
            match super::speaking_as(&mut run, &verb, Some(&selector(text))) {
                Err(super::Failure::Refused(_)) => {}
                other => panic!("{text}: refused: {other:?}"),
            }
            assert_eq!(run.endpoints, profile.endpoints, "{text}: untouched");
        }
    }

    #[tokio::test]
    async fn a_signal_before_listen_first_polls_its_stop_ends_it_cleanly() {
        let stop = super::stopped().expect("handlers");
        // Raised before `stop` is ever polled: had the handlers waited for
        // the first poll, the default disposition would end this process.
        let raised = std::process::Command::new("kill")
            .args(["-TERM", &std::process::id().to_string()])
            .status()
            .expect("kill runs");
        assert!(raised.success());
        tokio::time::timeout(Duration::from_secs(5), stop)
            .await
            .expect("the signal was caught and ends the wait");
    }

    /// `send -`'s bound is on the read, not only on what was read: a
    /// stdin far past it is refused having read exactly the bound and a
    /// byte, counted at the reader (#495 review F5, F7). Mutations: the
    /// read's `take` removed; its limit loosened.
    #[test]
    fn a_stdin_far_past_its_bound_is_refused_having_read_the_bound_and_a_byte() {
        use std::io::Read as _;
        use std::sync::Arc;
        use std::sync::atomic::{AtomicU64, Ordering};
        struct Counting<R> {
            inner: R,
            read: Arc<AtomicU64>,
        }
        impl<R: std::io::Read> std::io::Read for Counting<R> {
            fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
                let n = self.inner.read(buf)?;
                self.read.fetch_add(n as u64, Ordering::SeqCst);
                Ok(n)
            }
        }
        let read = Arc::new(AtomicU64::new(0));
        let stdin = Counting {
            inner: std::io::repeat(b'a').take(256 << 20),
            read: Arc::clone(&read),
        };
        let answer = super::stdin_text(stdin);
        assert!(matches!(answer, Err((1, _))), "{answer:?}");
        assert_eq!(
            read.load(Ordering::SeqCst),
            super::MAX_SEND_STDIN_BYTES as u64 + 1
        );
    }
}
