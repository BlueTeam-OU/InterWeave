// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! `interweave-human`'s command line: no `clap`, a small tested parser,
//! as `transportctl`'s. Flags go anywhere; `--` ends them, so a message
//! starting with `-` is still a message; no usage error repeats a value
//! it was given, since a message typed in the wrong place would otherwise
//! be copied to whatever logs stderr.

use std::time::Duration;

use interweave_human_store::at_rest::DiscardScope;
use interweave_human_ui_model::{ConversationKey, LeaveTold};
use interweave_profile_config::EndpointSelector;
use interweave_transport_api::{ChannelId, EndpointId, TransportIdentity};

/// The usage text, every verb and the exit codes.
pub(crate) const USAGE: &str = "\
usage:
  interweave-human --version
  interweave-human --profile <name> status [--endpoint <endpoint>] [--json]
  interweave-human --profile <name> conversations [--endpoint <endpoint>] [--json]
  interweave-human --profile <name> messages <conversation> [--endpoint <endpoint>] [--json]
  interweave-human --profile <name> read <conversation> [--keep <id>]...
                   [--endpoint <endpoint>] [--json]
  interweave-human --profile <name> send <conversation> <text>|- [--no-pending]
                   [--endpoint <endpoint>] [--json]
  interweave-human --profile <name> cancel|retry|unkeep <id> [--endpoint <endpoint>] [--json]
  interweave-human --profile <name> listen [--input] [--consume] [--events <list>] [--conversation <c>]
                   [--endpoint <endpoint>] [--json]
  interweave-human --profile <name> channels [--endpoint <endpoint>] [--json]
  interweave-human --profile <name> channels join <channel> [--endpoint <endpoint>] [--json]
  interweave-human --profile <name> channels leave <channel> [--confirm leave [--pending <n>] [--may-have-reached <m>]]
                   [--endpoint <endpoint>] [--json]
  interweave-human --profile <name> trust list [--endpoint <endpoint>] [--json]
  interweave-human --profile <name> trust allow|revoke <peer> [--endpoint <endpoint>]
  interweave-human --profile <name> identities list [--json]
  interweave-human --profile <name> identities enable|disable <endpoint>
  interweave-human --profile <name> identities default <endpoint>|--none
  interweave-human --profile <name> identities create <name> [<surname>]
                   [--photo <file>|--no-photo] [--json]
  interweave-human --profile <name> identities remove <endpoint> [--confirm remove]
                   [--json]
  interweave-human --profile <name> identities rename <endpoint> <name> [<surname>]
                   [--alias <alias>] [--json]
  interweave-human --profile <name> identities rename <endpoint> --alias <alias> [--json]
  interweave-human --profile <name> identity show [<endpoint>] [--json]
  interweave-human --profile <name> store health [--json]
  interweave-human --profile <name> store discard
                   [--confirm everything|unfinished-plaintext] [--json]
  interweave-human --profile <name> card show [--endpoint <endpoint>] [--json]
  interweave-human --profile <name> card set <name> [<surname>] [--photo <file>|--no-photo]
                   [--endpoint <endpoint>]
  interweave-human --profile <name> card share <conversation> [--endpoint <endpoint>] [--json]
  interweave-human --profile <name> proposals [--endpoint <endpoint>] [--json]
  interweave-human --profile <name> proposals read <conversation>
                   [--accept <id>]...
                   [--decline <id>]... [--endpoint <endpoint>] [--json]
  interweave-human --profile <name> contacts [--endpoint <endpoint>] [--json]
  interweave-human --profile <name> contacts show <contact> [--endpoint <endpoint>] [--json]
  interweave-human --profile <name> contacts rename <contact> <name> [--endpoint <endpoint>]
  interweave-human --profile <name> contacts photo <contact> <file>|--none
                   [--endpoint <endpoint>]
  interweave-human --profile <name> contacts delete <contact> [--endpoint <endpoint>]
  interweave-human --profile <name> contacts route delete <contact> <peer>/<endpoint>
                   [--endpoint <endpoint>]
  interweave-human --profile <name> contacts route move <contact> <peer>/<endpoint> <to>
                   [--endpoint <endpoint>] [--json]
  interweave-human --profile <name> peers [--json]
  interweave-human --profile <name> peers add|remove <address>
  interweave-human --profile <name> peers add -|--file <file>
  interweave-human --profile <name> peers show [--json]
  interweave-human --profile <name> peers state [--json]

  --wait <ms>   how long to wait for the session and for an answer
                (default 5000)
  --endpoint <endpoint>
                the identity the verb acts as, named by alias or id. It
                is required when the profile holds two or more
                identities (without it, the verb fails with exit 2), and
                can be left out when the profile holds one. These verbs
                take no --endpoint: identities, identity show, store and
                peers

A <conversation> is <peer> (its default endpoint), <peer>/<endpoint>, or
#<channel>. An <id> is a message's as messages and read print it: p<row>
pending, u<row> unread, k<row> kept; a proposal's is its card's u<row>,
as proposals prints it. A <contact> is its id, as contacts prints it. `send ... -` reads the text from
stdin. `--` ends the flags. `store discard` without --confirm lists what
it would remove and removes nothing; --confirm names what it listed.
`identities create` makes a new identity with that card: its id derives
from the key it makes, so it takes no <endpoint>. `identities remove`
without --confirm remove lists what Remove deletes, removes nothing and
exits 1;
the profile's first identity and its default are never removed.
`identities rename` writes that identity's own card name (its photo is
kept), and with --alias renames its local alias first; the alias is
never derived from the name, and an identity authored in config.yaml
refuses --alias (`authored`) with nothing written.
`channels` lists the channels of the identity --endpoint names, and
`channels join` and `channels leave` join and leave one as that
identity. A <channel> is a channel ID, with or without one
leading #. `channels leave` without --confirm leave lists what Leave
keeps and cancels, leaves nothing and exits 1, and prints the flags that
confirm it; --pending <n> confirms the n posts waiting to be sent that
it cancels and --may-have-reached <m> the m of them that may already
have arrived (each 0 when absent), and a Leave that would cancel more,
or more of them with an attempt behind it, is refused (`more-pending`).

Exit codes:
  0  done
  1  refused: by this tool, by the store or by the daemon
  2  a usage error
  3  no daemon answered for the profile
  4  another client holds this profile's message store
  5  the message store cannot be used: it needs recovery, is not
     private to this user, cannot be opened now, or (store health)
     cannot hold new messages now
  6  a message is still on its way when --wait ends: it stays pending
     in the message store, and its id is printed
  7  an identity's create or remove did not finish: run it again (a
     create's is finished by another identities create, the desktop
     client's start, or identities remove <endpoint> --confirm remove,
     which then removes it)
  8  whether an identity was created is not known: its key and record
     are kept, and another identities create, the desktop client's
     start, or identities remove <endpoint> --confirm remove settles it;
     or (identities rename --alias) whether the alias was renamed is
     not known: the card was not written, run it again
  9  identities rename renamed the alias and did not write the card";

/// What the command line asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Command {
    /// Print the usage and exit 0.
    Help,
    /// Print the version and exit 0.
    Version,
    /// A verb against one profile.
    Run {
        /// The profile.
        profile: String,
        /// The verb.
        verb: Verb,
        /// Print JSON, one object per line.
        json: bool,
        /// How long to wait for the session and for an answer.
        wait: Duration,
        /// The one of the identities the profile holds to lease, in place
        /// of the first (`--endpoint`, G2): its alias or its id, resolved
        /// once the profile is read (ADR-0067 decision 3;
        /// `startup::identity`).
        endpoint: Option<EndpointSelector>,
    },
}

/// The events `listen` names, in the order the README lists them:
/// `--events` takes a comma-separated list of these. `input-refused` is
/// not among them: it answers an `--input` line, which is answered once
/// whatever the filter.
pub(crate) const LISTEN_EVENTS: [&str; 8] = [
    "message",
    "proposal",
    "outbound",
    "session",
    "connectivity",
    "path",
    "disconnected",
    "failed",
];

/// What `listen` prints of what it hears (G7): the events named, and of
/// those the ones of one conversation. What it does not print it does not
/// consume either: a message filtered out stays unread, a proposal
/// undeclined.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct ListenFilter {
    /// The events printed, every one when `None`.
    pub(crate) events: Option<Vec<&'static str>>,
    /// The conversation whose events are printed: one naming another
    /// conversation, or another peer, is not. `<peer>` alone is every
    /// conversation with that peer.
    pub(crate) conversation: Option<ConversationKey>,
}

impl ListenFilter {
    /// Whether an `event` of `about` -- the conversation it names, or for
    /// a peer's event that peer's, `None` for this node's own -- is
    /// printed.
    pub(crate) fn passes(&self, event: &str, about: Option<&ConversationKey>) -> bool {
        let named = self.events.as_ref().is_none_or(|e| e.contains(&event));
        let ours = match (&self.conversation, about) {
            (Some(want), Some(have)) => same_conversation(want, have),
            _ => true,
        };
        named && ours
    }
}

/// Whether `have` is the conversation `want` names: a direct one with no
/// endpoint names every endpoint of its peer, and so does a peer's event
/// (`have` with no endpoint) every conversation with it.
fn same_conversation(want: &ConversationKey, have: &ConversationKey) -> bool {
    match (want, have) {
        (
            ConversationKey::Direct {
                peer: p,
                endpoint: e,
            },
            ConversationKey::Direct {
                peer: q,
                endpoint: f,
            },
        ) => p == q && (e.is_none() || f.is_none() || e == f),
        (ConversationKey::Channel(a), ConversationKey::Channel(b)) => a == b,
        _ => false,
    }
}

/// `--events`' list: each a name `listen` prints, none twice.
fn listen_events(list: &str) -> Result<Vec<&'static str>, String> {
    let mut events = Vec::new();
    for word in list.split(',').map(str::trim) {
        let Some(event) = LISTEN_EVENTS.iter().find(|e| **e == word) else {
            return Err(format!(
                "--events: {word:?} is not an event listen prints ({})",
                LISTEN_EVENTS.join(", ")
            ));
        };
        if !events.contains(event) {
            events.push(*event);
        }
    }
    Ok(events)
}

/// One verb.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Verb {
    /// The session, the connectivity and the store, as the client sees them.
    Status,
    /// Every conversation, newest first.
    Conversations,
    /// One conversation's messages, read or not, marking nothing read.
    Messages(ConversationKey),
    /// One conversation's messages, its unread ones marked read, and the
    /// named ones kept while their read copy is held (RETENTION.md).
    Read {
        /// The conversation.
        conversation: ConversationKey,
        /// The messages to keep, by id.
        keep: Vec<String>,
    },
    /// Send a text message.
    Send {
        /// The conversation.
        conversation: ConversationKey,
        /// The text, or `None` to read it from stdin.
        text: Option<String>,
        /// Whether a send still on its way when `--wait` ends stays pending
        /// for a later run to send; `--no-pending` cancels it instead (G4).
        pending: bool,
    },
    /// Cancel a pending message.
    Cancel(String),
    /// Retry a pending message that needs attention.
    Retry(String),
    /// Release a kept message.
    Unkeep(String),
    /// Hold the session open, printing what happens until a signal.
    Listen {
        /// Sends read as JSON lines on stdin, over the lease listen holds
        /// (`--input`, G1).
        input: bool,
        /// Each message marked read, not kept, once its line is written
        /// and flushed (`--consume`, G3).
        consume: bool,
        /// The events printed (`--events`, `--conversation`, G7).
        filter: ListenFilter,
    },
    /// The channels of the identity the run speaks as, as its Chats list
    /// holds them.
    Channels,
    /// Join a channel as the identity the run speaks as: its session is
    /// asked, and the stored join committed on its answer.
    ChannelJoin(ChannelId),
    /// Leave a channel as the identity the run speaks as: without
    /// `confirm`, list what Leave keeps and cancels and leave nothing.
    ChannelLeave {
        /// The channel.
        channel: ChannelId,
        /// With `--confirm leave`, the two counts the person confirmed:
        /// the posts waiting to be sent (`--pending`) and, of them, those
        /// that may already have arrived (`--may-have-reached`), each 0
        /// when absent; `None` without it.
        confirm: Option<LeaveTold>,
    },
    /// The daemon's trust list.
    TrustList,
    /// Allow a peer, or revoke it.
    SetTrust(TransportIdentity, bool),
    /// The identities the profile holds -- its first and the ones the
    /// endpoint overlay added -- as the daemon reports them, less any id
    /// a pending-add record names.
    IdentitiesList,
    /// Enable or disable one, by its alias or its id.
    SetEnabled(EndpointSelector, bool),
    /// Set the default one, by its alias or its id, or clear it.
    SetDefault(Option<EndpointSelector>),
    /// Remove an identity the client added (plan §30 step 1), by its
    /// alias or its id, or settle an add a pending-add record names by
    /// its id: without `confirm`, list what Remove deletes and remove
    /// nothing.
    IdentityRemove {
        /// The identity.
        endpoint: EndpointSelector,
        /// `--confirm remove` was given.
        confirm: bool,
    },
    /// Rename an identity: its card's name and surname (photo kept), and
    /// with `alias` its local alias, sent first. At least one is given.
    IdentityRename {
        /// The identity.
        endpoint: EndpointSelector,
        /// The card's name and surname, if the card is renamed.
        card: Option<(String, Option<String>)>,
        /// The new local alias, if it is renamed.
        alias: Option<String>,
    },
    /// Create an identity with its card (plan §30 step 1): its id derives
    /// from the key the client makes, so none is given.
    IdentityCreate {
        /// The card's name.
        name: String,
        /// The card's surname, if any.
        surname: Option<String>,
        /// The card's photo: a file, or none (`--no-photo`, or neither
        /// flag).
        photo: PhotoArg,
    },
    /// An identity's fingerprint: the one in front, or the named
    /// identity's, by its alias or its id.
    IdentityShow(Option<EndpointSelector>),
    /// The store's health, and its key and files at rest.
    StoreHealth,
    /// Discard and recreate a store that needs recovery (ADR-0060
    /// decision 6): without the scope the person confirms, it lists what
    /// it would remove and removes nothing
    /// (`store::tests::a_discard_is_refused_without_the_scope_it_lists_and_removes_nothing`).
    StoreDiscard(Option<DiscardScope>),
    /// The identity in front's own card and key.
    CardShow,
    /// Set the own card: name, surname, and what happens to the photo.
    CardSet {
        /// The name.
        name: String,
        /// The surname, if any.
        surname: Option<String>,
        /// The photo.
        photo: PhotoArg,
    },
    /// Share the own card in a direct conversation.
    CardShare(ConversationKey),
    /// Every card proposal held, showing none of them read.
    Proposals,
    /// One conversation's proposals, shown and so read, and the named ones
    /// accepted or declined in the same run.
    ProposalsRead {
        /// The conversation.
        conversation: ConversationKey,
        /// The proposals to accept, by id.
        accept: Vec<String>,
        /// The proposals to decline, by id.
        decline: Vec<String>,
    },
    /// Every contact.
    Contacts,
    /// One contact, with its routes.
    ContactShow(String),
    /// The person's own name for a contact.
    ContactRename(String, String),
    /// The person's own photo for a contact, or its removal.
    ContactPhoto(String, PhotoArg),
    /// Delete a contact, its routes and their keys.
    ContactDelete(String),
    /// Delete one route of a contact and its key; never the last.
    RouteDelete {
        /// The contact.
        contact: String,
        /// The route's `PeerId`.
        peer: TransportIdentity,
        /// The route's `EndpointId`.
        endpoint: EndpointId,
    },
    /// Move one route of a contact to another contact, at once; the
    /// source goes when the route was its last.
    RouteMove {
        /// The contact the route is under.
        contact: String,
        /// The route's `PeerId`.
        peer: TransportIdentity,
        /// The route's `EndpointId`.
        endpoint: EndpointId,
        /// The contact it moves to.
        to: String,
    },
    /// The bootstrap addresses: authored and added (ADR-0062).
    PeersList,
    /// This node's own addresses, as another node's `peers add` takes
    /// them (ADR-0062 decision 4).
    PeersShow,
    /// Each trusted peer's state as the daemon's dial gate holds it:
    /// whether it is connected, and when it was last seen.
    PeersState,
    /// Add a peer by address, as the person typed it.
    PeerAdd(String),
    /// Add several addresses, all or none, one per line.
    PeerAddList(ListSource),
    /// Remove an added address.
    PeerRemove(String),
}

/// Where a list of addresses is read from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ListSource {
    /// Standard input.
    Stdin,
    /// This file.
    File(std::path::PathBuf),
}

/// What a photo argument asks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PhotoArg {
    /// Leave it.
    Keep,
    /// Remove it.
    Remove,
    /// The image in this file.
    File(std::path::PathBuf),
}

/// The default `--wait`.
pub(crate) const DEFAULT_WAIT: Duration = Duration::from_millis(5_000);

/// The flags, collected; each verb takes what it accepts and refuses the
/// rest.
#[derive(Default)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "one bool per switch the command line takes"
)]
struct Flags {
    profile: Option<String>,
    json: bool,
    none: bool,
    wait: Option<String>,
    keep: Vec<String>,
    photo: Option<String>,
    no_photo: bool,
    accept: Vec<String>,
    decline: Vec<String>,
    confirm: Option<String>,
    file: Option<String>,
    input: bool,
    consume: bool,
    no_pending: bool,
    pending: Option<String>,
    may_have_reached: Option<String>,
    endpoint: Option<String>,
    alias: Option<String>,
    events: Option<String>,
    on: Option<String>,
}

/// Parse a conversation's text: `<peer>`, `<peer>/<endpoint>` or
/// `#<channel>`.
///
/// # Errors
/// What is wrong with it, without repeating it.
pub(crate) fn conversation(text: &str) -> Result<ConversationKey, String> {
    if let Some(channel) = text.strip_prefix('#') {
        return ChannelId::parse(channel)
            .map(ConversationKey::Channel)
            .map_err(|e| format!("the channel: {e}"));
    }
    let (peer, endpoint) = match text.split_once('/') {
        Some((peer, endpoint)) => (peer, Some(endpoint)),
        None => (text, None),
    };
    Ok(ConversationKey::Direct {
        peer: TransportIdentity::parse(peer).map_err(|e| format!("the peer: {e}"))?,
        endpoint: endpoint
            .map(|e| EndpointId::parse_derived(e).map_err(|e| format!("the endpoint: {e}")))
            .transpose()?,
    })
}

/// A conversation as [`conversation`] reads it back.
pub(crate) fn conversation_text(key: &ConversationKey) -> String {
    match key {
        ConversationKey::Channel(channel) => format!("#{}", channel.as_str()),
        ConversationKey::Direct {
            peer,
            endpoint: None,
        } => peer.as_str().to_owned(),
        ConversationKey::Direct {
            peer,
            endpoint: Some(endpoint),
        } => format!("{}/{}", peer.as_str(), endpoint.as_str()),
    }
}

/// `--version` alone, or a usage error; `None` when the line asks no
/// version. Judged over every flag before a `--`, ahead of anything else,
/// so neither `--help` beside it nor a flag taking it as a value decides
/// (transport-daemon's rule, #386 review). After `--` it is a word, as a
/// message's text may be.
fn version_request(args: &[String]) -> Option<Result<Command, String>> {
    args.iter()
        .take_while(|a| *a != "--")
        .any(|a| a == "--version")
        .then(|| match args {
            [_] => Ok(Command::Version),
            _ => Err("--version takes no other argument".to_owned()),
        })
}

/// The flags and the words of `args`, or `None` when `--help` is among
/// the flags.
fn flags_and_words(args: Vec<String>) -> Result<Option<(Flags, Vec<String>)>, String> {
    let mut flags = Flags::default();
    let mut words = Vec::new();
    let mut args = args.into_iter();
    let mut flags_ended = false;
    while let Some(arg) = args.next() {
        if flags_ended {
            words.push(arg);
            continue;
        }
        let mut value = |name: &str| args.next().ok_or_else(|| format!("{name} needs a value"));
        match arg.as_str() {
            "--" => flags_ended = true,
            "--help" | "-h" => return Ok(None),
            "--profile" => {
                let v = value("--profile")?;
                if flags.profile.replace(v).is_some() {
                    return Err("--profile given twice".to_owned());
                }
            }
            "--wait" => {
                let v = value("--wait")?;
                if flags.wait.replace(v).is_some() {
                    return Err("--wait given twice".to_owned());
                }
            }
            "--keep" => flags.keep.push(value("--keep")?),
            "--accept" => flags.accept.push(value("--accept")?),
            "--decline" => flags.decline.push(value("--decline")?),
            "--photo" => {
                let v = value("--photo")?;
                if flags.photo.replace(v).is_some() {
                    return Err("--photo given twice".to_owned());
                }
            }
            "--no-photo" => flags.no_photo = true,
            "--confirm" => {
                let v = value("--confirm")?;
                if flags.confirm.replace(v).is_some() {
                    return Err("--confirm given twice".to_owned());
                }
            }
            "--file" => {
                let v = value("--file")?;
                if flags.file.replace(v).is_some() {
                    return Err("--file given twice".to_owned());
                }
            }
            "--json" => flags.json = true,
            "--input" => flags.input = true,
            "--consume" => flags.consume = true,
            "--no-pending" => flags.no_pending = true,
            "--endpoint" => {
                let v = value("--endpoint")?;
                if flags.endpoint.replace(v).is_some() {
                    return Err("--endpoint given twice".to_owned());
                }
            }
            "--alias" => {
                let v = value("--alias")?;
                if flags.alias.replace(v).is_some() {
                    return Err("--alias given twice".to_owned());
                }
            }
            "--pending" => {
                let v = value("--pending")?;
                if flags.pending.replace(v).is_some() {
                    return Err("--pending given twice".to_owned());
                }
            }
            "--may-have-reached" => {
                let v = value("--may-have-reached")?;
                if flags.may_have_reached.replace(v).is_some() {
                    return Err("--may-have-reached given twice".to_owned());
                }
            }
            "--events" => {
                let v = value("--events")?;
                if flags.events.replace(v).is_some() {
                    return Err("--events given twice".to_owned());
                }
            }
            "--conversation" => {
                let v = value("--conversation")?;
                if flags.on.replace(v).is_some() {
                    return Err("--conversation given twice".to_owned());
                }
            }
            "--none" => flags.none = true,
            // A lone "-" is send's stdin marker, a word.
            "-" => words.push(arg),
            flag if flag.starts_with('-') => return Err("an unknown flag".to_owned()),
            _ => words.push(arg),
        }
    }
    Ok(Some((flags, words)))
}

/// Parse the arguments after the program name.
///
/// # Errors
/// A message naming what is wrong: exit code 2.
pub(crate) fn parse<I: IntoIterator<Item = String>>(args: I) -> Result<Command, String> {
    let args: Vec<String> = args.into_iter().collect();
    if let Some(version) = version_request(&args) {
        return version;
    }
    let Some((mut flags, words)) = flags_and_words(args)? else {
        return Ok(Command::Help);
    };
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    if words.is_empty() {
        return Err("a command is required".to_owned());
    }
    let profile = flags.profile.take().ok_or("--profile <name> is required")?;
    let wait = wait_of(flags.wait.take().as_deref())?;
    // One of this profile's own endpoints, as a person names it: its alias
    // or its id. Which endpoint it is waits for the profile (main).
    let endpoint = |text: &str| {
        EndpointSelector::parse(text)
            .ok_or_else(|| "the endpoint is neither an EndpointId nor an alias".to_owned())
    };
    let peer = |id: &str| TransportIdentity::parse(id).map_err(|e| format!("the peer: {e}"));
    let (verb, json_allowed) = match words.as_slice() {
        ["status"] => (Verb::Status, true),
        ["conversations"] => (Verb::Conversations, true),
        ["messages", c] => (Verb::Messages(conversation(c)?), true),
        ["read", c] => (
            Verb::Read {
                conversation: conversation(c)?,
                keep: std::mem::take(&mut flags.keep),
            },
            true,
        ),
        ["send", c, "-"] => (
            Verb::Send {
                conversation: conversation(c)?,
                text: None,
                pending: !std::mem::take(&mut flags.no_pending),
            },
            true,
        ),
        ["send", c, text] => (
            Verb::Send {
                conversation: conversation(c)?,
                text: Some((*text).to_owned()),
                pending: !std::mem::take(&mut flags.no_pending),
            },
            true,
        ),
        ["cancel", id] => (Verb::Cancel((*id).to_owned()), true),
        ["retry", id] => (Verb::Retry((*id).to_owned()), true),
        ["unkeep", id] => (Verb::Unkeep((*id).to_owned()), true),
        ["listen"] => (
            Verb::Listen {
                input: std::mem::take(&mut flags.input),
                consume: std::mem::take(&mut flags.consume),
                filter: ListenFilter {
                    events: flags.events.take().map(|l| listen_events(&l)).transpose()?,
                    conversation: flags.on.take().map(|c| conversation(&c)).transpose()?,
                },
            },
            true,
        ),
        ["channels"] => (Verb::Channels, true),
        ["channels", "join", c] => (Verb::ChannelJoin(channel_id(c)?), true),
        ["channels", "leave", c] => (leave_of(c, &mut flags)?, true),
        ["trust", "list"] => (Verb::TrustList, true),
        ["trust", "allow", id] => (Verb::SetTrust(peer(id)?, true), false),
        ["trust", "revoke", id] => (Verb::SetTrust(peer(id)?, false), false),
        ["identities", "list"] => (Verb::IdentitiesList, true),
        ["identities", "enable", id] => (Verb::SetEnabled(endpoint(id)?, true), false),
        ["identities", "disable", id] => (Verb::SetEnabled(endpoint(id)?, false), false),
        ["identities", "default"] if std::mem::take(&mut flags.none) => {
            (Verb::SetDefault(None), false)
        }
        ["identities", "default", id] => (Verb::SetDefault(Some(endpoint(id)?)), false),
        ["identity", "show"] => (Verb::IdentityShow(None), true),
        ["identity", "show", id] => (Verb::IdentityShow(Some(endpoint(id)?)), true),
        ["store", "health"] => (Verb::StoreHealth, true),
        ["store", "discard"] => (
            Verb::StoreDiscard(discard_scope(flags.confirm.take().as_deref())?),
            true,
        ),
        ["card", "show"] => (Verb::CardShow, true),
        ["card", "set", name, rest @ ..] if rest.len() <= 1 => (
            Verb::CardSet {
                name: (*name).to_owned(),
                surname: rest.first().map(|s| (*s).to_owned()),
                photo: photo_of(&mut flags)?,
            },
            false,
        ),
        ["identities", "create", name, rest @ ..] if rest.len() <= 1 => (
            Verb::IdentityCreate {
                name: (*name).to_owned(),
                surname: rest.first().map(|s| (*s).to_owned()),
                photo: photo_of(&mut flags)?,
            },
            true,
        ),
        ["identities", "remove", id] => (
            Verb::IdentityRemove {
                endpoint: endpoint(id)?,
                confirm: match flags.confirm.take().as_deref() {
                    None => false,
                    Some("remove") => true,
                    Some(_) => return Err("--confirm takes remove on identities remove".to_owned()),
                },
            },
            true,
        ),
        ["identities", "rename", id, rest @ ..] if rest.len() <= 2 => {
            let alias = flags.alias.take();
            if rest.is_empty() && alias.is_none() {
                return Err("identities rename takes a name, --alias, or both".to_owned());
            }
            (
                Verb::IdentityRename {
                    endpoint: endpoint(id)?,
                    card: rest
                        .first()
                        .map(|name| ((*name).to_owned(), rest.get(1).map(|s| (*s).to_owned()))),
                    alias,
                },
                true,
            )
        }
        ["card", "share", c] => (Verb::CardShare(conversation(c)?), true),
        ["proposals"] => (Verb::Proposals, true),
        ["proposals", "read", c] => (
            Verb::ProposalsRead {
                conversation: conversation(c)?,
                accept: std::mem::take(&mut flags.accept),
                decline: std::mem::take(&mut flags.decline),
            },
            true,
        ),
        ["contacts"] => (Verb::Contacts, true),
        ["contacts", "show", id] => (Verb::ContactShow((*id).to_owned()), true),
        ["contacts", "rename", id, name] => (
            Verb::ContactRename((*id).to_owned(), (*name).to_owned()),
            false,
        ),
        ["contacts", "photo", id] if std::mem::take(&mut flags.none) => (
            Verb::ContactPhoto((*id).to_owned(), PhotoArg::Remove),
            false,
        ),
        ["peers"] => (Verb::PeersList, true),
        ["peers", "show"] => (Verb::PeersShow, true),
        ["peers", "state"] => (Verb::PeersState, true),
        ["peers", "add"] if flags.file.is_some() => (
            Verb::PeerAddList(ListSource::File(
                flags.file.take().unwrap_or_default().into(),
            )),
            false,
        ),
        ["peers", "add", "-"] => (Verb::PeerAddList(ListSource::Stdin), false),
        ["peers", "add", address] => (Verb::PeerAdd((*address).to_owned()), false),
        ["peers", "remove", address] => (Verb::PeerRemove((*address).to_owned()), false),
        ["contacts", "delete", id] => (Verb::ContactDelete((*id).to_owned()), false),
        ["contacts", "route", rest @ ..] => route_verb(rest)?,
        ["contacts", "photo", id, file] => (
            Verb::ContactPhoto((*id).to_owned(), PhotoArg::File((*file).into())),
            false,
        ),
        ["send", ..] => return Err("send takes a conversation and one text, or -".to_owned()),
        _ => return Err("an unknown command (see --help)".to_owned()),
    };
    let json = std::mem::take(&mut flags.json);
    if matches!(verb, Verb::Listen { input: true, .. }) && !json {
        return Err("--input reads JSON lines and answers in them: it needs --json".to_owned());
    }
    let endpoint = match flags.endpoint.take() {
        Some(id) if acts_as_one_identity(&verb) => Some(endpoint(&id)?),
        Some(_) => {
            // The verb's words as USAGE gives them: every verb that takes
            // no --endpoint is `peers` alone or two words before its
            // arguments (`identities rename <endpoint> <name>`).
            let named = words[..words.len().min(2)].join(" ");
            return Err(format!(
                "--endpoint does not apply to {named}, so leave it out: the identities \
                 verbs and identity show take an identity as an argument when they need \
                 one, and the store and peers verbs act on the whole profile"
            ));
        }
        None => None,
    };
    if json && !json_allowed {
        return Err(
            "--json applies to the verbs that read, and to send, cancel, retry, unkeep, card share, store discard and identities create|remove|rename"
                .to_owned(),
        );
    }
    unused(&flags)?;
    Ok(Command::Run {
        profile,
        verb,
        json,
        wait,
        endpoint,
    })
}

/// Whether `verb` acts as one identity, and so takes `--endpoint` naming
/// it in place of the first and is refused naming none where two or more
/// are held (`main::names_its_identity`; STATE.md, A 2026-12-05: the
/// command line's commands "name their identity as every command of it
/// does"). Those that act as one: each opens the data session leasing the
/// identity the run speaks as, or reads and writes the store speaking as
/// it -- its messages, channels, trust, own card, proposals and contacts.
/// Those that do not: the `identities` verbs, which act on the profile's
/// list or name their identity as their argument; `store health` and
/// `store discard`, which act on the store whole, as the first identity
/// opens it; and the `peers` verbs, the daemon's addresses, which are the
/// node's. `identity show` names its identity as its argument and, with
/// none, shows the one in front; it is left as it was, taking no
/// `--endpoint`. No arm is a wildcard, so a new verb is classed here
/// before it compiles.
pub(crate) const fn acts_as_one_identity(verb: &Verb) -> bool {
    match verb {
        Verb::Status
        | Verb::Conversations
        | Verb::Messages(_)
        | Verb::Read { .. }
        | Verb::Send { .. }
        | Verb::Cancel(_)
        | Verb::Retry(_)
        | Verb::Unkeep(_)
        | Verb::Listen { .. }
        | Verb::Channels
        | Verb::ChannelJoin(_)
        | Verb::ChannelLeave { .. }
        | Verb::TrustList
        | Verb::SetTrust(..)
        | Verb::CardShow
        | Verb::CardSet { .. }
        | Verb::CardShare(_)
        | Verb::Proposals
        | Verb::ProposalsRead { .. }
        | Verb::Contacts
        | Verb::ContactShow(_)
        | Verb::ContactRename(..)
        | Verb::ContactPhoto(..)
        | Verb::ContactDelete(_)
        | Verb::RouteDelete { .. }
        | Verb::RouteMove { .. } => true,
        Verb::IdentitiesList
        | Verb::SetEnabled(..)
        | Verb::SetDefault(_)
        | Verb::IdentityRemove { .. }
        | Verb::IdentityRename { .. }
        | Verb::IdentityCreate { .. }
        | Verb::IdentityShow(_)
        | Verb::StoreHealth
        | Verb::StoreDiscard(_)
        | Verb::PeersList
        | Verb::PeersShow
        | Verb::PeersState
        | Verb::PeerAdd(_)
        | Verb::PeerAddList(_)
        | Verb::PeerRemove(_) => false,
    }
}

/// A `<channel>` as the Join page reads what was typed: spaces and tabs
/// at its ends and one leading `#` dropped
/// (`interweave_human_ui_model::typed_channel_id`), so `#room` and `room`
/// name one channel. A refusal names the rule and the place, never the
/// text, as every usage error here
/// (`a_bad_channel_id_names_the_rule_and_the_place_and_never_the_id`).
///
/// # Errors
/// The first fault the Join page names, in its order.
fn channel_id(text: &str) -> Result<ChannelId, String> {
    use interweave_human_ui_model::IdProblem;
    interweave_human_ui_model::typed_channel_id(text).map_err(|problem| match problem {
        IdProblem::Needed => "the channel ID is empty".to_owned(),
        IdProblem::Char { position, .. } => format!(
            "the channel ID's character {position} is not allowed: a channel ID is ASCII \
             letters, digits and . _ : / -"
        ),
        IdProblem::Space { position } => {
            format!("the channel ID's character {position} is a space")
        }
        IdProblem::TooLong { count } => format!(
            "the channel ID is {count} characters, more than {}",
            ChannelId::MAX_BYTES
        ),
        IdProblem::First => {
            "the channel ID's first character is not a letter or a digit".to_owned()
        }
    })
}

/// `--photo <file>` or `--no-photo`, taken from `flags`; neither is
/// [`PhotoArg::Keep`].
fn photo_of(flags: &mut Flags) -> Result<PhotoArg, String> {
    match (flags.photo.take(), std::mem::take(&mut flags.no_photo)) {
        (Some(_), true) => Err("--photo and --no-photo together".to_owned()),
        (Some(file), false) => Ok(PhotoArg::File(file.into())),
        (None, true) => Ok(PhotoArg::Remove),
        (None, false) => Ok(PhotoArg::Keep),
    }
}

/// `contacts route delete <contact> <route>` and `contacts route move
/// <contact> <route> <to>`, and whether each takes `--json`.
fn route_verb(words: &[&str]) -> Result<(Verb, bool), String> {
    match words {
        ["delete", id, route] => {
            let (peer, endpoint) = route_of(route)?;
            Ok((
                Verb::RouteDelete {
                    contact: (*id).to_owned(),
                    peer,
                    endpoint,
                },
                false,
            ))
        }
        ["move", id, route, to] => {
            let (peer, endpoint) = route_of(route)?;
            Ok((
                Verb::RouteMove {
                    contact: (*id).to_owned(),
                    peer,
                    endpoint,
                    to: (*to).to_owned(),
                },
                true,
            ))
        }
        _ => Err("an unknown command (see --help)".to_owned()),
    }
}

/// A contact's route: `<peer>/<endpoint>`, as `contacts show` prints it.
fn route_of(text: &str) -> Result<(TransportIdentity, EndpointId), String> {
    match conversation(text)? {
        ConversationKey::Direct {
            peer,
            endpoint: Some(endpoint),
        } => Ok((peer, endpoint)),
        _ => Err("a route is <peer>/<endpoint>, as contacts show prints it".to_owned()),
    }
}

/// `--wait`'s milliseconds, or the default.
fn wait_of(ms: Option<&str>) -> Result<Duration, String> {
    ms.map_or(Ok(DEFAULT_WAIT), |ms| {
        ms.parse::<u64>()
            .map(Duration::from_millis)
            .map_err(|_| "--wait: not a number of milliseconds".to_owned())
    })
}

/// `channels leave <channel>` with its `--confirm`, which takes `leave`
/// alone, and the `--pending` and `--may-have-reached` counts beside it,
/// all taken from `flags`.
fn leave_of(channel: &str, flags: &mut Flags) -> Result<Verb, String> {
    let channel = channel_id(channel)?;
    let pending = flags.pending.take();
    let may_have_reached = flags.may_have_reached.take();
    let confirmed = match flags.confirm.take().as_deref() {
        None => false,
        Some("leave") => true,
        Some(_) => return Err("--confirm takes leave on channels leave".to_owned()),
    };
    if !confirmed && pending.is_some() {
        return Err(PENDING_ALONE.to_owned());
    }
    if !confirmed && may_have_reached.is_some() {
        return Err(MAY_HAVE_REACHED_ALONE.to_owned());
    }
    // STATE.md, A 2026-12-07: "the confirming run carries both counts the
    // person confirmed"; one absent, the person confirmed none of it.
    let count = |n: Option<String>, flag: &str| {
        n.map_or(Ok(0), |n| {
            n.parse::<u64>()
                .map_err(|_| format!("{flag}: not a count of posts"))
        })
    };
    let told = LeaveTold {
        pending: count(pending, "--pending")?,
        may_have_reached: count(may_have_reached, "--may-have-reached")?,
    };
    Ok(Verb::ChannelLeave {
        channel,
        confirm: confirmed.then_some(told),
    })
}

/// `--pending` given anywhere but beside `channels leave`'s `--confirm
/// leave`.
const PENDING_ALONE: &str = "--pending applies to channels leave with --confirm leave only";

/// `--may-have-reached` given anywhere but beside `channels leave`'s
/// `--confirm leave`.
const MAY_HAVE_REACHED_ALONE: &str =
    "--may-have-reached applies to channels leave with --confirm leave only";

/// `store discard`'s `--confirm`: the scope it names, if any.
fn discard_scope(confirm: Option<&str>) -> Result<Option<DiscardScope>, String> {
    match confirm {
        None => Ok(None),
        Some("everything") => Ok(Some(DiscardScope::Everything)),
        Some("unfinished-plaintext") => Ok(Some(DiscardScope::UnfinishedPlaintext)),
        Some(_) => Err("--confirm takes everything or unfinished-plaintext".to_owned()),
    }
}

/// A flag given to a verb that does not take it: a usage error naming
/// the verbs it applies to.
fn unused(flags: &Flags) -> Result<(), String> {
    if !flags.keep.is_empty() {
        return Err("--keep applies to read only".to_owned());
    }
    if flags.none {
        return Err("--none applies to identities default and contacts photo only".to_owned());
    }
    if !flags.accept.is_empty() || !flags.decline.is_empty() {
        return Err("--accept and --decline apply to proposals read only".to_owned());
    }
    if flags.confirm.is_some() {
        return Err(
            "--confirm applies to store discard, identities remove and channels leave only"
                .to_owned(),
        );
    }
    if flags.photo.is_some() || flags.no_photo {
        return Err(
            "--photo and --no-photo apply to card set and identities create only".to_owned(),
        );
    }
    if flags.alias.is_some() {
        return Err("--alias applies to identities rename only".to_owned());
    }
    if flags.file.is_some() {
        return Err("--file applies to peers add, in place of its address".to_owned());
    }
    if flags.input || flags.consume {
        return Err("--input and --consume apply to listen only".to_owned());
    }
    if flags.pending.is_some() {
        return Err(PENDING_ALONE.to_owned());
    }
    if flags.may_have_reached.is_some() {
        return Err(MAY_HAVE_REACHED_ALONE.to_owned());
    }
    if flags.events.is_some() || flags.on.is_some() {
        return Err("--events and --conversation apply to listen only".to_owned());
    }
    if flags.no_pending {
        return Err("--no-pending applies to send only".to_owned());
    }
    Ok(())
}

/// One command line of every verb, the words after `--profile p`, each
/// with whether it acts as one identity as the documents class it
/// (STATE.md, A 2026-12-05; [`acts_as_one_identity`]'s doc) -- written
/// here from them, not from that function, so the tests that read this
/// list hold the function to them.
#[cfg(test)]
pub(crate) fn every_verbs_line() -> Vec<(Vec<String>, bool)> {
    let peer = "12D3KooWDpJ7As7BWAwRMfu1VU2WCqNjvq387JEYKDBj4kx6nXTN";
    let c = format!(
        "{peer}/{}",
        interweave_test_support::endpoint_keys::endpoint_id("human").as_str()
    );
    let acting: [&[&str]; 26] = [
        &["status"],
        &["conversations"],
        &["messages", &c],
        &["read", &c],
        &["send", &c, "hi"],
        &["cancel", "p1"],
        &["retry", "p1"],
        &["unkeep", "k1"],
        &["listen"],
        &["channels"],
        &["channels", "join", "news"],
        &["channels", "leave", "news"],
        &["trust", "list"],
        &["trust", "allow", peer],
        &["card", "show"],
        &["card", "set", "Ada"],
        &["card", "share", &c],
        &["proposals"],
        &["proposals", "read", &c],
        &["contacts"],
        &["contacts", "show", "c1"],
        &["contacts", "rename", "c1", "Ada"],
        &["contacts", "photo", "c1", "--none"],
        &["contacts", "delete", "c1"],
        &["contacts", "route", "delete", "c1", &c],
        &["contacts", "route", "move", "c1", &c, "c2"],
    ];
    let not_acting: [&[&str]; 15] = [
        &["identities", "list"],
        &["identities", "enable", "spare"],
        &["identities", "default", "--none"],
        &["identities", "remove", "spare"],
        &["identities", "rename", "spare", "Ada"],
        &["identities", "create", "Ada"],
        &["identity", "show"],
        &["store", "health"],
        &["store", "discard"],
        &["peers"],
        &["peers", "show"],
        &["peers", "state"],
        &["peers", "add", "/ip4/192.168.1.2/tcp/4001"],
        &["peers", "add", "-"],
        &["peers", "remove", "/ip4/192.168.1.2/tcp/4001"],
    ];
    let line = |words: &[&str]| words.iter().map(|w| (*w).to_owned()).collect::<Vec<_>>();
    acting
        .iter()
        .map(|w| (line(w), true))
        .chain(not_acting.iter().map(|w| (line(w), false)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use interweave_test_support::endpoint_keys::endpoint_id;

    const PEER: &str = "12D3KooWDpJ7As7BWAwRMfu1VU2WCqNjvq387JEYKDBj4kx6nXTN";

    /// Every verb is on [`every_verbs_line`] once, and takes `--endpoint`
    /// exactly when the documents class it as acting as one identity; one
    /// that does not is a usage error naming no endpoint. Mutation: a verb
    /// moved to the other side of `acts_as_one_identity` -- its line is
    /// accepted, or refused, against its class.
    #[test]
    fn endpoint_is_taken_by_every_verb_that_acts_as_one_identity_and_no_other() {
        let lines = every_verbs_line();
        let mut seen = std::collections::HashSet::new();
        for (words, acts) in &lines {
            let mut args = vec!["--profile".to_owned(), "p".to_owned()];
            args.extend(words.iter().cloned());
            let verb = match parse(args.clone()) {
                Ok(Command::Run { verb, .. }) => verb,
                other => panic!("{words:?}: {other:?}"),
            };
            assert!(
                seen.insert(std::mem::discriminant(&verb)),
                "{words:?} twice"
            );
            assert_eq!(acts_as_one_identity(&verb), *acts, "{words:?}");
            args.extend(["--endpoint".to_owned(), "spare".to_owned()]);
            match parse(args) {
                Ok(Command::Run { endpoint, .. }) => {
                    assert!(*acts, "{words:?} took --endpoint");
                    assert_eq!(endpoint.map(|e| e.to_string()).as_deref(), Some("spare"));
                }
                Err(why) => {
                    assert!(!*acts, "{words:?}: {why}");
                    assert!(!why.contains("spare"), "{why}");
                }
                other => panic!("{words:?}: {other:?}"),
            }
        }
        assert_eq!(seen.len(), 41, "every verb");
    }

    /// USAGE's synopsis shows `[--endpoint <endpoint>]` once on the entry
    /// of every verb that acts as one identity and on no other entry, so
    /// the usage offers the flag exactly where the parser takes it. Each
    /// line of [`every_verbs_line`], parsed, is matched to the one entry
    /// its words name: a verb USAGE lacks, or one two entries name alike,
    /// fails too. Mutation: the bracket dropped from `card show`'s entry,
    /// or added to `peers show`'s or to `identities rename`'s `--alias`
    /// entry, which no line names -- each fails here.
    #[test]
    fn usage_shows_endpoint_on_every_verb_that_acts_as_one_identity_and_no_other() {
        const START: &str = "  interweave-human --profile <name> ";
        const MORE: &str = "                   ";
        const FLAG: &str = "[--endpoint <endpoint>]";
        let synopsis = USAGE.split("\n\n").next().expect("a synopsis");
        let mut entries: Vec<String> = Vec::new();
        let mut in_entry = false;
        for line in synopsis.lines() {
            if let Some(entry) = line.strip_prefix(START) {
                entries.push(entry.to_owned());
                in_entry = true;
            } else if let Some(more) = line.strip_prefix(MORE) {
                assert!(in_entry, "{line:?} continues no verb's entry");
                let last = entries.last_mut().expect("an entry");
                last.push(' ');
                last.push_str(more.trim());
            } else {
                // `usage:` and `--version`, which names no verb.
                in_entry = false;
            }
        }
        let placeholder = |token: &str| token.split('|').any(|alt| alt.starts_with('<'));
        // How many of the line's words the entry's required tokens (those
        // before its first `[`) name literally, or None when the entry is
        // not this line's: a literal token another word, a literal token
        // the line does not reach, or a word of the line past the tokens.
        // A `<placeholder>` alternative stands for any one word.
        let literal_words = |entry: &str, words: &[String]| -> Option<usize> {
            let required: Vec<&str> = entry
                .split_whitespace()
                .take_while(|token| !token.starts_with('['))
                .collect();
            if words.len() > required.len() {
                return None;
            }
            let mut literal = 0;
            for (i, token) in required.iter().enumerate() {
                match words.get(i) {
                    Some(word) if token.split('|').any(|alt| alt == word) => literal += 1,
                    Some(_) | None if placeholder(token) => {}
                    _ => return None,
                }
            }
            Some(literal)
        };
        let mut acting = std::collections::BTreeSet::new();
        for (words, _) in every_verbs_line() {
            let mut args = vec!["--profile".to_owned(), "p".to_owned()];
            args.extend(words.iter().cloned());
            let acts = match parse(args) {
                Ok(Command::Run { verb, .. }) => acts_as_one_identity(&verb),
                other => panic!("{words:?}: {other:?}"),
            };
            let scored: Vec<(usize, &String)> = entries
                .iter()
                .filter_map(|entry| literal_words(entry, &words).map(|n| (n, entry)))
                .collect();
            let best = scored.iter().map(|(n, _)| *n).max();
            let named: Vec<&String> = scored
                .iter()
                .filter(|(n, _)| Some(*n) == best)
                .map(|(_, entry)| *entry)
                .collect();
            assert_eq!(named.len(), 1, "{words:?} names one entry: {named:?}");
            let shown = named[0].matches(FLAG).count();
            assert_eq!(shown, usize::from(acts), "{words:?}: {}", named[0]);
            if acts {
                acting.insert(named[0].clone());
            }
        }
        // An entry no line names (`identities rename <endpoint> --alias
        // <alias>`) is held too: the flag appears in the synopsis exactly
        // once per acting entry, so it is on no entry besides those.
        assert_eq!(
            synopsis.matches(FLAG).count(),
            acting.len(),
            "the flag on no other entry"
        );
    }

    fn run(args: &[&str]) -> Result<Command, String> {
        parse(args.iter().map(|s| (*s).to_owned()))
    }

    fn verb(args: &[&str]) -> Verb {
        match run(args) {
            Ok(Command::Run { verb, .. }) => verb,
            other => panic!("{args:?}: {other:?}"),
        }
    }

    /// `contacts route move` parses, with and without `--json`; `contacts
    /// route delete` takes no `--json`, and a move names its target.
    #[test]
    fn a_route_move_takes_json_and_a_route_delete_does_not() {
        let c = format!("{PEER}/{}", endpoint_id("human").as_str());
        let args = |extra: &[&str]| {
            ["--profile", "p", "contacts", "route"]
                .iter()
                .chain(extra)
                .map(|s| (*s).to_owned())
                .collect::<Vec<_>>()
        };
        assert!(parse(args(&["move", "c1", &c, "c2"])).is_ok());
        assert!(parse(args(&["move", "c1", &c, "c2", "--json"])).is_ok());
        assert!(parse(args(&["delete", "c1", &c, "--json"])).is_err());
        assert!(parse(args(&["move", "c1", &c])).is_err(), "no target");
    }

    #[test]
    fn every_verb_in_the_usage_parses() {
        let c = format!("{PEER}/{}", endpoint_id("human").as_str());
        let cases: &[&[&str]] = &[
            &["--profile", "p", "status"],
            &["--profile", "p", "conversations", "--json"],
            &["--profile", "p", "messages", &c],
            &["--profile", "p", "read", &c, "--keep", "u7", "--keep", "u8"],
            &["--profile", "p", "send", &c, "hello"],
            &["--profile", "p", "send", &c, "-"],
            &["--profile", "p", "cancel", "p3"],
            &["--profile", "p", "send", &c, "hello", "--json"],
            &["--profile", "p", "cancel", "p3", "--json"],
            &["--profile", "p", "retry", "p3", "--json"],
            &["--profile", "p", "unkeep", "k3", "--json"],
            &["--profile", "p", "retry", "p3"],
            &["--profile", "p", "unkeep", "k3"],
            &["--profile", "p", "listen", "--json"],
            &["--profile", "p", "trust", "list"],
            &["--profile", "p", "trust", "allow", PEER],
            &["--profile", "p", "trust", "revoke", PEER],
            &["--profile", "p", "identities", "list", "--json"],
            &["--profile", "p", "identities", "enable", "human"],
            &["--profile", "p", "identities", "disable", "human"],
            &["--profile", "p", "identities", "default", "human"],
            &["--profile", "p", "identities", "default", "--none"],
            &["--profile", "p", "identities", "create", "Ada"],
            &[
                "--profile",
                "p",
                "identities",
                "create",
                "Ada",
                "Lovelace",
                "--photo",
                "a.jpg",
                "--json",
            ],
            &[
                "--profile",
                "p",
                "identities",
                "create",
                "Ada",
                "--no-photo",
            ],
            &["--profile", "p", "identities", "remove", "ada", "--json"],
            &[
                "--profile",
                "p",
                "identities",
                "remove",
                "ada",
                "--confirm",
                "remove",
            ],
            &[
                "--profile",
                "p",
                "identities",
                "rename",
                "ada",
                "Ada",
                "--json",
            ],
            &[
                "--profile",
                "p",
                "identities",
                "rename",
                "ada",
                "--alias",
                "home",
            ],
            &["--profile", "p", "store", "health", "--json"],
            &["--profile", "p", "identity", "show"],
            &["--profile", "p", "identity", "show", "second", "--json"],
            &["--profile", "p", "store", "discard", "--json"],
            &["--profile", "p", "peers", "show", "--json"],
            &["--profile", "p", "peers", "state", "--json"],
            &["--profile", "p", "peers", "state"],
            &[
                "--profile",
                "p",
                "store",
                "discard",
                "--confirm",
                "everything",
            ],
            &["--profile", "p", "card", "show", "--json"],
            &[
                "--profile",
                "p",
                "card",
                "set",
                "Ada",
                "Lovelace",
                "--photo",
                "a.jpg",
            ],
            &["--profile", "p", "card", "set", "Ada", "--no-photo"],
            &["--profile", "p", "card", "share", &c, "--json"],
            &["--profile", "p", "proposals", "--json"],
            &[
                "--profile",
                "p",
                "proposals",
                "read",
                &c,
                "--accept",
                "u3",
                "--decline",
                "u4",
            ],
            &["--profile", "p", "contacts", "--json"],
            &["--profile", "p", "contacts", "show", "c1", "--json"],
            &["--profile", "p", "contacts", "rename", "c1", "Ada"],
            &["--profile", "p", "contacts", "photo", "c1", "a.jpg"],
            &["--profile", "p", "contacts", "photo", "c1", "--none"],
            &["--profile", "p", "contacts", "delete", "c1"],
            &["--profile", "p", "contacts", "route", "delete", "c1", &c],
            &["--profile", "p", "peers", "--json"],
            &[
                "--profile",
                "p",
                "peers",
                "add",
                "/ip4/192.0.2.1/tcp/4001/p2p/x",
            ],
            &[
                "--profile",
                "p",
                "peers",
                "remove",
                "/ip4/192.0.2.1/tcp/4001/p2p/x",
            ],
            &["--profile", "p", "peers", "add", "-"],
            &["--profile", "p", "peers", "add", "--file", "list.txt"],
        ];
        for args in cases {
            assert!(matches!(run(args), Ok(Command::Run { .. })), "{args:?}");
            let json = args.contains(&"--json");
            assert!(
                matches!(run(args), Ok(Command::Run { json: j, .. }) if j == json),
                "{args:?}: --json read"
            );
        }
        for word in [
            "status",
            "conversations",
            "messages",
            "read",
            "send",
            "cancel|retry|unkeep",
            "listen",
            "trust list",
            "trust allow|revoke",
            "identities list",
            "identities enable|disable",
            "identities default",
            "identities create",
            "identities remove",
            "identities rename",
            "--confirm remove",
            "store health",
            "identity show",
            "card show",
            "card set",
            "card share",
            "proposals read",
            "contacts show",
            "contacts rename",
            "contacts photo",
            "contacts delete",
            "contacts route delete",
            "contacts route move",
            "peers add|remove",
            "peers add -|--file",
            "peers state",
        ] {
            assert!(USAGE.contains(word), "{word} in the usage");
        }
    }

    /// `identities create` takes a name, a surname and the photo flags,
    /// and no endpoint: its id derives from the key it makes, so
    /// `--endpoint` and a third word are usage errors, as is a photo
    /// asked both ways. Mutation: `--endpoint` taken on create.
    #[test]
    fn identities_create_takes_a_card_and_no_endpoint() {
        assert_eq!(
            verb(&[
                "--profile",
                "p",
                "identities",
                "create",
                "Ada",
                "Lovelace",
                "--photo",
                "a.jpg"
            ]),
            Verb::IdentityCreate {
                name: "Ada".to_owned(),
                surname: Some("Lovelace".to_owned()),
                photo: PhotoArg::File("a.jpg".into()),
            }
        );
        assert_eq!(
            verb(&[
                "--profile",
                "p",
                "identities",
                "create",
                "Ada",
                "--no-photo"
            ]),
            Verb::IdentityCreate {
                name: "Ada".to_owned(),
                surname: None,
                photo: PhotoArg::Remove,
            }
        );
        for wrong in [
            vec![
                "--profile",
                "p",
                "identities",
                "create",
                "Ada",
                "--endpoint",
                "human",
            ],
            vec!["--profile", "p", "identities", "create"],
            vec!["--profile", "p", "identities", "create", "A", "B", "C"],
            vec![
                "--profile",
                "p",
                "identities",
                "create",
                "A",
                "--photo",
                "x",
                "--no-photo",
            ],
            vec![
                "--profile",
                "p",
                "identities",
                "create",
                "A",
                "--confirm",
                "remove",
            ],
        ] {
            assert!(run(&wrong).is_err(), "{wrong:?}");
        }
    }

    /// `identities rename` takes an identity and a name (with a surname),
    /// or an identity and `--alias`, or both; neither is a usage error, as
    /// are a third word, a repeated `--alias` and `--alias` on any other
    /// verb. Mutation: the arm taking a bare identity with no alias.
    #[test]
    fn identities_rename_takes_a_name_an_alias_or_both() {
        let rename = |extra: &[&str]| {
            let mut args = vec!["--profile", "p", "identities", "rename", "ada"];
            args.extend_from_slice(extra);
            run(&args)
        };
        let parsed = |extra: &[&str]| match rename(extra) {
            Ok(Command::Run {
                verb:
                    Verb::IdentityRename {
                        card,
                        alias,
                        endpoint,
                    },
                json,
                ..
            }) => {
                assert_eq!(endpoint.to_string(), "ada");
                (card, alias, json)
            }
            other => panic!("{extra:?}: {other:?}"),
        };
        let name = |n: &str, s: Option<&str>| Some((n.to_owned(), s.map(str::to_owned)));
        assert_eq!(parsed(&["Ada"]), (name("Ada", None), None, false));
        assert_eq!(
            parsed(&["Ada", "Lovelace", "--json"]),
            (name("Ada", Some("Lovelace")), None, true)
        );
        assert_eq!(
            parsed(&["Ada", "--alias", "home"]),
            (name("Ada", None), Some("home".to_owned()), false)
        );
        assert_eq!(
            parsed(&["--alias", "home"]),
            (None, Some("home".to_owned()), false)
        );
        for wrong in [
            &[][..],
            &["Ada", "L", "extra"],
            &["Ada", "--alias", "a", "--alias", "b"],
            &["--alias"],
            &["Ada", "--photo", "a.jpg"],
            &["Ada", "--confirm", "remove"],
        ] {
            assert!(rename(wrong).is_err(), "{wrong:?}");
        }
        assert!(
            run(&["--profile", "p", "identities", "rename"]).is_err(),
            "no identity"
        );
        assert!(
            run(&[
                "--profile",
                "p",
                "identities",
                "remove",
                "ada",
                "--alias",
                "a"
            ])
            .is_err(),
            "--alias elsewhere"
        );
    }

    /// `identities remove` names one identity and takes `--confirm
    /// remove` alone: without it the verb lists and removes nothing, and
    /// any other word is a usage error, as `--endpoint` is. Mutation:
    /// any `--confirm` value taken as remove.
    #[test]
    fn identities_remove_takes_one_endpoint_and_confirm_remove_alone() {
        let remove = |extra: &[&str]| {
            let mut args = vec!["--profile", "p", "identities", "remove", "ada"];
            args.extend_from_slice(extra);
            run(&args)
        };
        let confirm = |extra: &[&str]| match remove(extra) {
            Ok(Command::Run {
                verb: Verb::IdentityRemove { confirm, .. },
                ..
            }) => Some(confirm),
            _ => None,
        };
        assert_eq!(confirm(&[]), Some(false));
        assert_eq!(confirm(&["--confirm", "remove"]), Some(true));
        for wrong in [
            &["--confirm", "yes"][..],
            &["--confirm", "everything"],
            &["--confirm"],
            &["--endpoint", "human"],
            &["extra"],
        ] {
            assert!(remove(wrong).is_err(), "{wrong:?}");
        }
        assert!(run(&["--profile", "p", "identities", "remove"]).is_err());
        assert!(
            run(&["--profile", "p", "identities", "remove", "Not An Alias"]).is_err(),
            "neither an alias nor an id"
        );
    }

    #[test]
    fn a_conversation_is_a_peer_a_peer_and_endpoint_or_a_channel() {
        for text in [
            PEER.to_owned(),
            format!("{PEER}/{}", endpoint_id("human").as_str()),
            "#general".to_owned(),
        ] {
            assert_eq!(
                conversation_text(&conversation(&text).expect("parses")),
                text
            );
        }
        assert!(conversation("not a peer").is_err());
        assert!(conversation(&format!("{PEER}/")).is_err());
        // A retired label is not an endpoint any more (ADR-0067).
        assert!(conversation(&format!("{PEER}/human")).is_err());
        assert!(conversation("#").is_err());
    }

    #[test]
    fn a_message_starting_with_a_dash_is_sent_after_the_end_of_the_flags() {
        let c = format!("{PEER}/{}", endpoint_id("human").as_str());
        assert_eq!(
            verb(&["--profile", "p", "send", &c, "--", "-1 is a number"]),
            Verb::Send {
                conversation: conversation(&c).expect("parses"),
                text: Some("-1 is a number".to_owned()),
                pending: true,
            }
        );
        assert_eq!(
            run(&["--profile", "p", "send", &c, "-1 is a number"]),
            Err("an unknown flag".to_owned())
        );
    }

    #[test]
    fn the_withdrawn_accept_key_change_flag_is_an_unknown_flag() {
        let c = format!("{PEER}/{}", endpoint_id("human").as_str());
        // The control: the flag that stays parses.
        assert!(run(&["--profile", "p", "proposals", "read", &c, "--accept", "u1"]).is_ok());
        assert_eq!(
            run(&[
                "--profile",
                "p",
                "proposals",
                "read",
                &c,
                "--accept-key-change",
                "u1"
            ])
            .map(|_| ()),
            Err("an unknown flag".to_owned())
        );
    }

    #[test]
    fn flags_that_do_not_apply_are_usage_errors() {
        let c = format!("{PEER}/{}", endpoint_id("human").as_str());
        for args in [
            vec!["--profile", "p", "trust", "allow", PEER, "--json"],
            vec![
                "--profile",
                "p",
                "card",
                "set",
                "A",
                "--photo",
                "x",
                "--no-photo",
            ],
            vec!["--profile", "p", "card", "set", "A", "B", "C"],
            vec!["--profile", "p", "read", &c, "--accept", "u1"],
            vec!["--profile", "p", "status", "--photo", "x"],
            vec!["--profile", "p", "messages", &c, "--keep", "u1"],
            vec!["--profile", "p", "status", "--none"],
            vec!["--profile", "p", "contacts", "route", "delete", "c1", PEER],
            vec![
                "--profile",
                "p",
                "contacts",
                "route",
                "delete",
                "c1",
                "#general",
            ],
            vec![
                "--profile",
                "p",
                "contacts",
                "route",
                "delete",
                "c1",
                &c,
                "--json",
            ],
            vec![
                "--profile",
                "p",
                "peers",
                "add",
                "/ip4/1.2.3.4",
                "--file",
                "f",
            ],
            vec!["--profile", "p", "peers", "add", "-", "--file", "f"],
            vec!["--profile", "p", "peers", "remove", "--file", "f"],
            vec!["--profile", "p", "peers", "add", "--file", "f", "--json"],
            vec!["--profile", "p", "status", "--wait", "soon"],
            vec!["status"],
            vec!["--profile", "p"],
            vec!["--profile", "p", "--profile", "q", "status"],
            vec!["--profile", "p", "launch"],
        ] {
            assert!(run(&args).is_err(), "{args:?}");
        }
    }

    #[test]
    fn json_refused_names_the_verbs_that_take_it() {
        assert_eq!(
            run(&["--profile", "p", "trust", "allow", PEER, "--json"]),
            Err(
                "--json applies to the verbs that read, and to send, cancel, retry, unkeep, card share, store discard and identities create|remove|rename"
                    .to_owned()
            )
        );
    }

    #[test]
    fn store_discard_takes_the_scope_it_confirms_and_no_other_verb_takes_confirm() {
        let discard = |extra: &[&str]| {
            let mut args = vec!["--profile", "p", "store", "discard"];
            args.extend_from_slice(extra);
            run(&args)
        };
        assert!(matches!(
            discard(&[]),
            Ok(Command::Run {
                verb: Verb::StoreDiscard(None),
                ..
            })
        ));
        assert!(matches!(
            discard(&["--confirm", "everything"]),
            Ok(Command::Run {
                verb: Verb::StoreDiscard(Some(DiscardScope::Everything)),
                ..
            })
        ));
        assert!(matches!(
            discard(&["--confirm", "unfinished-plaintext"]),
            Ok(Command::Run {
                verb: Verb::StoreDiscard(Some(DiscardScope::UnfinishedPlaintext)),
                ..
            })
        ));
        assert!(discard(&["--confirm", "yes"]).is_err());
        assert!(discard(&["--confirm", "key-change"]).is_err());
        assert!(discard(&["--confirm"]).is_err());
        assert!(discard(&["--confirm", "everything", "--confirm", "everything"]).is_err());
        assert!(
            run(&[
                "--profile",
                "p",
                "store",
                "health",
                "--confirm",
                "everything"
            ])
            .is_err()
        );
    }

    /// ADR-0067 decision 5: a new key is a new identity, so no verb makes
    /// one under an identity's name -- `identity new-key` is no command,
    /// with or without its old flag, and the usage names it nowhere.
    /// Mutation: the verb's parse arm put back.
    #[test]
    fn no_verb_makes_a_new_key_for_an_identity() {
        for extra in [&[][..], &["--confirm", "key-change"], &["--json"]] {
            let mut args = vec!["--profile", "p", "identity", "new-key"];
            args.extend_from_slice(extra);
            assert_eq!(
                run(&args),
                Err("an unknown command (see --help)".to_owned()),
                "{args:?}"
            );
        }
        assert!(!USAGE.contains("new-key"), "the usage names no new key");
        assert!(!USAGE.contains("--confirm key-change"), "nor its flag");
    }

    #[test]
    fn no_usage_error_repeats_a_value_it_was_given() {
        let secret = "correct horse battery staple";
        for args in [
            vec!["--profile", "p", "send", secret],
            vec!["--profile", "p", "messages", secret],
            vec!["--profile", "p", "trust", "allow", secret],
            vec!["--profile", "p", "identities", "enable", secret],
            vec!["--profile", "p", "status", "--wait", secret],
        ] {
            let error = run(&args).expect_err("refused");
            assert!(!error.contains("horse"), "{args:?}: {error}");
        }
    }

    #[test]
    fn version_is_alone_or_a_usage_error() {
        assert_eq!(run(&["--version"]), Ok(Command::Version));
        for args in [
            &["--version", "--profile", "p", "status"][..],
            &["--profile", "p", "status", "--version"][..],
            &["--help", "--version"][..],
            &["--version", "--help"][..],
            &["--profile", "--version", "status"][..],
            &["--version", "--version"][..],
        ] {
            assert!(run(args).is_err(), "{args:?}");
        }
        // After `--`, a word: here a message's text.
        assert!(matches!(
            run(&["--profile", "p", "send", "#c", "--", "--version"]),
            Ok(Command::Run {
                verb: Verb::Send { .. },
                ..
            })
        ));
    }

    /// The carrier's flags (G1-G4): each where it applies and nowhere
    /// else, `--input` only with `--json`, `--endpoint` parsed and carried.
    /// Mutations: a flag accepted on another verb; --input without --json.
    #[test]
    fn the_carriers_flags_go_where_they_apply() {
        let c = format!("{PEER}/{}", endpoint_id("human").as_str());
        assert!(matches!(
            run(&["--profile", "p", "listen", "--input", "--consume", "--json"]),
            Ok(Command::Run {
                verb: Verb::Listen {
                    input: true,
                    consume: true,
                    ..
                },
                ..
            })
        ));
        assert!(
            run(&["--profile", "p", "listen", "--input"]).is_err(),
            "--input needs --json"
        );
        assert!(matches!(
            run(&["--profile", "p", "send", &c, "x", "--no-pending"]),
            Ok(Command::Run {
                verb: Verb::Send { pending: false, .. },
                ..
            })
        ));
        assert!(matches!(
            run(&["--profile", "p", "listen", "--endpoint", "fabric-control"]),
            Ok(Command::Run {
                endpoint: Some(e),
                ..
            }) if e.to_string() == "fabric-control"
        ));
        for wrong in [
            vec!["--profile", "p", "status", "--input"],
            vec!["--profile", "p", "status", "--consume"],
            vec!["--profile", "p", "listen", "--no-pending"],
            vec!["--profile", "p", "peers", "--endpoint", "human"],
            // Neither an alias nor an id: a usage error, before any profile.
            vec!["--profile", "p", "listen", "--endpoint", "Human"],
            vec!["--profile", "p", "identities", "enable", "12D3KooWnot"],
        ] {
            assert!(run(&wrong).is_err(), "{wrong:?}");
        }
    }

    /// `--endpoint` on a verb that takes none names that verb as USAGE
    /// gives it, without its arguments. Mutation: the whole words slice
    /// joined -- the endpoint and the name are printed too.
    #[test]
    fn endpoint_on_a_verb_that_takes_none_names_the_verb() {
        for (line, verb) in [
            (
                vec!["--profile", "p", "peers", "--endpoint", "human"],
                "peers",
            ),
            (
                vec![
                    "--profile",
                    "p",
                    "identity",
                    "show",
                    "added",
                    "--endpoint",
                    "human",
                ],
                "identity show",
            ),
            (
                vec![
                    "--profile",
                    "p",
                    "identities",
                    "rename",
                    "added",
                    "Bo",
                    "--endpoint",
                    "human",
                ],
                "identities rename",
            ),
            (
                vec!["--profile", "p", "store", "health", "--endpoint", "human"],
                "store health",
            ),
        ] {
            let Err(said) = run(&line) else {
                panic!("{line:?} was admitted");
            };
            assert!(
                said.starts_with(&format!(
                    "--endpoint does not apply to {verb}, so leave it out:"
                )),
                "{line:?}: {said}"
            );
        }
    }

    /// `channels` takes `--endpoint` and `--json`, and nothing after it.
    /// Mutation: `acts_as_one_identity` without `Channels` -- refused.
    #[test]
    fn channels_takes_an_endpoint_and_json() {
        assert!(matches!(
            run(&["--profile", "p", "channels", "--endpoint", "spare", "--json"]),
            Ok(Command::Run {
                verb: Verb::Channels,
                json: true,
                endpoint: Some(e),
                ..
            }) if e.to_string() == "spare"
        ));
        assert!(run(&["--profile", "p", "channels", "news"]).is_err());
    }

    /// `channels join` reads its channel as the Join page reads what was
    /// typed: with or without one leading `#`, and with `--endpoint`.
    /// Mutation: the id parsed by `ChannelId::parse` alone -- `#room` is
    /// refused.
    #[test]
    fn channels_join_takes_an_id_with_or_without_its_hash() {
        for text in ["room", "#room"] {
            assert_eq!(
                verb(&["--profile", "p", "channels", "join", text]),
                Verb::ChannelJoin(ChannelId::parse("room").expect("valid")),
                "{text}"
            );
        }
        assert!(matches!(
            run(&[
                "--profile",
                "p",
                "channels",
                "join",
                "room",
                "--endpoint",
                "spare"
            ]),
            Ok(Command::Run {
                endpoint: Some(_),
                ..
            })
        ));
    }

    /// `channels leave` takes `--confirm leave` and no other value of it,
    /// and `--endpoint`; `channels join` takes no `--confirm`. Mutation:
    /// any `--confirm` value taken as leave.
    #[test]
    fn channels_leave_takes_confirm_leave_alone() {
        let leave = |extra: &[&str]| {
            let mut args = vec!["--profile", "p", "channels", "leave", "#news"];
            args.extend_from_slice(extra);
            run(&args)
        };
        let confirm = |extra: &[&str]| match leave(extra) {
            Ok(Command::Run {
                verb: Verb::ChannelLeave { confirm, .. },
                ..
            }) => Some(confirm),
            _ => None,
        };
        let told = |pending, may_have_reached| {
            Some(Some(LeaveTold {
                pending,
                may_have_reached,
            }))
        };
        assert_eq!(confirm(&[]), Some(None));
        assert_eq!(confirm(&["--confirm", "leave"]), told(0, 0));
        assert_eq!(
            confirm(&["--confirm", "leave", "--pending", "3"]),
            told(3, 0)
        );
        assert_eq!(
            confirm(&[
                "--confirm",
                "leave",
                "--pending",
                "3",
                "--may-have-reached",
                "2"
            ]),
            told(3, 2),
            "both counts carried"
        );
        assert_eq!(
            confirm(&["--may-have-reached", "1", "--confirm", "leave"]),
            told(0, 1)
        );
        assert_eq!(confirm(&["--endpoint", "spare", "--json"]), Some(None));
        for wrong in [
            &["--confirm", "yes"][..],
            &["--confirm", "remove"],
            &["--confirm"],
        ] {
            assert!(leave(wrong).is_err(), "{wrong:?}");
        }
    }

    /// `--pending` is the count `--confirm leave` carries, and nothing
    /// else's: alone, beside another verb, or not a count, it is a usage
    /// error naming the flag and never repeating the value. Mutation:
    /// `--pending` taken without `--confirm leave` -- the run leaves
    /// nothing either way, and the person is told nothing wrong.
    #[test]
    fn pending_goes_with_confirm_leave_alone_and_is_never_echoed() {
        for args in [
            &[
                "--profile",
                "p",
                "channels",
                "leave",
                "news",
                "--pending",
                "2",
            ][..],
            &["--profile", "p", "channels", "--pending", "2"],
            &[
                "--profile",
                "p",
                "channels",
                "join",
                "news",
                "--pending",
                "2",
            ],
        ] {
            let why = run(args).expect_err("refused");
            assert!(why.contains("--pending applies to"), "{args:?}: {why}");
        }
        let why = run(&[
            "--profile",
            "p",
            "channels",
            "leave",
            "news",
            "--confirm",
            "leave",
            "--pending",
            "twelve7",
        ])
        .expect_err("not a count");
        assert!(why.contains("--pending"), "{why}");
        assert!(!why.contains("twelve7"), "{why}");
        assert!(
            run(&[
                "--profile",
                "p",
                "channels",
                "join",
                "news",
                "--confirm",
                "leave"
            ])
            .is_err()
        );
    }

    /// `--may-have-reached` is the second count `--confirm leave` carries,
    /// and nothing else's: alone, beside another verb, or not a count, it
    /// is a usage error naming the flag and never repeating the value.
    /// Mutation: `--may-have-reached` taken without `--confirm leave` --
    /// the run leaves nothing either way, and the person is told nothing
    /// wrong.
    #[test]
    fn may_have_reached_goes_with_confirm_leave_alone_and_is_never_echoed() {
        for args in [
            &[
                "--profile",
                "p",
                "channels",
                "leave",
                "news",
                "--may-have-reached",
                "2",
            ][..],
            &["--profile", "p", "channels", "--may-have-reached", "2"],
            &[
                "--profile",
                "p",
                "send",
                "#news",
                "x",
                "--may-have-reached",
                "2",
            ],
        ] {
            let why = run(args).expect_err("refused");
            assert!(
                why.contains("--may-have-reached applies to"),
                "{args:?}: {why}"
            );
        }
        let why = run(&[
            "--profile",
            "p",
            "channels",
            "leave",
            "news",
            "--confirm",
            "leave",
            "--may-have-reached",
            "twelve7",
        ])
        .expect_err("not a count");
        assert!(why.contains("--may-have-reached"), "{why}");
        assert!(!why.contains("twelve7"), "{why}");
    }

    /// cli.rs's rule, which a channel ID must keep too: a usage error
    /// never repeats what was typed. A bad id names the rule and, where
    /// there is one, the place; never the id nor the character.
    /// Mutation: the refusal quoting the character (`IdProblem::Char`'s
    /// `char`) -- the `é` is printed.
    #[test]
    fn a_bad_channel_id_names_the_rule_and_the_place_and_never_the_id() {
        let long = "a".repeat(129);
        for (text, said) in [
            ("ro om", "character 3 is a space"),
            ("roé", "character 3 is not allowed"),
            ("ro!m", "character 3 is not allowed"),
            ("_room", "first character"),
            ("#", "empty"),
            (long.as_str(), "129 characters, more than 128"),
        ] {
            let why = run(&["--profile", "p", "channels", "join", text]).expect_err(text);
            assert!(why.contains(said), "{text}: {why}");
            assert!(
                !why.contains(text.trim_start_matches('#')) || text == "#",
                "{text}: {why}"
            );
            assert!(!why.contains('é') && !why.contains('!'), "{text}: {why}");
        }
    }

    /// G7: `listen --events` takes a list of the events listen prints,
    /// each once, and `--conversation` a conversation as `send` does;
    /// neither applies elsewhere, an unknown event is refused, and
    /// `input-refused` is never filtered. Mutation: an unknown event
    /// taken.
    #[test]
    fn listen_filters_name_events_and_a_conversation() {
        let filter = |args: &[&str]| match verb(args) {
            Verb::Listen { filter, .. } => filter,
            other => panic!("{other:?}"),
        };
        let f = filter(&[
            "--profile",
            "p",
            "listen",
            "--events",
            "message, path,message",
            "--conversation",
            PEER,
        ]);
        assert_eq!(f.events, Some(vec!["message", "path"]));
        assert!(matches!(
            &f.conversation,
            Some(ConversationKey::Direct { endpoint: None, .. })
        ));
        assert!(f.passes("message", f.conversation.as_ref()));
        assert!(!f.passes("outbound", None), "not named");
        assert!(f.passes("path", None), "this node's own: no conversation");
        assert_eq!(
            filter(&["--profile", "p", "listen"]),
            ListenFilter::default()
        );
        for wrong in [
            vec!["--profile", "p", "listen", "--events", "messages"],
            vec!["--profile", "p", "listen", "--events", "input-refused"],
            vec!["--profile", "p", "listen", "--events", ""],
            vec!["--profile", "p", "listen", "--conversation", "nope"],
            vec!["--profile", "p", "status", "--events", "message"],
            vec!["--profile", "p", "status", "--conversation", PEER],
        ] {
            assert!(run(&wrong).is_err(), "{wrong:?}");
        }
    }

    /// `<peer>` names every conversation with it, `<peer>/<endpoint>` the
    /// one; a peer's event (no endpoint) is any of its conversations', and
    /// a channel only itself. Mutation: an endpoint-less filter matching
    /// one endpoint only.
    #[test]
    fn a_conversation_filter_names_a_peer_or_one_of_its_endpoints() {
        let direct = |e: Option<&str>| ConversationKey::Direct {
            peer: TransportIdentity::parse(PEER).expect("a PeerId"),
            endpoint: e.map(endpoint_id),
        };
        let on = |c: ConversationKey| ListenFilter {
            events: None,
            conversation: Some(c),
        };
        assert!(on(direct(None)).passes("message", Some(&direct(Some("human")))));
        assert!(on(direct(Some("human"))).passes("path", Some(&direct(None))));
        assert!(!on(direct(Some("human"))).passes("message", Some(&direct(Some("other")))));
        let channel = ConversationKey::Channel(ChannelId::parse("news").expect("a channel"));
        assert!(!on(channel.clone()).passes("path", Some(&direct(None))));
        assert!(on(channel.clone()).passes("message", Some(&channel)));
    }

    #[test]
    fn help_wins_anywhere_and_wait_defaults() {
        assert_eq!(run(&["status", "--help"]), Ok(Command::Help));
        assert_eq!(
            run(&["--profile", "p", "status"]),
            Ok(Command::Run {
                profile: "p".to_owned(),
                verb: Verb::Status,
                json: false,
                wait: DEFAULT_WAIT,
                endpoint: None,
            })
        );
    }
}
