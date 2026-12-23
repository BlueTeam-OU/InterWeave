// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! A host `transport-daemon` as a phone's counterparty, for the cases that
//! measure what the phone sends where it arrives (plan section 30, exit
//! gate (b): "every message and card it sends carries that identity's
//! `source_endpoint` and no other, measured at the counterparty").
//!
//! The phone is the person's own profile, driven through its screens
//! (`screen.rs`), not a case's: nothing here provisions a configuration
//! (`AdbDevice::start` does, so no case in this family calls it), clears
//! the app, uninstalls it or changes a system setting. What the host
//! needs from the phone it reads from outside the app:
//!
//! - its listening port, from the phone's TCP table, by the app's uid
//!   ([`listening_ports`], [`package_uid`]): the app listens on an
//!   ephemeral wildcard port, which the app does not print;
//! - its `PeerId`, from `AdbDevice::connect`'s `identity` read, which
//!   starts no runtime and provisions nothing;
//! - its LAN address, from [`crate::wifi::phone_address`].
//!
//! The host dials the phone (the host is a VM behind NAT, `wifi.rs`),
//! trusts its `PeerId` through admin, and keeps what the phone sends it
//! with the `source_endpoint` the phone's lease put on it. That the phone
//! trusts the host, and holds a route to it, is the phone side's own step
//! and is not here.

use std::collections::BTreeSet;
use std::net::Ipv4Addr;
use std::time::{Duration, Instant};

use ed25519_dalek::Signer as _;
use interweave_android_e2e_cases::keys;
use interweave_human_chat_protocol::{
    CardDraft, CardRoute, HumanChatV2, MessageKind, build_card, encode_outbound,
    encode_raw_envelope,
};
use interweave_ipc_client::{IpcAdmin, IpcSession};
use interweave_local_client_api::{
    AddressChange, AdminBinding as _, AdminCapability, AdminPort as _, DataSessionBinding as _,
    DataSessionPort as _, SessionEvent, TrustChange,
};
use interweave_test_support::e2e::{example, lease_request, stranger};
use interweave_transport_api::{
    DirectDestination, EndpointId, MAX_PAYLOAD_BYTES, MediaType, MessageId, Payload,
    TransportIdentity,
};

use crate::screen::{CaseContact, Screens, Step, the_one_new};
use crate::wifi::phone_address;
use crate::{Desktop, PATIENCE, free_port};

/// The state of a listening socket in `/proc/net/tcp` (`TCP_LISTEN`).
const LISTEN: &str = "0A";

/// The ports on which `table` -- the text of `/proc/net/tcp` or
/// `/proc/net/tcp6` -- shows a socket of `uid` listening, in the table's
/// order, each once.
///
/// A line is `sl local_address rem_address st tx:rx tr:when retrnsmt uid
/// ...`: the state is the 4th field, the uid the 8th, and the port the hex
/// after the last `:` of the 2nd (an IPv6 address has colons of its own,
/// printed without them: eight hex digits per word, so the last `:` is
/// still the port's).
#[must_use]
pub fn listening_ports(table: &str, uid: u32) -> Vec<u16> {
    let mut ports = Vec::new();
    for line in table.lines() {
        let fields: Vec<&str> = line.split_whitespace().collect();
        let (Some(local), Some(state), Some(owner)) = (fields.get(1), fields.get(3), fields.get(7))
        else {
            continue;
        };
        if *state != LISTEN || owner.parse::<u32>() != Ok(uid) {
            continue;
        }
        let Some(port) = local
            .rsplit_once(':')
            .and_then(|(_, p)| u16::from_str_radix(p, 16).ok())
        else {
            continue;
        };
        if !ports.contains(&port) {
            ports.push(port);
        }
    }
    ports
}

/// The uid of `package` in `pm list packages -U` output
/// (`package:<name> uid:<user 0's>,<other users'>`): the first uid of
/// the line whose name is `package` whole, so `org.interweave.human.test`
/// is not `org.interweave.human` (`the_app_is_the_package_named_whole`,
/// `the_test_package_alone_is_not_the_app`).
#[must_use]
pub fn package_uid(listing: &str, package: &str) -> Option<u32> {
    listing.lines().find_map(|line| {
        let mut words = line.split_whitespace();
        let name = words.next()?.strip_prefix("package:")?;
        let uids = words.find_map(|w| w.strip_prefix("uid:"))?;
        if name == package {
            uids.split(',').next()?.parse().ok()
        } else {
            None
        }
    })
}

/// The one port the app listens on, read from the phone (adb as
/// `ANDROID_SERIAL` aims it): the listening sockets of the app's uid in
/// `/proc/net/tcp` and `/proc/net/tcp6`.
///
/// # Panics
/// If adb fails, the app is not installed, or the app does not listen on
/// one port (none: its runtime is not up; or several).
#[must_use]
pub fn phone_listener() -> u16 {
    let uid = package_uid(
        &crate::platform::shell(&["pm", "list", "packages", "-U", crate::adb::PACKAGE]),
        crate::adb::PACKAGE,
    )
    .unwrap_or_else(|| panic!("{} is not installed on the phone", crate::adb::PACKAGE));
    let mut ports = Vec::new();
    for table in ["/proc/net/tcp", "/proc/net/tcp6"] {
        for port in listening_ports(&crate::platform::shell(&["cat", table]), uid) {
            if !ports.contains(&port) {
                ports.push(port);
            }
        }
    }
    assert_eq!(
        ports.len(),
        1,
        "the app (uid {uid}) listens on {ports:?}: one port is the runtime's, none means it is not up"
    );
    ports[0]
}

/// What the phone sent the host, as the host's session was handed it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Arrival {
    /// The authenticated peer: Noise proved it.
    pub source_peer: TransportIdentity,
    /// The endpoint the phone's lease named as the sender: the identity
    /// that sent it (ADR-0030, peer-asserted metadata).
    pub source_endpoint: EndpointId,
    /// The host's endpoint it reached.
    pub destination_endpoint: EndpointId,
    /// The application bytes.
    pub bytes: Vec<u8>,
}

/// The address this host reaches `toward` from: the interface the kernel
/// routes it over, found by connecting a datagram socket to it (nothing
/// is sent).
///
/// # Panics
/// If this host has no route to `toward`.
#[must_use]
pub fn lan_address_toward(toward: Ipv4Addr) -> Ipv4Addr {
    let socket = std::net::UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).expect("a datagram socket");
    socket
        .connect((toward, 9))
        .unwrap_or_else(|e| panic!("this host has no route to {toward}: {e}"));
    match socket.local_addr().expect("this host's address").ip() {
        std::net::IpAddr::V4(ip) => ip,
        std::net::IpAddr::V6(ip) => panic!("a route to {toward} from {ip}, which is no IPv4"),
    }
}

/// The host's own multiaddress as the phone's Add page takes it:
/// `/ip4/<the address this host reaches `toward` from>/tcp/<port>/p2p/<peer>`
/// ([`lan_address_toward`]).
///
/// # Panics
/// If this host has no route to `toward`.
#[must_use]
pub fn host_address(port: u16, toward: Ipv4Addr, peer: &TransportIdentity) -> String {
    format!(
        "/ip4/{}/tcp/{port}/p2p/{}",
        lan_address_toward(toward),
        peer.as_str()
    )
}

/// The first Android level whose `am instrument` takes `--no-restart`
/// (Android 12; the A40's API 30 answers it "Unknown option").
pub const NO_RESTART_SDK: u32 = 31;

/// The Ctrl+V chord's key-code names, as `KeySender` takes it.
pub const PASTE_CHORD: &str = "CTRL_LEFT+V";

/// The instrumentation's clipboard rows (`E2eCase.kt`).
const CLIP_SET: &str = "clip-set";
const CLIP_RESTORE: &str = "clip-restore";

type Status = serde_json::Map<String, serde_json::Value>;

/// The level `getprop ro.build.version.sdk` printed.
///
/// # Errors
/// Output that is no number.
pub fn sdk_level(out: &str) -> Result<u32, String> {
    out.trim()
        .parse()
        .map_err(|_| format!("ro.build.version.sdk printed {out:?}, no number"))
}

/// Whether `am instrument` takes `--no-restart` at `sdk`, which is also
/// whether the app stays in front through a clipboard row.
#[must_use]
pub const fn keeps_app_running(sdk: u32) -> bool {
    sdk >= NO_RESTART_SDK
}

/// The `adb` arguments of a clipboard row: the harness's own
/// instrumentation arguments ([`crate::adb::instrument_argv`]) with
/// `--no-restart` after `-r` where the level takes it.
///
/// # Panics
/// If `instrument_argv` passes no `-r`: `no_restart_follows_the_level`
/// reads `-r` in its arguments at both levels.
#[must_use]
pub fn clip_argv(
    instrumentation: &str,
    case: &str,
    body: &serde_json::Value,
    sdk: u32,
) -> Vec<String> {
    let mut argv = crate::adb::instrument_argv(instrumentation, case, body);
    if keeps_app_running(sdk) {
        let at = argv
            .iter()
            .position(|a| a == "-r")
            .expect("instrument_argv passes -r")
            + 1;
        argv.insert(at, "--no-restart".to_owned());
    }
    argv
}

/// `clip-set`'s answer: whether the owner's clip was kept
/// (`interweave.kept=true|false`).
///
/// # Errors
/// A run that did not pass, or whose `kept` is neither word.
pub fn clip_kept(status: &Status) -> Result<bool, String> {
    passed_status(status)?;
    match status.get("kept").and_then(|v| v.as_str()) {
        Some("true") => Ok(true),
        Some("false") => Ok(false),
        other => Err(format!("clip-set answered kept={other:?}: {status:?}")),
    }
}

/// `clip-restore`'s answer (`interweave.done=`): `restored`, `cleared`,
/// `cleared-unseen` or `left`.
///
/// # Errors
/// A run that did not pass, or whose `done` is no such word.
pub fn clip_done(status: &Status) -> Result<String, String> {
    passed_status(status)?;
    match status.get("done").and_then(|v| v.as_str()) {
        Some(d @ ("restored" | "cleared" | "cleared-unseen" | "left")) => Ok(d.to_owned()),
        other => Err(format!("clip-restore answered done={other:?}: {status:?}")),
    }
}

fn passed_status(status: &Status) -> Result<(), String> {
    if status.get(keys::RESULT).and_then(|v| v.as_str()) == Some(keys::PASS) {
        Ok(())
    } else {
        Err(format!("the clipboard row did not pass: {status:?}"))
    }
}

/// The arguments after `adb shell` that send Ctrl+V at `sdk`: the
/// platform's `input keycombination 113 50` (`KEYCODE_CTRL_LEFT`,
/// `KEYCODE_V`) where it exists, else `KeySender`'s chord.
#[must_use]
pub fn paste_shell(sdk: u32) -> Vec<String> {
    if keeps_app_running(sdk) {
        ["input", "keycombination", "113", "50"]
            .map(str::to_owned)
            .to_vec()
    } else {
        vec![crate::back_run::sender_command(&[(
            PASTE_CHORD,
            Duration::ZERO,
        )])]
    }
}

/// The uptime `KeySender` stamped on the chord, from its output: its
/// line is `sent CTRL_LEFT+V <ms>`.
///
/// # Errors
/// An `unsent ...` line, or none for the chord.
pub fn paste_sent(out: &str) -> Result<u64, String> {
    match crate::back_run::sent_times(out).as_slice() {
        [(key, Some(at))] if key == PASTE_CHORD => Ok(*at),
        _ => Err(format!("KeySender did not send {PASTE_CHORD}: {out:?}")),
    }
}

/// The phone's API level.
///
/// # Panics
/// If adb fails or prints no number.
#[must_use]
pub fn phone_sdk() -> u32 {
    sdk_level(&crate::platform::shell(&[
        "getprop",
        "ro.build.version.sdk",
    ]))
    .unwrap_or_else(|e| panic!("{e}"))
}

/// What a case prints of `clip-set`'s answer: `kept`, and where the
/// owner's clip was not kept, in plain words that it was overwritten and
/// will not be put back (`clip-restore` then clears the clipboard).
#[must_use]
pub fn clip_set_line(kept: bool, sdk: u32) -> String {
    if kept {
        format!(
            "owner's clipboard: clip-set kept=true (sdk {sdk}); it is put back at the case's end"
        )
    } else {
        format!(
            "owner's clipboard: clip-set kept=false (sdk {sdk}): THE OWNER'S CLIPBOARD WAS OVERWRITTEN and will not be restored -- the clip it held, if any, was empty or hidden from the test code, so it was not kept; the case's end clears the host's address from it"
        )
    }
}

/// The phone's clipboard holding the host's address for a paste, and the
/// owner's clip put back when this is dropped, a panicking case's
/// unwinding included. The clipboard is the person's: `kept` is printed
/// with, where it is false, the plain statement that the owner's clip was
/// overwritten and will not be restored ([`clip_set_line`]), and the
/// restore's `done` after it.
///
/// At API 30 the instrumentation RESTARTS the app (no `--no-restart`),
/// so there [`OwnersClip::set`] comes BEFORE the app's first launch, or
/// the identity in front is lost; from API 31 the app should be in front
/// so its clip can be read and kept ([`keeps_app_running`]).
pub struct OwnersClip {
    address: String,
    sdk: u32,
    instrumentation: String,
}

impl OwnersClip {
    /// `address` put on the clipboard (`clip-set`).
    ///
    /// # Panics
    /// If the instrumentation is not named, adb fails or the row does
    /// not pass.
    #[must_use]
    pub fn set(address: &str) -> Self {
        let sdk = phone_sdk();
        let instrumentation = std::env::var(crate::adb::INSTRUMENTATION_ENV).unwrap_or_else(|_| {
            panic!(
                "{} names no instrumentation",
                crate::adb::INSTRUMENTATION_ENV
            )
        });
        let this = Self {
            address: address.to_owned(),
            sdk,
            instrumentation,
        };
        let status = this.run(CLIP_SET, &serde_json::json!({ "text": address }));
        let kept = clip_kept(&status).unwrap_or_else(|e| panic!("{e}"));
        println!("{}", clip_set_line(kept, sdk));
        this
    }

    /// The address on the clipboard.
    #[must_use]
    pub fn address(&self) -> &str {
        &self.address
    }

    fn run(&self, case: &str, args: &serde_json::Value) -> Status {
        let out = crate::platform::adb()
            .args(clip_argv(&self.instrumentation, case, args, self.sdk))
            .output()
            .expect("adb");
        crate::adb::parse(&String::from_utf8_lossy(&out.stdout))
    }
}

impl Drop for OwnersClip {
    fn drop(&mut self) {
        // No panic here: this runs while a failing case unwinds.
        let status = self.run(CLIP_RESTORE, &serde_json::json!({}));
        match clip_done(&status) {
            Ok(done) => println!("owner's clipboard: clip-restore done={done}"),
            Err(e) => println!(
                "owner's clipboard: clip-restore FAILED, the clipboard may still hold the host's address: {e}"
            ),
        }
    }
}

/// What adding the host's address answers: `New` when no identity of the
/// profile holds it, `AlreadyHeld` when another does. Peers are
/// profile-level, one per address, while trust is per identity, so a
/// second identity's add of the same address answers `unchanged` and
/// still draws the trust step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostAdd {
    /// No identity holds the address: the add answers `added`.
    New,
    /// Another identity holds it: the add answers `unchanged`.
    AlreadyHeld,
}

/// On Peers of the identity in front: the Add page opened, the host's
/// full address (`clip`'s) pasted into the address field (Ctrl+V; the
/// keys were measured unable to type the `PeerId`'s capitals: Slint 1.18.1
/// dropped Shift, and 1.19.1's reading of it is not measured on a phone),
/// added -- answering what `expect` says, any other answer fails -- and
/// the host's `PeerId` trusted as that identity.
///
/// # Panics
/// If a step fails.
pub fn add_host_on_phone(s: &mut Screens, clip: &OwnersClip, expect: HostAdd) {
    let patience = Duration::from_secs(30);
    let opened = s.open_add(patience);
    let added = step_passed(&opened).then(|| match expect {
        HostAdd::New => s.add_by_paste(patience),
        HostAdd::AlreadyHeld => s.add_by_paste_held(patience),
    });
    let trusted = added
        .as_ref()
        .filter(|a| step_passed(a))
        .map(|_| s.trust(patience));
    for step in [Some(opened), added, trusted].into_iter().flatten() {
        assert!(
            step_passed(&step),
            "adding the host ({}): {step:?}\nthe trace: {:#?}",
            clip.address(),
            s.trace()
        );
    }
}

fn step_passed(step: &Step) -> bool {
    step.get(keys::RESULT).and_then(|v| v.as_str()) == Some(keys::PASS)
}

/// From the conversation list, the one conversation the host's card made
/// (the one `conversation:` handle Chats holds that `before` did not)
/// opened and the card proposal in it accepted, which leaves the host a
/// contact of the identity in front. Returns that conversation's handle.
///
/// It is opened by its own handle, not as Chats' first row (a press by
/// handle passes other rows: `screen.rs`,
/// `a_control_is_pressed_by_its_own_handle_past_other_rows`): under the first
/// identity the first row is the owner's own conversation, which opening
/// would mark read, and whose card proposal accepting would be the
/// owner's. `before` is Chats' handles read before the card was sent.
///
/// # Errors
/// A step that did not pass; no new conversation within `patience`, or
/// more than one.
pub fn accept_hosts_card(
    s: &mut Screens,
    before: &BTreeSet<String>,
    patience: Duration,
) -> Result<String, String> {
    let handle = the_hosts_conversation(s, "the host's card's conversation", before, patience)?;
    let opened = s.press_control(
        &format!("conversation:{handle}"),
        &["page=conversation"],
        patience,
    );
    if !step_passed(&opened) {
        return Err(format!("{opened:?}"));
    }
    let accepted = s.accept_card(patience);
    if !step_passed(&accepted) {
        return Err(format!("{accepted:?}"));
    }
    Ok(handle)
}

/// From any page Back reaches Chats from, the one conversation the host's
/// send made under the identity in front: the one `conversation:` handle
/// Chats holds that `before` (Chats' handles read before the send) did
/// not, waited for until it is drawn. Nothing is opened or pressed. A
/// conversation keeps its handle for the launch under its identity,
/// across switches (ui-slint's `IdentityHandles`), so `before` may be
/// read before a switch away and back.
///
/// # Errors
/// Chats not reached; no new conversation within `patience`, or more
/// than one.
pub fn the_hosts_conversation(
    s: &mut Screens,
    what: &str,
    before: &BTreeSet<String>,
    patience: Duration,
) -> Result<String, String> {
    let left = s.back_to_conversations(patience);
    if !step_passed(&left) {
        return Err(format!("{left:?}"));
    }
    let deadline = Instant::now() + patience;
    loop {
        let now = s.held_handles("conversation:", 100)?;
        match the_one_new(what, before, &now) {
            Ok(h) => return Ok(h),
            Err(e) if now.difference(before).count() > 1 || Instant::now() >= deadline => {
                return Err(e);
            }
            Err(_) => std::thread::sleep(Duration::from_secs(1)),
        }
    }
}

/// A plain human-chat text, `text`, as message `id`: the payload a
/// person's client sends, a `HumanChatV2` of kind text whose body is no
/// contact card, so its arrival makes a conversation and no card
/// proposal (`a_plain_text_is_a_text_and_no_card`).
///
/// # Panics
/// If `text` does not fit one payload.
#[must_use]
pub fn plain_text(text: &str, id: [u8; 16]) -> Payload {
    let envelope = HumanChatV2 {
        v: 2,
        kind: MessageKind::Text,
        app_message_id: format!("{:032x}", u128::from_be_bytes(id)),
        text: text.to_owned(),
        reply_to: None,
        sent_at_ms: None,
        from_endpoint: Some(crate::human()),
    };
    let encoded = encode_outbound(&envelope, MAX_PAYLOAD_BYTES).expect("the text fits");
    let media = MediaType::parse(&encoded.media_type).expect("the v2 media type");
    Payload::at_ceiling(Some(media), encoded.bytes).expect("a payload within the ceiling")
}

/// A message id for a send made now, `serial` its last byte: the
/// wall-clock milliseconds above it, so a later run's message is not
/// taken for an earlier one's, and two sends of one run with distinct
/// serials have distinct ids (`a_send_id_keeps_its_serial_under_the_time`).
#[must_use]
pub fn send_id(now_ms: u128, serial: u8) -> [u8; 16] {
    ((now_ms << 8) | u128::from(serial)).to_be_bytes()
}

/// `body` run with a panic caught: the panic as `Err`, once the unwind
/// has ended, so that what a failing case made can be removed with the
/// phone's steps (which may fail, and panic, in their turn) before the
/// case's own panic is resumed (`std::panic::resume_unwind`).
///
/// A clean-up in a `Drop` would run while the thread panics, where a
/// second panic aborts the process; and a case's steps await the host,
/// so the body is a future, caught at each poll.
///
/// # Errors
/// The body's panic, as `catch_unwind` hands it.
pub async fn caught<F: std::future::Future>(body: F) -> std::thread::Result<F::Output> {
    let mut body = std::pin::pin!(body);
    std::future::poll_fn(|cx| {
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| body.as_mut().poll(cx))) {
            Ok(std::task::Poll::Ready(out)) => std::task::Poll::Ready(Ok(out)),
            Ok(std::task::Poll::Pending) => std::task::Poll::Pending,
            Err(panic) => std::task::Poll::Ready(Err(panic)),
        }
    })
    .await
}

/// What the host's steps made under one identity, by its held place,
/// each by its handle once the case has it; `None` once removed, or
/// before it is made.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Under {
    /// The identity's held place (0 is the first identity).
    pub row: usize,
    /// The host's conversation on Chats.
    pub chat: Option<String>,
    /// The host's contact on Contacts, as a [`CaseContact`] (the field's
    /// type): Contacts' handles are positions in name order.
    pub contact: Option<CaseContact>,
    /// The host's row on Trust.
    pub trust: Option<String>,
}

/// One removal a case still owes the phone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Owed {
    /// The host's conversation under the identity at `row`, hidden.
    Chat {
        /// The identity's held place.
        row: usize,
        /// The row's handle.
        handle: String,
    },
    /// The host's contact under the identity at `row`, deleted.
    Contact {
        /// The identity's held place.
        row: usize,
        /// The row, the identity's sole contact.
        contact: CaseContact,
    },
    /// The host's trust under the identity at `row`, taken back.
    Trust {
        /// The identity's held place.
        row: usize,
        /// The row's handle.
        handle: String,
    },
    /// The host's Peers row, which is the profile's, removed.
    Peer {
        /// The row's handle.
        handle: String,
    },
}

/// A row a case's step is about to make, marked before the step
/// ([`Made::making`]) and identified once its handle is recorded: between
/// the two a failure leaves a row the case made and cannot name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Making {
    /// The host's Peers row, the profile's (`add_host_on_phone`).
    Peer,
    /// The host's trust under the identity at the held place
    /// (`add_host_on_phone`'s trust step).
    Trust(usize),
    /// The host's conversation under the identity at the held place (the
    /// host's card, accepted).
    Chat(usize),
    /// The host's contact under the identity at the held place (the
    /// host's card, accepted).
    Contact(usize),
}

impl Making {
    /// What the row is, in a clean-up's words.
    fn what(self) -> String {
        match self {
            Self::Peer => "the host's Peers row (the profile's)".to_owned(),
            Self::Trust(row) => format!("the host's trust under row {row}"),
            Self::Chat(row) => format!("the host's conversation under row {row}"),
            Self::Contact(row) => format!("the host's contact under row {row}"),
        }
    }
}

/// What a counterparty case made on the person's phone, each thing
/// recorded the moment the case has its handle and struck the moment
/// the case removed it: what a failing case's clean-up
/// ([`Made::clean_up`]) still removes. A row is acted on by the handle
/// recorded for it, so a row the case did not record is not in
/// [`Made::owed`] (`what_is_owed_is_what_was_recorded_and_not_struck`);
/// one marked as being made and never recorded is named by the clean-up
/// and not touched (`a_row_made_and_never_identified_is_named_not_touched`).
#[derive(Debug, Default)]
pub struct Made {
    under: Vec<Under>,
    peer: Option<String>,
    /// The identities, by held place, whose Contacts may hold the host's
    /// contact though no [`CaseContact`] was proved, so left alone, each
    /// with [`CaseContact::sole`]'s refusal.
    untold_contacts: Vec<(usize, String)>,
    /// The rows a step was about to make, in the order marked; one counts
    /// as identified once its record holds a handle.
    making: Vec<Making>,
}

impl Made {
    /// The record for the identity at `row`, made empty if there is none.
    pub fn under(&mut self, row: usize) -> &mut Under {
        let at = self
            .under
            .iter()
            .position(|u| u.row == row)
            .unwrap_or_else(|| {
                self.under.push(Under {
                    row,
                    ..Under::default()
                });
                self.under.len() - 1
            });
        &mut self.under[at]
    }

    /// The record for the identity at `row`, if any.
    #[must_use]
    pub fn get(&self, row: usize) -> Option<&Under> {
        self.under.iter().find(|u| u.row == row)
    }

    /// The host's Peers row, by handle, recorded.
    pub fn set_peer(&mut self, handle: String) {
        self.peer = Some(handle);
    }

    /// Under the identity at `row`, the host's contact may be on Contacts
    /// but is no [`CaseContact`] ([`CaseContact::sole`] refused, for
    /// `reason`): it is owed no removal, and a clean-up names it as maybe
    /// left, untouched, with that reason. A row's first reason is kept.
    pub fn contact_untold(&mut self, row: usize, reason: &str) {
        self.making.retain(|m| *m != Making::Contact(row));
        if !self.untold_contacts.iter().any(|(r, _)| *r == row) {
            self.untold_contacts.push((row, reason.to_owned()));
        }
    }

    /// `what` is about to be made by the case's next step: until its
    /// handle is recorded, a clean-up names it as made and not
    /// identified (`a_row_made_and_never_identified_is_named_not_touched`).
    pub fn making(&mut self, what: Making) {
        if !self.making.contains(&what) {
            self.making.push(what);
        }
    }

    /// The rows marked as being made ([`Self::making`]) whose handle is
    /// not recorded, in the order marked
    /// (`a_row_made_and_never_identified_is_named_not_touched`).
    #[must_use]
    pub fn unidentified(&self) -> Vec<Making> {
        self.making
            .iter()
            .copied()
            .filter(|m| match *m {
                Making::Peer => self.peer.is_none(),
                Making::Trust(row) => self.get(row).is_none_or(|u| u.trust.is_none()),
                Making::Chat(row) => self.get(row).is_none_or(|u| u.chat.is_none()),
                Making::Contact(row) => self.get(row).is_none_or(|u| u.contact.is_none()),
            })
            .collect()
    }

    /// What a clean-up leaves on the phone, one line each, none of it
    /// touched: the contacts [`Self::contact_untold`] named, and each row
    /// made and not identified ([`Self::unidentified`];
    /// `a_contact_not_told_apart_is_left_and_owed_no_delete`,
    /// `a_row_made_and_never_identified_is_named_not_touched`).
    #[must_use]
    pub fn left(&self) -> Vec<String> {
        let untold = self.untold_contacts.iter().map(|(row, reason)| {
            format!("may be left: the host's contact under row {row} -- not touched ({reason})")
        });
        let unidentified = self.unidentified().into_iter().map(|m| {
            format!(
                "may be left: {}, made but never identified -- not touched",
                m.what()
            )
        });
        untold.chain(unidentified).collect()
    }

    /// The removals still owed, in the order a clean-up makes them: under
    /// each identity, in the order recorded, its conversation, contact
    /// and trust; the Peers row last.
    #[must_use]
    pub fn owed(&self) -> Vec<Owed> {
        let mut owed = Vec::new();
        for u in &self.under {
            let row = u.row;
            if let Some(handle) = u.chat.clone() {
                owed.push(Owed::Chat { row, handle });
            }
            if let Some(contact) = u.contact.clone() {
                owed.push(Owed::Contact { row, contact });
            }
            if let Some(handle) = u.trust.clone() {
                owed.push(Owed::Trust { row, handle });
            }
        }
        if let Some(handle) = self.peer.clone() {
            owed.push(Owed::Peer { handle });
        }
        owed
    }

    /// `owed` removed: no longer owed, nor marked as being made.
    pub fn strike(&mut self, owed: &Owed) {
        let made = match owed {
            Owed::Chat { row, .. } => {
                self.under(*row).chat = None;
                Making::Chat(*row)
            }
            Owed::Contact { row, .. } => {
                self.under(*row).contact = None;
                Making::Contact(*row)
            }
            Owed::Trust { row, .. } => {
                self.under(*row).trust = None;
                Making::Trust(*row)
            }
            Owed::Peer { .. } => {
                self.peer = None;
                Making::Peer
            }
        };
        self.making.retain(|m| *m != made);
    }

    /// `owed` removed on the phone ([`Owed::remove`]) and struck; `Err`
    /// leaves it owed.
    ///
    /// # Errors
    /// The removal's own failure.
    pub fn remove(
        &mut self,
        s: &mut Screens,
        owed: &Owed,
        patience: Duration,
    ) -> Result<(), String> {
        owed.remove(s, patience)?;
        self.strike(owed);
        Ok(())
    }

    /// After a failure: every removal still owed tried in turn, a failed
    /// one not stopping the next, and each outcome printed -- what was
    /// removed, and what was not, with why; then what is left untouched
    /// ([`Self::left`]). With nothing owed it says so first: a row made
    /// and not recorded is no removal it owes
    /// (`what_is_owed_is_what_was_recorded_and_not_struck`), and
    /// [`Self::left`] names it. No host test drives this printing; its
    /// parts are those two tests' subjects.
    pub fn clean_up(&mut self, s: &mut Screens, patience: Duration) {
        let owed = self.owed();
        if owed.is_empty() {
            println!("clean-up after the failure: nothing recorded is owed");
        }
        for o in owed {
            match self.remove(s, &o, patience) {
                Ok(()) => println!("clean-up after the failure: {o:?} removed"),
                Err(e) => println!("clean-up after the failure: {o:?} NOT removed: {e}"),
            }
        }
        for line in self.left() {
            println!("clean-up after the failure: {line}");
        }
    }
}

impl Owed {
    /// The removal made on the phone: from any page, Chats reached by
    /// Back; the identity it is under put in front; the row pressed by
    /// its handle; and Chats again at the end.
    ///
    /// # Errors
    /// A step that did not pass, named.
    pub fn remove(&self, s: &mut Screens, patience: Duration) -> Result<(), String> {
        to_chats(s, patience)?;
        match self {
            Self::Chat { row, handle } => {
                in_front(s, *row, patience)?;
                ok(&s.press_control(
                    &format!("conversation:{handle}"),
                    &["page=conversation"],
                    patience,
                ))?;
                ok(&s.hide_conversation(patience))
            }
            Self::Contact { row, contact } => {
                in_front(s, *row, patience)?;
                ok(&s.open_contacts(patience))?;
                ok(&s.delete_contact(contact, patience))?;
                ok(&s.back_to_conversations(patience))
            }
            Self::Trust { row, handle } => {
                in_front(s, *row, patience)?;
                ok(&s.open_trust(patience))?;
                ok(&s.remove_trust_row(handle, patience))?;
                ok(&s.back_to_conversations(patience))
            }
            Self::Peer { handle } => {
                ok(&s.open_peers(patience))?;
                ok(&s.remove_peer_row(handle, patience))?;
                ok(&s.back_to_conversations(patience))
            }
        }
    }
}

/// Chats reached from wherever a case stopped: Back until the trace's
/// last page is the conversation list, at most four times (a dialog, a
/// contact's page and Contacts each take one).
///
/// # Errors
/// Chats not reached.
pub fn to_chats(s: &mut Screens, patience: Duration) -> Result<(), String> {
    for _ in 0..4 {
        if s.page() == Some("conversations") {
            return Ok(());
        }
        // A Back that lands elsewhere than Chats is no failure here: the
        // next turn reads where it landed.
        let _ = s.back_to_conversations(patience);
    }
    if s.page() == Some("conversations") {
        Ok(())
    } else {
        Err(format!("Chats not reached by four Backs: {:?}", s.page()))
    }
}

fn in_front(s: &mut Screens, row: usize, patience: Duration) -> Result<(), String> {
    if s.identity_in_front() == Some(row) {
        return Ok(());
    }
    ok(&s.switch_to(row, patience))
}

fn ok(step: &Step) -> Result<(), String> {
    if step_passed(step) {
        Ok(())
    } else {
        Err(format!("{step:?}"))
    }
}

/// The host: a daemon with its `human` endpoint leased by a session that
/// keeps what arrives, and an admin connection.
pub struct Host {
    desktop: Desktop,
    admin: IpcAdmin,
    session: IpcSession,
    arrived: Vec<Arrival>,
    port: u16,
}

impl Host {
    /// A daemon started on the wildcard, the example profile's `human`
    /// endpoint leased and an admin connection opened. Nothing is
    /// trusted yet: the profile's allowlist holds a stranger.
    ///
    /// # Panics
    /// If the daemon does not serve, or either connection is refused.
    pub async fn start() -> Self {
        let mut desktop = Desktop::new();
        let port = free_port(Ipv4Addr::UNSPECIFIED);
        desktop
            .start(&example(
                "human-desktop.yaml",
                &stranger(),
                &format!("/ip4/0.0.0.0/tcp/{port}"),
                None,
            ))
            .await;
        let binding = desktop.binding();
        let admin = binding
            .admin(BTreeSet::from([
                AdminCapability::Peers,
                AdminCapability::Status,
                AdminCapability::Trust,
            ]))
            .await
            .expect("the host's admin port");
        let session = binding
            .open(lease_request())
            .await
            .expect("the host's data session");
        Self {
            desktop,
            admin,
            session,
            arrived: Vec::new(),
            port,
        }
    }

    /// The port the host's daemon listens on.
    #[must_use]
    pub const fn port(&self) -> u16 {
        self.port
    }

    /// The host's own `PeerId`: what the phone is to be given.
    #[must_use]
    pub fn peer(&self) -> TransportIdentity {
        self.desktop.peer.clone()
    }

    /// The host's log, for a failing case to show.
    #[must_use]
    pub fn log(&self) -> String {
        self.desktop.log()
    }

    /// `phone` allowed on the data plane through admin.
    ///
    /// # Panics
    /// If the daemon refuses.
    pub async fn trust(&self, phone: &TransportIdentity) {
        let set = self.admin.set_trust(phone.clone(), true).await;
        assert!(
            matches!(set, Ok(TrustChange::Set)),
            "the host's trust of the phone: {set:?}"
        );
    }

    /// The host's dial to the phone at `address`, `port`, added as the
    /// person's add is (`admin.peers.add_address`), and waited for until
    /// the host reads the phone connected.
    ///
    /// # Panics
    /// If the add is refused or no connection is made within
    /// [`PATIENCE`].
    pub async fn dial(&self, address: Ipv4Addr, port: u16, phone: &TransportIdentity) {
        let to_phone = format!("/ip4/{address}/tcp/{port}/p2p/{}", phone.as_str());
        let added = self.admin.add_bootstrap_address(to_phone.clone()).await;
        assert!(
            matches!(added, Ok(AddressChange::Added | AddressChange::Unchanged)),
            "the host's add of {to_phone}: {added:?}"
        );
        let deadline = Instant::now() + PATIENCE;
        loop {
            let rows = self.admin.peers().await.expect("the host's peer rows");
            if rows.iter().any(|r| r.peer == *phone && r.connected) {
                return;
            }
            assert!(
                Instant::now() < deadline,
                "the host never connected to {to_phone}:\n{}",
                self.log()
            );
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
    }

    /// [`dial`](Self::dial) at the phone's LAN address
    /// ([`phone_address`]) and the port it listens on
    /// ([`phone_listener`]).
    pub async fn dial_the_phone(&self, phone: &TransportIdentity) {
        self.dial(phone_address(), phone_listener(), phone).await;
    }

    /// The host's own card, named `name`, sent to `endpoint` of `phone`
    /// (the identity in front there), tried until a route exists. The
    /// card is signed with `human`'s test-only key, which its id derives
    /// from, as `cluster_bound.rs` signs D's.
    ///
    /// # Panics
    /// If the card cannot be built or no send is taken within [`PATIENCE`].
    pub async fn send_card(&self, phone: &TransportIdentity, endpoint: &EndpointId, name: &str) {
        let key = interweave_test_support::endpoint_keys::signing_key("human");
        let own = self.peer();
        let now = u64::try_from(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("a clock")
                .as_millis(),
        )
        .expect("a Unix time in ms");
        let id = [0xC4; 16];
        let card = build_card(
            &format!("{:032x}", u128::from_be_bytes(id)),
            CardDraft {
                name,
                surname: None,
                photo: None,
            },
            key.verifying_key().to_bytes(),
            CardRoute {
                source_peer: &own,
                source_endpoint: &crate::human(),
            },
            Some(now),
            |m| key.sign(m).to_bytes(),
        )
        .expect("a name within the card's bounds");
        let encoded =
            encode_raw_envelope(card.into_bytes(), MAX_PAYLOAD_BYTES).expect("a card fits");
        let media = MediaType::parse(encoded.media_type).expect("the envelope's media type");
        let payload =
            Payload::at_ceiling(Some(media), encoded.bytes).expect("a payload within the ceiling");
        self.send_until_taken("card", phone, endpoint, id, payload)
            .await;
    }

    /// A plain text message ([`plain_text`]), `text`, sent to `endpoint`
    /// of `phone` (the identity there), tried until a route exists: no
    /// card, so the phone shows a conversation and no proposal, and
    /// nothing makes a contact. Its id is [`send_id`]'s, of now and
    /// `serial`.
    ///
    /// # Panics
    /// If no send is taken within [`PATIENCE`].
    pub async fn send_text(
        &self,
        phone: &TransportIdentity,
        endpoint: &EndpointId,
        text: &str,
        serial: u8,
    ) {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("a clock")
            .as_millis();
        let id = send_id(now, serial);
        self.send_until_taken("text", phone, endpoint, id, plain_text(text, id))
            .await;
    }

    /// `payload` sent as message `id` to `endpoint` of `phone`, tried
    /// until the host's daemon takes it.
    async fn send_until_taken(
        &self,
        what: &str,
        phone: &TransportIdentity,
        endpoint: &EndpointId,
        id: [u8; 16],
        payload: Payload,
    ) {
        let deadline = Instant::now() + PATIENCE;
        loop {
            let sent = self
                .session
                .send_direct(
                    DirectDestination {
                        peer: phone.clone(),
                        endpoint: Some(endpoint.clone()),
                    },
                    MessageId::from_bytes(id),
                    payload.clone(),
                )
                .await;
            if sent.is_ok() {
                return;
            }
            assert!(
                Instant::now() < deadline,
                "the host's {what} to {endpoint:?} was not taken: {sent:?}\n{}",
                self.log()
            );
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
    }

    /// Everything that arrived so far, in the order it was taken.
    #[must_use]
    pub fn arrivals(&self) -> &[Arrival] {
        &self.arrived
    }

    /// Take what waits for the host's session into [`arrivals`](Self::arrivals).
    ///
    /// # Panics
    /// If the session has ended.
    pub async fn take(&mut self) {
        let events = self
            .session
            .events(64)
            .await
            .expect("the host's session events");
        for event in events {
            if let SessionEvent::Direct(d) = event {
                self.arrived.push(Arrival {
                    source_peer: d.source_peer,
                    source_endpoint: d.source_endpoint,
                    destination_endpoint: d.destination_endpoint,
                    bytes: d.payload.bytes().to_vec(),
                });
            }
        }
    }

    /// Wait until an arrival satisfies `wanted`, and return the arrivals
    /// from `from` on (an index [`arrivals`](Self::arrivals) had).
    ///
    /// # Panics
    /// If none does within `patience`, with what did arrive and the log.
    pub async fn until(
        &mut self,
        what: &str,
        from: usize,
        patience: Duration,
        wanted: impl Fn(&Arrival) -> bool,
    ) -> Vec<Arrival> {
        let deadline = Instant::now() + patience;
        loop {
            self.take().await;
            if self.arrived[from..].iter().any(&wanted) {
                return self.arrived[from..].to_vec();
            }
            assert!(
                Instant::now() < deadline,
                "{what}: nothing within {patience:?}; arrived: {:?}\n{}",
                self.arrived,
                self.log()
            );
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
    }

    /// The daemon stopped, which must be a clean exit.
    pub async fn stop(mut self) {
        drop(self.session);
        drop(self.admin);
        self.desktop.stop().await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Pixel 9a's own line, measured 2026-12-10: the app's runtime
    /// listening on the wildcard at 0xB0B1.
    const PIXEL_LISTEN: &str = "   0: 00000000:B0B1 00000000:0000 0A 00000000:00000000 00:00000000 00000000 10292        0 2424559 1 0000000000000000 100 0 0 10 0";

    /// An established connection of the same uid, from the same table.
    const ESTABLISHED: &str = "   1: 0100007F:B0B1 0100007F:9C40 01 00000000:00000000 00:00000000 00000000 10292        0 2424560 1 0000000000000000 100 0 0 10 0";

    /// Another app's listener.
    const OTHER_UID: &str = "   2: 00000000:1F90 00000000:0000 0A 00000000:00000000 00:00000000 00000000 10300        0 2424561 1 0000000000000000 100 0 0 10 0";

    const HEADER: &str = "  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode";

    /// The same shape in `tcp6`: the address is 32 hex digits.
    const LISTEN6: &str = "   3: 00000000000000000000000000000000:A1B2 00000000000000000000000000000000:0000 0A 00000000:00000000 00:00000000 00000000 10292        0 2424562 1 0000000000000000 100 0 0 10 0";

    #[test]
    fn a_listening_line_of_the_apps_uid_gives_its_port() {
        assert_eq!(listening_ports(PIXEL_LISTEN, 10_292), [45_233]);
    }

    #[test]
    fn a_line_not_listening_or_of_another_uid_gives_none() {
        let table = [HEADER, ESTABLISHED, OTHER_UID].join("\n");
        assert_eq!(listening_ports(&table, 10_292), Vec::<u16>::new());
        // The control: the same table with the app's listener added.
        let table = [HEADER, ESTABLISHED, OTHER_UID, PIXEL_LISTEN].join("\n");
        assert_eq!(listening_ports(&table, 10_292), [45_233]);
        assert_eq!(listening_ports(&table, 10_300), [8_080]);
    }

    #[test]
    fn the_v6_table_is_read_and_a_port_is_listed_once() {
        assert_eq!(listening_ports(LISTEN6, 10_292), [0xA1B2]);
        let twice = [PIXEL_LISTEN, PIXEL_LISTEN].join("\n");
        assert_eq!(listening_ports(&twice, 10_292), [45_233]);
    }

    /// The Pixel's own output: the instrumentation's package carries the
    /// app's name as a prefix.
    const PACKAGES: &str = "package:org.interweave.human.test uid:10293,1010293\npackage:org.interweave.human uid:10292,1010292\n";

    #[test]
    fn the_app_is_the_package_named_whole() {
        assert_eq!(package_uid(PACKAGES, "org.interweave.human"), Some(10_292));
        assert_eq!(
            package_uid(PACKAGES, "org.interweave.human.test"),
            Some(10_293)
        );
    }

    #[test]
    fn the_test_package_alone_is_not_the_app() {
        let only_test = "package:org.interweave.human.test uid:10293,1010293\n";
        assert_eq!(package_uid(only_test, "org.interweave.human"), None);
    }

    #[test]
    fn the_sdk_is_read_and_chooses_no_restart() {
        assert_eq!(sdk_level("37\n"), Ok(37));
        assert_eq!(sdk_level("30\r\n"), Ok(30));
        assert!(sdk_level("").is_err());
        assert!(keeps_app_running(37));
        assert!(keeps_app_running(31));
        assert!(!keeps_app_running(30));
    }

    #[test]
    fn no_restart_follows_the_level() {
        let args = serde_json::json!({"text": "x"});
        let new = clip_argv("p/.E2eCase", "clip-set", &args, 37);
        assert_eq!(
            new[..6],
            ["shell", "am", "instrument", "-w", "-r", "--no-restart"]
        );
        let old = clip_argv("p/.E2eCase", "clip-set", &args, 30);
        assert_eq!(old[..6], ["shell", "am", "instrument", "-w", "-r", "-e"]);
        assert!(!old.iter().any(|a| a == "--no-restart"));
    }

    #[test]
    fn the_clip_rows_answers_are_read() {
        let set = crate::adb::parse(
            "INSTRUMENTATION_STATUS: interweave.case=clip-set\nINSTRUMENTATION_STATUS: interweave.result=pass\nINSTRUMENTATION_STATUS: interweave.kept=true\nINSTRUMENTATION_STATUS_CODE: 0\n",
        );
        assert_eq!(clip_kept(&set), Ok(true));
        let unkept = crate::adb::parse(
            "INSTRUMENTATION_STATUS: interweave.result=pass\nINSTRUMENTATION_STATUS: interweave.kept=false\n",
        );
        assert_eq!(clip_kept(&unkept), Ok(false));
        for done in ["restored", "cleared", "cleared-unseen", "left"] {
            let out = crate::adb::parse(&format!(
                "INSTRUMENTATION_STATUS: interweave.result=pass\nINSTRUMENTATION_STATUS: interweave.done={done}\n"
            ));
            assert_eq!(clip_done(&out), Ok(done.to_owned()));
        }
        // A crash reports no result: it is a failure, never a `kept`.
        assert!(clip_kept(&crate::adb::parse("INSTRUMENTATION_FAILED: x")).is_err());
        let odd = crate::adb::parse(
            "INSTRUMENTATION_STATUS: interweave.result=pass\nINSTRUMENTATION_STATUS: interweave.done=gone\n",
        );
        assert!(clip_done(&odd).is_err());
    }

    /// What is owed is what was recorded and not yet struck, in the
    /// clean-up's order (under each identity its conversation, contact
    /// and trust, the Peers row last), and a row not recorded is not in
    /// it. Mutation: `strike` leaving the record -- the assert "owed
    /// after the two strikes" fails; `owed` putting the Peers row first --
    /// the assert "owed before the strikes" fails.
    #[test]
    fn what_is_owed_is_what_was_recorded_and_not_struck() {
        let h = |s: &str| s.to_owned();
        let contact = CaseContact::sole("x", &BTreeSet::new(), &BTreeSet::from([h("0")]))
            .expect("the sole contact");
        let mut made = Made::default();
        assert!(made.owed().is_empty(), "nothing made, nothing owed");
        made.under(1).chat = Some(h("7"));
        made.under(1).contact = Some(contact.clone());
        made.set_peer(h("4"));
        made.under(0).trust = Some(h("9"));
        made.under(1).trust = Some(h("3"));
        assert_eq!(
            made.owed(),
            [
                Owed::Chat {
                    row: 1,
                    handle: h("7")
                },
                Owed::Contact {
                    row: 1,
                    contact: contact.clone()
                },
                Owed::Trust {
                    row: 1,
                    handle: h("3")
                },
                Owed::Trust {
                    row: 0,
                    handle: h("9")
                },
                Owed::Peer { handle: h("4") },
            ],
            "owed before the strikes"
        );
        made.strike(&Owed::Chat {
            row: 1,
            handle: h("7"),
        });
        made.strike(&Owed::Peer { handle: h("4") });
        assert_eq!(
            made.owed(),
            [
                Owed::Contact {
                    row: 1,
                    contact: contact.clone()
                },
                Owed::Trust {
                    row: 1,
                    handle: h("3")
                },
                Owed::Trust {
                    row: 0,
                    handle: h("9")
                },
            ],
            "owed after the two strikes"
        );
        assert_eq!(made.get(1).and_then(|u| u.chat.clone()), None);
        assert_eq!(made.get(2), None, "no record for a row never acted under");
    }

    /// A contact the case could not prove its own is owed no removal and
    /// is named as maybe left, untouched, with `CaseContact::sole`'s own
    /// refusal -- here none after none, where nothing may be there.
    /// Mutation: `left` returning nothing, or printing a fixed reason in
    /// place of the one recorded -- the assert "maybe left, with sole's
    /// reason" fails.
    #[test]
    fn a_contact_not_told_apart_is_left_and_owed_no_delete() {
        let mut made = Made::default();
        let refused = CaseContact::sole("x", &BTreeSet::new(), &BTreeSet::new())
            .expect_err("none after none is no CaseContact");
        made.contact_untold(0, &refused);
        made.contact_untold(0, "a second refusal");
        assert!(
            !made
                .owed()
                .iter()
                .any(|o| matches!(o, Owed::Contact { .. })),
            "no contact delete owed: {:?}",
            made.owed()
        );
        assert_eq!(
            made.left(),
            [format!(
                "may be left: the host's contact under row 0 -- not touched ({refused})"
            )],
            "maybe left, with sole's reason"
        );
    }

    /// A row marked as being made is named by the clean-up as made and
    /// never identified until its handle is recorded, and not once it is
    /// recorded or removed; a contact not proved the case's is named as
    /// maybe left, with its reason, instead. Mutation: `unidentified` not
    /// filtering on the record -- the assert "the recorded conversation
    /// is identified" fails; `strike` keeping the mark -- the assert
    /// "the struck conversation is not named" fails.
    #[test]
    fn a_row_made_and_never_identified_is_named_not_touched() {
        let mut made = Made::default();
        assert!(made.left().is_empty(), "nothing marked, nothing named");
        made.making(Making::Peer);
        made.making(Making::Trust(1));
        made.making(Making::Chat(1));
        made.making(Making::Contact(1));
        made.under(1).chat = Some("7".to_owned());
        assert_eq!(made.owed().len(), 1, "only the conversation is owed");
        assert_eq!(
            made.unidentified(),
            [Making::Peer, Making::Trust(1), Making::Contact(1)],
            "the recorded conversation is identified"
        );
        made.set_peer("4".to_owned());
        made.strike(&Owed::Chat {
            row: 1,
            handle: "7".to_owned(),
        });
        made.contact_untold(1, "found two");
        assert_eq!(
            made.left(),
            [
                "may be left: the host's contact under row 1 -- not touched (found two)",
                "may be left: the host's trust under row 1, made but never identified -- not touched",
            ],
            "the struck conversation is not named"
        );
        made.strike(&Owed::Peer {
            handle: "4".to_owned(),
        });
        assert_eq!(made.unidentified(), [Making::Trust(1)]);
    }

    /// A body that panics after an await is caught as `Err` once its
    /// unwind ended, and one that ends is `Ok` with its output: what lets
    /// a failing case's clean-up run before its panic is resumed.
    /// Mutation: `caught` polling without `catch_unwind` -- the test
    /// itself panics.
    #[tokio::test]
    async fn a_panic_in_the_body_is_caught_after_an_await() {
        let failed = caught(async {
            tokio::task::yield_now().await;
            panic!("the case failed");
        })
        .await;
        let panic = failed.expect_err("the panic caught");
        assert_eq!(panic.downcast_ref::<&str>(), Some(&"the case failed"));
        assert_eq!(caught(async { 7 }).await.ok(), Some(7));
    }

    /// A clip not kept is said, in plain words, to be overwritten and not
    /// restored; a kept one is not. Mutation: `clip_set_line` printing
    /// `kept=false` alone -- the first assert fails.
    #[test]
    fn a_clip_not_kept_is_said_to_be_overwritten_and_not_restored() {
        let lost = clip_set_line(false, 30);
        assert!(
            lost.contains("OVERWRITTEN") && lost.contains("will not be restored"),
            "{lost}"
        );
        let kept = clip_set_line(true, 37);
        assert!(
            kept.contains("kept=true") && !kept.contains("OVERWRITTEN"),
            "{kept}"
        );
    }

    #[test]
    fn the_paste_is_the_platforms_or_the_key_senders() {
        assert_eq!(paste_shell(37), ["input", "keycombination", "113", "50"]);
        let old = paste_shell(30);
        assert_eq!(old.len(), 1);
        assert!(old[0].ends_with("KeySender CTRL_LEFT+V:0"), "{old:?}");
    }

    #[test]
    fn the_key_senders_line_says_whether_the_chord_went() {
        assert_eq!(paste_sent("sent CTRL_LEFT+V 123456\n"), Ok(123_456));
        assert!(paste_sent("unsent CTRL_LEFT+V no-injection\n").is_err());
        assert!(paste_sent("").is_err());
        assert!(paste_sent("sent KEYCODE_BACK 5\n").is_err());
    }

    /// What the switch case sends each identity decodes, as a receiving
    /// client decodes it, to a text of kind `text` carrying the words and
    /// the id given, and is no contact card: the phone draws a
    /// conversation of it and no proposal, so no contact is made. The
    /// control: a card built as `send_card` builds it classifies as one.
    /// Mutation: `plain_text` carrying another text than given -- the
    /// text assert fails.
    #[test]
    fn a_plain_text_is_a_text_and_no_card() {
        use interweave_human_chat_protocol::{
            Classified, classify, decode_envelope_bytes, parse_media_type,
        };
        let decoded = |payload: &Payload| {
            let media = payload.media_type().expect("a media type").as_str();
            let info = parse_media_type(media).expect("a HumanChatV2 media type");
            decode_envelope_bytes(payload.bytes(), info.encoding).expect("decodes")
        };
        let peer = stranger();
        let human = crate::human();
        let route = || CardRoute {
            source_peer: &peer,
            source_endpoint: &human,
        };
        let id = send_id(1_765_000_000_000, 1);
        let text = decoded(&plain_text("the host's message", id));
        let envelope = HumanChatV2::parse(&text).expect("a HumanChatV2");
        assert_eq!(envelope.kind, MessageKind::Text);
        assert_eq!(envelope.text, "the host's message");
        assert_eq!(
            envelope.app_message_id,
            format!("{:032x}", u128::from_be_bytes(id))
        );
        assert!(matches!(classify(&text, route()), Classified::NotCard));

        let key = interweave_test_support::endpoint_keys::signing_key("human");
        let card = build_card(
            &format!("{:032x}", 1),
            CardDraft {
                name: "host",
                surname: None,
                photo: None,
            },
            key.verifying_key().to_bytes(),
            route(),
            Some(1_765_000_000_000),
            |m| key.sign(m).to_bytes(),
        )
        .expect("a card");
        assert!(matches!(classify(&card, route()), Classified::Card(_)));
    }

    /// Two sends of one run, serials 0 and 1, have distinct ids, and a
    /// send a millisecond later with the same serial another: the
    /// serial is the last byte and the time above it. Mutation: the
    /// serial dropped -- the first two are equal.
    #[test]
    fn a_send_id_keeps_its_serial_under_the_time() {
        let now = 1_765_000_000_000;
        let ids = [send_id(now, 0), send_id(now, 1), send_id(now + 1, 0)];
        assert_ne!(ids[0], ids[1]);
        assert_ne!(ids[0], ids[2]);
        assert_ne!(ids[1], ids[2]);
        assert_eq!(ids[1][15], 1);
    }

    /// The host side against a second daemon standing in for the phone:
    /// the stand-in's `human` endpoint sends to the host, which trusts it
    /// through admin, was dialled by no one it did not add, and keeps the
    /// message with the source endpoint the stand-in's lease put on it.
    /// This proves the host's own plumbing (start, dial, trust, receive,
    /// source endpoint), not a phone.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn the_host_keeps_what_a_dialled_peer_sends_with_its_source_endpoint() {
        let mut host = Host::start().await;
        let mut phone = Desktop::new();
        let port = free_port(Ipv4Addr::UNSPECIFIED);
        phone
            .start(&example(
                "human-desktop.yaml",
                &host.peer(),
                &format!("/ip4/0.0.0.0/tcp/{port}"),
                None,
            ))
            .await;
        host.trust(&phone.peer).await;
        // Not loopback: the address book's floor refuses it at the
        // door (ADR-0052 rule 2), as it would for the phone's address.
        let lan = lan_address_toward(Ipv4Addr::new(192, 0, 2, 1));
        assert!(!lan.is_loopback(), "this host has a LAN address: {lan}");
        host.dial(lan, port, &phone.peer).await;

        let session = phone
            .binding()
            .open(lease_request())
            .await
            .expect("the stand-in's session");
        let (id, text) = interweave_android_e2e_cases::to_desktop(7);
        interweave_android_e2e_cases::send_until_routed(
            &session,
            &host.peer(),
            id,
            &text,
            PATIENCE,
        )
        .await
        .expect("a route from the stand-in to the host");
        let got = host
            .until("the stand-in's message", 0, PATIENCE, |a| {
                a.bytes == text.as_bytes()
            })
            .await;
        assert_eq!(got.len(), 1, "one arrival: {got:?}");
        assert_eq!(got[0].source_peer, phone.peer);
        assert_eq!(
            got[0].source_endpoint,
            interweave_test_support::e2e::human(),
            "the endpoint the stand-in's lease named"
        );
        // The host's own card reaches the stand-in's endpoint, and is a
        // card on the route the host sent it from.
        host.send_card(&phone.peer, &interweave_test_support::e2e::human(), "host")
            .await;
        let deadline = Instant::now() + PATIENCE;
        let card = 'wait: loop {
            for event in session.events(64).await.expect("the stand-in's events") {
                if let SessionEvent::Direct(d) = event {
                    break 'wait d;
                }
            }
            assert!(Instant::now() < deadline, "no card reached the stand-in");
            tokio::time::sleep(Duration::from_millis(200)).await;
        };
        assert_eq!(card.source_peer, host.peer());
        let raw = String::from_utf8(card.payload.bytes().to_vec()).expect("an uncompressed card");
        let route = interweave_human_chat_protocol::CardRoute {
            source_peer: &host.peer(),
            source_endpoint: &crate::human(),
        };
        assert!(
            matches!(
                interweave_human_chat_protocol::classify(&raw, route),
                interweave_human_chat_protocol::Classified::Card(_)
            ),
            "not a card on the host's route: {raw}"
        );
        drop(session);
        phone.stop().await;
        host.stop().await;
    }
}
