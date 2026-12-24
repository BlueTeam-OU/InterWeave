// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! What a view may say: closed enums of stable keys, never English text,
//! so a translation is a table and a new label is a compile error in
//! every exhaustive match below (agreed items 5, 6).

use interweave_human_client_api::{
    Connectivity, OutboundStatus, SendError, SendProblem, SessionProblem, TrustProblem,
};
use interweave_transport_api::PeerPath;

use crate::trust::EntryProblem;

/// One list makes the enum, [`LabelKey::ALL`] and the keys, so a label
/// cannot exist outside the list P6's test walks (review F4): there is no
/// second list to forget.
macro_rules! labels {
    ($($(#[$doc:meta])* $variant:ident => $key:literal,)+) => {
        /// Every status label a view shows: closed, and P6's test walks
        /// every one of them.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum LabelKey {
            $($(#[$doc])* $variant,)+
        }

        impl LabelKey {
            /// Every label, from the same list as the enum.
            pub const ALL: &'static [Self] = &[$(Self::$variant,)+];

            /// The label's stable key, which a translation table maps to
            /// text.
            #[must_use]
            pub const fn key(self) -> &'static str {
                match self {
                    $(Self::$variant => $key,)+
                }
            }
        }
    };
}

labels! {
    /// Outbound, being sent.
    Sending => "status.sending",
    /// Outbound, the last attempt may have been received: "not
    /// confirmed", never "failed".
    NotConfirmed => "status.not_confirmed",
    /// Outbound, waiting for the person, nothing went out that may have
    /// reached the remote.
    NeedsAttention => "status.needs_attention",
    /// Outbound, waiting for the person, and an earlier attempt may
    /// already have been received.
    NeedsAttentionMayHaveBeenReceived => "status.needs_attention.may_have_been_received",
    /// The same on a post in a channel's conversation, which has no single
    /// peer (swipe design §9). Chosen by the conversation's kind, through
    /// [`channel_label`], never by the status alone (ui-model's
    /// `tests/swipe.rs`: `a_channel_posts_may_have_reached_labels_name_the_channel`
    /// and `a_direct_posts_may_have_reached_labels_still_name_the_peer`).
    NeedsAttentionMayHaveReachedChannel => "status.needs_attention.may_have_reached_channel",
    /// Outbound, the remote transport's queue accepted it (`AcceptedV2`):
    /// not read, not seen, not processed.
    AcceptedByRemoteTransport => "status.accepted_by_remote_transport",
    /// Outbound, published by the local transport: not delivered to any
    /// recipient in particular.
    PublishedLocally => "status.published_locally",
    /// Outbound, cancelled; nothing that went out may have been received.
    Cancelled => "status.cancelled",
    /// Outbound, cancelled after an attempt that may have been received.
    CancelledMayHaveBeenReceived => "status.cancelled.may_have_been_received",
    /// The same on a post in a channel's conversation (swipe design §9),
    /// chosen through [`channel_label`].
    CancelledMayHaveReachedChannel => "status.cancelled.may_have_reached_channel",
    /// Inbound, not yet read here.
    Unread => "status.unread",
    /// Inbound, read here and not kept: gone after a restart.
    ReadNotKept => "status.read_not_kept",
    /// Inbound, read here and kept.
    Kept => "status.kept",
}

impl LabelKey {
    /// Whether the label describes an outbound message's delivery: the
    /// labels P6 holds to "never read, seen or processed".
    #[must_use]
    pub const fn is_delivery(self) -> bool {
        !matches!(self, Self::Unread | Self::ReadNotKept | Self::Kept)
    }
}

/// Every other piece of person-facing text a view shows: closed, from one
/// list, so [`placeholder_en`] covers each and a test walks them all.
macro_rules! ui_texts {
    ($($(#[$doc:meta])* $variant:ident => $english:literal,)+) => {
        /// A piece of interface text that is not a status label or an
        /// error class: a control's name, a heading, a template.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum UiText {
            $($(#[$doc])* $variant,)+
        }

        impl UiText {
            /// Every one, from the same list as the enum.
            pub const ALL: &'static [Self] = &[$(Self::$variant,)+];
        }

        /// The placeholder English for `text`.
        const fn ui_text_en(text: UiText) -> &'static str {
            match text {
                $(UiText::$variant => $english,)+
            }
        }
    };
}

ui_texts! {
    /// The window's title.
    AppTitle => "InterWeave",
    /// A `PeerId` shortened for display: `{tail}` is its last eight
    /// characters, verbatim.
    ShortPeer => "…{tail}",
    /// A direct conversation's title: `{peer}` the short `PeerId`,
    /// `{route}` the route label the peer asserts.
    DirectTitle => "{peer} / {route}",
    /// The heading of the conversation list.
    Conversations => "Conversations",
    /// The heading of a conversation's messages.
    Messages => "Messages",
    /// Chats' subtitle (#304 F7), one line under "Conversations", short
    /// enough for 320 dp at 200 %; its accessible description is the
    /// state's full text. Online, reachable directly.
    StateShortDirect => "Online, direct",
    /// Online, reachable inbound through a relay.
    StateShortRelayed => "Online, relayed",
    /// Online, some peers might not reach this profile.
    StateShortPartial => "Online, limited",
    /// Offline, whichever host: the banner and the description say why.
    StateShortOffline => "Offline",
    /// Not known yet: never read as offline.
    StateShortUnknown => "Status not known",
    /// Details (#304 F11): the label above a direct conversation's whole
    /// `PeerId`.
    DetailsPeerId => "PeerId",
    /// Details: the label above a channel's whole id.
    DetailsChannelId => "Channel ID",
    /// Details: the route a direct conversation goes to, as the peer named
    /// it and nothing verified. `{route}` is the routing label, quoted as
    /// a label, never read as a role.
    DetailsRoute => "Route named by the peer, not verified: “{route}”",
    /// Details' action: the whole `PeerId` to the clipboard.
    CopyPeerId => "Copy PeerId",
    /// Details' action for a channel: its whole id to the clipboard.
    CopyChannelId => "Copy channel ID",
    /// Details' other action. Also the DESKTOP start-up refusal
    /// screen's: it ends the screen, and the app with it.
    Close => "Close",
    /// The snackbar after Copy where the platform confirms nothing itself
    /// (below Android 13, and the desktop).
    PeerIdCopied => "PeerId copied",
    /// The same, for a channel's id.
    ChannelIdCopied => "Channel ID copied",
    /// Shown when no conversation is selected.
    NoConversation => "Select a conversation",
    /// What a direct conversation is, in its row's description.
    DirectConversation => "Direct conversation",
    /// What a channel conversation is, in its row's description.
    ChannelConversation => "Channel",
    /// A conversation's unread count. `{count}` is a number, never zero:
    /// a conversation with nothing unread is described without one
    /// (`ConversationDescriptionRead`).
    UnreadCount => "{count} unread",
    /// A conversation row's description as a screen reader reads it after
    /// its name, with unread messages (design/2026-10-16-android-look.md
    /// sections 7 and 9): `{kind}` is what the conversation is, `{unread}`
    /// its unread count's text, `{preview}` the last message as the list
    /// shows it, `{time}` the list's time as spoken: the clock time today,
    /// `Yesterday`, else `DateFull`, not the short row form
    /// (`a_row_before_yesterday_draws_its_date_short_and_reads_it_whole` in
    /// `ui-slint`'s `tests/views.rs`). Three whole
    /// templates rather than
    /// one with optional parts, so a translation can reorder each, and no
    /// placeholder is ever filled with nothing.
    ConversationDescription => "{kind}, {unread}, {preview}, {time}",
    /// The same, with nothing unread.
    ConversationDescriptionRead => "{kind}, {preview}, {time}",
    /// The same for a row with no message and so no time: only a channel
    /// listed before any post (`only_a_channel_is_listed_with_no_message`),
    /// whose `{preview}` is the words in the preview's place:
    /// `ChannelNoPostsYet`, or `ChannelNotJoinedNow` for a stored join the
    /// session refused.
    ConversationDescriptionNoTime => "{kind}, {preview}",
    /// The list's preview of one's own last message: `{message}` is the
    /// preview text. A template, not a prefix.
    OwnLastMessage => "You: {message}",
    /// The overflow button in a conversation's app bar: Android's own
    /// words for it.
    MoreOptions => "More options",
    /// The overflow menu's entry that shows the conversation's full
    /// identifier, to read or copy.
    Details => "Details",
    /// A day separator in a conversation, for today.
    Today => "Today",
    /// The list's time, and a day separator, for yesterday.
    Yesterday => "Yesterday",
    /// A weekday's full name, in `DateFull`.
    Monday => "Monday",
    /// A weekday.
    Tuesday => "Tuesday",
    /// A weekday.
    Wednesday => "Wednesday",
    /// A weekday.
    Thursday => "Thursday",
    /// A weekday.
    Friday => "Friday",
    /// A weekday.
    Saturday => "Saturday",
    /// A weekday.
    Sunday => "Sunday",
    /// A weekday's short name, in a row's date (`DateRowThisYear`,
    /// `DateRowOtherYear`).
    MondayShort => "Mon",
    /// A weekday's short name.
    TuesdayShort => "Tue",
    /// A weekday's short name.
    WednesdayShort => "Wed",
    /// A weekday's short name.
    ThursdayShort => "Thu",
    /// A weekday's short name.
    FridayShort => "Fri",
    /// A weekday's short name.
    SaturdayShort => "Sat",
    /// A weekday's short name.
    SundayShort => "Sun",
    /// A month's short name, in a short date.
    January => "Jan",
    /// A month's short name.
    February => "Feb",
    /// A month's short name.
    March => "Mar",
    /// A month's short name.
    April => "Apr",
    /// A month's short name.
    May => "May",
    /// A month's short name.
    June => "Jun",
    /// A month's short name.
    July => "Jul",
    /// A month's short name.
    August => "Aug",
    /// A month's short name.
    September => "Sep",
    /// A month's short name.
    October => "Oct",
    /// A month's short name.
    November => "Nov",
    /// A month's short name.
    December => "Dec",
    /// A day before yesterday in the current year, as a list row's time
    /// and the reader's sent line draw it (look spec sections 5.2 and 9):
    /// `{weekday}` a weekday's short name, `{day}` the day's number with
    /// no leading zero, `{month}` a month's short name: "Sat 17 Oct".
    /// Spoken, the same date is `DateFull`. Never a numeric date, which
    /// reads differently in different countries.
    DateRowThisYear => "{weekday} {day} {month}",
    /// The same, in another year: `{year}` the four-digit year,
    /// "Fri 17 Oct 2025".
    DateRowOtherYear => "{weekday} {day} {month} {year}",
    /// A month's full name, in `DateFull`.
    JanuaryFull => "January",
    /// A month's full name.
    FebruaryFull => "February",
    /// A month's full name.
    MarchFull => "March",
    /// A month's full name.
    AprilFull => "April",
    /// A month's full name; the short name reads the same in English.
    MayFull => "May",
    /// A month's full name.
    JuneFull => "June",
    /// A month's full name.
    JulyFull => "July",
    /// A month's full name.
    AugustFull => "August",
    /// A month's full name.
    SeptemberFull => "September",
    /// A month's full name.
    OctoberFull => "October",
    /// A month's full name.
    NovemberFull => "November",
    /// A month's full name.
    DecemberFull => "December",
    /// A date in full (look spec section 9): before yesterday, a
    /// conversation's day separator, a list row's time in its description
    /// and the reader's sent line in its accessible label; and, today's
    /// included, every `{date}` of a card and a contact's page
    /// (contact-cards section 10). `{weekday}` a weekday, `{month}` a
    /// month's full name, `{day}` the day's number with no leading zero,
    /// `{year}` the four-digit year, always: "Saturday, 17 October 2026".
    DateFull => "{weekday}, {day} {month} {year}",
    /// A clock time on a phone set to 24 hours: `{hour}` 00 to 23 and
    /// `{minute}` 00 to 59, each two digits, in ASCII digits.
    Time24 => "{hour}:{minute}",
    /// A clock time before noon on a phone set to 12 hours: `{hour}` 1 to
    /// 12 with no leading zero (12 for the hour after midnight),
    /// `{minute}` two digits. A whole template, with `TimePm`, so a
    /// translation may put its word before the time.
    TimeAm => "{hour}:{minute} AM",
    /// The same, from noon (12 for the hour after noon).
    TimePm => "{hour}:{minute} PM",
    /// The author of this client's own messages.
    You => "You",
    /// A message item as a screen reader reads it, one order on every
    /// platform (design/2026-10-16-android-look.md section 7): `{author}`
    /// short ("You" for one's own), the `{body}`, its `{status}`, then
    /// `{time}`, the clock time it reached this app, as the bubble shows
    /// it; the day is said once per run by the day separator.
    Item => "{author}: {body}. {status}, {time}",
    /// The same for a message that needs the person and says why:
    /// `{reason}` is its error class's text, a full sentence, read last
    /// so the status and time keep `Item`'s order (Android review F16).
    ItemWithReason => "{author}: {body}. {status}, {time}. {reason}",
    /// A link's control, after the message body: `{destination}` is the
    /// link's full destination as `visible_destination` shows it -- every
    /// character as sent, a hidden one as its code point -- so the person
    /// sees where it goes before activating it.
    OpenLink => "Open link: {destination}",
    /// An image the body references, in its place: never fetched.
    /// `{alt}` is the image's alt text, verbatim, never empty
    /// ([`UiText::ImageNotShownWithoutAlt`] stands in for that).
    ImageNotShown => "[Image not shown: {alt}]",
    /// The same, for an image whose alt text is empty or only whitespace:
    /// named as an image, with no empty name after a colon.
    ImageNotShownWithoutAlt => "[Image not shown]",
    /// Show a message's source as received, in place of the drawn body.
    ShowSource => "Show source",
    /// Return from the source to the drawn body.
    ShowFormatted => "Show formatted",
    /// A cut message's line under its preview
    /// (design/2026-11-04-long-message.md section 4.2): it continues, and
    /// how much is shown. `{percent}` is the whole percentage, formatted,
    /// its sign included.
    LongMessageShown => "The first {percent} of the message is shown.",
    /// The button under a cut message's line, and its menu item: opens
    /// the whole message in the reader (section 4.3).
    OpenWholeMessage => "Open the whole message",
    /// The reader's first line: when the message reached this app, as the
    /// row's time does. `{day}` is Today, Yesterday or a date, `{time}`
    /// the time as the row shows it (section 5.1, 8).
    ReaderSent => "{day}, {time}",
    /// The reader's progress bar while its first screen is drawn, after
    /// 0.5 s (section 3): the view builds a long body's rows in a first
    /// go and then turn by turn, and shows it while they are still being
    /// built.
    ReaderOpening => "Opening the whole message",
    /// The reader's action and every text message's menu item: the whole
    /// message's markdown source to the clipboard (section 5.3).
    CopyMessage => "Copy message source",
    /// The snackbar after Copy message source where the platform
    /// confirms nothing itself (below Android 13, and the desktop).
    MessageCopied => "Message source copied",
    /// The snackbar when the platform refused the copy. No path shows it
    /// yet: the toolkit's copy reports no refusal (its
    /// `set_clipboard_text` returns nothing).
    MessageNotCopied => "Could not copy the message source. Choose Copy message source to try again.",
    /// Never on screen: what a screen reader is given in place of every
    /// U+FFFD in an accessible text the client sets (section 6), so the
    /// mark is never silent whatever the reader's punctuation setting.
    /// Any pause the locale needs around it is in the string.
    ReplacedCharacter => ", character not shown,",
    /// The window's one announcement, read by a screen reader as it
    /// changes: a message arrived in the open conversation. `{author}`
    /// is the short `PeerId`; never the text, which is read by moving to
    /// the message.
    AnnounceArrival => "New message from {author}.",
    /// More than one arrived in the open conversation at once. `{count}`
    /// is a number.
    AnnounceArrivals => "New messages in this conversation: {count}.",
    /// One of this client's messages in the open conversation changed
    /// status. `{status}` is the status's text.
    AnnounceOwnStatus => "Your message: {status}.",
    /// The same for a status that comes with a reason: `{reason}` is its
    /// error class's text, a full sentence with its own period.
    AnnounceOwnStatusReason => "Your message: {status}. {reason}",
    /// More than one of them changed status at once. `{count}` is a
    /// number.
    AnnounceOwnStatuses => "Your messages changed status: {count}.",
    /// Messages arrived in one other conversation. `{conversation}` is
    /// its title.
    AnnounceElsewhere => "New messages in {conversation}.",
    /// Messages arrived in several other conversations. `{count}` is how
    /// many conversations.
    AnnounceElsewhereMany => "New messages in other conversations: {count}.",
    /// Two announcements made at once, `{first}` before `{rest}`.
    AnnounceBoth => "{first} {rest}",
    /// The open direct conversation's route indicator, once the runtime
    /// has said: the connection to the peer is its own (`human-client-ui.md`
    /// §7). Shown in place, never as a new event.
    PathDirect => "Connected directly",
    /// The same, through a relay's circuit.
    PathRelayed => "Connected through a relay",
    /// An unread message whose content is also kept (U2b).
    UnreadAlsoKept => "Unread, kept",
    /// A reply whose target the person can reach: shown in this
    /// conversation, or stored in it where paging brings it back
    /// (start-window §5.2).
    ReplyPresent => "In reply to an earlier message",
    /// A reply whose target is neither shown nor known to be stored in
    /// this conversation (the store has not answered, or its read
    /// failed), is hidden by a Dismiss whose snackbar is open, or is one
    /// of several shown messages with its id: neutral, never a doubt.
    ReplyUnavailable => "In reply to a message not shown here",
    /// The composer's text field.
    Composer => "Message",
    /// The composer's send control.
    Send => "Send",
    /// Why the last send made no row. `{reason}` is an error class's
    /// text.
    NotSent => "Not sent: {reason}",
    /// Retry a pending message now.
    Retry => "Send again",
    /// Cancel a pending message.
    Cancel => "Cancel",
    /// Keep a read message.
    Keep => "Keep",
    /// Remove Keep from a kept message.
    Unkeep => "Stop keeping",
    /// Dismiss a read, unkept message for the rest of this session: a
    /// row button, and the label beside the icon a swipe uncovers. Nothing
    /// is deleted from anywhere -- its stored copy went when it was read --
    /// and it does not come back in this session (the owner's ruling,
    /// 2026-10-16: a message is dismissed, a conversation hidden).
    Dismiss => "Dismiss",
    /// The label beside the icon a conversation row's swipe uncovers: the
    /// conversation leaves the list.
    HideShort => "Hide",
    /// The conversation screen's header control that hides the whole
    /// conversation from the list, offered only when it holds nothing
    /// unread, kept or pending. A short button label.
    HideConversation => "Hide conversation",
    /// The snackbar after Keep, a few words above the composer for about
    /// six seconds, beside an Undo button; also announced.
    ConfirmKept => "Kept",
    /// The snackbar after Dismiss: the message left the list.
    ConfirmDismissed => "Dismissed",
    /// The snackbar after the person removed Keep: the stored copy is
    /// already deleted when this shows.
    ConfirmUnkept => "No longer kept",
    /// The snackbar on the conversation list after a conversation was
    /// hidden from it.
    ConfirmConversationHidden => "Conversation hidden",
    /// The snackbar's button that reverses what it confirms. A touch
    /// target of its own, so one word.
    Undo => "Undo",
    /// The snackbar after a Cancel: the message will not be sent again.
    ConfirmSendingCanceled => "Sending canceled",
    /// The same, when an earlier attempt may have been received.
    ConfirmSendingCanceledMayHaveReached => "Sending canceled, may have reached the peer",
    /// The same for a post in a channel's conversation, which has no single
    /// peer (swipe design §9).
    ConfirmSendingCanceledMayHaveReachedChannel => "Sending canceled, may have reached the channel",
    /// The snackbar without an action, announced too, after a first Cancel
    /// the client refused because too many Cancels wait for an answer
    /// (swipe design §8, §9). It names no peer, so a channel's post says
    /// the same.
    CancelRefusedTooMany => "Not canceled, still waiting to be sent. Too many other Cancels have not finished yet. Choose Cancel again after one of them has finished.",
    /// Announced to a screen reader after an Undo put things back as they
    /// were before the action.
    ActionUndone => "Action undone",
    /// The session is re-opening on its own.
    Reconnecting => "Reconnecting",
    /// Storage cannot hold new messages.
    StorageDegraded => "This device cannot store new messages now. You will not receive new messages until storage is available again.",
    /// The session was refused. `{reason}` is an error class's text.
    Refused => "Could not open the session: {reason}",
    /// Leave a refused session.
    TryAgain => "Try again",
    /// Re-check storage now.
    RecheckStorage => "Check storage again",
    /// The platform gives this app no network access: the person's
    /// messages stay readable, and nothing can be sent until it is
    /// allowed. Android only (human-client-android.md, "Runtime
    /// permissions and the network-denied state").
    NetworkDenied => "Network access is off for this app. You can read your messages, but you cannot send or receive messages until you allow network access.",
    /// Ask for the network access the platform withholds.
    AllowNetwork => "Allow network access",
    /// ANDROID: the profile's key needs the person and their last
    /// authentication is too old, so nothing runs until they
    /// authenticate; nothing stored is lost. Never says the app will
    /// connect by itself (#309 acceptance 10).
    AuthenticationNeeded => "InterWeave is offline because it is locked. To unlock it, tap Unlock and enter your phone's PIN, pattern or password. Your conversations are saved on this phone and appear again after you unlock InterWeave.",
    /// ANDROID: the notice's action, raising the system's prompt again.
    Authenticate => "Unlock",
    /// ANDROID: the title of the system's authentication prompt when it
    /// unlocks the app for a key operation or a launch (not S1's, which
    /// is `IdS1Title`).
    UnlockPromptTitle => "Unlock InterWeave",
    /// ANDROID, Trust page (unlock note section 7, D): stay-reachable with
    /// user-presence in force. While InterWeave runs it can stay
    /// reachable; after a restart it stays offline until unlocked. Never
    /// says it comes back by itself.
    UnlockRestartNeedsUnlock => "While InterWeave keeps running, it can stay reachable. After your phone or InterWeave restarts, InterWeave stays offline until you unlock it with your screen lock.",
    /// ANDROID, Trust page: D while InterWeave is locked, without "while
    /// it keeps running". Never says it comes back by itself.
    UnlockRestartNeedsUnlockLocked => "After your phone or InterWeave restarts, InterWeave stays offline until you unlock it with your screen lock.",
    /// ANDROID, Trust page, P-up's first sentence: the setting was changed
    /// to need the screen lock after a restart and is not in force yet,
    /// so a restart still opens without it. Its reason and
    /// `UnlockTriesAgain` follow as sentences of their own.
    UnlockPendingNeedsLock => "InterWeave's screen-lock setting was changed: after a restart, InterWeave will need your screen lock. This change has not taken effect yet. For now, after a restart, InterWeave opens without your screen lock, as before.",
    /// ANDROID, Trust page, P-down's first sentence: the setting was
    /// changed to no longer need the screen lock and is not in force yet,
    /// so a restart still stays offline until unlocked.
    UnlockPendingNoLock => "InterWeave's screen-lock setting was changed: after a restart, InterWeave will no longer need your screen lock. This change has not taken effect yet. For now, after a restart, InterWeave stays offline until you unlock it, as before.",
    /// ANDROID, Trust page, P-unknown's first sentence: a change could not
    /// be applied or checked; InterWeave works as before.
    UnlockPendingUnknown => "InterWeave could not apply or check a change to its screen-lock setting, so InterWeave works as before.",
    /// ANDROID, Trust page: every P line's last sentence.
    UnlockTriesAgain => "InterWeave tries again each time it starts.",
    /// ANDROID, Trust page: a P line's reason, Storage, the one the person
    /// can act on.
    UnlockReasonStorage => "This phone's storage could not save the change. Freeing some space on this phone may help.",
    /// ANDROID, Trust page: a P line's reason, Keystore; nothing to do in
    /// InterWeave.
    UnlockReasonKeystore => "This phone's secure key storage did not accept the change. You cannot fix this in InterWeave.",
    /// ANDROID, Trust page: a P line's reason, Other; no cause offered.
    UnlockReasonOther => "The change could not be made.",
    /// ANDROID, Trust page, K: the setting is in force, the previous
    /// setting's key could not be removed yet, InterWeave tries again.
    /// Nothing for the person to do.
    UnlockOldKeyRemains => "The change to InterWeave's screen-lock setting has taken effect. The key that the previous setting used could not be removed from this phone yet. InterWeave tries again each time it starts.",
    /// ANDROID, the Chats notice in P-up, one sentence: the setting is not
    /// in force yet, so a restart does not need the screen lock.
    UnlockPendingNotice => "The change to InterWeave's screen-lock setting has not taken effect yet, so after a restart InterWeave does not need your screen lock.",
    /// ANDROID, the P-up notice's action, opening the Trust page's line.
    UnlockPendingDetails => "Details",
    /// ANDROID, announced when a P line ends (or D, by the policy in force
    /// changing): the setting is now in force.
    UnlockApplied => "The change to InterWeave's screen-lock setting has taken effect.",
    /// ANDROID, announced when the K line ends: the old key was removed.
    UnlockOldKeyRemoved => "The key that InterWeave's previous screen-lock setting used has been removed from this phone.",
    /// The Chats bar's overflow button, its accessible name and tooltip:
    /// the app's options, Trust among them (#304 F12; ux-designer-01
    /// 34023aa1). Named apart from a conversation's More options, which
    /// shows beside it on a wide window.
    AppOptions => "App options",
    /// The control that leaves the trust settings for the conversations.
    BackToConversations => "Back to conversations",
    /// The trust settings' heading.
    TrustHeading => "Trust",
    /// Under the heading: what the list decides, and that a change made
    /// here lasts until it is changed again (ADR-0028 A 2026-11-22: the
    /// daemon keeps the identity's set in its endpoint overlay). From the
    /// Stage 22 release no "Only" and no claim about this profile: the
    /// list is the identity's own, and another set may still admit a peer
    /// it lacks (design/2026-11-04-identities.md §5.1, §16 Q9). The
    /// person's state: about to add or remove a peer; read once, so it may
    /// run to two sentences.
    TrustExplanation => "The peers listed here can exchange messages with you. A change made here stays until you change it again.",
    /// The label of this profile's own `PeerId`, shown in full and
    /// selectable to copy.
    OwnPeerId => "This profile's PeerId, select to copy",
    /// The heading of the trusted peers' list.
    TrustedPeers => "Trusted peers",
    /// Beside an address on Peers that was added on this device
    /// (design/2026-10-22-add-a-peer.md §5.2); never on a trust row
    /// (design/2026-11-04-identities.md §5.1).
    TrustAddedHere => "Added here",
    /// Shown in place of the list while it is read.
    TrustReading => "Reading the list of trusted peers",
    /// Shown in place of the list when it holds no peer.
    NoTrustedPeer => "No peer is trusted",
    /// The field a person types or pastes a `PeerId` into.
    PeerIdToTrust => "PeerId to trust",
    /// The control that proposes trusting the typed `PeerId`.
    TrustPeer => "Trust this peer",
    /// The control on a listed peer that proposes removing its trust.
    RemoveTrust => "Remove trust",
    /// The confirmation of an allow. `{peer}` is the exact `PeerId`,
    /// whole: the person must be able to check every character.
    ConfirmAllow => "Trust {peer} for this profile? It will be able to exchange messages with this profile until you remove trust from it.",
    /// The confirmation of a removal. `{peer}` is the exact `PeerId`,
    /// whole. From the Stage 22 release it states the route's refusal
    /// alone: a peer another set still holds keeps its connection, so no
    /// claim that connections close, nor about channels
    /// (design/2026-11-04-identities.md §5.1, §16 Q9, Q10).
    ConfirmRevoke => "Do you want to stop trusting {peer}? Messages that this peer sends to you are then refused, until you trust it again.",
    /// Carry out the change on show.
    ConfirmChange => "Confirm",
    /// Drop the change on show.
    CancelChange => "Do not change",
    /// Said once the daemon allowed a peer. `{peer}` the exact `PeerId`.
    PeerTrusted => "{peer} is trusted.",
    /// Said once the daemon revoked a peer. `{peer}` the exact `PeerId`.
    PeerUntrusted => "{peer} is no longer trusted.",
    /// The typed text is not a `PeerId`.
    NotAPeerId => "That is not a PeerId. A PeerId starts with 12D3KooW or Qm. Check that you copied all of it.",
    /// The typed `PeerId` is this profile's own.
    OwnIdentity => "That is this profile's own PeerId. You do not need to trust it.",
    /// The typed `PeerId` is already listed.
    AlreadyTrusted => "That peer is already trusted.",
    /// Anything else went wrong, before anything was changed. No raw code
    /// is kept, so the text points nowhere for details.
    TrustFailed => "Trust could not be read or changed. Nothing was changed.",
    /// ANDROID: the notification channel of the Stay-reachable mode, in
    /// the system's settings. The glossary's mode name; never a promise.
    ReachableChannel => "Stay reachable",
    /// ANDROID: the title of the notification that shows while the
    /// network service runs under Stay reachable (ADR-0041).
    ReachableTitle => "Stay reachable is on",
    /// ANDROID: its text. Says the app tries, never that it is reachable:
    /// the platform may still stop it (ADR-0041, Operational implications).
    ReachableBody => "InterWeave tries to stay reachable while this notification is shown.",
    /// ANDROID: the notification channel of new messages.
    MessagesChannel => "New messages",
    /// ANDROID: the notice for one message no window has read. Never its
    /// sender or its content.
    NewMessage => "New message",
    /// ANDROID: the notice for more than one. `{count}` is a number.
    NewMessages => "New messages: {count}",
    /// ANDROID: the one notice a Service set to stay reachable posts
    /// when it restarts without network access, and then ends: the
    /// person chose reachability and it no longer holds
    /// (human-client-android.md, "Runtime permissions and the
    /// network-denied state", step 5).
    NetworkOffTitle => "InterWeave cannot stay reachable",
    /// ANDROID: its text: what is off, and that opening the app is how to
    /// turn it back on.
    NetworkOffBody => "Network access is off for this app. Open InterWeave and tap “Allow network access”.",
    /// The list a made or possibly made change left to read again could
    /// not be read: it may not show that change. Never says that nothing
    /// changed. Opening the settings again reads it.
    TrustNotReadAgain => "The list of trusted peers could not be read again, so it may not show the latest change. Open the trust settings again to read it.",
    // PLACEHOLDER (en)
    /// Trust settings: a change refused because a later change of the same
    /// peer from another admin connection stands (IPC 2.10, `superseded`);
    /// the list is read again and shows that change. `{peer}` the exact
    /// `PeerId`, whole. Nothing is retried.
    TrustSuperseded => "The change for {peer} was not saved, because a change made at the same time in another app or window on this device was kept. The list shows what is in effect.",
    /// ANDROID, identity screens: W's title.
    IdWelcomeTitle => "Welcome to InterWeave",
    /// ANDROID, identity screens: W's body, three lines.
    IdWelcomeBody => "Exchange messages with the people you trust, from this phone. There is no account. Your contacts know this phone by its PeerId, a public code.",
    /// ANDROID, identity screens: W's notice while the void-paper marker
    /// is set (§3.1), three lines.
    IdVoidPaper => "The words shown last time were never used, so they do not restore this phone's PeerId. Do not use the paper where you wrote those words as your backup.",
    /// ANDROID, identity screens: W's primary.
    IdCreate => "Create a new PeerId",
    /// ANDROID, identity screens: W's secondary.
    IdRestore => "Restore my PeerId",
    /// ANDROID, identity screens: C1's title.
    IdC1Title => "About your recovery phrase",
    /// ANDROID, identity screens: C1, first point.
    IdC1Point1 => "These 24 words are the key to your PeerId. With them, you can move your PeerId to a new phone.",
    /// ANDROID, identity screens: C1, second point. No "identity": on
    /// screen it means a name and photo, which the phrase does not
    /// restore (the identity note's Q16, answered).
    IdC1Point2 => "They are an InterWeave recovery phrase, not a cryptocurrency wallet seed.",
    /// ANDROID, identity screens: C1, third point.
    IdC1Point3 => "Write them on paper, in order, with your PeerId. Store the paper in a safe place.",
    /// ANDROID, identity screens: C1, fourth point: "can be you", without
    /// alarm.
    IdC1Point4 => "Anyone who has these words can act as you in InterWeave. Do not show them to anyone.",
    /// ANDROID, identity screens: C1, fifth point, and S1 under its body
    /// (human-client-ui.md §9). Plural: the phone may hold several
    /// identities, and none of their names and photos comes back.
    IdC1Point5 => "Your words restore only your PeerId. They do not restore your contacts, trust, settings, messages or the name and photo of any identity.",
    /// ANDROID, identity screens: C1, sixth point (§11 Q3).
    IdC1Point6 => "Your PeerId is created only after you check two of the words.",
    /// ANDROID, identity screens: C1's primary.
    IdShowWords => "Show my words",
    /// ANDROID, identity screens: C2's and S2's title.
    IdWordsTitle => "Your 24 words",
    /// ANDROID, identity screens: C2's and S2's words page, one line above
    /// the words (§3.2). No "identity", as in `IdC1Point2`.
    IdNotWalletSeed => "InterWeave recovery phrase, not a cryptocurrency wallet seed",
    /// ANDROID, identity screens: C2's and S2's words page, under
    /// `IdNotWalletSeed`: the label before the phrase's untranslated
    /// format identifier, which stands alone after it (§3.2).
    IdFormatLine => "Phrase format:",
    /// ANDROID, identity screens: The title of C2's and S2's `PeerId`
    /// page, and the `PeerId`'s accessible name there (§5).
    IdPeerIdTitle => "Your PeerId",
    /// ANDROID, identity screens: The note under the `PeerId` (§5) on C2's
    /// `PeerId` page, where the person writes; the page's title names it.
    IdPeerIdLabel => "Write it on the same paper as your words. It is not a password, and it is safe to share.",
    /// ANDROID, identity screens: The note under the `PeerId` on S2's
    /// `PeerId` page, where the person has written it before; the page's
    /// title names it.
    IdPeerIdNoteShown => "It is the one on your paper. It is not a password, and it is safe to share.",
    /// ANDROID, identity screens: The `PeerId`'s label on C4 and R4, where
    /// the person has already written it.
    IdPeerIdLabelShown => "Your PeerId. It is the one on your paper. It is not a password, and it is safe to share.",
    /// ANDROID, identity screens: The primary of C2's words page (→ its
    /// `PeerId` page).
    IdWrittenDown => "I wrote down the words",
    /// ANDROID, identity screens: The primary of C2's `PeerId` page (→ C3).
    IdPeerIdWritten => "I wrote down the PeerId",
    /// ANDROID, identity screens: The primary of S2's words page (→ its
    /// `PeerId` page).
    IdNext => "Next",
    /// ANDROID, identity screens: C3's title.
    IdCheckTitle => "Check your words",
    /// ANDROID, identity screens: C3's body, one line.
    IdCheckBody => "Enter two words from your paper.",
    /// ANDROID, identity screens: The picker's position (§4), and C3's
    /// heading of each entry.
    IdWordPosition => "Word {n} of 24",
    /// ANDROID, identity screens: The suggestions row while more than
    /// four words match (§4).
    IdWordMatches => "{n} words fit these letters",
    /// ANDROID, identity screens: C3's inline error.
    IdCheckWrong => "This does not match word {n}. Check word {n} on your paper.",
    /// ANDROID, identity screens: C3's action after an error.
    IdShowAgain => "Show my words again",
    /// ANDROID, identity screens: C4's title.
    IdCreatedTitle => "PeerId created",
    /// ANDROID, identity screens: R4's title.
    IdRestoredTitle => "PeerId restored",
    /// ANDROID, identity screens: C4's and R4's body.
    IdCreatedBody => "When you continue, the app connects to the network with this PeerId.",
    /// ANDROID, identity screens: C4's and R4's primary.
    IdContinue => "Continue",
    /// ANDROID, identity screens: C4's title while `IdAlreadyCreated`
    /// shows (design section 6): no `PeerId` was created, so
    /// `IdCreatedTitle` would be false. It takes C4's first focus.
    IdAlreadyTitle => "This phone already has a PeerId",
    /// ANDROID, identity screens: C4's notice when another first run
    /// sealed first (`AlreadyProvisioned`, section 6), under
    /// `IdAlreadyTitle`, so it does not say that again; its last sentence
    /// says what Continue does: it opens the identity on record.
    IdAlreadyCreated => "The words you just saw were not used, so they do not restore this phone's PeerId. Do not use the paper where you wrote those words as your backup. Choose Continue to go online with this phone's PeerId.",
    /// ANDROID, identity screens: section 6's notice when the read-back
    /// after a refusal that may follow the write fails, two lines, with
    /// `TryAgain`, which reads back before it writes. Never says that
    /// nothing changed.
    IdStorageUnknown => "The app does not know whether your PeerId was saved. Try again to check.",
    /// ANDROID, identity screens: C4's text button under Try again while
    /// `IdStorageUnknown` shows after a failed read-back and it is offered
    /// (section 6, A start from C4 after a failed read-back). Says that
    /// the app starts with the `PeerId` shown, never that one was created
    /// or saved (`start_unchecked_says_the_peer_id_shown_and_not_saved`);
    /// "Go online" is `IdStartBusy`'s verb for the same start.
    IdStartUnchecked => "Go online with this PeerId",
    /// ANDROID, identity screens: C4's line under `IdStartUnchecked`
    /// (section 6), text that takes no focus: what the person does if the
    /// start leads to K1, and that the phrase restores the `PeerId`
    /// (section 11d, Q15). It names K1 by what K1 asks for (`IdQTitle`);
    /// "then" is the press of `IdStartUnchecked` above it.
    IdStorageUnknownRestore => "If the app then asks for your recovery phrase, enter the phrase you just wrote down. That phrase restores this PeerId.",
    /// ANDROID, identity screens: section 6's another-identity-on-record
    /// notice at a restore, three lines on R3 and R2 after K1, the
    /// record's `PeerId` in full under it, then `IdContinue`; its last
    /// sentence says that Continue goes online with that `PeerId`.
    IdRestoreOther => "Your PeerId was not restored. This phone already has a different saved PeerId, shown below. Choose Continue to go online with the PeerId below.",
    /// ANDROID, identity screens and Chats: section 6's notice when the
    /// service start was refused with the profile in use (the runtime's
    /// `LockHeld`), with `TryAgain`. On C4 and R4 in C4's notice place,
    /// on R3 and R2 after K1 in `IdRestoreOther`'s; after add-a-peer
    /// §5.1's bound, a session notice on Chats or a conversation, where
    /// no flow screen is in view. Says that the start failed, never that
    /// the identity was not created or not restored: one is on record.
    IdStartBusy => "The app could not go online because this profile is busy. Wait a moment, then try again.",
    /// ANDROID, identity screens: R1's title.
    IdR1Title => "Restore your PeerId",
    /// ANDROID, identity screens: R1's body, three lines.
    IdR1Body => "You need your 24 words, and the PeerId that goes with them: from your paper, or from a contact who has that PeerId. The app stays offline until the restore is done.",
    /// ANDROID, identity screens: R1's primary.
    IdEnterWords => "Enter my words",
    /// ANDROID, identity screens: R2's primary.
    IdCheckWords => "Check my words",
    /// ANDROID, identity screens: R1's line under the body, three lines:
    /// the same statement as `IdC1Point5`.
    IdR1Settings => "Your words restore only your PeerId. They do not restore your contacts, trust, settings, messages or the name and photo of any identity.",
    /// ANDROID, identity screens: R1's and, when it offers a restore,
    /// K1's line before the phrase is taken: an identity still running
    /// on another device would be on two (`human-client-ui.md` section
    /// 9, ADR-0043), and the phone cannot tell. A statement, not a
    /// question.
    IdActiveElsewhere => "If another device still uses this PeerId, a restore here puts the same PeerId on two devices. One PeerId must never be on two devices, and this phone cannot check whether another device uses it.",
    /// ANDROID, identity screens: under `IdActiveElsewhere` on R1, and on
    /// K1 when it offers a restore and the state root holds
    /// no identity key (an `endpoint-keys/` entry named `<derived EndpointId>.key`, or the legacy `identity-keys/human.key`): the phrase restores the node's `PeerId`, not the
    /// identities' keys, and since an identity's id is derived from its
    /// key, each identity is replaced by a new one (ADR-0067 decision 5;
    /// `human-client-ui.md` section 9, IDENTITY-RECOVERY.md item 12,
    /// ADR-0063 decision 1). A statement, not a question. Its words are
    /// ux-designer's and language-culture's.
    IdR1NewKeys => "Your words restore your PeerId, but not the keys of your identities. Each identity's key is gone, so each identity is replaced by a new one. Your contacts will see each replacement as a new identity.",
    /// ANDROID, identity screens: R3, two lines under the question.
    IdR3NoPeerId => "If the PeerId is not on your paper, ask a contact for the one they have for the phone that had these words. Restore only if it matches.",
    /// ANDROID, identity screens: R3's question, two lines.
    IdR3Question => "Is this the PeerId that you wrote down? If it is not, a word may be wrong.",
    /// ANDROID, identity screens: R3's primary.
    IdR3Yes => "Yes, restore it",
    /// ANDROID, identity screens: R3's secondary.
    IdR3No => "No, check my words",
    /// ANDROID, identity screens: K1's title.
    IdQTitle => "This phone needs your recovery phrase",
    /// ANDROID, identity screens: K1 for `KeyInvalidated` and `KeyMissing`.
    IdQReasonKey => "This phone's screen lock or security changed, so the app cannot use your PeerId. Restore it with your recovery phrase.",
    /// ANDROID, identity screens: K1 for Record, Authentication and
    /// `WrongIdentity`.
    IdQReasonRecord => "The app cannot use the PeerId saved on this phone. Restore your PeerId with your recovery phrase.",
    /// ANDROID, identity screens: K1's primary.
    IdEnterPhrase => "Enter my recovery phrase",
    /// ANDROID, identity screens: K1's plain text below its primary
    /// (§3.4), up to five lines. Says what clearing deletes before the
    /// person leaves for the phone's settings, where nothing in this app
    /// can warn them again.
    IdQLost => "If your words are lost, you can clear this app's data in the phone's settings. Clearing the data deletes the identities, contacts and messages on this phone. The app then gets a new PeerId, and each person you talk to must trust the new PeerId.",
    /// ANDROID, identity screens: K1's title when the record names no
    /// readable `PeerId` (§3.4): `IdQTitle` asks for the phrase, which
    /// cannot help there.
    IdQTitleNoPath => "The app cannot use your PeerId",
    /// ANDROID, identity screens: K1's reason when the record names no
    /// readable `PeerId`. Says nothing can be restored here: the other
    /// reasons' "Restore it with your recovery phrase" is false there.
    IdQReasonNoPath => "The app cannot use the PeerId saved on this phone, and it cannot be restored here.",
    /// ANDROID, identity screens: K1's plain text when the record names no
    /// readable `PeerId`, in `IdQLost`'s place, whose "If your words are
    /// lost" suggests the words would help. Says what clearing deletes, as
    /// `IdQLost` does.
    IdQNoPath => "The only way to use the app again is to clear this app's data in the phone's settings. Clearing the data deletes the identities, contacts and messages on this phone. The app then gets a new PeerId, and each person you talk to must trust the new PeerId.",
    /// ANDROID, identity screens: The label of the expected `PeerId`, on K1
    /// and in `IdOtherIdentity`'s banner.
    IdExpectedPeerId => "PeerId this phone expects",
    /// ANDROID, identity screens: The label of the derived `PeerId` in
    /// `IdOtherIdentity`'s banner.
    IdDerivedPeerId => "PeerId from your words",
    /// ANDROID, identity screens: The Settings item (§3.5).
    IdShowPhraseItem => "Show recovery phrase",
    /// ANDROID, identity screens: S1's title.
    IdS1Title => "Show your recovery phrase",
    /// ANDROID, identity screens: S1's body, two lines.
    IdS1Body => "You will be asked to unlock your phone first. The app goes offline while your words are shown.",
    /// ANDROID, identity screens: S1's primary: raises the system's
    /// prompt, then shows the words.
    IdS1Unlock => "Unlock and show my words",
    /// ANDROID, identity screens: The progress state (§3.5, §6).
    IdGoingOffline => "Going offline…",
    /// ANDROID, identity screens: The primary of S2's `PeerId` page, its
    /// last page.
    IdDone => "Done",
    /// ANDROID, identity screens: §6's checksum banner.
    IdChecksumFailed => "These words do not form a recovery phrase. A word may be wrong or in the wrong place. Check them against your paper.",
    /// ANDROID, identity screens: §6's other-identity banner, above the
    /// two labelled `PeerIds`.
    IdOtherIdentity => "These words belong to a different PeerId, so nothing on this phone was changed. Compare the two PeerIds below with your paper.",
    /// ANDROID, identity screens: §6's busy notice, with `TryAgain`.
    IdBusy => "The app could not go offline. Wait a moment, then try again.",
    /// ANDROID, identity screens: §6's storage notice, with `TryAgain`.
    IdStorageFailed => "The app could not save your PeerId on this phone. Nothing was changed.",
    /// ANDROID, identity screens: §7's dialog title.
    IdDiscardTitle => "Delete the words you entered?",
    /// ANDROID, identity screens: §7's dialog: the action that drops the
    /// words.
    IdDiscard => "Delete words",
    /// ANDROID, identity screens: §7's dialog: the default action.
    IdContinueEntering => "Continue entering",
    /// ANDROID, identity screens: The keypad's delete key (its accessible
    /// label).
    IdKeyDelete => "Delete last letter",
    /// ANDROID, identity screens: The keypad's clear key (its accessible
    /// label).
    IdKeyClear => "Clear this word",
    /// ANDROID, identity screens: The grid's button at large font, and
    /// the title of the full list it opens (§4.4).
    IdReviewWords => "Show all my words",
    /// How long a waiting message has waited, from when it was written,
    /// rounded down (#304 F10): under a minute.
    AgeJustNow => "just now",
    /// One minute.
    AgeOneMinute => "1 minute ago",
    /// 2 to 59 minutes; `{count}` is the number.
    AgeMinutes => "{count} minutes ago",
    /// One hour.
    AgeOneHour => "1 hour ago",
    /// 2 to 23 hours; `{count}` is the number.
    AgeHours => "{count} hours ago",
    /// One day.
    AgeOneDay => "1 day ago",
    /// 2 days or more; `{count}` is the number.
    AgeDays => "{count} days ago",
    /// A waiting message nothing has reached the peer of yet, with no
    /// problem known (F10 A0). `{age}` is one of the Age texts. No
    /// waiting status ends with a period: `AnnounceOwnStatus` adds its own.
    WaitingSending => "Still sending, started {age}",
    /// A0 after an attempt that reached no path to the peer, or knew no
    /// address for it (A1). The phone's own network may be fine.
    WaitingSendingNoPath => "Still sending, started {age}. Last attempt: the peer could not be reached",
    /// A0 after the peer answered with the coarse no-route class (A2).
    WaitingSendingRoute => "Still sending, started {age}. Last attempt: the peer was reached but could not accept the message",
    /// A0 after a busy answer (A3).
    WaitingSendingBusy => "Still sending, started {age}. Last attempt: the network or the peer was busy",
    /// A0 after a busy answer, a post to a channel: no peer is named.
    WaitingSendingBusyChannel => "Still sending, started {age}. Last attempt: the network was busy",
    /// An earlier attempt may have reached the peer, no problem known
    /// (B0).
    WaitingMaybe => "May have reached the peer. Still sending, started {age}",
    /// B0 with A1's problem (B1).
    WaitingMaybeNoPath => "May have reached the peer. Still sending, started {age}. Last attempt: the peer could not be reached",
    /// B0 with A2's problem (B2).
    WaitingMaybeRoute => "May have reached the peer. Still sending, started {age}. Last attempt: the peer was reached but could not accept the message",
    /// B0 with A3's problem (B3).
    WaitingMaybeBusy => "May have reached the peer. Still sending, started {age}. Last attempt: the network or the peer was busy",
    /// B0, a post to a channel: it may have been published to it.
    WaitingMaybeChannel => "May have reached the channel. Still sending, started {age}",
    /// B0 with A3's problem, a post to a channel.
    WaitingMaybeBusyChannel => "May have reached the channel. Still sending, started {age}. Last attempt: the network was busy",
    /// DESKTOP, start-up refusal screen: its heading, over every reason.
    RefusalHeading => "InterWeave could not start",
    /// DESKTOP, start-up refusal screen: the label of the file or folder
    /// a refusal is about, shown whole below the reason.
    RefusalPath => "File or folder",
    /// DESKTOP, start-up refusal screen: said after Try again, when the
    /// answer is still a refusal.
    RefusalStillRefused => "InterWeave tried again, and it still cannot start.",
    /// DESKTOP, start-up refusal screen: the profile's format marker
    /// names a newer build's format (ADR-0028 A 2026-10-20). The path is
    /// the marker file.
    RefusalProfileNewer => "A newer version of InterWeave has used this profile, and this version cannot open it. Nothing was changed. To use this profile, install and start the newest version of InterWeave that you have used, or a newer one.",
    /// DESKTOP, start-up refusal screen: the profile's configuration, or
    /// its format marker, could not be read or used. The path is the
    /// file.
    RefusalProfileSettings => "InterWeave could not use the settings in the file below. Check the file, then start InterWeave again.",
    /// DESKTOP, start-up refusal screen: the endpoint overlay, which lists
    /// the identities added and each identity's trust, is present and
    /// could not be read (design/2026-11-04-identities.md §6.1, "The list
    /// cannot be read at start"; §13). The path is the overlay. Nothing
    /// offers Try again.
    RefusalIdentitiesUnreadable => "InterWeave could not read the file below, which holds the list of your identities and of the peers that each identity trusts. InterWeave did not start, because the list that it would show you may be incomplete. Nothing was changed. Check the file, then start InterWeave again.",
    /// DESKTOP, start-up refusal screen: the profile's folders could not
    /// be worked out, or two of them are one. No path.
    RefusalProfileFolders => "InterWeave could not set up the folders for this profile. Check where this profile stores its files, then start InterWeave again.",
    /// DESKTOP, start-up refusal screen: another window holds this
    /// profile. No path.
    RefusalAlreadyOpen => "InterWeave is already open for this profile. Use that window. It may be behind other windows.",
    /// DESKTOP, start-up refusal screen: a file or folder the app keeps
    /// private, found reachable by others before the store is opened. It
    /// can be a file (the lock file, the configuration) or a folder (the
    /// state or profile folders); the path below shows which. Nothing
    /// offers Try again.
    RefusalNotPrivate => "Other accounts on this computer can read or change the file or folder below. InterWeave needs it to be private to you. Nothing was changed. Make it private to you, then start InterWeave again.",
    /// DESKTOP, start-up refusal screen: as `RefusalNotPrivate`, for the
    /// message store, where Try again is offered.
    RefusalStoreNotPrivate => "Other accounts on this computer can read or change the file or folder below, where InterWeave stores your messages. InterWeave needs it to be private to you. Nothing was changed. Make it private to you, then try again.",
    /// DESKTOP, start-up refusal screen: a file the app needs before the
    /// store (the lock) could not be opened. Nothing offers Try again.
    RefusalUnavailable => "InterWeave could not open a file that it needs. Check that the computer has free disk space, and that you can write to the folder below. Then start InterWeave again.",
    /// DESKTOP, start-up refusal screen: the message store could not be
    /// opened now; Try again is offered.
    RefusalStoreUnavailable => "InterWeave could not open the file that holds your messages. Check that the computer has free disk space, and that you can write to the file and its folder. Then try again.",
    /// DESKTOP, start-up refusal screen: the message store needs
    /// recovery -- corrupt, written by a newer version, its migration
    /// failed, or its key is missing or does not open it (ADR-0060
    /// decision 6). Try again and Delete stored data are offered. The
    /// stored data opens only with its key on this device, so no backup
    /// copy can be put back (design/2026-10-21-contact-cards.md §10).
    RefusalStoreRecovery => "InterWeave cannot read its stored data, which includes your messages and contacts. Nothing was changed. The data opens only with its key on this device, so there is no copy of it that you can put back. You can try again, close InterWeave, or choose Delete stored data. InterWeave shows what you lose before it deletes anything. If a newer version of InterWeave wrote this data, install and start the newest version that you have used, or a newer one. Restoring this device's PeerId from its recovery phrase does not bring back this data.",
    /// ANDROID, the store's recovery screen (R): its heading.
    StoreRecoveryTitle => "InterWeave cannot read its stored data",
    /// ANDROID, the store's recovery screen (R): why, and the way back.
    /// No newer-version advice: Android installs no older build over a
    /// newer one.
    StoreRecoveryBody => "InterWeave cannot read its stored data, which includes your messages and contacts. Nothing was changed. The data opens only with its key on this phone, so there is no copy of it that you can put back. You can try again, close InterWeave, or choose Delete stored data. InterWeave shows what you lose before it deletes anything. Restoring this device's PeerId from its recovery phrase does not bring back this data.",
    /// ANDROID, the key-lost screen (K): the Keystore invalidated the
    /// store key (ADR-0060 decision 6). Its heading.
    StoreKeyLostTitle => "The key to your stored data no longer works",
    /// ANDROID, the key-lost screen (K): why; the identity is untouched.
    StoreKeyLostBody => "This phone no longer accepts the key that protects InterWeave's stored data. This can happen after some changes to the screen lock. The data cannot be read again. This device's PeerId and recovery phrase are not affected. To use InterWeave again, choose Delete stored data. InterWeave shows what you lose before it deletes anything.",
    /// R and K: the action that builds the discard's confirmation. The
    /// ellipsis says a further step follows.
    DiscardStore => "Delete stored data…",
    /// While the discard's confirmation is built (the complete copy
    /// opened read-only under the key), past 300 ms.
    StoreChecking => "Checking the stored data…",
    /// The full discard's dialog title.
    DiscardStoreTitle => "Delete all stored data?",
    /// The full discard's list, its lead-in, one identity held.
    DiscardStoreLosesOne => "This deletes from this device:",
    /// The full discard's list, its lead-in, two or more identities held:
    /// it is every identity's data (ADR-0061 decision 9).
    DiscardStoreLosesMany => "This deletes from this device, for all your identities:",
    /// The full discard's list: an item.
    DiscardLosesContacts => "Your contacts and their routes",
    /// The full discard's list: an item.
    DiscardLosesPending => "Messages waiting to be sent",
    /// The full discard's list: an item.
    DiscardLosesMessages => "Unread and kept messages",
    /// The full discard's list: an item.
    DiscardLosesConversations => "Your conversation list",
    /// The full discard's list: an item, one identity held.
    DiscardLosesCardOne => "The name and photo on your card",
    /// The full discard's list: an item, two or more identities held.
    DiscardLosesCardMany => "The names and photos of your identities",
    /// The full discard's list: an item.
    DiscardLosesSettings => "The app's settings, other than your network settings",
    /// The full discard's list: the duplicate-suppression pairs go too.
    DiscardLosesShownAgain => "The record of the messages you already received (one of them might show again)",
    /// The full discard: what is kept, one identity held.
    DiscardStoreKeepsOne => "This device's PeerId and recovery phrase, the peers you trust and your network settings are not affected.",
    /// The full discard: what is kept, two or more identities held.
    DiscardStoreKeepsMany => "This device's PeerId and recovery phrase, the peers you trust and your network settings are not affected. All your identities are kept. Each one shows its label as its name until you give it a new name.",
    /// The full discard: RETENTION.md's disclaimer (ADR-0060 decision 6).
    DiscardStoreRemains => "Earlier copies that your device made outside InterWeave might still be on it.",
    /// The full discard's primary action.
    DiscardStoreConfirm => "Delete stored data",
    /// The partial discard's dialog title: a complete copy exists.
    DiscardPartialTitle => "Delete the unfinished file?",
    /// The partial discard: nothing the person has is lost.
    DiscardPartialBody => "An update to how your data is protected was interrupted. A complete copy of your data exists. This deletes only the unfinished file. Then InterWeave opens with your data.",
    /// The partial discard's primary action.
    DiscardPartialConfirm => "Delete the unfinished file",
    /// While the confirmed discard runs.
    StoreDiscarding => "Deleting…",
    /// Chats' notice after a full discard, shown once.
    StoreDiscarded => "The stored data was deleted. This device's PeerId and the peers you trust did not change.",
    /// Chats' notice after the partial discard, shown once.
    StoreRestored => "Your data was restored from the complete copy.",
    /// R and K after a discard that failed.
    StoreDiscardFailed => "The stored data could not be deleted. Try again.",
    /// A conversation's title once its route belongs to a contact who
    /// shares a name with another, or who holds two or more routes:
    /// `{name}` is the contact's name as the person accepted or edited it,
    /// `{peer}` the route's short `PeerId`, which tells the two contacts,
    /// or the contact's routes, apart (human-client-ui.md §13). Plain
    /// text, never markdown.
    ContactTitle => "{name} ({peer})",
    /// A conversation's title when its route belongs to a contact holding
    /// two or more routes and the identity in front has another
    /// conversation with that route's `PeerId`: `{peer}` the route's short
    /// `PeerId`, `{route}` its label (contact-cards design 6.1, 10).
    // PLACEHOLDER (en)
    ContactTitleTwinBoth => "{name} ({peer}, {route})",
    /// CARD PROPOSAL, in a conversation, before Accept: what the
    /// counterparty says about themselves. `{name}` is the card's name and
    /// surname as plain text; the full `PeerId` is shown beside it, always.
    CardProposal => "This peer says they are {name}",
    /// CARD PROPOSAL: the control that writes the contact. Its context line
    /// (one of the two below) says what it will do before it runs.
    CardAccept => "Accept",
    /// CARD PROPOSAL: the control that discards the card, writing nothing.
    CardDecline => "Decline",
    /// CARD PROPOSAL, Accept's context line when no contact holds the
    /// card's route.
    CardWillCreate => "If you accept, a new contact is saved.",
    /// CARD PROPOSAL, Accept's context line when a contact holds the
    /// route (contact-cards design 5.4.1, cases U and E): `{name}` is that
    /// contact's name. The values that change and the edits that stay
    /// follow it, a line each.
    // PLACEHOLDER (en)
    CardUpdates => "If you accept, your contact {name} is updated.",
    /// CARD PROPOSAL, case U: the name the contact will take, `{name}`.
    // PLACEHOLDER (en)
    CardUpdatesName => "New name: {name}",
    /// CARD PROPOSAL, case U: the card's photo will replace the contact's.
    // PLACEHOLDER (en)
    CardUpdatesPhoto => "New photo",
    /// CARD PROPOSAL, cases U and E: the card carries no photo, so the
    /// contact's photo, not a local choice, goes (contact-cards
    /// design 5.4.1). Says the current photo goes, not that the card's is
    /// missing.
    CardUpdatesPhotoRemoved => "Your contact's photo will be removed.",
    /// CARD PROPOSAL, case E: the person named the contact `{name}`, and
    /// that name stays.
    // PLACEHOLDER (en)
    CardKeepsEdit => "You named this contact {name} yourself. That name stays.",
    /// CARD PROPOSAL, case E: the person chose the contact's photo, and
    /// it stays.
    // PLACEHOLDER (en)
    CardKeepsPhoto => "You chose this contact's photo yourself. That photo stays.",
    /// CARD PROPOSAL, cases E and S: the card carries a photo, and the
    /// person removed the contact's, which stays without one (design
    /// 5.4.1, #443).
    CardKeepsNoPhoto => "You removed this contact's photo yourself. The contact stays without a photo, and the photo on this card is not used.",
    /// CARD PROPOSAL, the same-name note: `{contact}` is a contact of this
    /// identity with the same name on another `PeerId`.
    CardSameName => "One of your contacts is named {contact} and has a different PeerId. Compare the two PeerIds before you accept.",
    /// CARD PROPOSAL, the link beside `CardSameName`: opens that contact's
    /// page, `{name}` the contact's name as stored (contact-cards design
    /// 5.4.1).
    ShowContact => "Open your contact {name}",
    /// CARD PROPOSAL: the card came from another identity of a device one
    /// of this identity's contacts is on; `{contact}` is that contact.
    CardSharesNode => "This card comes from the same device as your contact {contact}.",
    /// CARD PROPOSAL: the card's key is one a contact of this identity
    /// holds on another `PeerId`; `{contact}` is that contact.
    CardKeyMatches => "This card has the same identity key as your contact {contact}, but it comes from a different PeerId.",
    /// CARD CONFIRMATION ROW, in the proposal's place after an Accept
    /// that created a contact (contact-cards design 5.4.2, cases N, D and
    /// P): `{name}` is the contact's name as saved.
    CardAccepted => "You saved {name} as a contact.",
    /// CARD CONFIRMATION ROW after an Accept that updated a contact (cases
    /// U and E): `{name}` is the contact's name as it stands.
    CardUpdated => "You updated your contact {name}.",
    /// CARD CONFIRMATION ROW, added when the card's photo did not decode
    /// within its bound and the contact was saved without it.
    CardPhotoNotUsed => "The card's photo could not be used, so the contact was saved without it.",
    /// CARD CONFIRMATION ROW, in place of `CardPhotoNotUsed` (cases U and
    /// E): the card's photo did not decode within its bound, and the
    /// contact's previous photo, not a local choice, went too.
    CardPhotoNotUsedRemoved => "The card's photo could not be used, so the contact no longer has a photo.",
    /// CARD CONFIRMATION ROW's accessible description while its Accept's
    /// snackbar is open, never shown as text (contact-cards design
    /// 5.4.2, #416): read after `CardAccepted` or `CardUpdated`.
    CardUndoHint => "You can undo this change. Undo comes after all the messages in this conversation.",
    /// SNACKBAR, with Undo, after an Accept that created a contact.
    ConfirmContactSaved => "Contact saved",
    /// SNACKBAR, with Undo, after an Accept that updated a contact.
    ConfirmContactUpdated => "Contact updated",
    /// SNACKBAR, with Undo, after a Decline: the proposal is gone from
    /// the session unless the person takes it back.
    ConfirmCardDeclined => "Card declined",
    /// SNACKBAR, with Undo, after Delete contact (contact-cards design
    /// section 6.3): the contact and its routes are gone unless the
    /// person takes it back.
    ConfirmContactDeleted => "Contact deleted",
    /// SNACKBAR, with Undo, after a contact's Remove photo (section
    /// 6.3).
    ConfirmPhotoRemoved => "Photo removed",
    /// IDENTITY KEY (design/2026-10-24-identity-key.md section 10): §4.1 heading
    KeyStateTitle => "This identity's key cannot be used",
    /// IDENTITY KEY (design/2026-10-24-identity-key.md section 10): Android, invalidated or gone; must not claim a cause the client cannot know
    KeyLostDevice => "This phone no longer allows InterWeave to use this identity's key.",
    /// IDENTITY KEY (design/2026-10-24-identity-key.md section 10): a downgrade; must say it is refused on purpose, not broken
    KeyBelowDevice => "This identity's key has weaker protection than this phone requires, so InterWeave does not use it.",
    /// IDENTITY KEY (design/2026-10-24-identity-key.md section 10): desktop, a sealed record
    KeyOtherDevice => "This identity's key was saved on another device and works only there, not on this computer.",
    /// IDENTITY KEY (design/2026-10-24-identity-key.md section 10): names the one way the key may come back, an update, and says only that a newer version *may* read it (§3: the client cannot know); `KeyNoNewKey` follows it
    KeyNewerVersion => "This version of InterWeave cannot use this identity's key, because the key file has a format this version does not know. A newer version may be able to use it. To find out, update InterWeave.",
    /// IDENTITY KEY (design/2026-10-24-identity-key.md section 10): every damaged or foreign record
    KeyDamaged => "This identity's key file is not valid, so the key cannot be used.",
    /// IDENTITY KEY (design/2026-10-24-identity-key.md section 10): a platform error; must suggest trying again, not a loss
    KeyNotNow => "InterWeave could not use this identity's key. The problem may be temporary. Try again.",
    /// IDENTITY KEY (design/2026-10-24-identity-key.md section 10): a lost file (§7); must not suggest the person deleted it
    KeyMissing => "This identity's key is missing from this device.",
    /// IDENTITY KEY (design/2026-10-24-identity-key.md section 10): after every reason; must say what is blocked and what is not
    KeyCannotShare => "You can still send and receive messages, but you cannot share this card.",
    /// IDENTITY KEY (design/2026-10-24-identity-key.md section 10): §3,
    /// §4.1, in `KeyCannotShare`'s place while the identity is off; says
    /// it cannot send or receive because it is off, and that the card
    /// cannot be shared because of the key; names no time when the key
    /// works again, and does not name Turn on
    KeyCannotShareOff => "This identity is off, so it cannot send or receive messages. You cannot share this card because this identity's key cannot be used.",
    /// IDENTITY KEY (design/2026-10-24-identity-key.md section 10): §3,
    /// §4.1, after `KeyCannotShare`, for every kind but `KeyNotNow` and
    /// `KeyDirUnsafe`; says no new key can be made for this identity, so
    /// the person does not look for one (ADR-0067 decision 5); never in
    /// the share sheet (§4.3)
    KeyNoNewKey => "InterWeave cannot give this identity a new key.",
    /// IDENTITY KEY (design/2026-10-24-identity-key.md section 10): §4.2 row line
    KeyStateRow => "Key cannot be used",
    /// IDENTITY KEY (design/2026-10-24-identity-key.md section 10): §4.3 sheet
    KeyCannotShareHere => "You cannot share your card without this identity's key.",
    /// IDENTITY KEY (design/2026-10-24-identity-key.md section 10): §4.3 primary
    KeyOpenCard => "Open your card",
    /// IDENTITY KEY (design/2026-10-24-identity-key.md section 10): §3 "not protected"; must say why it is refused, and not suggest fixing the file
    KeyExposed => "Other users of this device may be able to read or change this identity's key file. To be safe, InterWeave does not use this key.",
    /// IDENTITY KEY (design/2026-10-24-identity-key.md section 10): §3, desktop only; must be true for a symbolic link, a folder owned by another user account, and a file where the folder should be; must say what to make of it, since the client never changes what it does not own
    KeyDirUnsafe => "This identity's key must be kept in a regular folder that your user account owns and that gives no permissions at all to any group or any other user. The location shown is not a folder like that, so InterWeave does not use any key kept there. Make the location shown a regular folder that your user account owns and that gives no permissions at all to any group or any other user, then choose Try again.",
    /// IDENTITY KEY (design/2026-10-24-identity-key.md section 10): §4.1 and §4.3, desktop only, the line under `KeyDirUnsafe` wherever it shows; a label and the path, '{path}' last so no punctuation touches it
    KeyDirUnsafePath => "Folder location: {path}",
    /// IDENTITY KEY (design/2026-10-24-identity-key.md section 10): §6
    KeyNotNowAgain => "InterWeave still could not use this identity's key.",
    /// IDENTITY KEY (design/2026-10-24-identity-key.md section 10): §5.1 action; names the result, a new identity, not a new key
    KeyReplace => "Replace with a new identity",
    /// IDENTITY KEY (section 10): §5.2 title
    KeyReplaceTitle => "Replace {identity} with a new identity?",
    /// IDENTITY KEY (section 10): §5.2, every case; never "key change", never that contacts cannot see the new identity before a share; nothing of messages sent to {identity}, which each case's own line says (a first identity turned on again receives them)
    KeyReplaceBody => "InterWeave makes a new identity with this card's name and photo. To your contacts, the new identity is a different identity from {identity}, and they get the new identity's card only when you share that card with them.",
    /// IDENTITY KEY (section 10): §5.2, every case, after `KeyReplaceBody`
    KeyReplaceCarries => "The new identity trusts the people that {identity} trusts and gets a copy of the contacts of {identity}. Nothing is sent to these people.",
    /// IDENTITY KEY (section 10): §5.2, an added identity, before identities §7's Remove list
    KeyReplaceRemoves => "{identity} is then removed:",
    /// IDENTITY KEY (section 10): §5.2, an added identity, after the Remove list
    KeyReplaceKeepsList => "Only one thing of {identity} stays: a list of the conversations where you shared its card or tried to share it, so that you can share the new card with the same people. The list holds no messages.",
    /// IDENTITY KEY (section 10): §5.2, the first identity, in place of the Remove list; says what stays (to read) and that sending and receiving stop while it is off; names nothing as lost for good, and does not name Turn on
    KeyReplaceTurnsOff => "{identity} is then turned off. You can still read its conversations and contacts. While {identity} is off, it cannot send or receive messages.",
    /// IDENTITY KEY (section 10): §5.2, the first identity already off as the dialog opens, in `KeyReplaceTurnsOff`'s place; says it stays off, not that the replacement turns it off, then what stays and what stops while it is off; names nothing as lost for good, and does not name Turn on
    KeyReplaceStaysOff => "{identity} stays turned off. You can still read its conversations and contacts. While {identity} is off, it cannot send or receive messages.",
    /// IDENTITY KEY (section 10): §5.2 and §5.3's Finish dialog, only past the list's bound, `{left}` 1
    KeyReplaceListOverOne => "InterWeave then shows a list of the conversations in which to share the new card. The list can show at most {limit} conversations. It shows the {limit} conversations where you most recently shared or tried to share the card of {identity}, and not the other {left} conversation.",
    /// IDENTITY KEY (section 10): the same, `{left}` any other count
    KeyReplaceListOver => "InterWeave then shows a list of the conversations in which to share the new card. The list can show at most {limit} conversations. It shows the {limit} conversations where you most recently shared or tried to share the card of {identity}, and not the other {left} conversations.",
    /// IDENTITY KEY (section 10): §5.2, "possibly a newer version's"
    KeyReplaceOldNewer => "A newer version of InterWeave may be able to use this identity's key. To try to keep this identity, update InterWeave first.",
    /// IDENTITY KEY (section 10): §5.2, only with own-card rows not yet Accepted by remote transport; promises no cancellation the client cannot make
    KeyReplacePending => "In some conversations, this identity's card has not reached the contact yet. If InterWeave has not sent the card yet, replacing the identity cancels it. If InterWeave has already sent the card, it cannot be canceled, and the contact may still receive it.",
    /// IDENTITY KEY (section 10): §5.2 confirm
    KeyReplaceConfirm => "Replace",
    /// IDENTITY KEY (section 10): §5.2, the first identity only, with `channels.desired` naming a channel; the settings join them for no identity while it is off, an identity holds one only by its own Join; names no channel
    KeyReplaceDesired => "This device's settings automatically join some channels as this identity. After the replacement, while this identity is off, the settings do not join these channels as any of your identities. You can join them yourself as the new identity.",
    /// IDENTITY KEY (section 10): §5.3, the block while the step or a settle runs
    KeyReplacing => "Replacing {identity}…",
    /// IDENTITY KEY (section 10): §5.4, the new identity's page, that session only; names both identities, each as `IdentityNameTwin` where the names are the same, and {new} once
    KeyReplaced => "{new} has replaced {old}. Your contacts get the new card only when you share it with them.",
    /// IDENTITY KEY (section 10): §5.4, the first identity's page after it was replaced, off or turned on again, while the record names it
    KeyReplacedBy => "{new} has replaced this identity.",
    /// IDENTITY KEY (section 10): §5.4, a finished replacement of the first identity whose new identity the list lacks, the record kept after a settle, the block's last line under the actions; says the replacement happened, nothing failed and no second new identity is made. ux-designer's proposal; the wording waits on language-culture (REQUEST 01a24213)
    // PLACEHOLDER (en)
    KeyReplacedByUnknown => "{new} has replaced this identity. InterWeave could not check whether {new} is still on this device. Choose Replace with a new identity to check again. Checking again does not make a second new identity.",
    /// IDENTITY KEY (section 10): §5.4, step 1 failed and no record left; never while a record is kept
    KeyReplaceFailed => "InterWeave could not make the new identity. {identity} has not changed. Choose Replace with a new identity to try again.",
    /// IDENTITY KEY (section 10): §5.4, "Refused before step 1", the Replace form: a Replace refused before step 1 or a settle starts, in `error` under the actions; one whole text per action, as `IdentityChangeFailed`; no cause and no next step
    KeyReplaceRefused => "Could not replace {identity}. Nothing was changed.",
    /// IDENTITY KEY (section 10): §5.4, "Refused before step 1", the Finish replacing form; must not suggest the new identity made earlier was undone
    KeyReplaceRefusedFinish => "Could not finish replacing {identity}. Nothing was changed.",
    /// IDENTITY KEY (section 10): §5.3, the old identity's page after a stop between steps 1 and 5
    KeyReplaceUnfinished => "{new} was made to replace this identity, but the replacement did not finish.",
    /// IDENTITY KEY (section 10): §5.3, under `KeyReplaceUnfinished` at the trust overlay's row bound, an identity other than the two with its own set trusting someone
    KeyReplaceTrustFull => "InterWeave stopped before {new} trusted all the people that this identity trusts, because this device cannot hold more trusted people. To make room, choose one of your other identities, not {new}, and stop trusting someone as that identity. Then choose Finish replacing.",
    /// IDENTITY KEY (section 10): §5.3, after `KeyReplaceTrustFull`, only where the node has an added identity other than the two
    KeyReplaceTrustFullRemove => "Or, to make room, remove one of your other identities that you added and no longer use, but not {new}.",
    /// IDENTITY KEY (section 10): §5.3, in `KeyReplaceTrustFull`'s place where no other identity trusts anyone
    KeyReplaceTrustFullOutside => "InterWeave stopped before {new} trusted all the people that this identity trusts, because this device cannot hold more trusted people. This identity and {new} are the two identities in this replacement. None of your other identities trusts anyone. This device is full because of trust that was set on it outside this app.",
    /// IDENTITY KEY (section 10): §5.3, in `KeyReplaceTrustFull`'s place where the first identity has no own set and shows trusted peers
    KeyReplaceTrustFullInherited => "InterWeave stopped before {new} trusted all the people that this identity trusts, because this device cannot hold more trusted people. This device is full because of trust that was set on it outside this app.",
    /// IDENTITY KEY (section 10): §5.3 action in place of Replace, and the confirm of its dialog over the list's bound
    KeyReplaceFinish => "Finish replacing",
    /// IDENTITY KEY (section 10): §5.3, the title of Finish replacing's dialog over the list's bound
    KeyReplaceFinishTitle => "Finish replacing {identity}?",
    /// IDENTITY KEY (section 10): §5.4, a replaces record kept after a settle; says nothing failed
    KeyReplaceUnknown => "InterWeave could not check whether the new identity was made. {identity} has not changed. Choose Replace with a new identity to check again. Checking again does not make a second new identity. If the check finds that the new identity was made, you can then finish replacing {identity} with it.",
    /// IDENTITY KEY (section 10): §5.3, the old identity's page, the new identity's key missing
    KeyReplaceNewKeyMissing => "{new} was made to replace this identity, but the key of {new} is missing, so the replacement cannot finish. Remove {new}, then replace this identity again.",
    /// IDENTITY KEY (section 10): §5.3 action in place of Finish replacing; opens the new identity's page, switches nothing
    KeyReplaceOpenNew => "Open {new}",
    /// IDENTITY KEY (section 10): §5.3, the new identity's page in that case, in place of `KeyNoNewKey`
    KeyReplaceNewRemove => "This identity was made to replace {old}, but the key of this identity is missing, so the replacement cannot finish. Remove this identity, then replace {old} again.",
    /// IDENTITY KEY (section 10): §5.3, the new identity's page while a record that names it is kept with `KeyReplaceUnknown` on {old}'s page, in place of `KeyNoNewKey` (for "temporarily unusable", before Try again); says nothing failed, points to Replace on {old}, never to this identity's Remove, and names no time
    KeyReplaceNewUnknown => "This identity is meant to replace {old}, but InterWeave could not check whether this identity was made. To check again, open {old} and choose Replace with a new identity. This identity cannot be replaced.",
    /// IDENTITY KEY (section 10): §5.1, in Replace's place on a page whose card has no name, only where Replace would otherwise be offered and Save is allowed (j258); says a saved name is what brings Replace, names the card's name as the thing to save, promises no new key and names no time
    KeyReplaceNeedsName => "To replace this identity with a new identity, first save a name for this card.",
    /// IDENTITY KEY (section 10): §5.4 list heading; says the card to share is the new identity's
    KeyShareAgainTitle => "Share your new card in these conversations",
    /// IDENTITY KEY (section 10): §5.4, closes the share-again list
    KeyShareAgainDone => "Done",
    /// A conversation's action: send this identity's own card to the
    /// counterparty. Offered in a direct conversation only, never sent
    /// on its own.
    ShareCard => "Share a card",
    /// The identity and contact pages: the label beside an identity key's
    /// fingerprint, 16 lowercase hex characters.
    Fingerprint => "Key fingerprint",
    /// CARD PROPOSAL: the card carries a photo, which is not decoded or
    /// shown before Accept (design/2026-10-21-contact-cards.md section 5.4).
    // PLACEHOLDER (en)
    CardIncludesPhoto => "This card has a photo. You see it after you accept.",
    /// CARD PROPOSAL, in small type: an unanswered card does not outlive
    /// the session (RETENTION.md).
    // PLACEHOLDER (en)
    CardGoesAtClose => "If you do not accept this card, it is removed when InterWeave stops.",
    /// CARD PROPOSAL: Accept's label when it makes a contact beside one of
    /// the same name on another `PeerId`, or one on the same device.
    // PLACEHOLDER (en)
    AcceptAsNew => "Accept as a new contact",
    /// CARD PROPOSAL: Accept's label when it updates the contact holding
    /// the card's route.
    // PLACEHOLDER (en)
    UpdateContact => "Update contact",
    /// CARD PROPOSAL, case S: the card changes nothing of the contact
    /// holding its route, `{contact}`; Close stands in place of Accept
    /// and Decline (design/2026-10-21-contact-cards.md section 5.4.1).
    // PLACEHOLDER (en)
    CardSame => "This card matches your contact {contact}.",
    /// CARD PROPOSAL: when the card came, `{date}` its calendar date and
    /// `{time}` its clock time.
    // PLACEHOLDER (en)
    CardReceivedAt => "Card received {date} at {time}",
    /// The Chats menu item and the page listing this identity's contacts.
    // PLACEHOLDER (en)
    ContactsTitle => "Contacts",
    /// Contacts, with none.
    // PLACEHOLDER (en)
    ContactsEmpty => "You have no contacts yet. Someone becomes a contact when you accept a card they share.",
    /// A contact's page: the name came from the counterparty's card;
    /// `{date}` the day it was accepted.
    // PLACEHOLDER (en)
    ContactNameFromCard => "Name from their card, {date}",
    /// A contact's page: the person wrote the name; `{date}` when.
    // PLACEHOLDER (en)
    ContactNameTyped => "Name you entered, {date}",
    /// A contact's page: the photo came from the counterparty's card;
    /// `{date}` the day it was accepted.
    // PLACEHOLDER (en)
    ContactPhotoFromCard => "Photo from their card, {date}",
    /// A contact's page: the person removed the photo; a later card's
    /// photo does not replace it. `{date}` when. Final English
    /// (language-culture, 2026-12-18; contact-cards section 10).
    ContactPhotoRemoved => "You removed the photo on {date}. If this contact shares a card with a photo later, that photo is not added.",
    /// A contact's page: the person chose the photo; `{date}` when.
    // PLACEHOLDER (en)
    ContactPhotoChosen => "Photo you chose, {date}",
    /// A contact's page, under a route: another contact of this identity
    /// on the same `PeerId`; `{name}` that contact.
    // PLACEHOLDER (en)
    ContactSharesDevice => "Same device as your contact {name}",
    /// A contact's page, once, when a route shares its device.
    // PLACEHOLDER (en)
    ContactSharesDeviceNote => "One device can hold several identities, so these contacts may be one person. InterWeave does not combine them.",
    /// A contact's page: delete the contact and its routes.
    // PLACEHOLDER (en)
    DeleteContact => "Delete contact",
    /// A contact's page: its app bar's overflow button, its accessible
    /// name (contact-cards design section 6.3), told apart from
    /// `AppOptions`, `MoreOptions` and `IdentityOptions` as identities
    /// section 6.2 tells those apart.
    ContactOptions => "Contact options",
    /// A contact's page, a route row's one visible button: opens that
    /// route's direct conversation, an empty one when nothing of it is
    /// held (contact-cards design section 6.3).
    // PLACEHOLDER (en)
    OpenConversation => "Open conversation",
    /// A route row's menu button, its accessible name: `{routetitle}` the
    /// row's own text (the short `PeerId` and the route label), never the
    /// conversation's title, which two routes of one contact can share
    /// (identities design section 10).
    // PLACEHOLDER (en)
    RouteMenu => "Options for {routetitle}",
    /// The route menu's item that takes the route from its contact,
    /// offered only while the contact holds two or more routes (section
    /// 10).
    // PLACEHOLDER (en)
    RemoveRoute => "Remove from this contact",
    /// A route row's trust in words, from its `PeerId`'s trust alone,
    /// with one identity held (contact-cards design section 6.3).
    // PLACEHOLDER (en)
    ContactRouteTrusted => "Trusted",
    /// The same, its `PeerId` not trusted.
    // PLACEHOLDER (en)
    ContactRouteNotTrusted => "Not trusted",
    /// [`UiText::ContactRouteTrusted`] with two or more identities held:
    /// `{identity}` the identity in front (identities design section 13).
    // PLACEHOLDER (en)
    ContactRouteTrustedAs => "Trusted by {identity}",
    /// [`UiText::ContactRouteNotTrusted`] with two or more identities held.
    // PLACEHOLDER (en)
    ContactRouteNotTrustedAs => "Not trusted by {identity}",
    /// A contact page, above the first route row, while the trust set is
    /// unread (identities design section 5.1): why no route shows its
    /// trust; no Try again. Language-culture-en's final English
    /// (19e9426a3, identities section 13's new keys).
    ContactTrustUnread => "The list of trusted peers could not be read, so this page does not show whether the PeerId of each route is trusted.",
    /// [`UiText::ContactTrustUnread`] with two or more identities held:
    /// `{identity}` the identity in front. Language-culture-en's final
    /// English (19e9426a3).
    ContactTrustUnreadAs => "The list of peers that {identity} trusts could not be read, so this page does not show whether {identity} trusts the PeerId of each route.",
    /// SNACKBAR, with Undo, after Remove from this contact: says nothing
    /// about trust, so it stays true whatever the trust list holds;
    /// `{contact}` the contact the route left (identities design section
    /// 10).
    // PLACEHOLDER (en)
    ConfirmRouteRemoved => "Conversation removed from {contact}",
    /// The same snackbar when, as Remove ran, the identity's trust list
    /// was read, held `{peer}` and no trust change of it was unfinished,
    /// with one identity held. One whole template, never a clause added
    /// to another
    /// (`removes_snackbar_says_still_trusted_only_on_a_read_list_holding_the_peer_with_no_change_unfinished`).
    // PLACEHOLDER (en)
    ConfirmRouteRemovedTrusted => "Conversation removed from {contact}. You still trust {peer}.",
    /// [`UiText::ConfirmRouteRemovedTrusted`] with two or more identities
    /// held: `{identity}` the identity in front.
    // PLACEHOLDER (en)
    ConfirmRouteRemovedTrustedAs => "Conversation removed from {contact}. {identity} still trusts {peer}.",
    /// The route menu's first item: move this one route to another
    /// contact of the identity (contact-cards design section 6.3,
    /// identities design section 10).
    // PLACEHOLDER (en)
    MoveRoute => "Move to another contact",
    /// Move's picker, its title: what the person picks a contact for
    /// (contact-cards design section 10).
    // PLACEHOLDER (en)
    MoveRoutePickerTitle => "Choose a contact for this conversation",
    /// Move's picker, under its title and above the rows, when a contact
    /// was left out for holding a route of this `PeerId` (identities
    /// design section 10).
    // PLACEHOLDER (en)
    MoveRouteNoneSameDevice => "Contacts that already have a conversation with this conversation's device are not listed. A contact can have only one conversation with each device.",
    /// Move's confirmation, with one identity held: `{name}` the contact
    /// the route is under, `{other}` the chosen one, `{peer}` the route's
    /// short `PeerId`; says one conversation moves and trust does not
    /// follow (contact-cards design section 10).
    // PLACEHOLDER (en)
    MoveRouteConfirm => "Move this conversation from {name} to {other}? Moving does not change whether you trust {peer}.",
    /// [`UiText::MoveRouteConfirm`] with two or more identities held:
    /// `{identity}` the identity in front (identities design section 13).
    // PLACEHOLDER (en)
    MoveRouteConfirmAs => "Move this conversation from {name} to {other}? Moving does not change whether {identity} trusts {peer}.",
    /// Added to Move's confirmation when the route is all `{name}` has:
    /// moving it deletes the contact.
    // PLACEHOLDER (en)
    MoveRouteLast => "{name} has no other conversations, so moving this one deletes the contact {name}.",
    /// Move's confirmation, its primary button.
    // PLACEHOLDER (en)
    Move => "Move",
    /// SNACKBAR, with Undo, after a Move: `{other}` the contact the route
    /// moved to.
    // PLACEHOLDER (en)
    ConfirmRouteMoved => "Conversation moved to {other}",
    /// SNACKBAR, with no Undo, when Move was pressed and what its
    /// confirmation said no longer held: nothing moved, and the text
    /// names neither contact (identities design section 13).
    // PLACEHOLDER (en)
    MoveRouteNotMoved => "Could not move this conversation, because your contacts changed while you were choosing.",
    /// A contact's row, with two or more routes: `{n}` their number
    /// (contact-cards design section 10).
    // PLACEHOLDER (en)
    ContactRoutes => "{n} conversations",
    /// A contact's page and the own card: remove the photo.
    // PLACEHOLDER (en)
    RemovePhoto => "Remove photo",
    /// The own card's editor: Back with unsaved changes asks this
    /// (contact-cards design 5.2).
    CardDiscardChanges => "Close without saving your changes?",
    /// Its action that stays in the editor, focused when it opens.
    KeepEditing => "Continue editing",
    /// Its action that leaves the editor without saving.
    DiscardChanges => "Close without saving",
    /// The own card's editor, under the circle with no photo: choose one
    /// (contact-cards design 5.2).
    AddPhoto => "Add a photo",
    /// The own card's editor, under the circle with a photo.
    ChangePhoto => "Change photo",
    /// The own card's editor, under the circle: the chosen image could not
    /// be read or prepared, and the card stays as it was.
    PhotoUnusable => "This photo cannot be used. Choose another one.",
    /// The editor's photo circle, accessible label, with a photo.
    CardPhotoLabel => "Photo for this card",
    /// The same, with no photo.
    CardPhotoNone => "No photo for this card",
    /// The same, while the chosen photo is being prepared (design 5.2 as
    /// #443 proposes it): the photo is not ready yet.
    CardPhotoPreparing => "Preparing the photo…",
    /// Announced once in the editor when a chosen photo has been
    /// prepared: never that it is saved or sent (design 5.2, #443).
    PhotoAdded => "Photo ready",
    /// The own card's Save while it runs, its accessible name: the save is
    /// under way, never that it is done (contact-cards design 5.2, "While
    /// Save runs").
    CardSaving => "Saving your changes",
    /// The line above the own card's Save after a Save that wrote nothing,
    /// whatever the store's cause, or whose write did not start within
    /// 5 s; and in place of the two photo lines once the photo changes
    /// (design 5.2, "The line above Save"). Names no cause.
    CardNotSaved => "Your changes were not saved. They are still on this page. Choose Save to try again.",
    /// The line above Save after a Save whose new photo could not be
    /// prepared: nothing saved, the photo the cause, and both ways on
    /// (design 5.2).
    CardNotSavedPhoto => "Your changes were not saved, because the new photo cannot be used. Choose another photo, or choose Save to save your card without the new photo.",
    /// The line above Save after a Save whose photo was not ready within
    /// 30 seconds: still being prepared, never that it cannot be used
    /// (design 5.2).
    CardNotSavedPhotoSlow => "Your changes were not saved, because the new photo is still being prepared. When the photo is ready, choose Save.",
    /// A contact's page and the own card: save the edit.
    // PLACEHOLDER (en)
    Save => "Save",
    /// The Chats menu item and the page editing this identity's own card.
    // PLACEHOLDER (en)
    OwnCardTitle => "Your card",
    /// The own card: the name field.
    // PLACEHOLDER (en)
    CardName => "Name",
    /// The own card: the surname field, optional.
    // PLACEHOLDER (en)
    CardSurname => "Family name (optional)",
    /// The own card: a card already shared does not change.
    // PLACEHOLDER (en)
    CardSharedStays => "People who already have this card still see it as it was. To show them your changes, share the card with them again.",
    /// One's own card row (contact-cards design 5.5): the line under the
    /// card as it was sent, and what the row's label opens with. Read
    /// beside every status, Sending and Not sent too, so it claims no
    /// sending.
    CardSentLabel => "Your contact card",
    /// One's own card row, its spoken label: a sentence after the name
    /// when the card as sent carried a photo; the photo itself is not
    /// described (contact-cards design 5.5). A whole sentence, its own
    /// period included.
    CardSentPhoto => "The card includes your photo.",
    /// The own card: the photo is set with the command-line client while
    /// the graphical clients cannot choose one.
    // PLACEHOLDER (en)
    CardPhotoElsewhere => "To add or change the photo, use the command-line client: interweave-human card set --photo.",
    /// A name field's error: empty.
    // PLACEHOLDER (en)
    CardNameNeeded => "Enter a name.",
    /// A name field's error: over 64 characters.
    // PLACEHOLDER (en)
    CardNameTooLong => "Use 64 characters or fewer.",
    /// A name field's error: a control, format or separator character.
    // PLACEHOLDER (en)
    CardNameBadCharacters => "Remove line breaks and invisible characters.",
    /// The share sheet's title; `{title}` the conversation's.
    // PLACEHOLDER (en)
    ShareCardTitle => "Share your card with {title}",
    /// The share sheet: the heading over what goes.
    // PLACEHOLDER (en)
    ShareCardPreview => "What {title} will see",
    /// The share sheet, while its primary sends the card with its photo:
    /// a card cannot be taken back.
    // PLACEHOLDER (en)
    ShareCardNote => "They will see this name and photo, and they can save them. You cannot remove a card from their device after it arrives.",
    /// The same note when no photo goes: the card has none, or the
    /// primary is Share without the photo.
    ShareCardNoteNoPhoto => "They will see this name, and they can save it. You cannot remove a card from their device after it arrives.",
    /// The share sheet's primary.
    // PLACEHOLDER (en)
    ShareCardAction => "Share",
    /// The share sheet when the card has no name yet.
    // PLACEHOLDER (en)
    ShareCardNoName => "Your card has no name yet. Add your name, then share the card.",
    /// The share sheet's primary when the card has no name yet: opens
    /// the identity's card page.
    // PLACEHOLDER (en)
    CreateCard => "Add your name",
    /// The share sheet, under the preview, when the card with its photo
    /// is over the profile's payload limit.
    // PLACEHOLDER (en)
    ShareCardNoPhoto => "The photo is too large to send in this conversation.",
    /// The share sheet's primary in that case.
    // PLACEHOLDER (en)
    ShareCardWithoutPhoto => "Share without the photo",
    /// The share sheet when not even the card without its photo fits:
    /// no primary is offered.
    // PLACEHOLDER (en)
    ShareCardTooLarge => "This card is too large to send in this conversation.",
    /// Share's accessible name, or Share without the photo's, while its
    /// progress indicator shows: the share is under way, never that it is
    /// done (contact-cards design 5.3, "While Share runs").
    ShareCardSending => "Sharing your card",
    /// The line above the share sheet's actions after a Share that made
    /// no row, whatever the cause, while the sheet shows the form Share
    /// was chosen in (design 5.3). Names no cause.
    ShareCardNotSent => "Your card was not sent.",
    /// In `ShareCardNotSent`'s place when the sheet's form changed after
    /// the Share that sent nothing: the primary changed or is gone, the
    /// preview lost its photo, or another state replaced the preview
    /// (design 5.3).
    ShareCardNotSentChanged => "Your card was not sent. What you can share in this conversation has changed.",
    /// The share sheet, under the name, when the card's photo goes too:
    /// never beside `ShareCardNoPhoto`, whose preview shows the initials
    /// (ui-slint's `every_share_sheet_form_draws_its_controls_and_opens_its_focus`).
    // PLACEHOLDER (en)
    ShareCardWithPhoto => "With your photo",
    /// The offer an empty direct conversation shows over its Share a
    /// card (design/2026-10-21-contact-cards.md section 5.3); `{title}`
    /// the conversation's.
    // PLACEHOLDER (en)
    ShareCardOffer => "Let {title} see your name instead of a PeerId.",
    /// Details: when this identity's card was last shared here, as
    /// stored (`card_shared_at`, told by the start and by each Accepted
    /// since); `{date}` the day.
    // PLACEHOLDER (en)
    DetailsCardShared => "You shared your card here on {date}.",
    /// Details: no card shared here.
    // PLACEHOLDER (en)
    DetailsNoCard => "You have not shared your card here.",
    /// PEERS BY ADDRESS (ADR-0062; design/2026-10-22-add-a-peer.md
    /// §9, every value below language-culture-en's except where marked):
    /// the Chats menu item, the page's title and the no-reach notice's
    /// action.
    PeersTitle => "Peers",
    /// Peers and Connect: opens the add page.
    AddAddress => "Add an address",
    /// Peers and Connect: opens the show page.
    ShowMyAddress => "Show my address",
    /// The back arrow's accessible label on the add page, on Show and
    /// on the identity screens' app bar: one text for every arrow that
    /// does what Back does. The add page and Show each leave for
    /// whichever of Peers or Connect opened them, and the label never
    /// names conversations. Named for the add page, as the design
    /// names it.
    AddClose => "Back",
    /// Under Peers' two actions: an address is not trust.
    PeersNoTrust => "An address lets this device reach a peer. Adding an address does not mean that you trust the peer. Trust is a separate step.",
    /// In `PeersNoTrust`'s place while the trust list is unread or not
    /// confirmed, with or without Try again: no row's trust is claimed.
    PeersTrustUnread => "The list of trusted peers could not be read, so this page does not show whether each peer is trusted.",
    /// A row's state: its peer is trusted, so this device dials it --
    /// never that the peer is reachable.
    PeerStateTrusted => "Trusted: this device tries to connect to this address",
    /// A row's state: its peer is not trusted.
    PeerStateNeedsTrust => "Not trusted: this device does not connect to this address",
    /// A row's state: its peer is this device, whatever trust says.
    PeerStateThisDevice => "Own address: this address belongs to this device and cannot be used to reach another device",
    /// A row's state: the configuration turns the list off.
    PeerStateProviderOff => "Not used: this device's configuration turns this list off",
    /// A row's origin: the device's configuration.
    PeerFromConfig => "From this device's configuration",
    /// A row's menu, its accessible name; `{peer}` the short `PeerId`.
    PeerMenu => "Options for {peer}",
    /// A row's menu item.
    CopyAddress => "Copy address",
    /// An added row's menu item.
    RemoveAddress => "Remove",
    /// An added row's menu item in Remove's place while any change of the
    /// address list awaits its answer, the row's own Remove included
    /// (add-a-peer §5.2, §9): Remove cannot be used yet and why, the wait
    /// ending by itself; claims no outcome.
    RemoveWaiting => "Remove (can be used when the change in progress ends)",
    /// Peers' snackbar Undo or Try again's accessible name, never drawn,
    /// while the change its own press sent awaits its answer, through
    /// the read back a lost answer starts (add-a-peer §5.2, §9,
    /// `SnackHold::UnderWay`): `{action}` its visible label, first; says
    /// the change is under way and claims no outcome. language-culture's
    /// English (881818942).
    SnackActionUnderWay => "{action} (in progress)",
    /// The same while any other change of the address list holds it
    /// (`SnackHold::WaitingOther`): it cannot be used yet, a change is
    /// why, and the wait ends by itself; claims no outcome.
    SnackActionWaitingOther => "{action} (cannot be used until another change to the list of addresses ends)",
    /// A configuration row's menu, in place of Remove.
    PeerConfigNotRemovable => "Set in this device's configuration, so it cannot be removed here.",
    /// Peers with no address.
    PeersEmpty => "No addresses yet. Add the address of someone you want to reach, or show yours so they can add you.",
    /// Under Add an address at the bound; `{max}` the bound.
    PeersLimit => "This device can hold at most {max} addresses. Remove one to add another.",
    /// Under Add an address when the configuration turns the list off.
    PeersListOff => "This device's configuration turns the list of addresses off.",
    /// The snackbar after removing a row whose list is off: no Undo.
    ConfirmAddressRemovedFinal => "Address removed. It cannot be added again while this device's configuration turns the list off.",
    /// The snackbar after a removal, with Undo.
    ConfirmAddressRemoved => "Address removed",
    /// The same, when the removed address's peer is still trusted.
    ConfirmAddressRemovedTrusted => "Address removed. You still trust this peer.",
    /// The snackbar after a failed Undo, with Try again.
    UndoFailed => "The address could not be added back. It is still removed.",
    /// The add page's field.
    AddressField => "Address",
    /// Under the field.
    AddressHelp => "An address starts like /ip4/192.168.1.20/tcp/4001/p2p/ and ends with a PeerId. Ask the other person to show theirs.",
    /// Android: opens the scanner.
    ScanCode => "Scan a code",
    /// Desktop: opens a file dialog for an image with a code.
    OpenCodeImage => "Open an image…",
    /// Desktop: reads an image with a code from the clipboard.
    PasteCodeImage => "Paste an image",
    /// The add page's primary.
    AddAction => "Add",
    /// Add's label, and its one announcement, while the page's add awaits
    /// its answer: says it is under way, claims no outcome.
    // PLACEHOLDER (en)
    AddWaiting => "Adding…",
    /// Under Add, in its own line before any note, while another change
    /// of the address list awaits its answer with the add page open
    /// (add-a-peer §5.2, §9): Add cannot be used yet and why, the wait
    /// ending by itself, nothing for the person to do; claims no outcome.
    // PLACEHOLDER (en)
    AddWaitingOther => "A change to the list of addresses is in progress. Add can be used when that change ends. You do not need to do anything.",
    /// Under the field: the add stored nothing. `{line}` the line,
    /// `{reason}` one Refused* value.
    AddRefused => "Not added: {line}. {reason}",
    /// The refusal's first drawn text, above the refused line, when it
    /// names one, and the reason; with no line, it and the reason read
    /// together are the label.
    AddRefusedLead => "Not added:",
    /// A refusal: the grammar.
    RefusedGrammar => "This is not an InterWeave address.",
    /// A refusal: a special-use address.
    RefusedSpecialUse => "This address cannot be reached from another device.",
    /// A refusal: a line naming this device's own `PeerId`, refused
    /// before sending, and the runtime's `own_peer`.
    RefusedOwnAddress => "This is this device's own address, so it cannot be used to reach another device. Add the other person's address instead.",
    /// A refusal: a DNS name in a scanned code.
    RefusedDnsFromScan => "This address uses a name instead of numbers, and a scanned code cannot add such an address. If you know that the address is correct, type it in the field.",
    /// A refusal: a code over its bound; `{max}` the code's bound.
    RefusedTooMany => "This code has more than {max} addresses.",
    /// A refusal: the device's bound, naming the line past it; `{max}`
    /// that bound.
    // PLACEHOLDER (en)
    RefusedLimit => "This device can hold at most {max} addresses. With this address, it would hold more than {max}. Nothing was added.",
    /// A refusal: the list is off.
    RefusedListOff => "This device's configuration turns the list of addresses off, so no address can be added.",
    /// Step one's result, one line; `{peer}` the short `PeerId`.
    AddedLineOne => "Added 1 address for {peer}.",
    /// Step one's result, `{n}` lines.
    AddedLineOther => "Added {n} addresses for {peer}.",
    /// Step one's result: the one line was already there.
    AddedUnchangedOne => "Nothing was added. This device already has this address.",
    /// Step one's result: every line was already there.
    AddedUnchangedOther => "Nothing was added. This device already has these addresses.",
    /// Step two's block title; `{peer}` the short `PeerId`.
    TrustStepTitle => "Do you trust {peer}?",
    /// Step two's block body.
    TrustStepBody => "InterWeave connects to this address only after you trust this PeerId. Trust lets this peer exchange messages with you. Before you choose Trust, compare this PeerId with the one on the other person's screen.",
    /// Step two: both ways.
    TrustStepBoth => "The other person also has to add your address and trust you. Each device connects only to peers that it trusts, so nothing connects until both of you have done this.",
    /// Step two's Trust, and a row's.
    TrustThisPeer => "Trust",
    /// Step two's Not now, and Connect's.
    NotNow => "Not now",
    /// A block's state once trusted.
    TrustStepDone => "Trusted",
    /// A block's state after Not now.
    TrustStepLater => "Not trusted yet",
    /// A block's state while its Trust awaits its answer, beside a
    /// progress mark: claims no outcome.
    TrustStepWaiting => "InterWeave is trusting {peer}. This is not finished yet.",
    /// A block's state after Not now or Done while its peer's trust is
    /// not known: claims no trust state.
    TrustStepLaterUnknown => "You did not choose Trust. InterWeave could not check whether this peer is already trusted.",
    /// The snackbar when every block was trusted.
    ConfirmPeerTrusted => "Peer trusted",
    /// The snackbar when an address was added.
    ConfirmAddressAdded => "Address added",
    /// Announced only, before focus moves, when focus was asked for a
    /// row after the person's own act on it -- or sent to its menu by a
    /// `RemoveFailed` or `RemoveSuperseded`, whatever read decided it --
    /// and a later read no longer has it: claims nothing about who
    /// removed it or about trust. No `RemoveFailed` or `RemoveSuperseded`
    /// line beside it: that snackbar goes with its row (add-a-peer §5.7).
    PeerRowGoneAfterAct => "The address you acted on is no longer in the list of addresses.",
    /// Announced only, before focus moves, when focus is on a row, or a
    /// control of it, however it got there, and a later read drops it:
    /// says nothing of who moved focus, who removed it, or trust.
    // PLACEHOLDER (en)
    PeerRowGone => "The address that was focused is no longer in the list of addresses.",
    /// Chats' notice: the list and the trust set are both empty.
    NoReachNotice => "InterWeave cannot reach anyone yet. Add a peer's address, then trust the peer.",
    /// Under the scan controls: a scan pressed with an address in the
    /// field.
    ScanAfterField => "The field already has an address. Choose Add, or clear the field. Then try again.",
    /// Under the field: Add with nothing in it.
    AddressNeeded => "The field is empty, so nothing was added. Type or paste an address, then choose Add.",
    /// Under Add: the call failed, nothing was changed.
    AddFailed => "The address could not be saved. Nothing was changed. Try again.",
    /// Under Add: the answer was lost and the list could not be read back;
    /// adding again is safe. One line.
    AddUnknownOne => "InterWeave could not check whether the address was saved. Choose Add to try again. If an address is already saved, it is not saved again.",
    /// The same, several lines.
    AddUnknownOther => "InterWeave could not check whether the addresses were saved. Choose Add to try again. If an address is already saved, it is not saved again.",
    /// Under Add: the add was refused `superseded` (IPC 2.10) and the list
    /// read back lacks a line, or could not be read: no Try again, and
    /// nothing said of the list (add-a-peer §5.7). One line.
    AddSupersededOne => "This attempt to add the address saved nothing. Another program or window on this device might have changed this address at about the same time. Check the list of addresses before you add it again.",
    /// The same, several lines.
    AddSupersededOther => "This attempt to add the addresses saved nothing. Another program or window on this device might have changed one or more of these addresses at about the same time. Check the list of addresses before you add them again.",
    /// The snackbar, with no action, after a removal refused `superseded`
    /// whose list read back still lists the address, taken away by a
    /// read that drops it or that fails (§5.7).
    RemoveSuperseded => "The address was not removed. Another program or window on this device might have changed this address at about the same time. The address is still in the list.",
    /// The snackbar, with no action, after an Undo refused `superseded`
    /// whose list read back does not list the address (§5.7).
    UndoSuperseded => "The address was not added back. Another program or window on this device might have changed this address at about the same time. The address is not in the list.",
    /// The snackbar after a removal not made, with Try again, taken away
    /// by a read that drops its row or that fails (§5.7).
    RemoveFailed => "The address could not be removed. It is still in the list.",
    /// The snackbar after a removal whose answer was lost and whose list
    /// could not be read back, with Try again: says neither.
    RemoveUnknown => "InterWeave could not check whether the address was removed. Removing it again does no harm.",
    /// The snackbar after an Undo likewise.
    UndoUnknown => "InterWeave could not check whether the address was added back. Adding it back again does no harm.",
    /// Announced only, no visible line, once and politely: a read listed
    /// the address of an Undo left unknown after its snackbar had gone,
    /// nothing asked since (add-a-peer §8). Says the address is now in the
    /// list and nothing of which change put it there, which the read
    /// cannot show.
    UndoCheckedListed => "The address you removed is now in the list of addresses.",
    /// Step one's result after a read back that lists one line: never
    /// that this add made it.
    AddedCheckedOne => "This device has this address.",
    /// The same, `{n}` lines.
    AddedCheckedOther => "This device has these {n} addresses.",
    /// Step one's result for several peers; `{count}` the peers.
    AddedLineSeveral => "Added {n} addresses in total, for {count} peers.",
    /// Under the field: typed lines past the bound; `{n}` the lines,
    /// `{max}` the bound.
    RefusedTooManyLines => "The field has {n} addresses. You can add at most {max} at one time. Delete some from the field, then choose Add.",
    /// Peers, in place of the list: anything but the runtime unreachable.
    PeersReadFailed => "The list of addresses could not be read.",
    /// A step-two block: the trust answer was lost and could not be
    /// checked; `{peer}` the short `PeerId`.
    TrustStepUnknown => "InterWeave could not check whether {peer} is trusted. Choose Trust to try again. Trusting a peer twice does no harm.",
    /// A step-two block: the trust read back after a lost answer does not
    /// list the peer.
    TrustStepNotMade => "{peer} is still not trusted. Your choice of Trust was not saved. Choose Trust to try again.",
    /// A step-two block: the Trust was refused `superseded` (IPC 2.10) and
    /// the trust list read again does not list the peer, or a later read
    /// decided an unread block so; `{peer}` the short `PeerId`. Trust
    /// stays in the block, named only under a condition: no retry is
    /// asked for (add-a-peer §5.3, §5.7).
    TrustStepSuperseded => "{peer} is not trusted. Your choice of Trust was not saved. Another program or window on this device might have changed whether {peer} is trusted at about the same time. If you still want to trust {peer}, choose Trust again.",
    /// A step-two block: the Trust was refused `superseded` and the trust
    /// list could not be read again; `{peer}` the short `PeerId`. Claims
    /// no trust state and points to the trust settings before any Trust
    /// again: never `TrustStepUnknown`, which says retrying does no harm.
    TrustStepSupersededUnread => "Your choice of Trust for {peer} was not saved. Another program or window on this device might have changed whether {peer} is trusted at about the same time. InterWeave could not check whether {peer} is trusted. To see whether {peer} is trusted, open the trust settings.",
    /// Under Add: a daemon with the one-address add only did not take
    /// several lines; `{n}` the lines. Daemon only: the embedded runtime
    /// is this app's own version.
    AddSeveralIncompatible => "The transport daemon is an older version that can add only one address at a time, so these {n} addresses were not added. Put one address in the field, then choose Add. Or update InterWeave and the transport daemon to the same version.",
    /// Desktop: an image with no code in it.
    ImageNoCode => "No code was found in this image.",
    /// A code that carries no address.
    ScanNotAddress => "This code does not contain an InterWeave address.",
    /// Desktop: the image dialog's filter, which offers PNG and JPEG
    /// files only (§5.5).
    CodeImageFilter => "Images (PNG or JPEG)",
    /// Desktop, under the scan controls: the file opened, or the
    /// clipboard's image, could not be read; never "no code", since it
    /// was never looked at (add-a-peer §5.5).
    ImageUnreadable => "This image could not be opened. Try another image of the other person's code.",
    /// Desktop, under the scan controls: Paste an image found no image.
    ClipboardNoImage => "There is no image on the clipboard. Copy an image of the other person's code, then choose Paste an image.",
    /// Desktop, under the scan controls: Paste an image could not read the
    /// clipboard at all (held by another program, not offered, a read
    /// error), so what it holds is not known: it must not say there is no
    /// image or that an image could not be opened, and says what to do
    /// (add-a-peer §5.5, §9). A rule for the words, held by
    /// language-culture-en's read (c3815c98), not by a test; the note that
    /// shows them is `a_scan_line_names_its_cause_and_goes_at_the_next_press_or_edit`'s.
    ClipboardUnreadable => "InterWeave could not read the clipboard. Choose Paste an image to try again, or choose Open an image… to use an image file instead.",
    /// Show, first, before the code: what showing discloses.
    ShowWarning => "Anyone who sees this screen can learn this device's addresses and its PeerId.",
    /// Show, in the code's place when the lines are more than one code
    /// holds (add-a-peer §5.4, §9): why there is no code, and what to do
    /// instead. Read after the warning; not a stop of its own.
    ShowTooManyForCode => "This device has more addresses than one code can hold. Choose Copy all addresses, then send them to the other person in another way, for example by email.",
    /// The code's accessible label, one address.
    QrLabelOne => "Code with 1 address. The same address is listed below as text.",
    /// The code's accessible label, `{n}` addresses.
    QrLabelOther => "Code with {n} addresses. The same addresses are listed below as text.",
    /// Show: copies every address listed.
    CopyAddresses => "Copy all addresses",
    /// Show, in place of the code: no address another device can reach.
    ShowNoAddress => "This device does not have an address that another device can reach yet.",
    /// Show's no-address reason: offline.
    ShowNoAddressOffline => "This device is offline.",
    /// Show's no-address reason: only special-use addresses are bound.
    ShowNoAddressLocalOnly => "This device's addresses work only on this device.",
    /// Show's no-address line: what to do.
    ShowNoAddressWhat => "Connect this device to a network, or add the other person's address instead. This device can still connect to the other person.",
    /// Show, in place of the code: the read failed, with Try again; never
    /// "no address".
    ShowReadFailed => "This device's addresses could not be read.",
    /// Android: before the system's camera permission dialog.
    CameraWhy => "InterWeave uses the camera only to read an address code. It does not keep any pictures.",
    /// Android: the viewfinder's line.
    ScanHint => "Point the camera at the other person's code.",
    /// Android: the viewfinder's Close, its accessible name.
    CloseScanner => "Close the camera",
    /// Android: the camera permission refused.
    CameraDenied => "The camera is needed only to scan a code. You can type or paste the address instead.",
    /// Android: the camera permission refused for good, with Open
    /// settings.
    CameraDeniedSettings => "To scan a code, allow InterWeave to use the camera in Settings.",
    /// Android: opens the app's system settings.
    OpenAppSettings => "Open settings",
    /// Onboarding's third step, its heading.
    ConnectTitle => "Connect to someone",
    /// Connect's body: both conditions, and both people act.
    ConnectBody => "InterWeave can reach a person only when this device knows their address and you trust them. Each of you shows your address, and the other person adds it.",
    /// Connect after an address was added and its peer is trusted.
    ConnectDoneTrusted => "You added an address, and you trust this peer.",
    /// Connect after an address was added and its peer is not trusted.
    ConnectDoneNeedsTrust => "You added an address. You do not trust this peer yet.",
    /// Connect after an address was added and its peer's trust could not
    /// be read: claims no trust state.
    ConnectDoneTrustUnknown => "You added an address. InterWeave could not check whether you trust this peer.",
    /// Connect after Show drew this device's addresses.
    ConnectDoneShown => "The other person can now add your address. You still need to add their address.",
    /// Under C4's or R4's Continue once the screen has been held for 1 s
    /// (§5.1): the app is starting; claims no connection and no time.
    ConnectStarting => "Starting InterWeave…",
    /// THE START WINDOW (design/2026-10-27-start-window.md §9, and
    /// contact-cards §10 for the last three; every value below
    /// language-culture-en's, REPLY 01a180d6): the line
    /// over the rows not loaded yet, at the top edge or in a gap.
    /// `{count}` is how many unread items are there, one text for every
    /// count.
    EarlierUnread => "Unread messages and contact cards not shown yet: {count}",
    /// The line where the session bound let go of one read or sent row.
    ReadNotShownOne => "1 message that you read or sent is no longer shown. It cannot be shown again.",
    /// The same for more than one; `{count}` is the number.
    ReadNotShown => "{count} messages that you read or sent are no longer shown. They cannot be shown again.",
    /// The line at the end of Chats: one stored row the app cannot show,
    /// either because this build does not read it or because it is a
    /// received card a page set aside as damaged (start-window §6.1). It
    /// names neither cause, since one count holds both (§9).
    RowsNotShownOne => "1 item is saved on this device, but InterWeave cannot show it.",
    /// The same for more than one; `{count}` is the number.
    RowsNotShown => "{count} items are saved on this device, but InterWeave cannot show them.",
    /// The limit row's text, before anything is let go (§7.1).
    EarlierAtLimit => "If you choose Show more messages, InterWeave makes room for more messages by no longer showing some messages that you read or sent in this session. It begins with the ones you read or sent first, in any conversation, including this one. It never stops showing kept messages. The messages that it no longer shows cannot be shown again.",
    /// The limit row's button.
    EarlierShowAnyway => "Show more messages",
    /// The progress row's accessible name, never visible text.
    EarlierLoading => "Loading more messages",
    /// The failure row at an edge, and its announcement.
    EarlierLoadFailed => "Could not load more messages.",
    /// A proposal's case line while the contacts are unread (§11).
    CardContactsUnread => "InterWeave could not read your contacts to compare this card with them, so you cannot accept it yet. To read your contacts again, choose App options on the Conversations screen, then Contacts, then Try again.",
    /// Details, in place of naming by hand, while the contacts are unread.
    NamingContactsUnread => "InterWeave could not read your contacts, so you cannot add this person as a contact yet.",
    /// The Contacts list's progress row's accessible name, never visible.
    ContactsLoading => "Loading your contacts",
    /// The Contacts list's failure row, and its announcement.
    ContactsLoadFailed => "Could not load your contacts.",
    /// Case P with one other contact on the `PeerId` (contact-cards §10):
    /// `{contact}` the first in the Contacts list's order, as in
    /// `CardSharesNode`.
    CardSharesDeviceManyOne => "This card comes from the same device as your contact {contact} and 1 other contact.",
    /// The same with more; `{n}` the number of the others.
    CardSharesDeviceMany => "This card comes from the same device as your contact {contact} and {n} other contacts.",
    /// A Chats preview whose last item is a contact card someone sent
    /// (contact-cards §5.4.5): never the claimed name.
    CardPreviewReceived => "Contact card",
    /// SEVERAL IDENTITIES (plan §30 step 1; contact-cards §5.7 as
    /// design/2026-11-04-identities.md amends it, the texts its §13's and
    /// contact-cards §10's): shown only while two or more identities are
    /// held, except the `One` forms (`crate::identities`). `{identity}` and
    /// `{front}` are an identity's name, isolated; `{n}` and `{count}` a
    /// number in digits. The identity switch's accessible name.
    IdentitySwitch => "Identity: {identity}. Switch identity",
    /// The switch's badge, spoken: 1 unread item over the other identities,
    /// one other identity held.
    IdentityOthersUnreadOneInOther => "1 unread message in your other identity",
    /// The same, `{n}` unread, one other identity held.
    IdentityOthersUnreadInOther => "{n} unread messages in your other identity",
    /// The same, 1 unread, two or more other identities held.
    IdentityOthersUnreadOneInOthers => "1 unread message in your other identities",
    /// The same, `{n}` unread, two or more other identities held.
    IdentityOthersUnreadInOthers => "{n} unread messages in your other identities",
    /// The switch's accessible name: a message of the one other identity
    /// held was not sent (worded as the unread keys are, so "another" is
    /// never heard as a third identity).
    IdentityOthersNotSentInOther => "A message in your other identity was not sent.",
    /// The same, two or more other identities held.
    IdentityOthersNotSentInOthers => "A message in one of your other identities was not sent.",
    /// The switcher's title.
    IdentitySwitchTitle => "Switch identity",
    /// The switcher's text button at the bottom, which opens Your
    /// identities without switching; also that page's title.
    IdentitiesTitle => "Your identities",
    /// A switcher row's unread count, spoken: one.
    IdentityRowUnreadOne => "1 unread message",
    /// The same, `{n}`.
    IdentityRowUnread => "{n} unread messages",
    /// A switcher row: a message of that identity was not sent.
    IdentityNotSent => "A message was not sent",
    /// The snackbar after a switch, with `SwitchBack`.
    ConfirmIdentitySwitched => "You are now using {identity}",
    /// That snackbar's action.
    SwitchBack => "Switch back",
    /// The full-screen transition before a notification of another
    /// identity opens.
    SwitchingTo => "Switching to {identity}",
    /// A conversation: the line above the send control.
    ComposerAs => "As {identity}",
    /// The send control's accessible name.
    SendAs => "Send as {identity}",
    /// The new-conversation flow, at its top.
    NewConversationAs => "You are starting this conversation as {identity}.",
    /// The share sheet, under the title.
    ShareCardAs => "as {identity}",
    /// The share sheet's text button between Cancel and the primary:
    /// opens the identity's card page, which returns to the sheet.
    EditCard => "Edit your card",
    /// Accept's context, its last sentence, in every case but S.
    ProposalAs => "If you accept, the card is saved in the contacts of {identity}.",
    /// An identity's page when that identity is not the one in front.
    IdentityNotInFront => "You are using {front}. What you change on this page applies to {identity}.",
    /// An identity that is asserting its advertise setting or taking its
    /// lease: its row, the switcher and its composer line.
    IdentityStarting => "{identity} is connecting and cannot send yet.",
    /// The same with one identity held, naming none.
    IdentityStartingOne => "Connecting. You cannot send yet.",
    /// An identity whose advertise assertion failed, so no lease was
    /// taken; with `TryAgain`.
    IdentityNotHidden => "{identity} is not connected. This device could not make sure that {identity} stays unlisted.",
    /// The same with one identity held, naming none.
    IdentityNotHiddenOne => "You are not connected. This device could not make sure that you stay unlisted.",
    /// An identity with no lease, or whose endpoint is turned off.
    IdentityUnavailable => "{identity} cannot send or receive right now.",
    /// The accessible name of an identity's short `EndpointId` line;
    /// `{short}` is that line's text (`ShortPeer`'s template).
    IdentityIdLabel => "People who exchange messages with this identity see it as {short}",
    /// Each identity a line names where it names two of the person's
    /// identities with the same name, or is shown on the page of one and
    /// names another with the same name (identities §6.1, "Two of the
    /// person's identities with the same name in one line"): the name,
    /// then its short `EndpointId` as its row's second line shows it.
    IdentityNameTwin => "{name} ({short})",
    /// Your identities: that other devices get no list of them, and who
    /// can still write to one (identities §6.1).
    IdentitiesUnlisted => "Other devices cannot get a list of your identities from this device. A peer that already knows one of your identities can still send messages to that identity if that identity trusts the peer.",
    /// A Your identities row: the default identity (cards §5.1).
    IdentityDefault => "Default",
    /// A Your identities row's accessible description: the identity in
    /// front, which its check mark means (cards §5.1).
    IdentityInFront => "In use",
    /// Your identities' primary (cards §5.1).
    AddIdentity => "Add an identity",
    /// The card editor's overflow while one identity is held: the way to
    /// a second (cards §5.2).
    AddAnotherIdentity => "Add another identity",
    /// Your identities at the profile's endpoint bound, under Add, and the
    /// add form in Create's place when the add was refused at it.
    IdentityLimit => "You cannot add more identities on this device.",
    /// The add form's title.
    AddIdentityTitle => "New identity",
    /// The add form, under its fields.
    IdentityNewNote => "A new identity has no contacts and trusts no peer. No one has its card until you share it.",
    /// The add form's primary.
    CreateIdentity => "Create",
    /// An identity's page: the name the command line takes, `{alias}`
    /// last, nothing touching it.
    IdentityAlias => "Name to use on the command line: {alias}",
    /// The button beside `IdentityAlias`, its visible label: the line
    /// beside it says what is copied (identities §6.2, "Its Copy").
    // PLACEHOLDER (en)
    CopyAlias => "Copy",
    /// That button's accessible name, never visible text: it begins with
    /// `CopyAlias`'s visible label (WCAG 2.5.3) and says what is copied.
    // PLACEHOLDER (en)
    CopyAliasName => "Copy the name to use on the command line",
    /// The snackbar after that Copy where the platform confirms nothing
    /// itself (below Android 13, and the desktop), with no action.
    // PLACEHOLDER (en)
    AliasCopied => "The name to use on the command line was copied.",
    /// The snackbar when the platform refuses that Copy, with no action;
    /// focus stays on Copy (identities §6.2, "Its Copy").
    // PLACEHOLDER (en)
    AliasNotCopied => "Could not copy the name to use on the command line. Choose Copy to try again.",
    /// The snackbar at Done, `{name}` the new identity's.
    ConfirmIdentityAdded => "{name} was created. It does not trust any peer yet.",
    /// The add form, above Create: the client knows that nothing was
    /// created.
    IdentityAddFailed => "The identity could not be created. Nothing was changed. Choose Create to try again.",
    /// The add form, above Create: whether `{name}` was created is not
    /// known.
    IdentityAddUnknown => "InterWeave could not check whether {name} was created. Choose Create to try again. If {name} was already created, Create does not create a second one.",
    /// The add form, above Create: the endpoint exists and its setting up
    /// did not finish.
    IdentityAddNotFinished => "{name} was created, but InterWeave could not finish setting it up. Choose Create to finish. Create does not create a second one.",
    /// The add form, in Create's place: the form's key is missing or
    /// cannot be read.
    IdentityAddKeyGone => "{name} cannot be created from this form, because the key that InterWeave made for it is missing or cannot be read. Go back, then choose Add an identity to start again.",
    /// A Your identities row whose card was not saved at Done.
    IdentityCardNotSaved => "The name and photo were not saved. Open this identity to try again.",
    /// The add form, in Create's place with Try again under it: no
    /// first-identity seed answered yet. Names neither the seed nor the
    /// daemon (`no_add_text_names_the_seed_or_the_daemon`).
    // PLACEHOLDER (en)
    IdentityAddWaitsSeed => "InterWeave cannot create an identity yet. Choose Try again to check again. What you entered stays on this form.",
    /// Create's accessible name while the form asks the seed; not
    /// shown as text.
    // PLACEHOLDER (en)
    IdentityAddChecking => "Checking whether an identity can be created",
    /// Create's accessible name while the form's photo is being prepared
    /// and no seed is asked; not shown as text. Names both the control
    /// and why it waits.
    // PLACEHOLDER (en)
    IdentityAddPhotoPreparing => "Create, after the photo is ready",
    /// Create's accessible name while it runs; not shown as text.
    // PLACEHOLDER (en)
    IdentityCreating => "Creating {name}",
    /// The back arrow's accessible name on the add form opened from Your
    /// identities, and on an identity's page opened from its row.
    // PLACEHOLDER (en)
    BackToIdentities => "Back to your identities",
    /// The add form's back arrow when it was opened from the card
    /// editor's Add another identity.
    // PLACEHOLDER (en)
    BackToCard => "Back to your card",
    /// An identity's page: its overflow button's accessible name, told
    /// apart from `AppOptions` and `MoreOptions`.
    // PLACEHOLDER (en)
    IdentityOptions => "Identity options",
    /// An identity's overflow: make it the profile's default (cards
    /// §5.2).
    MakeDefault => "Make default",
    /// The default identity's page, its line (cards §5.2).
    IdentityIsDefault => "This is your default identity.",
    /// Under `IdentityIsDefault` while two or more identities are held:
    /// who reaches the default. Never "label" (identities §13).
    IdentityDefaultHelp => "When people write to your PeerId without saying which identity the message is for, they reach your default identity.",
    /// The snackbar after Make default, with Undo, and without it when
    /// there was no default before.
    ConfirmDefaultSet => "{identity} is now your default identity",
    /// The same with one identity held, no Undo: names no identity, and
    /// never "label" (identities §13).
    ConfirmDefaultSetOne => "From now on, when people write to your PeerId without saying who the message is for, they reach you.",
    /// An identity that is turned off, on its page: why it offers no
    /// Make default (cards §5.2).
    IdentityDefaultNeedsOn => "To make this identity the default, first turn it on.",
    /// Above the rows of Your identities while no identity is the
    /// profile's default -- a default that is an endpoint but no identity
    /// included (architect-cto's ruling of Q-B3) -- two or more
    /// identities held (identities §13).
    IdentityNoDefault => "You have no default identity. When people write to your PeerId without saying which identity the message is for, they do not reach any of your identities. To set a default, open an identity that is turned on and choose Make default.",
    /// The same with one identity held, under the card's fields: names
    /// no identity (identities §13).
    IdentityNoDefaultOne => "When people write to your PeerId without saying who the message is for, they do not reach you. To let them reach you, choose Make default in the menu on this page.",
    /// An identity's overflow: remove it (cards §5.2).
    RemoveIdentity => "Remove this identity",
    /// The default identity's page: why it offers no Remove.
    IdentityRemoveDefault => "To remove this identity, first make another identity the default.",
    /// The Remove dialog's title.
    IdentityRemoveTitle => "Remove {identity}?",
    /// The Remove dialog: the first line of what is deleted, each item
    /// below it a key of its own and a line of its own, in identities
    /// §13's order (`IdentityRemoveLoses`, "Changed").
    IdentityRemoveLoses => "This deletes from this device:",
    /// The Remove dialog: the first item.
    IdentityRemoveLosesConversations => "The conversations of {identity}, with their unread and kept messages and the messages waiting to be sent",
    /// The Remove dialog: the second item.
    IdentityRemoveLosesContacts => "The contacts of {identity}",
    /// The Remove dialog: the third item.
    IdentityRemoveLosesTrust => "The list of peers that {identity} trusts",
    /// The Remove dialog: the fourth item.
    IdentityRemoveLosesCard => "The card of {identity}, with its name and photo",
    /// The Remove dialog: the fifth item, its key.
    IdentityRemoveKey => "The key of {identity}. No one can use this identity again.",
    /// The Remove dialog: the last line of what is deleted.
    IdentityRemoveLosesReach => "People who write to {identity} will no longer reach you. This cannot be undone.",
    /// The Remove dialog, when one message waiting to be sent was already
    /// tried (`RETENTION.md`, `may_have_reached`).
    IdentityRemoveMayHaveReachedOne => "1 of the messages waiting to be sent may already have arrived. Deleting it does not take it back.",
    /// The same, `{n}` of them.
    IdentityRemoveMayHaveReached => "{n} of the messages waiting to be sent may already have arrived. Deleting them does not take them back.",
    /// The Remove dialog: what the people who have its card keep.
    IdentityRemoveOthersKeep => "People who saved {identity} as a contact still have its name and photo. Their messages to it reach no one. To them, an identity that you add later is a different one.",
    /// The Remove dialog's primary, in `error`.
    IdentityRemoveConfirm => "Remove",
    /// Remove's accessible name while it runs; not shown as text.
    IdentityRemoving => "Removing {identity}",
    /// The snackbar after a Remove that failed after its key path was
    /// taken and before its rows were deleted.
    IdentityRemoveUnfinished => "Could not finish removing {identity}. Its key was removed, but the identity is still here. Choose Remove again to finish.",
    /// The snackbar after a Remove that failed after its rows were
    /// deleted, or whose answer was lost: never that the identity is
    /// still here, nor that Remove again finishes it
    /// (`no_remove_left_unfinished_says_remove_again_finishes_it`).
    IdentityRemoveUnfinishedRows => "Could not finish removing {identity}. Its key, conversations, contacts and card were removed. If this identity is still listed, choose Remove again.",
    /// A partly removed identity's row, its switcher row and its
    /// composer line, in place of `ComposerAs`.
    IdentityPartlyRemoved => "{identity} was only partly removed. It cannot send or receive.",
    /// The snackbar after Remove, no Undo.
    ConfirmIdentityRemoved => "{identity} removed",
    /// The same after a Remove of the identity in front with two or more
    /// left: names both.
    ConfirmIdentityRemovedSwitched => "{identity} removed. You are now using {front}.",
    /// The snackbar when the device refuses Make default, one identity
    /// held: names no identity (cards §10, `IdentityChangeFailed`).
    IdentityChangeFailedDefaultOne => "Could not set the default. Nothing was changed.",
    /// The same, two or more identities held.
    IdentityChangeFailedDefault => "Could not make {identity} the default. Nothing was changed.",
    /// The snackbar when the device refuses Remove before its key was
    /// taken.
    IdentityChangeFailedRemove => "Could not remove {identity}. Nothing was changed.",
    /// The overflow button's accessible name while Make default or its
    /// Undo runs (cards §5.2, "While a change runs"); not shown as text.
    IdentityChanging => "Changing {identity}",
    /// The same with one identity held, reached by Make default and its
    /// Undo alone: names no identity.
    IdentityChangingOne => "Setting the default",
    /// A shown snackbar's Undo's accessible name while Make default, Turn
    /// off, Turn on or an Undo of one runs (cards §5.2, "While a change
    /// runs", §10); its visible label stays `Undo`, which comes first.
    IdentityUndoWaiting => "Undo (cannot be used until another change ends)",
    /// The snackbar when Make default's answer was lost and the list read
    /// back did not answer, one identity held, no Undo: says neither that
    /// nothing was changed nor that it was
    /// (`a_change_not_known_never_says_whether_anything_changed`).
    IdentityChangeUnknownDefaultOne => "Could not tell whether the default was set. This page shows the result once it is known.",
    /// The same, two or more identities held.
    IdentityChangeUnknownDefault => "Could not tell whether {identity} is now the default. This page shows the result once it is known.",
    /// TURN OFF AND TURN ON (cards §5.2; every value from here to
    /// `IdentityChangeUnknownOn` language-culture-en's final English,
    /// REPLY 01a23d9b of 2026-12-03, where cards §10's strings rows
    /// carried proposals). The first identity's overflow, with two or
    /// more held, while another identity is on and it is not the
    /// default: turn it off.
    TurnOffIdentity => "Turn off this identity",
    /// The overflow of an identity that is off, two or more held: turn
    /// it on (cards §5.2).
    TurnOnIdentity => "Turn on this identity",
    /// The snackbar after Turn off, with Undo, which turns it on again.
    ConfirmIdentityOff => "The identity {identity} is now turned off",
    /// The snackbar after Turn on, no Undo.
    ConfirmIdentityOn => "The identity {identity} is now turned on",
    /// The snackbar when the device refuses Turn off (cards §10,
    /// `IdentityChangeFailed`).
    IdentityChangeFailedOff => "Could not turn off the identity {identity}. Nothing was changed.",
    /// The snackbar when the device refuses Turn on, or a Turn off's Undo.
    IdentityChangeFailedOn => "Could not turn on the identity {identity}. Nothing was changed.",
    /// The snackbar when Turn off's answer was lost and the list read
    /// back did not answer, no Undo (cards §10, `IdentityChangeUnknown`).
    IdentityChangeUnknownOff => "Could not tell whether the identity {identity} is now turned off. This page shows the result once it is known.",
    /// The same for Turn on, and for a Turn off's Undo.
    IdentityChangeUnknownOn => "Could not tell whether the identity {identity} is now turned on. This page shows the result once it is known.",
    /// THE STAGE 22 MIGRATION NOTICE
    /// (design/2026-11-19-stage22-migration-notice.md §7; every value
    /// below language-culture-en's final English, j386): the banner on
    /// Chats, whose one action is [`UiText::Details`]. Names no peer and no
    /// identity, as none of these does.
    MigratedBanner => "This update removed some saved items.",
    /// The dialog's title.
    MigratedTitle => "What this update removed",
    /// A pending row never attempted: not sent, and never sent now.
    MigratedNotSentOne => "{n} message you were sending was not sent. InterWeave will not send it.",
    /// The same, `{n}` other than 1.
    MigratedNotSent => "{n} messages you were sending were not sent. InterWeave will not send them.",
    /// A pending row attempted before the update: may have been sent, and
    /// names neither a peer nor a channel, since direct and channel posts
    /// both count (`migrated::tests::the_may_have_reached_line_names_neither_a_peer_nor_a_channel`);
    /// never said as not sent (`never_attempted_says_not_sent_and_attempted_never_does`).
    MigratedMayHaveReachedOne => "{n} message you were sending may have been sent before the update. InterWeave will not send it again.",
    /// The same, `{n}` other than 1.
    MigratedMayHaveReached => "{n} messages you were sending may have been sent before the update. InterWeave will not send them again.",
    /// An unread contact card proposal.
    MigratedCardsOne => "{n} contact card that you had not accepted or declined was removed. The sender can share it again.",
    /// The same, `{n}` other than 1.
    MigratedCards => "{n} contact cards that you had not accepted or declined were removed. The senders can share their cards again.",
    /// An unread message, never a card.
    MigratedUnreadOne => "{n} unread message was removed.",
    /// The same, `{n}` other than 1.
    MigratedUnread => "{n} unread messages were removed.",
    /// A kept message.
    MigratedKeptOne => "{n} message you had kept was removed.",
    /// The same, `{n}` other than 1.
    MigratedKept => "{n} messages you had kept were removed.",
    /// A conversation with no accepted card behind it.
    MigratedConversationsOne => "{n} conversation was removed. You had not accepted a contact card from the other person.",
    /// The same, `{n}` other than 1.
    MigratedConversations => "{n} conversations were removed. In each, you had not accepted a contact card from the other person.",
    /// A contact deleted with its last route.
    MigratedContactsOne => "{n} contact was removed. You had not accepted a contact card from them.",
    /// The same, `{n}` other than 1.
    MigratedContacts => "{n} contacts were removed. You had not accepted a contact card from any of them.",
    /// A contact joined to another contact of the same person.
    MigratedCombinedOne => "{n} contact was merged into another contact of the same person. The contact it was merged into stays, but the name and notes you had given the merged one were removed.",
    /// The same, `{n}` other than 1.
    MigratedCombined => "{n} contacts were each merged into another contact of the same person. The contacts they were merged into stay, but the names and notes you had given the merged ones were removed.",
    /// Why it happened, and that the app cannot show which items.
    MigratedWhy => "InterWeave now recognizes each contact by the key on the contact card you accepted from them. Conversations and contacts without an accepted contact card could not stay. InterWeave cannot show which items were removed.",
    /// What stayed.
    MigratedKeptWhat => "Your contacts with an accepted contact card, and your conversations with them, are still in InterWeave.",
    /// The dialog's one action: acknowledges, and the notice does not
    /// return. Not Close, which elsewhere dismisses with no effect.
    MigratedOk => "OK",
    /// JOIN AND LEAVE A CHANNEL (design/2026-12-03-channel-join-leave.md
    /// §9; every value below a draft from the design's proposed text,
    /// until language-culture-en's pass). `{channel}` is the `ChannelId` as
    /// Chats draws it, `#` included; `{identity}` the identity's name; an
    /// `As` key the form shown with two or more identities held. The
    /// Chats menu's first item, and the Join page's title.
    // PLACEHOLDER (en)
    JoinChannelTitle => "Join a channel",
    /// The Join page, under its title, with two or more identities held
    /// (N15).
    // PLACEHOLDER (en)
    JoinAs => "You are joining as {identity}.",
    /// The Join page's field, its label.
    // PLACEHOLDER (en)
    ChannelIdField => "Channel ID",
    /// Under the field: what a channel ID may hold, and that case matters;
    /// never the byte limit.
    // PLACEHOLDER (en)
    ChannelIdHelp => "Use only the letters a to z and A to Z, the digits 0 to 9, and the symbols . _ : / - in a channel ID. Start it with a letter or a digit. Capital and small letters are different.",
    /// The Join page's primary, and the button at the end of
    /// `ChannelNotHeldLine` (§6.4).
    // PLACEHOLDER (en)
    JoinAction => "Join",
    /// The Join page's back arrow, its accessible name.
    // PLACEHOLDER (en)
    JoinClose => "Close",
    /// Join's accessible name while it runs (§5.2).
    // PLACEHOLDER (en)
    Joining => "Joining {channel}",
    /// Under the field: it is empty.
    // PLACEHOLDER (en)
    ChannelIdNeeded => "Type a channel ID.",
    /// The first text of a refusal on the Join page (§6), and in a left or
    /// a not-joined channel's line (§6.4, §7.3).
    // PLACEHOLDER (en)
    JoinRefusedLead => "Not joined:",
    /// A refusal's reason: `{n}` the count of characters typed.
    // PLACEHOLDER (en)
    ChannelIdTooLong => "A channel ID has at most 128 characters. This one has {n}.",
    /// A refusal's reason: the first character.
    // PLACEHOLDER (en)
    ChannelIdFirst => "A channel ID starts with a letter or a digit.",
    /// A refusal's reason, for any character but a space: `{char}` the
    /// character, `{position}` its place, the first being 1.
    // PLACEHOLDER (en)
    ChannelIdChar => "\"{char}\" at position {position} is not allowed in a channel ID.",
    /// A refusal's reason, for a space, named in words.
    // PLACEHOLDER (en)
    ChannelIdSpace => "A space at position {position} is not allowed in a channel ID.",
    /// The snackbar for a Join of a channel the identity's stored join
    /// already holds, one identity held.
    // PLACEHOLDER (en)
    AlreadyJoined => "You have already joined {channel}.",
    /// The same, two or more held.
    // PLACEHOLDER (en)
    AlreadyJoinedAs => "{identity} has already joined {channel}.",
    /// The snackbar for a Join of a `channels.desired` channel, one held:
    /// the join is the settings', nothing was stored.
    // PLACEHOLDER (en)
    AlreadyJoinedSettings => "{channel} is already joined automatically, by this device's settings.",
    /// The same, two or more held.
    // PLACEHOLDER (en)
    AlreadyJoinedSettingsAs => "{channel} is already joined for {identity} automatically, by this device's settings.",
    /// A refusal's reason: the session was lost between the press and
    /// the call (§6.1), one held.
    // PLACEHOLDER (en)
    JoinNoSession => "You are not connected now. Try again when you are connected.",
    /// The same, two or more held.
    // PLACEHOLDER (en)
    JoinNoSessionAs => "{identity} is not connected now. Try again when {identity} is connected.",
    /// In Join's place at the identity's 64 stored joins (§6.2), one
    /// held; no number.
    // PLACEHOLDER (en)
    JoinLimit => "You have joined as many channels as you can. Leave one to join another.",
    /// The same, two or more held.
    // PLACEHOLDER (en)
    JoinLimitAs => "{identity} has joined as many channels as one identity can join. Leave one to join another.",
    /// A refusal's reason: the session refused the join (§6.3). Names no
    /// cause and never says to try again.
    // PLACEHOLDER (en)
    JoinRefusedSession => "This device could not join the channel. Nothing was saved.",
    /// A refusal's reason: the answer was lost, or the stored join could
    /// not be written (§6.4). Never `JoinRefusedSession`'s text.
    // PLACEHOLDER (en)
    JoinFailed => "The join was not saved. Choose Join to try again.",
    /// `JoinFailed` in a left channel's line, naming Join again (§7.3).
    // PLACEHOLDER (en)
    JoinAgainFailed => "The join was not saved, so it is safe to choose Join again.",
    /// The snackbar when a Join is done.
    // PLACEHOLDER (en)
    ConfirmJoined => "Joined {channel}",
    /// An empty channel's Chats row and conversation.
    // PLACEHOLDER (en)
    ChannelNoPostsYet => "No posts yet",
    /// A channel conversation's overflow item, last.
    // PLACEHOLDER (en)
    LeaveChannel => "Leave channel",
    /// The Leave dialog's title.
    // PLACEHOLDER (en)
    LeaveTitle => "Leave {channel}?",
    /// The Leave dialog's first line, one identity held.
    // PLACEHOLDER (en)
    LeaveBody => "You will stop receiving this channel's posts. If you join again later, the posts sent in the meantime will never arrive.",
    /// The same, two or more held.
    // PLACEHOLDER (en)
    LeaveBodyAs => "{identity} will stop receiving this channel's posts. If {identity} joins again later, the posts sent in the meantime will never arrive.",
    /// The Leave dialog: one unread post stays.
    // PLACEHOLDER (en)
    LeaveKeepsUnreadOne => "1 unread post stays in this conversation until you read it.",
    /// The same, `{n}` other than 1.
    // PLACEHOLDER (en)
    LeaveKeepsUnreadOther => "{n} unread posts stay in this conversation until you read them.",
    /// The Leave dialog: one kept post stays.
    // PLACEHOLDER (en)
    LeaveKeepsKeptOne => "1 kept post stays in this conversation until you stop keeping it.",
    /// The same, `{n}` other than 1.
    // PLACEHOLDER (en)
    LeaveKeepsKeptOther => "{n} kept posts stay in this conversation until you stop keeping them.",
    /// The Leave dialog: one post waiting to be sent, nothing of which
    /// may have reached the channel, is cancelled.
    // PLACEHOLDER (en)
    LeavePendingOne => "1 post to this channel is still waiting to be sent. Leaving cancels it, so it will never be sent.",
    /// The same, `{n}` other than 1.
    // PLACEHOLDER (en)
    LeavePendingOther => "{n} posts to this channel are still waiting to be sent. Leaving cancels them, so they will never be sent.",
    /// The Leave dialog: one post waiting to be sent whose attempt may
    /// already have reached the channel; never said to be unsent
    /// (STATE.md, A 2026-12-05). The design has no words for it yet: these
    /// are the build's, after `IdentityRemoveMayHaveReached`.
    // PLACEHOLDER (en)
    LeavePendingMayHaveReachedOne => "1 post to this channel that is waiting to be sent may already have arrived. Leaving cancels it, and does not take it back.",
    /// The same, `{n}` other than 1.
    // PLACEHOLDER (en)
    LeavePendingMayHaveReachedOther => "{n} posts to this channel that are waiting to be sent may already have arrived. Leaving cancels them, and does not take them back.",
    /// The Leave dialog, when read, not kept posts are shown and nothing
    /// unread or kept is held.
    // PLACEHOLDER (en)
    LeaveReadGo => "Posts you have read and not kept will no longer be shown once you close this conversation.",
    /// The same, when an unread or kept post is held.
    // PLACEHOLDER (en)
    LeaveReadGoLater => "Posts you have read and not kept will no longer be shown once nothing unread or kept is left here and you close this conversation, or once InterWeave stops running. They can go sooner if you read or send many more posts and messages.",
    /// The Leave dialog, two or more identities held; names none.
    // PLACEHOLDER (en)
    LeaveOthers => "Your other identities are not changed.",
    /// The Leave dialog's primary, in `error`.
    // PLACEHOLDER (en)
    LeaveAction => "Leave",
    /// Leave's accessible name while it runs (§7.2).
    // PLACEHOLDER (en)
    Leaving => "Leaving {channel}",
    /// The snackbar when a Leave is done.
    // PLACEHOLDER (en)
    ConfirmLeft => "Left {channel}",
    /// In a left channel's composer's place, one identity held.
    // PLACEHOLDER (en)
    ChannelLeftLine => "You have left this channel.",
    /// The same, two or more held.
    // PLACEHOLDER (en)
    ChannelLeftLineAs => "{identity} has left this channel.",
    /// At the end of `ChannelLeftLine`.
    // PLACEHOLDER (en)
    JoinAgain => "Join again",
    /// A left channel's Chats row, at the end of its second line, in
    /// words.
    // PLACEHOLDER (en)
    ChannelLeftTag => "Channel left",
    /// A Chats row of a channel no stored join or configuration holds
    /// (§6.4; after a restart, a left one too); never "left".
    // PLACEHOLDER (en)
    ChannelNotHeldTag => "Not joined",
    /// That channel's composer's place, one identity held, with Join.
    // PLACEHOLDER (en)
    ChannelNotHeldLine => "You have not joined this channel.",
    /// The same, two or more held.
    // PLACEHOLDER (en)
    ChannelNotHeldLineAs => "{identity} has not joined this channel.",
    /// The snackbar when a Leave failed, with Try again: the store
    /// refused, the delete waited past its bound, or the counts could not
    /// be read (§7.3).
    // PLACEHOLDER (en)
    LeaveFailed => "Could not leave {channel}. Nothing was changed.",
    /// The snackbar when a Leave was refused because the posts waiting to
    /// be sent are no longer what its dialog said -- more of them, or more
    /// of them holding an attempt -- with Try again, which counts again
    /// and opens the dialog with the new counts (§7.3). Names neither
    /// case, and no number.
    // PLACEHOLDER (en)
    LeaveFailedMorePending => "Could not leave {channel}, because the posts waiting to be sent are no longer what you were shown. Nothing was changed.",
    /// A `channels.desired` channel's Details, one held: why it has no
    /// Leave.
    // PLACEHOLDER (en)
    ChannelFromSettings => "This channel is joined automatically, by this device's settings, so it cannot be left here.",
    /// The same, two or more held.
    // PLACEHOLDER (en)
    ChannelFromSettingsAs => "This channel is joined for {identity} automatically, by this device's settings, so it cannot be left here.",
    /// A refused stored join's Chats row, its second line (§8).
    // PLACEHOLDER (en)
    ChannelNotJoinedNow => "Not joined now",
    /// In that channel's composer's place (§8): `{reason}` is
    /// `ChannelNotJoinedReason` or its `As` form.
    // PLACEHOLDER (en)
    ChannelNotJoinedLine => "Not joined now: {reason}",
    /// `ChannelNotJoinedLine`'s reason, one held; never "Nothing was
    /// saved", never "kept".
    // PLACEHOLDER (en)
    ChannelNotJoinedReason => "This device could not join this channel. The join stays saved, and this device tries again the next time you connect.",
    /// The same, two or more held.
    // PLACEHOLDER (en)
    ChannelNotJoinedReasonAs => "This device could not join this channel. The join stays saved, and this device tries again the next time {identity} connects.",
    /// The identity Remove dialog's item after its conversations
    /// (design/2026-12-03-channel-join-leave.md §12; the key and its place
    /// are the build's, the identities note has no line yet).
    // PLACEHOLDER (en)
    IdentityRemoveLosesChannels => "The channels that {identity} joined",
    /// IDENTITY KEY (section 10): §5.2, only where a stored join of the
    /// old identity was read; names no channel.
    // PLACEHOLDER (en)
    KeyReplaceChannels => "The new identity starts with none of this identity's channels joined. You can join them again as the new identity.",
}

/// Where the transport runtime runs, which decides how a text that names
/// it reads (relay 01a12495, after language-culture-en's 01a12491): a
/// daemon of its own on the desktop, the app's own network service on
/// Android, which has no daemon (human-client-android.md, "Deployment
/// decision"). Chosen once by each app's composition root.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RuntimeHost {
    /// A separate process the person starts: the desktop's transport
    /// daemon (ADR-0040).
    Daemon,
    /// The runtime inside the app's own foreground service (ADR-0041).
    Embedded,
}

impl RuntimeHost {
    /// Both, for the tests that walk every text.
    pub const ALL: &'static [Self] = &[Self::Daemon, Self::Embedded];
}

/// The interface texts that name where the runtime runs: one key per
/// situation, a text per [`RuntimeHost`], so a view cannot show the
/// desktop's daemon on a phone -- it reads them only through
/// [`placeholder_en::host_text`], which asks for the host.
macro_rules! host_texts {
    ($($(#[$doc:meta])* $variant:ident => { daemon: $daemon:literal, embedded: $embedded:literal $(,)? },)+) => {
        /// An interface text whose words depend on where the runtime runs.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum HostText {
            $($(#[$doc])* $variant,)+
        }

        impl HostText {
            /// Every one, from the same list as the enum.
            pub const ALL: &'static [Self] = &[$(Self::$variant,)+];
        }

        /// The placeholder English for `text` on `host`.
        const fn host_text_en(host: RuntimeHost, text: HostText) -> &'static str {
            match (host, text) {
                $(
                    (RuntimeHost::Daemon, HostText::$variant) => $daemon,
                    (RuntimeHost::Embedded, HostText::$variant) => $embedded,
                )+
            }
        }
    };
}

host_texts! {
    /// PEERS BY ADDRESS (design/2026-10-22-add-a-peer.md §9), in place of
    /// the list: the runtime cannot be reached.
    PeersReadUnavailable => {
        daemon: "The list of addresses cannot be read, because the transport daemon cannot be reached.",
        embedded: "The list of addresses cannot be read, because the network service is not running.",
    },
    /// Peers and the add page: this app may not administer the addresses.
    PeersNotPermitted => {
        daemon: "This app is not allowed to read or change the list of addresses on this transport daemon.",
        embedded: "This app is not allowed to read or change the list of addresses.",
    },
    /// In `PeersNoTrust`'s place: this app may not read the trust list, so
    /// no row's trust is shown; no Try again.
    PeersTrustNotPermitted => {
        daemon: "This app is not allowed to read the list of trusted peers on this transport daemon, so this page does not show whether each peer is trusted.",
        embedded: "This app is not allowed to read the list of trusted peers, so this page does not show whether each peer is trusted.",
    },
    /// A contact page, in `ContactTrustUnread`'s place when the trust read
    /// was refused (identities design section 5.1); no Try again, and no
    /// "As" form. Language-culture-en's final English (19e9426a3).
    ContactTrustNotPermitted => {
        daemon: "This app is not allowed to read the list of trusted peers on this transport daemon, so this page does not show whether the PeerId of each route is trusted.",
        embedded: "This app is not allowed to read the list of trusted peers, so this page does not show whether the PeerId of each route is trusted.",
    },
    /// Show, in place of the code: the runtime does not serve the read;
    /// no Try again.
    ShowIncompatible => {
        daemon: "The transport daemon is a different version from this app, so this device's addresses cannot be shown here. To show them, update InterWeave and the transport daemon to the same version.",
        embedded: "This version of the app cannot show this device's addresses.",
    },
    /// Show, in place of the code: this app may not read them; no Try
    /// again.
    ShowNotPermitted => {
        daemon: "This app is not allowed to read this device's addresses from this transport daemon.",
        embedded: "This app is not allowed to read this device's addresses.",
    },
    /// Peers and the add page: the runtime predates the methods.
    PeersIncompatible => {
        daemon: "The transport daemon is a different version from this app, so the list of addresses cannot be read or changed here. To use Peers, update InterWeave and the transport daemon to the same version.",
        embedded: "This version of the app cannot read or change the list of addresses.",
    },
    /// Nothing runs the transport for this profile; the window connects
    /// once it starts. On the desktop the person starts the daemon; on
    /// Android the app starts its own service.
    NotRunning => {
        daemon: "The transport daemon for this profile is not running. This window will connect when the daemon starts.",
        embedded: "The network service is not running. The app will connect when the service starts.",
    },
    /// Trust could not be read or changed: the runtime is not reachable.
    TrustUnavailable => {
        daemon: "The transport daemon cannot be reached. Nothing was changed.",
        embedded: "The network service is not running. Nothing was changed.",
    },
    /// This client may not administer trust on this runtime. Not expected
    /// on Android, where the settings hold the in-process admin port; not
    /// yet shown unreachable there (relay 01a12495).
    TrustNotPermitted => {
        daemon: "This app is not allowed to change trust on this transport daemon. Nothing was changed.",
        embedded: "This app is not allowed to change trust. Nothing was changed.",
    },
    /// The runtime refused the change: its own identity, or the list is
    /// full.
    TrustRefused => {
        daemon: "The transport daemon refused this change. Nothing was changed.",
        embedded: "The network service refused this change. Nothing was changed.",
    },
    /// The runtime and the app are not the same release, so they share no
    /// version trust needs: what helps is bringing both to one release,
    /// not trying again. Not expected on Android, one package holding
    /// both; not yet shown unreachable there.
    TrustIncompatible => {
        daemon: "The transport daemon is a different version from this app, so trust cannot be read or changed here. Nothing was changed.",
        embedded: "This version of the app cannot read or change trust. Nothing was changed.",
    },
    /// The runtime did not confirm a change, which may have been made: the
    /// list is read again. `{peer}` the exact `PeerId`, whole. Never says
    /// that nothing changed (TRANSPORT.md's outcome-unknown class).
    TrustUnconfirmed => {
        daemon: "The transport daemon did not confirm the change for {peer}. The change may have been made. The list of trusted peers is being read again.",
        embedded: "The network service did not confirm the change for {peer}. The change may have been made. The list of trusted peers is being read again.",
    },
    /// A conversation's banner while the device is offline (#304 F7): no
    /// dismiss, gone when the state leaves offline.
    OfflineBanner => {
        daemon: "InterWeave is offline: the transport daemon is not running. What you write now is sent when the transport daemon starts.",
        embedded: "InterWeave is offline: the network service is not running. What you write now is sent when the network service starts.",
    },
    /// A0 after the local runtime was unavailable (F10 A4).
    WaitingSendingUnavailable => {
        daemon: "Still sending, started {age}. Last attempt: the transport daemon was not available",
        embedded: "Still sending, started {age}. Last attempt: the network service was not available",
    },
    /// B0 with A4's problem (B4).
    WaitingMaybeUnavailable => {
        daemon: "May have reached the peer. Still sending, started {age}. Last attempt: the transport daemon was not available",
        embedded: "May have reached the peer. Still sending, started {age}. Last attempt: the network service was not available",
    },
    /// B0 with A4's problem, a post to a channel.
    WaitingMaybeUnavailableChannel => {
        daemon: "May have reached the channel. Still sending, started {age}. Last attempt: the transport daemon was not available",
        embedded: "May have reached the channel. Still sending, started {age}. Last attempt: the network service was not available",
    },
    /// Your identities, always: what the identities share on this device
    /// and who can see it (cards §5.1), its second half as identities
    /// §13 changed it for ADR-0067. Each platform's first half is cards
    /// §10's text column (Q-T4 asks which Android text stands).
    IdentitiesShareDevice => {
        daemon: "Your identities use this device's PeerId and network addresses. Someone who talks to two of your identities can see that these identities are on the same device. Anyone who sees your network traffic can also see this. To stop the people you talk to from linking two identities, use a separate InterWeave profile for each. The network can still see that both profiles are on this device. Each identity trusts its own peers. A peer that any of your identities trusts can connect to this device. That peer reaches only the identities that trust it. In a channel, a peer can post if any of your identities trusts it or if it is in this device's own list of trusted peers, whichever of your identities reads the channel.",
        embedded: "Your identities use this device's PeerId and network addresses. Someone who talks to two of your identities can see that these identities are on the same device. Anyone who sees your network traffic can also see this. On this phone, any two of your identities can be linked in this way. Each identity trusts its own peers. A peer that any of your identities trusts can connect to this device. That peer reaches only the identities that trust it. In a channel, a peer can post if any of your identities trusts it or if it is in this device's own list of trusted peers, whichever of your identities reads the channel.",
    },
}

/// The English the client shows.
///
/// Every value here was read by language-culture (relay message
/// 01a12001-199d-75d9-8e8d-cceb01ea9bbf): person-facing copy is never
/// self-authored, so a value added later ships as a placeholder its
/// author drafts and language-culture finalises. A drafted value carries
/// a line comment at the end of its line, or on the line above it when
/// the value wraps: the word PLACEHOLDER in capitals, a space, and the
/// locale in parentheses, `(en)`. This paragraph spells the mark out
/// rather than writing it, so a search for the mark finds only values.
/// The commit that takes language-culture's final text removes it, so
/// that search lists every value still a draft. The module keeps its
/// Stage 14 name, from when these words shipped unreviewed under
/// architect-cto's ruling on relay message
/// 01a0fe85-6b39-7d6e-8b2a-f0cc4280c7a8. What every value must pass is
/// structural, and the tests below hold it: no delivery label reads as
/// read, seen, processed or delivered (P6), `Unknown` connectivity never
/// reads as offline, and every template is filled by placeholder, never
/// assembled by concatenation, so a translation may reorder it.
pub mod placeholder_en {
    use super::{
        Connectivity, EntryProblem, ErrorClass, HostText, LabelKey, PeerPath, RuntimeHost,
        TrustProblem, UiText,
    };

    /// A status label.
    #[must_use]
    pub const fn label(key: LabelKey) -> &'static str {
        match key {
            LabelKey::Sending => "Sending",
            LabelKey::NotConfirmed => "Not confirmed, trying again",
            LabelKey::NeedsAttention => "Not sent, send again or cancel",
            LabelKey::NeedsAttentionMayHaveBeenReceived => {
                "May have reached the peer, send again or cancel"
            }
            LabelKey::NeedsAttentionMayHaveReachedChannel => {
                "May have reached the channel, send again or cancel"
            }
            LabelKey::AcceptedByRemoteTransport => "Accepted by remote transport",
            LabelKey::PublishedLocally => "Accepted by local transport",
            LabelKey::Cancelled => "Canceled",
            LabelKey::CancelledMayHaveBeenReceived => "Canceled, may have reached the peer",
            LabelKey::CancelledMayHaveReachedChannel => "Canceled, may have reached the channel",
            LabelKey::Unread => "Unread",
            LabelKey::ReadNotKept => "Read, not kept",
            LabelKey::Kept => "Kept",
        }
    }

    /// An error class's message (`human-client-ui.md` §12), as it reads
    /// where the runtime runs on `host`.
    #[must_use]
    pub const fn error(host: RuntimeHost, class: ErrorClass) -> &'static str {
        match class {
            ErrorClass::TransportUnavailable => match host {
                RuntimeHost::Daemon => "The transport daemon cannot be reached.",
                RuntimeHost::Embedded => "The network service is not running.",
            },
            ErrorClass::PeerNotTrusted => "This peer is not trusted for this profile.",
            ErrorClass::RouteUnavailable => "This route is not available now.",
            ErrorClass::NoNetworkPath => "This peer cannot be reached over the network now.",
            ErrorClass::Busy => "The transport is temporarily busy.",
            ErrorClass::Incompatible => "The two sides have no protocol version in common.",
            ErrorClass::TooLarge => "The message is too large to send.",
            ErrorClass::NotConfigured => "This route or channel is not configured here.",
            ErrorClass::InvalidMessage => "The message cannot be sent in this form.",
            ErrorClass::StorageUnavailable => "The message cannot be stored on this device.",
            ErrorClass::AlreadyPending => "This message is already waiting to be sent.",
            ErrorClass::EndpointInUse => "Another app or window is already using this endpoint.",
            ErrorClass::EndpointNotAvailable => "This endpoint is not available to this app.",
            ErrorClass::NotSentEndpointLimit => {
                "You already have 64 routes of this peer, the most you can have in your \
                 conversations and contacts together, so you cannot open a new route; check \
                 that this is the route you want, or send in a conversation with this peer if \
                 you have one."
            }
            ErrorClass::Internal => "Something went wrong.",
        }
    }

    /// A direct conversation's route indicator (`human-client-ui.md` §7).
    #[must_use]
    pub const fn path(path: PeerPath) -> &'static str {
        text(match path {
            PeerPath::Direct => UiText::PathDirect,
            PeerPath::Relayed => UiText::PathRelayed,
        })
    }

    /// Connectivity as `human-client-ui.md` §7 normalizes it, as it
    /// reads where the runtime runs on `host`.
    #[must_use]
    pub const fn connectivity(host: RuntimeHost, state: Connectivity) -> &'static str {
        match state {
            Connectivity::OnlineDirect => "Online, reachable directly",
            Connectivity::OnlineRelay => "Online, reachable through a relay",
            Connectivity::OnlinePartial => "Online, some peers might not reach you",
            Connectivity::Offline => match host {
                RuntimeHost::Daemon => "Offline, transport daemon not running",
                RuntimeHost::Embedded => "Offline, network service not running",
            },
            Connectivity::Unknown => "Network status not known yet",
        }
    }

    /// Any other interface text.
    #[must_use]
    pub const fn text(text: UiText) -> &'static str {
        super::ui_text_en(text)
    }

    /// An interface text that names where the runtime runs, as it reads
    /// on `host`.
    #[must_use]
    pub const fn host_text(host: RuntimeHost, text: HostText) -> &'static str {
        super::host_text_en(host, text)
    }

    /// Why trust was not read or changed, as it reads on `host`.
    #[must_use]
    pub const fn trust_problem(host: RuntimeHost, problem: TrustProblem) -> &'static str {
        match problem {
            TrustProblem::Unavailable => host_text(host, HostText::TrustUnavailable),
            TrustProblem::NotPermitted => host_text(host, HostText::TrustNotPermitted),
            TrustProblem::Refused => host_text(host, HostText::TrustRefused),
            TrustProblem::Incompatible => host_text(host, HostText::TrustIncompatible),
            TrustProblem::Internal => text(UiText::TrustFailed),
        }
    }

    /// Why a typed `PeerId` was not proposed.
    #[must_use]
    pub const fn entry_problem(problem: EntryProblem) -> &'static str {
        text(match problem {
            EntryProblem::NotAPeerId => UiText::NotAPeerId,
            EntryProblem::OwnIdentity => UiText::OwnIdentity,
            EntryProblem::AlreadyTrusted => UiText::AlreadyTrusted,
        })
    }
}

/// A `PeerId` as a view shows it in a list: its last eight characters,
/// verbatim, in the `ShortPeer` template. The full id is shown where a
/// person can read it whole (§11).
#[must_use]
pub fn short_peer(id: &str) -> String {
    let tail = &id[id.len().saturating_sub(8)..];
    fill(placeholder_en::text(UiText::ShortPeer), &[("tail", tail)])
}

/// A name as a view shows it inside other text: in a first-strong
/// isolate (U+2068 ... U+2069), so a right-to-left or mixed name cannot
/// reorder the words around it (design/2026-10-21-contact-cards.md
/// section 3; human-client-ui.md section 13). Every name a card or a
/// person can give is free of bidirectional controls, which the card's
/// name rule refuses as format characters (`check_draft`), so nothing
/// inside can close the isolate early.
#[must_use]
pub fn isolated(name: &str) -> String {
    format!("\u{2068}{}\u{2069}", crate::cluster::drawable(name))
}

/// A link's destination as a view shows it on the link's control: every
/// control character, and every character Unicode makes default-ignorable
/// -- drawn as nothing, or as a change of direction or joining -- is shown
/// as its code point, `<U+202E>`, and every other character as it is. A
/// remote sender can otherwise put a right-to-left override in a
/// destination so that the label reads as one address while the opener
/// is given another; with it shown, no directional control reorders the
/// label. Right-to-left LETTERS are laid out by the ordinary bidirectional
/// rules, as in any text. The destination itself is not changed: what
/// opens is what was sent.
#[must_use]
pub fn visible_destination(destination: &str) -> String {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(destination.len());
    for c in destination.chars() {
        if is_hidden(c) {
            // Writing to a String cannot fail.
            let _ = write!(out, "<U+{:04X}>", u32::from(c));
        } else {
            out.push(c);
        }
    }
    out
}

/// A character a channel ID refuses, as the refusal names it between its
/// quotes (design/2026-12-03-channel-join-leave.md section 5.1, step 3):
/// every code point that would show as nothing or as a blank is named by
/// its code point, `<U+00A0>` -- a control, one in [`HIDDEN`], as
/// [`visible_destination`] names them, and every space other than the
/// ASCII space (Unicode's `White_Space`), a no-break space among them --
/// and every other code point is shown as itself, so "a" and U+200D read
/// `a<U+200D>` (`a_character_is_a_cluster_and_an_invisible_one_is_named_by_its_code_point`
/// in `channels.rs`). A link's destination keeps its own naming: a space
/// there is not this rule's.
#[must_use]
pub(crate) fn visible_id_char(cluster: &str) -> String {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(cluster.len());
    for c in cluster.chars() {
        if is_hidden(c) || (c.is_whitespace() && c != ' ') {
            // Writing to a String cannot fail.
            let _ = write!(out, "<U+{:04X}>", u32::from(c));
        } else {
            out.push(c);
        }
    }
    out
}

/// Unicode's `Default_Ignorable_Code_Point` property
/// (`DerivedCoreProperties`, Unicode 16), with the interlinear annotation characters beside it:
/// what a renderer draws as nothing or applies rather than shows. A test
/// walks every range.
const HIDDEN: &[(char, char)] = &[
    ('\u{00AD}', '\u{00AD}'),
    ('\u{034F}', '\u{034F}'),
    ('\u{061C}', '\u{061C}'),
    ('\u{115F}', '\u{1160}'),
    ('\u{17B4}', '\u{17B5}'),
    ('\u{180B}', '\u{180F}'),
    ('\u{200B}', '\u{200F}'),
    ('\u{202A}', '\u{202E}'),
    ('\u{2060}', '\u{206F}'),
    ('\u{3164}', '\u{3164}'),
    ('\u{FE00}', '\u{FE0F}'),
    ('\u{FEFF}', '\u{FEFF}'),
    ('\u{FFA0}', '\u{FFA0}'),
    ('\u{FFF0}', '\u{FFFB}'),
    ('\u{1BCA0}', '\u{1BCA3}'),
    ('\u{1D173}', '\u{1D17A}'),
    ('\u{E0000}', '\u{E0FFF}'),
];

/// A control character, or one in [`HIDDEN`].
fn is_hidden(c: char) -> bool {
    c.is_control() || HIDDEN.iter().any(|&(low, high)| (low..=high).contains(&c))
}

/// The text of a count that has a form for one and a form for every
/// other count, `one` for 1 and `many` otherwise -- zero included, which no
/// caller shows (`a_count_of_one_takes_the_one_text_and_every_other_the_many`).
#[must_use]
pub const fn by_count(count: u64, one: UiText, many: UiText) -> UiText {
    if count == 1 { one } else { many }
}

/// A count as the placeholder English formats one for a `{limit}` or
/// `{left}` (identity-key §10): its digits in groups of three, a comma
/// between them, so 4096 reads "4,096"
/// (`a_count_is_grouped_by_three_with_commas`). The one locale this build
/// carries; another locale's table brings its own grouping.
#[must_use]
pub(crate) fn count_text(count: u64) -> String {
    let digits = count.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// `template` with each `{name}` replaced by its value, inserted verbatim
/// -- an id is never translated or reshaped (U4b). A name the template
/// does not hold is ignored; a placeholder left unfilled stays visible.
/// The test below holds that every template is filled by its own names;
/// that each CALL passes those names is held where the calls are, by
/// ui-slint's sweep of the rendered tree.
#[must_use]
pub fn fill(template: &str, values: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let Some(close) = after.find('}') else {
            out.push_str(&rest[open..]);
            return out;
        };
        let name = &after[..close];
        if let Some((_, value)) = values.iter().find(|(n, _)| *n == name) {
            out.push_str(value);
        } else {
            out.push_str(&rest[open..=open + 1 + close]);
        }
        rest = &after[close + 1..];
    }
    out.push_str(rest);
    out
}

/// The label for an outbound status.
#[must_use]
pub const fn outbound_label(status: &OutboundStatus) -> LabelKey {
    match status {
        OutboundStatus::Sending { .. } => LabelKey::Sending,
        OutboundStatus::Unconfirmed { .. } => LabelKey::NotConfirmed,
        OutboundStatus::NeedsAttention {
            may_have_reached: false,
            ..
        } => LabelKey::NeedsAttention,
        OutboundStatus::NeedsAttention {
            may_have_reached: true,
            ..
        } => LabelKey::NeedsAttentionMayHaveBeenReceived,
        OutboundStatus::Accepted { .. } => LabelKey::AcceptedByRemoteTransport,
        OutboundStatus::Published => LabelKey::PublishedLocally,
        OutboundStatus::Cancelled {
            may_have_reached: false,
        } => LabelKey::Cancelled,
        OutboundStatus::Cancelled {
            may_have_reached: true,
        } => LabelKey::CancelledMayHaveBeenReceived,
    }
}

/// The form of a status label for a post in a channel's conversation: the
/// two that name "the peer" say "the channel" there, every other label is
/// unchanged. [`outbound_label`] cannot choose this, it sees the status
/// alone; the caller knows the conversation's kind.
#[must_use]
pub const fn channel_label(key: LabelKey) -> LabelKey {
    match key {
        LabelKey::NeedsAttentionMayHaveBeenReceived => {
            LabelKey::NeedsAttentionMayHaveReachedChannel
        }
        LabelKey::CancelledMayHaveBeenReceived => LabelKey::CancelledMayHaveReachedChannel,
        other => other,
    }
}

/// A user-actionable error class: one stable key per message
/// `human-client-ui.md` §12 asks for. The raw code stays in diagnostics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ErrorClass {
    /// The peer is not trusted for this profile.
    PeerNotTrusted,
    /// The selected route is currently unavailable.
    RouteUnavailable,
    /// No usable network path.
    NoNetworkPath,
    /// The remote or local transport is temporarily busy.
    Busy,
    /// The local transport is unavailable.
    TransportUnavailable,
    /// The two sides do not speak a common protocol version.
    Incompatible,
    /// The message is too large to send.
    TooLarge,
    /// This route or channel is not configured for this client.
    NotConfigured,
    /// The message is not one a receiver would accept.
    InvalidMessage,
    /// Local storage cannot hold it.
    StorageUnavailable,
    /// The same message is already pending.
    AlreadyPending,
    /// This local endpoint is already owned by another client or session.
    EndpointInUse,
    /// The endpoint is not available to this client.
    EndpointNotAvailable,
    /// A send that would open a peer's 65th endpoint: the device keeps at
    /// most 64 of one peer's (HUMAN-CHAT.md's malformed rule).
    NotSentEndpointLimit,
    /// Anything else; the raw code is in diagnostics.
    Internal,
}

/// The class of a send problem a row reports.
#[must_use]
pub const fn send_problem_class(problem: SendProblem) -> ErrorClass {
    match problem {
        SendProblem::PeerUntrusted => ErrorClass::PeerNotTrusted,
        SendProblem::RouteUnavailable => ErrorClass::RouteUnavailable,
        SendProblem::NoNetworkPath => ErrorClass::NoNetworkPath,
        SendProblem::Busy => ErrorClass::Busy,
        SendProblem::ServiceUnavailable => ErrorClass::TransportUnavailable,
        SendProblem::Incompatible => ErrorClass::Incompatible,
        SendProblem::TooLarge => ErrorClass::TooLarge,
        SendProblem::NotConfigured => ErrorClass::NotConfigured,
        SendProblem::Internal => ErrorClass::Internal,
    }
}

/// Why a pending row needs the person, or `None` for a row that does
/// not: a needs-attention row shows its problem's class beside its status
/// (design/2026-10-16-android-look.md section 6, Composer), since the
/// facade will not retry it and the status alone does not say what to fix.
#[must_use]
pub const fn attention_class(status: &OutboundStatus) -> Option<ErrorClass> {
    match status {
        OutboundStatus::NeedsAttention { problem, .. } => Some(send_problem_class(*problem)),
        _ => None,
    }
}

/// The class of a send the facade refused with no row.
#[must_use]
pub const fn send_error_class(error: &SendError) -> ErrorClass {
    match error {
        SendError::TooLarge => ErrorClass::TooLarge,
        SendError::InvalidEnvelope => ErrorClass::InvalidMessage,
        SendError::NotConfigured => ErrorClass::NotConfigured,
        SendError::StorageUnavailable => ErrorClass::StorageUnavailable,
        SendError::AlreadyPending => ErrorClass::AlreadyPending,
        SendError::EndpointBound => ErrorClass::NotSentEndpointLimit,
    }
}

/// The class of a session refusal.
#[must_use]
pub const fn session_problem_class(problem: SessionProblem) -> ErrorClass {
    match problem {
        SessionProblem::EndpointInUse => ErrorClass::EndpointInUse,
        // `NotHidden`'s words for the person are the identity's own
        // state, `IdentityState::NotHidden` (`IdentityNotHidden`); the
        // session notice keeps the nearest class until that state is read
        // from the session.
        SessionProblem::NotAvailableToThisClient | SessionProblem::NotHidden => {
            ErrorClass::EndpointNotAvailable
        }
        SessionProblem::Internal => ErrorClass::Internal,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The network-off notice tells the person which button to tap by its
    /// label: the two texts are one wording, so an edit to the button's
    /// label that leaves the notice behind fails here.
    #[test]
    fn the_network_off_notice_names_the_button_as_it_reads() {
        let button = placeholder_en::text(UiText::AllowNetwork);
        assert!(
            placeholder_en::text(UiText::NetworkOffBody).contains(button),
            "{:?} does not name {button:?}",
            placeholder_en::text(UiText::NetworkOffBody)
        );
    }

    #[test]
    fn every_label_appears_once_in_all() {
        let mut keys: Vec<&str> = LabelKey::ALL.iter().map(|l| l.key()).collect();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), LabelKey::ALL.len(), "no label listed twice");
    }

    /// P6: no delivery label reads as read, seen or processed. Checked on
    /// the stable key AND the variant's name, since either is what a
    /// translator starts from.
    #[test]
    fn no_delivery_label_reads_as_read_seen_or_processed() {
        for label in LabelKey::ALL.iter().copied().filter(|l| l.is_delivery()) {
            let words = format!("{label:?} {}", label.key()).to_ascii_lowercase();
            for forbidden in ["read", "seen", "processed", "delivered"] {
                assert!(!words.contains(forbidden), "{label:?}: {forbidden}");
            }
        }
    }

    /// P6 on the words a person reads, not only the keys: no delivery
    /// label's English reads as read, seen, processed or delivered.
    #[test]
    fn no_delivery_text_reads_as_read_seen_or_processed() {
        for label in LabelKey::ALL.iter().copied().filter(|l| l.is_delivery()) {
            let words = placeholder_en::label(label).to_ascii_lowercase();
            for forbidden in ["read", "seen", "processed", "delivered"] {
                assert!(!words.contains(forbidden), "{label:?}: {words}");
            }
        }
    }

    /// `IdStartUnchecked` names the `PeerId` shown and what the press does
    /// with it, and never says that it was created or saved: the read-back
    /// that offered it could not tell (identity note section 6, A start
    /// from C4 after a failed read-back).
    #[test]
    fn start_unchecked_says_the_peer_id_shown_and_not_saved() {
        let words = placeholder_en::text(UiText::IdStartUnchecked).to_ascii_lowercase();
        assert!(words.contains("peerid"), "{words}");
        assert!(words.contains("online"), "{words}");
        for forbidden in ["creat", "save", "made", "new", "stored", "kept"] {
            assert!(!words.contains(forbidden), "{forbidden}: {words}");
        }
    }

    #[test]
    fn unknown_connectivity_never_reads_as_offline() {
        for &host in RuntimeHost::ALL {
            let unknown = placeholder_en::connectivity(host, Connectivity::Unknown);
            assert!(
                !unknown.to_ascii_lowercase().contains("offline"),
                "{unknown}"
            );
            assert!(
                placeholder_en::connectivity(host, Connectivity::Offline)
                    .to_ascii_lowercase()
                    .contains("offline"),
                "the control: Offline does say so on {host:?}"
            );
        }
    }

    /// Every error class. The exhaustive match fails to compile on a
    /// class added to the enum until it is named there; the array must
    /// gain it too, which nothing enforces.
    fn every_class() -> [ErrorClass; 15] {
        const fn listed(class: ErrorClass) -> ErrorClass {
            match class {
                ErrorClass::PeerNotTrusted
                | ErrorClass::RouteUnavailable
                | ErrorClass::NoNetworkPath
                | ErrorClass::Busy
                | ErrorClass::TransportUnavailable
                | ErrorClass::Incompatible
                | ErrorClass::TooLarge
                | ErrorClass::NotConfigured
                | ErrorClass::InvalidMessage
                | ErrorClass::StorageUnavailable
                | ErrorClass::AlreadyPending
                | ErrorClass::EndpointInUse
                | ErrorClass::EndpointNotAvailable
                | ErrorClass::NotSentEndpointLimit
                | ErrorClass::Internal => class,
            }
        }
        [
            ErrorClass::PeerNotTrusted,
            ErrorClass::RouteUnavailable,
            ErrorClass::NoNetworkPath,
            ErrorClass::Busy,
            ErrorClass::TransportUnavailable,
            ErrorClass::Incompatible,
            ErrorClass::TooLarge,
            ErrorClass::NotConfigured,
            ErrorClass::InvalidMessage,
            ErrorClass::StorageUnavailable,
            ErrorClass::AlreadyPending,
            ErrorClass::EndpointInUse,
            ErrorClass::EndpointNotAvailable,
            ErrorClass::NotSentEndpointLimit,
            ErrorClass::Internal,
        ]
        .map(listed)
    }

    /// Every class, state and host text, as `host` reads it: what the
    /// platform-value tests walk. A `Connectivity` variant fails to
    /// compile until `state` names it, and an `ErrorClass` one until
    /// `every_class` does; each array must gain it too, which nothing
    /// enforces.
    fn host_dependent(host: RuntimeHost) -> Vec<&'static str> {
        const fn state(state: Connectivity) -> Connectivity {
            match state {
                Connectivity::OnlineDirect
                | Connectivity::OnlineRelay
                | Connectivity::OnlinePartial
                | Connectivity::Offline
                | Connectivity::Unknown => state,
            }
        }
        let classes = every_class();
        let states = [
            Connectivity::OnlineDirect,
            Connectivity::OnlineRelay,
            Connectivity::OnlinePartial,
            Connectivity::Offline,
            Connectivity::Unknown,
        ];
        let mut texts: Vec<&str> = classes
            .iter()
            .map(|c| placeholder_en::error(host, *c))
            .collect();
        texts.extend(
            states
                .iter()
                .map(|s| placeholder_en::connectivity(host, state(*s))),
        );
        texts.extend(
            HostText::ALL
                .iter()
                .map(|t| placeholder_en::host_text(host, *t)),
        );
        texts
    }

    /// The punctuation the status templates are written around: a
    /// status fills `{status}` before a comma or a period the template
    /// adds, so no status ends with one; an error class fills `{reason}`
    /// last, so each is a sentence with its own period (`ItemWithReason`,
    /// `AnnounceOwnStatusReason`, `NotSent`, `Refused`).
    #[test]
    fn statuses_end_bare_and_every_reason_ends_with_a_period() {
        // Listed by hand: a waiting text added later is not walked here
        // until it is added.
        let waiting = [
            UiText::WaitingSending,
            UiText::WaitingSendingNoPath,
            UiText::WaitingSendingRoute,
            UiText::WaitingSendingBusy,
            UiText::WaitingSendingBusyChannel,
            UiText::WaitingMaybe,
            UiText::WaitingMaybeChannel,
            UiText::WaitingMaybeBusyChannel,
            UiText::WaitingMaybeNoPath,
            UiText::WaitingMaybeRoute,
            UiText::WaitingMaybeBusy,
            UiText::UnreadAlsoKept,
        ]
        .map(placeholder_en::text);
        for &host in RuntimeHost::ALL {
            let unavailable = [
                HostText::WaitingSendingUnavailable,
                HostText::WaitingMaybeUnavailable,
                HostText::WaitingMaybeUnavailableChannel,
            ]
            .map(|t| placeholder_en::host_text(host, t));
            let statuses = LabelKey::ALL
                .iter()
                .map(|l| placeholder_en::label(*l))
                .chain(waiting)
                .chain(unavailable);
            for status in statuses {
                assert!(!status.ends_with('.'), "{host:?}: {status}");
            }
            for class in every_class() {
                let reason = placeholder_en::error(host, class);
                assert!(
                    reason.ends_with('.') && !reason.ends_with(".."),
                    "{host:?} {class:?}: {reason}"
                );
            }
        }
    }

    /// Android has no daemon (relay 01a12495): no text it can show names
    /// one. The desktop's do, the control that the walk reaches them.
    #[test]
    fn no_embedded_text_names_a_daemon() {
        for text in host_dependent(RuntimeHost::Embedded) {
            assert!(!text.to_ascii_lowercase().contains("daemon"), "{text}");
        }
        assert!(
            host_dependent(RuntimeHost::Daemon)
                .iter()
                .filter(|t| t.contains("transport daemon"))
                .count()
                >= 8,
            "the control: the desktop names its daemon"
        );
    }

    /// The add form's and Your identities' texts tell the person what
    /// they can do, and never name the first identity's seed or the
    /// daemon the add asks (identities §13, `IdentityAddWaitsSeed`: "nor
    /// name the seed or the daemon"), on either host. Mutation: "the
    /// daemon" written into `IdentityAddWaitsSeed`.
    #[test]
    fn no_add_text_names_the_seed_or_the_daemon() {
        let add = [
            UiText::IdentitiesUnlisted,
            UiText::IdentityDefault,
            UiText::IdentityInFront,
            UiText::AddIdentity,
            UiText::AddAnotherIdentity,
            UiText::IdentityLimit,
            UiText::AddIdentityTitle,
            UiText::IdentityNewNote,
            UiText::CreateIdentity,
            UiText::IdentityAlias,
            UiText::CopyAlias,
            UiText::CopyAliasName,
            UiText::AliasCopied,
            UiText::AliasNotCopied,
            UiText::ConfirmIdentityAdded,
            UiText::IdentityAddFailed,
            UiText::IdentityAddUnknown,
            UiText::IdentityAddNotFinished,
            UiText::IdentityAddKeyGone,
            UiText::IdentityCardNotSaved,
            UiText::IdentityAddWaitsSeed,
            UiText::IdentityAddChecking,
            UiText::IdentityAddPhotoPreparing,
            UiText::IdentityCreating,
            UiText::BackToIdentities,
            UiText::BackToCard,
            UiText::IdentityOptions,
        ]
        .map(placeholder_en::text);
        for &host in RuntimeHost::ALL {
            let shared = placeholder_en::host_text(host, HostText::IdentitiesShareDevice);
            for text in add.iter().chain([&shared]) {
                let lower = text.to_lowercase();
                assert!(
                    !lower.contains("seed") && !lower.contains("daemon"),
                    "{host:?}: {text}"
                );
            }
        }
    }

    /// Make default's and the default's texts never say "label", which
    /// ADR-0067 retired (identities §13, `IdentityDefaultHelp`,
    /// `ConfirmDefaultSetOne`, `IdentityNoDefault`: "never 'label'"); the
    /// forms shown with one identity held never say "identity" (cards
    /// §10, `ConfirmDefaultSetOne` and `IdentityChangeFailed`); and every
    /// refusal's form says that nothing was changed. Mutation: cards
    /// §10's `ConfirmDefaultSetOne`, "without using your label", written
    /// back.
    #[test]
    fn no_default_text_says_label_and_no_one_identity_form_says_identity() {
        let default = [
            UiText::MakeDefault,
            UiText::IdentityIsDefault,
            UiText::IdentityDefaultHelp,
            UiText::ConfirmDefaultSet,
            UiText::ConfirmDefaultSetOne,
            UiText::IdentityDefaultNeedsOn,
            UiText::IdentityNoDefault,
            UiText::IdentityNoDefaultOne,
            UiText::IdentityRemoveDefault,
            UiText::IdentityChangeFailedDefaultOne,
            UiText::IdentityChangeFailedDefault,
            UiText::IdentityChangingOne,
            UiText::IdentityChangeUnknownDefaultOne,
            UiText::IdentityChangeUnknownDefault,
        ];
        for text in default.map(placeholder_en::text) {
            assert!(!text.to_lowercase().contains("label"), "{text}");
        }
        let one = [
            UiText::ConfirmDefaultSetOne,
            UiText::IdentityNoDefaultOne,
            UiText::IdentityChangeFailedDefaultOne,
            UiText::IdentityChangingOne,
            UiText::IdentityChangeUnknownDefaultOne,
        ];
        for text in one.map(placeholder_en::text) {
            assert!(!text.to_lowercase().contains("identit"), "{text}");
        }
        let refused = [
            UiText::IdentityChangeFailedDefaultOne,
            UiText::IdentityChangeFailedDefault,
            UiText::IdentityChangeFailedRemove,
            UiText::IdentityChangeFailedOff,
            UiText::IdentityChangeFailedOn,
            UiText::KeyReplaceRefused,
            UiText::KeyReplaceRefusedFinish,
        ];
        for text in refused.map(placeholder_en::text) {
            assert!(text.ends_with(" Nothing was changed."), "{text}");
        }
    }

    /// A change whose answer and read back were both lost says neither
    /// that nothing was changed nor that it was, and that the page will
    /// show which (cards §10, `IdentityChangeUnknown`: "must not say that
    /// nothing was changed, nor that it was; must say the page will show
    /// which"). Mutation: `IdentityChangeFailedDefault`'s "Nothing was
    /// changed." written into `IdentityChangeUnknownDefault`.
    #[test]
    fn a_change_not_known_never_says_whether_anything_changed() {
        for text in [
            UiText::IdentityChangeUnknownDefaultOne,
            UiText::IdentityChangeUnknownDefault,
            UiText::IdentityChangeUnknownOff,
            UiText::IdentityChangeUnknownOn,
        ]
        .map(placeholder_en::text)
        {
            let lower = text.to_lowercase();
            assert!(!lower.contains("was changed"), "{text}");
            assert!(lower.starts_with("could not tell whether"), "{text}");
            assert!(
                text.ends_with(" This page shows the result once it is known."),
                "{text}"
            );
        }
    }

    /// A Remove that did not finish after its rows were deleted, or whose
    /// answer was lost, may leave the list a moment later, so its texts
    /// never say the identity is still here, that Remove again finishes
    /// it, or that waiting does (identities §13,
    /// `IdentityRemoveUnfinishedRows` and `IdentityPartlyRemoved`); the
    /// control is the Remove that stopped before its rows, which says
    /// both. Mutation: `IdentityRemoveUnfinished`'s last two sentences
    /// written into `IdentityRemoveUnfinishedRows`.
    #[test]
    fn no_remove_left_unfinished_says_remove_again_finishes_it() {
        for text in [
            UiText::IdentityRemoveUnfinishedRows,
            UiText::IdentityPartlyRemoved,
        ]
        .map(placeholder_en::text)
        {
            let lower = text.to_lowercase();
            for promise in ["still here", "to finish", "right now", "try again later"] {
                assert!(!lower.contains(promise), "{promise}: {text}");
            }
        }
        let control = placeholder_en::text(UiText::IdentityRemoveUnfinished);
        assert!(control.contains("still here") && control.contains("Remove again to finish"));
    }

    /// Every template is filled by name, and filling leaves no
    /// placeholder behind: a template is one string a translation may
    /// reorder, never pieces joined in code (U4b).
    #[test]
    fn every_template_is_filled_by_name() {
        let values = [
            ("count", "3"),
            ("route", "human"),
            ("author", "…abcd1234"),
            ("status", "Unread"),
            ("body", "hi"),
            ("reason", "busy"),
            ("kind", "Channel"),
            ("unread", "2 unread"),
            ("preview", "You: hi"),
            ("time", "01:18"),
            ("message", "hi"),
            ("month", "Oct"),
            ("day", "9"),
            ("weekday", "Thursday"),
            ("year", "2025"),
            ("hour", "01"),
            ("minute", "18"),
            ("tail", "abcd1234"),
            ("peer", "…abcd1234"),
            ("destination", "https://example.org/a"),
            ("alt", "a cat"),
            ("conversation", "…abcd1234 / human"),
            ("first", "New message from …abcd1234."),
            ("rest", "Your message: Sent."),
            ("n", "7"),
            ("age", "3 hours ago"),
            ("name", "Ada Lovelace"),
            ("contact", "Ada"),
            ("date", "24 October 2026"),
            ("title", "Ada"),
            ("other", "Bea"),
            ("routetitle", "…abcd1234 / human"),
            ("old", "0123456789abcdef"),
            ("new", "fedcba9876543210"),
            ("max", "64"),
            ("count", "2"),
            ("percent", "53%"),
            ("line", "/ip4/192.168.1.20/tcp/4001/p2p/x"),
            ("identity", "Ada"),
            ("front", "Grace"),
            ("short", "…abcd1234"),
            ("alias", "anna-rossi"),
            ("limit", "4,096"),
            ("channel", "#test.one"),
            ("char", "é"),
            ("position", "5"),
            ("left", "4"),
            ("action", "Undo"),
            (
                "path",
                "/home/ada/.local/state/interweave/default/identity-keys",
            ),
        ];
        for text in UiText::ALL {
            let filled = fill(placeholder_en::text(*text), &values);
            assert!(!filled.contains('{'), "{text:?}: {filled}");
        }
        for &host in RuntimeHost::ALL {
            for text in HostText::ALL {
                let filled = fill(placeholder_en::host_text(host, *text), &values);
                assert!(!filled.contains('{'), "{host:?} {text:?}: {filled}");
            }
        }
        assert_eq!(fill("route: {route}", &[("route", "a{b}")]), "route: a{b}");
        assert_eq!(
            fill("{missing}", &[]),
            "{missing}",
            "an unfilled one stays visible"
        );
    }

    #[test]
    fn a_destinations_hidden_characters_are_shown_and_the_rest_kept() {
        assert_eq!(
            visible_destination("https://evil.example/#\u{202E}elpmaxe.knab//:sptth"),
            "https://evil.example/#<U+202E>elpmaxe.knab//:sptth",
            "an override reads as its code point"
        );
        // Named apart from the table, at least one from each of its ranges,
        // so a range dropped from it or narrowed at an end fails here.
        let mut every: Vec<char> = vec![
            '\u{0007}',
            '\u{009F}',
            '\u{00AD}',
            '\u{034F}',
            '\u{061C}',
            '\u{115F}',
            '\u{1160}',
            '\u{17B4}',
            '\u{17B5}',
            '\u{180B}',
            '\u{180F}',
            '\u{200B}',
            '\u{200E}',
            '\u{200F}',
            '\u{202A}',
            '\u{202D}',
            '\u{2060}',
            '\u{2066}',
            '\u{2069}',
            '\u{206F}',
            '\u{3164}',
            '\u{FE00}',
            '\u{FE0F}',
            '\u{FEFF}',
            '\u{FFA0}',
            '\u{FFF0}',
            '\u{FFF9}',
            '\u{FFFB}',
            '\u{1BCA0}',
            '\u{1BCA3}',
            '\u{1D173}',
            '\u{1D17A}',
            '\u{E0000}',
            '\u{E0041}',
            '\u{E0100}',
            '\u{E0FFF}',
        ];
        for &(low, high) in HIDDEN {
            every.extend([low, high]);
            if let Some(middle) = char::from_u32(u32::midpoint(u32::from(low), u32::from(high))) {
                every.push(middle);
            }
        }
        for hidden in every {
            let shown = visible_destination(&format!("https://a.example/{hidden}x"));
            assert!(
                !shown.contains(hidden) && shown.contains("<U+"),
                "{:04X} is shown: {shown}",
                u32::from(hidden)
            );
        }
        let ordinary = "https://bücher.example/straße?q=日本&x=1#a-b_c~d";
        assert_eq!(
            visible_destination(ordinary),
            ordinary,
            "letters of any script stay as they are"
        );
    }

    #[test]
    fn a_short_peer_is_the_ids_tail_verbatim() {
        assert_eq!(short_peer("12D3KooWABCDEFGH12345678"), "…12345678");
        assert_eq!(short_peer("abc"), "…abc");
    }

    /// Pairs that read the same in English, each with its reason: one
    /// word with two meanings, which another language may need two words
    /// for, or one statement that two screens own, kept as two keys so
    /// each screen's row can change apart.
    const ONE_ENGLISH_WORD: &[(UiText, UiText)] = &[
        // The trust settings' heading, a noun; step two's button, a verb.
        (UiText::TrustHeading, UiText::TrustThisPeer),
        // A conversation's details panel; the P-up notice's action, which
        // opens the Trust page's line (unlock note section 7).
        (UiText::Details, UiText::UnlockPendingDetails),
        // What the words do not restore: one statement with one meaning
        // on C1, S1 and R1 (the identity note's section 9 rows;
        // language-culture-en, REPLY 01a2058a).
        (UiText::IdC1Point5, UiText::IdR1Settings),
        // A Peers row's control, which takes an address; the identity
        // Remove dialog's primary, which takes an identity and cannot be
        // undone: one English verb, two keys a translation may tell apart.
        (UiText::RemoveAddress, UiText::IdentityRemoveConfirm),
        // The first line of the list of what goes, in the store's discard
        // and in the identity Remove dialog: one heading, two dialogs.
        (UiText::DiscardStoreLosesOne, UiText::IdentityRemoveLoses),
        // The identity flow's Done, which goes on; the share-again list's,
        // which closes the list and lets its rows go (identity-key §5.4).
        (UiText::IdDone, UiText::KeyShareAgainDone),
        // Details' label above a channel's whole id; the Join page's field,
        // which takes one: one noun, two places a translation may tell apart.
        (UiText::DetailsChannelId, UiText::ChannelIdField),
        // Close of any page or sheet; the Join page's back arrow, which
        // closes it without joining (channel join §9).
        (UiText::Close, UiText::JoinClose),
        // A trust step's done line; a contact's route row's trust in words
        // (contact-cards design section 6.3).
        (UiText::TrustStepDone, UiText::ContactRouteTrusted),
        // A month's short name in a row's date; its full name in DateFull.
        // English does not shorten May; another language may.
        (UiText::May, UiText::MayFull),
    ];

    #[test]
    fn every_ui_text_appears_once_in_all() {
        for (a, b) in ONE_ENGLISH_WORD {
            assert_eq!(placeholder_en::text(*a), placeholder_en::text(*b));
        }
        for &host in RuntimeHost::ALL {
            let mut texts: Vec<&str> = UiText::ALL
                .iter()
                .filter(|t| !ONE_ENGLISH_WORD.iter().any(|(_, b)| b == *t))
                .map(|t| placeholder_en::text(*t))
                .chain(
                    HostText::ALL
                        .iter()
                        .map(|t| placeholder_en::host_text(host, *t)),
                )
                .collect();
            texts.sort_unstable();
            let n = texts.len();
            texts.dedup();
            assert_eq!(
                texts.len(),
                n,
                "no two interface texts read the same on {host:?}"
            );
        }
    }

    #[test]
    fn a_count_is_grouped_by_three_with_commas() {
        for (n, text) in [
            (0, "0"),
            (4, "4"),
            (999, "999"),
            (4_096, "4,096"),
            (5_904, "5,904"),
            (100_000, "100,000"),
            (1_234_567, "1,234,567"),
        ] {
            assert_eq!(count_text(n), text);
        }
    }

    #[test]
    fn every_trust_problem_reads_apart() {
        // An exhaustive match: a variant added to `TrustProblem` fails to
        // compile here until `listed` names it. The compiler does not see the
        // array below; add the variant there too, and raise the count.
        const fn listed(problem: TrustProblem) -> TrustProblem {
            match problem {
                TrustProblem::Unavailable
                | TrustProblem::NotPermitted
                | TrustProblem::Refused
                | TrustProblem::Incompatible
                | TrustProblem::Internal => problem,
            }
        }
        for &host in RuntimeHost::ALL {
            let mut texts: Vec<&str> = [
                TrustProblem::Unavailable,
                TrustProblem::NotPermitted,
                TrustProblem::Refused,
                TrustProblem::Incompatible,
                TrustProblem::Internal,
            ]
            .map(|p| placeholder_en::trust_problem(host, listed(p)))
            .to_vec();
            texts.sort_unstable();
            texts.dedup();
            assert_eq!(
                texts.len(),
                5,
                "each problem says its own cause on {host:?}"
            );
        }
    }

    #[test]
    fn channel_label_maps_only_the_two_peer_forms() {
        assert_eq!(
            channel_label(LabelKey::CancelledMayHaveBeenReceived),
            LabelKey::CancelledMayHaveReachedChannel
        );
        assert_eq!(
            channel_label(LabelKey::NeedsAttentionMayHaveBeenReceived),
            LabelKey::NeedsAttentionMayHaveReachedChannel
        );
        for key in LabelKey::ALL {
            let said = placeholder_en::label(channel_label(*key));
            assert!(
                !said.contains("peer"),
                "{key:?} says the peer on a channel post"
            );
        }
    }

    #[test]
    fn may_have_reached_gets_its_own_labels() {
        assert_ne!(
            outbound_label(&OutboundStatus::Cancelled {
                may_have_reached: true
            }),
            outbound_label(&OutboundStatus::Cancelled {
                may_have_reached: false
            })
        );
        assert_ne!(
            outbound_label(&OutboundStatus::NeedsAttention {
                problem: SendProblem::Busy,
                may_have_reached: true
            }),
            outbound_label(&OutboundStatus::NeedsAttention {
                problem: SendProblem::Busy,
                may_have_reached: false
            })
        );
    }

    #[test]
    fn endpoint_in_use_keeps_its_own_class() {
        assert_eq!(
            session_problem_class(SessionProblem::EndpointInUse),
            ErrorClass::EndpointInUse
        );
        assert_ne!(
            session_problem_class(SessionProblem::NotAvailableToThisClient),
            ErrorClass::EndpointInUse
        );
    }

    /// A text with a form for one takes it for 1 and the other form for
    /// every other count. Mutation: `count <= 1`.
    #[test]
    fn a_count_of_one_takes_the_one_text_and_every_other_the_many() {
        let pick = |count| super::by_count(count, UiText::ReadNotShownOne, UiText::ReadNotShown);
        assert_eq!(pick(1), UiText::ReadNotShownOne);
        for count in [0, 2, u64::MAX] {
            assert_eq!(pick(count), UiText::ReadNotShown, "{count}");
        }
    }

    #[test]
    fn a_name_is_isolated_with_a_character_past_the_cluster_bound_replaced() {
        let past = format!("a{}", "\u{301}".repeat(40));
        assert_eq!(
            super::isolated(&format!("Ann {past}")),
            "\u{2068}Ann \u{FFFD}\u{2069}"
        );
        assert_eq!(super::isolated("Ann"), "\u{2068}Ann\u{2069}");
    }
}
