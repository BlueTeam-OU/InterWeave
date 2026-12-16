// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The channels of the identity whose model this is, on the Chats list and
//! in a conversation (design/2026-12-03-channel-join-leave.md §5.3, §6.4,
//! §7, §8; `architecture/clients/human/STATE.md`, "An identity's joined
//! channels"): a joined or configured channel listed before any post, a
//! left or not-joined one only while it holds an unread or kept post, and
//! the line that stands in the composer's place.

use std::cmp::Ordering;

use interweave_transport_api::ChannelId;

use super::{ConversationKey, ConversationSummary, Table, UiModel};
use crate::channels::{ChannelLineView, ChannelStanding, Ctx};
use crate::identities::{Said, SendControl};

/// Where a Chats row goes against another: the newest time first, a
/// channel's time being the later of its last post's and its stored
/// join's `joined_at` ([`UiModel::list_channels`]); a channel of the
/// configuration with no post and no stored join has no time and goes
/// after every row that has one, by its `ChannelId`, byte by byte
/// (design/2026-12-03-channel-join-leave.md §5.3;
/// `a_configurations_channel_is_listed_for_the_first_identity_before_any_post`,
/// `the_list_orders_joins_messages_then_configured_channels`).
pub(super) fn chats_order(
    a: &ConversationSummary,
    a_timeless: bool,
    b: &ConversationSummary,
    b_timeless: bool,
) -> Ordering {
    a_timeless
        .cmp(&b_timeless)
        .then_with(|| b.last_activity.cmp(&a.last_activity))
        .then_with(|| a.key.cmp(&b.key))
}

impl UiModel {
    /// What the channel texts and checks know of this model's identity.
    pub(crate) fn channel_ctx(&self) -> Ctx {
        // Join waits exactly where Send does (§6.1): the composer's control
        // of the identity in front, and with none named, the one a root
        // that names none speaks as, which sends
        // (`with_no_session_join_is_disabled_under_the_states_line`).
        let composer = self
            .identities
            .front()
            .and_then(|k| self.identities.composer(k));
        let (sends, state_line) = match composer {
            Some(c) => match c.send {
                SendControl::Enabled { .. } => (true, None),
                SendControl::Disabled { .. } => (false, c.line),
            },
            None => (true, None),
        };
        Ctx {
            first: self.identities.front_is_first(),
            name: self.identities.front_shown_name(),
            session: sends && self.sending_offered(),
            state_line,
        }
    }

    /// The root read what this identity joined: its stored joins with
    /// their `joined_at`, and the configuration's channels (`channels.desired`)
    /// as the client read them at its start, which are listed for the first
    /// identity alone, whatever the root passes. Until the root says, every
    /// channel is listed as before: only while it holds a message, with no
    /// line in its composer's place.
    ///
    /// A channel left here that a stored join now stands for, or, for the
    /// first identity, one the configuration names, is no longer told left.
    pub fn channels_listed(&mut self, joined: Vec<(ChannelId, u64)>, configured: Vec<ChannelId>) {
        let first = self.channel_ctx().first;
        self.channels.listed(first, joined, configured);
    }

    /// The channels this identity left that its model still tells as
    /// left, the oldest Leave first: for the model made in its place in
    /// the same process, where they are still told (STATE.md, A
    /// 2026-12-07: a stop and a start of the service ends nothing of it).
    #[must_use]
    pub fn channels_left(&self) -> Vec<ChannelId> {
        self.channels.left_in_order()
    }

    /// `left`, from the model this one replaces for the same identity,
    /// the oldest first: told as left here until a Join or a listing ends
    /// it, at most [`crate::LEFT_CAP`] of them.
    pub fn carry_channels_left(&mut self, left: Vec<ChannelId>) {
        self.channels.carry_left(left);
    }

    /// The stored joins the session does not hold now: refused at its open
    /// or after (§8). An empty list once the session holds every one.
    pub fn channels_refused(&mut self, refused: Vec<ChannelId>) {
        self.channels.refused_changed(refused);
    }

    /// Where `channel` stands for this identity, once the root said what it
    /// joined.
    #[must_use]
    pub fn channel_standing(&self, channel: &ChannelId) -> Option<ChannelStanding> {
        self.channels.standing(&self.channel_ctx(), channel)
    }

    /// What stands in the composer's place in conversation `key`: `None`
    /// for a conversation that composes.
    #[must_use]
    pub fn channel_line(&self, key: &ConversationKey) -> Option<ChannelLineView> {
        let ConversationKey::Channel(channel) = key else {
            return None;
        };
        self.channels.line(&self.channel_ctx(), channel)
    }

    /// Whether the conversation's overflow ends with Leave channel: a
    /// stored join stands for it, the configuration does not name it for
    /// this identity, and no Leave of it runs (§7.1). Absent, not
    /// disabled, otherwise.
    #[must_use]
    pub fn leave_offered(&self, key: &ConversationKey) -> bool {
        let ConversationKey::Channel(channel) = key else {
            return false;
        };
        self.channels.leave_offered(&self.channel_ctx(), channel)
    }

    /// The line a configuration's channel's Details carry,
    /// `ChannelFromSettings`, saying why it has no Leave.
    #[must_use]
    pub fn channel_details(&self, key: &ConversationKey) -> Option<Said> {
        let ConversationKey::Channel(channel) = key else {
            return None;
        };
        self.channels.details(&self.channel_ctx(), channel)
    }

    /// Whether conversation `key` holds a post the store keeps -- unread or
    /// kept -- or one waiting to be sent, which would otherwise be listed
    /// nowhere.
    fn holds_stored(&self, key: &ConversationKey) -> bool {
        let stored = self
            .windowed
            .as_ref()
            .is_some_and(|w| w.unread_of(key) > 0 || w.kept_of(key) > 0);
        stored
            || self.items.values().any(|i| {
                &i.conversation == key
                    && !i.hidden
                    && (i.has(Table::Unread)
                        || i.has(Table::Kept)
                        || (i.has(Table::Pending)
                            && i.outbound.as_ref().is_some_and(|s| !s.is_terminal())))
            })
    }

    /// The channels this identity lists beyond what holds a message, each
    /// channel's standing told, the left and not-joined ones kept only
    /// while they hold a post the store keeps or are open, and the whole
    /// placed by [`chats_order`]. A channel with a stored join is timed at
    /// the later of its last post and its `joined_at`, so a channel joined
    /// again with older posts held stands at the new Join (design §5.3;
    /// `a_channel_joined_again_with_an_older_unread_post_stands_at_its_join`).
    pub(super) fn list_channels(
        &self,
        list: &mut Vec<ConversationSummary>,
        row: impl Fn(&ConversationKey, Option<u64>) -> ConversationSummary,
    ) {
        let ctx = self.channel_ctx();
        let mut timeless: Vec<ConversationKey> = Vec::new();
        for (channel, at) in self.channels.listed_before_posts(&ctx) {
            let key = ConversationKey::Channel(channel);
            if let Some(summary) = list.iter_mut().find(|s| s.key == key) {
                if let Some(at) = at {
                    summary.last_activity = summary.last_activity.max(at);
                }
                continue;
            }
            if at.is_none() {
                timeless.push(key.clone());
            }
            list.push(row(&key, at));
        }
        let open = self.windows.open_conversation();
        list.retain_mut(|summary| {
            let ConversationKey::Channel(channel) = &summary.key else {
                return true;
            };
            summary.channel = self.channels.standing(&ctx, channel);
            summary.channel.is_none_or(|s| !s.listed_while_held())
                || open == Some(&summary.key)
                || self.holds_stored(&summary.key)
        });
        list.sort_by(|a, b| {
            chats_order(a, timeless.contains(&a.key), b, timeless.contains(&b.key))
        });
    }

    /// Conversation `key` closed: a left or not-joined channel holding
    /// nothing unread, kept or waiting leaves the list, and its read posts
    /// go with it, not shown again (design §7.3: "the open conversation is
    /// the one exception ... until the person closes it").
    pub(super) fn channel_closed(&mut self, key: &ConversationKey) {
        let ConversationKey::Channel(channel) = key else {
            return;
        };
        if self
            .channel_standing(channel)
            .is_none_or(|s| !s.listed_while_held())
            || self.holds_stored(key)
        {
            return;
        }
        let gone: Vec<_> = self
            .items
            .iter()
            .filter(|(k, i)| &i.conversation == key && !self.swipe.protects(k))
            .map(|(k, _)| *k)
            .collect();
        self.drop_items(&gone);
        self.channels.forget_left(channel);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use interweave_human_chat_protocol::{HumanChatV2, MessageKind};
    use interweave_human_client_api::{Origin, Received};
    use interweave_human_core::RowId;
    use interweave_test_support::endpoint_keys::endpoint_id;
    use interweave_transport_api::{ChannelId, TransportIdentity};

    use crate::channels::{ChannelStanding, JoinOutcome};
    use crate::identities::{HeldIdentity, IdentityKey, IdentityState, Said};
    use crate::labels::UiText;
    use crate::model::summaries::{NewestRow, StoredSummary};
    use crate::model::window::WindowInput;
    use crate::model::{ConversationKey, ConversationSummary, Table, UiModel};
    use crate::preview::cut;

    pub(crate) const P: &str = "12D3KooWDpJ7As7BWAwRMfu1VU2WCqNjvq387JEYKDBj4kx6nXTN";
    pub(crate) const Q: &str = "12D3KooWK99VoVxNE7XzyBwXEzW7xhK7Gpv85r9F3V3fyKSUKPH5";

    pub(crate) fn peer(s: &str) -> TransportIdentity {
        TransportIdentity::parse(s).expect("a PeerId")
    }

    pub(crate) fn id(s: &str) -> ChannelId {
        ChannelId::parse(s).expect("a ChannelId")
    }

    pub(crate) fn channel(s: &str) -> ConversationKey {
        ConversationKey::Channel(id(s))
    }

    pub(crate) fn direct(p: &str) -> ConversationKey {
        ConversationKey::Direct {
            peer: peer(p),
            endpoint: Some(endpoint_id("human")),
        }
    }

    pub(crate) fn envelope(n: u32, text: &str) -> HumanChatV2 {
        HumanChatV2 {
            v: 2,
            kind: MessageKind::Text,
            app_message_id: format!("{n:032x}"),
            text: text.to_owned(),
            reply_to: None,
            sent_at_ms: None,
            from_endpoint: None,
        }
    }

    /// A post of channel `c`, its unread row `row`, at `at`.
    pub(crate) fn post(row: i64, c: &str, at: u64) -> Received {
        Received {
            row: RowId::from_stored(row),
            origin: Origin::Channel {
                channel: id(c),
                publisher: peer(Q),
            },
            envelope: envelope(u32::try_from(row).expect("small"), "a post"),
            received_at: at,
        }
    }

    /// A direct message from `p`, its unread row `row`, at `at`.
    pub(crate) fn message(row: i64, p: &str, at: u64) -> Received {
        Received {
            row: RowId::from_stored(row),
            origin: Origin::Direct {
                peer: peer(p),
                endpoint: endpoint_id("human"),
            },
            envelope: envelope(u32::try_from(row).expect("small"), "a message"),
            received_at: at,
        }
    }

    pub(crate) fn held(tag: &str, first: bool) -> HeldIdentity {
        HeldIdentity {
            key: IdentityKey::new(tag),
            card_name: Some(format!("Ann {tag}")),
            card_saved: true,
            alias: String::new(),
            state: IdentityState::Ready,
            is_first: first,
            is_default: first,
            unread: 0,
            not_sent: false,
            key_problem: None,
        }
    }

    /// A model of identity `front` among `a` (the first) and `b`.
    pub(crate) fn two_held(front: &str) -> UiModel {
        let mut model = UiModel::new();
        let ids = model.identities_mut();
        ids.held_changed(vec![held("a", true), held("b", false)])
            .expect("held");
        ids.start(Some(IdentityKey::new(front)));
        model
    }

    fn keys(model: &UiModel) -> Vec<ConversationKey> {
        model.conversations().into_iter().map(|s| s.key).collect()
    }

    fn listed(model: &UiModel, key: &ConversationKey) -> Option<ConversationSummary> {
        model.conversations().into_iter().find(|s| &s.key == key)
    }

    /// `ConversationSummary::last`'s invariant: `None` only for a channel
    /// listed before any post. A direct conversation the store holds
    /// pending rows alone of, none of them held, is not listed with no
    /// message. Mutation: the windowed listing taking a summary with no
    /// newest row -- the direct conversation is listed with `None`.
    #[test]
    fn only_a_channel_is_listed_with_no_message() {
        let mut model = UiModel::new();
        model.started(
            Vec::new(),
            vec![StoredSummary {
                conversation: direct(P),
                unread: 0,
                kept: 0,
                newest: None,
            }],
            None,
        );
        model.channels_listed(vec![(id("x"), 5)], vec![id("room")]);
        model.received(message(1, Q, 10));
        let list = model.conversations();
        assert!(!list.iter().any(|s| s.key == direct(P)), "{list:?}");
        for summary in &list {
            if summary.last.is_none() {
                assert!(
                    matches!(&summary.key, ConversationKey::Channel(c) if ["x", "room"].contains(&c.as_str())),
                    "{summary:?}"
                );
            }
        }
        assert_eq!(list.iter().filter(|s| s.last.is_none()).count(), 2);
    }

    /// Design §5.3: a joined channel is a row before any post, reading
    /// `ChannelNoPostsYet` (no last message), placed by its join's time
    /// among the rows with activity. Mutation: the joined row given no
    /// time -- it goes below the older message.
    #[test]
    fn a_joined_channel_is_listed_before_any_post_at_its_joins_time() {
        let mut model = UiModel::new();
        model.received(message(1, P, 100));
        model.received(message(2, Q, 300));
        model.channels_listed(vec![(id("x"), 200)], Vec::new());
        assert_eq!(keys(&model), [direct(Q), channel("x"), direct(P)]);
        let x = listed(&model, &channel("x")).unwrap();
        assert_eq!(x.last, None);
        assert_eq!(x.last_activity, 200);
        assert_eq!(x.channel, Some(ChannelStanding::Joined));
        assert_eq!(x.title, "#x");
        assert_eq!(model.channel_line(&channel("x")), None, "it composes");
        // A post older than the Join arrives: it is previewed, and the
        // row keeps the later of the two times (§5.3).
        model.received(post(3, "x", 50));
        let x = listed(&model, &channel("x")).unwrap();
        assert!(x.last.is_some());
        assert_eq!(x.unread, 1);
        assert_eq!(x.last_activity, 200);
    }

    /// STATE.md: a channel of `channels.desired` is listed for the first
    /// identity from the configuration, before any post; with no stored
    /// join it has no time, so it goes after every row with one, by its
    /// `ChannelId`, and with one it stands at the join's `joined_at`
    /// among the timed rows (design §5.3, `chats_order`). It has no
    /// Leave, also with a stored join of it, and its Details say why.
    /// Mutations: the configuration's row given time 0 like any other --
    /// "alpha" goes before the channel joined at time 0; the
    /// configuration's row given no time with a stored join of it --
    /// "room" goes after "zz".
    #[test]
    fn a_configurations_channel_is_listed_for_the_first_identity_before_any_post() {
        let mut model = two_held("a");
        model.received(message(1, P, 100));
        model.channels_listed(
            vec![(id("zz"), 0), (id("room"), 50)],
            vec![id("room"), id("alpha")],
        );
        assert_eq!(
            keys(&model),
            [direct(P), channel("room"), channel("zz"), channel("alpha")]
        );
        assert_eq!(listed(&model, &channel("room")).unwrap().last_activity, 50);
        assert_eq!(
            model.channel_standing(&id("room")),
            Some(ChannelStanding::Settings),
            "the configuration decides, also with a stored join"
        );
        assert!(!model.leave_offered(&channel("room")));
        assert!(!model.leave_offered(&channel("alpha")));
        assert!(model.leave_offered(&channel("zz")));
        assert_eq!(
            model.channel_details(&channel("room")).unwrap().english(),
            "This channel is joined for \u{2068}Ann a\u{2069} automatically, by this device's settings, so it cannot be left here."
        );
        assert_eq!(model.channel_details(&channel("zz")), None);
        let mut one = UiModel::new();
        one.channels_listed(Vec::new(), vec![id("room")]);
        assert_eq!(
            one.channel_details(&channel("room")),
            Some(Said::of(UiText::ChannelFromSettings)),
            "one identity held: named by none"
        );
    }

    /// Acceptance 2b (design §5.3): with two configured channels and a
    /// direct message older than both Joins, the list is the later Join,
    /// the earlier, the direct conversation, then the configured channels
    /// by `ChannelId`; a restart lists the same; a post in the earlier
    /// Join's channel moves it to the top. Mutation: the configured
    /// channels ordered by `ChannelId` descending in `chats_order` --
    /// "cfg.b" goes before "cfg.a".
    #[test]
    fn the_list_orders_joins_messages_then_configured_channels() {
        let expected = [
            channel("j.two"),
            channel("j.one"),
            direct(P),
            channel("cfg.a"),
            channel("cfg.b"),
        ];
        let mut model = UiModel::new();
        model.channels_listed(Vec::new(), vec![id("cfg.b"), id("cfg.a")]);
        model.received(message(1, P, 100));
        model.join_ended(&id("j.one"), JoinOutcome::Joined { at: 200 });
        model.join_ended(&id("j.two"), JoinOutcome::Joined { at: 300 });
        assert_eq!(keys(&model), expected);

        let mut restarted = UiModel::new();
        restarted.channels_listed(
            vec![(id("j.one"), 200), (id("j.two"), 300)],
            vec![id("cfg.b"), id("cfg.a")],
        );
        restarted.received(message(1, P, 100));
        assert_eq!(keys(&restarted), expected, "the same after a restart");

        model.received(post(2, "j.one", 400));
        assert_eq!(
            keys(&model),
            [
                channel("j.one"),
                channel("j.two"),
                direct(P),
                channel("cfg.a"),
                channel("cfg.b"),
            ]
        );
    }

    /// Design §5.3: a channel left with an unread post held, older than
    /// every other row, and joined again stands at the new Join's time,
    /// not its old post's, live and after a restart. Mutation: a channel
    /// already listed from its posts keeping its post's time in
    /// `list_channels` -- "k.one" stays last.
    #[test]
    fn a_channel_joined_again_with_an_older_unread_post_stands_at_its_join() {
        let mut model = two_held("b");
        model.channels_listed(vec![(id("k.one"), 5)], Vec::new());
        model.received(post(1, "k.one", 10));
        model.received(message(2, P, 100));
        // Left: the root's listing holds no join of it; its unread post
        // keeps the row.
        model.channels_listed(Vec::new(), Vec::new());
        assert_eq!(keys(&model), [direct(P), channel("k.one")]);
        model.join_ended(&id("k.one"), JoinOutcome::Joined { at: 200 });
        assert_eq!(keys(&model), [channel("k.one"), direct(P)]);
        let row = listed(&model, &channel("k.one")).unwrap();
        assert_eq!((row.last_activity, row.unread), (200, 1));
        assert!(row.last.is_some(), "its post still previewed");

        let mut restarted = two_held("b");
        restarted.channels_listed(vec![(id("k.one"), 200)], Vec::new());
        restarted.received(post(1, "k.one", 10));
        restarted.received(message(2, P, 100));
        assert_eq!(keys(&restarted), [channel("k.one"), direct(P)]);
    }

    /// Design §5.3, acceptance 2b: a channel the first identity joined
    /// that the configuration then names, with no post, stands at its
    /// join's `joined_at` among the timed rows, not after them; one it
    /// names with no stored join stays after them. Mutation: the
    /// configuration's channels given no time in `listed_before_posts`
    /// whatever the stored joins say -- "cfg.c" goes last.
    #[test]
    fn a_configured_channel_with_a_stored_join_stands_at_its_join() {
        let mut model = UiModel::new();
        model.channels_listed(vec![(id("cfg.c"), 200)], vec![id("cfg.a"), id("cfg.c")]);
        model.received(message(1, P, 100));
        model.received(message(2, Q, 300));
        assert_eq!(
            keys(&model),
            [direct(Q), channel("cfg.c"), direct(P), channel("cfg.a")]
        );
        assert_eq!(
            model.channel_standing(&id("cfg.c")),
            Some(ChannelStanding::Settings)
        );
    }

    /// STATE.md: "An added identity joins its rows alone and nothing of
    /// `channels.desired`": its list holds its stored joins and none of
    /// the configuration's, whatever the root passes. Mutation: the
    /// configuration listed for every identity.
    #[test]
    fn an_added_identity_lists_no_configurations_channel() {
        let mut model = two_held("b");
        model.channels_listed(vec![(id("x"), 5)], vec![id("room")]);
        assert_eq!(keys(&model), [channel("x")]);
        assert_eq!(
            model.channel_standing(&id("room")),
            Some(ChannelStanding::NotHeld)
        );
        assert_eq!(model.channel_details(&channel("room")), None);
    }

    /// STATE.md: a channel no stored join or configuration stands for is
    /// listed while it holds an unread or kept post and no longer; read
    /// posts this session holds keep it on no list. Mutations: every held
    /// item of the conversation keeping it listed -- the read one does;
    /// the kept count not read.
    #[test]
    fn a_channel_not_held_is_listed_only_while_it_holds_unread_or_kept() {
        let mut model = UiModel::new();
        model.received(post(1, "gone", 10));
        model.channels_listed(Vec::new(), Vec::new());
        let row = listed(&model, &channel("gone")).expect("unread: listed");
        assert_eq!(row.channel, Some(ChannelStanding::NotHeld));
        model.read(RowId::from_stored(1));
        assert_eq!(listed(&model, &channel("gone")), None, "read: not listed");
        let mut windowed = UiModel::new();
        windowed.started(
            Vec::new(),
            vec![StoredSummary {
                conversation: channel("kept"),
                unread: 0,
                kept: 1,
                newest: Some(NewestRow {
                    table: Table::Kept,
                    row: RowId::from_stored(4),
                    received_at: 7,
                    preview: cut("kept"),
                    card: false,
                }),
            }],
            None,
        );
        windowed.channels_listed(Vec::new(), Vec::new());
        assert!(
            listed(&windowed, &channel("kept")).is_some(),
            "kept: listed"
        );
    }

    /// Design §7.3, as it reads for every channel listed only while it
    /// holds a post: the open conversation stays as it was, read posts
    /// included, until the person closes it; closed with nothing unread or
    /// kept, it leaves the list and its read posts go with it. Mutations:
    /// the open conversation not excepted -- it leaves the list while open;
    /// nothing dropped at the close -- its read post shows again.
    #[test]
    fn an_open_not_held_conversation_stays_until_closed_and_its_read_posts_go_with_it() {
        let mut model = UiModel::new();
        model.started(Vec::new(), Vec::new(), None);
        model.channels_listed(Vec::new(), Vec::new());
        model.window_input(WindowInput::Opened(channel("gone")));
        model.received(post(1, "gone", 10));
        model.read(RowId::from_stored(1));
        assert!(
            listed(&model, &channel("gone")).is_some(),
            "open: stays, read"
        );
        assert_eq!(model.messages(&channel("gone")).len(), 1);
        model.window_input(WindowInput::Closed(channel("gone")));
        assert_eq!(listed(&model, &channel("gone")), None);
        assert!(model.messages(&channel("gone")).is_empty(), "gone with it");
    }

    /// Design §6.4 and §7.1: a channel the identity never held is drawn
    /// not joined -- its row's tag, `ChannelNotHeldLine` with Join in the
    /// composer's place -- and offers no Leave, nor a send. Mutation: Leave
    /// offered for every channel listed.
    #[test]
    fn a_channel_never_held_is_drawn_not_joined_and_offers_no_leave() {
        let mut model = two_held("b");
        model.received(post(1, "never", 10));
        model.channels_listed(Vec::new(), Vec::new());
        let row = listed(&model, &channel("never")).unwrap();
        assert_eq!(
            row.channel.and_then(ChannelStanding::row_tag),
            Some(UiText::ChannelNotHeldTag)
        );
        let line = model.channel_line(&channel("never")).unwrap();
        assert_eq!(line.lead, None);
        assert_eq!(
            line.text.english(),
            "\u{2068}Ann b\u{2069} has not joined this channel."
        );
        assert_eq!(line.button, UiText::JoinAction);
        assert!(!model.leave_offered(&channel("never")));
        assert!(!model.leave_offered(&direct(P)), "never on a direct one");
        model.draft_changed(channel("never"), "hi".to_owned());
        assert_eq!(model.send_draft(&channel("never")), None);
    }

    /// Design §8: a stored join the session refused reads
    /// `ChannelNotJoinedNow` in its preview's place, stands the line with
    /// its own reason and Try again in the composer's place, keeps its
    /// Leave; joined at a later open it shows nothing of the refusal.
    /// Mutation: a refused row drawn as joined.
    #[test]
    fn a_refused_join_row_reads_not_joined_now_and_keeps_its_leave() {
        let mut model = UiModel::new();
        model.channels_listed(vec![(id("x"), 5)], Vec::new());
        model.channels_refused(vec![id("x")]);
        let row = listed(&model, &channel("x")).unwrap();
        assert_eq!(row.channel, Some(ChannelStanding::NotJoinedNow));
        assert_eq!(
            row.channel.and_then(ChannelStanding::in_preview_place),
            Some(UiText::ChannelNotJoinedNow)
        );
        let line = model.channel_line(&channel("x")).unwrap();
        assert_eq!(line.text, Said::of(UiText::ChannelNotJoinedLine));
        assert_eq!(line.reason, Some(Said::of(UiText::ChannelNotJoinedReason)));
        assert_eq!(line.button, UiText::TryAgain);
        assert!(!line.reason.unwrap().english().contains("Nothing was saved"));
        assert!(model.leave_offered(&channel("x")));
        model.draft_changed(channel("x"), "hi".to_owned());
        assert_eq!(model.send_draft(&channel("x")), None);
        model.channels_refused(Vec::new());
        assert_eq!(model.channel_line(&channel("x")), None);
        assert!(model.send_draft(&channel("x")).is_some());
    }

    /// Before the root says what is joined, a channel is listed as it
    /// always was: from its messages, with no standing and no line.
    #[test]
    fn before_the_root_says_a_channel_is_listed_as_before() {
        let mut model = UiModel::new();
        model.received(post(1, "x", 10));
        model.read(RowId::from_stored(1));
        let row = listed(&model, &channel("x")).expect("listed from its read post");
        assert_eq!(row.channel, None);
        assert_eq!(model.channel_line(&channel("x")), None);
    }
}
