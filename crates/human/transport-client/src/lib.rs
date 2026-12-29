// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The human client's transport facade (plan §17 (1)): generic over the
//! neutral [`DataSessionBinding`](interweave_local_client_api::DataSessionBinding),
//! it owns the client's half of retention -- commit-pending, send,
//! transport-terminal; drain, commit-unread, present; re-open with
//! backoff; the degraded-storage reaction; the retry that resends the
//! stored bytes (ADR-0050 rule 7) under the stored transport id
//! (ADR-0019, schema v6).
//!
//! The caller-facing surface is the contract agreed with the client's
//! role (relay seqs 10522, 10534, 10540): [`OutboundStatus`],
//! [`SendProblem`], [`SessionState`], [`SessionProblem`],
//! [`Connectivity`], [`Received`] and [`ClientEvent`]. Nothing here names
//! libp2p, a daemon or IPC, and nothing claims more than the transport
//! proved: `Accepted` is remote queue admission, never read or seen.

mod admin_budget;
mod admin_call;
mod backoff;
#[cfg(feature = "test-hooks")]
mod change_refusal;
mod client;
mod endpoint_admin;
mod identity_add;
mod identity_remove;
mod identity_replace;
mod joins;
mod problem;
mod queue;
mod settings_acts;
mod trust;

pub use admin_budget::{AdminBudget, BUDGET_WHEN_UNKNOWN, BudgetedPort, budget_for};
pub use admin_call::ADD_WAIT_MS;
#[cfg(feature = "test-hooks")]
pub use change_refusal::REFUSE_IDENTITY_CHANGES_FILE_VARIABLE;
pub use client::{
    AssertingBinding, CancelledSend, ClientConfig, OPEN_WAIT_MS, STATUS_WAIT_MS, SessionBinding,
    TransportClient, WallClock, card_fits,
};
pub use endpoint_admin::{DefaultChange, DefaultEnd, EnabledChange, EndpointsRead, ListFailed};
pub use identity_add::{
    AddOutcome, AliasRule, Ended, FormAdd, FormParked, KeptBecause, Left, Local, PendingAddStore,
    SeedAsk, Settle, Settled,
};
pub use identity_remove::{
    IdentityRows, KeysTaken, Removal, RemoveEnd, RowsDeleted, RowsKept, Stopped, begin_remove,
};
pub use identity_replace::{
    CopyEnd, CopyStop, MintObserver, MintPoint, OtherIdentity, ReadingOthers, Replace,
    ReplaceOutcome, ReplaceStore, TrustCopy, TrustFullLine, which_line,
};
pub use joins::{JOIN_WAIT_MS, JoinError, JoinRefusal, JoinStarted, LeaveError};
pub use settings_acts::{
    ChangingAddresses, ReadingAddresses, ReadingOwnAddresses, ReadingTrust, SettingTrust,
};
pub use trust::{FirstSeed, NodePeer};
// The caller-facing vocabulary lives in `interweave-human-client-api`,
// where the UI model can name it without reaching this crate's store
// (plan §17 P2); re-exported so a caller of the facade needs one crate.
pub use interweave_human_client_api::{
    AddressAnswer, AddressChangeFailure, AddressList, AddressOrigin, AddressOutcome,
    AddressProblem, AddressRefused, ClientEvent, Connectivity, Destination, Diagnostics, Inbound,
    LineAdded, Origin, OutboundStatus, OutboundUpdate, PeerAddress, Received, ReceivedCard,
    RowError, SendError, SendProblem, SessionProblem, SessionState, ShowAddresses, TrustList,
    TrustOrigin, TrustProblem, TrustRow, TrustSetFailure,
};
