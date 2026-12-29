// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! A card a page sets aside as damaged, on the desktop
//! (design/2026-10-27-start-window.md section 6.1 and section 10, item
//! 13b), read over AT-SPI as a screen reader reads the window. Each card
//! is planted while the client is stopped, as a peer's card the drain
//! committed unread: a real signed card (`card`), from a sender that is a
//! contact on an accepted route recording the card's key, whose key the
//! case then changes in the store, the damage no writer makes
//! (`plant_damage`; app-core's `damaged_card_context` does the same
//! in-process). The store refuses every card on a damaged route, so each
//! conversation's cards are on a route of their own.
//!
//! The cases by 13b's letters: (a) and (b), (d), (e) in the narrow and in
//! the wide layout, and (h) run the shipped client. (c) and (g) make the
//! running client list the conversation summaries again, as the client's
//! `UnreadInStore` event does, which only the hooked client can be made
//! to do: SIGUSR2 (`apps/human-desktop/src/relist.rs`), whose line on
//! standard error the case waits for. Those two are ignored in the
//! suite's run; a run that names the hooked client in
//! `INTERWEAVE_HOOKED_DESKTOP` runs them, as CI's `desktop hooked cases`
//! job does (its case list in `.github/workflows/ci.yml`).
//!
//! What this does NOT prove: (f), the window remade over a running
//! process, which is Android's (a desktop window is not remade); that
//! the page fetched again in (b) was fetched at all -- the store holds
//! nothing older, and nothing the window exports tells a fetch that
//! changes no count from none, so (b) shows only that no count changed;
//! where (e)'s empty-conversation offer stands on the screen -- (e) reads
//! its line and its Share a card over AT-SPI, and ui-slint's
//! `tests/cards.rs` holds where it is drawn; (a)'s and
//! (d)'s "focus as section 7's row for a count reaching zero" -- where
//! focus stands when the page comes is a race these runs cannot pin (on
//! CI it was on the line, on the oldest row, and on a row below it), so
//! no case here checks where focus lands, and the rule stands on
//! `crates/human/ui-slint/tests/window.rs`'
//! `focus_on_the_line_at_zero_goes_to_the_row_below`; on a run where the
//! page comes before any read shows the line (seen on CI), the line's
//! count before the page; a screen reader's own speech (announcements
//! are read off the bus).

use std::time::Duration;

use interweave_human_store::key_custody::FilesystemCustody;
use interweave_human_store::{
    AcceptedCard, AppMessageId, HumanStore, InboundKind, InboundOrigin, NewInbound, StoreOptions,
};
use interweave_human_ui_model::{UiText, by_count, fill, placeholder_en, short_peer};
use interweave_transport_api::{MediaType, TransportIdentity};

use crate::a11y::{Bus, Element, FocusMoves, Window, describe};
use crate::common::{Home, PATIENCE, human, package_binary};
use crate::display::{self, Hand};
use crate::harness::{self as app, App, until_lease};
use crate::moving_races::hooked_binary;
use crate::world::{Peer, Seeded, World, seed_inbound, two_daemons, until_rows, wall_ms};

/// The rows the opening's page brings: the facade's page of records
/// (app-core `listing::PAGE_RECORDS`). A row older than this many newer
/// ones is past the first page.
const PAGE: u64 = 64;

/// The media type a card is received under.
const MEDIA: &str = "application/vnd.interweave-human-chat+json;v=2";

/// A route key other than every card's: the damage.
const DAMAGED_KEY: &str = "x'0707070707070707070707070707070707070707070707070707070707070707'";

/// What the client logs when a page sets a card aside: the problem
/// `UnreadNotListed` with its class (`human-desktop`'s app.rs).
const SET_ASIDE_LINE: &str = "unread messages could not be read again: Corrupt";

/// The head of every line the client logs for the problem
/// `UnreadNotListed`, whatever its class.
const NOT_LISTED_LINE: &str = "unread messages could not be read again: ";

/// The line the hooked client says once a relist's updates are handed to
/// the window and every identity listed its summaries again
/// (`apps/human-desktop/src/relist.rs`, `LISTED_AGAIN` after the
/// window's `human-desktop: `).
const LISTED_AGAIN: &str = "human-desktop: test-hooks: summaries listed again (UnreadInStore)";

/// What every line a relist says starts with, whatever came of it
/// (`relist.rs`'s `what_came_of`: listed again, not listed again with
/// its failure, or nothing to list).
const RELIST_SAID: [&str; 3] = [
    LISTED_AGAIN,
    "human-desktop: test-hooks: summaries not listed again: ",
    "human-desktop: test-hooks: nothing to list",
];

/// Conversation "A" of the design's store, and "B" and "C": no daemon of
/// the world, since the store does not ask who is reachable. (g)'s B is
/// the world's own peer instead, which delivers its card live.
const A: &str = "12D3KooWK99VoVxNE7XzyBwXEzW7xhK7Gpv85r9F3V3fyKSUKPH5";
const B: &str = "12D3KooWDpJ7As7BWAwRMfu1VU2WCqNjvq387JEYKDBj4kx6nXTN";
const C: &str = "12D3KooWJWoaqZhDaoEFshF7Rh1bpY9ohihFhzcW6d69Lr2NASuq";

fn peer(id: &str) -> TransportIdentity {
    TransportIdentity::parse(id).expect("a PeerId")
}

fn text(key: UiText) -> &'static str {
    placeholder_en::text(key)
}

/// `s` without the first-strong isolates a contact's name is drawn in.
fn plain(s: &str) -> String {
    s.chars()
        .filter(|c| !matches!(c, '\u{2068}' | '\u{2069}'))
        .collect()
}

/// A real signed card for `from`'s own route, as a peer sends it, under
/// application id `serial`; signed by a TEST-ONLY key
/// (`interweave_test_support::endpoint_keys`). Its identity key, which
/// the route records until the damage changes it.
fn card(serial: u64, from: &TransportIdentity) -> (String, String, [u8; 32]) {
    use ed25519_dalek::Signer as _;
    let key = interweave_test_support::endpoint_keys::signing_key("human");
    let id = format!("{serial:032x}");
    let card = interweave_human_chat_protocol::build_card(
        &id,
        interweave_human_chat_protocol::CardDraft {
            name: "Pia",
            surname: None,
            photo: None,
        },
        key.verifying_key().to_bytes(),
        interweave_human_chat_protocol::CardRoute {
            source_peer: from,
            source_endpoint: &human(),
        },
        Some(wall_ms()),
        |m| key.sign(m).to_bytes(),
    )
    .expect("a card within bounds");
    (id, card, key.verifying_key().to_bytes())
}

fn open_store(home: &Home) -> HumanStore {
    HumanStore::open_profile(
        &home.paths,
        &FilesystemCustody,
        &human(),
        StoreOptions::default(),
    )
    .expect("the app's store")
}

/// Commit each of `cards` -- its sender, its serial and when it was
/// received -- unread in the app's store under `home`, while the app is
/// stopped, as the drain commits a received card.
fn seed_cards(home: &Home, cards: &[(&TransportIdentity, u64, u64)]) {
    let mut store = open_store(home);
    for (from, serial, received_at) in cards {
        let (id, card, _) = card(*serial, from);
        store
            .commit_unread_inbound(&NewInbound {
                app_message_id: AppMessageId::parse(id).expect("an id"),
                origin: InboundOrigin {
                    peer: (*from).clone(),
                    endpoint: Some(human()),
                    channel: None,
                },
                media_type: Some(MediaType::parse(MEDIA).expect("a media type")),
                payload: card.into_bytes(),
                received_at: *received_at,
                kind: InboundKind::Card,
            })
            .expect("committed unread");
    }
}

/// Make each of `senders` -- its `PeerId` and its contact's name -- a
/// contact on an accepted route recording the cards' key, then damage
/// that route alone: its recorded key made one no card carries. Exactly
/// one route row changes per sender, or the plant is not what the case
/// claims.
fn plant_damage(home: &Home, senders: &[(&TransportIdentity, &str)]) {
    {
        let mut store = open_store(home);
        for (from, name) in senders {
            let (_, _, key) = card(0, from);
            store
                .accept_card(
                    &AcceptedCard {
                        peer: from,
                        endpoint: &human(),
                        name,
                        surname: None,
                        identity_key: key,
                        photo: None,
                    },
                    wall_ms(),
                )
                .expect("a route recording the card's key");
        }
    }
    let conn =
        interweave_human_store::at_rest::open_writable_for_tests(&home.paths, &FilesystemCustody)
            .expect("the encrypted store opens under its key");
    for (from, _) in senders {
        let changed = conn
            .execute(
                &format!(
                    "UPDATE contact_routes SET identity_key = {DAMAGED_KEY} WHERE peer_id = ?1"
                ),
                [from.as_str()],
            )
            .expect("planted");
        assert_eq!(changed, 1, "one route of {} damaged", from.as_str());
    }
}

/// `count` texts from `from`, serials from `first`, received from `at`
/// on -- newer than any card a case plants before `at` -- unread, or
/// read and kept when `kept`.
fn seed_texts(home: &Home, from: &TransportIdentity, first: u64, count: u64, at: u64, kept: bool) {
    let texts: Vec<String> = (0..count).map(|n| format!("text {}", first + n)).collect();
    let rows: Vec<Seeded<'_>> = (0..count)
        .zip(&texts)
        .map(|(n, text)| Seeded {
            peer: from,
            serial: first + n,
            text: Some(text),
            received_at: at + n,
            kept,
        })
        .collect();
    seed_inbound(home, &rows);
}

/// The client `binary` on `world`'s side A: started, holding its lease,
/// its window on the AT-SPI bus and given the focus.
async fn started<'b>(
    world: &World,
    bus: &'b Bus,
    binary: Option<&std::path::Path>,
) -> (App, Window<'b>) {
    let client = match binary {
        Some(binary) => app::start_binary(binary, &world.a, &[]),
        None => app::start(&world.a),
    };
    until_lease(&world.a.binding(), true, &client).await;
    let window = bus.window_of(client.child.id(), || client.log()).await;
    display::focus(client.child.id(), || client.log()).await;
    (client, window)
}

/// Chats' row for the conversation with `peer`, titled by its contact's
/// `name` or, with none, its short `PeerId`.
fn chat_row<'a>(peer: &'a TransportIdentity, name: &'a str) -> impl Fn(&Element) -> bool + 'a {
    move |e| {
        let title = plain(&e.name);
        e.role == "list item"
            && (title == name || title == short_peer(peer.as_str()))
            && e.actions.iter().any(|a| a == "click")
    }
}

/// The unread count `row` says, 0 when it says none.
fn badge(row: &Element) -> u64 {
    let template = text(UiText::UnreadCount);
    let tail = &template[template.find('}').expect("a count") + 1..];
    row.description
        .split(tail)
        .next()
        .filter(|_| row.description.contains(tail))
        .and_then(|head| head.rsplit(|c: char| !c.is_ascii_digit()).next())
        .and_then(|n| n.parse().ok())
        .unwrap_or(0)
}

/// `peer`'s row once its badge reads `count`.
async fn until_badge(
    window: &Window<'_>,
    client: &App,
    (peer, name): (&TransportIdentity, &str),
    count: u64,
) -> Element {
    let row = chat_row(peer, name);
    window
        .until(
            &format!("{count} unread on {name}'s row"),
            |e| row(e) && badge(e) == count,
            || client.log(),
        )
        .await
}

/// Chats' closing line with `count`.
fn not_shown(count: u64) -> String {
    fill(
        text(by_count(
            count,
            UiText::RowsNotShownOne,
            UiText::RowsNotShown,
        )),
        &[("count", &count.to_string())],
    )
}

/// Any `RowsNotShown` line, of one row or more.
fn any_not_shown(e: &Element) -> bool {
    let template = text(UiText::RowsNotShown);
    let tail = &template[template.find('}').expect("a count") + 1..];
    e.name.ends_with(tail) || e.name == text(UiText::RowsNotShownOne)
}

/// Any `EarlierUnread` line.
fn any_earlier_unread(e: &Element) -> bool {
    let template = text(UiText::EarlierUnread);
    let head = &template[..template.find('{').expect("a count")];
    e.name.starts_with(head)
}

/// Any message item whose body is `body`: its label is `UiText::Item`,
/// "{author}: {body}. {status}, {time}".
fn message(body: &str) -> impl Fn(&Element) -> bool + '_ {
    move |e| e.actions == ["click"] && row(body)(e)
}

/// [`message`] without its action: what a focus move is matched on, as
/// the node read on its move can be new, and the adapter puts its actions
/// on the bus after its name (`Window::activate`'s doc).
fn row(body: &str) -> impl Fn(&Element) -> bool + '_ {
    move |e| e.role == "list item" && e.name.contains(&format!(": {body}. "))
}

/// The open conversation paged to its top as a keyboard reaches it: from
/// the message field, focus moved back one key at a time until it lands
/// on an element `reached` accepts, and until that element is in view --
/// focus moved onto the top edge loads the page above (section 5). Each
/// key's move is heard on the bus before the next key is pressed
/// ([`FocusMoves`]): a walk that pressed on a read of the tree stepped
/// past `text 100` and around the window to the message field, twice on
/// CI (j293). Answers the moves heard, for a caller's next key. Fails
/// when focus never lands there.
async fn page_to_top(
    window: &Window<'_>,
    client: &App,
    what: &str,
    reached: impl Fn(&Element) -> bool,
) -> FocusMoves {
    let field = window
        .until(
            "the message field",
            |e| e.role == "entry" && e.name == text(UiText::Composer),
            || client.log(),
        )
        .await;
    let (x, y, w, h) = window.extents(&field).await;
    let pid = client.child.id();
    let mut moves = window.focus_moves().await;
    tokio::task::block_in_place(|| {
        Hand::new().click(pid, x + w / 2, y + h / 2);
    });
    let deadline = tokio::time::Instant::now() + PATIENCE;
    while window.focused_now(&field).await != Some(true) {
        assert!(
            tokio::time::Instant::now() < deadline,
            "the click never focused the message field\n{}",
            client.log()
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    moves.settle(MOVE_QUIET).await;
    // Each row a stop or more, the line above the rows one: a page of
    // rows and their controls is well within this.
    for _ in 0..(usize::try_from(PAGE).expect("small") * 4) {
        tokio::task::block_in_place(|| Hand::new().shift_tab());
        let heard = window.next_focused(&mut moves, || client.log()).await;
        if reached(&heard) {
            // A move sent after `settle` pairs each key with the move
            // before it: then `heard` is the key before's, and the key
            // just pressed moves focus past it once the client takes it.
            // Its gain heard within MOVE_QUIET, or focus read off
            // `heard`, fails the walk; a client slower than MOVE_QUIET to
            // take a key can still pass it.
            assert!(
                !moves.gains_within(MOVE_QUIET).await,
                "the walk heard focus land on {what} a key late: a gain came after it\n{}\n{}",
                describe(&window.read().await),
                client.log()
            );
            assert_eq!(
                window.focused_now(&heard).await,
                Some(true),
                "the walk heard focus land on {what} a key late: focus is past it\n{}\n{}",
                describe(&window.read().await),
                client.log()
            );
            // Focus lands before the list scrolls the row into view: a key
            // pressed at once left it out of view, one to three rows
            // down, on a local run (2026-12-15). A person sees the row first.
            window.until(what, &reached, || client.log()).await;
            return moves;
        }
    }
    panic!(
        "paging to the top never reached {what}\n{}\n{}",
        describe(&window.read().await),
        client.log()
    );
}

/// The open conversation's `EarlierUnread` line, reached as a keyboard
/// reaches it: from the message field, focus moved back one key at a
/// time, each key's move heard ([`FocusMoves`]) and then the tree read,
/// until the line is in the tree or a
/// `RowsNotShown` line is, whatever its count: the caller waits for the
/// one it expects, so a wrong count fails there, naming it. The list exports only what is in
/// view, and the line, above the oldest row, is out of view at the
/// opening (measured). Its row at the top edge asks for the page above,
/// which can come before any read shows the line: seen with the line in
/// view and focus on the oldest row or on the line (2026-12-14), and on
/// CI's hooked job with the view still at `text 129`, `RowsNotShown`
/// already shown (2026-12-15). No key is pressed once either shows:
/// the walk has what it came for, and what follows the page is read
/// through [`above_oldest`]. Answers the
/// line's name as first read, or `None` when the page came first. Fails
/// when neither ever shows.
async fn step_to_line(window: &Window<'_>, client: &App) -> Option<String> {
    let field = window
        .until(
            "the message field",
            |e| e.role == "entry" && e.name == text(UiText::Composer),
            || client.log(),
        )
        .await;
    let (x, y, w, h) = window.extents(&field).await;
    let pid = client.child.id();
    let mut moves = window.focus_moves().await;
    tokio::task::block_in_place(|| {
        Hand::new().click(pid, x + w / 2, y + h / 2);
    });
    let deadline = tokio::time::Instant::now() + PATIENCE;
    while window.focused_now(&field).await != Some(true) {
        assert!(
            tokio::time::Instant::now() < deadline,
            "the click never focused the message field\n{}",
            client.log()
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    moves.settle(MOVE_QUIET).await;
    // A row a stop or more, as in `page_to_top`. Bounded by keys, not by
    // a clock: a read of the tree after each key costs about half a
    // second here and more under load, past PATIENCE for a page of rows.
    // Each key's move is heard before the tree is read and the next key
    // pressed, as `page_to_top`'s are: a key pressed on a read alone can
    // land past the line before a read shows it (#927 F3).
    let mut tree = Vec::new();
    for _ in 0..(usize::try_from(PAGE).expect("small") * 4) {
        tokio::task::block_in_place(|| Hand::new().shift_tab());
        window.next_focused(&mut moves, || client.log()).await;
        tree = window.read().await;
        if let Some(line) = tree.iter().find(|e| any_earlier_unread(e)) {
            return Some(line.name.clone());
        }
        if tree.iter().any(any_not_shown) {
            return None;
        }
    }
    panic!(
        "stepping back never reached the line nor any RowsNotShown\n{}\n{}",
        describe(&tree),
        client.log()
    );
}

/// (a)'s and (d)'s page that holds the cards, brought by stepping back
/// until A's line or a `RowsNotShown` shows: the line counts them before
/// the page (when a read shows it before the page comes: the module
/// header says what a run without it leaves unchecked); the page takes
/// them out of A's badge and the line, which goes; `RowsNotShown` shows
/// `count`; and the page shows no item for them: the list is still the
/// [`PAGE`] texts, `text 100` first, and nothing names a card's
/// contact or offers its Accept, all read from above the oldest row
/// ([`above_oldest`]). Mutations (as run):
/// (d)'s line expected to count 3 -- fails on the line, read as 2; (a)'s
/// card planted with no damage, so the page lists it, and the
/// `RowsNotShown` wait dropped to reach the checks -- fails on "nothing
/// shows a card", the proposal drawn with its Accept (the list's set
/// size did not change in that run: a proposal is not one of the list's
/// items, so the check on names is the one that catches a shown card);
/// the line kept after the page (`ui-model`'s top mark drawn whatever
/// its count and edge), with the view first sent to the newest row so
/// the read comes through [`above_oldest`] -- (a) and (d) fail on "the
/// line went", and both pass with the view sent there and the line not
/// kept (2026-12-15).
async fn the_cards_page(window: &Window<'_>, client: &App, count: u64) {
    let a = peer(A);
    let counted = fill(
        text(UiText::EarlierUnread),
        &[("count", &count.to_string())],
    );
    let line = step_to_line(window, client).await;
    if let Some(line) = &line {
        assert_eq!(line, &counted, "A's line counts the cards before the page");
    }
    let shown = not_shown(count);
    window
        .until(&format!("{shown:?}"), |e| e.name == shown, || client.log())
        .await;
    until_badge(window, client, (&a, "Ada"), 0).await;
    // The line goes with the page that empties its count; a read until
    // it has, so a turn still drawing it is not taken for a line kept.
    let deadline = tokio::time::Instant::now() + PATIENCE;
    let tree = loop {
        let tree = window.read().await;
        if !tree.iter().any(any_earlier_unread) || tokio::time::Instant::now() >= deadline {
            break tree;
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    };
    // Where the view stands when the page comes is the walk's race (on
    // CI's hooked job it was still at `text 129`, the line's place out
    // of view), so the checks read the tree from above the oldest row.
    let tree = if tree.iter().any(any_earlier_unread) {
        tree
    } else {
        above_oldest(window, client).await
    };
    page_shows_no_card(&tree, &counted);
    let oldest = tree
        .iter()
        .find(|e| message("text 100")(e))
        .unwrap_or_else(|| panic!("text 100 in view above it\n{}", describe(&tree)));
    assert_eq!(
        oldest.attributes.get("posinset").map(String::as_str),
        Some("1"),
        "text 100 is still the first item\n{}",
        describe(&tree)
    );
}

/// The tree read with focus moved one key above A's oldest text, `text
/// 100`: the stop a line kept after the page would hold (the line is a
/// stop above the oldest row, as [`step_to_line`] reaches it), so a kept
/// line is in view in this read whatever row the page left the view at.
/// Focus is walked there from the message field ([`page_to_top`]), and
/// the read waits for the last key's move to be heard. Fails when focus
/// never reaches `text 100`.
async fn above_oldest(window: &Window<'_>, client: &App) -> Vec<Element> {
    let mut moves = page_to_top(window, client, "A's oldest text", row("text 100")).await;
    tokio::task::block_in_place(|| Hand::new().shift_tab());
    window.next_focused(&mut moves, || client.log()).await;
    window.read().await
}

/// After the page that holds the cards: the line gone, the list's items
/// still its [`PAGE`] texts, and nothing naming a card.
fn page_shows_no_card(tree: &[Element], counted: &str) {
    assert!(
        !tree.iter().any(any_earlier_unread),
        "the line went with its last row ({counted:?}):\n{}",
        describe(tree)
    );
    let items: Vec<&Element> = tree
        .iter()
        .filter(|e| e.role == "list item" && e.name.contains(": "))
        .collect();
    assert!(
        items.iter().all(|e| e.name.contains(": text ")),
        "no item for a card: the conversation's items are its texts\n{}",
        describe(tree)
    );
    // The set each message's labels say they are in (as window.rs reads
    // a page's size; Chats' rows say theirs on nodes of another role).
    let sets: Vec<&String> = tree
        .iter()
        .filter(|e| e.role == "label")
        .filter_map(|e| e.attributes.get("setsize"))
        .collect();
    assert!(
        !sets.is_empty() && sets.iter().all(|n| **n == PAGE.to_string()),
        "the page added no item: the list is still its {PAGE} texts\n{}",
        describe(tree)
    );
    assert!(
        !tree.iter().any(names_a_card),
        "nothing shows a card\n{}",
        describe(tree)
    );
}

/// What would show a planted card: an element naming its contact,
/// "Pia" (`card`'s draft), or a proposal's Accept.
fn names_a_card(e: &Element) -> bool {
    e.name.contains("Pia")
        || e.description.contains("Pia")
        || (e.role == "button" && e.name == text(UiText::CardAccept))
}

/// The quiet that ends what a click moved before a walk's first key
/// (`page_to_top`, `step_to_line`), and how long a walk that heard its
/// target listens for a key's move after it (`page_to_top`): wide
/// against a loaded host, paid once a walk.
const MOVE_QUIET: Duration = Duration::from_secs(1);

/// The relist lines `log` holds, in order.
fn relist_lines(log: &str) -> Vec<String> {
    log.lines()
        .filter(|line| RELIST_SAID.iter().any(|said| line.starts_with(said)))
        .map(str::to_owned)
        .collect()
}

/// Make the hooked `client` list the conversation summaries again
/// (SIGUSR2), wait for its line saying the updates reached the window,
/// and fail unless that line says every identity listed them again.
async fn relist(client: &App) {
    let before = relist_lines(&client.log()).len();
    client.send("USR2");
    let deadline = tokio::time::Instant::now() + PATIENCE;
    let said = loop {
        if let Some(said) = relist_lines(&client.log()).get(before) {
            break said.clone();
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "the hook never said what came of the relist\n{}",
            client.log()
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    };
    assert_eq!(
        said,
        LISTED_AGAIN,
        "the summaries listed again\n{}",
        client.log()
    );
}

/// (a)'s store: A holds one planted card, its oldest row, past the first
/// page of [`PAGE`] texts read and kept, so the page above the opening's
/// holds the card alone, the card is A's one unread row, and the texts
/// are still stored when A is opened again; B holds one unread text, to
/// switch to.
fn a_store(world: &World) {
    let (a, b) = (peer(A), peer(B));
    seed_cards(&world.a, &[(&a, 1, 1_000)]);
    seed_texts(&world.a, &a, 100, PAGE, 10_000, true);
    seed_texts(&world.a, &b, 300, 1, 20_000, false);
    plant_damage(&world.a, &[(&a, "Ada")]);
}

/// A opened from Chats, its newest row waited for.
async fn open(window: &Window<'_>, client: &App, row: &Element, newest: &str) {
    window.activate(row, "click").await;
    window
        .until(&format!("the row {newest:?}"), message(newest), || {
            client.log()
        })
        .await;
}

/// (a)'s steps on `client`, started over [`a_store`]: A's badge counts
/// its card at the start and `RowsNotShown` does not show; opened at its
/// page of kept texts, the card is past it, on the line (out of view
/// above the page; A's badge repeats it); stepped back to the line, it
/// counts 1; the card's page shows no item, A's badge and the line drop
/// by 1, the line goes and `RowsNotShown` shows 1 ([`the_cards_page`],
/// whose doc says what a run leaves unchecked), nothing announced.
async fn set_aside_in_a(world: &World, client: &App, window: &Window<'_>) {
    let a = peer(A);
    let row = until_badge(window, client, (&a, "Ada"), 1).await;
    let tree = window.read().await;
    assert!(
        !tree.iter().any(any_not_shown),
        "no RowsNotShown at the start:\n{}",
        describe(&tree)
    );
    open(window, client, &row, &format!("text {}", 100 + PAGE - 1)).await;
    until_badge(window, client, (&a, "Ada"), 1).await;
    until_rows(&world.a, "unread_inbound", 2, || client.log()).await;
    let mut heard = window.announcements().await;
    the_cards_page(window, client, 1).await;
    let said = heard
        .within_apart_from_connectivity(Duration::from_secs(1))
        .await;
    assert!(said.is_empty(), "the card set aside announced {said:?}");
    // Never shown, never read: the card is still stored unread, beside
    // B's text.
    until_rows(&world.a, "unread_inbound", 2, || client.log()).await;
}

/// 13b (a) and (b): the page that holds the planted card takes it out of
/// A's badge and the line, once, and counts it on `RowsNotShown`; closed
/// and opened again, paged to the same row, no count changes a second
/// time.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_card_a_page_sets_aside_leaves_the_badge_once() {
    let _focus = display::exclusive().await;
    let world = two_daemons().await;
    a_store(&world);
    let bus = Bus::connect().await;
    let (mut client, window) = started(&world, &bus, None).await;
    set_aside_in_a(&world, &client, &window).await;

    // (b): A closed -- B opened in its place -- and opened again, paged
    // to the same row.
    let (a, b) = (peer(A), peer(B));
    let b_row = until_badge(&window, &client, (&b, ""), 1).await;
    open(&window, &client, &b_row, "text 300").await;
    let a_row = until_badge(&window, &client, (&a, "Ada"), 0).await;
    open(
        &window,
        &client,
        &a_row,
        &format!("text {}", 100 + PAGE - 1),
    )
    .await;
    page_to_top(&window, &client, "A's oldest text", row("text 100")).await;
    // The fetch, if any, comes after the focus reaches the top.
    tokio::time::sleep(Duration::from_secs(2)).await;
    until_badge(&window, &client, (&a, "Ada"), 0).await;
    window
        .until(
            "RowsNotShown still 1",
            |e| e.name == not_shown(1),
            || client.log(),
        )
        .await;
    assert!(client.terminate().success(), "{}", client.log());
}

/// 13b (c), on the hooked client: with A's card set aside as in (a), the
/// app lists the conversation summaries again, as the client's
/// `UnreadInStore` makes it: A's badge stays 0 and `RowsNotShown` 1.
/// Mutation (as run): SIGUSR2 doing nothing -- the hook's line never
/// comes and the case fails.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "a hooked build: INTERWEAVE_HOOKED_DESKTOP names it (see hooked_binary)"]
async fn a_relist_keeps_a_set_aside_card_out_of_the_badge() {
    let binary = hooked_binary();
    let _focus = display::exclusive().await;
    let world = two_daemons().await;
    a_store(&world);
    let bus = Bus::connect().await;
    let (mut client, window) = started(&world, &bus, Some(&binary)).await;
    set_aside_in_a(&world, &client, &window).await;

    relist(&client).await;
    // What the relist changed has reached the window by the line; a turn
    // to draw it.
    tokio::time::sleep(Duration::from_secs(1)).await;
    let a = peer(A);
    until_badge(&window, &client, (&a, "Ada"), 0).await;
    let tree = window.read().await;
    assert!(
        tree.iter().any(|e| e.name == not_shown(1)),
        "RowsNotShown still 1 after the relist:\n{}",
        describe(&tree)
    );
    let a_row = tree
        .iter()
        .find(|e| chat_row(&a, "Ada")(e))
        .expect("A's row");
    assert_eq!(badge(a_row), 0, "the relist put the card back in A's badge");
    assert!(client.terminate().success(), "{}", client.log());
}

/// 13b (d): two planted cards on one route, next to each other past the
/// first page: A's line counts 2 before the page; the page that holds
/// them shows no item for them, takes 2 out of A's badge and the line,
/// which goes, and `RowsNotShown` shows 2 ([`the_cards_page`]).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn two_cards_on_one_route_leave_the_badge_together() {
    let _focus = display::exclusive().await;
    let world = two_daemons().await;
    let a = peer(A);
    seed_cards(&world.a, &[(&a, 1, 1_000), (&a, 2, 1_001)]);
    seed_texts(&world.a, &a, 100, PAGE, 10_000, true);
    plant_damage(&world.a, &[(&a, "Ada")]);
    let bus = Bus::connect().await;
    let (mut client, window) = started(&world, &bus, None).await;
    let row = until_badge(&window, &client, (&a, "Ada"), 2).await;
    open(&window, &client, &row, &format!("text {}", 100 + PAGE - 1)).await;
    until_badge(&window, &client, (&a, "Ada"), 2).await;
    the_cards_page(&window, &client, 2).await;
    assert!(client.terminate().success(), "{}", client.log());
}

/// 13b (e) in one layout: C's only row is a planted card. At the start C
/// is on Chats with badge 1 and the preview `CardPreviewReceived`;
/// opened, it shows no item and its badge reads 0, `RowsNotShown` 1, and
/// the empty conversation's offer, `ShareCardOffer` and Share a card
/// (contact-cards section 5.3);
/// left -- Back to Chats in the narrow layout, another conversation
/// opened in the wide one -- C is still listed.
async fn only_row_of_c(narrow: bool) {
    let _focus = display::exclusive().await;
    let world = two_daemons().await;
    let (b, c) = (peer(B), peer(C));
    seed_cards(&world.a, &[(&c, 1, 1_000)]);
    seed_texts(&world.a, &b, 300, 1, 20_000, false);
    plant_damage(&world.a, &[(&c, "Cee")]);
    let bus = Bus::connect().await;
    let (mut client, window) = started(&world, &bus, None).await;
    let pid = client.child.id();
    let layout = if narrow { "narrow" } else { "wide" };
    if narrow {
        // Below the 600 px the window turns narrow at (app.slint's
        // `narrow`), above its 320 px minimum.
        display::resize(pid, 480, 640);
    } else {
        display::resize(pid, 900, 640);
    }
    let row = until_badge(&window, &client, (&c, "Cee"), 1).await;
    assert!(
        row.description.contains(text(UiText::CardPreviewReceived)),
        "{layout}: C's preview is a received card's: {:?}",
        row.description
    );
    window.activate(&row, "click").await;
    // Opened: in the wide layout Chats beside it says the card is set
    // aside; in the narrow one the conversation is the whole window, and
    // its page is waited for as the log's line for the card set aside
    // (`UnreadNotListed`, the one trace a set-aside card leaves).
    if narrow {
        let deadline = tokio::time::Instant::now() + PATIENCE;
        while !client.log().contains(SET_ASIDE_LINE) {
            assert!(
                tokio::time::Instant::now() < deadline,
                "narrow: C's page never set the card aside\n{}",
                client.log()
            );
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    } else {
        window
            .until(
                "wide: RowsNotShown 1",
                |e| e.name == not_shown(1),
                || client.log(),
            )
            .await;
        until_badge(&window, &client, (&c, "Cee"), 0).await;
    }
    let tree = window.read().await;
    assert!(
        !tree
            .iter()
            .any(|e| e.role == "list item" && e.actions == ["click"] && e.name.contains(": ")),
        "{layout}: C shows no item:\n{}",
        describe(&tree)
    );
    // No item shown: the offer stands, its line and its button (contact-
    // cards section 5.3: "no item" is what the conversation shows).
    let offer = plain(&fill(text(UiText::ShareCardOffer), &[("title", "Cee")]));
    window
        .until(
            &format!("{layout}: C's offer"),
            |e| plain(&e.name) == offer,
            || client.log(),
        )
        .await;
    window
        .until(
            &format!("{layout}: the offer's Share a card"),
            |e| e.role == "button" && e.name == text(UiText::ShareCard),
            || client.log(),
        )
        .await;
    let back = |e: &Element| e.role == "button" && e.name == text(UiText::BackToConversations);
    if narrow {
        let control = window
            .until("the conversation's Back", back, || client.log())
            .await;
        window.activate(&control, "click").await;
    } else {
        assert!(
            !tree.iter().any(back),
            "the wide layout has no Back:\n{}",
            describe(&tree)
        );
        let b_row = until_badge(&window, &client, (&b, ""), 1).await;
        open(&window, &client, &b_row, "text 300").await;
    }
    let c_row = until_badge(&window, &client, (&c, "Cee"), 0).await;
    assert_eq!(badge(&c_row), 0, "{layout}: C is still listed, at 0");
    window
        .until(
            &format!("{layout}: RowsNotShown 1 on Chats"),
            |e| e.name == not_shown(1),
            || client.log(),
        )
        .await;
    assert!(client.terminate().success(), "{}", client.log());
}

/// 13b (e), the narrow layout.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_conversation_of_one_set_aside_card_stays_listed_narrow() {
    only_row_of_c(true).await;
}

/// 13b (e), the wide layout.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_conversation_of_one_set_aside_card_stays_listed_wide() {
    only_row_of_c(false).await;
}

/// 13b (g), on the hooked client: B's route is damaged before the start,
/// and with Chats shown B's peer -- the world's other daemon -- delivers
/// its card live: committed unread, it is in no badge (B's stays 1) and
/// no row shows it, only the problem `UnreadNotListed` reports it (its
/// line in the client's log). Listed again (SIGUSR2, as in (c)), B's
/// badge rises by 1; opened, B's page takes the card out and
/// `RowsNotShown` rises by 1, from none, and B shows its text alone.
/// Mutations (as run): SIGUSR2 doing nothing -- the hook's line never
/// comes and the case fails before B's badge is read; the problem's log
/// line waited for with a class never logged -- fails on that wait; B's
/// route left undamaged -- the card is listed, and the case fails on
/// B's badge, which counts it, before the checks on rows.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "a hooked build: INTERWEAVE_HOOKED_DESKTOP names it (see hooked_binary)"]
async fn a_card_delivered_on_a_damaged_route_counts_from_the_next_listing() {
    let binary = hooked_binary();
    let _focus = display::exclusive().await;
    let world = two_daemons().await;
    let b = world.b_peer.clone();
    seed_texts(&world.a, &b, 300, 1, 20_000, false);
    plant_damage(&world.a, &[(&b, "Bea")]);
    let bus = Bus::connect().await;
    let (mut client, window) = started(&world, &bus, Some(&binary)).await;
    let log = || format!("{}\n{}", client.log(), world.logs());
    until_badge(&window, &client, (&b, "Bea"), 1).await;

    let mut sender = Peer::new(&world.b);
    sender.until("the peer ready", &log, Peer::is_ready).await;
    let (id, card, _) = card(0xc4, &world.b_peer);
    sender.send_card(&world.a_peer, human(), &card).await;
    sender
        .until("the card admitted at the app's daemon", &log, |p| {
            p.accepted(&id)
        })
        .await;
    until_rows(&world.a, "unread_inbound", 2, &log).await;
    // The model is not told of the arrival: a while for anything that
    // would count it to have done so.
    tokio::time::sleep(Duration::from_secs(2)).await;
    let row = until_badge(&window, &client, (&b, "Bea"), 1).await;
    assert_eq!(badge(&row), 1, "the card arrived into no badge");
    // Only the problem reports it: the card could not be judged on its
    // damaged route, which the client logs as `UnreadNotListed` with its
    // class -- the one trace it leaves, as in (e) -- and no row shows it:
    // B's preview is still its text, and nothing names the card's
    // contact or offers its Accept.
    let deadline = tokio::time::Instant::now() + PATIENCE;
    while !client.log().contains(NOT_LISTED_LINE) {
        assert!(
            tokio::time::Instant::now() < deadline,
            "the card's arrival was never reported as not listed\n{}",
            log()
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(
        row.description.contains("text 300")
            && !row.description.contains(text(UiText::CardPreviewReceived)),
        "B's row shows its text, not the card: {:?}",
        row.description
    );
    let tree = window.read().await;
    assert!(
        !tree.iter().any(any_not_shown),
        "nothing is set aside before B's page:\n{}",
        describe(&tree)
    );
    assert!(
        !tree.iter().any(names_a_card),
        "nothing shows the card before the relist:\n{}",
        describe(&tree)
    );

    relist(&client).await;
    let row = until_badge(&window, &client, (&b, "Bea"), 2).await;
    open(&window, &client, &row, "text 300").await;
    window
        .until("RowsNotShown 1", |e| e.name == not_shown(1), &log)
        .await;
    until_badge(&window, &client, (&b, "Bea"), 0).await;
    let tree = window.read().await;
    assert!(
        tree.iter()
            .filter(|e| e.role == "list item" && e.name.contains(": "))
            .all(|e| e.name.contains(": text 300. ")),
        "B's one item is its text:\n{}",
        describe(&tree)
    );
    assert!(
        !tree.iter().any(names_a_card),
        "B opened shows no item for the card:\n{}",
        describe(&tree)
    );
    assert!(client.terminate().success(), "{}", client.log());
}

/// 13b (h): A's card set aside as in (a), then the client quit and
/// started again: A's badge counts the card again, and `RowsNotShown`
/// does not show. With the client quit, the command-line client's
/// `status --json` says `undisplayable` 0: it fetches no page.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_new_process_counts_a_set_aside_card_again() {
    let _focus = display::exclusive().await;
    let world = two_daemons().await;
    a_store(&world);
    let bus = Bus::connect().await;
    let (mut client, window) = started(&world, &bus, None).await;
    set_aside_in_a(&world, &client, &window).await;
    assert!(client.terminate().success(), "{}", client.log());

    let a = peer(A);
    let (mut again, window) = started(&world, &bus, None).await;
    until_badge(&window, &again, (&a, "Ada"), 1).await;
    let tree = window.read().await;
    assert!(
        !tree.iter().any(any_not_shown),
        "no RowsNotShown after a new start:\n{}",
        describe(&tree)
    );
    assert!(again.terminate().success(), "{}", again.log());
    until_lease(&world.a.binding(), false, &again).await;

    let status = cli_status(&world.a);
    assert_eq!(
        status["undisplayable"],
        serde_json::json!(0),
        "status fetches no page: {status}"
    );
    assert_eq!(
        status["unread"],
        serde_json::json!(2),
        "the card and B's text, as the summaries count them: {status}"
    );
}

/// One run of `interweave-human status --json` on `home`'s profile, as a
/// script runs it: the environment cleared, the home's XDG roots set.
fn cli_status(home: &Home) -> serde_json::Value {
    let roots = &home.roots;
    let out =
        std::process::Command::new(package_binary("interweave-human", "interweave-human-cli"))
            .env_clear()
            .env("XDG_CONFIG_HOME", &roots.config_home)
            .env("XDG_DATA_HOME", &roots.data_home)
            .env("XDG_STATE_HOME", &roots.state_home)
            .env("XDG_CACHE_HOME", &roots.cache_home)
            .env(
                "XDG_RUNTIME_DIR",
                roots.runtime_dir.as_deref().expect("a runtime dir"),
            )
            .args(["--profile", home.paths.profile(), "status", "--json"])
            .stdin(std::process::Stdio::null())
            .output()
            .expect("interweave-human runs");
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    serde_json::from_str(stdout.trim()).unwrap_or_else(|e| panic!("{e}: {stdout:?}"))
}
