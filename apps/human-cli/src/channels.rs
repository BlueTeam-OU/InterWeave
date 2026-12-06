// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! `channels`, `channels join` and `channels leave`: an identity's
//! channels as the Chats list holds them for it, the Join page and a
//! channel's Leave dialog (`architecture/clients/human/STATE.md`, "An
//! identity's joined channels": the command line's list is "the same set
//! the graphical list holds for that identity, the configuration's
//! channels named as the configuration's"; design/2026-12-03-channel-join-leave.md).
//! The identity is the one the run speaks as: `--endpoint`'s, else the
//! first, and every line of an act names it.

use std::fmt::Write as _;
use std::time::Instant;

use interweave_human_app_core::{IdentityTold, Update};
use interweave_human_ui_model::{
    ChannelStanding, ChannelsInput, ConversationKey, JoinControl, JoinOutcome, LeaveCounts,
    LeaveEnding, ViewEvent,
};
use interweave_local_client_api::AdminBinding;
use interweave_transport_api::{ChannelId, EndpointId};
use serde_json::json;

use crate::Failure;
use crate::output;
use crate::session::{Opening, STEP, Session};
use crate::verbs::{Run, look, ready};

/// A channel's standing, as the command line names it. A channel no
/// stored join and no configuration stands for is `not-joined`: STATE.md
/// says that on the command line such a channel "is a channel not joined,
/// and is shown as one", one left in this run included
/// (`each_standing_has_its_token`).
pub(crate) const fn standing_token(standing: Option<ChannelStanding>) -> &'static str {
    match standing {
        Some(ChannelStanding::Joined) => "joined",
        Some(ChannelStanding::Settings) => "settings",
        Some(ChannelStanding::NotJoinedNow) => "not-joined-now",
        Some(ChannelStanding::Left | ChannelStanding::NotHeld) | None => "not-joined",
    }
}

/// `channels`: one line per channel the model lists for the identity, in
/// the list's order, with its standing and its unread count. What the
/// daemon held for the identity is handed over first when a session
/// opens, and with a session open a stored join it refused reads
/// `not-joined-now`; with none, the store's rows are listed as they are.
///
/// # Errors
/// None of its own: a session that does not open is said on stderr, as
/// `conversations` says it.
pub(crate) async fn list<B: interweave_human_transport_client::SessionBinding, A: AdminBinding>(
    s: &mut Session<B, A>,
    r: &Run<'_>,
    out: &mut String,
) -> Result<(), Failure> {
    look(s, r).await;
    let identity = s.identity().as_str().to_owned();
    let model = s.model();
    for summary in model.conversations() {
        let ConversationKey::Channel(channel) = &summary.key else {
            continue;
        };
        let standing = standing_token(model.channel_standing(channel));
        let name = format!("#{}", channel.as_str());
        if r.json {
            out.push_str(&output::json_line(&json!({
                "channel": name,
                "standing": standing,
                "unread": summary.unread,
                "identity": identity,
            })));
        } else {
            let _ = writeln!(out, "{name}  {standing}  {} unread", summary.unread);
        }
    }
    Ok(())
}

/// The line an act on `channel` prints: its token first, then the channel
/// and the identity it acted as, so the output names the identity
/// whichever way it was chosen; with `--json`, `{ending, channel,
/// identity}`.
fn act_line(token: &str, channel: &ChannelId, identity: &EndpointId, json: bool) -> String {
    let name = format!("#{}", channel.as_str());
    if json {
        output::json_line(&json!({
            "ending": token,
            "channel": name,
            "identity": identity.as_str(),
        }))
    } else {
        format!("{token} {name} as {}\n", identity.as_str())
    }
}

/// How a Join ended, as the command line says it: the token it prints,
/// if any, and how the run ends. `None` is a Join with no answer by
/// `--wait`, which the run's end then ends with its session: nothing
/// holds a join no row stands for (STATE.md). A refusal by the session
/// says nothing of a later try, which a full table would not reward
/// (`each_join_outcome_has_its_token_and_exit`).
pub(crate) fn join_ending(
    outcome: Option<JoinOutcome>,
) -> (Option<&'static str>, Result<(), Failure>) {
    let refused = |why: &str| Err(Failure::Refused(why.to_owned()));
    match outcome {
        Some(JoinOutcome::Joined { .. }) => (Some("joined"), Ok(())),
        Some(JoinOutcome::AlreadyJoined) => (Some("already-joined"), Ok(())),
        Some(JoinOutcome::NotJoinedNow) => (Some("not-joined-now"), Ok(())),
        Some(JoinOutcome::Settings) => (Some("settings"), Ok(())),
        Some(JoinOutcome::Limit) => (
            Some("limit"),
            refused(&format!(
                "the identity has joined {} channels, the most it can: leave one to join \
                 another. Nothing was saved",
                interweave_human_ui_model::JOIN_CAP
            )),
        ),
        Some(JoinOutcome::NoSession) => (
            None,
            Err(Failure::Unreachable(
                "the identity's session ended before the join was asked. Nothing was saved"
                    .to_owned(),
            )),
        ),
        Some(JoinOutcome::Refused) => (
            Some("refused"),
            refused("the session refused to join the channel. Nothing was saved"),
        ),
        Some(JoinOutcome::Failed) => (
            Some("not-saved"),
            refused(
                "the join was not saved: its answer was lost or its row was not written, and \
                 the session's join was ended",
            ),
        ),
        None => (
            Some("not-saved"),
            refused(
                "no answer came before --wait ended: the join ends with this run's session, \
                 and nothing was saved",
            ),
        ),
    }
}

/// `channels join <channel>`: what the Join page does with it (design
/// §5.1), as the identity the run speaks as. A channel the identity
/// already holds -- the configuration's, or a stored join's -- and the
/// 65th are answered before any session is asked for, so they need no
/// daemon; whether the session holds a stored join is read from a session
/// when one opens (`not-joined-now`). Else the session is asked, and the
/// run waits up to `--wait` for the answer and the stored join's commit.
///
/// # Errors
/// [`join_ending`]'s; no daemon is exit 3, as for any verb that needs
/// the session.
pub(crate) async fn join<B: interweave_human_transport_client::SessionBinding, A: AdminBinding>(
    s: &mut Session<B, A>,
    r: &Run<'_>,
    channel: &ChannelId,
    out: &mut String,
) -> Result<(), Failure> {
    let (token, result) = joined(s, r, channel).await;
    if let Some(token) = token {
        out.push_str(&act_line(token, channel, s.identity(), r.json));
    }
    result
}

async fn joined<B: interweave_human_transport_client::SessionBinding, A: AdminBinding>(
    s: &mut Session<B, A>,
    r: &Run<'_>,
    channel: &ChannelId,
) -> (Option<&'static str>, Result<(), Failure>) {
    match s.model().channel_standing(channel) {
        Some(ChannelStanding::Settings) => return join_ending(Some(JoinOutcome::Settings)),
        Some(ChannelStanding::Joined | ChannelStanding::NotJoinedNow) => {
            if s.open(r.until).await == Opening::Ready {
                s.settle(r.until).await;
            }
            let outcome =
                if s.model().channel_standing(channel) == Some(ChannelStanding::NotJoinedNow) {
                    JoinOutcome::NotJoinedNow
                } else {
                    JoinOutcome::AlreadyJoined
                };
            return join_ending(Some(outcome));
        }
        _ => {}
    }
    let typed = channel.as_str().to_owned();
    s.will(move |_| {
        vec![
            ViewEvent::Channels(ChannelsInput::OpenJoin),
            ViewEvent::Channels(ChannelsInput::Field(typed)),
        ]
    });
    s.act().await;
    // At the limit the page shows `JoinLimit` in Join's place (§6.2).
    if s.model()
        .join_page()
        .is_some_and(|page| matches!(page.join, JoinControl::Limit(_)))
    {
        return join_ending(Some(JoinOutcome::Limit));
    }
    if let Err(failure) = ready(s, r).await {
        return (None, Err(failure));
    }
    s.will(|_| vec![ViewEvent::Channels(ChannelsInput::Join)]);
    loop {
        s.step().await;
        let answer = s
            .take_updates()
            .into_iter()
            .find_map(|update| match update {
                Update::JoinEnded {
                    channel: c,
                    outcome,
                } if c == *channel => Some(outcome),
                _ => None,
            });
        if let Some(outcome) = answer {
            return join_ending(Some(outcome));
        }
        if Instant::now() >= r.until {
            return join_ending(None);
        }
        tokio::time::sleep(STEP).await;
    }
}

/// The flags that confirm a Leave that cancels `pending` posts: what the
/// listing run prints for the confirming run to add, so the count the
/// person was shown is the count the confirming run carries.
fn confirm_flags(pending: u64) -> String {
    if pending == 0 {
        "--confirm leave".to_owned()
    } else {
        format!("--confirm leave --pending {pending}")
    }
}

/// What a Leave would do, as `channels leave` without `--confirm leave`
/// prints it: the unread and kept posts that stay, the posts waiting to
/// be sent that it cancels, of which those that may already have arrived
/// are counted apart and never said to be unsent (STATE.md, A
/// 2026-12-05), and the flags that confirm it with that count.
fn would_leave(channel: &ChannelId, identity: &EndpointId, c: LeaveCounts, json: bool) -> String {
    if json {
        return output::json_line(&json!({
            "ending": "would-leave",
            "channel": format!("#{}", channel.as_str()),
            "identity": identity.as_str(),
            "unread": c.unread,
            "kept": c.kept,
            "pending": c.pending,
            "may_have_reached": c.may_have_reached,
            "confirm": confirm_flags(c.pending),
            "left": false,
        }));
    }
    let mut out = act_line("would-leave", channel, identity, false);
    let _ = writeln!(
        out,
        "keeps {} unread and {} kept; cancels {} waiting to be sent, {} of which may already \
         have arrived",
        c.unread, c.kept, c.pending, c.may_have_reached
    );
    let _ = writeln!(out, "to leave, add: {}", confirm_flags(c.pending));
    out
}

/// A confirming run refused for more posts waiting than it carried: the
/// recount (`None` where it could not be read again) and the count
/// confirmed, on the token's line.
fn more_pending(
    channel: &ChannelId,
    identity: &EndpointId,
    recount: Option<u64>,
    confirmed: u64,
    json: bool,
) -> String {
    if json {
        return output::json_line(&json!({
            "ending": "more-pending",
            "channel": format!("#{}", channel.as_str()),
            "identity": identity.as_str(),
            "pending": recount,
            "confirmed": confirmed,
        }));
    }
    let recount = recount.map_or_else(|| "unknown".to_owned(), |n| n.to_string());
    format!(
        "more-pending #{} as {} pending {recount} confirmed {confirmed}\n",
        channel.as_str(),
        identity.as_str()
    )
}

/// The Leave dialog closed with nothing left, as its Cancel closes it.
async fn cancel_dialog<B: interweave_human_transport_client::SessionBinding, A: AdminBinding>(
    s: &mut Session<B, A>,
) {
    s.will(|_| vec![ViewEvent::Channels(ChannelsInput::CancelLeave)]);
    s.act().await;
}

/// The Leave dialog's counts for `channel`, as its opening asks them;
/// `None` where they cannot be read.
async fn counted<B: interweave_human_transport_client::SessionBinding, A: AdminBinding>(
    s: &mut Session<B, A>,
    channel: &ChannelId,
) -> Option<LeaveCounts> {
    let opened = channel.clone();
    s.will(move |_| vec![ViewEvent::Channels(ChannelsInput::OpenLeave(opened))]);
    s.act().await;
    s.take_told().into_iter().find_map(|told| match told {
        IdentityTold::LeaveCount {
            channel: c, counts, ..
        } if c == *channel => counts,
        _ => None,
    })
}

/// `channels leave <channel> [--confirm leave [--pending <n>]]`: what the
/// channel's Leave dialog does (design §7.2), as the identity the run
/// speaks as. It opens no session: with none the delete is the whole act
/// (§7.3). The configuration's channel (`settings`) and one no stored
/// join of the identity stands for (`not-joined`) are refused by name,
/// exit 1.
///
/// Without `--confirm leave` (`confirm` `None`) it prints the dialog's
/// counts and the flags that confirm them (`would-leave`) and leaves
/// nothing, exit 1, as `identities remove` without its word does. STATE.md:
/// "the confirming run carries the count the person confirmed and is
/// refused where the recount is higher". `confirm` is that count
/// (`--pending`, 0 when absent): a recount above it is refused with
/// nothing changed, `more-pending` and the recount
/// (`a_leave_whose_recount_is_higher_than_confirmed_is_refused_and_changes_nothing`);
/// one equal or fewer leaves, and `cancelled` is what the store's
/// transaction cancelled
/// (`leave_with_confirm_cancels_the_pending_posts_and_says_how_many`).
///
/// # Errors
/// Refused (1) as above; the store's class (5) where the counts cannot be
/// read or the store does not take the Leave, nothing changed.
pub(crate) async fn leave<B: interweave_human_transport_client::SessionBinding, A: AdminBinding>(
    s: &mut Session<B, A>,
    r: &Run<'_>,
    channel: &ChannelId,
    confirm: Option<u64>,
    out: &mut String,
) -> Result<(), Failure> {
    let identity = s.identity().clone();
    match s.model().channel_standing(channel) {
        Some(ChannelStanding::Joined | ChannelStanding::NotJoinedNow) => {}
        Some(ChannelStanding::Settings) => {
            out.push_str(&act_line("settings", channel, &identity, r.json));
            return Err(Failure::Refused(
                "the channel is the configuration's (channels.desired), which no Leave \
                 leaves. Nothing was changed"
                    .to_owned(),
            ));
        }
        _ => {
            out.push_str(&act_line("not-joined", channel, &identity, r.json));
            return Err(Failure::Refused(
                "the identity has not joined the channel. Nothing was changed".to_owned(),
            ));
        }
    }
    s.changes_channels();
    let Some(counts) = counted(s, channel).await else {
        return Err(Failure::Store(
            "the channel's posts could not be counted, so the leave was refused. Nothing was \
             changed"
                .to_owned(),
        ));
    };
    let Some(told) = confirm else {
        cancel_dialog(s).await;
        out.push_str(&would_leave(channel, &identity, counts, r.json));
        return Err(Failure::Refused(format!(
            "nothing was left: a leave needs the person's word, run it again with {}",
            confirm_flags(counts.pending)
        )));
    };
    let refused_more = |recount: Option<u64>, out: &mut String| {
        out.push_str(&more_pending(channel, &identity, recount, told, r.json));
        Err(Failure::Refused(format!(
            "nothing was left: more posts wait to be sent to the channel than the {told} \
             confirmed; list it again and confirm the count it prints"
        )))
    };
    // The dialog's Leave carries the count it showed, which the store
    // recounts in the row's transaction; a count above the one the person
    // confirmed in the listing run is refused here, before it.
    if counts.pending > told {
        cancel_dialog(s).await;
        return refused_more(Some(counts.pending), out);
    }
    s.will(|_| vec![ViewEvent::Channels(ChannelsInput::ConfirmLeave)]);
    s.act().await;
    let ended = s.take_told().into_iter().find_map(|told| match told {
        IdentityTold::LeaveEnded {
            channel: c, ending, ..
        } if c == *channel => Some(ending),
        _ => None,
    });
    match ended {
        Some(LeaveEnding::Done { cancelled }) => {
            if r.json {
                out.push_str(&output::json_line(&json!({
                    "ending": "left",
                    "channel": format!("#{}", channel.as_str()),
                    "identity": identity.as_str(),
                    "cancelled": cancelled.len(),
                })));
            } else {
                out.push_str(&act_line("left", channel, &identity, false));
                let _ = writeln!(out, "cancelled {}", cancelled.len());
            }
            Ok(())
        }
        // A post made to wait between the count and the transaction.
        Some(LeaveEnding::MorePending) => {
            let recount = counted(s, channel).await.map(|c| c.pending);
            refused_more(recount, out)
        }
        Some(LeaveEnding::Failed) | None => Err(Failure::Store(
            "the message store did not take the leave. Nothing was changed".to_owned(),
        )),
    }
}
