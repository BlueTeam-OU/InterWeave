// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! A waiting post's drawn and announced status, through Slint's testing
//! backend: in a channel it reads the channel form and never "the peer",
//! in a direct conversation the peer form
//! (`design/2026-10-16-message-swipe.md` section 9 "A waiting post",
//! acceptance 8). The words of every pair are `waiting_text`'s own test;
//! what is proved here is that the view hands it the conversation's kind
//! for the drawn row and for the announcement.

#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use interweave_human_chat_protocol::{HumanChatV2, MessageKind};
use interweave_human_client_api::{
    ClientEvent, Destination, OutboundStatus, OutboundUpdate, SendProblem,
};
use interweave_human_core::{AppMessageId, RowId};
use interweave_human_ui_model::{ConversationKey, RuntimeHost, UiModel};
use interweave_human_ui_slint::View;
use interweave_profile_identity::ProfileIdentity;
use interweave_test_support::endpoint_keys::endpoint_id;
use interweave_transport_api::ChannelId;
use slint::platform::update_timers_and_animations;
use slint::{ComponentHandle as _, Model as _};

const CHANNEL_MAYBE_BUSY: &str = "May have reached the channel. Still sending, started just now. Last attempt: the network was busy";
const DIRECT_MAYBE_BUSY: &str = "May have reached the peer. Still sending, started just now. Last attempt: the network or the peer was busy";

fn envelope() -> HumanChatV2 {
    HumanChatV2 {
        v: 2,
        kind: MessageKind::Text,
        app_message_id: format!("{:032x}", 1),
        text: "out".to_owned(),
        reply_to: None,
        sent_at_ms: None,
        from_endpoint: None,
    }
}

/// A fixed wall clock, so a post written at `NOW` reads "just now".
const NOW: u64 = 1_800_000_000_000;

fn view() -> View {
    thread_local! {
        static PLATFORM: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }
    // The platform is set once per thread, and the test makes two views.
    if !PLATFORM.replace(true) {
        i_slint_backend_testing::init_no_event_loop();
    }
    let mut view = View::new(RuntimeHost::Embedded).expect("a window");
    view.set_clock(|| NOW, |_| 0);
    view.window().show().expect("shown");
    view
}

fn status(problem: Option<SendProblem>) -> ClientEvent {
    ClientEvent::Outbound(OutboundUpdate {
        row: RowId::from_stored(1),
        app_message_id: AppMessageId::parse(format!("{:032x}", 1)).expect("an id"),
        status: OutboundStatus::Unconfirmed {
            next_retry_at: Some(1),
            last_problem: problem,
        },
        last_code: None,
    })
}

/// The one post's drawn status, once `key` is open; `after` then changes
/// its status to may-have-reached with a busy problem, and what the
/// window announces is returned with the drawn text.
fn shown_and_announced(destination: &Destination, key: &ConversationKey) -> (String, String) {
    let mut view = view();
    let mut model = UiModel::new();
    model.sent(RowId::from_stored(1), destination, envelope(), NOW);
    view.select(key.clone());
    let _ = view.take_events(&model);
    view.render(&model);
    // The first render sets the baseline; the change below is announced.
    model.client_event(status(Some(SendProblem::Busy)));
    let _ = view.take_events(&model);
    view.render(&model);
    update_timers_and_animations();
    let drawn = view
        .window()
        .get_messages()
        .iter()
        .map(|r| r.status.to_string())
        .collect::<Vec<_>>();
    assert_eq!(drawn.len(), 1, "one post: {drawn:?}");
    let a = view.window().get_announcement_a().to_string();
    let b = view.window().get_announcement_b().to_string();
    (drawn[0].clone(), if a.is_empty() { b } else { a })
}

/// A channel post that may have reached the channel and met a busy
/// network reads the channel form, drawn and announced, never "the
/// peer"; the same status in a direct conversation reads the peer form.
/// Mutation: `status_text` handed `false` for every item -- the channel
/// half fails.
#[test]
fn a_waiting_posts_drawn_and_announced_status_follows_the_conversations_kind() {
    let channel = ChannelId::parse("general").expect("channel");
    let (drawn, announced) = shown_and_announced(
        &Destination::Broadcast(channel.clone()),
        &ConversationKey::Channel(channel),
    );
    assert_eq!(drawn, CHANNEL_MAYBE_BUSY);
    assert!(announced.contains(CHANNEL_MAYBE_BUSY), "{announced}");
    assert!(!drawn.contains("peer") && !announced.contains("peer"));

    let peer = ProfileIdentity::generate()
        .transport_identity()
        .expect("a peer id");
    let key = ConversationKey::Direct {
        peer: peer.clone(),
        endpoint: Some(endpoint_id("human")),
    };
    let (drawn, announced) = shown_and_announced(
        &Destination::Direct {
            peer,
            endpoint: Some(endpoint_id("human")),
        },
        &key,
    );
    assert_eq!(drawn, DIRECT_MAYBE_BUSY);
    assert!(announced.contains(DIRECT_MAYBE_BUSY), "{announced}");
}
