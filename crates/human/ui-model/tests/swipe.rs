// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! Swipe actions, Hide and the snackbar's Undo, through the model's
//! public surface (`design/2026-10-16-message-swipe.md` §3, §5, §7, §8,
//! §10, and its acceptance item 18).

#![allow(clippy::expect_used, clippy::panic)]

use interweave_human_chat_protocol::{HumanChatV2, MessageKind};
use interweave_human_client_api::{
    ClientEvent, Destination, Origin, OutboundStatus, OutboundUpdate, Received,
};
use interweave_human_core::{AppMessageId, RowId};
use interweave_human_ui_model::LabelKey;
use interweave_human_ui_model::{
    Anchor, Announce, Confirmation, ConversationKey, FocusTarget, Intent, ItemKey, ListedInbound,
    NewestRow, Reply, RowAction, SESSION_ITEM_CAP, StoredSummary, SwipeOffer, Table, UiModel,
    UndoClosed,
};
use interweave_profile_identity::ProfileIdentity;
use interweave_test_support::endpoint_keys::endpoint_id;
use interweave_transport_api::{ChannelId, EndpointId, TransportIdentity};

fn peer() -> TransportIdentity {
    ProfileIdentity::generate()
        .transport_identity()
        .expect("peer id")
}

fn endpoint(name: &str) -> EndpointId {
    endpoint_id(name)
}

fn envelope(id: u32, text: &str) -> HumanChatV2 {
    HumanChatV2 {
        v: 2,
        kind: MessageKind::Text,
        app_message_id: format!("{id:032x}"),
        text: text.to_owned(),
        reply_to: None,
        sent_at_ms: None,
        from_endpoint: None,
    }
}

fn row(n: i64) -> RowId {
    RowId::from_stored(n)
}

fn key(from: &TransportIdentity) -> ConversationKey {
    ConversationKey::Direct {
        peer: from.clone(),
        endpoint: Some(endpoint("human")),
    }
}

fn destination(to: &TransportIdentity) -> Destination {
    Destination::Direct {
        peer: to.clone(),
        endpoint: Some(endpoint("human")),
    }
}

/// An unread message from `from` as unread row `n`, shown at `at`.
fn unread(model: &mut UiModel, from: &TransportIdentity, n: i64, at: u64) -> ItemKey {
    model.unread_listed(vec![ListedInbound {
        row: row(n),
        origin: Origin::Direct {
            peer: from.clone(),
            endpoint: endpoint("human"),
        },
        envelope: envelope(u32::try_from(n).expect("small"), "hello"),
        received_at: at,
    }]);
    item_at(model, &key(from), at)
}

/// The item `conversation` shows at local time `at`.
fn item_at(model: &UiModel, conversation: &ConversationKey, at: u64) -> ItemKey {
    model
        .messages(conversation)
        .iter()
        .find(|m| m.local_at == at)
        .expect("shown")
        .key
}

/// A read, unkept message: kind A.
fn read(model: &mut UiModel, from: &TransportIdentity, n: i64, at: u64) -> ItemKey {
    let item = unread(model, from, n, at);
    model.read(row(n));
    item
}

/// A pending message to `to` as pending row `n`: kind C.
fn pending(model: &mut UiModel, to: &TransportIdentity, n: i64, at: u64) -> ItemKey {
    model.sent(
        row(n),
        &destination(to),
        envelope(1000 + u32::try_from(n).expect("small"), "out"),
        at,
    );
    item_at(model, &key(to), at)
}

fn status(model: &mut UiModel, n: i64, status: OutboundStatus) {
    model.client_event(ClientEvent::Outbound(OutboundUpdate {
        row: row(n),
        app_message_id: AppMessageId::parse(format!("{:032x}", 1000 + n)).expect("id"),
        status,
        last_code: None,
    }));
}

/// The person cancelled pending row `n`, and the facade did it.
fn cancel(model: &mut UiModel, n: i64, restorable: bool) {
    status(
        model,
        n,
        OutboundStatus::Cancelled {
            may_have_reached: false,
        },
    );
    model.cancelled(row(n), restorable);
}

fn shown(model: &UiModel, conversation: &ConversationKey) -> Vec<ItemKey> {
    model.messages(conversation).iter().map(|m| m.key).collect()
}

fn snack_id(model: &UiModel) -> u64 {
    model.snackbar().expect("a snackbar").id
}

// --- which swipes are offered (§3) -----------------------------------------

#[test]
fn the_offer_follows_actions_and_the_hide_rule_for_kinds_a_to_d() {
    let p = peer();
    let mut model = UiModel::new();
    let kind_a = read(&mut model, &p, 1, 1);
    let kind_b = read(&mut model, &p, 2, 2);
    model.kept(kind_b, row(20));
    let kind_c = pending(&mut model, &p, 3, 3);
    let kind_d = pending(&mut model, &p, 4, 4);
    status(
        &mut model,
        4,
        OutboundStatus::Accepted {
            endpoint: endpoint("human"),
        },
    );
    let still_unread = unread(&mut model, &p, 5, 5);

    assert_eq!(
        model.swipe_offer(kind_a),
        SwipeOffer {
            toward_end: Some(RowAction::Keep),
            toward_start: Some(RowAction::Hide),
        },
        "A: Keep one way, Hide the other"
    );
    assert_eq!(
        model.row_actions(kind_a),
        [RowAction::Keep, RowAction::Hide]
    );
    assert_eq!(
        model.swipe_offer(kind_b),
        SwipeOffer {
            toward_end: None,
            toward_start: Some(RowAction::Unkeep),
        },
        "B: Unkeep only"
    );
    assert_eq!(
        model.swipe_offer(kind_c),
        SwipeOffer {
            toward_end: Some(RowAction::Retry),
            toward_start: Some(RowAction::Cancel),
        },
        "C: Retry one way, Cancel the other"
    );
    assert_eq!(
        model.row_actions(kind_c),
        [RowAction::Retry, RowAction::Cancel]
    );
    assert_eq!(
        model.swipe_offer(kind_d),
        SwipeOffer::default(),
        "D: nothing"
    );
    assert!(model.row_actions(kind_d).is_empty());
    assert_eq!(
        model.swipe_offer(still_unread),
        SwipeOffer::default(),
        "an unread row has no action: reading it is the view's"
    );
}

#[test]
fn a_row_whose_copy_is_gone_offers_hide_and_no_keep() {
    let p = peer();
    let mut model = UiModel::new();
    let a = read(&mut model, &p, 1, 1);
    model.copy_gone(a);
    assert!(model.actions(a).is_empty());
    assert_eq!(
        model.swipe_offer(a),
        SwipeOffer {
            toward_end: None,
            toward_start: Some(RowAction::Hide),
        },
        "hiding needs no copy"
    );
}

#[test]
fn a_conversation_is_offered_for_hiding_only_holding_read_unkept_or_finished_messages() {
    let p = peer();
    let mut model = UiModel::new();
    let k = key(&p);
    assert!(!model.conversation_hide_offered(&k), "nothing shown");
    read(&mut model, &p, 1, 1);
    pending(&mut model, &p, 2, 2);
    assert!(!model.conversation_hide_offered(&k), "a pending message");
    status(
        &mut model,
        2,
        OutboundStatus::Accepted {
            endpoint: endpoint("human"),
        },
    );
    assert!(model.conversation_hide_offered(&k), "A and D only");
    assert_eq!(
        model.hide_conversation_intent(&k),
        Some(Intent::HideConversation(k.clone()))
    );
    let u = unread(&mut model, &p, 3, 3);
    assert!(!model.conversation_hide_offered(&k), "an unread message");
    model.read(row(3));
    model.kept(u, row(30));
    assert!(!model.conversation_hide_offered(&k), "a kept message");
    assert_eq!(model.hide_conversation_intent(&k), None);
}

// --- commit raises the intent at once (§5, §8) -----------------------------

#[test]
fn unkeep_and_cancel_raise_their_intent_at_commit_and_closing_raises_none() {
    let p = peer();
    let mut model = UiModel::new();
    let b = read(&mut model, &p, 1, 1);
    model.kept(b, row(10));
    let c = pending(&mut model, &p, 2, 2);

    assert_eq!(
        model.intent_for(b, RowAction::Unkeep),
        Some(Intent::Unkeep(row(10)))
    );
    assert_eq!(
        model.intent_for(c, RowAction::Cancel),
        Some(Intent::Cancel(row(2)))
    );

    // The facade carried both out; closing their snackbars raises
    // nothing -- there is nothing left to raise -- and lets go only of
    // what the Undo needed.
    model.unkept(row(10));
    let id = snack_id(&model);
    model.snackbar_closed(id);
    assert!(model.take_released().is_empty());
    cancel(&mut model, 2, true);
    let id = snack_id(&model);
    model.snackbar_closed(id);
    let released = model.take_released();
    assert_eq!(released.cancelled, [row(2)]);
    assert!(released.copies.is_empty());
}

#[test]
fn a_swipe_is_rechecked_at_commit() {
    let p = peer();
    let mut model = UiModel::new();
    let c = pending(&mut model, &p, 1, 1);
    assert!(model.swipe_offer(c).toward_start.is_some());
    // Accepted under the finger: the row springs back, nothing is raised.
    status(
        &mut model,
        1,
        OutboundStatus::Accepted {
            endpoint: endpoint("human"),
        },
    );
    assert_eq!(model.intent_for(c, RowAction::Cancel), None);
    assert_eq!(model.intent_for(c, RowAction::Retry), None);
    assert_eq!(model.intent_for(c, RowAction::Hide), None);
}

// --- each Undo is the reverse action (§5, item 18) -------------------------

#[test]
fn the_undo_of_keep_raises_unkeep_and_its_result_is_a_restore_not_a_snackbar() {
    let p = peer();
    let mut model = UiModel::new();
    let a = read(&mut model, &p, 1, 1);
    let keep = model.intent_for(a, RowAction::Keep).expect("offered");
    assert_eq!(
        keep,
        Intent::Keep {
            item: a,
            from: (Table::Unread, row(1))
        }
    );
    model.kept(a, row(10));
    let snack = model.snackbar().expect("Kept is confirmed");
    assert_eq!(snack.confirms, Confirmation::Kept);
    assert!(snack.undo);
    assert_eq!(
        model.outcome().and_then(|o| o.announce),
        Some(Announce::Confirmed(Confirmation::Kept))
    );

    assert_eq!(model.undo(snack.id), Some(Intent::Unkeep(row(10))));
    assert!(model.snackbar().is_none(), "one Undo per snackbar");
    assert_eq!(
        model.undo(snack.id),
        None,
        "two undos in a row are not possible"
    );
    model.unkept(row(10));
    assert!(model.snackbar().is_none(), "an Undo's result opens none");
    let outcome = model.outcome().expect("outcome");
    assert_eq!(outcome.announce, Some(Announce::Restored));
    assert_eq!(outcome.focus, Some(FocusTarget::Item(a)));
}

#[test]
fn the_undo_of_unkeep_raises_keep_from_the_released_kept_row() {
    let p = peer();
    let mut model = UiModel::new();
    let b = read(&mut model, &p, 1, 1);
    model.kept(b, row(10));
    let first = snack_id(&model);
    model.snackbar_closed(first);
    model.unkept(row(10));
    let snack = model.snackbar().expect("Unkeep is confirmed");
    assert_eq!(snack.confirms, Confirmation::Unkept);
    assert!(snack.undo);
    assert_eq!(
        model.undo(snack.id),
        Some(Intent::Keep {
            item: b,
            from: (Table::Kept, row(10))
        })
    );
    model.kept(b, row(11));
    assert!(model.snackbar().is_none());
    assert_eq!(
        model.outcome().and_then(|o| o.announce),
        Some(Announce::Restored)
    );
}

#[test]
fn with_its_copy_gone_the_unkeep_snackbar_offers_no_undo() {
    let p = peer();
    let mut model = UiModel::new();
    let b = read(&mut model, &p, 1, 1);
    model.kept(b, row(10));
    model.unkept(row(10));
    model.copy_gone(b);
    let snack = model.snackbar().expect("still confirmed");
    assert_eq!(snack.confirms, Confirmation::Unkept);
    assert!(!snack.undo, "never an Undo that would fail");
    assert_eq!(model.undo(snack.id), None);
}

#[test]
fn the_undo_of_cancel_raises_restore_and_brings_the_row_back_in_its_place() {
    let p = peer();
    let mut model = UiModel::new();
    let k = key(&p);
    let before = read(&mut model, &p, 1, 1);
    let c = pending(&mut model, &p, 2, 2);
    let after = read(&mut model, &p, 3, 3);
    assert_eq!(shown(&model, &k), [before, c, after]);

    cancel(&mut model, 2, true);
    assert_eq!(shown(&model, &k), [before, after], "the row leaves");
    let snack = model.snackbar().expect("Cancel is confirmed");
    assert_eq!(
        snack.confirms,
        Confirmation::Cancelled {
            may_have_reached: false,
            channel: false,
        }
    );
    assert_eq!(
        model.outcome().and_then(|o| o.focus.clone()),
        Some(FocusTarget::Item(after)),
        "focus to the next row"
    );
    assert_eq!(model.undo(snack.id), Some(Intent::Restore(row(2))));
    model.restored(row(2), row(9));
    assert_eq!(shown(&model, &k), [before, c, after], "in its old place");
    assert_eq!(
        model.actions(c),
        [Intent::Retry(row(9)), Intent::Cancel(row(9))],
        "pending again, as the restored row"
    );
    let outcome = model.outcome().expect("outcome");
    assert_eq!(outcome.announce, Some(Announce::Restored));
    assert_eq!(outcome.focus, Some(FocusTarget::Item(c)));

    // And it can be cancelled again, under the row it now holds.
    cancel(&mut model, 9, true);
    assert_eq!(shown(&model, &k), [before, after]);
}

#[test]
fn a_cancel_says_may_have_been_received_in_the_rows_own_words() {
    let p = peer();
    let mut model = UiModel::new();
    pending(&mut model, &p, 1, 1);
    status(
        &mut model,
        1,
        OutboundStatus::Cancelled {
            may_have_reached: true,
        },
    );
    model.cancelled(row(1), true);
    assert_eq!(
        model.snackbar().expect("confirmed").confirms,
        Confirmation::Cancelled {
            may_have_reached: true,
            channel: false,
        }
    );
}

#[test]
fn a_cancel_with_no_record_to_restore_offers_no_undo() {
    let p = peer();
    let mut model = UiModel::new();
    pending(&mut model, &p, 1, 1);
    cancel(&mut model, 1, false);
    let snack = model.snackbar().expect("still confirmed");
    assert!(!snack.undo);
    assert_eq!(model.undo(snack.id), None);
}

#[test]
fn a_refused_restore_leaves_the_message_cancelled_and_focus_on_the_next_row() {
    let p = peer();
    let mut model = UiModel::new();
    let k = key(&p);
    let c = pending(&mut model, &p, 1, 1);
    let after = read(&mut model, &p, 2, 2);
    cancel(&mut model, 1, true);
    let id = snack_id(&model);
    let restore = model.undo(id).expect("offered");
    model.intent_refused(&restore);
    assert_eq!(shown(&model, &k), [after], "still cancelled");
    assert!(model.actions(c).is_empty(), "and gone from the session");
    assert_eq!(
        model.outcome().and_then(|o| o.focus.clone()),
        Some(FocusTarget::Item(after))
    );
    assert_eq!(model.take_released().cancelled, [row(1)]);
}

#[test]
fn a_refused_undo_of_unkeep_leaves_focus_on_that_row() {
    let p = peer();
    let mut model = UiModel::new();
    let b = read(&mut model, &p, 1, 1);
    model.kept(b, row(10));
    model.unkept(row(10));
    let id = snack_id(&model);
    let keep = model.undo(id).expect("offered");
    model.intent_refused(&keep);
    assert!(model.snackbar().is_none());
    let outcome = model.outcome().expect("outcome");
    assert_eq!(outcome.announce, None, "the refusal path says it");
    assert_eq!(outcome.focus, Some(FocusTarget::Item(b)));
    assert_eq!(model.swipe_offer(b).toward_end, Some(RowAction::Keep));
}

// --- Hide for now (§5, §8) ------------------------------------------------

#[test]
fn the_undo_of_hide_raises_nothing_and_puts_the_row_back_in_its_place() {
    let p = peer();
    let mut model = UiModel::new();
    let k = key(&p);
    let first = read(&mut model, &p, 1, 1);
    let a = read(&mut model, &p, 2, 2);
    let last = read(&mut model, &p, 3, 3);
    assert_eq!(model.intent_for(a, RowAction::Hide), Some(Intent::Hide(a)));
    model.hide(a);
    assert_eq!(shown(&model, &k), [first, last]);
    let snack = model.snackbar().expect("Hide is confirmed");
    assert_eq!(snack.confirms, Confirmation::Hidden);
    assert_eq!(model.undo(snack.id), None, "a Hide wrote nothing to undo");
    assert_eq!(shown(&model, &k), [first, a, last]);
    assert_eq!(
        model.outcome().and_then(|o| o.focus.clone()),
        Some(FocusTarget::Item(a))
    );
    assert!(model.take_released().is_empty());
}

#[test]
fn a_hidden_row_leaves_the_session_when_its_snackbar_closes() {
    let p = peer();
    let mut model = UiModel::new();
    let k = key(&p);
    let earlier = read(&mut model, &p, 1, 1);
    let a = read(&mut model, &p, 2, 2);
    model.hide(a);
    assert_eq!(
        model.outcome().and_then(|o| o.focus.clone()),
        Some(FocusTarget::Item(earlier)),
        "the last row's focus goes to the previous one"
    );
    let id = snack_id(&model);
    model.snackbar_closed(id);
    assert_eq!(shown(&model, &k), [earlier]);
    assert!(model.actions(a).is_empty(), "it cannot be kept any more");
    assert_eq!(model.swipe_offer(a), SwipeOffer::default());
    assert_eq!(
        model.take_released().copies,
        [(Table::Unread, row(2))],
        "the facade side lets go of the copy Keep would have used"
    );

    // A reply to it reads as one to a message not held here.
    model.unread_listed(vec![ListedInbound {
        row: row(5),
        origin: Origin::Direct {
            peer: p.clone(),
            endpoint: endpoint("human"),
        },
        envelope: HumanChatV2 {
            reply_to: Some(format!("{:032x}", 2)),
            ..envelope(5, "re")
        },
        received_at: 5,
    }]);
    let reply = model
        .messages(&k)
        .into_iter()
        .find(|m| m.local_at == 5)
        .and_then(|m| m.reply);
    assert!(matches!(reply, Some(Reply::Unavailable(_))), "{reply:?}");
}

#[test]
fn a_reply_to_a_hidden_row_is_unavailable_while_its_snackbar_is_up() {
    let p = peer();
    let mut model = UiModel::new();
    let k = key(&p);
    let a = read(&mut model, &p, 2, 2);
    model.hide(a);
    model.unread_listed(vec![ListedInbound {
        row: row(5),
        origin: Origin::Direct {
            peer: p.clone(),
            endpoint: endpoint("human"),
        },
        envelope: HumanChatV2 {
            reply_to: Some(format!("{:032x}", 2)),
            ..envelope(5, "re")
        },
        received_at: 5,
    }]);
    let reply = model.messages(&k).into_iter().find_map(|m| m.reply);
    assert!(matches!(reply, Some(Reply::Unavailable(_))), "{reply:?}");
}

/// Start-window §5.2 and item 17 (a), with the store asked: a target
/// hidden by a Dismiss whose snackbar is open reads unavailable and asks
/// the store nothing, whatever it holds; its Undo makes it present again;
/// dismissed again and the snackbar closed, the store is asked once, and
/// the line stays unavailable while it answers and after it says the
/// target is gone: a dismissed item held no store row (its row went when
/// it was read), so nothing about it is stored.
/// Mutations: an ask while the snackbar is open; the line present while
/// the ask is out.
#[test]
fn a_dismissed_target_asks_the_store_only_once_its_snackbar_closed() {
    let p = peer();
    let mut model = UiModel::new();
    let k = key(&p);
    let target = read(&mut model, &p, 2, 2);
    model.unread_listed(vec![ListedInbound {
        row: row(5),
        origin: Origin::Direct {
            peer: p.clone(),
            endpoint: endpoint("human"),
        },
        envelope: HumanChatV2 {
            reply_to: Some(format!("{:032x}", 2)),
            ..envelope(5, "re")
        },
        received_at: 5,
    }]);
    let reply = |model: &UiModel| {
        model
            .messages(&k)
            .into_iter()
            .find(|m| m.local_at == 5)
            .and_then(|m| m.reply)
    };
    assert!(matches!(reply(&model), Some(Reply::Present(_))));
    assert!(model.take_reply_asks().is_empty(), "held");

    model.hide(target);
    assert!(matches!(reply(&model), Some(Reply::Unavailable(_))));
    assert!(model.take_reply_asks().is_empty(), "hidden: nothing asked");
    assert_eq!(model.undo(snack_id(&model)), None);
    assert!(matches!(reply(&model), Some(Reply::Present(_))), "undone");

    model.hide(target);
    model.snackbar_closed(snack_id(&model));
    assert_eq!(model.take_released().copies, [(Table::Unread, row(2))]);
    let asks = model.take_reply_asks();
    assert_eq!(asks.len(), 1, "{asks:?}");
    assert_eq!(asks[0].conversation, k);
    assert_eq!(asks[0].target, format!("{:032x}", 2));
    assert!(
        matches!(reply(&model), Some(Reply::Unavailable(_))),
        "while the store is asked"
    );
    model.reply_target_answered(&asks[0], false);
    assert!(matches!(reply(&model), Some(Reply::Unavailable(_))));
}

/// Start-window §5.2: a target hidden by a Dismiss whose snackbar is open
/// reads unavailable even when the store last said the conversation
/// holds it (#535 review F6). The reply is built first and the store
/// answers stored; the target then arrives, is read and is dismissed.
/// Its Undo makes it present again. Mutation: a stored answer shown while
/// a hidden item holds the target.
#[test]
fn a_hidden_target_reads_unavailable_whatever_the_store_said() {
    let p = peer();
    let mut model = UiModel::new();
    let k = key(&p);
    model.unread_listed(vec![ListedInbound {
        row: row(5),
        origin: Origin::Direct {
            peer: p.clone(),
            endpoint: endpoint("human"),
        },
        envelope: HumanChatV2 {
            reply_to: Some(format!("{:032x}", 2)),
            ..envelope(5, "re")
        },
        received_at: 5,
    }]);
    let reply = |model: &UiModel| {
        model
            .messages(&k)
            .into_iter()
            .find(|m| m.local_at == 5)
            .and_then(|m| m.reply)
    };
    let asks = model.take_reply_asks();
    assert_eq!(asks.len(), 1, "{asks:?}");
    model.reply_target_answered(&asks[0], true);
    assert_eq!(reply(&model), Some(Reply::Stored(format!("{:032x}", 2))));

    let target = read(&mut model, &p, 2, 2);
    assert!(matches!(reply(&model), Some(Reply::Present(_))), "held");
    model.hide(target);
    assert_eq!(
        reply(&model),
        Some(Reply::Unavailable(format!("{:032x}", 2))),
        "hidden, the stored answer notwithstanding"
    );
    assert!(model.take_reply_asks().is_empty(), "hidden: nothing asked");
    assert_eq!(model.undo(snack_id(&model)), None);
    assert!(matches!(reply(&model), Some(Reply::Present(_))), "undone");
}

#[test]
fn a_new_snackbar_replaces_the_old_and_its_undo_goes_with_it() {
    let p = peer();
    let mut model = UiModel::new();
    let k = key(&p);
    let a = read(&mut model, &p, 1, 1);
    let other = read(&mut model, &p, 2, 2);
    model.hide(a);
    let old = snack_id(&model);
    model.hide(other);
    assert_ne!(snack_id(&model), old);
    assert_eq!(model.undo(old), None, "the replaced Undo is gone");
    assert!(shown(&model, &k).is_empty());
    assert!(model.actions(a).is_empty(), "the first hide is final");
    assert_eq!(model.take_released().copies, [(Table::Unread, row(1))]);
}

#[test]
fn an_open_snackbar_keeps_its_row_from_the_session_cap() {
    let p = peer();
    let mut model = UiModel::new();
    let a = read(&mut model, &p, 1, 1);
    model.hide(a);
    let id = snack_id(&model);
    // Past the cap, the oldest session-only item is evicted -- but not the
    // one the open Undo needs.
    for n in 0..=i64::try_from(SESSION_ITEM_CAP).expect("small") {
        read(&mut model, &p, 100 + n, 100);
    }
    assert!(model.snackbar().expect("open").undo);
    assert_eq!(model.undo(id), None);
    assert!(
        shown(&model, &key(&p)).contains(&a),
        "the Undo brought it back"
    );
}

// --- the conversation hide (§10) ------------------------------------------

#[test]
fn hiding_a_conversation_and_its_undo() {
    let p = peer();
    let q = peer();
    let mut model = UiModel::new();
    read(&mut model, &q, 1, 10);
    read(&mut model, &p, 2, 5);
    read(&mut model, &p, 3, 6);
    let list: Vec<_> = model.conversations().into_iter().map(|c| c.key).collect();
    assert_eq!(list, [key(&q), key(&p)]);

    model.hide_conversation(&key(&q));
    assert_eq!(
        model
            .conversations()
            .into_iter()
            .map(|c| c.key)
            .collect::<Vec<_>>(),
        [key(&p)]
    );
    let snack = model.snackbar().expect("confirmed");
    assert_eq!(snack.confirms, Confirmation::ConversationHidden);
    assert_eq!(snack.conversation, None, "shown on the list");
    assert_eq!(
        model.outcome().and_then(|o| o.focus.clone()),
        Some(FocusTarget::Conversation(key(&p)))
    );
    assert_eq!(model.undo(snack.id), None);
    assert_eq!(
        model
            .conversations()
            .into_iter()
            .map(|c| c.key)
            .collect::<Vec<_>>(),
        [key(&q), key(&p)]
    );
    assert_eq!(
        model.outcome().and_then(|o| o.focus.clone()),
        Some(FocusTarget::Conversation(key(&q)))
    );
}

#[test]
fn a_message_into_a_conversation_hidden_under_an_open_snackbar_brings_it_all_back() {
    let p = peer();
    let mut model = UiModel::new();
    let k = key(&p);
    let first = read(&mut model, &p, 1, 1);
    model.hide_conversation(&k);
    let arrived = unread(&mut model, &p, 2, 2);
    assert_eq!(shown(&model, &k), [first, arrived], "nothing lost");
    assert!(
        model.snackbar().is_none(),
        "the arrival closes the snackbar"
    );
    assert!(model.take_released().is_empty());
}

#[test]
fn a_message_into_a_conversation_hidden_earlier_shows_only_that_message() {
    let p = peer();
    let mut model = UiModel::new();
    let k = key(&p);
    read(&mut model, &p, 1, 1);
    model.hide_conversation(&k);
    let id = snack_id(&model);
    model.snackbar_closed(id);
    assert!(model.conversations().is_empty());
    let arrived = unread(&mut model, &p, 2, 2);
    assert_eq!(shown(&model, &k), [arrived]);
}

#[test]
fn a_refused_cancel_is_an_outcome_that_moves_nothing() {
    let p = peer();
    let mut model = UiModel::new();
    let c = pending(&mut model, &p, 1, 1);
    let before = model.outcome().map(|o| o.id);
    let cancel = model.intent_for(c, RowAction::Cancel).expect("offered");
    model.intent_refused(&cancel);
    let outcome = model.outcome().expect("an outcome");
    assert_ne!(
        Some(outcome.id),
        before,
        "a new one, for the view to act on"
    );
    assert_eq!(outcome.announce, None, "the refusal path says it");
    assert_eq!(outcome.focus, None, "focus stays");
    assert!(model.snackbar().is_none());
    assert_eq!(shown(&model, &key(&p)), [c], "still pending, in place");
}

#[test]
fn hiding_the_only_row_sends_focus_to_the_header_and_keeps_the_title() {
    let p = peer();
    let mut model = UiModel::new();
    let a = read(&mut model, &p, 1, 1);
    let title = model.conversations()[0].title.clone();
    model.hide(a);
    let outcome = model.outcome().expect("an outcome");
    assert_eq!(
        outcome.focus,
        Some(FocusTarget::Header(key(&p))),
        "no row left: the header title, never the composer and its keyboard"
    );
    assert_eq!(outcome.moves_from, Some(FocusTarget::Item(a)));
    assert!(model.conversations().is_empty());
    assert_eq!(
        model.title(&key(&p)),
        title,
        "the open conversation keeps its title"
    );
}

#[test]
fn a_row_taken_away_moves_focus_only_from_inside_it() {
    // §7: the view moves focus only if it was inside the row that left;
    // the model names that row. An Undo names none. Keep and Unkeep name
    // the row whose buttons they change, and send focus to it.
    let p = peer();
    let mut model = UiModel::new();
    let a = read(&mut model, &p, 1, 1);
    let b = read(&mut model, &p, 2, 2);
    let c = pending(&mut model, &p, 3, 3);
    model.hide(a);
    let outcome = model.outcome().expect("hide");
    assert_eq!(outcome.moves_from, Some(FocusTarget::Item(a)));
    assert_eq!(outcome.focus, Some(FocusTarget::Item(b)));
    let id = snack_id(&model);
    assert_eq!(model.undo(id), None);
    let outcome = model.outcome().expect("undo");
    assert_eq!(outcome.moves_from, None, "an Undo moves focus to its row");
    assert_eq!(outcome.focus, Some(FocusTarget::Item(a)));
    cancel(&mut model, 3, true);
    let outcome = model.outcome().expect("cancel");
    assert_eq!(outcome.moves_from, Some(FocusTarget::Item(c)));
    assert_eq!(
        outcome.focus,
        Some(FocusTarget::Item(b)),
        "the previous row"
    );
    model.kept(b, row(10));
    let outcome = model.outcome().expect("keep");
    assert_eq!(
        (outcome.focus.clone(), outcome.moves_from.clone()),
        (Some(FocusTarget::Item(b)), Some(FocusTarget::Item(b)))
    );
}

#[test]
fn a_refused_undo_of_the_only_rows_cancel_sends_focus_to_the_header() {
    let p = peer();
    let mut model = UiModel::new();
    pending(&mut model, &p, 1, 1);
    cancel(&mut model, 1, true);
    let id = snack_id(&model);
    let restore = model.undo(id).expect("a restore");
    model.intent_refused(&restore);
    assert_eq!(
        model.outcome().and_then(|o| o.focus.clone()),
        Some(FocusTarget::Header(key(&p)))
    );
}

#[test]
fn hiding_the_only_conversation_sends_focus_to_the_lists_heading() {
    let p = peer();
    let mut model = UiModel::new();
    read(&mut model, &p, 1, 1);
    model.hide_conversation(&key(&p));
    let outcome = model.outcome().expect("an outcome");
    assert_eq!(outcome.focus, Some(FocusTarget::ConversationsHeading));
    assert_eq!(outcome.moves_from, Some(FocusTarget::Conversation(key(&p))));
}

// --- a Cancel waiting for the facade (§6) ---------------------------------

/// Pending row 1 and read row 2 from `p`, the Cancel of row 1 issued.
fn cancel_waiting(model: &mut UiModel, p: &TransportIdentity) -> (ItemKey, ItemKey) {
    let c = pending(model, p, 1, 1);
    let b = read(model, p, 2, 2);
    model.cancel_requested(row(1));
    (c, b)
}

#[test]
fn a_cancels_late_success_under_a_newer_snackbar_is_only_announced() {
    let p = peer();
    let mut model = UiModel::new();
    let (c, b) = cancel_waiting(&mut model, &p);
    model.hide(b);
    let dismissed = model.snackbar().expect("Dismissed");
    cancel(&mut model, 1, true);
    assert_eq!(
        model.snackbar(),
        Some(dismissed),
        "the newer snackbar stays, with its Undo"
    );
    let outcome = model.outcome().expect("an outcome");
    assert_eq!(
        outcome.announce,
        Some(Announce::Confirmed(Confirmation::Cancelled {
            may_have_reached: false,
            channel: false,
        })),
        "announced in the snackbar's words"
    );
    assert_eq!(outcome.moves_from, Some(FocusTarget::Item(c)));
    assert!(!shown(&model, &key(&p)).contains(&c), "the row has gone");
    assert_eq!(
        model.take_released().cancelled,
        [row(1)],
        "no Undo, so its record goes now"
    );
    // The Dismiss's Undo still works.
    let id = snack_id(&model);
    assert_eq!(model.undo(id), None);
    assert_eq!(shown(&model, &key(&p)), [b]);
}

#[test]
fn a_cancels_success_after_the_newer_snackbar_closed_shows_its_own() {
    let p = peer();
    let mut model = UiModel::new();
    let (_, b) = cancel_waiting(&mut model, &p);
    model.hide(b);
    let id = snack_id(&model);
    model.snackbar_closed(id);
    cancel(&mut model, 1, true);
    let snack = model.snackbar().expect("the Cancel's own");
    assert_eq!(
        snack.confirms,
        Confirmation::Cancelled {
            may_have_reached: false,
            channel: false,
        }
    );
    assert!(snack.undo);
}

#[test]
fn a_cancels_success_replaces_a_snackbar_older_than_the_cancel() {
    let p = peer();
    let mut model = UiModel::new();
    pending(&mut model, &p, 1, 1);
    let b = read(&mut model, &p, 2, 2);
    model.hide(b);
    model.cancel_requested(row(1));
    cancel(&mut model, 1, true);
    let snack = model.snackbar().expect("replaced");
    assert!(matches!(snack.confirms, Confirmation::Cancelled { .. }));
    assert!(snack.undo);
}

#[test]
fn a_refused_cancel_forgets_when_it_was_issued() {
    let p = peer();
    let mut model = UiModel::new();
    let (c, b) = cancel_waiting(&mut model, &p);
    model.intent_refused(&Intent::Cancel(row(1)));
    model.hide(b);
    // A later cancel the model was not told of shows its snackbar as any
    // cancel does: the refused one's mark is gone.
    cancel(&mut model, 1, true);
    assert!(matches!(
        model.snackbar().map(|s| s.confirms),
        Some(Confirmation::Cancelled { .. })
    ));
    assert!(!shown(&model, &key(&p)).contains(&c));
}

// --- a message the store holds is never hidden (review F1 on #289) -------

#[test]
fn a_keep_answered_after_a_hide_brings_the_kept_message_back() {
    let p = peer();
    let mut model = UiModel::new();
    let k = key(&p);
    let a = read(&mut model, &p, 1, 1);
    // Keep pressed, then Hide before the Keep is answered.
    let _keep = model.intent_for(a, RowAction::Keep).expect("offered");
    model.hide(a);
    assert!(shown(&model, &k).is_empty());
    model.kept(a, row(10));
    assert_eq!(shown(&model, &k), [a], "kept, and shown");
    let snack = model.snackbar().expect("Kept is confirmed");
    assert_eq!(snack.confirms, Confirmation::Kept);
    assert!(snack.undo);
    model.snackbar_closed(snack.id);
    assert_eq!(shown(&model, &k), [a], "never dropped while kept");
    assert_eq!(model.actions(a), [Intent::Unkeep(row(10))]);
}

#[test]
fn a_copy_received_while_hidden_brings_the_message_back_unread() {
    let p = peer();
    let mut model = UiModel::new();
    let k = key(&p);
    let a = read(&mut model, &p, 1, 1);
    model.hide(a);
    // The same envelope again, as a new unread row.
    model.unread_listed(vec![ListedInbound {
        row: row(2),
        origin: Origin::Direct {
            peer: p.clone(),
            endpoint: endpoint("human"),
        },
        envelope: envelope(1, "hello"),
        received_at: 2,
    }]);
    assert_eq!(shown(&model, &k), [a], "the copy's row is the store's");
    assert!(model.snackbar().is_none(), "the hide is over");
    assert_eq!(model.conversations()[0].unread, 1);
}

#[test]
fn a_copy_received_while_a_conversation_is_hidden_brings_it_back() {
    let p = peer();
    let mut model = UiModel::new();
    let k = key(&p);
    let a = read(&mut model, &p, 1, 1);
    let b = read(&mut model, &p, 2, 2);
    model.hide_conversation(&k);
    model.unread_listed(vec![ListedInbound {
        row: row(3),
        origin: Origin::Direct {
            peer: p.clone(),
            endpoint: endpoint("human"),
        },
        envelope: envelope(1, "hello"),
        received_at: 3,
    }]);
    assert_eq!(shown(&model, &k), [a, b], "the arrival wins, nothing lost");
    assert!(model.snackbar().is_none());
}

#[test]
fn a_hide_during_an_undo_of_unkeep_never_drops_the_kept_message() {
    let p = peer();
    let mut model = UiModel::new();
    let k = key(&p);
    let b = read(&mut model, &p, 1, 1);
    model.kept(b, row(10));
    model.unkept(row(10));
    let id = snack_id(&model);
    let _keep = model.undo(id).expect("Keep");
    model.hide(b);
    model.kept(b, row(11));
    assert_eq!(shown(&model, &k), [b]);
    if let Some(snack) = model.snackbar() {
        model.snackbar_closed(snack.id);
    }
    assert_eq!(shown(&model, &k), [b], "kept, so never dropped");
}

#[test]
fn hide_is_not_offered_while_a_keep_is_on_its_way() {
    let p = peer();
    let mut model = UiModel::new();
    let k = key(&p);
    let a = read(&mut model, &p, 1, 1);
    let b = read(&mut model, &p, 2, 2);
    let keep = model.intent_for(a, RowAction::Keep).expect("offered");
    model.keep_requested(&keep);
    assert_eq!(
        model.intent_for(a, RowAction::Hide),
        None,
        "Keep is on its way"
    );
    model.hide(a);
    // Another snackbar closes whatever a Hide could have left behind.
    model.hide(b);
    model.kept(a, row(10));
    assert_eq!(shown(&model, &k), [a], "kept, and shown");
    // Refused, it is offered again.
    let third = read(&mut model, &p, 3, 3);
    let keep = model.intent_for(third, RowAction::Keep).expect("offered");
    model.keep_requested(&keep);
    model.intent_refused(&keep);
    assert_eq!(
        model.intent_for(third, RowAction::Hide),
        Some(Intent::Hide(third))
    );
}

#[test]
fn every_cancel_replaced_in_one_turn_lets_its_record_go() {
    let p = peer();
    let mut model = UiModel::new();
    for n in 1..=3 {
        pending(&mut model, &p, n, u64::try_from(n).expect("small"));
    }
    for n in 1..=3 {
        cancel(&mut model, n, true);
    }
    assert_eq!(
        model.take_released().cancelled,
        [row(1), row(2)],
        "both replaced snackbars' records, not only the last"
    );
}

#[test]
fn a_conversation_is_not_offered_for_hiding_while_a_keep_in_it_is_on_its_way() {
    let p = peer();
    let mut model = UiModel::new();
    let k = key(&p);
    let first = read(&mut model, &p, 1, 1);
    read(&mut model, &p, 2, 2);
    assert!(model.conversation_hide_offered(&k), "control");
    let keep = model.intent_for(first, RowAction::Keep).expect("offered");
    model.keep_requested(&keep);
    assert!(!model.conversation_hide_offered(&k));
    model.hide_conversation(&k);
    assert!(model.snackbar().is_none(), "nothing hidden");
    model.kept(first, row(10));
    assert!(model.messages(&k).iter().any(|m| m.key == first));
}

#[test]
fn the_session_cap_never_evicts_a_message_whose_keep_is_on_its_way() {
    let p = peer();
    let mut model = UiModel::new();
    let first = read(&mut model, &p, 1, 1);
    let keep = model.intent_for(first, RowAction::Keep).expect("offered");
    model.keep_requested(&keep);
    for n in 0..=i64::try_from(SESSION_ITEM_CAP).expect("small") {
        read(&mut model, &p, 100 + n, 100);
    }
    model.kept(first, row(10));
    assert_eq!(
        model.actions(first),
        [Intent::Unkeep(row(10))],
        "still held, and kept"
    );
}

#[test]
fn a_dismissed_message_offers_nothing_and_a_keep_already_issued_keeps_it() {
    let p = peer();
    let mut model = UiModel::new();
    let k = key(&p);
    let first = read(&mut model, &p, 1, 1);
    let second = read(&mut model, &p, 2, 2);
    let keep = model.intent_for(first, RowAction::Keep).expect("offered");
    model.hide(first);
    assert!(
        model.actions(first).is_empty(),
        "a hidden item offers nothing"
    );
    assert!(!model.offers(&keep), "and its Keep is no longer offered");
    // Had the Keep been issued anyway, the closing hide shows it again.
    model.keep_requested(&keep);
    model.hide(second);
    assert_eq!(shown(&model, &k), [first]);
    model.kept(first, row(10));
    assert_eq!(model.actions(first), [Intent::Unkeep(row(10))]);
}

#[test]
fn a_cancel_with_no_item_lets_its_record_go_at_once() {
    let mut model = UiModel::new();
    model.cancelled(row(42), true);
    assert!(model.snackbar().is_none());
    assert_eq!(model.take_released().cancelled, [row(42)]);
}

// --- focus after Keep and Unkeep (§7; §11 item 21) --------------------------

/// A Keep or Unkeep changes the row's buttons, so the one pressed is gone:
/// the outcome sends focus to the row's first control, from inside that
/// row -- a touch swipe with focus elsewhere leaves it there.
#[test]
fn keep_and_unkeep_send_focus_to_their_rows_first_control_from_inside_it() {
    let p = peer();
    let mut model = UiModel::new();
    let a = read(&mut model, &p, 1, 1);
    model.kept(a, row(10));
    let outcome = model.outcome().expect("Kept");
    assert_eq!(outcome.focus, Some(FocusTarget::Item(a)));
    assert_eq!(outcome.moves_from, Some(FocusTarget::Item(a)));

    model.unkept(row(10));
    let outcome = model.outcome().expect("Unkept");
    assert_eq!(
        outcome.announce,
        Some(Announce::Confirmed(Confirmation::Unkept))
    );
    assert_eq!(outcome.focus, Some(FocusTarget::Item(a)));
    assert_eq!(outcome.moves_from, Some(FocusTarget::Item(a)));
}

/// Retry keeps the row's buttons -- it still offers Retry and Cancel -- so
/// it makes no outcome, and focus stays where it was.
#[test]
fn retry_makes_no_outcome_so_focus_stays() {
    let p = peer();
    let mut model = UiModel::new();
    let c = pending(&mut model, &p, 1, 1);
    let before = model.outcome().map(|o| o.id);
    assert!(model.intent_for(c, RowAction::Retry).is_some(), "control");
    status(
        &mut model,
        1,
        OutboundStatus::Sending {
            attempts: 1,
            next_retry_at: None,
            last_problem: None,
        },
    );
    assert_eq!(model.outcome().map(|o| o.id), before);
    assert_eq!(model.row_actions(c), [RowAction::Retry, RowAction::Cancel]);
}

// --- focus when the snackbar closes under its Undo (§7, §8, §10) -----------

/// The latest snackbar closed with no Undo taken, as `(conversation,
/// focus)`, and that it is new since `before`.
fn closed_since(model: &UiModel, before: Option<u64>) -> (Option<ConversationKey>, FocusTarget) {
    let closed: &UndoClosed = model.undo_closed().expect("a snackbar closed");
    assert_ne!(Some(closed.id), before, "a new one, for the view to act on");
    (closed.conversation.clone(), closed.focus.clone())
}

fn closed_id(model: &UiModel) -> Option<u64> {
    model.undo_closed().map(|c| c.id)
}

#[test]
fn a_kept_or_unkept_rows_snackbar_closing_names_that_row() {
    let p = peer();
    let mut model = UiModel::new();
    let a = read(&mut model, &p, 1, 1);
    let _b = read(&mut model, &p, 2, 2);
    model.kept(a, row(10));
    let before = closed_id(&model);
    model.snackbar_closed(snack_id(&model));
    assert_eq!(
        closed_since(&model, before),
        (Some(key(&p)), FocusTarget::Item(a))
    );
    model.unkept(row(10));
    let before = closed_id(&model);
    model.snackbar_closed(snack_id(&model));
    assert_eq!(closed_since(&model, before).1, FocusTarget::Item(a));
}

/// A view outlives the models it draws, so an id it sends back -- a
/// snackbar's close or Undo -- may name a snackbar of another model. Ids
/// come from one process-wide sequence, so such an id matches nothing of a
/// fresh model's: its own snackbar stays up with its Undo.
/// Mutation: the snackbar ids counted per model from one.
#[test]
fn another_models_snackbar_id_closes_nothing_of_a_fresh_model() {
    let p = peer();
    let hide_one = |model: &mut UiModel| {
        let a = read(model, &p, 1, 1);
        let _ = read(model, &p, 2, 2);
        model.hide(a);
        snack_id(model)
    };
    let mut before = UiModel::new();
    let old = hide_one(&mut before);
    let mut fresh = UiModel::new();
    let own = hide_one(&mut fresh);
    assert_ne!(old, own, "the ids of two models differ");
    assert!(own > old, "the fresh model's is the newer");

    fresh.snackbar_closed(old);
    assert_eq!(fresh.snackbar().map(|s| s.id), Some(own), "not closed");
    assert!(fresh.undo_closed().is_none(), "no closing named");
    assert_eq!(fresh.undo(old), None, "and no Undo taken by it");
    assert!(
        fresh.snackbar().is_some_and(|s| s.undo),
        "the Undo is still offered"
    );
    fresh.snackbar_closed(own);
    assert!(fresh.snackbar().is_none(), "its own id closes it");
}

#[test]
fn a_removed_rows_snackbar_closing_names_its_place() {
    let p = peer();
    let mut model = UiModel::new();
    let a = read(&mut model, &p, 1, 1);
    let b = read(&mut model, &p, 2, 2);
    let c = pending(&mut model, &p, 3, 3);
    model.hide(a);
    let before = closed_id(&model);
    model.snackbar_closed(snack_id(&model));
    assert_eq!(
        closed_since(&model, before).1,
        FocusTarget::Item(b),
        "the next row"
    );
    cancel(&mut model, 3, true);
    let before = closed_id(&model);
    model.snackbar_closed(snack_id(&model));
    assert_eq!(
        closed_since(&model, before).1,
        FocusTarget::Item(b),
        "the previous row"
    );
    assert!(!shown(&model, &key(&p)).contains(&c), "control: cancelled");
    model.hide(b);
    let before = closed_id(&model);
    model.snackbar_closed(snack_id(&model));
    assert_eq!(
        closed_since(&model, before).1,
        FocusTarget::Header(key(&p)),
        "no row left"
    );
}

#[test]
fn a_snackbar_replaced_by_a_newer_one_names_the_older_actions_row() {
    let p = peer();
    let mut model = UiModel::new();
    let a = read(&mut model, &p, 1, 1);
    let b = read(&mut model, &p, 2, 2);
    let c = read(&mut model, &p, 3, 3);
    model.hide(a);
    let before = closed_id(&model);
    model.kept(c, row(10));
    assert_eq!(closed_since(&model, before).1, FocusTarget::Item(b));
}

#[test]
fn an_undo_pressed_with_nothing_left_to_undo_names_the_row() {
    let p = peer();
    let mut model = UiModel::new();
    let a = read(&mut model, &p, 1, 1);
    let b = pending(&mut model, &p, 2, 2);
    cancel(&mut model, 2, false);
    let id = snack_id(&model);
    assert!(
        !model.snackbar().expect("up").undo,
        "control: no record held"
    );
    let before = closed_id(&model);
    assert_eq!(model.undo(id), None);
    assert!(!shown(&model, &key(&p)).contains(&b));
    assert_eq!(closed_since(&model, before).1, FocusTarget::Item(a));
}

#[test]
fn a_dismissed_message_whose_copy_arrives_names_the_returned_row() {
    let p = peer();
    let mut model = UiModel::new();
    let a = read(&mut model, &p, 1, 1);
    let _b = read(&mut model, &p, 2, 2);
    model.hide(a);
    let before = closed_id(&model);
    model.unread_listed(vec![ListedInbound {
        row: row(3),
        origin: Origin::Direct {
            peer: p.clone(),
            endpoint: endpoint("human"),
        },
        envelope: envelope(1, "hello"),
        received_at: 3,
    }]);
    assert!(model.snackbar().is_none(), "control: the copy closes it");
    assert!(shown(&model, &key(&p)).contains(&a), "control: back");
    assert_eq!(
        closed_since(&model, before),
        (Some(key(&p)), FocusTarget::Item(a))
    );
}

#[test]
fn a_hidden_conversation_names_its_row_when_a_message_brings_it_back() {
    let (p, q) = (peer(), peer());
    let mut model = UiModel::new();
    let _ = read(&mut model, &p, 1, 1);
    let _ = read(&mut model, &q, 2, 2);
    model.hide_conversation(&key(&p));
    let before = closed_id(&model);
    let _ = unread(&mut model, &p, 3, 3);
    assert!(model.snackbar().is_none(), "control: the arrival closes it");
    assert_eq!(
        closed_since(&model, before),
        (None, FocusTarget::Conversation(key(&p)))
    );
}

#[test]
fn a_conversation_hides_snackbar_closing_names_its_place_on_the_list() {
    let (p, q) = (peer(), peer());
    let mut model = UiModel::new();
    let _ = read(&mut model, &p, 1, 1);
    let _ = read(&mut model, &q, 2, 2);
    let first = model.conversations()[0].key.clone();
    let second = model.conversations()[1].key.clone();
    model.hide_conversation(&first);
    let before = closed_id(&model);
    model.snackbar_closed(snack_id(&model));
    assert_eq!(
        closed_since(&model, before),
        (None, FocusTarget::Conversation(second.clone()))
    );
    model.hide_conversation(&second);
    let before = closed_id(&model);
    model.snackbar_closed(snack_id(&model));
    assert_eq!(
        closed_since(&model, before).1,
        FocusTarget::ConversationsHeading
    );
}

#[test]
fn an_undo_taken_names_no_closing() {
    let p = peer();
    let mut model = UiModel::new();
    let a = read(&mut model, &p, 1, 1);
    model.hide(a);
    let before = closed_id(&model);
    assert_eq!(model.undo(snack_id(&model)), None, "Unhide is the model's");
    assert_eq!(
        closed_id(&model),
        before,
        "the Undo's own focus rule applies"
    );
}

/// #304 F11: a copy from Details is confirmed by the one snackbar, with
/// no Undo, and in the conversation it was made in. Its closing moves no
/// focus: the view already put it back on the overflow button.
#[test]
fn a_copy_is_confirmed_with_no_undo_and_its_closing_moves_no_focus() {
    let p = peer();
    let mut model = UiModel::new();
    let k = key(&p);
    let _ = read(&mut model, &p, 1, 1);
    model.identifier_copied(k.clone());
    let snack = model.snackbar().expect("confirmed");
    assert_eq!(
        snack.confirms,
        Confirmation::IdentifierCopied { channel: false }
    );
    assert!(!snack.undo, "nothing to take back");
    assert_eq!(snack.conversation, Some(k));
    assert_eq!(
        model.outcome().and_then(|o| o.focus.clone()),
        None,
        "the copy sends focus nowhere"
    );
    model.snackbar_closed(snack.id);
    assert_eq!(model.snackbar(), None);
    assert!(
        model.undo_closed().is_none(),
        "its closing names no focus target: the view keeps the button's"
    );
}

/// A replacement's step 3 (design/2026-10-24-identity-key.md §5.3,
/// acceptance 26): an own card row withdrawn -- a Cancelled no person
/// asked for, with no record kept -- leaves the list with no snackbar of
/// its own, and the open Cancel snackbar of another own card row closes
/// with its Undo, which would restore nothing now. Mutation: the
/// withdrawal opening its own snackbar, as a person's Cancel does.
#[test]
fn a_withdrawn_card_row_closes_a_card_rows_cancel_snackbar() {
    use interweave_human_ui_model::SentCard;
    let p = peer();
    let k = key(&p);
    let mut model = UiModel::new();
    let card = SentCard {
        name: "Ada".to_owned(),
        photo: None,
    };
    for n in [1, 2] {
        model.card_queued(
            row(n),
            k.clone(),
            format!("{:032x}", 1000 + n),
            card.clone(),
            10 + u64::try_from(n).expect("small"),
        );
    }
    model.cancel_requested(row(1));
    cancel(&mut model, 1, true);
    let up = model.snackbar().expect("the person's Cancel confirmed");
    assert!(up.undo, "with its Undo");
    status(
        &mut model,
        2,
        OutboundStatus::Cancelled {
            may_have_reached: false,
        },
    );
    model.cancelled(row(2), false);
    assert_eq!(model.snackbar(), None, "closed, no snackbar of its own");
    assert!(shown(&model, &k).is_empty(), "both rows gone");
}

/// A replacement's step 3 withdraws an own card row with no Undo: focus
/// inside that row moves as a person's Cancel moves it -- to the next
/// message, else the one before, else the header -- and nowhere when it
/// was elsewhere, the model naming the row it took. Mutation: the
/// withdrawal naming no focus (the build before) -- no outcome of it.
#[test]
fn a_withdrawn_card_row_moves_focus_that_was_in_it() {
    use interweave_human_ui_model::SentCard;
    let p = peer();
    let k = key(&p);
    let mut model = UiModel::new();
    let before = read(&mut model, &p, 1, 1);
    let card = SentCard {
        name: "Ada".to_owned(),
        photo: None,
    };
    let withdraw = |model: &mut UiModel, n: i64| {
        status(
            model,
            n,
            OutboundStatus::Cancelled {
                may_have_reached: false,
            },
        );
        model.cancelled(row(n), false);
    };
    for n in [2, 3] {
        model.card_queued(
            row(n),
            k.clone(),
            format!("{:032x}", 1000 + n),
            card.clone(),
            10 + u64::try_from(n).expect("small"),
        );
    }
    let [_, second, third] = shown(&model, &k)[..] else {
        panic!("three rows: {:?}", shown(&model, &k));
    };
    let was = model.outcome().map(|o| o.id);
    withdraw(&mut model, 2);
    let outcome = model.outcome().expect("the withdrawal's");
    assert_ne!(Some(outcome.id), was, "a new one, for the view to act on");
    assert_eq!(outcome.announce, None, "a withdrawal says nothing here");
    assert_eq!(outcome.moves_from, Some(FocusTarget::Item(second)));
    assert_eq!(outcome.focus, Some(FocusTarget::Item(third)), "the next");
    withdraw(&mut model, 3);
    let outcome = model.outcome().expect("the withdrawal's");
    assert_eq!(outcome.moves_from, Some(FocusTarget::Item(third)));
    assert_eq!(
        outcome.focus,
        Some(FocusTarget::Item(before)),
        "the one before"
    );
    let mut model = UiModel::new();
    model.card_queued(row(4), k.clone(), format!("{:032x}", 1004), card, 20);
    withdraw(&mut model, 4);
    assert_eq!(
        model.outcome().and_then(|o| o.focus.clone()),
        Some(FocusTarget::Header(k)),
        "no row left: the header"
    );
}

/// A replacement's step 3 lets go of every own card row's Undo whether or
/// not a row is left to withdraw (identity-key §5.3): told so, the open
/// Cancel snackbar of a card row closes with its Undo, and one of a text
/// row stays. Mutation: the telling a no-op -- the card row's snackbar
/// stays up with an Undo that restores nothing.
#[test]
fn a_card_rows_undo_let_go_closes_its_snackbar() {
    use interweave_human_ui_model::SentCard;
    let p = peer();
    let k = key(&p);
    let mut model = UiModel::new();
    pending(&mut model, &p, 1, 1);
    cancel(&mut model, 1, true);
    assert!(model.snackbar().expect("a text row's Cancel").undo);
    model.card_undos_withdrawn();
    assert!(model.snackbar().is_some(), "a text row's: it stays");

    let mut model = UiModel::new();
    model.card_queued(
        row(2),
        k,
        format!("{:032x}", 1002),
        SentCard {
            name: "Ada".to_owned(),
            photo: None,
        },
        10,
    );
    model.cancel_requested(row(2));
    cancel(&mut model, 2, true);
    assert!(model.snackbar().expect("the card row's Cancel").undo);
    model.card_undos_withdrawn();
    assert_eq!(model.snackbar(), None, "closed with its Undo");
}

// --- a post to a channel has no single peer (design §9, acceptance 8) -------

/// A pending post to channel `name` as pending row `n`.
fn channel_post(model: &mut UiModel, name: &str, n: i64, at: u64) -> (ConversationKey, ItemKey) {
    let channel = ChannelId::parse(name).expect("channel");
    model.sent(
        row(n),
        &Destination::Broadcast(channel.clone()),
        envelope(1000 + u32::try_from(n).expect("small"), "out"),
        at,
    );
    let conversation = ConversationKey::Channel(channel);
    let item = item_at(model, &conversation, at);
    (conversation, item)
}

fn label_of(model: &UiModel, conversation: &ConversationKey, item: ItemKey) -> LabelKey {
    model
        .messages(conversation)
        .iter()
        .find(|m| m.key == item)
        .expect("shown")
        .label
}

fn needs_attention_may_have_reached() -> OutboundStatus {
    OutboundStatus::NeedsAttention {
        problem: interweave_human_client_api::SendProblem::Busy,
        may_have_reached: true,
    }
}

#[test]
fn a_channel_posts_may_have_reached_labels_name_the_channel() {
    let mut model = UiModel::new();
    let (conversation, a) = channel_post(&mut model, "general", 1, 1);
    let (_, b) = channel_post(&mut model, "general", 2, 2);
    status(&mut model, 1, needs_attention_may_have_reached());
    status(
        &mut model,
        2,
        OutboundStatus::Cancelled {
            may_have_reached: true,
        },
    );
    assert_eq!(
        label_of(&model, &conversation, a),
        LabelKey::NeedsAttentionMayHaveReachedChannel
    );
    assert_eq!(
        label_of(&model, &conversation, b),
        LabelKey::CancelledMayHaveReachedChannel
    );
    // The other statuses keep their labels on a channel post.
    status(
        &mut model,
        1,
        OutboundStatus::Cancelled {
            may_have_reached: false,
        },
    );
    assert_eq!(label_of(&model, &conversation, a), LabelKey::Cancelled);
}

#[test]
fn a_direct_posts_may_have_reached_labels_still_name_the_peer() {
    let p = peer();
    let mut model = UiModel::new();
    let a = pending(&mut model, &p, 1, 1);
    let b = pending(&mut model, &p, 2, 2);
    status(&mut model, 1, needs_attention_may_have_reached());
    status(
        &mut model,
        2,
        OutboundStatus::Cancelled {
            may_have_reached: true,
        },
    );
    assert_eq!(
        label_of(&model, &key(&p), a),
        LabelKey::NeedsAttentionMayHaveBeenReceived
    );
    assert_eq!(
        label_of(&model, &key(&p), b),
        LabelKey::CancelledMayHaveBeenReceived
    );
}

#[test]
fn a_cancel_snackbar_says_channel_only_for_a_channel_post() {
    let mut model = UiModel::new();
    channel_post(&mut model, "general", 1, 1);
    status(
        &mut model,
        1,
        OutboundStatus::Cancelled {
            may_have_reached: true,
        },
    );
    model.cancelled(row(1), true);
    assert_eq!(
        model.snackbar().expect("confirmed").confirms,
        Confirmation::Cancelled {
            may_have_reached: true,
            channel: true,
        }
    );

    let p = peer();
    let mut direct = UiModel::new();
    pending(&mut direct, &p, 1, 1);
    status(
        &mut direct,
        1,
        OutboundStatus::Cancelled {
            may_have_reached: true,
        },
    );
    direct.cancelled(row(1), true);
    assert_eq!(
        direct.snackbar().expect("confirmed").confirms,
        Confirmation::Cancelled {
            may_have_reached: true,
            channel: false,
        }
    );
}

// --- Hide in the windowed mode ---------------------------------------------
//
// A model started from the store's summaries lists a conversation by its
// summary, held rows or none: hiding must leave the list there too.

/// The summary the store gives of `from`'s conversation: `unread` unread
/// rows, `kept` kept ones, and row `newest_row` the newest, at that time.
fn summary_of(from: &TransportIdentity, unread: u64, kept: u64, newest_row: i64) -> StoredSummary {
    StoredSummary {
        conversation: key(from),
        unread,
        kept,
        newest: Some(NewestRow::message(
            Table::Unread,
            row(newest_row),
            u64::try_from(newest_row).expect("small"),
            "hello",
        )),
    }
}

/// A windowed model with `p`'s conversation (unread row 1) and `q`'s (unread
/// row 2), both read, so the store holds nothing of either unread.
fn windowed_read(p: &TransportIdentity, q: &TransportIdentity) -> UiModel {
    let mut model = UiModel::new();
    model.started(
        Vec::new(),
        vec![summary_of(p, 1, 0, 1), summary_of(q, 1, 0, 2)],
        None,
    );
    read(&mut model, p, 1, 1);
    read(&mut model, q, 2, 2);
    assert_eq!(listed(&model), [key(q), key(p)]);
    model
}

fn listed(model: &UiModel) -> Vec<ConversationKey> {
    model.conversations().into_iter().map(|c| c.key).collect()
}

fn received(from: &TransportIdentity, n: i64, at: u64) -> Received {
    Received {
        row: row(n),
        origin: Origin::Direct {
            peer: from.clone(),
            endpoint: endpoint("human"),
        },
        envelope: envelope(u32::try_from(n).expect("small"), "later"),
        received_at: at,
    }
}

/// Mutation: the list not taking a hidden conversation out of the
/// summaries' (`conversations`), or `hide` not marking it.
#[test]
fn a_hidden_conversation_leaves_the_windowed_list_and_stays_out_after_the_snackbar() {
    let (p, q) = (peer(), peer());
    let mut model = windowed_read(&p, &q);
    assert!(model.conversation_hide_offered(&key(&q)));
    model.hide_conversation(&key(&q));
    assert_eq!(listed(&model), [key(&p)], "the other is unaffected");
    model.snackbar_closed(snack_id(&model));
    assert_eq!(
        listed(&model),
        [key(&p)],
        "its items are gone, it stays out"
    );
}

/// Mutation: the Undo not clearing the mark.
#[test]
fn undo_lists_a_windowed_conversation_hidden_again() {
    let (p, q) = (peer(), peer());
    let mut model = windowed_read(&p, &q);
    model.hide_conversation(&key(&q));
    assert_eq!(model.undo(snack_id(&model)), None);
    assert_eq!(listed(&model), [key(&q), key(&p)]);
    // The held items list it too, so the summary's own mark shows only
    // once they are let go of: a flood of other messages evicts them.
    for n in 0..SESSION_ITEM_CAP {
        read(
            &mut model,
            &p,
            100 + i64::try_from(n).expect("small"),
            100 + n as u64,
        );
    }
    assert!(model.messages(&key(&q)).is_empty(), "evicted");
    assert!(
        listed(&model).contains(&key(&q)),
        "still listed by its summary"
    );
}

/// A message `received` into a conversation the window does not hold
/// returns early, leaving only its summary: that alone brings the
/// conversation back, snackbar open or closed. Mutation: `arrived` not
/// clearing the mark.
#[test]
fn an_arrival_lists_a_hidden_windowed_conversation_again() {
    let (p, q) = (peer(), peer());
    let mut model = windowed_read(&p, &q);
    model.hide_conversation(&key(&q));
    model.snackbar_closed(snack_id(&model));
    model.received(received(&q, 5, 50));
    let after = model
        .conversations()
        .into_iter()
        .find(|c| c.key == key(&q))
        .expect("listed again");
    assert_eq!(after.unread, 1);

    // And under an open snackbar.
    model.hide_conversation(&key(&p));
    assert!(!listed(&model).contains(&key(&p)));
    model.received(received(&p, 6, 60));
    assert!(listed(&model).contains(&key(&p)));
}

/// A re-base lists a hidden conversation again when the store no longer
/// lists it (then lists it anew), or lists a newer newest row; it keeps it
/// hidden when the store says the same. Mutation: `keep_hidden_of` keeping
/// every mark, or none.
#[test]
fn a_rebase_keeps_the_mark_only_for_the_same_newest_row() {
    let (p, q) = (peer(), peer());
    let mut model = windowed_read(&p, &q);
    model.hide_conversation(&key(&q));
    model.snackbar_closed(snack_id(&model));

    model.summaries_listed(vec![summary_of(&q, 0, 0, 2), summary_of(&p, 0, 0, 1)], None);
    assert_eq!(listed(&model), [key(&p)], "the same newest: still hidden");

    model.summaries_listed(vec![summary_of(&p, 0, 0, 1)], None);
    assert_eq!(listed(&model), [key(&p)]);
    model.summaries_listed(vec![summary_of(&q, 0, 0, 2), summary_of(&p, 0, 0, 1)], None);
    assert_eq!(
        listed(&model),
        [key(&q), key(&p)],
        "not listed by one re-base: no mark left"
    );

    let mut model = windowed_read(&p, &q);
    model.hide_conversation(&key(&q));
    model.snackbar_closed(snack_id(&model));
    model.summaries_listed(vec![summary_of(&q, 0, 0, 9), summary_of(&p, 0, 0, 1)], None);
    assert!(listed(&model).contains(&key(&q)), "a newer newest row");
}

/// A re-base counting an unread or kept row of a hidden conversation lists
/// it, whatever its newest row. Mutation: `keep_hidden_of` not looking at
/// the counts.
#[test]
fn a_rebase_counting_unread_or_kept_rows_lists_a_hidden_conversation() {
    let (p, q) = (peer(), peer());
    for (unread, kept) in [(1, 0), (0, 1)] {
        let mut model = windowed_read(&p, &q);
        model.hide_conversation(&key(&q));
        model.snackbar_closed(snack_id(&model));
        model.summaries_listed(
            vec![summary_of(&q, unread, kept, 2), summary_of(&p, 0, 0, 1)],
            None,
        );
        assert!(
            listed(&model).contains(&key(&q)),
            "{unread} unread {kept} kept"
        );
    }
}

/// The store holding an unread or kept row of the conversation, held or
/// not, refuses the hide (§10). Mutation: the guard removed.
#[test]
fn a_windowed_conversation_the_store_holds_unread_or_kept_rows_of_is_not_offered() {
    let q = peer();
    for (unread, kept) in [(2, 0), (1, 1)] {
        let mut model = UiModel::new();
        model.started(Vec::new(), vec![summary_of(&q, unread, kept, 2)], None);
        read(&mut model, &q, 2, 2);
        assert!(
            !model.conversation_hide_offered(&key(&q)),
            "{unread} unread {kept} kept"
        );
        model.hide_conversation(&key(&q));
        assert_eq!(listed(&model), [key(&q)], "refused: nothing hidden");
    }
}

/// A card a page set aside leaves the badge, but its row is still unread
/// in the store: Hide stays refused, the last shown message's own hide
/// keeps the conversation listed, and a relist that re-applies the card
/// keeps it so (review of #898 round 1, F1). Mutation: `card_set_aside`
/// lowering the store's count -- Hide is offered and the hide takes the
/// conversation off the list.
#[test]
fn a_set_aside_card_leaves_the_badge_and_still_refuses_the_hide() {
    let q = peer();
    let mut model = UiModel::new();
    model.started(Vec::new(), vec![summary_of(&q, 2, 0, 2)], Some(row(9)));
    let shown = read(&mut model, &q, 2, 2);
    model.card_set_aside(&key(&q), row(1));
    assert_eq!(
        model.conversations()[0].unread,
        0,
        "the badge leaves it out"
    );
    assert!(!model.conversation_hide_offered(&key(&q)));
    model.hide_conversation(&key(&q));
    assert_eq!(listed(&model), [key(&q)], "refused: nothing hidden");
    model.hide(shown);
    assert_eq!(listed(&model), [key(&q)], "the store holds its unread row");
    assert!(
        model.conversations()[0].last.is_some(),
        "and the row keeps a preview"
    );
    model.summaries_listed(vec![summary_of(&q, 1, 0, 2)], Some(row(9)));
    model.card_set_aside(&key(&q), row(1));
    assert_eq!(model.conversations()[0].unread, 0);
    assert!(!model.conversation_hide_offered(&key(&q)));
}

/// Single-message Hide of the last shown message of a windowed
/// conversation.
#[test]
fn hiding_the_last_shown_message_of_a_windowed_conversation() {
    let (p, q) = (peer(), peer());
    let mut model = windowed_read(&p, &q);
    let item = item_at(&model, &key(&q), 2);
    model.hide(item);
    assert_eq!(listed(&model), [key(&p)]);
    model.snackbar_closed(snack_id(&model));
    assert_eq!(listed(&model), [key(&p)]);
}

/// The message's own Undo lists the conversation again, and a message
/// hidden while another is shown, or while the store holds unread rows of
/// it, takes nothing off the list. Mutations: `unhide_all` not clearing
/// the items' conversations; the `nothing_left` or store-count checks of
/// `hide` removed.
#[test]
fn a_messages_hide_takes_its_windowed_conversation_only_when_nothing_else_is_left() {
    let (p, q) = (peer(), peer());
    let mut model = windowed_read(&p, &q);
    let item = item_at(&model, &key(&q), 2);
    model.hide(item);
    assert_eq!(model.undo(snack_id(&model)), None);
    assert_eq!(listed(&model), [key(&q), key(&p)]);

    let second = read(&mut model, &q, 3, 3);
    let first = item_at(&model, &key(&q), 2);
    model.hide(second);
    assert_eq!(listed(&model), [key(&q), key(&p)], "another is shown");
    model.hide(first);
    assert_eq!(listed(&model), [key(&p)]);

    // Held items list it now, the summary when they are let go of.
    let mut model = windowed_read(&p, &q);
    let only = item_at(&model, &key(&q), 2);
    model.hide(only);
    assert_eq!(model.undo(snack_id(&model)), None);
    for n in 0..SESSION_ITEM_CAP {
        read(
            &mut model,
            &p,
            100 + i64::try_from(n).expect("small"),
            100 + n as u64,
        );
    }
    assert!(model.messages(&key(&q)).is_empty(), "evicted");
    assert!(listed(&model).contains(&key(&q)), "the Undo listed it");

    let mut model = windowed_read(&p, &q);
    let second = read(&mut model, &q, 3, 3);
    model.hide(second);
    model.snackbar_closed(snack_id(&model));
    for n in 0..SESSION_ITEM_CAP {
        read(
            &mut model,
            &p,
            100 + i64::try_from(n).expect("small"),
            100 + n as u64,
        );
    }
    assert!(model.messages(&key(&q)).is_empty(), "evicted");
    assert!(
        listed(&model).contains(&key(&q)),
        "a message was left unhidden"
    );

    let mut stored = UiModel::new();
    stored.started(Vec::new(), vec![summary_of(&q, 2, 0, 2)], None);
    let held = read(&mut stored, &q, 2, 2);
    stored.hide(held);
    assert_eq!(listed(&stored), [key(&q)], "the store holds an unread row");
}

// --- Hide on a channel's row (human-client-ui.md §6) ------------------------

/// Whether the model lists conversations from the store's summaries.
#[derive(Clone, Copy, Debug)]
enum Mode {
    Windowed,
    Whole,
}

/// A model in `mode` holding `channel`'s one post as a read, unkept row.
fn channel_read(mode: Mode, channel: &ChannelId) -> UiModel {
    let mut model = UiModel::new();
    if matches!(mode, Mode::Windowed) {
        model.started(
            Vec::new(),
            vec![StoredSummary {
                conversation: ConversationKey::Channel(channel.clone()),
                unread: 1,
                kept: 0,
                newest: Some(NewestRow::message(Table::Unread, row(1), 1, "hello")),
            }],
            None,
        );
    }
    model.unread_listed(vec![ListedInbound {
        row: row(1),
        origin: Origin::Channel {
            channel: channel.clone(),
            publisher: peer(),
        },
        envelope: envelope(1, "hello"),
        received_at: 1,
    }]);
    model.read(row(1));
    model
}

fn channel(name: &str) -> (ChannelId, ConversationKey) {
    let id = ChannelId::parse(name).expect("channel");
    (id.clone(), ConversationKey::Channel(id))
}

fn no_hide(model: &UiModel, key: &ConversationKey) {
    assert!(!model.conversation_hide_offered(key));
    assert_eq!(model.hide_conversation_intent(key), None);
    assert!(listed(model).contains(key), "and it stays listed");
}

/// Mutation: no channel guard in `conversation_hide_offered`.
#[test]
fn a_joined_channel_with_a_read_unkept_post_offers_no_hide() {
    for mode in [Mode::Windowed, Mode::Whole] {
        let (id, key) = channel("general");
        let mut model = channel_read(mode, &id);
        model.channels_listed(vec![(id.clone(), 5)], Vec::new());
        no_hide(&model, &key);
        // A stored join the session does not hold is listed as well.
        model.channels_refused(vec![id]);
        no_hide(&model, &key);
    }
}

/// Mutation: the guard ignoring the configuration's channels.
#[test]
fn a_configured_channel_with_a_read_unkept_post_offers_no_hide() {
    for mode in [Mode::Windowed, Mode::Whole] {
        let (id, key) = channel("room");
        let mut model = channel_read(mode, &id);
        model.channels_listed(Vec::new(), vec![id]);
        no_hide(&model, &key);
    }
}

/// Mutation: the guard also refusing a left channel.
#[test]
fn a_left_channel_with_a_read_unkept_post_offers_hide_and_it_leaves_the_list() {
    for mode in [Mode::Windowed, Mode::Whole] {
        let (id, key) = channel("gone");
        let mut model = channel_read(mode, &id);
        model.channels_listed(Vec::new(), Vec::new());
        model.carry_channels_left(vec![id]);
        // A left channel holding only read posts is not in Chats already
        // (it is listed while it holds something unread, kept or open), so
        // the hide's offer, not its effect on the list, is what this pins.
        assert!(model.conversation_hide_offered(&key), "{mode:?}");
        assert_eq!(
            model.hide_conversation_intent(&key),
            Some(Intent::HideConversation(key.clone()))
        );
        model.hide_conversation(&key);
        assert!(!listed(&model).contains(&key), "{mode:?}");
        model.snackbar_closed(snack_id(&model));
        assert!(!listed(&model).contains(&key), "{mode:?}");
    }
}

/// A channel nothing joined, which only a post brought: as any row.
#[test]
fn a_never_joined_channel_with_a_read_unkept_post_offers_hide() {
    for mode in [Mode::Windowed, Mode::Whole] {
        let (id, key) = channel("stranger");
        let mut model = channel_read(mode, &id);
        model.channels_listed(vec![(channel("other").0, 5)], Vec::new());
        assert!(model.conversation_hide_offered(&key), "{mode:?}");
        model.hide_conversation(&key);
        assert!(!listed(&model).contains(&key), "{mode:?}");
    }
}

// --- what keeps a direct conversation listed (Back to Chats, item 24) ------

/// The card a peer proposes as proposal row `n`, received at `at`.
fn proposal_from(from: &TransportIdentity, n: i64, at: u64) -> interweave_human_ui_model::Proposal {
    use interweave_human_chat_protocol::Card;
    use interweave_human_ui_model::{KeyView, Proposal, ProposalContext, ValueChanges};
    Proposal {
        row: row(n),
        peer: from.clone(),
        endpoint: endpoint("human"),
        card: Card {
            app_message_id: "0".repeat(32),
            name: "Ada".to_owned(),
            surname: None,
            photo: None,
            identity_key: [1; 32],
            sent_at_ms: None,
            from_endpoint: None,
        },
        received_at: at,
        context: ProposalContext {
            updates: None,
            shares_node: Vec::new(),
            same_name: Vec::new(),
            key_matches: Vec::new(),
            key: KeyView::New,
            fingerprint: "0123456789abcdef".to_owned(),
            changes_nothing: false,
            values: ValueChanges::default(),
        },
    }
}

/// Q3a: a direct conversation that holds the identity's own sent card
/// stays in `conversations()` after every message row that can be hidden
/// is. Only a received, read, unkept message offers Dismiss (`hide`
/// refuses an outbound row), so the own card row is what the list shows
/// the conversation by, in both modes. Mutation: `hide` honouring an
/// outbound row -- the conversation leaves the list.
#[test]
fn a_conversation_holding_an_own_sent_card_stays_listed_after_every_message_is_hidden() {
    use interweave_human_ui_model::SentCard;
    for mode in [Mode::Whole, Mode::Windowed] {
        let p = peer();
        let k = key(&p);
        let mut model = UiModel::new();
        if matches!(mode, Mode::Windowed) {
            model.started(Vec::new(), Vec::new(), None);
        }
        let message = read(&mut model, &p, 1, 1);
        model.card_queued(
            row(2),
            k.clone(),
            format!("{:032x}", 1002),
            SentCard {
                name: "Ada".to_owned(),
                photo: None,
            },
            5,
        );
        assert!(listed(&model).contains(&k), "{mode:?}: control: listed");
        let card = shown(&model, &k)
            .into_iter()
            .find(|i| *i != message)
            .expect("the own card's row");
        model.hide(message);
        model.hide(card);
        assert_eq!(
            shown(&model, &k),
            vec![card],
            "{mode:?}: the message hidden, the own card's row not hideable"
        );
        assert!(listed(&model).contains(&k), "{mode:?}");
    }
}

/// Q3c (start-window §3, ux-designer's ruling): a conversation is listed
/// while the session holds a row of it the app can show, and a received
/// card proposal is one, read or unread. So in the windowed mode the
/// conversation stays listed once its last message row is hidden, whether
/// the proposal was read or not. Mutation: `hide` counting only the
/// message items and the store's unread/kept as what is left -- the read
/// run fails (the unread one is kept by the store's count).
#[test]
fn a_received_proposal_keeps_its_conversation_listed_once_its_last_message_is_hidden() {
    for proposal_read in [true, false] {
        let p = peer();
        let k = key(&p);
        let mut model = UiModel::new();
        // The store holds both rows unread: the proposal and the message
        // whose reading below takes one off the count.
        model.started(
            Vec::new(),
            vec![StoredSummary {
                conversation: k.clone(),
                unread: 2,
                kept: 0,
                // The message is the store's newest row, so hiding it
                // leaves a summary whose newest is a hidden message.
                newest: Some(NewestRow::message(Table::Unread, row(1), 50, "hello")),
            }],
            None,
        );
        model.card_received(proposal_from(&p, 3, 40));
        let message = read(&mut model, &p, 1, 50);
        if proposal_read {
            model.read(row(3));
        }
        assert!(listed(&model).contains(&k), "read {proposal_read}: control");
        model.hide(message);
        assert!(
            listed(&model).contains(&k),
            "read {proposal_read}: the proposal keeps it listed"
        );
        // The row previews the proposal, the newest thing still shown,
        // not the message just dismissed.
        let last = model
            .conversations()
            .into_iter()
            .find(|c| c.key == k)
            .and_then(|c| c.last)
            .expect("a preview");
        assert!(last.card, "read {proposal_read}: the proposal is previewed");
        assert_eq!(last.local_at, 40, "read {proposal_read}: and its time");
        // The snackbar closing drops the dismissed item, and the row goes
        // on previewing the proposal, not the message again.
        model.snackbar_closed(snack_id(&model));
        let last = model
            .conversations()
            .into_iter()
            .find(|c| c.key == k)
            .and_then(|c| c.last)
            .expect("a preview");
        assert!(
            last.card,
            "read {proposal_read}: still the proposal after the snackbar"
        );
        assert_eq!(last.local_at, 40, "read {proposal_read}: and its time");
    }
}

/// In the windowed mode a hide that leaves the summary in place (an older
/// read message remains) previews the older held one, not the dismissed
/// newest, before and after the snackbar closes. Mutations:
/// `conversations` taking `last` from the summary's newest unchecked; the
/// mark read off the held items, which the closing snackbar drops.
#[test]
fn a_hidden_newest_message_is_not_the_windowed_rows_preview() {
    let p = peer();
    let k = key(&p);
    let mut model = UiModel::new();
    model.started(Vec::new(), vec![summary_of(&p, 2, 0, 2)], None);
    let older = read(&mut model, &p, 1, 1);
    let newer = read(&mut model, &p, 2, 2);
    let preview = |m: &UiModel| {
        m.conversations()
            .into_iter()
            .find(|c| c.key == k)
            .and_then(|c| c.last)
            .map(|l| (l.key, l.local_at))
    };
    assert_eq!(preview(&model), Some((newer, 2)), "control: the newer");
    model.hide(newer);
    assert!(listed(&model).contains(&k), "control: the older keeps it");
    assert_eq!(
        preview(&model),
        Some((older, 1)),
        "the older, not the hidden"
    );
    model.snackbar_closed(snack_id(&model));
    assert_eq!(
        preview(&model),
        Some((older, 1)),
        "the closed snackbar's dropped item does not bring the hidden back"
    );
}

/// The row of `q` as the list shows it: its last message's key, time and
/// preview, and its badge.
fn row_of(model: &UiModel, q: &TransportIdentity) -> (Option<(String, u64, String)>, usize) {
    let summary = model
        .conversations()
        .into_iter()
        .find(|c| c.key == key(q))
        .expect("listed");
    (
        summary.last.map(|l| {
            (
                l.key.to_string(),
                l.local_at,
                l.preview.shown().into_owned(),
            )
        }),
        summary.unread,
    )
}

/// An older stored row of the conversation, as the store answers an ask.
fn stored_row(n: i64) -> NewestRow {
    NewestRow::message(
        Table::Unread,
        row(n),
        u64::try_from(n).expect("small"),
        "older",
    )
}

/// The unread row `n` as `row_of` reports it.
fn at_row(n: i64, at: u64, text: &str) -> (String, u64, String) {
    (format!("u{n}"), at, text.to_owned())
}

/// The newest row of a windowed conversation is read, then hidden, while an
/// older unread row is only in the store: the model asks the store for the
/// conversation's newest, and the answer is the row's preview, time and
/// badge, before and after the snackbar closes -- never the dismissed
/// message and never no preview (PR #920 review F5). Mutations:
/// `row_left_store` not queueing the ask; `newest_read` not replacing the
/// summary's newest.
#[test]
fn a_dismissed_newest_is_replaced_by_the_stores_next_newest() {
    let q = peer();
    let mut model = UiModel::new();
    model.started(Vec::new(), vec![summary_of(&q, 2, 0, 2)], None);
    let newer = read(&mut model, &q, 2, 2);
    model.hide(newer);
    let asks = model.take_newest_asks();
    assert_eq!(asks.len(), 1);
    assert_eq!(asks[0].conversation, key(&q));
    assert!(model.take_newest_asks().is_empty(), "taken once");
    assert_eq!(
        row_of(&model, &q).0,
        Some(at_row(2, 2, "hello")),
        "until the store answers, the stored newest stays"
    );
    model.newest_read(&asks[0], Some(stored_row(1)));
    for closed in [false, true] {
        if closed {
            model.snackbar_closed(snack_id(&model));
        }
        assert_eq!(
            row_of(&model, &q),
            (Some(at_row(1, 1, "older")), 1),
            "closed {closed}: the stored row, the store's count"
        );
    }
}

/// A read of the newest row with no Hide: the ask is queued, and once the
/// answer is in and the read item is dropped by the session bound the row
/// previews the answered row, not the one read. Mutation: `read` not
/// calling `row_left_store`.
#[test]
fn a_read_newest_is_replaced_once_the_item_is_dropped() {
    let (p, q) = (peer(), peer());
    let mut model = windowed_read(&p, &q);
    let asks = model.take_newest_asks();
    assert_eq!(asks.len(), 2, "each conversation's newest was read");
    let ask = asks
        .iter()
        .find(|a| a.conversation == key(&q))
        .expect("q's");
    model.newest_read(ask, Some(stored_row(1)));
    assert_eq!(
        row_of(&model, &q).0,
        Some(at_row(2, 2, "hello")),
        "the read item is held and newer"
    );
    for n in 0..SESSION_ITEM_CAP {
        read(
            &mut model,
            &p,
            100 + i64::try_from(n).expect("small"),
            100 + n as u64,
        );
    }
    assert!(model.messages(&key(&q)).is_empty(), "evicted");
    assert_eq!(row_of(&model, &q).0, Some(at_row(1, 1, "older")));
}

/// A row that is not the summary's newest leaving the store asks nothing.
/// Mutation: `is_newest` dropped from `row_left_store`.
#[test]
fn a_row_that_is_not_the_newest_leaving_asks_nothing() {
    let q = peer();
    let mut model = UiModel::new();
    model.started(Vec::new(), vec![summary_of(&q, 2, 0, 2)], None);
    read(&mut model, &q, 1, 1);
    assert!(model.take_newest_asks().is_empty());
}

/// A Keep removed from the newest kept row asks too, and the answer
/// replaces it. Mutation: `unkept` not calling `row_left_store`.
#[test]
fn an_unkept_newest_kept_row_asks_the_store() {
    let q = peer();
    let mut model = UiModel::new();
    model.started(
        Vec::new(),
        vec![StoredSummary {
            conversation: key(&q),
            unread: 0,
            kept: 1,
            newest: Some(NewestRow::message(Table::Kept, row(20), 2, "kept")),
        }],
        None,
    );
    let item = read(&mut model, &q, 2, 2);
    assert!(
        model.take_newest_asks().is_empty(),
        "the unread row is not it"
    );
    model.kept(item, row(20));
    model.unkept(row(20));
    let asks = model.take_newest_asks();
    assert_eq!(asks.len(), 1);
    model.newest_read(&asks[0], Some(stored_row(1)));
    model.hide(item);
    model.snackbar_closed(snack_id(&model));
    assert_eq!(row_of(&model, &q).0, Some(at_row(1, 1, "older")));
}

/// The set-aside card variant: the store still counts an unread row it
/// cannot show, so an answer of none keeps the row listed with the start's
/// preview. Mutation: `newest_read` setting `newest` to none whatever the
/// summary counts.
#[test]
fn a_set_aside_newest_keeps_its_preview_when_the_store_answers_none() {
    let q = peer();
    let mut model = UiModel::new();
    model.started(Vec::new(), vec![summary_of(&q, 2, 0, 2)], Some(row(9)));
    let shown = read(&mut model, &q, 2, 2);
    model.card_set_aside(&key(&q), row(1));
    model.hide(shown);
    let asks = model.take_newest_asks();
    assert_eq!(asks.len(), 1);
    model.newest_read(&asks[0], None);
    for closed in [false, true] {
        if closed {
            model.snackbar_closed(snack_id(&model));
        }
        let (last, _) = row_of(&model, &q);
        assert_eq!(last, Some(at_row(2, 2, "hello")), "closed {closed}");
    }
}

/// An answer of none with nothing counted empties the summary: the
/// conversation lists only while something held shows. Mutation:
/// `newest_read` keeping the newest on none unconditionally.
#[test]
fn a_none_answer_with_nothing_counted_lists_only_what_is_held() {
    let q = peer();
    let mut model = UiModel::new();
    model.started(Vec::new(), vec![summary_of(&q, 1, 0, 2)], None);
    let p = peer();
    read(&mut model, &q, 2, 2);
    let asks = model.take_newest_asks();
    model.newest_read(&asks[0], None);
    assert!(listed(&model).contains(&key(&q)), "the held item lists it");
    for n in 0..SESSION_ITEM_CAP {
        read(
            &mut model,
            &p,
            100 + i64::try_from(n).expect("small"),
            100 + n as u64,
        );
    }
    assert!(model.messages(&key(&q)).is_empty(), "evicted");
    assert!(
        !listed(&model).contains(&key(&q)),
        "nothing held, nothing stored"
    );
}

/// Late answers change nothing: one after a newer row arrived, one after a
/// failed ask, and one after a re-base (even to a summary naming the same
/// row). The read row is hidden, so in the second and third cases the row
/// shows the summary's newest and nothing held stands in for it.
/// Mutations: `newest_failed` not clearing the ask; `summaries_listed`
/// carrying the asks over. The first case pins the outcome only: the
/// arrived row, held and newer, is the preview whatever the summary says,
/// and reading it to hide it would ask again and replace the ask.
#[test]
fn a_late_answer_changes_nothing() {
    let q = peer();
    let started = |model: &mut UiModel| {
        model.started(Vec::new(), vec![summary_of(&q, 2, 0, 2)], None);
        let item = read(model, &q, 2, 2);
        model.hide(item);
        model.snackbar_closed(snack_id(model));
        model.take_newest_asks().pop().expect("an ask")
    };

    let mut model = UiModel::new();
    let ask = started(&mut model);
    model.received(received(&q, 4, 40));
    model.newest_read(&ask, Some(stored_row(1)));
    assert_eq!(
        row_of(&model, &q).0,
        Some(at_row(4, 40, "later")),
        "the arrival wins"
    );

    let mut model = UiModel::new();
    let ask = started(&mut model);
    model.newest_failed(&ask);
    model.newest_read(&ask, Some(stored_row(1)));
    assert_eq!(
        row_of(&model, &q).0,
        Some(at_row(2, 2, "hello")),
        "a failed ask"
    );

    let mut model = UiModel::new();
    let ask = started(&mut model);
    model.summaries_listed(vec![summary_of(&q, 2, 0, 2)], None);
    model.newest_read(&ask, Some(stored_row(1)));
    assert_eq!(
        row_of(&model, &q).0,
        Some(at_row(2, 2, "hello")),
        "a re-base"
    );
    assert!(model.take_newest_asks().is_empty());
}

/// The ask's number runs on across a re-base, so an answer to a
/// pre-re-base ask is never taken for the latest of a new one. Mutation:
/// the counter reset by `summaries_listed`.
#[test]
fn the_asks_number_survives_a_rebase() {
    let q = peer();
    let mut model = UiModel::new();
    model.started(Vec::new(), vec![summary_of(&q, 2, 0, 2)], None);
    read(&mut model, &q, 2, 2);
    let first = model.take_newest_asks().pop().expect("an ask");
    model.summaries_listed(vec![summary_of(&q, 2, 0, 3)], None);
    read(&mut model, &q, 3, 3);
    let second = model.take_newest_asks().pop().expect("an ask");
    assert_ne!(first.seq, second.seq);
    model.newest_read(&first, Some(stored_row(1)));
    assert_eq!(
        row_of(&model, &q).0,
        Some(at_row(3, 3, "hello")),
        "the old ask"
    );
}

/// A direct conversation of `p` in `mode` holding a received card proposal
/// (row 3, received at 5), read or not, and, when `message`, one read,
/// unkept message (row 1, at 10). In the windowed mode the summary stands
/// for the store's rows: the proposal and the message unread there, each
/// read below as the person read it.
fn with_proposal(mode: Mode, p: &TransportIdentity, message: bool, proposal_read: bool) -> UiModel {
    let mut model = UiModel::new();
    if matches!(mode, Mode::Windowed) {
        model.started(
            Vec::new(),
            vec![StoredSummary {
                conversation: key(p),
                unread: u64::from(message) + 1,
                kept: 0,
                newest: Some(if message {
                    NewestRow::message(Table::Unread, row(1), 10, "hello")
                } else {
                    NewestRow::card(row(3), 5)
                }),
            }],
            None,
        );
    }
    model.card_received(proposal_from(p, 3, 5));
    if message {
        read(&mut model, p, 1, 10);
    }
    if proposal_read {
        model.read(row(3));
    }
    model
}

/// Whether the conversation's drawn rows hold the proposal at row 3.
fn draws_proposal(model: &UiModel, conversation: &ConversationKey) -> bool {
    model
        .drawn_order(conversation)
        .iter()
        .any(|(_, anchor)| *anchor == Anchor::Card(row(3)))
}

/// Message-swipe §10: an unread received card proposal is unread content
/// and stops Hide conversation in both modes, with or without a message
/// beside it; once it is read it does not (a read proposal is a read
/// message of kind A). Mutation: `conversation_hide_offered` not refusing
/// an unread proposal -- the listed run fails; treating a read one as
/// unread -- the read runs fail.
#[test]
fn an_unread_proposal_stops_the_hide_and_a_read_one_does_not() {
    for mode in [Mode::Whole, Mode::Windowed] {
        for message in [true, false] {
            let p = peer();
            let k = key(&p);
            let mut model = with_proposal(mode, &p, message, false);
            let run = format!("{mode:?}, message {message}");
            assert!(!model.conversation_hide_offered(&k), "{run}: unread");
            assert_eq!(model.hide_conversation_intent(&k), None, "{run}");
            model.hide_conversation(&k);
            assert!(listed(&model).contains(&k), "{run}: nothing hidden");
            assert_eq!(model.snackbar(), None, "{run}: no snackbar opened");

            model.read(row(3));
            assert!(model.conversation_hide_offered(&k), "{run}: read");
            assert_eq!(
                model.hide_conversation_intent(&k),
                Some(Intent::HideConversation(k.clone())),
                "{run}"
            );
        }
    }
}

/// The unread-proposal refusal is the model's own, not only the windowed
/// summary's count of the store's rows: a summary that counts nothing
/// unread (a count that has not caught up with a card handed over) does
/// not make an unread proposal hideable. Mutation: the explicit check
/// dropped -- this fails in the windowed mode, where the count is zero.
#[test]
fn an_unread_proposal_stops_a_windowed_hide_whatever_the_summary_counts() {
    let p = peer();
    let k = key(&p);
    let mut model = UiModel::new();
    model.started(
        Vec::new(),
        vec![StoredSummary {
            conversation: k.clone(),
            unread: 0,
            kept: 0,
            newest: Some(NewestRow::card(row(3), 5)),
        }],
        None,
    );
    model.card_received(proposal_from(&p, 3, 5));
    assert!(!model.conversation_hide_offered(&k));
}

/// A read proposal counts as a shown, read row: a conversation whose only
/// row is one is offered Hide, in the listed mode too (it used to be
/// refused there for any proposal held), and the hide takes it off the
/// list. Mutation: the gate not counting a read proposal as a shown row
/// -- both runs fail; the listed mode refusing any held proposal -- the
/// listed run fails.
#[test]
fn a_read_proposal_alone_offers_a_conversation_its_hide() {
    for mode in [Mode::Whole, Mode::Windowed] {
        let p = peer();
        let k = key(&p);
        let mut model = with_proposal(mode, &p, false, true);
        assert!(listed(&model).contains(&k), "{mode:?}: control: listed");
        assert!(model.conversation_hide_offered(&k), "{mode:?}");
        model.hide_conversation(&k);
        assert!(!listed(&model).contains(&k), "{mode:?}");
        // A proposal an open snackbar hid is no longer a shown row.
        assert!(!model.conversation_hide_offered(&k), "{mode:?}: hidden");
    }
}

/// The second way a read proposal is the only row (§10, acceptance 17):
/// the conversation held a message, the person hid it and its snackbar
/// closed, and the proposal stays. Hide conversation is offered there, in
/// both modes, and takes the proposal off the list and the rows.
/// Mutation: the gate requiring a shown message item -- the test fails at
/// the offer (the listed run, which comes first).
#[test]
fn a_read_proposal_left_alone_after_every_message_was_hidden_offers_the_hide() {
    for mode in [Mode::Whole, Mode::Windowed] {
        let p = peer();
        let k = key(&p);
        let mut model = with_proposal(mode, &p, true, true);
        let message = shown(&model, &k);
        assert_eq!(message.len(), 1, "{mode:?}: control: one message");
        model.hide(message[0]);
        let id = snack_id(&model);
        model.snackbar_closed(id);
        assert!(shown(&model, &k).is_empty(), "{mode:?}: the message gone");
        assert!(draws_proposal(&model, &k), "{mode:?}: the proposal stays");
        assert!(listed(&model).contains(&k), "{mode:?}: still listed");

        assert!(model.conversation_hide_offered(&k), "{mode:?}");
        assert_eq!(
            model.hide_conversation_intent(&k),
            Some(Intent::HideConversation(k.clone())),
            "{mode:?}"
        );
        model.hide_conversation(&k);
        assert!(!listed(&model).contains(&k), "{mode:?}: off the list");
        assert!(!draws_proposal(&model, &k), "{mode:?}: off the rows");
        assert!(model.snackbar().is_some_and(|s| s.undo), "{mode:?}: Undo");
    }
}

/// The other rules of the gate stand beside a read proposal: a pending
/// message still stops the hide. Mutation: the gate offering Hide on the
/// proposal alone, whatever else shows.
#[test]
fn a_read_proposal_does_not_lift_the_other_refusals() {
    for mode in [Mode::Whole, Mode::Windowed] {
        let p = peer();
        let k = key(&p);
        let mut model = with_proposal(mode, &p, true, true);
        assert!(model.conversation_hide_offered(&k), "{mode:?}: control");
        pending(&mut model, &p, 9, 20);
        assert!(!model.conversation_hide_offered(&k), "{mode:?}: pending");
    }
}

/// Commit: the proposal leaves the conversation's rows and the list with
/// its messages, and another conversation's read proposal stays. Mutation:
/// `hide_conversation` hiding no proposal -- every assertion on the
/// proposal fails; hiding another conversation's too -- the last fails.
#[test]
fn hiding_a_conversation_takes_its_read_proposal_off_the_list_and_its_rows() {
    for mode in [Mode::Whole, Mode::Windowed] {
        let p = peer();
        let k = key(&p);
        let mut model = with_proposal(mode, &p, true, true);
        let q = peer();
        model.card_received({
            let mut other = proposal_from(&q, 4, 6);
            other.card.app_message_id = "1".repeat(32);
            other
        });
        model.read(row(4));
        assert!(draws_proposal(&model, &k), "{mode:?}: control: drawn");
        assert_eq!(model.proposals(&k).len(), 1, "{mode:?}: control");

        model.hide_conversation(&k);
        assert!(model.proposals(&k).is_empty(), "{mode:?}");
        assert!(!draws_proposal(&model, &k), "{mode:?}: rows");
        assert!(!listed(&model).contains(&k), "{mode:?}: list");
        assert!(
            !model.proposal_conversations().contains(&k),
            "{mode:?}: ways in"
        );
        assert!(model.card_actions(row(3)).is_empty(), "{mode:?}: no Accept");
        assert_eq!(
            model.proposals(&key(&q)).len(),
            1,
            "{mode:?}: another conversation's proposal stays"
        );
        if matches!(mode, Mode::Whole) {
            assert!(listed(&model).contains(&key(&q)), "{mode:?}");
        }
    }
}

/// Undo before the snackbar closes: the proposal is back in its place,
/// offers its actions again, the conversation is listed, and nothing is
/// let go of. A conversation whose only row is the proposal still offers
/// the Undo. Mutation: `unhide_all` not showing the proposals -- the
/// proposal assertions fail; `undo_offered` not counting a hidden
/// proposal -- the proposal-only run fails.
#[test]
fn undo_of_a_conversation_hide_brings_its_read_proposal_back_in_place() {
    for mode in [Mode::Whole, Mode::Windowed] {
        for message in [true, false] {
            let p = peer();
            let k = key(&p);
            let mut model = with_proposal(mode, &p, message, true);
            let run = format!("{mode:?}, message {message}");
            let before = model.drawn_order(&k);
            model.hide_conversation(&k);
            let snack = model.snackbar().expect("hidden");
            assert!(snack.undo, "{run}: the Undo is offered");
            assert_eq!(model.undo(snack.id), None, "{run}");
            assert!(listed(&model).contains(&k), "{run}");
            assert_eq!(model.proposals(&k).len(), 1, "{run}");
            assert_eq!(model.proposals(&k)[0].row, row(3), "{run}");
            assert!(
                !model.card_actions(row(3)).is_empty(),
                "{run}: Accept and Decline"
            );
            assert_eq!(model.drawn_order(&k), before, "{run}: in its place");
            assert!(model.take_released().is_empty(), "{run}: nothing let go");
        }
    }
}

/// A message arriving under the open snackbar wins: the conversation comes
/// back whole, the proposal with it, the snackbar closes, and nothing is
/// let go of (§10). Mutation: `arrived_in` not unhiding proposals -- the
/// proposal assertions fail.
#[test]
fn a_message_arriving_under_the_snackbar_brings_the_proposal_back_with_the_rest() {
    for mode in [Mode::Whole, Mode::Windowed] {
        let p = peer();
        let k = key(&p);
        let mut model = with_proposal(mode, &p, true, true);
        model.hide_conversation(&k);
        assert!(model.proposals(&k).is_empty(), "{mode:?}: control");
        // The path a drained message takes: in the windowed mode a closed
        // conversation holds only its summary, and the arrival still wins.
        model.received(received(&p, 5, 20));
        assert_eq!(model.snackbar(), None, "{mode:?}: the snackbar closed");
        assert_eq!(model.proposals(&k).len(), 1, "{mode:?}: proposal back");
        let held = if matches!(mode, Mode::Whole) { 2 } else { 1 };
        assert_eq!(shown(&model, &k).len(), held, "{mode:?}: messages back");
        assert!(draws_proposal(&model, &k), "{mode:?}");
        assert!(model.take_released().is_empty(), "{mode:?}: nothing let go");
    }
}

/// A card arriving under the open snackbar is an arrival too: the
/// conversation comes back whole, the hidden proposal with it. Mutation:
/// `card_arrived` not calling `arrived_in`.
#[test]
fn a_card_arriving_under_the_snackbar_brings_the_proposal_back_with_the_rest() {
    for mode in [Mode::Whole, Mode::Windowed] {
        let p = peer();
        let k = key(&p);
        let mut model = with_proposal(mode, &p, true, true);
        model.hide_conversation(&k);
        model.card_arrived({
            let mut next = proposal_from(&p, 4, 30);
            next.card.app_message_id = "2".repeat(32);
            next
        });
        assert_eq!(model.snackbar(), None, "{mode:?}");
        assert!(draws_proposal(&model, &k), "{mode:?}: the old proposal");
        assert!(model.take_released().is_empty(), "{mode:?}");
    }
}

/// The snackbar closing: the proposal leaves the session as the messages
/// do -- its copy is let go of through `take_released`, no Accept or
/// Decline is offered for it -- and a new message into the conversation
/// brings back that message alone, never the proposal. Mutation: `finish`
/// not dropping the proposal -- the relisted conversation shows it again
/// and nothing is released; releasing a different key -- the release
/// assertion fails.
#[test]
fn a_closed_snackbar_lets_the_proposal_go_and_a_new_message_does_not_bring_it_back() {
    for mode in [Mode::Whole, Mode::Windowed] {
        for message in [true, false] {
            let p = peer();
            let k = key(&p);
            let mut model = with_proposal(mode, &p, message, true);
            let run = format!("{mode:?}, message {message}");
            model.hide_conversation(&k);
            let id = snack_id(&model);
            assert!(
                model.take_released().is_empty(),
                "{run}: held while the Undo is offered"
            );
            model.snackbar_closed(id);
            let released = model.take_released();
            assert!(
                released.copies.contains(&(Table::Unread, row(3))),
                "{run}: {released:?}"
            );
            assert!(
                released.cards.is_empty()
                    && released.cancelled.is_empty()
                    && released.contacts.is_empty(),
                "{run}: only the copy: {released:?}"
            );
            assert!(model.card_actions(row(3)).is_empty(), "{run}: no Accept");
            assert!(model.proposal_context(row(3)).is_none(), "{run}");
            assert!(model.proposal_conversations().is_empty(), "{run}");
            assert!(!listed(&model).contains(&k), "{run}: stays off the list");

            model.received(received(&p, 9, 40));
            assert!(listed(&model).contains(&k), "{run}: relisted");
            assert!(model.proposals(&k).is_empty(), "{run}: no proposal");
            assert!(!draws_proposal(&model, &k), "{run}");
            if matches!(mode, Mode::Whole) {
                assert_eq!(shown(&model, &k).len(), 1, "{run}: that message alone");
            }
        }
    }
}

/// A proposal the model let go of under the open snackbar (its copy gone)
/// is not released again when the snackbar closes: there is no copy to
/// forget, and it must not come back. Mutation: `drop_hidden` returning a
/// row it no longer held.
#[test]
fn a_proposal_gone_under_the_snackbar_is_not_released_when_it_closes() {
    let p = peer();
    let k = key(&p);
    let mut model = with_proposal(Mode::Whole, &p, true, true);
    model.hide_conversation(&k);
    model.card_gone(row(3));
    model.snackbar_closed(snack_id(&model));
    let released = model.take_released();
    assert!(
        !released.copies.contains(&(Table::Unread, row(3))),
        "{released:?}"
    );
    assert!(model.proposals(&k).is_empty());
}

/// Hide conversation is not a Decline: neither the hide nor the close
/// raises an answer to the card. No confirmation row is left, no card is
/// released for an Undo, nothing else is let go of. Mutation: `finish` releasing
/// the row as a card's Undo (`released.cards`) -- fails.
#[test]
fn hiding_a_conversation_declines_and_accepts_nothing() {
    for mode in [Mode::Whole, Mode::Windowed] {
        let p = peer();
        let k = key(&p);
        let mut model = with_proposal(mode, &p, true, true);
        model.hide_conversation(&k);
        assert!(model.card_answers(&k).is_empty(), "{mode:?}");
        model.snackbar_closed(snack_id(&model));
        let released = model.take_released();
        assert!(released.cards.is_empty(), "{mode:?}: {released:?}");
        assert!(model.card_answers(&k).is_empty(), "{mode:?}");
    }
}

/// Item 24 (design/2026-10-16-android-look.md §11): after every message
/// row of a direct conversation is dismissed while it is open and it still
/// holds a received proposal, Back lands on that conversation's row, which
/// is there to land on because the conversation stays listed, as with a
/// card the person sent into it. Both modes, the proposal unread and read.
/// Mutation: `hide` not counting a held proposal as something left -- the
/// windowed read run fails; `conversations` not listing a held proposal's
/// conversation -- the listed-mode runs fail.
#[test]
fn a_conversation_holding_a_received_proposal_stays_listed_after_every_message_is_hidden() {
    for mode in [Mode::Whole, Mode::Windowed] {
        for proposal_read in [false, true] {
            let p = peer();
            let k = key(&p);
            let mut model = UiModel::new();
            if matches!(mode, Mode::Windowed) {
                // The store holds the proposal and the message unread.
                model.started(
                    Vec::new(),
                    vec![StoredSummary {
                        conversation: k.clone(),
                        unread: 2,
                        kept: 0,
                        newest: Some(NewestRow::card(row(2), 5)),
                    }],
                    None,
                );
            }
            let message = read(&mut model, &p, 1, 1);
            model.card_received(proposal_from(&p, 2, 5));
            if proposal_read {
                model.read(row(2));
            }
            model.hide(message);
            assert!(
                shown(&model, &k).is_empty(),
                "{mode:?} read {proposal_read}: the message is hidden"
            );
            assert!(
                listed(&model).contains(&k),
                "{mode:?} read {proposal_read}: Back finds the row"
            );
        }
    }
}

/// Q3b (start-window §3: "Card proposals count in it"): a received card
/// proposal alone lists its conversation in both modes, an unread one
/// counted 1 in the badge (in the windowed mode through the store's
/// summary, not twice), and once read the conversation stays listed with
/// 0. Mutation: `conversations` not listing a held proposal in the listed
/// mode -- the listed run fails; counting it unread when read, or not at
/// all when unread -- the count assertions fail.
#[test]
fn a_received_card_proposal_alone_lists_its_conversation_in_both_modes() {
    let p = peer();
    let k = key(&p);
    let count = |m: &UiModel| m.conversations().into_iter().find(|c| c.key == k);

    let mut whole = UiModel::new();
    whole.card_received(proposal_from(&p, 3, 40));
    let summary = count(&whole).expect("listed mode: a proposal alone lists it");
    assert_eq!(summary.unread, 1, "listed mode: unread, counted once");
    assert_eq!(summary.last_activity, 40);
    assert!(summary.last.is_some_and(|l| l.card), "previewed as a card");
    whole.read(row(3));
    assert_eq!(
        count(&whole).map(|c| c.unread),
        Some(0),
        "listed mode: read, still listed, none unread"
    );

    let mut windowed = UiModel::new();
    windowed.started(
        Vec::new(),
        vec![StoredSummary {
            conversation: k.clone(),
            unread: 1,
            kept: 0,
            newest: Some(NewestRow::card(row(3), 40)),
        }],
        None,
    );
    windowed.card_received(proposal_from(&p, 3, 40));
    let unread = windowed
        .conversations()
        .into_iter()
        .find(|c| c.key == k)
        .map(|c| c.unread);
    assert_eq!(unread, Some(1), "windowed: unread, listed and counted");
    windowed.read(row(3));
    let read = windowed
        .conversations()
        .into_iter()
        .find(|c| c.key == k)
        .map(|c| c.unread);
    assert_eq!(read, Some(0), "windowed: read, still listed, none unread");
}
