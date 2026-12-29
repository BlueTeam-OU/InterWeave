// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The verbs that go through the session: each one scripts what a person
//! would do in the window -- view a conversation, type and press Send,
//! press Cancel on a row, confirm a trust change -- and the model resolves
//! it into the commands the facade carries out. Nothing here calls the
//! facade or the store: what a verb can do is what the model offers.

use std::fmt::Write as _;
use std::future::Future;
use std::time::{Duration, Instant};

use interweave_human_app_core::{Command, Failure as Why, Problem, Update};
use interweave_human_client_api::{ClientEvent, OutboundStatus, SessionState, TrustProblem};
use interweave_human_ui_model::{
    ConversationKey, EntryProblem, Intent, ItemKey, ItemStatus, MessageItem, RowId, TrustInput,
    TrustOutcome, ViewEvent,
};
use interweave_local_client_api::AdminBinding;
use interweave_transport_api::{EndpointId, TransportIdentity};
use serde_json::json;

use crate::Failure;
use crate::cli::{Verb, conversation_text};
use crate::output;
use crate::session::{Opening, STEP, Session};

/// What every verb is given.
pub(crate) struct Run<'a> {
    /// The profile's name, for what is said about it.
    pub(crate) profile: &'a str,
    /// Print JSON lines.
    pub(crate) json: bool,
    /// When waiting ends.
    pub(crate) until: Instant,
}

/// Carry out `verb`, writing what it prints to `out`. `listen` is not
/// one of these: it prints as it goes ([`listen`]).
///
/// # Errors
/// The verb's [`Failure`]; `out` then holds what a script still needs,
/// the id of a message that did not finish.
pub(crate) async fn run<B: interweave_human_transport_client::SessionBinding, A: AdminBinding>(
    s: &mut Session<B, A>,
    verb: &Verb,
    r: &Run<'_>,
    out: &mut String,
) -> Result<(), Failure> {
    match verb {
        Verb::Status => status(s, r, out).await,
        Verb::Conversations => {
            look(s, r).await;
            for c in s.model().conversations() {
                out.push_str(&output::conversation(&c, r.json));
            }
            Ok(())
        }
        // Written as walked when run from `main` ([`stream`]); collected
        // here for a caller that holds the output whole.
        Verb::Messages(_) | Verb::Read { .. } => {
            let mut bytes = Vec::new();
            let result = stream(s, verb, r, &mut bytes).await;
            out.push_str(&String::from_utf8_lossy(&bytes));
            result
        }
        Verb::Send {
            conversation,
            text: Some(text),
            pending,
        } => send(s, r, conversation, text, *pending, out).await,
        Verb::Cancel(id) => row_action(s, r, RowVerb::Cancel, id, out).await,
        Verb::Retry(id) => row_action(s, r, RowVerb::Retry, id, out).await,
        Verb::Unkeep(id) => row_action(s, r, RowVerb::Unkeep, id, out).await,
        Verb::Channels => crate::channels::list(s, r, out).await,
        Verb::ChannelJoin(channel) => crate::channels::join(s, r, channel, out).await,
        Verb::ChannelLeave { channel, confirm } => {
            crate::channels::leave(s, r, channel, *confirm, out).await
        }
        Verb::TrustList => trust_list(s, r, out).await,
        Verb::SetTrust(peer, allowed) => set_trust(s, r, peer, *allowed, out).await,
        Verb::CardShow => crate::cards::card_show(s, r, out).await,
        // Main reads another endpoint's key file; the identity in front,
        // named or not, is the model's.
        Verb::IdentityShow(_) => crate::identity::show(s, r, out).await,
        Verb::CardSet {
            name,
            surname,
            photo,
        } => crate::cards::card_set(s, name, surname.as_deref(), photo, out).await,
        Verb::CardShare(key) => crate::cards::card_share(s, r, key, out).await,
        Verb::Proposals => crate::cards::proposals(s, r, out).await,
        Verb::ProposalsRead {
            conversation,
            accept,
            decline,
        } => {
            let decided = crate::cards::Decided { accept, decline };
            crate::cards::proposals_read(s, r, conversation, &decided, out).await
        }
        Verb::Contacts => crate::cards::contacts(s, r, out).await,
        Verb::ContactShow(id) => crate::cards::contact_show(s, r, id, out).await,
        Verb::ContactRename(id, name) => {
            crate::cards::contact_edit(s, id, Some(name), None, out).await
        }
        Verb::ContactDelete(id) => crate::cards::contact_delete(s, id, out).await,
        Verb::RouteDelete {
            contact,
            peer,
            endpoint,
        } => crate::cards::route_delete(s, contact, peer, endpoint, out).await,
        Verb::RouteMove {
            contact,
            peer,
            endpoint,
            to,
        } => crate::cards::route_move(s, r, (contact, peer, endpoint), to, out).await,
        Verb::ContactPhoto(id, photo) => {
            crate::cards::contact_edit(s, id, None, Some(photo), out).await
        }
        Verb::Send { text: None, .. }
        | Verb::Listen { .. }
        | Verb::PeersList
        | Verb::PeerAdd(_)
        | Verb::PeerAddList(_)
        | Verb::PeerRemove(_)
        | Verb::IdentitiesList
        | Verb::SetEnabled(..)
        | Verb::SetDefault(_)
        | Verb::IdentityCreate { .. }
        | Verb::IdentityRemove { .. }
        | Verb::IdentityRename { .. }
        | Verb::StoreHealth
        | Verb::StoreDiscard(_)
        | Verb::PeersShow
        | Verb::PeersState => Err(Failure::Refused(
            "this verb does not run through the session".to_owned(),
        )),
    }
}

/// Run `verb`, a verb that walks a conversation, writing to `out` a chunk
/// at a time as it walks (architect-cto's 01a18ecf Q6): what is written
/// stays written whatever fails after it.
///
/// # Errors
/// The verb's [`Failure`].
pub(crate) async fn stream<
    B: interweave_human_transport_client::SessionBinding,
    A: AdminBinding,
>(
    s: &mut Session<B, A>,
    verb: &Verb,
    r: &Run<'_>,
    out: &mut dyn std::io::Write,
) -> Result<(), Failure> {
    match verb {
        Verb::Messages(key) => crate::reading::messages(s, r, key, out).await,
        Verb::Read { conversation, keep } => {
            crate::reading::read(s, r, conversation, keep, out).await
        }
        _ => Err(Failure::Refused(
            "this verb does not walk a conversation".to_owned(),
        )),
    }
}

/// Open the session for a verb that reads: what the store holds is shown
/// whether or not it opens, and what the daemon held for this client is
/// handed over first when it does. Why it did not open goes to stderr, for
/// a person; a script reads `status`.
pub(crate) async fn look<B: interweave_human_transport_client::SessionBinding, A: AdminBinding>(
    s: &mut Session<B, A>,
    r: &Run<'_>,
) {
    let opening = s.open(r.until).await;
    if opening == Opening::Ready {
        s.settle(r.until).await;
    } else if let Some(failure) = opening.failure(r.profile) {
        eprintln!(
            "interweave-human: showing what the message store holds: {}",
            failure.message()
        );
    }
}

/// Open the session for a verb that needs it, or fail as it did.
pub(crate) async fn ready<B: interweave_human_transport_client::SessionBinding, A: AdminBinding>(
    s: &mut Session<B, A>,
    r: &Run<'_>,
) -> Result<(), Failure> {
    s.open(r.until).await.failure(r.profile).map_or(Ok(()), Err)
}

/// A command the model side reports as not carried out, as a failure.
pub(crate) fn problems<B: interweave_human_transport_client::SessionBinding, A: AdminBinding>(
    s: &mut Session<B, A>,
) -> Result<(), Failure> {
    s.side()
        .take_problems()
        .into_iter()
        .find_map(problem_failure)
        .map_or(Ok(()), Err)
}

/// A problem the model side reported, as the failure it is said as;
/// `None` for one that fails no verb: the migration row's failed read,
/// which only took away a notice this client does not show
/// (`a_failed_migration_row_read_fails_no_verb`).
pub(crate) fn problem_failure(problem: Problem) -> Option<Failure> {
    let (what, why) = match problem {
        Problem::Command { command, why } => (command_name(&command), why),
        Problem::UnreadNotListed(why) => ("reading the unread messages again", why),
        Problem::CardsNotRead(why) => ("reading the cards and contacts", why),
        Problem::ShareNotRecorded(why) => ("recording a card's share", why),
        Problem::MigratedNotRead(_) => return None,
    };
    Some(match why {
        Why::StorageUnavailable => {
            Failure::Store(format!("{what}: the message store cannot record it now"))
        }
        Why::CopyGone => Failure::Refused(format!("{what}: its content is no longer held")),
        Why::NoSuchRow => Failure::Refused(format!("{what}: no such message any more")),
        Why::Refused => Failure::Refused(format!("{what}: the message store refused it")),
        Why::Corrupt => Failure::Store(format!("{what}: a stored row could not be read back")),
        Why::TooMany => Failure::Refused(format!("{what}: too many on their way")),
        Why::NotACard => Failure::Refused(format!("{what}: no card this build verifies")),
        Why::NoIdentityKey => Failure::Refused(format!("{what}: the identity has no key")),
        Why::CardNotSent => Failure::Refused(format!("{what}: the card could not be sent")),
        Why::OutOfBounds => Failure::Refused(format!("{what}: outside a card's bounds")),
        Why::ProposalChanged => {
            Failure::Refused(format!("{what}: the proposal changed since it was shown"))
        }
        Why::ServiceStopped => Failure::Refused(format!("{what}: the service was not running")),
        Why::AnswerLost => {
            Failure::Refused(format!("{what}: the service stopped before it answered"))
        }
        Why::NotStarted => Failure::Refused(format!("{what}: it waited too long to start")),
        Why::PhotoUnusable => Failure::Refused(format!("{what}: the new photo cannot be used")),
        Why::PhotoNotReady => Failure::Refused(format!("{what}: the new photo was not ready")),
    })
}

const fn command_name(command: &Command) -> &'static str {
    match command {
        Command::Send { .. } => "send",
        Command::MarkRead(_) => "marking read",
        Command::Keep { .. } => "keep",
        Command::Unkeep(_) => "unkeep",
        Command::Retry(_) => "retry",
        Command::Cancel(_) => "cancel",
        Command::Restore(_) => "restore",
        Command::ForgetCancelled(_)
        | Command::ForgetCopy(_)
        | Command::ForgetCard(_)
        | Command::ForgetContact(_)
        | Command::ForgetOwnPhoto => "releasing a held copy",
        Command::PrepareOwnPhoto { .. } => "preparing the card's photo",
        Command::RemoveOwnPhoto => "removing the card's photo",
        Command::JoinChannel(_) => "joining a channel",
        Command::JoinAgain(_) => "joining a channel again",
        Command::Reopen => "reopen",
        Command::RecheckStorage => "re-checking storage",
        Command::ForgetMigrated => "forgetting what the update removed",
        Command::ReadTrust => "reading trust",
        Command::SetTrust(_) => "changing trust",
        Command::ReadAddresses => "reading the addresses",
        Command::ReadOwnAddresses => "reading this device's addresses",
        Command::AddAddresses(_) => "adding addresses",
        Command::RemoveAddress(_) => "removing an address",
        Command::AcceptCard { .. } => "accepting a card",
        Command::DeclineCard(_) => "declining a card",
        Command::UndoCard(_) => "undoing a card's answer",
        Command::RetryKey => "opening the key again",
        // A page, the contacts, a photo or a reply's target, read as a walk
        // or the start asks.
        Command::Window(_) => "reading the store",
        Command::ShareCard(_) | Command::ShareCardWithoutPhoto(_) => "sharing the card",
        Command::SetOwnCard { .. } => "editing the own card",
        Command::RenameContact { .. } => "renaming a contact",
        Command::DeleteContact(_) => "deleting a contact",
        Command::UndoContact { .. } => "undoing a contact's change",
        Command::DeleteRoute { .. } => "deleting a route",
        Command::MoveRoute(_) => "moving a route",
        Command::SetContactPhoto { .. } => "setting a contact's photo",
    }
}

async fn status<B: interweave_human_transport_client::SessionBinding, A: AdminBinding>(
    s: &mut Session<B, A>,
    r: &Run<'_>,
    out: &mut String,
) -> Result<(), Failure> {
    if s.open(r.until).await == Opening::Ready {
        s.settle(r.until).await;
    }
    let model = s.model();
    let no_daemon =
        model.session_notice() == Some(interweave_human_ui_model::SessionNotice::NoDaemon);
    let session = output::session(s.state(), no_daemon);
    let endpoint = match s.state() {
        Some(SessionState::Ready {
            endpoint: Some(endpoint),
        }) => Some(endpoint.as_str().to_owned()),
        _ => None,
    };
    let problem = match s.state() {
        Some(SessionState::Refused { problem }) => Some(output::session_problem(*problem)),
        _ => None,
    };
    let connectivity = output::connectivity(model.connectivity());
    // Unread from the summaries and kept from the store's count, held rows
    // or not; pending from the rows, every pending one being held
    // (architect-cto's 01a18ecf Q1,
    // `status_counts_what_the_store_holds_past_the_held_row_ceiling`).
    let (mut unread, mut pending) = (0, 0);
    for c in model.conversations() {
        unread += c.unread;
        pending += model
            .messages(&c.key)
            .iter()
            .filter(|m| {
                matches!(
                    output::status(&m.status),
                    "sending" | "not-confirmed" | "needs-attention"
                )
            })
            .count();
    }
    let kept = s.side().kept_rows();
    let hidden = s.side().hidden_rows();
    if r.json {
        out.push_str(&output::json_line(&json!({
            "session": session,
            "problem": problem,
            "endpoint": endpoint,
            "connectivity": connectivity,
            "unread": unread,
            "pending": pending,
            "kept": kept,
            "undisplayable": hidden,
        })));
        return Ok(());
    }
    let _ = write!(out, "session       {session}");
    if let Some(endpoint) = &endpoint {
        let _ = write!(out, " (endpoint {endpoint})");
    }
    if let Some(problem) = problem {
        let _ = write!(out, " ({problem})");
    }
    let _ = writeln!(out);
    let _ = writeln!(out, "connectivity  {connectivity}");
    let _ = writeln!(out, "unread        {unread}");
    let _ = writeln!(out, "pending       {pending}");
    let _ = writeln!(out, "kept          {kept}");
    if hidden > 0 {
        let _ = writeln!(out, "undisplayable {hidden}");
    }
    Ok(())
}

/// Keep `to_keep`, read in this run, each beside its place among the
/// `--keep` ids: a message kept already is what was asked.
pub(crate) async fn keep_after_read<
    B: interweave_human_transport_client::SessionBinding,
    A: AdminBinding,
>(
    s: &mut Session<B, A>,
    to_keep: &[(usize, ItemKey)],
) -> Result<(), Failure> {
    problems(s)?;
    let mut intents = Vec::new();
    for &(n, item) in to_keep {
        let actions = s.model().actions(item);
        if let Some(keep) = actions.iter().find(|i| matches!(i, Intent::Keep { .. })) {
            intents.push(keep.clone());
        } else if !actions.iter().any(|i| matches!(i, Intent::Unkeep(_))) {
            return Err(Failure::Refused(format!(
                "--keep number {}: that message cannot be kept",
                n + 1
            )));
        }
    }
    if !intents.is_empty() {
        s.will(move |_| intents.into_iter().map(ViewEvent::Intent).collect());
        s.step().await;
        problems(s)?;
    }
    Ok(())
}

async fn send<B: interweave_human_transport_client::SessionBinding, A: AdminBinding>(
    s: &mut Session<B, A>,
    r: &Run<'_>,
    key: &ConversationKey,
    text: &str,
    pending: bool,
    out: &mut String,
) -> Result<(), Failure> {
    if text.is_empty() {
        return Err(Failure::Refused("an empty message is not sent".to_owned()));
    }
    ready(s, r).await?;
    let (typed, pressed, draft) = (key.clone(), key.clone(), text.to_owned());
    s.will(move |_| vec![ViewEvent::DraftChanged { key: typed, draft }]);
    s.will(move |m| {
        m.send_draft(&pressed)
            .map(ViewEvent::Intent)
            .into_iter()
            .collect()
    });
    s.step().await;
    problems(s)?;
    let mut row = None;
    for update in s.take_updates() {
        match update {
            Update::SendRefused { error, .. } => {
                return Err(Failure::Refused(format!(
                    "the message was not sent: {}",
                    output::send_error(&error)
                )));
            }
            Update::Sent { row: sent, .. } => row = Some(sent),
            _ => {}
        }
    }
    let row = row.ok_or_else(|| Failure::Refused("the message was not sent".to_owned()))?;
    let item = s
        .model()
        .item_named(&format!("p{}", row.get()))
        .ok_or_else(|| Failure::Refused("the message sent is not shown".to_owned()))?;
    until_done(s, r, key, item, pending, out).await
}

/// Turn until `item`, an outbound message, is accepted or published, needs
/// the person, or `--wait` ends: its id and status are printed whichever.
async fn until_done<B: interweave_human_transport_client::SessionBinding, A: AdminBinding>(
    s: &mut Session<B, A>,
    r: &Run<'_>,
    key: &ConversationKey,
    item: ItemKey,
    pending: bool,
    out: &mut String,
) -> Result<(), Failure> {
    loop {
        let status = s
            .model()
            .messages(key)
            .into_iter()
            .find(|m| m.key == item)
            .map(|m| m.status);
        let Some(status) = status else {
            return Err(Failure::Refused(format!("{item} is no longer shown")));
        };
        let token = output::status(&status);
        let line = |out: &mut String| {
            if r.json {
                out.push_str(&output::json_line(
                    &json!({ "id": item.to_string(), "status": token }),
                ));
            } else {
                let _ = writeln!(out, "{item} {token}");
            }
        };
        match &status {
            ItemStatus::Outbound(OutboundStatus::Accepted { .. } | OutboundStatus::Published) => {
                line(out);
                return Ok(());
            }
            // `--no-pending` (G4): a send that will not be accepted by the
            // end of `--wait` is cancelled -- RETENTION.md's explicit cancel,
            // with no Undo -- so no later run sends it. One held for
            // attention is among them: the next run's facade attempts every
            // pending row again, attention or not.
            ItemStatus::Outbound(OutboundStatus::NeedsAttention { .. }) if !pending => {
                return cancel_unaccepted(s, r, key, item, out).await;
            }
            ItemStatus::Outbound(OutboundStatus::NeedsAttention { problem, .. }) => {
                line(out);
                return Err(Failure::Refused(format!(
                    "{item} needs attention ({}): retry or cancel it",
                    output::send_problem(*problem)
                )));
            }
            ItemStatus::Outbound(OutboundStatus::Cancelled { .. }) => {
                line(out);
                return Err(Failure::Refused(format!("{item} was cancelled")));
            }
            _ if Instant::now() >= r.until && !pending => {
                return cancel_unaccepted(s, r, key, item, out).await;
            }
            _ if Instant::now() >= r.until => {
                line(out);
                return Err(Failure::Pending(format!(
                    "{item} is still on its way: it stays pending in the message store, and \
                     the next client to open the session sends it again"
                )));
            }
            _ => {}
        }
        s.step().await;
        tokio::time::sleep(STEP).await;
    }
}

/// `--no-pending`'s end: `item`, still on its way, is cancelled. One the
/// transport accepted while the cancel was asked is said as accepted; one
/// the cancel did not reach is said as it stands, pending.
async fn cancel_unaccepted<
    B: interweave_human_transport_client::SessionBinding,
    A: AdminBinding,
>(
    s: &mut Session<B, A>,
    r: &Run<'_>,
    key: &ConversationKey,
    item: ItemKey,
    out: &mut String,
) -> Result<(), Failure> {
    // The cancel carried out is the row gone from the store (the `cancel`
    // verb's rule); its `Cancelled` event may follow a step later.
    let mut cancelled = false;
    if let Some(cancel) = s
        .model()
        .actions(item)
        .into_iter()
        .find(|i| matches!(i, Intent::Cancel(_)))
    {
        s.will(move |_| vec![ViewEvent::Intent(cancel)]);
        s.step().await;
        problems(s)?;
        cancelled = true;
    }
    let status = s
        .model()
        .messages(key)
        .into_iter()
        .find(|m| m.key == item)
        .map(|m| m.status);
    let (token, pending) = match &status {
        Some(ItemStatus::Outbound(OutboundStatus::Accepted { .. } | OutboundStatus::Published)) => {
            ("accepted", false)
        }
        Some(ItemStatus::Outbound(OutboundStatus::Cancelled { .. })) => ("cancelled", false),
        _ if cancelled => ("cancelled", false),
        Some(other) => (output::status(other), true),
        None => ("unknown", true),
    };
    if r.json {
        out.push_str(&output::json_line(
            &json!({ "id": item.to_string(), "status": token, "pending": pending }),
        ));
    } else {
        let _ = writeln!(out, "{item} {token}");
    }
    match (token, pending) {
        ("accepted", _) => Ok(()),
        (_, false) => Err(Failure::Refused(format!(
            "{item} was not accepted within --wait and is cancelled: no later run sends it"
        ))),
        // Never said as cancelled while it is not: a later run sends it.
        (_, true) => Err(Failure::Pending(format!(
            "{item} could not be cancelled: it stays pending in the message store, and the \
             next client to open the session sends it again"
        ))),
    }
}

#[derive(Clone, Copy)]
enum RowVerb {
    Cancel,
    Retry,
    Unkeep,
}

async fn row_action<B: interweave_human_transport_client::SessionBinding, A: AdminBinding>(
    s: &mut Session<B, A>,
    r: &Run<'_>,
    verb: RowVerb,
    id: &str,
    out: &mut String,
) -> Result<(), Failure> {
    if matches!(verb, RowVerb::Retry) {
        ready(s, r).await?;
    }
    let held = s.model().item_named(id);
    let held = match held {
        None if matches!(verb, RowVerb::Unkeep) => walked_to(s, id).await?,
        held => held,
    };
    let item = held.ok_or_else(|| Failure::Refused("no message held has that id".to_owned()))?;
    let offered = s.model().actions(item).into_iter().find(|i| {
        matches!(
            (verb, i),
            (RowVerb::Cancel, Intent::Cancel(_))
                | (RowVerb::Retry, Intent::Retry(_))
                | (RowVerb::Unkeep, Intent::Unkeep(_))
        )
    });
    // Opening the session attempts every pending message: one it sent
    // before a retry was asked is what the retry was for.
    if offered.is_none()
        && matches!(verb, RowVerb::Retry)
        && let Some(key) = conversation_of(s, item)
        && s.model().messages(&key).iter().any(|m| {
            m.key == item
                && matches!(
                    m.status,
                    ItemStatus::Outbound(
                        OutboundStatus::Accepted { .. } | OutboundStatus::Published
                    )
                )
        })
    {
        return until_done(s, r, &key, item, true, out).await;
    }
    let intent = offered.ok_or_else(|| {
        Failure::Refused(format!(
            "{item} cannot be {} now",
            match verb {
                RowVerb::Cancel => "cancelled",
                RowVerb::Retry => "retried",
                RowVerb::Unkeep => "unkept",
            }
        ))
    })?;
    s.will(move |_| vec![ViewEvent::Intent(intent)]);
    s.step().await;
    problems(s)?;
    let done = match verb {
        RowVerb::Retry => {
            let key = conversation_of(s, item)
                .ok_or_else(|| Failure::Refused(format!("{item} is no longer shown")))?;
            return until_done(s, r, &key, item, true, out).await;
        }
        RowVerb::Cancel => "cancelled",
        RowVerb::Unkeep => "unkept",
    };
    if r.json {
        out.push_str(&output::json_line(
            &json!({ "id": item.to_string(), "status": done }),
        ));
    } else {
        let _ = writeln!(out, "{item} {done}");
    }
    Ok(())
}

/// The item named `id`, a kept row the model does not hold: each
/// conversation walked, the first pass alone, until a page brings it,
/// and left open so it stays held (architect-cto's 01a18ecf Q2). The
/// first pass reads nothing
/// (`an_unkeep_of_a_row_older_than_the_held_row_ceiling_reads_nothing`).
///
/// # Errors
/// [`Failure::Store`] when a page of a conversation cannot be read.
async fn walked_to<B: interweave_human_transport_client::SessionBinding, A: AdminBinding>(
    s: &mut Session<B, A>,
    id: &str,
) -> Result<Option<ItemKey>, Failure> {
    let keys: Vec<ConversationKey> = s
        .model()
        .conversations()
        .into_iter()
        .map(|c| c.key)
        .collect();
    for key in keys {
        let mut walk = crate::walk::Walk::open(s, &key);
        while !walk.past_the_top() {
            walk.advance(s).await?;
            if let Some(item) = s.model().item_named(id) {
                return Ok(Some(item));
            }
        }
        walk.close(s);
    }
    Ok(None)
}

/// The conversation `item` is shown in.
fn conversation_of<B: interweave_human_transport_client::SessionBinding, A: AdminBinding>(
    s: &Session<B, A>,
    item: ItemKey,
) -> Option<ConversationKey> {
    s.model()
        .conversations()
        .into_iter()
        .map(|c| c.key)
        .find(|k| s.model().messages(k).iter().any(|m| m.key == item))
}

fn trust_failure(problem: TrustProblem) -> Failure {
    match problem {
        TrustProblem::Unavailable => {
            Failure::Unreachable("the daemon's admin socket did not answer".to_owned())
        }
        TrustProblem::NotPermitted => {
            Failure::Refused("this client may not administer trust on this daemon".to_owned())
        }
        TrustProblem::Refused => Failure::Refused("the daemon refused the change".to_owned()),
        TrustProblem::Incompatible => Failure::Refused(
            "the daemon and this client share no version of the trust methods: \
             is the daemon another release?"
                .to_owned(),
        ),
        TrustProblem::Internal => Failure::Refused("the daemon failed to answer".to_owned()),
    }
}

/// Turn until the trust settings wait for nothing, or `--wait` ends.
async fn trust_settled<B: interweave_human_transport_client::SessionBinding, A: AdminBinding>(
    s: &mut Session<B, A>,
    r: &Run<'_>,
) -> Result<(), Failure> {
    loop {
        s.step().await;
        let trust = s.model().trust_settings();
        if !trust.reading() && trust.in_flight().is_none() {
            return Ok(());
        }
        if Instant::now() >= r.until {
            return Err(Failure::Unreachable(
                "the daemon did not answer in time".to_owned(),
            ));
        }
        tokio::time::sleep(STEP).await;
    }
}

/// Read the identity's trusted peers into the trust settings, as opening
/// them does.
async fn trust_opened<B: interweave_human_transport_client::SessionBinding, A: AdminBinding>(
    s: &mut Session<B, A>,
    r: &Run<'_>,
) -> Result<(), Failure> {
    s.will(|_| vec![ViewEvent::Trust(TrustInput::Opened)]);
    trust_settled(s, r).await?;
    let trust = s.model().trust_settings();
    if trust.list().is_some() {
        return Ok(());
    }
    Err(match trust.outcome().0 {
        Some(TrustOutcome::Problem(p) | TrustOutcome::NotReadAgain(p)) => trust_failure(*p),
        _ => Failure::Refused("the identity's trusted peers were not read".to_owned()),
    })
}

async fn trust_list<B: interweave_human_transport_client::SessionBinding, A: AdminBinding>(
    s: &mut Session<B, A>,
    r: &Run<'_>,
    out: &mut String,
) -> Result<(), Failure> {
    trust_opened(s, r).await?;
    let Some(list) = s.model().trust_settings().list() else {
        return Err(Failure::Refused(
            "the identity's trusted peers were not read".to_owned(),
        ));
    };
    // No origin: every row of an identity's set is its own, the seeded
    // ones included (design/2026-11-04-identities.md §16 Q5).
    for row in &list.allowed {
        if r.json {
            out.push_str(&output::json_line(&json!({ "peer": row.peer.as_str() })));
        } else {
            let _ = writeln!(out, "{}", row.peer.as_str());
        }
    }
    Ok(())
}

async fn set_trust<B: interweave_human_transport_client::SessionBinding, A: AdminBinding>(
    s: &mut Session<B, A>,
    r: &Run<'_>,
    peer: &TransportIdentity,
    allowed: bool,
    out: &mut String,
) -> Result<(), Failure> {
    trust_opened(s, r).await?;
    let said = |out: &mut String, already: bool| {
        let _ = writeln!(
            out,
            "{} {}{}",
            if allowed { "allowed" } else { "revoked" },
            peer.as_str(),
            if already { " (already)" } else { "" }
        );
    };
    let listed = s
        .model()
        .trust_settings()
        .list()
        .is_some_and(|l| l.allows(peer));
    if listed == allowed {
        said(out, true);
        return Ok(());
    }
    let before = s.model().trust_settings().outcome().1;
    let shown = peer.clone();
    s.will(move |_| {
        if allowed {
            vec![
                ViewEvent::Trust(TrustInput::EntryChanged(shown.as_str().to_owned())),
                ViewEvent::Trust(TrustInput::ProposeAllow),
            ]
        } else {
            vec![ViewEvent::Trust(TrustInput::ProposeRevoke(shown))]
        }
    });
    // Confirmed only as the model shows it: the change the person would
    // see on the confirmation, never one this verb built.
    s.will(|m| {
        m.trust_settings()
            .pending()
            .cloned()
            .map(|change| vec![ViewEvent::Trust(TrustInput::Confirm(change))])
            .unwrap_or_default()
    });
    trust_settled(s, r).await?;
    let trust = s.model().trust_settings();
    if trust.list().is_some_and(|l| l.allows(peer) == allowed) {
        said(out, false);
        return Ok(());
    }
    let (outcome, count) = trust.outcome();
    Err(match outcome.filter(|_| count != before) {
        Some(TrustOutcome::Entry(EntryProblem::OwnIdentity)) => {
            Failure::Refused("that is this profile's own identity".to_owned())
        }
        Some(TrustOutcome::Unconfirmed(_)) => Failure::Refused(
            "the daemon did not confirm the change, which may have been made: \
             read the list again"
                .to_owned(),
        ),
        Some(TrustOutcome::Superseded(_)) => Failure::Refused(
            "the change was not made: a later change of this peer from another \
             admin connection stands"
                .to_owned(),
        ),
        Some(TrustOutcome::Problem(p) | TrustOutcome::NotReadAgain(p)) => trust_failure(*p),
        _ => Failure::Refused("the change was not made".to_owned()),
    })
}

/// The endpoint this session's lease holds, while it holds one.
fn leased<B: interweave_human_transport_client::SessionBinding, A: AdminBinding>(
    s: &Session<B, A>,
) -> Option<&EndpointId> {
    match s.state() {
        Some(SessionState::Ready { endpoint }) => endpoint.as_ref(),
        _ => None,
    }
}

/// One event `listen` prints, or `None` for what it does not.
fn event_line<B: interweave_human_transport_client::SessionBinding, A: AdminBinding>(
    s: &Session<B, A>,
    update: &Update,
    json: bool,
) -> Option<String> {
    let model = s.model();
    let (event, fields) = match update {
        // The local endpoint that received it: the one this session's lease
        // holds, beside the author and the peer's endpoint (G6).
        // Built from the update, not from the rows the model holds: a
        // conversation not open holds none of them
        // (`listen_prints_a_message_and_a_card_for_a_conversation_not_open`).
        Update::Received(received) => {
            let key = crate::walk::conversation_of(&received.origin);
            return Some(item_line(
                &key,
                &model.message_of(received),
                json,
                leased(s).map(EndpointId::as_str),
            ));
        }
        Update::ReceivedCard(card) => {
            // Said as the proposals list says it, read by no one: the card
            // stays unread for `proposals read`.
            let key = ConversationKey::Direct {
                peer: card.peer.clone(),
                endpoint: Some(card.endpoint.clone()),
            };
            let item = model.proposal_item(card);
            return Some(crate::cards::proposal_line(&item, &key, "unread", json));
        }
        Update::Client(ClientEvent::Outbound(update)) => (
            "outbound",
            outbound_fields(update.row, &ItemStatus::Outbound(update.status.clone())),
        ),
        Update::Client(ClientEvent::Session(state)) => {
            let no_daemon =
                model.session_notice() == Some(interweave_human_ui_model::SessionNotice::NoDaemon);
            (
                "session",
                json!({ "session": output::session(Some(state), no_daemon) }),
            )
        }
        Update::Client(ClientEvent::Connectivity(c)) => (
            "connectivity",
            json!({ "connectivity": output::connectivity(*c) }),
        ),
        Update::Client(ClientEvent::PeerPath { peer, path }) => (
            "path",
            json!({ "peer": peer.as_str(), "path": path.label() }),
        ),
        Update::Client(ClientEvent::PeerDisconnected { peer }) => {
            ("disconnected", json!({ "peer": peer.as_str() }))
        }
        _ => return None,
    };
    if json {
        let mut value = fields;
        value["event"] = json!(event);
        return Some(output::json_line(&value));
    }
    let mut line = event.to_owned();
    if let Some(map) = fields.as_object() {
        // A field with no value (an outbound `problem` while there is
        // none) is left out of the line, not printed empty.
        for value in map.values().filter_map(serde_json::Value::as_str) {
            line.push(' ');
            line.push_str(&output::one_line(value));
        }
    }
    line.push('\n');
    Some(line)
}

/// An outbound event's fields: the row's id, its status, and the send
/// problem it carries (G5) -- `null` when it carries none, so a script
/// reads one shape.
fn outbound_fields(row: RowId, status: &ItemStatus) -> serde_json::Value {
    json!({
        "id": format!("p{}", row.get()),
        "status": output::status(status),
        "problem": output::outbound_problem(status),
    })
}

/// The conversation the item named `name` (`u<row>`, `p<row>`) is in.
fn conversation_of_item<B: interweave_human_transport_client::SessionBinding, A: AdminBinding>(
    s: &Session<B, A>,
    name: &str,
) -> Option<ConversationKey> {
    let model = s.model();
    let item = model.item_named(name)?;
    model
        .conversations()
        .into_iter()
        .find(|c| model.messages(&c.key).iter().any(|m| m.key == item))
        .map(|c| c.key)
}

/// The event `update` is printed as and what it is about, for `listen`'s
/// filter: the conversation it names, a peer's event that peer (with no
/// endpoint), `None` for this node's own. `None` whole for an update that
/// prints no event.
fn listen_about<B: interweave_human_transport_client::SessionBinding, A: AdminBinding>(
    s: &Session<B, A>,
    update: &Update,
) -> Option<(&'static str, Option<ConversationKey>)> {
    let peer = |peer: &TransportIdentity| ConversationKey::Direct {
        peer: peer.clone(),
        endpoint: None,
    };
    Some(match update {
        Update::Received(received) => (
            "message",
            Some(crate::walk::conversation_of(&received.origin)),
        ),
        Update::ReceivedCard(card) => (
            "proposal",
            Some(ConversationKey::Direct {
                peer: card.peer.clone(),
                endpoint: Some(card.endpoint.clone()),
            }),
        ),
        Update::Client(ClientEvent::Outbound(o)) => (
            "outbound",
            conversation_of_item(s, &format!("p{}", o.row.get())),
        ),
        Update::Client(ClientEvent::Session(_)) => ("session", None),
        Update::Client(ClientEvent::Connectivity(_)) => ("connectivity", None),
        Update::Client(ClientEvent::PeerPath { peer: p, .. }) => ("path", Some(peer(p))),
        Update::Client(ClientEvent::PeerDisconnected { peer: p }) => {
            ("disconnected", Some(peer(p)))
        }
        _ => return None,
    })
}

/// The `message` event of unread row `row`, naming `local_endpoint` as
/// the endpoint that received it, or `None` when the model does not
/// show the row.
fn message_line<B: interweave_human_transport_client::SessionBinding, A: AdminBinding>(
    s: &Session<B, A>,
    row: RowId,
    json: bool,
    local_endpoint: Option<&str>,
) -> Option<String> {
    let model = s.model();
    let item = model.item_named(&format!("u{}", row.get()))?;
    let (key, message) = model.conversations().into_iter().find_map(|c| {
        model
            .messages(&c.key)
            .into_iter()
            .find(|m| m.key == item)
            .map(|m| (c.key, m))
    })?;
    Some(item_line(&key, &message, json, local_endpoint))
}

/// The `message` event of `message`, in conversation `key`.
fn item_line(
    key: &ConversationKey,
    message: &MessageItem,
    json: bool,
    local_endpoint: Option<&str>,
) -> String {
    if !json {
        return format!(
            "message {}\n{}",
            conversation_text(key),
            output::message(message, false)
        );
    }
    let mut value = output::message_value(message);
    value["event"] = json!("message");
    value["conversation"] = json!(conversation_text(key));
    value["local_endpoint"] = json!(local_endpoint);
    output::json_line(&value)
}

/// How `listen` runs: its output form, whether it consumes what it
/// prints, and the input lines it sends from.
pub(crate) struct ListenMode {
    /// One JSON object per line.
    pub(crate) json: bool,
    /// Each message marked read, not kept, once its line is written and
    /// flushed (G3). A line that cannot be written leaves its message
    /// unread.
    pub(crate) consume: bool,
    /// JSON lines to send over the lease listen holds (G1); the channel
    /// closing at EOF ends the input, never listen. Bounded
    /// ([`INPUT_QUEUE`]); listen holds one line taken from it at a time.
    pub(crate) input: Option<tokio::sync::mpsc::Receiver<InputLine>>,
    /// What is printed, and so consumed (G7).
    pub(crate) filter: crate::cli::ListenFilter,
}

/// One line `listen --input` read: its text, or why it could not be read
/// as text, which is answered `input-refused` like any line it cannot read.
pub(crate) type InputLine = Result<String, String>;

/// The most bytes one `listen --input` line may hold before its newline,
/// checked as the bytes arrive, before UTF-8 and JSON: a line past it is
/// drained through its newline, kept nowhere, and refused.
///
/// Derived from the largest legal input, so it moves with it: a
/// message's text is at most the envelope's decompressed ceiling, which
/// JSON's worst escaping (`\u00XX` for a byte) makes six times as long,
/// beside the line's other fields -- 1,245,184 bytes today, the figure
/// the README states (#495 review F4).
pub(crate) const MAX_INPUT_LINE_BYTES: usize =
    6 * interweave_human_chat_protocol::MAX_DECOMPRESSED_BYTES + INPUT_ROOM_BYTES;

/// The line's fields beside the text: the conversation, the endpoint,
/// the `ref` and the JSON around them.
const INPUT_ROOM_BYTES: usize = 64 << 10;

// The README states this figure: a ceiling that moves fails here until it
// is changed there too.
const _: () = assert!(MAX_INPUT_LINE_BYTES == 1_245_184);

/// The most bytes an input line's `ref` may take, serialised as listen
/// echoes it: one is kept for every row the line's send left pending, so
/// what the refs hold is this times the store's pending rows
/// (`a_ref_past_its_cap_is_refused_and_one_at_it_is_echoed`).
pub(crate) const MAX_INPUT_REF_BYTES: usize = 256;

/// The lines read and not yet taken by `listen`: past it the reading
/// thread waits, so a producer faster than the sends holds the pipe, not
/// this process's memory (`a_reader_ahead_of_listen_waits_rather_than_growing`).
pub(crate) const INPUT_QUEUE: usize = 4;

/// Read `reader`'s lines into `lines` until EOF, or until a read fails or
/// the receiver is gone, waiting while [`INPUT_QUEUE`] lines are not yet
/// taken. A line that is not UTF-8, or longer than
/// [`MAX_INPUT_LINE_BYTES`], is passed on as a refusal and the reading
/// goes on: one bad line never silences those after it
/// (`a_line_that_is_not_utf8_is_refused_and_the_next_is_read`,
/// `a_line_past_the_ceiling_is_refused_and_the_next_is_read`).
///
/// BLOCKS; run it on a thread of its own, never on the runtime.
pub(crate) fn read_input(
    reader: impl std::io::BufRead,
    lines: &tokio::sync::mpsc::Sender<InputLine>,
) {
    read_input_under(reader, lines, MAX_INPUT_LINE_BYTES);
}

/// [`read_input`] under another ceiling: the tests', at a size a test can
/// cross.
pub(crate) fn read_input_under(
    mut reader: impl std::io::BufRead,
    lines: &tokio::sync::mpsc::Sender<InputLine>,
    ceiling: usize,
) {
    loop {
        let mut bytes = Vec::new();
        let mut seen = false;
        let mut over = false;
        let mut ended = false;
        loop {
            let buf = match reader.fill_buf() {
                Ok(buf) => buf,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(e) => {
                    eprintln!("interweave-human: stdin: {e}; no more input is read");
                    return;
                }
            };
            if buf.is_empty() {
                break;
            }
            seen = true;
            let (content, taken) = match buf.iter().position(|b| *b == b'\n') {
                Some(at) => {
                    ended = true;
                    (at, at + 1)
                }
                None => (buf.len(), buf.len()),
            };
            if !over && bytes.len() + content > ceiling {
                over = true;
                bytes = Vec::new();
            }
            if !over {
                bytes.extend_from_slice(&buf[..content]);
            }
            reader.consume(taken);
            if ended {
                break;
            }
        }
        if !seen {
            return;
        }
        // As `BufRead::lines` ends a line: "\n" or "\r\n".
        if ended && bytes.last() == Some(&b'\r') {
            bytes.pop();
        }
        let line = if over {
            Err(format!("longer than {ceiling} bytes"))
        } else {
            String::from_utf8(bytes).map_err(|_| "not UTF-8 text".to_owned())
        };
        if lines.blocking_send(line).is_err() {
            return;
        }
    }
}

/// The longest `wait_ms` an input line may give a `"pending": false`
/// send: one day.
pub(crate) const MAX_INPUT_WAIT: Duration = Duration::from_hours(24);

/// One input line `listen --input` sends, as read.
struct InputSend {
    conversation: ConversationKey,
    text: String,
    reference: serde_json::Value,
    /// `"pending": false`: how long the send may take to be accepted
    /// before its cancel is asked. `None` leaves it pending, as `send`.
    unpending: Option<Duration>,
}

/// An input line read, or why it is refused with the `ref` it carried.
fn input_send<B: interweave_human_transport_client::SessionBinding, A: AdminBinding>(
    s: &Session<B, A>,
    line: &str,
) -> Result<InputSend, (serde_json::Value, String)> {
    let value: serde_json::Value = serde_json::from_str(line)
        .map_err(|_| (serde_json::Value::Null, "not a JSON object".to_owned()))?;
    let send = value.get("send").filter(|v| v.is_object());
    let reference = send
        .and_then(|v| v.get("ref"))
        .cloned()
        .unwrap_or(serde_json::Value::Null);
    // A ref not taken cannot be echoed: refused with none.
    if serde_json::to_string(&reference).map_or(usize::MAX, |r| r.len()) > MAX_INPUT_REF_BYTES {
        return Err((
            serde_json::Value::Null,
            format!("a ref longer than {MAX_INPUT_REF_BYTES} bytes"),
        ));
    }
    let refused = |why: &str| (reference.clone(), why.to_owned());
    let send = send.ok_or_else(|| refused("not a send: {\"send\": {...}}"))?;
    let conversation = send
        .get("conversation")
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| refused("no conversation"))?;
    let conversation = crate::cli::conversation(conversation).map_err(|e| refused(&e))?;
    let text = send
        .get("text")
        .and_then(serde_json::Value::as_str)
        .filter(|t| !t.is_empty())
        .ok_or_else(|| refused("no text, or an empty one"))?;
    // One lease, one source endpoint: a line may name it, never another
    // (G2), since this session sends as the endpoint it holds.
    if let Some(named) = send.get("endpoint") {
        let held = leased(s).map(EndpointId::as_str);
        if named.as_str() != held {
            return Err(refused("this listen holds another endpoint"));
        }
    }
    let pending = match send.get("pending") {
        None => true,
        Some(v) => v
            .as_bool()
            .ok_or_else(|| refused("\"pending\" is neither true nor false"))?,
    };
    // Checked whether or not it is used, so a line that is refused with
    // `"pending": false` is refused without it too.
    let wait = match send.get("wait_ms") {
        None => crate::cli::DEFAULT_WAIT,
        Some(v) => v
            .as_u64()
            .map(Duration::from_millis)
            .filter(|wait| *wait <= MAX_INPUT_WAIT)
            .ok_or_else(|| refused("\"wait_ms\" is not a count of milliseconds up to a day"))?,
    };
    Ok(InputSend {
        conversation,
        text: text.to_owned(),
        reference,
        unpending: (!pending).then_some(wait),
    })
}

/// Write `line` and flush it: `Ok(false)` when the reader went away,
/// which ends `listen` as a stop does.
fn put(out: &mut dyn std::io::Write, line: &str) -> Result<bool, Failure> {
    match out.write_all(line.as_bytes()).and_then(|()| out.flush()) {
        Ok(()) => Ok(true),
        Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => Ok(false),
        Err(e) => Err(Failure::Refused(format!("stdout: {e}"))),
    }
}

/// What `listen --consume` has done with the store's unread rows, so
/// that each is printed once and decided once.
#[derive(Default)]
struct Consumed {
    /// Unread message rows printed: each is marked read, and never printed
    /// again by a later drain of the store.
    printed: std::collections::HashSet<RowId>,
    /// Proposals asked to be declined, by row, with the line that says so:
    /// printed once the decline is carried out.
    declining: std::collections::HashMap<RowId, String>,
    /// Proposals whose decline was answered, done or failed: not asked again
    /// this run.
    decided: std::collections::HashSet<RowId>,
}

/// A drain's chunk of `key`: each unread message the filter prints, its
/// line queued with the rows it reads once written, unless printed or
/// queued already; each proposal it prints, declined.
#[allow(
    clippy::too_many_arguments,
    reason = "listen's state, borrowed apart for one chunk"
)]
fn drained<B: interweave_human_transport_client::SessionBinding, A: AdminBinding>(
    s: &Session<B, A>,
    key: &ConversationKey,
    anchors: &[interweave_human_ui_model::Anchor],
    filter: &crate::cli::ListenFilter,
    json: bool,
    queued: &std::collections::HashSet<RowId>,
    consumed: &mut Consumed,
    lines: &mut Vec<(String, Vec<RowId>)>,
    decline: &mut Vec<RowId>,
) {
    use interweave_human_ui_model::Anchor;
    let model = s.model();
    for anchor in anchors {
        match *anchor {
            Anchor::Item(item) => {
                if !filter.passes("message", Some(key)) {
                    continue;
                }
                let rows: Vec<RowId> = model
                    .items_viewed(&[item])
                    .into_iter()
                    .filter_map(|i| match i {
                        Intent::MarkRead(row) => Some(row),
                        _ => None,
                    })
                    .filter(|row| !consumed.printed.contains(row) && !queued.contains(row))
                    .collect();
                if let Some(line) = rows
                    .first()
                    .and_then(|row| message_line(s, *row, json, None))
                {
                    lines.push((line, rows));
                }
            }
            Anchor::Card(row) => {
                if !filter.passes("proposal", Some(key))
                    || consumed.declining.contains_key(&row)
                    || consumed.decided.contains(&row)
                    || !model.card_actions(row).contains(&Intent::DeclineCard(row))
                {
                    continue;
                }
                if let Some(p) = model.proposals(key).into_iter().find(|p| p.row == row) {
                    let said = crate::cards::proposal_line(&p, key, "declined", json);
                    consumed.declining.insert(row, said);
                    decline.push(row);
                }
            }
        }
    }
}

/// `listen --consume`'s drain of what the store holds unread: each
/// conversation with an unread row the filter may print, walked oldest
/// first, one at a time, its walk's steps standing for listen's own
/// (`listen_consume_drains_a_conversation_past_the_held_row_ceiling`).
struct Drain {
    queue: std::collections::VecDeque<ConversationKey>,
    walk: Option<crate::walk::Walk>,
    /// The store was relisted during the drain: every conversation is
    /// drained again once this pass ends.
    again: bool,
}

impl Drain {
    /// A drain of every conversation the summaries count an unread row
    /// in, or that holds a proposal, that `filter` prints a message or a
    /// proposal of.
    fn of<B: interweave_human_transport_client::SessionBinding, A: AdminBinding>(
        s: &Session<B, A>,
        filter: &crate::cli::ListenFilter,
    ) -> Self {
        let model = s.model();
        let mut keys: Vec<ConversationKey> = model
            .conversations()
            .into_iter()
            .filter(|c| c.unread > 0)
            .map(|c| c.key)
            // A conversation holding a proposal and no message yet.
            .chain(model.proposal_conversations())
            .filter(|k| filter.passes("message", Some(k)) || filter.passes("proposal", Some(k)))
            .collect();
        keys.sort();
        keys.dedup();
        let queue = keys.into();
        Self {
            queue,
            walk: None,
            again: false,
        }
    }

    /// Drain `key` too, unless it is queued or walked already.
    fn add(&mut self, key: ConversationKey) {
        if !self.queue.contains(&key) && self.walk.as_ref().is_none_or(|w| w.conversation() != &key)
        {
            self.queue.push_back(key);
        }
    }
}

/// Open the drain's next walk, if it has none: the next conversation
/// queued, or every conversation again after a relist; the drain ends
/// with its queue.
fn next_walk<B: interweave_human_transport_client::SessionBinding, A: AdminBinding>(
    drain: &mut Option<Drain>,
    s: &mut Session<B, A>,
    filter: &crate::cli::ListenFilter,
) {
    loop {
        let Some(d) = drain.as_mut() else {
            return;
        };
        if d.walk.is_some() {
            return;
        }
        if let Some(key) = d.queue.pop_front() {
            d.walk = Some(crate::walk::Walk::open_passing(s, &key));
            return;
        }
        if !d.again {
            *drain = None;
            return;
        }
        *d = Drain::of(s, filter);
    }
}

/// A send an `--input` line made with `"pending": false`, by its row
/// (`send --no-pending`'s rule, kept per row while listen goes on): its
/// cancel is asked once it needs attention, once its wait ends while it
/// is not yet accepted, or when listen ends. Rows this run's input lines
/// made are held here, each until it is terminal or its cancel is answered.
struct Unpending {
    /// Its status as last reported: the model's when its send was
    /// answered, then each outbound event's of its row, noted before the
    /// step's problems are looked at ([`note_statuses`]). Kept here rather
    /// than read from the model, which rebuilds the whole conversation to
    /// show one row, and would every turn for every held row.
    status: Option<OutboundStatus>,
    /// Its item, once the model holds it: its cancel is offered there.
    item: Option<ItemKey>,
    /// The line's `ref`, which a refused cancel's `failed` line names.
    reference: serde_json::Value,
    deadline: Instant,
    /// Its cancel was asked: it is not asked again.
    asked: bool,
}

type Unpendings = std::collections::HashMap<RowId, Unpending>;

/// A `"pending": false` row's failure, `failed p<row>`, with the `ref` of
/// the line that made the row, so a program waiting on that send settles
/// it.
fn unpending_failed(row: RowId, reference: &serde_json::Value, reason: &str, json: bool) -> String {
    let id = format!("p{}", row.get());
    if json {
        output::json_line(&json!({
            "event": "failed",
            "id": id,
            "ref": reference,
            "reason": reason,
        }))
    } else {
        format!("failed {id} {}\n", output::one_line(reason))
    }
}

/// Each held `"pending": false` row's status, as `updates` report it: noted
/// before the step's problems are said, so a cancel refused because the
/// send was accepted in that step is told apart by the status it was
/// accepted with.
fn note_statuses(updates: &[Update], unpending: &mut Unpendings) {
    for update in updates {
        if let Update::Client(ClientEvent::Outbound(o)) = update
            && let Some(u) = unpending.get_mut(&o.row)
        {
            u.status = Some(o.status.clone());
        }
    }
}

/// Ask the cancel of each held `"pending": false` row that is due --
/// held for attention, past its deadline, or any at all when `at_end` --
/// once each; forget one that is terminal, whose outbound event answers
/// it. A row whose cancel the model does not offer is said in `lines` as
/// staying pending, and forgotten. Whether a cancel was asked: the next
/// step carries it out.
fn ask_cancels<B: interweave_human_transport_client::SessionBinding, A: AdminBinding>(
    s: &mut Session<B, A>,
    unpending: &mut Unpendings,
    at_end: bool,
    json: bool,
    lines: &mut Vec<String>,
) -> bool {
    let now = Instant::now();
    let mut cancels: Vec<ViewEvent> = Vec::new();
    let mut gone: Vec<RowId> = Vec::new();
    for (row, u) in unpending.iter_mut().filter(|(_, u)| !u.asked) {
        let due = match &u.status {
            Some(o) if o.is_terminal() => {
                gone.push(*row);
                continue;
            }
            Some(OutboundStatus::NeedsAttention { .. }) => true,
            _ => at_end || now >= u.deadline,
        };
        if !due {
            continue;
        }
        u.asked = true;
        if u.item.is_none() {
            u.item = s.model().item_named(&format!("p{}", row.get()));
        }
        let cancel = u.item.and_then(|item| {
            s.model()
                .actions(item)
                .into_iter()
                .find(|i| matches!(i, Intent::Cancel(_)))
        });
        if let Some(cancel) = cancel {
            cancels.push(ViewEvent::Intent(cancel));
        } else {
            gone.push(*row);
            lines.push(unpending_failed(
                *row,
                &u.reference,
                "it could not be cancelled: it stays pending in the message store",
                json,
            ));
        }
    }
    for row in gone {
        unpending.remove(&row);
    }
    let asked = !cancels.is_empty();
    if asked {
        s.will(move |_| cancels);
    }
    asked
}

/// `problem`, if it is the refusal of a cancel this listen asked for a
/// `"pending": false` row: the row forgotten -- it stays pending, and its
/// cancel is not asked again -- and the line that says so, or none when
/// the transport accepted it meanwhile, which its `accepted` line says.
/// Any other problem is handed back.
fn refused_cancel(
    unpending: &mut Unpendings,
    problem: Problem,
    json: bool,
) -> Result<Option<String>, Problem> {
    let Problem::Command {
        command: Command::Cancel(row),
        ..
    } = &problem
    else {
        return Err(problem);
    };
    let row = *row;
    if !unpending.get(&row).is_some_and(|u| u.asked) {
        return Err(problem);
    }
    let Some(u) = unpending.remove(&row) else {
        return Err(problem);
    };
    if matches!(
        u.status,
        Some(OutboundStatus::Accepted { .. } | OutboundStatus::Published)
    ) {
        return Ok(None);
    }
    let reason = problem_failure(problem).map_or_else(
        || "the cancel was refused".to_owned(),
        |failure| failure.message().to_owned(),
    );
    Ok(Some(unpending_failed(row, &u.reference, &reason, json)))
}

/// An outbound event's JSON line with the `ref` of the input line that
/// made its row; a text line as it is.
fn with_ref(line: String, reference: &serde_json::Value, json: bool) -> String {
    if !json {
        return line;
    }
    let mut value: serde_json::Value = serde_json::from_str(&line).unwrap_or_default();
    value["ref"] = reference.clone();
    output::json_line(&value)
}

/// Hold the session open and print one line (one JSON object with
/// `--json`) per event, until `stop`. Received messages stay unread unless
/// `--consume`; `--input` sends each line it reads, and a line's
/// `"pending": false` send not yet accepted when listen ends is cancelled
/// before it returns (`a_no_pending_input_send_is_cancelled_when_listen_ends`).
///
/// # Errors
/// [`Failure::Refused`] when stdout cannot be written; a reader that went
/// away ends it as `stop` does.
pub(crate) async fn listen<
    B: interweave_human_transport_client::SessionBinding,
    A: AdminBinding,
>(
    s: &mut Session<B, A>,
    mode: ListenMode,
    out: &mut dyn std::io::Write,
    stop: impl Future<Output = ()>,
) -> Result<(), Failure> {
    let json = mode.json;
    let mut unpending = Unpendings::new();
    let ended = listen_turns(s, mode, out, stop, &mut unpending).await;
    if !unpending.is_empty() {
        // Whatever ended listen, stdout failing included: the lines are
        // best effort, the cancels are not.
        let mut lines = Vec::new();
        // What a turn ended by stdout left untaken is noted first: the
        // cancels are asked by the statuses it reports, and the next step
        // drops it.
        note_statuses(&s.take_updates(), &mut unpending);
        ask_cancels(s, &mut unpending, true, json, &mut lines);
        s.step().await;
        let updates = s.take_updates();
        note_statuses(&updates, &mut unpending);
        for problem in s.side().take_problems() {
            if let Ok(Some(line)) = refused_cancel(&mut unpending, problem, json) {
                lines.push(line);
            }
        }
        for update in updates {
            let Update::Client(ClientEvent::Outbound(o)) = &update else {
                continue;
            };
            let Some(u) = unpending.get(&o.row) else {
                continue;
            };
            if let Some(line) = event_line(s, &update, json) {
                lines.push(with_ref(line, &u.reference, json));
            }
        }
        for line in lines {
            if !matches!(put(out, &line), Ok(true)) {
                break;
            }
        }
    }
    ended
}

/// Each command the model side could not carry out in the step just
/// taken, said: `Ok(false)` once the reader is gone.
///
/// A read or a decline `--consume` asked is said, never dropped: its row
/// stays unread in the store. Each one, by the row it was for: a drain's
/// reads and declines run in one step, and every one refused leaves its
/// row unread (`every_read_the_store_refuses_is_said_by_its_row`). That
/// holds under a filter too, which drops only the failures that are not
/// of a row this run printed or asked to decline: those say a consumption
/// the program was told of did not happen
/// (`a_refused_read_of_a_printed_message_is_said_whatever_the_filter`).
fn say_problems<B: interweave_human_transport_client::SessionBinding, A: AdminBinding>(
    s: &mut Session<B, A>,
    unpending: &mut Unpendings,
    consumed: &Consumed,
    filter: &crate::cli::ListenFilter,
    json: bool,
    out: &mut dyn std::io::Write,
) -> Result<bool, Failure> {
    for problem in s.side().take_problems() {
        // A `"pending": false` send's cancel refused: said by its row and
        // its line's `ref` whatever the filter, since the program waits
        // on that send
        // (`a_no_pending_input_send_whose_cancel_the_store_refuses_fails_with_its_ref`).
        let problem = match refused_cancel(unpending, problem, json) {
            Ok(line) => {
                if let Some(line) = line
                    && !put(out, &line)?
                {
                    return Ok(false);
                }
                continue;
            }
            Err(problem) => problem,
        };
        let refused = match &problem {
            Problem::Command {
                command: Command::MarkRead(row) | Command::DeclineCard(row),
                ..
            } => Some(*row),
            _ => None,
        };
        let ours = refused.is_some_and(|row| {
            consumed.printed.contains(&row) || consumed.declining.contains_key(&row)
        });
        if !ours && !filter.passes("failed", None) {
            continue;
        }
        let row = refused.map(|row| format!("u{}", row.get()));
        let Some(failure) = problem_failure(problem) else {
            continue;
        };
        let line = if json {
            output::json_line(&json!({ "event": "failed", "id": row, "reason": failure.message() }))
        } else {
            format!(
                "failed {}{}\n",
                row.map(|row| format!("{row} ")).unwrap_or_default(),
                output::one_line(failure.message())
            )
        };
        if !put(out, &line)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// The line of `update`, an outbound event of a row an `--input` line
/// made, with that line's `ref`; none when it repeats the answer already
/// printed. A terminal one is the row's last: its `ref` and its
/// `"pending": false` hold are forgotten.
fn answer_line<B: interweave_human_transport_client::SessionBinding, A: AdminBinding>(
    s: &Session<B, A>,
    update: &Update,
    refs: &mut std::collections::HashMap<RowId, serde_json::Value>,
    answered: &mut std::collections::HashMap<RowId, serde_json::Value>,
    unpending: &mut Unpendings,
    json: bool,
) -> Option<String> {
    let Update::Client(ClientEvent::Outbound(o)) = update else {
        return None;
    };
    let reference = if o.status.is_terminal() {
        unpending.remove(&o.row);
        refs.remove(&o.row)
    } else {
        refs.get(&o.row).cloned()
    };
    let already = answered.remove(&o.row);
    event_line(s, update, json).and_then(|line| {
        let mut value: serde_json::Value = serde_json::from_str(&line).unwrap_or_default();
        if already == Some(json!([value["status"], value["problem"]])) {
            return None;
        }
        value["ref"] = reference.unwrap_or_default();
        Some(output::json_line(&value))
    })
}

/// [`listen`]'s turns, until it ends; the `"pending": false` sends not
/// yet terminal are left in `unpending`, for it to cancel.
#[allow(
    clippy::too_many_lines,
    reason = "one loop: what is printed, consumed and sent each step, in order"
)]
async fn listen_turns<B: interweave_human_transport_client::SessionBinding, A: AdminBinding>(
    s: &mut Session<B, A>,
    mode: ListenMode,
    out: &mut dyn std::io::Write,
    stop: impl Future<Output = ()>,
    unpending: &mut Unpendings,
) -> Result<(), Failure> {
    let ListenMode {
        json,
        consume,
        mut input,
        filter,
    } = mode;
    let mut stop = std::pin::pin!(stop);
    // The one line taken from the input and not yet issued.
    let mut waiting: Option<InputLine> = None;
    // The `ref` each input line carried, by the pending row its send made:
    // every outbound event of that row names it.
    let mut refs: std::collections::HashMap<RowId, serde_json::Value> =
        std::collections::HashMap::new();
    // The input line whose send was issued and is not yet answered.
    let mut issued: Option<serde_json::Value> = None;
    // Its wait when it was sent with `"pending": false`.
    let mut issued_unpending: Option<Duration> = None;
    // The status and problem each answer printed, by row, until the row's
    // first outbound event: the facade reports the new row in the step
    // that answered it, and that report is the answer already printed, so
    // a line is answered once (`an_input_line_is_answered_by_one_outbound_line`).
    let mut answered: std::collections::HashMap<RowId, serde_json::Value> =
        std::collections::HashMap::new();
    let mut consumed = Consumed::default();
    // What the store held unread when the session opened is the first
    // drain; a relist the facade asks for (`UnreadInStore`) is the next.
    let mut redrain = consume;
    let mut drain: Option<Drain> = None;
    loop {
        if redrain {
            redrain = false;
            match drain.as_mut() {
                Some(d) => d.again = true,
                None => drain = Some(Drain::of(s, &filter)),
            }
        }
        next_walk(&mut drain, s, &filter);
        // Every turn steps, whatever the drain does: a walk's advance
        // takes no step when it hands over rows held already, and the
        // reads and declines asked last turn run in this step
        // (`a_printed_message_is_read_before_listen_ends`). What a walk's
        // own steps took is printed after it.
        s.step().await;
        let mut updates = s.take_updates();
        let walked = if let Some(walk) = drain.as_mut().and_then(|d| d.walk.as_mut()) {
            let progress = walk.advance(s).await;
            updates.extend(walk.take_passed());
            Some((walk.conversation().clone(), progress))
        } else {
            None
        };
        note_statuses(&updates, unpending);
        if !say_problems(s, unpending, &consumed, &filter, json, out)? {
            return Ok(());
        }
        let mut read: Vec<RowId> = Vec::new();
        let mut decline: Vec<RowId> = Vec::new();
        // Set once the reader is gone or stdout fails: what was written
        // before is still marked read, then listen ends.
        let mut ended: Option<Result<(), Failure>> = None;
        // Each line with the unread rows it reads once written.
        let mut lines: Vec<(String, Vec<RowId>)> = Vec::new();
        for update in updates {
            // The filter judges only the events `listen_about` names, so an
            // `--input` line's first answer and a decline this run asked for
            // print as before. One named event is exempt: an outbound event
            // of a row an `--input` line made, which answers that line
            // whatever the filter
            // (`an_input_lines_answers_print_whatever_the_filter`).
            let answers = matches!(
                &update,
                Update::Client(ClientEvent::Outbound(o)) if refs.contains_key(&o.row)
            );
            let shown = answers
                || listen_about(s, &update)
                    .is_none_or(|(event, about)| filter.passes(event, about.as_ref()));
            let line = match &update {
                Update::Client(ClientEvent::UnreadInStore { .. }) if consume => {
                    redrain = true;
                    event_line(s, &update, json)
                }
                Update::Received(received) if consume => {
                    if consumed.printed.contains(&received.row) {
                        None
                    } else {
                        event_line(s, &update, json)
                    }
                }
                // Declined as it arrives, by a drain of its conversation,
                // and said once the decline is done.
                Update::ReceivedCard(card) if consume => {
                    let key = ConversationKey::Direct {
                        peer: card.peer.clone(),
                        endpoint: Some(card.endpoint.clone()),
                    };
                    drain
                        .get_or_insert_with(|| Drain {
                            queue: std::collections::VecDeque::new(),
                            walk: None,
                            again: false,
                        })
                        .add(key);
                    None
                }
                Update::CardResolved { row, .. } if consumed.declining.contains_key(row) => {
                    consumed.decided.insert(*row);
                    consumed.declining.remove(row)
                }
                Update::Sent { row, .. } if issued.is_some() => {
                    let reference = issued.take().unwrap_or(serde_json::Value::Null);
                    refs.insert(*row, reference.clone());
                    let item = s.model().item_named(&format!("p{}", row.get()));
                    let held = item.and_then(|item| {
                        s.model().conversations().into_iter().find_map(|c| {
                            s.model()
                                .messages(&c.key)
                                .into_iter()
                                .find(|m| m.key == item)
                                .map(|m| (c.key, m.status))
                        })
                    });
                    if let Some(wait) = issued_unpending.take() {
                        unpending.insert(
                            *row,
                            Unpending {
                                status: match &held {
                                    Some((_, ItemStatus::Outbound(o))) => Some(o.clone()),
                                    _ => None,
                                },
                                item,
                                reference: reference.clone(),
                                deadline: Instant::now() + wait,
                                asked: false,
                            },
                        );
                    }
                    let status = held.map_or(
                        ItemStatus::Outbound(OutboundStatus::Sending {
                            attempts: 0,
                            next_retry_at: None,
                            last_problem: None,
                        }),
                        |(_, status)| status,
                    );
                    let mut value = outbound_fields(*row, &status);
                    value["event"] = json!("outbound");
                    value["ref"] = reference;
                    answered.insert(*row, json!([value["status"], value["problem"]]));
                    Some(output::json_line(&value))
                }
                Update::SendRefused { error, .. } if issued.is_some() => {
                    let reference = issued.take().unwrap_or(serde_json::Value::Null);
                    issued_unpending = None;
                    Some(output::json_line(&json!({
                        "event": "input-refused",
                        "ref": reference,
                        "reason": output::send_error(error),
                    })))
                }
                Update::Client(ClientEvent::Outbound(o)) if refs.contains_key(&o.row) => {
                    answer_line(s, &update, &mut refs, &mut answered, unpending, json)
                }
                _ => event_line(s, &update, json),
            };
            // Not printed, not consumed: a message the filter leaves out
            // stays unread (G7).
            if let Some(line) = line.filter(|_| shown) {
                let rows = match &update {
                    Update::Received(received) if consume => vec![received.row],
                    _ => Vec::new(),
                };
                lines.push((line, rows));
            }
        }
        if let Some((key, progress)) = walked {
            match progress {
                Ok(crate::walk::Progress::Chunk(anchors)) => {
                    let queued: std::collections::HashSet<RowId> = lines
                        .iter()
                        .flat_map(|(_, rows)| rows.iter().copied())
                        .collect();
                    drained(
                        s,
                        &key,
                        &anchors,
                        &filter,
                        json,
                        &queued,
                        &mut consumed,
                        &mut lines,
                        &mut decline,
                    );
                }
                Ok(crate::walk::Progress::Working) => {}
                // A row that arrived during the walk was printed as it
                // arrived, as a `message` event.
                Ok(crate::walk::Progress::Late(_) | crate::walk::Progress::Done) => {
                    if let Some(d) = drain.as_mut() {
                        d.walk = None;
                    }
                }
                // Said, and the drain goes on with the next conversation:
                // this one's rows stay unread for a later drain.
                Err(failure) => {
                    if let Some(walk) = drain.as_mut().and_then(|d| d.walk.take()) {
                        walk.close(s);
                    }
                    if filter.passes("failed", None) {
                        let line = if json {
                            output::json_line(&json!({
                                "event": "failed",
                                "id": null,
                                "reason": failure.message(),
                            }))
                        } else {
                            format!("failed {}\n", output::one_line(failure.message()))
                        };
                        lines.push((line, Vec::new()));
                    }
                }
            }
        }
        for (line, rows) in lines {
            match put(out, &line) {
                Ok(true) => {}
                Ok(false) => {
                    ended = Some(Ok(()));
                    break;
                }
                Err(failure) => {
                    ended = Some(Err(failure));
                    break;
                }
            }
            // Read once its line is written and flushed, never before:
            // the line is its presentation to the program reading (G3).
            for row in rows {
                consumed.printed.insert(row);
                read.push(row);
            }
        }
        // Reads and declines queued this turn: the next step carries them
        // out, and listen never ends before it has
        // (`a_printed_message_is_read_before_listen_ends`).
        let owed = !read.is_empty() || !decline.is_empty();
        if owed {
            let intents: Vec<ViewEvent> = read
                .into_iter()
                .map(Intent::MarkRead)
                .chain(decline.into_iter().map(Intent::DeclineCard))
                .map(ViewEvent::Intent)
                .collect();
            s.will(move |_| intents);
        }
        if let Some(ended) = ended {
            if owed {
                s.step().await;
            }
            return ended;
        }
        // A `"pending": false` send due its cancel has it asked here; the
        // next step carries it out, and its outbound event answers its
        // line through `refs`.
        let mut said = Vec::new();
        let cancelling = ask_cancels(s, unpending, false, json, &mut said);
        for line in said {
            if !put(out, &line)? {
                return Ok(());
            }
        }
        // One input send at a time: the next is issued once this one is
        // answered, sent or refused, so each answer names its own line.
        if issued.is_none()
            && let Some(line) = waiting.take()
        {
            let read = line.map_err(|reason| (serde_json::Value::Null, reason));
            match read.and_then(|line| input_send(s, &line)) {
                Err((reference, reason)) => {
                    let refused = output::json_line(&json!({
                        "event": "input-refused",
                        "ref": reference,
                        "reason": reason,
                    }));
                    if !put(out, &refused)? {
                        return Ok(());
                    }
                }
                Ok(send) => {
                    issued_unpending = send.unpending;
                    let (typed, pressed) = (send.conversation.clone(), send.conversation);
                    let draft = send.text;
                    s.will(move |_| vec![ViewEvent::DraftChanged { key: typed, draft }]);
                    s.will(move |m| {
                        m.send_draft(&pressed)
                            .map(ViewEvent::Intent)
                            .into_iter()
                            .collect()
                    });
                    issued = Some(send.reference);
                }
            }
            continue;
        }
        // While a line waits nothing more is taken, since a second would
        // overwrite it: what is read ahead waits in the channel. A send is
        // answered in the step that issues it, over the daemon as over the
        // fake, so no test reaches this select with a line waiting.
        let take = waiting.is_none();
        // Every turn reaches this select, a drain's too: one that went
        // round again while reads were queued left the input and the stop
        // unlooked at for the whole drain, and a carrier whose stdin goes
        // unread that long is killed as wedged
        // (`listen_consume_takes_input_and_a_stop_during_its_drain`). A
        // turn with work in hand only yields; an idle one waits a step, and
        // one holding `"pending": false` sends that wait on their deadlines
        // is idle: a step between looks at them is soon enough.
        let busy = owed || drain.is_some() || cancelling;
        tokio::select! {
            () = &mut stop => {
                if owed {
                    s.step().await;
                    // That step's results are said before listen ends, as
                    // a next turn would have said them: a read or decline
                    // the store refused, a decline done, and an input
                    // line's answer -- taken here, so the caller cancelling
                    // `"pending": false` sends sees none of them
                    // (`a_refused_read_of_a_message_printed_as_listen_stops_is_said`,
                    // `a_card_declined_as_listen_stops_is_said_declined`).
                    // The store's work is done: what fails to be written
                    // ends the saying, never the work.
                    let updates = s.take_updates();
                    note_statuses(&updates, unpending);
                    if !say_problems(s, unpending, &consumed, &filter, json, out)? {
                        return Ok(());
                    }
                    for update in updates {
                        let line = match &update {
                            Update::CardResolved { row, .. } => consumed.declining.remove(row),
                            Update::Client(ClientEvent::Outbound(o)) if refs.contains_key(&o.row) => {
                                answer_line(s, &update, &mut refs, &mut answered, unpending, json)
                            }
                            _ => None,
                        };
                        if let Some(line) = line
                            && !put(out, &line)?
                        {
                            return Ok(());
                        }
                    }
                }
                return Ok(());
            }
            line = async {
                match input.as_mut() {
                    Some(lines) if take => lines.recv().await,
                    _ => std::future::pending().await,
                }
            } => match line {
                Some(line) => waiting = Some(line),
                // EOF: no more input; listen goes on.
                None => input = None,
            },
            () = async {
                if busy {
                    tokio::task::yield_now().await;
                } else {
                    tokio::time::sleep(STEP).await;
                }
            } => {}
        }
    }
}
