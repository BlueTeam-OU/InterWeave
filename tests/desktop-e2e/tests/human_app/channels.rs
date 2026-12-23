// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! An identity's joined channels in the shipped desktop client against the
//! shipped daemon (human-client-ui.md §13's two bullets on joined
//! channels; STATE.md's paragraph "An identity's joined channels";
//! design/2026-12-03-channel-join-leave.md), driven as a screen reader
//! drives it, over AT-SPI, with a channel id typed on the test display's
//! keyboard. The app's profile holds two identities: the first, A, and
//! one added to its daemon as the add form adds one, B (`ALIAS`). A
//! channel's posts come from the other daemon's person, who joined the
//! channel with `interweave-human channels join` and posts with
//! `interweave-human send '#<channel>'`.
//!
//! What a session of the app holds is read where it shows: a post the
//! other daemon publishes is committed under exactly the identities whose
//! sessions joined the channel, so "B's session holds the join and A's
//! does not" is a post committed under B and under no other identity.
//! A broadcast is published once and is not retried, and the other daemon
//! publishes to the app's only once it has heard the app's daemon's
//! subscription, so a case posts again until the post it waits for
//! arrives ([`until_posted`]). An identity that takes no post is watched
//! for [`QUIET`] after another identity of the same daemon took one: the
//! daemon hands one post to every joined session from the one receipt,
//! so the other's commit is the moment the absent one would have been.
//!
//! What this does NOT prove: a Join whose answer is lost (it needs a seam
//! in the shipped daemon; app-core's `tests/channels.rs` holds it,
//! `a_join_whose_answer_is_lost_writes_no_row_is_left_and_what_it_took_stays_unread`),
//! a Leave held past its bound (`apps/human-desktop/tests/channels.rs`
//! holds it headless), the 65th Join (app-core's
//! `the_65th_join_is_refused_before_the_session_is_asked` and the command
//! line's `apps/human-cli/tests/process.rs`), a post that did reach a
//! peer before its Leave (the Leave case here holds an attempt refused
//! before it left), Android, a screen reader's own reading.

use std::collections::BTreeSet;
use std::process::{Command, Output, Stdio};
use std::time::Duration;

use interweave_human_store::identity_key::{self, FilesystemCustody};
use interweave_human_store::{
    AppMessageId, HumanStore, InboundKind, InboundOrigin, NewInbound, NewOutbound,
    OutboundDestination, RowId, StoreOptions,
};
use interweave_human_ui_model::{LabelKey, UiText, placeholder_en};
use interweave_local_client_api::{AdminCapability, AdminPort as _, EndpointAddChange};
use interweave_transport_api::{ChannelId, EndpointId, MediaType, MessageId, TransportIdentity};

use crate::a11y::{Bus, Element, Window};
use crate::common::{Home, PATIENCE, example, free_port, human, package_binary};
use crate::display;
use crate::harness::AdminOpen as _;
use crate::harness::{self as app, App, until_lease_of};
use crate::removing::{button, named, open_overflow, open_row, press, text, window_up};
use crate::world::{World, app_conn, envelope, two_daemons, wall_ms};

/// The added identity's alias: its name until its card says another.
pub(crate) const ALIAS: &str = "zelinda";

/// The channel the cases join and leave.
const NEWS: &str = "news";

/// A second channel: a control row, or the configuration's.
const ROOM: &str = "room";

/// How long an identity that takes no post is watched for one after
/// another identity of the same daemon took it.
const QUIET: Duration = Duration::from_secs(3);

fn channel(name: &str) -> ChannelId {
    ChannelId::parse(name).expect("a channel id")
}

/// An identity added to `home`'s serving daemon over the admin socket as
/// the add form adds one: its key sealed by the human store in
/// `endpoint-keys/`, the daemon writing the entry, aliased [`ALIAS`].
pub(crate) async fn add_identity(home: &Home) -> EndpointId {
    let id = identity_key::create(&home.paths, &FilesystemCustody)
        .expect("a key sealed")
        .endpoint()
        .clone();
    let admin = home
        .binding()
        .admin_port(&[AdminCapability::Endpoints])
        .await;
    let change = admin
        .add_endpoint(
            interweave_profile_config::endpoint_key::key_file_name(&id),
            ALIAS.to_owned(),
            vec!["human-client".to_owned()],
        )
        .await
        .expect("admin.endpoints.add");
    assert_eq!(change, EndpointAddChange::Added(id.clone()), "added");
    id
}

/// Two daemons from the shipped desktop example, as
/// [`two_daemons`] makes them, the app's profile edited by `app_edit` and
/// the other's by `peer_edit` before either starts.
async fn two_daemons_edited(
    app_edit: impl Fn(String) -> String,
    peer_edit: impl Fn(String) -> String,
) -> World {
    let ip = interweave_test_support::net::require_private_interface_v4();
    let (a, b) = (Home::new("human-desktop"), Home::new("human-desktop"));
    let (a_peer, b_peer) = (a.write_key(), b.write_key());
    let (a_port, b_port) = (free_port(ip), free_port(ip));
    let at = |port: u16| format!("/ip4/{ip}/tcp/{port}");
    let route_to =
        |port: u16, peer: &TransportIdentity| format!("{}/p2p/{}", at(port), peer.as_str());
    a.write_config(&app_edit(example(
        "human-desktop.yaml",
        &b_peer,
        &at(a_port),
        Some(&route_to(b_port, &b_peer)),
    )));
    b.write_config(&peer_edit(example(
        "human-desktop.yaml",
        &a_peer,
        &at(b_port),
        Some(&route_to(a_port, &a_peer)),
    )));
    // A first, so B's start-up dial finds it listening (world.rs says why).
    let mut a_daemon = a.start(&[]);
    a_daemon.serving(&a).await;
    let mut b_daemon = b.start(&[]);
    b_daemon.serving(&b).await;
    World {
        a,
        a_daemon,
        a_peer,
        b,
        b_daemon,
        b_peer,
    }
}

/// A profile's text with `channels.desired` naming `name`.
fn desiring(name: &'static str) -> impl Fn(String) -> String {
    move |config: String| {
        assert!(
            config.contains("channels: { desired: [] }"),
            "the example joins none"
        );
        config.replace(
            "channels: { desired: [] }",
            &format!("channels: {{ desired: [{name}] }}"),
        )
    }
}

/// A profile's text with `transport.limits` set to `limits`, the rest at
/// their defaults.
fn limits(limits: &'static str) -> impl Fn(String) -> String {
    move |config: String| {
        let at = "transport:\n  backend: libp2p\n";
        assert_eq!(config.matches(at).count(), 1, "one transport block");
        config.replacen(at, &format!("{at}  limits: {{ {limits} }}\n"), 1)
    }
}

/// `transport.limits.max_subscriptions: 1`: the daemon holds one channel,
/// joined or desired, and refuses a join of a second.
const ONE_SUBSCRIPTION: &str = "max_subscriptions: 1";

/// The daemon's smallest payload limit, which [`seed_pending_post`]'s post
/// is past.
const SMALL_PAYLOADS: &str = "max_payload_bytes: 1024";

/// The app's store under `home`, opened as the desktop opens it, speaking
/// as `identity`; the app must not be running.
pub(crate) fn store_as(home: &Home, identity: &EndpointId) -> HumanStore {
    HumanStore::open_profile(
        &home.paths,
        &interweave_human_store::key_custody::FilesystemCustody,
        &human(),
        StoreOptions::default(),
    )
    .expect("the app's store")
    .handle_speaking_as(identity.clone())
}

/// A stored join of `name` under `identity`, as a Join that committed
/// leaves one.
fn joined_in_store(home: &Home, identity: &EndpointId, name: &str) {
    store_as(home, identity)
        .add_channel_join(&channel(name), wall_ms())
        .expect("the join row");
}

/// The identity the window opens in front of, as a switch to it leaves it.
fn front(home: &Home, identity: &EndpointId) {
    store_as(home, &human())
        .set_last_front(identity)
        .expect("the last front");
}

/// A post of `name` from `from`, under `identity`, unread or (`kept`)
/// read and kept, as the drain and a Keep leave one.
fn seed_post(
    home: &Home,
    identity: &EndpointId,
    from: &TransportIdentity,
    name: &str,
    serial: u64,
    kept: bool,
) -> String {
    let mut store = store_as(home, identity);
    let id = format!("{serial:032x}");
    let encoded = interweave_human_chat_protocol::encode_outbound(
        &envelope(serial, &format!("seeded {serial}")),
        interweave_transport_api::MAX_PAYLOAD_BYTES,
    )
    .expect("it fits");
    let row = store
        .commit_unread_inbound(&NewInbound {
            app_message_id: AppMessageId::parse(id.clone()).expect("an id"),
            origin: InboundOrigin {
                peer: from.clone(),
                endpoint: None,
                channel: Some(channel(name)),
            },
            media_type: Some(MediaType::parse(encoded.media_type).expect("a media type")),
            payload: encoded.bytes,
            received_at: wall_ms(),
            kind: InboundKind::Text,
        })
        .expect("committed unread");
    if kept {
        let read = store.mark_read(row, wall_ms()).expect("read");
        store.keep(&read, wall_ms()).expect("kept");
    }
    id
}

/// A post to `name` waiting under `identity` that no attempt sends: its
/// payload is past the payload limit of a daemon profiled with
/// [`SMALL_PAYLOADS`], which refuses it, so it stays pending, needing the
/// person. It is a chat envelope, so the conversation draws its row.
fn seed_pending_post(home: &Home, identity: &EndpointId, name: &str) {
    seed_pending_post_row(home, identity, name);
}

/// [`seed_pending_post`], with one attempt recorded on it as a process
/// before this one left it: the client starts it as one that may have
/// reached its destination (transport-client's amendment A1b), and the
/// refused attempt of this process leaves it so.
fn seed_attempted_post(home: &Home, identity: &EndpointId, name: &str) {
    let row = seed_pending_post_row(home, identity, name);
    store_as(home, identity)
        .record_attempt(row, wall_ms())
        .expect("the attempt recorded");
}

fn seed_pending_post_row(home: &Home, identity: &EndpointId, name: &str) -> RowId {
    const SERIAL: u64 = 0x9e9d;
    // Under the client's limit, so sent uncompressed (ADR-0050 rule 4),
    // and past the daemon's 1,024 bytes.
    let encoded = interweave_human_chat_protocol::encode_outbound(
        &envelope(SERIAL, &format!("waiting {}", "x".repeat(2048))),
        interweave_transport_api::MAX_PAYLOAD_BYTES,
    )
    .expect("it fits");
    assert!(encoded.bytes.len() > 1024, "past the daemon's limit");
    store_as(home, identity)
        .commit_pending_outbound(&NewOutbound {
            app_message_id: AppMessageId::parse(format!("{SERIAL:032x}")).expect("an id"),
            transport_message_id: MessageId::from_bytes(u128::from(SERIAL).to_be_bytes()),
            destination: OutboundDestination::Broadcast(channel(name)),
            media_type: Some(MediaType::parse(encoded.media_type).expect("a media type")),
            payload: encoded.bytes,
            created_at: wall_ms(),
        })
        .expect("committed pending")
}

/// The application ids of `table`'s rows under `identity` on `name`, read
/// from the app's store while it may run: ids, never content.
fn posts(home: &Home, table: &str, identity: &EndpointId, name: &str) -> BTreeSet<String> {
    let conn = app_conn(home);
    let mut stmt = conn
        .prepare(&format!(
            "SELECT app_message_id FROM {table} WHERE local_endpoint_id = ?1 AND channel_id = ?2"
        ))
        .expect("a select");
    stmt.query_map([identity.as_str(), name], |r| r.get::<_, String>(0))
        .expect("rows")
        .map(|r| r.expect("an id"))
        .collect()
}

/// How many pending posts to `name` the app's store holds under `identity`.
fn pending(home: &Home, identity: &EndpointId, name: &str) -> i64 {
    app_conn(home)
        .query_row(
            "SELECT COUNT(*) FROM pending_outbound WHERE local_endpoint_id = ?1 AND channel_id = ?2",
            [identity.as_str(), name],
            |r| r.get(0),
        )
        .expect("a count")
}

/// How many of `pending`'s posts hold an attempt (`attempts > 0`), as
/// the Leave dialog's may-have-reached count reads them.
fn attempted(home: &Home, identity: &EndpointId, name: &str) -> i64 {
    app_conn(home)
        .query_row(
            "SELECT COUNT(*) FROM pending_outbound \
             WHERE local_endpoint_id = ?1 AND channel_id = ?2 AND attempts > 0",
            [identity.as_str(), name],
            |r| r.get(0),
        )
        .expect("a count")
}

/// Every stored join of the app's store, as `(identity, channel)`.
fn joins(home: &Home) -> BTreeSet<(String, String)> {
    let conn = app_conn(home);
    let mut stmt = conn
        .prepare("SELECT local_endpoint_id, channel_id FROM channel_joins")
        .expect("a select");
    stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .expect("rows")
        .map(|r| r.expect("a row"))
        .collect()
}

fn join_of(identity: &EndpointId, name: &str) -> (String, String) {
    (identity.as_str().to_owned(), name.to_owned())
}

/// `interweave-human` in `home`, `input` on stdin, to its end.
pub(crate) fn cli(home: &Home, args: &[&str], input: &str) -> Output {
    use std::io::Write as _;
    let mut command = Command::new(package_binary("interweave-human", "interweave-human-cli"));
    crate::package::in_home(&mut command, home);
    let mut child = command
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("interweave-human runs");
    let _ = child
        .stdin
        .take()
        .expect("stdin")
        .write_all(input.as_bytes());
    child.wait_with_output().expect("interweave-human ends")
}

pub(crate) fn said(out: &Output) -> String {
    format!(
        "exit {:?}\nstdout:\n{}\nstderr:\n{}",
        out.status.code(),
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

/// `interweave-human` in `home`, which must end with exit 0; its stdout.
pub(crate) fn cli_ok(home: &Home, args: &[&str]) -> String {
    let out = cli(home, args, "");
    assert_eq!(out.status.code(), Some(0), "{args:?}: {}", said(&out));
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// The other daemon's person joins `name`, with the command line.
fn peer_joins(peer: &Home, name: &str) {
    let out = cli_ok(peer, &["channels", "join", name]);
    assert!(out.starts_with("joined "), "{out}");
}

/// One post to `#name` from the other daemon's person: published, or, when
/// `--wait` ends with it still on its way, cancelled.
fn publish(peer: &Home, name: &str, text: &str) {
    let to = format!("#{name}");
    let out = cli(peer, &["--wait", "3000", "send", &to, "-"], text);
    match out.status.code() {
        Some(0) => {}
        Some(6) => {
            let printed = String::from_utf8_lossy(&out.stdout).into_owned();
            let id = printed.split_whitespace().next().expect("the id printed");
            cli_ok(peer, &["cancel", id]);
        }
        _ => panic!("a post to {to}: {}", said(&out)),
    }
}

/// Post to `name` from the other daemon until `arrived` holds, a new post
/// each turn: the first may reach no one (the module's doc says why).
async fn until_posted(
    peer: &Home,
    name: &str,
    what: &str,
    arrived: impl Fn() -> bool,
    log: &dyn Fn() -> String,
) {
    let deadline = tokio::time::Instant::now() + 2 * PATIENCE;
    let mut n = 0;
    loop {
        n += 1;
        // No `#` in the text: a post's item is a list item too, and a
        // channel's row is found by its `#<channel>`.
        tokio::task::block_in_place(|| publish(peer, name, &format!("post {n} to {name}")));
        let turn = tokio::time::Instant::now() + QUIET;
        while tokio::time::Instant::now() < turn {
            if arrived() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "{what}: never, after {n} posts\n{}",
            log()
        );
    }
}

/// `held` stays true for [`QUIET`].
async fn stays(what: &str, held: impl Fn() -> bool, log: &dyn Fn() -> String) {
    let until = tokio::time::Instant::now() + QUIET;
    while tokio::time::Instant::now() < until {
        assert!(held(), "{what}\n{}", log());
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// `key`'s text up to its placeholder: what every filled form of it
/// starts with.
fn lead(key: UiText) -> &'static str {
    let t = text(key);
    t.split_once('{').map_or(t, |(head, _)| head)
}

/// `name`'s row in the Chats list: the pressable list item whose title
/// holds `#name`; with `said`, its description holds that too.
fn row(name: &str, said: Option<&'static str>) -> impl Fn(&Element) -> bool {
    let title = format!("#{name}");
    move |e: &Element| {
        e.role == "list item"
            && e.name.contains(&title)
            && said.is_none_or(|s| e.description.contains(s))
    }
}

/// The identity switch, naming the added identity (`added`) or not.
fn switch_naming(added: bool) -> impl Fn(&Element) -> bool {
    let tail = text(UiText::IdentitySwitch)
        .rsplit_once('}')
        .map_or("", |(_, tail)| tail);
    move |e: &Element| {
        e.role == "button" && e.name.contains(tail) && e.name.contains(ALIAS) == added
    }
}

/// Switch the window to the added identity (`added`) or to the first,
/// through the switch and the switcher's row, as a person does.
pub(crate) async fn switch_to(window: &Window<'_>, added: bool, log: &dyn Fn() -> String) {
    press(window, "the identity switch", switch_naming(!added), log).await;
    press(
        window,
        "the switcher's row",
        move |e: &Element| e.role.contains("radio") && e.name.contains(ALIAS) == added,
        log,
    )
    .await;
    window
        .until("the switch, naming it", switch_naming(added), log)
        .await;
}

/// Take the display's input focus from every window, and wait until the
/// client's window says it lost it: a conversation shown in a window
/// without the focus is not read (STATE.md), so a post that arrives while
/// it is open stays unread, as a case that counts unread posts needs.
/// The window is still pressed through its accessible actions, which need
/// no focus.
async fn blur(window: &Window<'_>, log: &dyn Fn() -> String) {
    use x11rb::connection::Connection as _;
    use x11rb::protocol::xproto::{ConnectionExt as _, InputFocus};
    let (conn, _) = x11rb::connect(None).expect("the test display answers");
    conn.set_input_focus(InputFocus::NONE, x11rb::NONE, x11rb::CURRENT_TIME)
        .expect("a focus request")
        .check()
        .expect("the display takes it");
    conn.flush().expect("sent");
    let deadline = tokio::time::Instant::now() + PATIENCE;
    loop {
        let tree = window.read().await;
        if let Some(frame) = tree.iter().find(|e| e.role == "frame")
            && window.focused_now(frame).await == Some(false)
        {
            return;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "the window never lost the focus\n{}",
            log()
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// Wait until the element `found` accepts holds the focus.
async fn until_focused(
    window: &Window<'_>,
    what: &str,
    found: impl Fn(&Element) -> bool,
    log: &dyn Fn() -> String,
) {
    let deadline = tokio::time::Instant::now() + PATIENCE;
    loop {
        let tree = window.read().await;
        if let Some(element) = tree.iter().find(|e| found(e))
            && window.focused_now(element).await == Some(true)
        {
            return;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "{what}, never\n{}\n{}",
            crate::a11y::describe(&tree),
            log()
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// The Chats menu's Join a channel, `name` typed in the page's field on
/// the keyboard and Join pressed by Enter, as a person joins.
async fn join(window: &Window<'_>, pid: u32, name: &str, log: &dyn Fn() -> String) {
    display::focus(pid, log).await;
    press(
        window,
        "the Chats menu",
        button(text(UiText::AppOptions)),
        log,
    )
    .await;
    press(
        window,
        "Join a channel",
        named(text(UiText::JoinChannelTitle)),
        log,
    )
    .await;
    let field = named(text(UiText::ChannelIdField));
    until_focused(window, "F1: the field focused", &field, log).await;
    let hand = display::Hand::new();
    for c in name.chars() {
        hand.key(u32::from(c));
    }
    let deadline = tokio::time::Instant::now() + PATIENCE;
    loop {
        let typed = window.until("the field", &field, log).await;
        if window.text_of(&typed).await == name {
            break;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "the id typed\n{}",
            log()
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    hand.key(display::RETURN);
}

/// `ConfirmJoined` for `name`.
fn joined_said(name: &str) -> impl Fn(&Element) -> bool {
    let title = format!("#{name}");
    move |e: &Element| e.name.starts_with(lead(UiText::ConfirmJoined)) && e.name.contains(&title)
}

/// `ConfirmLeft` for `name`.
fn left_said(name: &str) -> impl Fn(&Element) -> bool {
    let title = format!("#{name}");
    move |e: &Element| e.name.starts_with(lead(UiText::ConfirmLeft)) && e.name.contains(&title)
}

/// The statuses a post still waiting to be sent reads as: the peer form
/// too, so a channel row that fell back to it is still seen as waiting.
const WAITING: [LabelKey; 5] = [
    LabelKey::Sending,
    LabelKey::NotConfirmed,
    LabelKey::NeedsAttention,
    LabelKey::NeedsAttentionMayHaveBeenReceived,
    LabelKey::NeedsAttentionMayHaveReachedChannel,
];

/// A message row whose name says one of `statuses`.
fn outbound_row(statuses: &[LabelKey]) -> impl Fn(&Element) -> bool + '_ {
    move |e: &Element| {
        e.role == "list item"
            && statuses
                .iter()
                .any(|s| e.name.contains(placeholder_en::label(*s)))
    }
}

/// Open `name`'s conversation from the Chats list.
async fn open(window: &Window<'_>, name: &str, log: &dyn Fn() -> String) {
    press(window, &format!("#{name}'s row"), row(name, None), log).await;
}

/// The window started over `world`'s app side and brought up as
/// [`window_up`] brings it.
async fn started<'b>(world: &World, bus: &'b Bus, b: &EndpointId) -> (App, Window<'b>) {
    let client = app::start(&world.a);
    let log = || format!("{}\n{}", client.log(), world.logs());
    let window = window_up(bus, &world.a, b, &client, &log).await;
    (client, window)
}

/// §13, "Join and Leave of a channel are acts of the identity in front and
/// of no other": a Join typed under B commits B's join alone, and B's
/// joined channel is listed for B, as having no post, before any post
/// reaches it; a post to it is then committed under B and under no other
/// identity -- B's session holds the join and A's does not -- and A,
/// switched to, shows nothing of it beside its own channel; after a
/// restart of the client B's session has joined it again and A's has not.
/// Mutation: the roster handing each identity's session none of its stored
/// joins at the open (`Roster`'s `joining` given nothing) -- no post reaches
/// B after the restart.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_join_under_b_is_bs_alone_and_b_joins_it_again_after_a_restart() {
    let _focus = display::exclusive().await;
    let world = two_daemons().await;
    let b = add_identity(&world.a).await;
    tokio::task::block_in_place(|| peer_joins(&world.b, NEWS));
    // A's own row, so its list is shown drawn when #news is not in it.
    joined_in_store(&world.a, &human(), ROOM);
    front(&world.a, &b);
    let bus = Bus::connect().await;
    let (mut client, window) = started(&world, &bus, &b).await;
    let log = || format!("{}\n{}", client.log(), world.logs());
    window.until("B in front", switch_naming(true), &log).await;

    join(&window, client.child.id(), NEWS, &log).await;
    window.until("ConfirmJoined", joined_said(NEWS), &log).await;
    window
        .until(
            "B's #news, listed before any post",
            row(NEWS, Some(text(UiText::ChannelNoPostsYet))),
            &log,
        )
        .await;
    assert_eq!(
        joins(&world.a),
        [join_of(&b, NEWS), join_of(&human(), ROOM)].into(),
        "B's join alone is written"
    );

    blur(&window, &log).await;
    let unread = |who: &EndpointId| posts(&world.a, "unread_inbound", who, NEWS);
    until_posted(
        &world.b,
        NEWS,
        "a post committed under B",
        || !unread(&b).is_empty(),
        &log,
    )
    .await;
    stays("no post under A", || unread(&human()).is_empty(), &log).await;

    switch_to(&window, false, &log).await;
    window.until("A's own row", row(ROOM, None), &log).await;
    let tree = window.read().await;
    assert!(
        !tree.iter().any(row(NEWS, None)),
        "A shows nothing of #news\n{}",
        crate::a11y::describe(&tree)
    );
    assert!(client.terminate().success(), "{}", client.log());

    let (mut again, window) = started(&world, &bus, &b).await;
    let log = || format!("{}\n{}", again.log(), world.logs());
    blur(&window, &log).await;
    let before = unread(&b);
    until_posted(
        &world.b,
        NEWS,
        "a post committed under B after the restart",
        || unread(&b).len() > before.len(),
        &log,
    )
    .await;
    stays("no post under A", || unread(&human()).is_empty(), &log).await;
    assert_eq!(
        joins(&world.a),
        [join_of(&b, NEWS), join_of(&human(), ROOM)].into()
    );
    assert!(again.terminate().success(), "{}", again.log());
}

/// §13, "two identities that each joined one channel hold a conversation
/// of it each": one post is committed once under A and once under B; B
/// reads it and keeps it, and A's copy is still unread and not kept.
/// No mutation was run: none of the product's one-line changes breaks this
/// alone without also breaking the joins the other cases hold.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_post_is_committed_once_under_each_joined_identity_and_read_and_kept_apart() {
    let _focus = display::exclusive().await;
    let world = two_daemons().await;
    let b = add_identity(&world.a).await;
    tokio::task::block_in_place(|| peer_joins(&world.b, NEWS));
    joined_in_store(&world.a, &human(), NEWS);
    joined_in_store(&world.a, &b, NEWS);
    front(&world.a, &b);
    let bus = Bus::connect().await;
    let (mut client, window) = started(&world, &bus, &b).await;
    let log = || format!("{}\n{}", client.log(), world.logs());

    blur(&window, &log).await;
    let unread = |who: &EndpointId| posts(&world.a, "unread_inbound", who, NEWS);
    until_posted(
        &world.b,
        NEWS,
        "one post under both",
        || !unread(&b).is_disjoint(&unread(&human())),
        &log,
    )
    .await;
    // The last post's other commit, if it is still on its way.
    tokio::time::sleep(QUIET).await;
    let taken = unread(&b);
    let a_held = unread(&human());
    let conn = app_conn(&world.a);
    for id in taken.intersection(&a_held) {
        let under: Vec<String> = conn
            .prepare("SELECT local_endpoint_id FROM unread_inbound WHERE app_message_id = ?1")
            .expect("a select")
            .query_map([id], |r| r.get(0))
            .expect("rows")
            .map(|r| r.expect("an id"))
            .collect();
        let mut expected = vec![human().as_str().to_owned(), b.as_str().to_owned()];
        expected.sort();
        let mut under = under;
        under.sort();
        assert_eq!(under, expected, "{id}: once under each");
    }
    drop(conn);

    // B reads: the window given the focus, the conversation shown in it.
    display::focus(client.child.id(), &log).await;
    open(&window, NEWS, &log).await;
    let read = |e: &Element| {
        e.role == "list item"
            && e.actions == ["click"]
            && e.name
                .contains(placeholder_en::label(LabelKey::ReadNotKept))
    };
    let item = window.until("a post, read", read, &log).await;
    window.activate(&item, "click").await;
    press(
        &window,
        "its Keep control",
        button(text(UiText::Keep)),
        &log,
    )
    .await;
    let deadline = tokio::time::Instant::now() + PATIENCE;
    while posts(&world.a, "kept_inbound", &b, NEWS).len() != 1 {
        assert!(
            tokio::time::Instant::now() < deadline,
            "B keeps it\n{}",
            log()
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(
        taken.is_superset(&posts(&world.a, "kept_inbound", &b, NEWS)),
        "B kept one it took"
    );
    assert_eq!(unread(&human()), a_held, "A's copies are still unread");
    assert!(
        posts(&world.a, "kept_inbound", &human(), NEWS).is_empty(),
        "and none of A's is kept"
    );
    assert!(client.terminate().success(), "{}", client.log());
}

/// §13's Leave clauses: Leave under B, whose conversation of #news holds
/// an unread post, a kept one and one waiting to be sent, is confirmed by
/// a dialog that says each count. The waiting post is larger than the
/// profile's payload limit, so its first attempt is refused before it
/// leaves; it holds an attempt, and the dialog tells it as one that may
/// already have arrived (STATE.md A 2026-12-07 (ii)). After it B's join is gone and A's is
/// not, the unread and kept posts are still B's, the waiting one is
/// cancelled and its row gone at once, no row reading a cancelled status
/// (acceptance 9e), and a later post to the channel is committed under A and
/// under B nowhere; after a restart the channel B left is shown as a
/// channel not joined. Mutation: `FacadeSide::leave_channel` answering
/// `Done` without the store's Leave -- B's join row stays.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn leave_under_b_keeps_its_posts_cancels_the_waiting_one_and_takes_no_later_post() {
    let _focus = display::exclusive().await;
    let world = two_daemons_edited(limits(SMALL_PAYLOADS), |c| c).await;
    let b = add_identity(&world.a).await;
    tokio::task::block_in_place(|| peer_joins(&world.b, NEWS));
    joined_in_store(&world.a, &human(), NEWS);
    joined_in_store(&world.a, &b, NEWS);
    let unread_one = seed_post(&world.a, &b, &world.b_peer, NEWS, 0xc1, false);
    let kept_one = seed_post(&world.a, &b, &world.b_peer, NEWS, 0xc2, true);
    seed_pending_post(&world.a, &b, NEWS);
    front(&world.a, &b);
    let bus = Bus::connect().await;
    let (mut client, window) = started(&world, &bus, &b).await;
    let log = || format!("{}\n{}", client.log(), world.logs());

    // The waiting post's refused attempt is recorded before the dialog
    // counts, so the dialog's line does not depend on which comes first.
    let deadline = tokio::time::Instant::now() + PATIENCE;
    while attempted(&world.a, &b, NEWS) != 1 {
        assert!(
            tokio::time::Instant::now() < deadline,
            "the waiting post attempted\n{}",
            log()
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    // Not read by being shown: the unread post is still unread at the Leave.
    blur(&window, &log).await;
    open(&window, NEWS, &log).await;
    // The waiting post's row, drawn before the Leave: what shows that its
    // absence after it is the Leave's.
    window
        .until("the waiting post's row", outbound_row(&WAITING), &log)
        .await;
    press(
        &window,
        "the conversation's overflow",
        button(text(UiText::MoreOptions)),
        &log,
    )
    .await;
    press(
        &window,
        "Leave channel",
        named(text(UiText::LeaveChannel)),
        &log,
    )
    .await;
    for line in [
        UiText::LeaveKeepsUnreadOne,
        UiText::LeaveKeepsKeptOne,
        UiText::LeavePendingMayHaveReachedOne,
    ] {
        window.until(text(line), named(text(line)), &log).await;
    }
    press(
        &window,
        "the dialog's Leave",
        button(text(UiText::LeaveAction)),
        &log,
    )
    .await;
    window.until("ConfirmLeft", left_said(NEWS), &log).await;
    // Acceptance 9e: the cancelled post is gone from the conversation at
    // once, while ConfirmLeft is up, and no row shows a cancelled status.
    // The view keeps a removed row's space while it closes (swipe spec
    // section 5), which ran 2.3 to 3.5 s on a loaded host; the row itself is
    // neither drawn nor in the accessible tree from the render that removes
    // it -- the one
    // that shows ConfirmLeft -- so the first whole read after ConfirmLeft
    // holds no waiting row (j270). Mutation: the message bubble's
    // `visible: !row.leaving` removed, with both the row's close (its
    // `animate max-height`) and `LEAVING` lengthened to 15 s, fails it; with
    // either left short the row is gone, clipped or dropped, before the
    // first whole read, which came about 2 s after the Leave here. With the
    // fix and both lengthened it passes.
    // Only a partial read is read again: `read` skips a subtree whose call
    // failed, and a tree short of the conversation would pass a model that
    // kept the row.
    let cancelled = [
        LabelKey::Cancelled,
        LabelKey::CancelledMayHaveBeenReceived,
        LabelKey::CancelledMayHaveReachedChannel,
    ];
    let deadline = tokio::time::Instant::now() + PATIENCE;
    let tree = loop {
        let tree = window.read().await;
        // On every read, partial or whole: a cancelled status is never shown.
        assert!(
            !tree.iter().any(outbound_row(&cancelled)),
            "no cancelled row after the Leave:\n{}",
            crate::a11y::describe(&tree)
        );
        let whole = ["seeded 193", "seeded 194"].iter().all(|said| {
            tree.iter()
                .any(|e| e.role == "list item" && e.name.contains(said))
        });
        if whole {
            break tree;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "a whole read after the Leave:\n{}\n{}",
            crate::a11y::describe(&tree),
            log()
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    };
    assert!(
        !tree
            .iter()
            .any(|e| outbound_row(&WAITING)(e) || outbound_row(&cancelled)(e)),
        "no waiting and no cancelled row after the Leave:\n{}",
        crate::a11y::describe(&tree)
    );

    assert_eq!(joins(&world.a), [join_of(&human(), NEWS)].into());
    assert_eq!(pending(&world.a, &b, NEWS), 0, "the waiting post cancelled");
    let unread = |who: &EndpointId| posts(&world.a, "unread_inbound", who, NEWS);
    let kept = |who: &EndpointId| posts(&world.a, "kept_inbound", who, NEWS);
    assert_eq!(
        unread(&b),
        [unread_one.clone()].into(),
        "B's unread post stays"
    );
    assert_eq!(kept(&b), [kept_one.clone()].into(), "B's kept post stays");

    until_posted(
        &world.b,
        NEWS,
        "a later post committed under A",
        || !unread(&human()).is_empty(),
        &log,
    )
    .await;
    stays(
        "B takes no later post",
        || unread(&b) == [unread_one.clone()].into() && kept(&b) == [kept_one.clone()].into(),
        &log,
    )
    .await;
    assert!(client.terminate().success(), "{}", client.log());

    let (mut again, window) = started(&world, &bus, &b).await;
    let log = || format!("{}\n{}", again.log(), world.logs());
    window
        .until(
            "the left channel, shown as not joined after a restart",
            row(NEWS, Some(text(UiText::ChannelNotHeldTag))),
            &log,
        )
        .await;
    assert!(again.terminate().success(), "{}", again.log());
}

/// Swipe design §9 and its acceptance 8: a post to a channel that may
/// have reached it reads the channel's forms, never the peer's. B's #news
/// holds a waiting post with an attempt a process before this one made;
/// this one's attempt is refused (past the payload limit), so the row
/// reads `NeedsAttentionMayHaveReachedChannel` and not the peer form, and
/// its Cancel says `ConfirmSendingCanceledMayHaveReachedChannel` and not
/// the peer form. Mutation: `Item::label` returning the status's label
/// without `channel_label` -- the row reads the peer form.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_channel_post_that_may_have_reached_it_says_the_channel_on_its_row_and_its_cancel() {
    let _focus = display::exclusive().await;
    let world = two_daemons_edited(limits(SMALL_PAYLOADS), |c| c).await;
    let b = add_identity(&world.a).await;
    joined_in_store(&world.a, &b, NEWS);
    seed_attempted_post(&world.a, &b, NEWS);
    front(&world.a, &b);
    let bus = Bus::connect().await;
    let (mut client, window) = started(&world, &bus, &b).await;
    let log = || format!("{}\n{}", client.log(), world.logs());

    open(&window, NEWS, &log).await;
    let channel_form = [LabelKey::NeedsAttentionMayHaveReachedChannel];
    let row = window
        .until("the post's channel form", outbound_row(&channel_form), &log)
        .await;
    let peer = placeholder_en::label(LabelKey::NeedsAttentionMayHaveBeenReceived);
    assert!(
        !row.name.contains(peer),
        "the row says no peer: {}",
        row.name
    );

    window.activate(&row, "click").await;
    press(
        &window,
        "the post's Cancel",
        |e: &Element| e.role != "list item" && e.name == text(UiText::Cancel),
        &log,
    )
    .await;
    window
        .until(
            "the channel form of the cancel's snackbar",
            named(text(UiText::ConfirmSendingCanceledMayHaveReachedChannel)),
            &log,
        )
        .await;
    let read = window.read().await;
    assert!(
        !read.iter().any(|e| e
            .name
            .contains(text(UiText::ConfirmSendingCanceledMayHaveReached))),
        "no peer form of the snackbar:\n{}",
        crate::a11y::describe(&read)
    );
    assert_eq!(pending(&world.a, &b, NEWS), 0, "the post cancelled");
    assert!(client.terminate().success(), "{}", client.log());
}

/// §13, "a channel of the profile's `channels.desired` is the first
/// identity's, listed for it before any post, with no Leave offered
/// whether or not the first identity also joined it by its own act, and no
/// added identity holds it unless that identity joined it": A lists #room
/// with no post and its overflow offers Details and no Leave, though A
/// also holds a stored join of it; B lists its own channel and not #room;
/// a post to #room is committed under A and under B nowhere. Mutation: the
/// roster giving every identity's session the configuration's channels --
/// B takes the post.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_configurations_channel_is_the_first_identitys_with_no_leave() {
    let _focus = display::exclusive().await;
    let world = two_daemons_edited(desiring(ROOM), desiring(ROOM)).await;
    let b = add_identity(&world.a).await;
    joined_in_store(&world.a, &human(), ROOM);
    joined_in_store(&world.a, &b, NEWS);
    let bus = Bus::connect().await;
    let (mut client, window) = started(&world, &bus, &b).await;
    let log = || format!("{}\n{}", client.log(), world.logs());
    window.until("A in front", switch_naming(false), &log).await;

    window
        .until(
            "A's #room, listed before any post",
            row(ROOM, Some(text(UiText::ChannelNoPostsYet))),
            &log,
        )
        .await;
    open(&window, ROOM, &log).await;
    press(
        &window,
        "the conversation's overflow",
        button(text(UiText::MoreOptions)),
        &log,
    )
    .await;
    window
        .until("Details", named(text(UiText::Details)), &log)
        .await;
    let tree = window.read().await;
    assert!(
        !tree.iter().any(named(text(UiText::LeaveChannel))),
        "no Leave on the configuration's channel\n{}",
        crate::a11y::describe(&tree)
    );
    let hand = display::Hand::new();
    hand.key(display::ESCAPE);

    blur(&window, &log).await;
    switch_to(&window, true, &log).await;
    window.until("B's own row", row(NEWS, None), &log).await;
    let tree = window.read().await;
    assert!(
        !tree.iter().any(row(ROOM, None)),
        "B shows nothing of #room\n{}",
        crate::a11y::describe(&tree)
    );

    let unread = |who: &EndpointId| posts(&world.a, "unread_inbound", who, ROOM);
    until_posted(
        &world.b,
        ROOM,
        "a post committed under A",
        || !unread(&human()).is_empty(),
        &log,
    )
    .await;
    stays("no post under B", || unread(&b).is_empty(), &log).await;
    assert!(client.terminate().success(), "{}", client.log());
}

/// §13, "Remove of B leaves no row of B's joins": B's stored join of #news
/// is gone once Remove is confirmed on B's page, and A's join stays.
/// Mutation: `channel_joins` left out of the tables Remove deletes from --
/// B's row stays.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn remove_of_b_leaves_no_row_of_its_joins() {
    let _focus = display::exclusive().await;
    let world = two_daemons().await;
    let b = add_identity(&world.a).await;
    joined_in_store(&world.a, &b, NEWS);
    joined_in_store(&world.a, &human(), ROOM);
    let bus = Bus::connect().await;
    let (mut client, window) = started(&world, &bus, &b).await;
    let log = || format!("{}\n{}", client.log(), world.logs());

    open_row(&window, ALIAS, &log).await;
    open_overflow(&window, UiText::RemoveIdentity, &log).await;
    press(
        &window,
        "Remove this identity",
        named(text(UiText::RemoveIdentity)),
        &log,
    )
    .await;
    press(
        &window,
        "the dialog's Remove",
        button(text(UiText::IdentityRemoveConfirm)),
        &log,
    )
    .await;
    until_lease_of(&world.a.binding(), &b, false, &client).await;
    let deadline = tokio::time::Instant::now() + PATIENCE;
    while joins(&world.a) != [join_of(&human(), ROOM)].into() {
        assert!(
            tokio::time::Instant::now() < deadline,
            "B's join row is gone, A's stays: {:?}\n{}",
            joins(&world.a),
            log()
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(client.terminate().success(), "{}", client.log());
}

/// §13, "a Join the session refuses stores nothing and is shown as refused
/// under a text that names no cause and does not say to try again", with
/// the daemon holding its one subscription (`max_subscriptions: 1`) for
/// A's #room: B's Join of #news is shown `JoinRefusedSession` and writes
/// no row. A then leaves #room, freeing the daemon's one place, and for a
/// minute after the refusal no post to #news reaches B: the refused Join
/// is not tried again. The control: B's Join pressed again then joins it,
/// and a post reaches B. No mutation was run (a retry has no one-line
/// switch in the product to turn on); the control shows a retry would
/// have been heard.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_join_the_session_refuses_stores_nothing_and_is_not_tried_again() {
    let _focus = display::exclusive().await;
    let world = two_daemons_edited(limits(ONE_SUBSCRIPTION), |c| c).await;
    let b = add_identity(&world.a).await;
    tokio::task::block_in_place(|| peer_joins(&world.b, NEWS));
    joined_in_store(&world.a, &human(), ROOM);
    front(&world.a, &b);
    let bus = Bus::connect().await;
    let (mut client, window) = started(&world, &bus, &b).await;
    let log = || format!("{}\n{}", client.log(), world.logs());
    let pid = client.child.id();

    join(&window, pid, NEWS, &log).await;
    window
        .until(
            "JoinRefusedSession",
            named(text(UiText::JoinRefusedSession)),
            &log,
        )
        .await;
    let refused_at = tokio::time::Instant::now();
    assert_eq!(
        joins(&world.a),
        [join_of(&human(), ROOM)].into(),
        "nothing stored"
    );
    press(
        &window,
        "the page's back arrow",
        button(text(UiText::JoinClose)),
        &log,
    )
    .await;

    // A leaves #room: the daemon's one place is free.
    switch_to(&window, false, &log).await;
    open(&window, ROOM, &log).await;
    press(
        &window,
        "the conversation's overflow",
        button(text(UiText::MoreOptions)),
        &log,
    )
    .await;
    press(
        &window,
        "Leave channel",
        named(text(UiText::LeaveChannel)),
        &log,
    )
    .await;
    press(
        &window,
        "the dialog's Leave",
        button(text(UiText::LeaveAction)),
        &log,
    )
    .await;
    window.until("ConfirmLeft", left_said(ROOM), &log).await;
    let deadline = tokio::time::Instant::now() + PATIENCE;
    while !joins(&world.a).is_empty() {
        assert!(
            tokio::time::Instant::now() < deadline,
            "A left #room\n{}",
            log()
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }

    let unread = || posts(&world.a, "unread_inbound", &b, NEWS);
    let mut n = 0;
    while tokio::time::Instant::now() < refused_at + Duration::from_secs(60) {
        n += 1;
        tokio::task::block_in_place(|| publish(&world.b, NEWS, &format!("unheard {n}")));
        assert!(unread().is_empty(), "a post reached B after {n}\n{}", log());
        assert!(joins(&world.a).is_empty(), "nothing stored since");
        tokio::time::sleep(Duration::from_secs(2)).await;
    }

    switch_to(&window, true, &log).await;
    join(&window, pid, NEWS, &log).await;
    window.until("ConfirmJoined", joined_said(NEWS), &log).await;
    blur(&window, &log).await;
    until_posted(
        &world.b,
        NEWS,
        "the control: a post under B once it joined",
        || !unread().is_empty(),
        &log,
    )
    .await;
    assert!(client.terminate().success(), "{}", client.log());
}

/// STATE.md's paragraph and the plan's E1 entry: a stored join the
/// session is refused at its open leaves the session open. B holds stored
/// joins of #news and #room on a daemon with one place
/// (`max_subscriptions: 1`): one of the two rows reads
/// `ChannelNotJoinedNow`, the other is joined -- a post to it reaches B --
/// and B's lease is held throughout. No mutation was run.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_stored_join_refused_at_the_open_leaves_the_session_open() {
    let _focus = display::exclusive().await;
    let world = two_daemons_edited(limits(ONE_SUBSCRIPTION), |c| c).await;
    let b = add_identity(&world.a).await;
    tokio::task::block_in_place(|| {
        peer_joins(&world.b, NEWS);
        peer_joins(&world.b, ROOM);
    });
    joined_in_store(&world.a, &b, NEWS);
    joined_in_store(&world.a, &b, ROOM);
    front(&world.a, &b);
    let bus = Bus::connect().await;
    let (mut client, window) = started(&world, &bus, &b).await;
    let log = || format!("{}\n{}", client.log(), world.logs());

    let not_now = text(UiText::ChannelNotJoinedNow);
    let refused = window
        .until(
            "one stored join not joined now",
            move |e: &Element| (row(NEWS, Some(not_now))(e)) || (row(ROOM, Some(not_now))(e)),
            &log,
        )
        .await;
    let (granted, other) = if refused.name.contains(&format!("#{NEWS}")) {
        (ROOM, NEWS)
    } else {
        (NEWS, ROOM)
    };
    let tree = window.read().await;
    assert!(
        !tree.iter().any(row(granted, Some(not_now))),
        "#{granted} is joined, #{other} is not\n{}",
        crate::a11y::describe(&tree)
    );
    blur(&window, &log).await;
    until_posted(
        &world.b,
        granted,
        "a post on the joined one under B",
        || !posts(&world.a, "unread_inbound", &b, granted).is_empty(),
        &log,
    )
    .await;
    until_lease_of(&world.a.binding(), &b, true, &client).await;
    assert!(client.running(), "{}", client.report());
    assert_eq!(
        joins(&world.a),
        [join_of(&b, NEWS), join_of(&b, ROOM)].into(),
        "the refused join's row stays"
    );
    assert!(client.terminate().success(), "{}", client.log());
}

/// §13, "the command-line client joins and leaves as the graphical
/// clients do and lists for an identity the channels they list for it,
/// each command naming its identity": `channels join news --endpoint
/// zelinda` and `--endpoint` the first identity, then the desktop's next
/// start lists #news for B before any post and both sessions take a post;
/// `channels leave news --endpoint zelinda --confirm leave`, then the
/// desktop's next start shows #news for B as a channel not joined and a
/// later post is committed under A and under B nowhere. Mutation: the
/// roster handing the sessions none of their stored joins -- no post
/// reaches either identity after the command line's joins.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_command_lines_join_and_leave_as_b_are_what_the_desktop_shows_next() {
    let _focus = display::exclusive().await;
    let world = two_daemons().await;
    let b = add_identity(&world.a).await;
    let first = human();
    tokio::task::block_in_place(|| {
        peer_joins(&world.b, NEWS);
        for who in [ALIAS, first.as_str()] {
            let out = cli_ok(&world.a, &["channels", "join", NEWS, "--endpoint", who]);
            assert!(out.starts_with(&format!("joined #{NEWS} as ")), "{out}");
        }
        let listed = cli_ok(&world.a, &["channels", "--endpoint", ALIAS]);
        assert!(
            listed.starts_with(&format!("#{NEWS}  joined  0 unread")),
            "{listed}"
        );
    });
    assert_eq!(
        joins(&world.a),
        [join_of(&b, NEWS), join_of(&first, NEWS)].into()
    );
    front(&world.a, &b);
    let bus = Bus::connect().await;
    let (mut client, window) = started(&world, &bus, &b).await;
    let log = || format!("{}\n{}", client.log(), world.logs());
    window
        .until(
            "B's #news, listed before any post",
            row(NEWS, Some(text(UiText::ChannelNoPostsYet))),
            &log,
        )
        .await;
    blur(&window, &log).await;
    let unread = |who: &EndpointId| posts(&world.a, "unread_inbound", who, NEWS);
    until_posted(
        &world.b,
        NEWS,
        "a post under both",
        || !unread(&b).is_disjoint(&unread(&first)),
        &log,
    )
    .await;
    assert!(client.terminate().success(), "{}", client.log());

    let held = unread(&b);
    tokio::task::block_in_place(|| {
        let left = cli_ok(
            &world.a,
            &[
                "channels",
                "leave",
                NEWS,
                "--endpoint",
                ALIAS,
                "--confirm",
                "leave",
            ],
        );
        assert!(
            left.starts_with(&format!("left #{NEWS} as {}", b.as_str())),
            "{left}"
        );
        let listed = cli_ok(&world.a, &["channels", "--endpoint", ALIAS]);
        assert!(
            listed.starts_with(&format!("#{NEWS}  not-joined  {} unread", held.len())),
            "{listed}"
        );
    });
    assert_eq!(joins(&world.a), [join_of(&first, NEWS)].into());

    let (mut again, window) = started(&world, &bus, &b).await;
    let log = || format!("{}\n{}", again.log(), world.logs());
    window
        .until(
            "#news shown as not joined for B",
            row(NEWS, Some(text(UiText::ChannelNotHeldTag))),
            &log,
        )
        .await;
    blur(&window, &log).await;
    let before = unread(&first);
    until_posted(
        &world.b,
        NEWS,
        "a later post under A",
        || unread(&first).len() > before.len(),
        &log,
    )
    .await;
    stays("no later post under B", || unread(&b) == held, &log).await;
    assert!(again.terminate().success(), "{}", again.log());
}
