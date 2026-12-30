// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The shipped client's window as a screen reader is handed it: its tree
//! read over AT-SPI from the platform adapter, and its controls pressed
//! through their accessible actions -- the way a person who cannot use a
//! pointer reaches them, and how these cases press anything, but for the
//! focus ring's, whose key and click are the display's (`ring.rs`).
//!
//! Needs the AT-SPI bus a screen reader would use, with accessibility
//! switched on and the registry answering, which `tools/ci/with_display.sh`
//! stands up beside the display. Required, not skipped: without it the
//! adapter exports nothing, and a case that found nothing because nobody
//! was listening would prove nothing.

use std::collections::HashMap;
use std::time::Duration;

use atspi::ObjectRefOwned;
use atspi::proxy::accessible::{AccessibleProxy, ObjectRefExt as _};
use atspi::proxy::action::ActionProxy;
use atspi::proxy::component::ComponentProxy;
use atspi::proxy::text::TextProxy;
use atspi::{CoordType, State};
use futures_util::future::{LocalBoxFuture, join, join_all, join5};

use crate::common::PATIENCE;

/// The registry every application on the bus is listed under.
const REGISTRY: &str = "org.a11y.atspi.Registry";

/// How long one AT-SPI or bus method call waits for its reply. zbus waits
/// forever by default, and every wait here asks its deadline ([`PATIENCE`])
/// only between calls, so a peer that is connected and never answers would
/// hold one call, and the case with it, past the deadline. One call ending
/// well inside `PATIENCE` is what lets the deadline be asked: a silent
/// adapter fails the call, and the case, instead of hanging it.
/// `method_timeout_ends_a_silent_call` fails if the connection stops
/// carrying it.
const CALL_TIMEOUT: Duration = Duration::from_secs(10);

/// The pause between two reads of the tree in the waits below
/// ([`deadline_message`] counts it into how far apart two fetches of the
/// tree can be).
const POLL: Duration = Duration::from_millis(100);

/// `reply` as the tree is read: a call that failed because the element
/// went away is `None`, a call that went unanswered for [`CALL_TIMEOUT`]
/// fails the case. Read as "gone" it would be a silent pass for every case
/// that asserts a control is absent from a tree that a silent adapter left
/// short.
fn answered<T>(reply: zbus::Result<T>, call: &str) -> Option<T> {
    match reply {
        Ok(value) => Some(value),
        Err(zbus::Error::InputOutput(e)) if e.kind() == std::io::ErrorKind::TimedOut => {
            panic!("the AT-SPI adapter never answered {call} within {CALL_TIMEOUT:?}")
        }
        Err(_) => None,
    }
}

/// A bus-daemon call's error as [`answered`] reads it: a transport failure
/// (a timeout among them) stays the `zbus::Error` it was.
fn bus_error(e: zbus::fdo::Error) -> zbus::Error {
    match e {
        zbus::fdo::Error::ZBus(inner) => inner,
        other => other.into(),
    }
}

/// A control [`Window::until_snackbar_and_undo`] waits for: what it is called in a failure, and the test for it.
pub(crate) type Wanted<'a> = (&'a str, &'a dyn Fn(&Element) -> bool);

/// One element of the tree, as read at one moment.
#[derive(Debug, Clone)]
pub(crate) struct Element {
    pub(crate) role: String,
    pub(crate) name: String,
    pub(crate) description: String,
    pub(crate) attributes: HashMap<String, String>,
    pub(crate) actions: Vec<String>,
    at: ObjectRefOwned,
}

/// The accessibility bus, connected.
pub(crate) struct Bus {
    conn: zbus::Connection,
    address: String,
}

impl Bus {
    /// The bus a screen reader would use: `AT_SPI_BUS_ADDRESS` when it is
    /// set, otherwise the address the session bus's `org.a11y.Bus` gives,
    /// which is how a screen reader finds it.
    pub(crate) async fn connect() -> Self {
        let address = match std::env::var("AT_SPI_BUS_ADDRESS") {
            Ok(address) => address,
            Err(_) => Self::from_session().await,
        };
        let conn = zbus::connection::Builder::address(address.as_str())
            .expect("an AT-SPI bus address")
            .method_timeout(CALL_TIMEOUT)
            .build()
            .await
            .expect("the AT-SPI bus answers");
        Self { conn, address }
    }

    async fn from_session() -> String {
        let session = zbus::connection::Builder::session()
            .expect("a session bus address")
            .method_timeout(CALL_TIMEOUT)
            .build()
            .await
            .unwrap_or_else(|e| {
                panic!(
                    "no session bus ({e}): the accessibility cases read the window over \
                 AT-SPI (run under tools/ci/with_display.sh)"
                )
            });
        let reply = session
            .call_method(
                Some("org.a11y.Bus"),
                "/org/a11y/bus",
                Some("org.a11y.Bus"),
                "GetAddress",
                &(),
            )
            .await
            .unwrap_or_else(|e| panic!("the session bus has no AT-SPI bus: {e}"));
        reply.body().deserialize::<String>().expect("an address")
    }

    /// The window of the client running as `pid`, once the registry lists
    /// it: several clients share the bus when cases run in parallel, so it
    /// is found by its process, never by its name.
    pub(crate) async fn window_of(&self, pid: u32, log: impl Fn() -> String) -> Window<'_> {
        let deadline = tokio::time::Instant::now() + PATIENCE;
        loop {
            if let Some(app) = self.application(pid).await {
                let window = Window { bus: self, app };
                if !window.read().await.is_empty() {
                    return window;
                }
            }
            assert!(
                tokio::time::Instant::now() < deadline,
                "the client's window (pid {pid}) never reached the AT-SPI registry, \
                 which lists {:?}: {}",
                self.listed().await,
                log()
            );
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }

    /// What the registry lists: each application's name and process.
    async fn listed(&self) -> Vec<(String, Option<u32>)> {
        let Ok(root) = self.registry().await else {
            return Vec::new();
        };
        let Ok(dbus) = zbus::fdo::DBusProxy::new(&self.conn).await else {
            return Vec::new();
        };
        let mut out = Vec::new();
        let apps = answered(root.get_children().await, "GetChildren").unwrap_or_default();
        for app in apps {
            let name = match app.as_accessible_proxy(&self.conn).await {
                Ok(proxy) => answered(proxy.name().await, "Name").unwrap_or_default(),
                Err(e) => format!("({e})"),
            };
            let pid = match app.name() {
                Some(owner) => answered(
                    dbus.get_connection_unix_process_id(zbus::names::BusName::from(owner.clone()))
                        .await
                        .map_err(bus_error),
                    "GetConnectionUnixProcessId",
                ),
                None => None,
            };
            out.push((name, pid));
        }
        out
    }

    async fn registry(&self) -> zbus::Result<AccessibleProxy<'_>> {
        AccessibleProxy::builder(&self.conn)
            .destination(REGISTRY)?
            .cache_properties(zbus::proxy::CacheProperties::No)
            .build()
            .await
    }

    async fn application(&self, pid: u32) -> Option<ObjectRefOwned> {
        let root = self.registry().await.ok()?;
        self.application_under(&root, pid).await
    }

    /// `application` against a given registry root. An unanswered call
    /// fails the case, as in [`Window::read`]: read as "not listed yet" it
    /// would be retried until `PATIENCE` and blamed on the client.
    async fn application_under(
        &self,
        root: &AccessibleProxy<'_>,
        pid: u32,
    ) -> Option<ObjectRefOwned> {
        let dbus = zbus::fdo::DBusProxy::new(&self.conn).await.ok()?;
        for app in answered(root.get_children().await, "GetChildren")? {
            let Some(name) = app.name() else { continue };
            let owner = zbus::names::BusName::from(name.clone());
            let its_pid = answered(
                dbus.get_connection_unix_process_id(owner)
                    .await
                    .map_err(bus_error),
                "GetConnectionUnixProcessId",
            );
            if its_pid == Some(pid) {
                return Some(app);
            }
        }
        None
    }
}

/// An AT-SPI object event's body, `siiva{sv}`: its kind, two details,
/// its data -- an announcement's text -- and properties.
type Event = (
    String,
    i32,
    i32,
    zbus::zvariant::OwnedValue,
    HashMap<String, zbus::zvariant::OwnedValue>,
);

/// What a screen reader is told to say: the `Announcement` events one
/// client's live regions raise, heard on the bus as they are sent.
pub(crate) struct Announcements {
    stream: zbus::MessageStream,
    from: String,
    heard: Vec<String>,
}

impl Announcements {
    /// What `message` tells a screen reader to say, when it is this
    /// client's and says something. The app speaks through two live
    /// regions and empties the one it is not using each time it speaks
    /// (`announce_in` in ui-slint), and that empty text is raised as an
    /// announcement too, which a listener can hear without the text beside
    /// it (#898's CI heard `[""]` alone, its listener started just after
    /// the app's start). A screen reader says nothing for it, so neither
    /// does this.
    fn said(&self, message: &zbus::Message) -> Option<String> {
        let header = message.header();
        if header.sender().map(zbus::names::UniqueName::as_str) != Some(self.from.as_str()) {
            return None;
        }
        let (_, _, _, said, _) = message.body().deserialize::<Event>().ok()?;
        String::try_from(said).ok().filter(|said| !said.is_empty())
    }

    /// Wait until `text` is announced, and return everything heard so far.
    pub(crate) async fn until(&mut self, text: &str, log: impl Fn() -> String) -> Vec<String> {
        use futures_util::StreamExt as _;
        let deadline = tokio::time::Instant::now() + PATIENCE;
        while !self.heard.iter().any(|h| h == text) {
            let next = tokio::time::timeout_at(deadline, self.stream.next()).await;
            let Ok(Some(Ok(message))) = next else {
                panic!(
                    "never announced: {text:?}; heard {:?}\n{}",
                    self.heard,
                    log()
                );
            };
            if let Some(said) = self.said(&message) {
                self.heard.push(said);
            }
        }
        self.heard.clone()
    }

    /// Everything announced within `quiet` from now, after what was heard
    /// before: an absence is watched for that long, never inferred.
    pub(crate) async fn within(&mut self, quiet: std::time::Duration) -> Vec<String> {
        use futures_util::StreamExt as _;
        let before = self.heard.len();
        let deadline = tokio::time::Instant::now() + quiet;
        while let Ok(Some(Ok(message))) =
            tokio::time::timeout_at(deadline, self.stream.next()).await
        {
            if let Some(said) = self.said(&message) {
                self.heard.push(said);
            }
        }
        self.heard[before..].to_vec()
    }

    /// What [`Self::within`] hears, less the connectivity line's own
    /// words: that line announces each change of the daemons' link when
    /// it happens, which can fall inside any quiet window on a loaded
    /// host (the merge queue heard "Online, limited" while a case watched
    /// a conversation open in silence, #958), and is not what such a case
    /// watches.
    pub(crate) async fn within_apart_from_connectivity(
        &mut self,
        quiet: std::time::Duration,
    ) -> Vec<String> {
        use interweave_human_ui_model::{UiText, placeholder_en};
        let connectivity = [
            UiText::StateShortDirect,
            UiText::StateShortRelayed,
            UiText::StateShortPartial,
            UiText::StateShortOffline,
            UiText::StateShortUnknown,
        ]
        .map(placeholder_en::text);
        self.within(quiet)
            .await
            .into_iter()
            .filter(|said| !connectivity.contains(&said.as_str()))
            .collect()
    }
}

/// Where one client's keyboard focus lands, heard as the adapter tells a
/// screen reader: each move raises `StateChanged` `focused` with detail 1
/// on the node that gained it (`accesskit_atspi_common`'s
/// `focus_moved`, 0.19 and 0.21 alike), sent as the move is made. A walk that waits for each
/// key's move before pressing the next does not step past what it is
/// looking for, as a read after a key can: the read may still show the
/// key before, and the next key then lands past the target (j293). A
/// move heard late pairs a key with the move before it, so the walk that
/// stops on a heard element listens a while longer for a gain after it
/// and reads that the element holds focus (`page_to_top`).
pub(crate) struct FocusMoves {
    stream: zbus::MessageStream,
    from: String,
}

impl FocusMoves {
    /// Where `message` says focus landed, when it is this client's gain.
    fn gained(&self, message: &zbus::Message) -> Option<ObjectRefOwned> {
        let header = message.header();
        if header.sender().map(zbus::names::UniqueName::as_str) != Some(self.from.as_str()) {
            return None;
        }
        let (kind, detail1, _, _, _) = message.body().deserialize::<Event>().ok()?;
        if kind != "focused" || detail1 != 1 {
            return None;
        }
        ObjectRefOwned::try_from(&header).ok()
    }

    /// Forget every move heard within `quiet` of the last: what a click
    /// or a key before the walk moved is not taken for the walk's first
    /// key. A move sent later than `quiet` is still taken for it, which
    /// `page_to_top` checks where it stops. Fails when moves go on past
    /// [`PATIENCE`] (`drain_quiet`'s bound,
    /// `drain_quiet_gives_up_on_a_stream_that_keeps_talking`).
    pub(crate) async fn settle(&mut self, quiet: Duration) {
        let drained = drain_quiet(&mut self.stream, quiet, PATIENCE).await;
        assert!(
            drained.is_some(),
            "focus moves did not go quiet for {quiet:?} within {PATIENCE:?}"
        );
    }

    /// Whether this client gains focus anywhere within `wait`: a key
    /// pressed before the walk heard its own move is heard here.
    pub(crate) async fn gains_within(&mut self, wait: Duration) -> bool {
        use futures_util::StreamExt as _;
        let deadline = tokio::time::Instant::now() + wait;
        while let Ok(Some(Ok(message))) =
            tokio::time::timeout_at(deadline, self.stream.next()).await
        {
            if self.gained(&message).is_some() {
                return true;
            }
        }
        false
    }
}

/// Take what `stream` sends until it sends nothing for `quiet`: answers
/// how many items it took, or `None` once `limit` has passed with items
/// still coming (`drain_quiet_gives_up_on_a_stream_that_keeps_talking`).
async fn drain_quiet<S>(stream: &mut S, quiet: Duration, limit: Duration) -> Option<usize>
where
    S: futures_util::Stream + Unpin,
{
    use futures_util::StreamExt as _;
    let deadline = tokio::time::Instant::now() + limit;
    let mut taken = 0;
    while let Ok(Some(_)) = tokio::time::timeout(quiet, stream.next()).await {
        taken += 1;
        if tokio::time::Instant::now() >= deadline {
            return None;
        }
    }
    Some(taken)
}

/// One client's window on the bus.
pub(crate) struct Window<'b> {
    bus: &'b Bus,
    app: ObjectRefOwned,
}

impl Window<'_> {
    /// Start hearing this client's announcements: only those sent from
    /// now on.
    pub(crate) async fn announcements(&self) -> Announcements {
        let rule = zbus::MatchRule::builder()
            .msg_type(zbus::message::Type::Signal)
            .interface("org.a11y.atspi.Event.Object")
            .expect("an interface")
            .member("Announcement")
            .expect("a member")
            .build();
        let stream = zbus::MessageStream::for_match_rule(rule, &self.bus.conn, None)
            .await
            .expect("the bus takes the match");
        Announcements {
            stream,
            from: self.app.name().expect("a bus name").to_string(),
            heard: Vec::new(),
        }
    }

    /// Start hearing where this client's focus lands, from the moves made
    /// now on. The rule names the client and the `focused` state, so no
    /// other application's traffic, nor this one's other states (a node
    /// removed raises `defunct`), reaches the stream: it would hold off
    /// [`FocusMoves::settle`]'s quiet, and a stream left unread while the
    /// tree is read fills its channel and stalls the connection's reader
    /// (zbus 5's per-rule broadcast, 64 deep).
    pub(crate) async fn focus_moves(&self) -> FocusMoves {
        let from = self.app.name().expect("a bus name").to_string();
        let rule = zbus::MatchRule::builder()
            .msg_type(zbus::message::Type::Signal)
            .sender(from.as_str())
            .expect("a sender")
            .interface("org.a11y.atspi.Event.Object")
            .expect("an interface")
            .member("StateChanged")
            .expect("a member")
            .arg(0, "focused")
            .expect("an arg0")
            .build();
        let stream = zbus::MessageStream::for_match_rule(rule, &self.bus.conn, None)
            .await
            .expect("the bus takes the match");
        FocusMoves { stream, from }
    }

    /// The element focus lands on next, heard from `moves`. A node gone
    /// before it is read is passed over for the move after it. Fails when
    /// no move is heard within [`PATIENCE`]: a key that moved no focus a
    /// screen reader is told of (Slint gives the adapter a focused item's
    /// nearest accessible one, so a stop inside the node that held focus
    /// would be one).
    pub(crate) async fn next_focused(
        &self,
        moves: &mut FocusMoves,
        log: impl Fn() -> String,
    ) -> Element {
        use futures_util::StreamExt as _;
        let deadline = tokio::time::Instant::now() + PATIENCE;
        loop {
            let next = tokio::time::timeout_at(deadline, moves.stream.next()).await;
            let Ok(Some(Ok(message))) = next else {
                panic!("no focus move heard within {PATIENCE:?}\n{}", log());
            };
            let Some(at) = moves.gained(&message) else {
                continue;
            };
            let Ok(node) = at.as_accessible_proxy(&self.bus.conn).await else {
                continue;
            };
            if let Some(element) = self.element(&node, at.clone()).await {
                return element;
            }
        }
    }

    /// Every focus gain heard from `moves`, in order, up to and including
    /// the first on an element `found` accepts, each as `role: name [actions]` --
    /// the window itself included, which [`Self::next_focused`] would
    /// read as any element -- or `(gone)` for a node gone before it is
    /// read, which is kept, not passed over: the caller decides what an
    /// unread gain means. Fails when `found` hears none within
    /// [`PATIENCE`], naming what was heard.
    pub(crate) async fn gains_until(
        &self,
        moves: &mut FocusMoves,
        found: impl Fn(&Element) -> bool,
        log: impl Fn() -> String,
    ) -> Vec<String> {
        use futures_util::StreamExt as _;
        let deadline = tokio::time::Instant::now() + PATIENCE;
        let mut heard = Vec::new();
        loop {
            let next = tokio::time::timeout_at(deadline, moves.stream.next()).await;
            let Ok(Some(Ok(message))) = next else {
                panic!(
                    "no wanted focus gain within {PATIENCE:?}; heard {heard:?}\n{}",
                    log()
                );
            };
            let Some(at) = moves.gained(&message) else {
                continue;
            };
            let element = match at.as_accessible_proxy(&self.bus.conn).await {
                Ok(node) => self.element(&node, at.clone()).await,
                Err(_) => None,
            };
            let Some(element) = element else {
                heard.push("(gone)".to_owned());
                continue;
            };
            heard.push(format!(
                "{}: {} {:?}",
                element.role, element.name, element.actions
            ));
            if found(&element) {
                return heard;
            }
        }
    }

    /// Every element under the application, depth first (pre-order). An
    /// element that goes away while it is read is left out, and its
    /// subtree with it: the tree is live.
    ///
    /// The D-Bus calls run concurrently: one element's properties
    /// together, and sibling subtrees together. A read is the cost of every
    /// wait and check in a case, and on a loaded host the sequential walk
    /// took about 120 ms per element, seconds for a window, which a timed
    /// control (the snackbar, up for 6 s once focus has left its span; it
    /// waits while focus is in the span, `snack_wait`) has to fit within. The order
    /// does not depend on which call answers first: each subtree is
    /// collected in child order and the subtrees are concatenated in it.
    pub(crate) async fn read(&self) -> Vec<Element> {
        self.subtree(self.app.clone()).await
    }

    fn subtree(&self, at: ObjectRefOwned) -> LocalBoxFuture<'_, Vec<Element>> {
        Box::pin(async move {
            let Ok(node) = at.as_accessible_proxy(&self.bus.conn).await else {
                return Vec::new();
            };
            let (children, element) =
                join(node.get_children(), self.element(&node, at.clone())).await;
            let Some(children) = answered(children, "GetChildren") else {
                return Vec::new();
            };
            let below = join_all(children.into_iter().map(|child| self.subtree(child)));
            element
                .into_iter()
                .chain(below.await.into_iter().flatten())
                .collect()
        })
    }

    async fn element(&self, node: &AccessibleProxy<'_>, at: ObjectRefOwned) -> Option<Element> {
        let (role, name, description, attributes, actions) = join5(
            node.get_role(),
            node.name(),
            node.description(),
            node.get_attributes(),
            self.actions_at(&at),
        )
        .await;
        Some(Element {
            // The role's name as a screen reader computes it: the adapter
            // answers GetRole and not GetRoleName.
            role: answered(role, "GetRole")?.name().to_owned(),
            name: answered(name, "Name")?,
            description: answered(description, "Description").unwrap_or_default(),
            attributes: answered(attributes, "GetAttributes").unwrap_or_default(),
            actions,
            at,
        })
    }

    /// Wait until one read holds a snackbar's text and its Undo, and return
    /// them in that order (a second read for the Undo would find the
    /// snackbar gone): when the deadline passes with the text found and the Undo
    /// not, the failure says which of the host's load or the client's
    /// missing Undo the reads allow ([`deadline_message`]).
    pub(crate) async fn until_snackbar_and_undo(
        &self,
        text_name: &str,
        text: &dyn Fn(&Element) -> bool,
        undo: &dyn Fn(&Element) -> bool,
        log: impl Fn() -> String,
    ) -> [Element; 2] {
        let wanted: [Wanted<'_>; 2] = [(text_name, text), ("the snackbar's Undo", undo)];
        self.until_all_noting(&wanted, Some((0, 1)), log)
            .await
            .try_into()
            .expect("one element per predicate")
    }

    /// `snackbar` is the indexes into `wanted` of a snackbar's text and
    /// of its Undo, for the failure's note.
    async fn until_all_noting(
        &self,
        wanted: &[Wanted<'_>],
        snackbar: Option<(usize, usize)>,
        log: impl Fn() -> String,
    ) -> Vec<Element> {
        let deadline = tokio::time::Instant::now() + PATIENCE;
        let mut reads = Vec::new();
        loop {
            let started = tokio::time::Instant::now();
            let tree = self.read().await;
            reads.push(started.elapsed());
            let found: Vec<Option<Element>> = wanted
                .iter()
                .map(|(_, f)| tree.iter().find(|e| f(e)).cloned())
                .collect();
            if found.iter().all(Option::is_some) {
                return found.into_iter().flatten().collect();
            }
            // Only what this read lacked: the rest it showed.
            let missing: Vec<&str> = wanted
                .iter()
                .zip(&found)
                .filter(|(_, e)| e.is_none())
                .map(|((n, _), _)| *n)
                .collect();
            let present: Vec<bool> = found.iter().map(Option::is_some).collect();
            assert!(
                tokio::time::Instant::now() < deadline,
                "never in one read of the tree: {}\n{}\n{}{}",
                missing.join(" and "),
                describe(&tree),
                log(),
                deadline_message(snackbar, &present, &reads)
            );
            tokio::time::sleep(POLL).await;
        }
    }

    /// Wait until the tree holds an element `found` accepts, and return it.
    pub(crate) async fn until(
        &self,
        what: &str,
        found: impl Fn(&Element) -> bool,
        log: impl Fn() -> String,
    ) -> Element {
        let deadline = tokio::time::Instant::now() + PATIENCE;
        let mut reads = Vec::new();
        loop {
            let started = tokio::time::Instant::now();
            let tree = self.read().await;
            reads.push(started.elapsed());
            if let Some(element) = tree.iter().find(|e| found(e)) {
                return element.clone();
            }
            assert!(
                tokio::time::Instant::now() < deadline,
                "never in the tree: {what}\n{}\n{}{}",
                describe(&tree),
                log(),
                deadline_message(None, &[], &reads)
            );
            tokio::time::sleep(POLL).await;
        }
    }

    /// The text `element` holds, read through its AT-SPI Text interface as
    /// a screen reader reads a field's value: all of it.
    ///
    /// One `GetText(0, -1)`, -1 being AT-SPI's "to the end": the adapter
    /// resolves both ends against the same tree. Reading `CharacterCount`
    /// first and passing it as the end is two calls, and a text that grew
    /// shorter between them is refused "Index is too big." (#981's
    /// `card_save` run failed so).
    pub(crate) async fn text_of(&self, element: &Element) -> String {
        let proxy = TextProxy::builder(&self.bus.conn)
            .destination(element.at.name().expect("a bus name").clone())
            .expect("a destination")
            .path(element.at.path().clone())
            .expect("a path")
            .cache_properties(zbus::proxy::CacheProperties::No)
            .build()
            .await
            .expect("a text proxy");
        proxy.get_text(0, -1).await.expect("its text")
    }

    /// Where `element` is drawn in its window, as `(x, y, width, height)`:
    /// what a screen magnifier follows.
    pub(crate) async fn extents(&self, element: &Element) -> (i32, i32, i32, i32) {
        let proxy = ComponentProxy::builder(&self.bus.conn)
            .destination(element.at.name().expect("a bus name").clone())
            .expect("a destination")
            .path(element.at.path().clone())
            .expect("a path")
            .cache_properties(zbus::proxy::CacheProperties::No)
            .build()
            .await
            .expect("a component proxy");
        proxy
            .get_extents(CoordType::Window)
            .await
            .expect("its extents")
    }

    /// [`Self::extents`] of every one of `elements`, read together until two
    /// passes in a row agree: where they stand relative to each other in one
    /// drawn frame. Two separate reads can straddle a scroll (the focus
    /// landing on one of them scrolls it into view), and then compare a
    /// position from before with one from after: #972's merge-group build
    /// failed `replacing_refused` so, with the line read 14 px above the
    /// bottom of the Replace it was drawn under.
    pub(crate) async fn extents_settled(
        &self,
        elements: &[&Element],
        log: impl Fn() -> String,
    ) -> Vec<(i32, i32, i32, i32)> {
        let deadline = tokio::time::Instant::now() + PATIENCE;
        let mut last = Vec::new();
        loop {
            let mut now = Vec::with_capacity(elements.len());
            for element in elements {
                now.push(self.extents(element).await);
            }
            if now == last {
                return now;
            }
            assert!(
                tokio::time::Instant::now() < deadline,
                "extents never settled within {PATIENCE:?}: {last:?} then {now:?}\n{}",
                log()
            );
            last = now;
            tokio::time::sleep(POLL).await;
        }
    }

    /// Whether `element` holds the keyboard focus now, as a screen reader
    /// is told.
    pub(crate) async fn focused(&self, element: &Element) -> bool {
        let node = element
            .at
            .as_accessible_proxy(&self.bus.conn)
            .await
            .expect("an accessible proxy");
        node.get_state()
            .await
            .expect("its states")
            .contains(State::Focused)
    }

    /// [`Self::focused`], `None` when the element is gone since it was
    /// read: the tree is live, and a wait that reads it again asks again.
    pub(crate) async fn focused_now(&self, element: &Element) -> Option<bool> {
        let node = element.at.as_accessible_proxy(&self.bus.conn).await.ok()?;
        Some(answered(node.get_state().await, "GetState")?.contains(State::Focused))
    }

    /// Whether `element` is offered as usable now, as a screen reader
    /// reads a control's state: `Enabled` and `Sensitive` both. `None`
    /// when the element is gone since it was read.
    pub(crate) async fn enabled_now(&self, element: &Element) -> Option<bool> {
        let node = element.at.as_accessible_proxy(&self.bus.conn).await.ok()?;
        let states = answered(node.get_state().await, "GetState")?;
        Some(states.contains(State::Enabled) && states.contains(State::Sensitive))
    }

    /// Whether `element` is offered as unavailable now: `Enabled` and
    /// `Sensitive` both absent, as `accesskit_atspi_common` 0.21.0 and
    /// later report a disabled node of any role (`peers_held.rs`,
    /// `read_unavailable_while_held`). Not the negation of `enabled_now`,
    /// which one missing state already makes false. `None` when the
    /// element is gone since it was read.
    pub(crate) async fn unavailable_now(&self, element: &Element) -> Option<bool> {
        let node = element.at.as_accessible_proxy(&self.bus.conn).await.ok()?;
        let states = answered(node.get_state().await, "GetState")?;
        Some(!states.contains(State::Enabled) && !states.contains(State::Sensitive))
    }

    /// Press `element` through its named accessible action, as a screen
    /// reader's activate command does.
    ///
    /// The action is asked of the element again until it is offered: the
    /// adapter puts a new node on the bus one interface at a time, its
    /// name and description (Accessible) before its actions (Action;
    /// `accesskit_unix` 0.22's `Bus::register_interfaces`), so a read made
    /// between the two finds a pressable control with no actions -- as
    /// the first identity's row, drawn anew by Back, was read on #815's
    /// run 46933924498.
    pub(crate) async fn activate(&self, element: &Element, action: &str) {
        let index = self.offered(element, action).await;
        let proxy = ActionProxy::builder(&self.bus.conn)
            .destination(element.at.name().expect("a bus name").clone())
            .expect("a destination")
            .path(element.at.path().clone())
            .expect("a path")
            .cache_properties(zbus::proxy::CacheProperties::No)
            .build()
            .await
            .expect("an action proxy");
        let index = i32::try_from(index).expect("a small index");
        assert!(
            proxy.do_action(index).await.expect("the action is sent"),
            "{element:?} accepted {action:?}"
        );
    }

    /// `action`'s index among those `element` offers: as read, or asked
    /// of its path again until it is offered or [`PATIENCE`] runs out.
    async fn offered(&self, element: &Element, action: &str) -> usize {
        let deadline = tokio::time::Instant::now() + PATIENCE;
        let mut actions = element.actions.clone();
        loop {
            if let Some(index) = actions.iter().position(|a| a == action) {
                return index;
            }
            assert!(
                tokio::time::Instant::now() < deadline,
                "{element:?} offers no {action:?} action; its path offers {actions:?}"
            );
            tokio::time::sleep(Duration::from_millis(50)).await;
            actions = self.actions_at(&element.at).await;
        }
    }

    /// The actions the element at `at` offers now; none when it has no
    /// Action interface on the bus, whether not yet or no longer.
    /// `GetActions`, the one call: the proxy's count property asks for
    /// `Nactions` (atspi-proxies 0.13's `nactions`), a name the adapter,
    /// serving `NActions`, does not answer, so reading it reads every
    /// element as having none.
    async fn actions_at(&self, at: &ObjectRefOwned) -> Vec<String> {
        let Some(name) = at.name() else {
            return Vec::new();
        };
        let Ok(builder) = ActionProxy::builder(&self.bus.conn).destination(name.clone()) else {
            return Vec::new();
        };
        let Ok(builder) = builder.path(at.path().clone()) else {
            return Vec::new();
        };
        let Ok(proxy) = builder
            .cache_properties(zbus::proxy::CacheProperties::No)
            .build()
            .await
        else {
            return Vec::new();
        };
        answered(proxy.get_actions().await, "GetActions")
            .unwrap_or_default()
            .into_iter()
            .map(|a| a.name)
            .collect()
    }
}

/// How long a snackbar is up at the least on the desktop: ui-slint's
/// `SNACKBAR_MIN_MS` (`gesture.rs`), the `TouchSettings` default. This
/// package does not depend on ui-slint (a window toolkit in a
/// process-test package), so the number is copied here.
pub(crate) const SNACKBAR_UP: Duration = Duration::from_millis(6_000);

/// What a deadline failure adds to its message: how many reads the wait
/// made and the slowest one, since a read costs seconds on a saturated
/// host. With `snackbar` (the indexes of a snackbar's text and of its Undo
/// in the wanted list) and `present` showing the text found and the Undo
/// not, it says which of two causes the reads allow. A snackbar with an
/// action stays while focus is in its span (the anchor control through
/// its action, up to two minutes: ui-slint's `snack_wait`) or the pointer
/// is on it, and closes [`SNACKBAR_UP`] after both stop being true, so
/// that time is the premise only once focus has left the span. After a
/// close its sentence stays said by the window's one polite live region
/// until the next announcement, so a read that finds the text without the
/// Undo may have come after the time-up: the host's load. With focus held
/// in the span (a case that left it on the control the action put it on)
/// the snackbar does not close, so the text without the Undo points to
/// the client whatever the reads cost. A read is a walk over time, so the text and the Undo
/// are fetched at two moments of it, and two fetches of the Undo node can
/// lie up to twice the slowest read plus [`POLL`] apart; only when that
/// is shorter than [`SNACKBAR_UP`] did a read of this wait land while the
/// snackbar was up, so the Undo most likely was absent from the tree: the
/// client's defect, not load. Neither is a verdict: the wait sees only its
/// own reads, and a snackbar that opened during the case's earlier reads
/// (an `until_focused` after the action) may be nearly over by its first.
pub(crate) fn deadline_message(
    snackbar: Option<(usize, usize)>,
    present: &[bool],
    reads: &[Duration],
) -> String {
    let slowest = reads.iter().max().copied().unwrap_or_default();
    let mut note = format!(
        "\nread the tree {} times, the slowest read took {slowest:?}",
        reads.len()
    );
    if let Some((text, undo)) = snackbar
        && present.get(text) == Some(&true)
        && present.get(undo) == Some(&false)
    {
        use std::fmt::Write as _;
        let _ = if slowest * 2 + POLL >= SNACKBAR_UP {
            write!(
                note,
                "\nonce focus has left its span the snackbar closes {SNACKBAR_UP:?} later \
                 (ui-slint's SNACKBAR_MIN_MS; while focus stays in the span it does not \
                 close, and then this diagnosis does not apply: the client dropped the \
                 Undo), and its text stays said by the window's live region \
                 after it closes: two fetches of the tree can lie twice the slowest read \
                 ({slowest:?}) plus the {POLL:?} poll apart, which reaches the time-up, so \
                 a read can find the text without the Undo after the snackbar closed: \
                 most likely the host's load, not the client dropping the Undo"
            )
        } else {
            write!(
                note,
                "\ntwice the slowest read ({slowest:?}) plus the {POLL:?} poll is inside the \
                 snackbar's {SNACKBAR_UP:?} (ui-slint's SNACKBAR_MIN_MS), so a read of this \
                 wait landed while it was up, unless it opened before the wait's first \
                 read (the case's earlier reads are not counted here): most likely the \
                 Undo was absent from the tree while the snackbar was up, a defect of the \
                 client"
            )
        };
    }
    note
}

/// The tree, one element a line, for a failure's message.
pub(crate) fn describe(tree: &[Element]) -> String {
    tree.iter()
        .map(|e| {
            format!(
                "{} {:?} desc={:?} actions={:?} attrs={:?}",
                e.role, e.name, e.description, e.actions, e.attributes
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `drain_quiet` ends at its limit on a stream that sends faster than
    /// its quiet for ever, and answers what it took from one that stops.
    /// Mutation: the limit's check dropped from the loop, and the first
    /// case runs to the outer bound and fails there.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn drain_quiet_gives_up_on_a_stream_that_keeps_talking() {
        let quiet = Duration::from_millis(100);
        let limit = Duration::from_millis(500);
        let mut talking = Box::pin(futures_util::stream::unfold((), |()| async {
            tokio::time::sleep(Duration::from_millis(10)).await;
            Some(((), ()))
        }));
        let started = tokio::time::Instant::now();
        let outcome = tokio::time::timeout(limit * 10, drain_quiet(&mut talking, quiet, limit))
            .await
            .expect("the drain ended at its own limit");
        assert_eq!(outcome, None, "a stream that keeps talking is not quiet");
        assert!(
            started.elapsed() < limit * 2,
            "ended near its limit: {:?}",
            started.elapsed()
        );

        let mut three = futures_util::stream::iter([1, 2, 3]);
        assert_eq!(drain_quiet(&mut three, quiet, limit).await, Some(3));
    }

    /// An object whose method is called and never answered: the adapter
    /// that is connected and silent.
    struct Silent;

    #[zbus::interface(name = "org.interweave.test.Silent")]
    impl Silent {
        async fn never(&self) {
            std::future::pending::<()>().await;
        }
    }

    /// A registry that is connected and silent: `GetChildren` never ends.
    struct SilentRegistry;

    #[zbus::interface(name = "org.a11y.atspi.Accessible")]
    impl SilentRegistry {
        async fn get_children(&self) -> Vec<(String, zbus::zvariant::OwnedObjectPath)> {
            std::future::pending().await
        }
    }

    /// `Bus::application` goes through `answered`: a silent registry fails
    /// the case at the call, not at `PATIENCE` as a client that never
    /// listed. Reading its `GetChildren` as "absent" fails this test.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    #[should_panic(expected = "never answered GetChildren")]
    async fn a_silent_registry_fails_the_application_lookup() {
        let bus = Bus::connect().await;
        let peer = zbus::connection::Builder::address(bus.address.as_str())
            .expect("an AT-SPI bus address")
            .serve_at("/org/a11y/atspi/accessible/root", SilentRegistry)
            .expect("the object is served")
            .build()
            .await
            .expect("a second connection on the AT-SPI bus");
        let to = peer.unique_name().expect("a bus name").to_owned();
        let root = AccessibleProxy::builder(&bus.conn)
            .destination(to)
            .expect("a destination")
            .cache_properties(zbus::proxy::CacheProperties::No)
            .build()
            .await
            .expect("a proxy");
        let _ = bus.application_under(&root, std::process::id()).await;
    }

    /// The snackbar note names the time-up and the slowest read exactly
    /// when the text was found and the Undo was not, blaming the host's
    /// load when twice the slowest read plus the poll reaches the time-up
    /// and the client below that, naming the reads before the wait it
    /// cannot see; any other shape
    /// (Undo found, text missing, no snackbar wanted) gets the read
    /// counts alone.
    #[test]
    fn the_snackbar_note_is_for_text_found_and_undo_missing() {
        let reads = [Duration::from_millis(900), Duration::from_millis(7_300)];
        let said = deadline_message(Some((0, 1)), &[true, false], &reads);
        assert!(said.contains("read the tree 2 times"), "{said}");
        assert!(said.contains("the slowest read took 7.3s"), "{said}");
        assert!(said.contains("SNACKBAR_MIN_MS"), "{said}");
        assert!(said.contains("6s"), "{said}");
        assert!(said.contains("live region"), "{said}");
        // The 6 s premise holds only once focus has left the span.
        assert!(said.contains("while focus stays in the span"), "{said}");
        // Two fetches of the tree can lie twice the slowest read plus the
        // poll apart: only below the time-up is there no load to blame,
        // the Undo absent while the snackbar was up.
        let edge = SNACKBAR_UP.saturating_sub(POLL) / 2;
        let fast = [
            Duration::from_millis(900),
            edge.saturating_sub(Duration::from_millis(1)),
        ];
        let said = deadline_message(Some((0, 1)), &[true, false], &fast);
        assert!(said.contains("absent from the tree"), "{said}");
        assert!(said.contains("before the wait's first read"), "{said}");
        assert!(!said.contains("host's load"), "{said}");
        // A slowest read from that edge up to the time-up is still load:
        // each read is faster than the snackbar, the pair of fetches not.
        for slowest in [edge, Duration::from_millis(5_900)] {
            let between = [Duration::from_millis(900), slowest];
            let said = deadline_message(Some((0, 1)), &[true, false], &between);
            assert!(said.contains("the host's load"), "{said}");
            assert!(!said.contains("absent from the tree"), "{said}");
        }
        for (snackbar, present) in [
            (Some((0, 1)), [true, true]),
            (Some((0, 1)), [false, false]),
            (Some((0, 1)), [false, true]),
            (None, [true, false]),
        ] {
            let said = deadline_message(snackbar, &present, &reads);
            assert!(said.contains("the slowest read took 7.3s"), "{said}");
            assert!(!said.contains("SNACKBAR_MIN_MS"), "{said}");
        }
        let said = deadline_message(Some((0, 1)), &[true, true], &fast);
        assert!(!said.contains("absent from the tree"), "{said}");
    }

    /// A call left unanswered fails the read; any other error is the
    /// element gone. Read as gone, a timeout would shorten the tree and
    /// pass every case that asserts a control is absent.
    #[test]
    #[should_panic(expected = "never answered GetChildren")]
    fn an_unanswered_call_fails_the_read() {
        let timed_out = std::io::Error::from(std::io::ErrorKind::TimedOut);
        let _ = answered::<()>(
            Err(zbus::Error::InputOutput(timed_out.into())),
            "GetChildren",
        );
    }

    #[test]
    fn another_error_is_the_element_gone() {
        let gone = zbus::Error::MethodError(
            zbus::names::OwnedErrorName::try_from("org.freedesktop.DBus.Error.UnknownObject")
                .expect("an error name"),
            None,
            zbus::message::Message::method_call("/", "Ping")
                .expect("a message")
                .build(&())
                .expect("built"),
        );
        assert_eq!(answered::<()>(Err(gone), "GetChildren"), None);
        assert_eq!(answered(Ok(7), "GetChildren"), Some(7));
    }

    /// A call to a peer on the AT-SPI bus that never replies ends in an
    /// error at [`CALL_TIMEOUT`], not at the end of the world: the timeout
    /// is on the connection [`Bus::connect`] makes. Without it the call
    /// waits for ever, and the outer bound here is what fails the test.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn method_timeout_ends_a_silent_call() {
        let bus = Bus::connect().await;
        let peer = zbus::connection::Builder::address(bus.address.as_str())
            .expect("an AT-SPI bus address")
            .serve_at("/silent", Silent)
            .expect("the object is served")
            .build()
            .await
            .expect("a second connection on the AT-SPI bus");
        let to = peer.unique_name().expect("a bus name").to_owned();

        let margin = Duration::from_secs(3);
        let started = tokio::time::Instant::now();
        let outcome = tokio::time::timeout(
            CALL_TIMEOUT * 2,
            bus.conn.call_method(
                Some(to.as_str()),
                "/silent",
                Some("org.interweave.test.Silent"),
                "Never",
                &(),
            ),
        )
        .await
        .expect("the call ended on its own, at the connection's method timeout");
        let took = started.elapsed();

        let error = outcome.expect_err("a silent peer answers nothing");
        assert!(
            matches!(&error, zbus::Error::InputOutput(e) if e.kind() == std::io::ErrorKind::TimedOut),
            "the call failed as a timeout: {error:?}"
        );
        assert!(
            took + Duration::from_secs(1) >= CALL_TIMEOUT && took < CALL_TIMEOUT + margin,
            "ended after {took:?}, not near {CALL_TIMEOUT:?}"
        );
        assert!(
            CALL_TIMEOUT * 2 < PATIENCE,
            "one call ends well before PATIENCE"
        );
    }
}
