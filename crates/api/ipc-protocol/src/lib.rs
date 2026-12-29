// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! IPC, major 3 (ADR-0067 decision 7): the frame codec, the handshake that decides authority, and the
//! typed mirror of the IPC catalogue (`contracts/schemas/ipc`, plan §16
//! (3)-(4)): [`Frame`] over the ten classes, [`negotiate`], the
//! [`Method`] table, [`Request`] and its admission, the results and the
//! [`Event`] catalogue.
//!
//! Language-neutral by contract (ADR-0039). Nothing here is a socket, a
//! stream, an async runtime, or a platform type — this crate decides what
//! the *bytes* mean, and carrying them is someone else's job. That split
//! is what lets the desktop daemon and an independent third-party client
//! agree without sharing a transport implementation.
//!
//! Two things are worth reading before using it:
//!
//! - [`framing`] never allocates on a declared length. The prefix arrives
//!   from the other side of a socket, so it is untrusted even locally: an
//!   owner-protected socket bounds who may connect, not what they send
//!   afterwards.
//! - [`handshake`] keeps *requested* and *granted* as different types, and
//!   takes the authority domain from the accepting code rather than the
//!   frame. A client claiming `client.kind = "admin"` on the data socket
//!   is still on the data socket (ADR-0037).
//! - Parse through the crate: [`Frame::parse`], [`Request::decode`],
//!   [`Event::decode`] and [`ResponseFrame::outcome`] read a struct only
//!   from an object and an enum only from a string, at every depth, as
//!   the schemas do. A type's own `Deserialize` driven by plain
//!   `serde_json` does not, because a derive accepts an array for a
//!   struct and `{"Variant": null}` for an enum (#147).

#![forbid(unsafe_code)]

pub mod catalogue;
mod derived;
pub mod event;
pub mod frame;
pub mod framing;
pub mod handshake;
mod raw;
pub mod request;
pub mod result;
mod strict;
pub mod version;

pub use catalogue::{Method, MethodEntry};
pub use event::{
    BroadcastMode, BroadcastReceived, DirectMode, DirectReceived, Event, EventFrame, EventTag,
    EventType, LeaseChanged, MAX_REASON_CLASS_CHARS, PeerDisconnected, available_to,
};
pub use frame::{
    CLIENT_SILENCE_TIMEOUT, Cancel, Close, Frame, GrantedLease, HELLO_TIMEOUT, HelloResponse,
    MAX_MESSAGE_CHARS, MAX_SUPPORTED_VERSIONS, Nonce, Ping, Pong, ResponseError, ResponseFrame,
    ServerState, TRANSPORT_CONTRACT_VERSION,
};
pub use framing::{
    DecodedFrame, FrameError, LENGTH_PREFIX_BYTES, MAX_BODY_BYTES, decode_frame, encode_frame,
};
pub use handshake::{
    AuthorityDomain, ClientInfo, EndpointClaim, FEATURE_KEEPALIVE, HandshakeOutcome, Hello,
    HelloTag, MAX_REQUESTED, RequestedCapability,
};
pub use request::{
    AddressParams, AddressesParams, Admission, ChannelParams, EndpointAddParams, EndpointParams,
    MAX_ADD_CLIENT_KINDS, MAX_BOOTSTRAP_ADDRESS_CHARS, MAX_ENDPOINT_TEXT_CHARS,
    MAX_REQUEST_ID_CHARS, MAX_SHUTDOWN_GRACE_MS, PeerListParams, PublishParams, QueryParams,
    Refusal, Request, RequestFrame, RequestId, RequestTag, SendParams, SetAdvertiseParams,
    SetAliasParams, SetDefaultParams, SetEnabledParams, ShutdownParams, TrustListParams,
    TrustSeedParams, TrustSetParams,
};
pub use result::{
    ActiveQueriesRow, AddressList, AddressResult, AddressRow, AddressesResult, AdminStatusResult,
    DirectoryResult, EmptyResult, EndpointAddResult, EndpointList, EndpointRemoveResult,
    EndpointRow, IngressCounters, IpcCounters, KADEMLIA_STATUS_SINCE, KademliaRow, LeaseRow,
    LineOutcome, LineRow, MAX_ADDRESS_DETAIL_CHARS, MAX_BOOTSTRAP_ADDRESS_ROWS, MAX_ENDPOINT_ROWS,
    MAX_KADEMLIA_BUCKETS, MAX_PEER_PAGE_ROWS, MAX_PEER_PAGE_ROWS_SINCE_LAST_SEEN,
    MAX_SERVED_ADDRESSES, MAX_TRUST_PAGE_ROWS, NotDialled, OwnAddressList, OwnAddressRow, OwnKind,
    PeerList, PeerRow, PreAuthCounters, RelayServerRow, RowSource, SendResult, ServedRow,
    ServedSourceWire, ServerCounters, SessionLossesResult, SetAliasResult, SetEnabledResult,
    TrustList, TrustRow, TrustSeedResult, TrustSetResult,
};
pub use version::{
    IPC_MAJOR, IPC_MAX_MINOR, IpcVersion, Since, UnsupportedMajor, negotiate, supported,
};
