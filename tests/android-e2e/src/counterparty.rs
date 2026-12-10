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
//!   ephemeral wildcard port, which only the kernel knows;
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

use interweave_ipc_client::{IpcAdmin, IpcSession};
use interweave_local_client_api::{
    AddressChange, AdminBinding as _, AdminCapability, AdminPort as _, DataSessionBinding as _,
    DataSessionPort as _, SessionEvent, TrustChange,
};
use interweave_test_support::e2e::{example, lease_request, stranger};
use interweave_transport_api::{EndpointId, TransportIdentity};

use crate::screen::Screens;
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

/// The uid of exactly `package` in `pm list packages -U` output
/// (`package:<name> uid:<user 0's>,<other users'>`): the first uid of
/// the line whose name is `package` whole, so `org.interweave.human.test`
/// is not `org.interweave.human`.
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
/// exactly one port (its runtime is not up, or it listens on more).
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

/// On the Add page of the identity in front, `address` entered, added,
/// and the host's `PeerId` trusted as that identity (the trust step's
/// `block-trust:`), leaving the host a peer of that identity alone.
///
/// NO ROUTE YET. The address holds the host's `PeerId`, whose capitals
/// the keys cannot type: Slint 1.18.1's Android backend drops Shift from
/// adb key events (apps/human-android/README.md, Known limit; `typable`
/// in `screen.rs`; the grammar `split_peer_multiaddr` in profile-config
/// refuses a lowercased id). The route waits on a ruling; the body is
/// the only thing a route replaces, so every case that needs the host a
/// peer calls this one function.
///
/// # Panics
/// Always: there is no route to type a `PeerId` on the Add page.
pub fn add_host_on_phone(s: &mut Screens, address: &str) {
    let _ = (s, address);
    panic!("no route to type a PeerId on the Add page: see README Known limit");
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
        drop(session);
        phone.stop().await;
        host.stop().await;
    }
}
