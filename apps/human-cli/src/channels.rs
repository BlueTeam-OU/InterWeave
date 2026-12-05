// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! `channels`: an identity's channels as the Chats list holds them for it
//! (`architecture/clients/human/STATE.md`, "An identity's joined
//! channels": the command line's list is "the same set the graphical
//! list holds for that identity, the configuration's channels named as
//! the configuration's"; design/2026-12-03-channel-join-leave.md). The
//! identity is the one the run speaks as: `--endpoint`'s, else the
//! first, and every JSON line names it.

use std::fmt::Write as _;

use interweave_human_ui_model::{ChannelStanding, ConversationKey};
use interweave_local_client_api::AdminBinding;
use serde_json::json;

use crate::Failure;
use crate::output;
use crate::session::Session;
use crate::verbs::{Run, look};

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
