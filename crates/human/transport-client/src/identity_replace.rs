// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The transport client's half of "Replace with a new identity"
//! (`design/2026-10-24-identity-key.md` §5.3 and §5.4; ADR-0061 decision
//! 7, A 2026-11-25 and A 2026-11-26 (ii); `STATE.md`'s replaces record):
//! step 1, the settle of a replaces record, step 2's trust copy, and
//! which line a copy stopped at the trust overlay's row bound shows.
//! The shared client core drives them; nothing here decides when.
//!
//! [`Replace::mint`] is step 1, in the design's order: the key pair, the
//! record, the seal at the new identity's key path, the list, the add
//! (`the_record_is_written_before_the_key_is_sealed_and_the_seal_before_the_add`).
//! [`Replace::settle`] settles a record whose new identity the endpoint
//! list may lack: unlike the pending-add settle (`identity_add.rs`), it
//! reads nothing from a list that lacks the id and sends the same add
//! again (§5.3, "a record whose new identity the endpoint list lacks";
//! `an_unlisted_new_identity_is_added_again_and_never_discarded_on_the_list_alone`).
//! In both, an add answered `refused` is the one answer that discards the
//! record, and only once the new key path and platform key are emptied
//! and the remove answered `removed` or `EndpointUnknown`
//! (`a_refused_add_empties_the_key_path_before_the_remove_and_discards_after_it`);
//! anything else keeps the record and ends [`ReplaceOutcome::Unknown`].
//!
//! [`TrustCopy`] writes the old identity's trusted peers as the new one's,
//! one after another in the order the old identity's inbound answer
//! listed them, on one `admin.trust` connection, and stops at the first
//! refusal, so a copy stopped part way holds the first peers of that
//! list and no others (`a_copy_stopped_part_way_holds_the_first_peers_and_no_others`).
//!
//! [`Replace::observing`] and [`TrustCopy::observing`] tell a caller each
//! point passed -- step 1's [`MintPoint`]s, each peer written -- so that
//! its test build can end the process there, as a kill would.
//!
//! Every call is polled with the caller's clock and not awaited, as
//! the add's are: one unanswered within [`ADD_WAIT_MS`](crate::ADD_WAIT_MS)
//! is dropped with its connection, and the call that ends a connection's
//! use closes it before its answer is read.

use std::collections::{BTreeSet, VecDeque};
use std::marker::PhantomData;
use std::sync::Arc;

use interweave_human_store::identity_key::{self, IdentityKey};
use interweave_human_store::{HumanStore, StoreError};
use interweave_local_client_api::{
    EndpointAddChange, EndpointRemoveChange, EndpointSetKind, TrustChange, TrustRefusal,
};
use interweave_profile_config::endpoint_key;
use interweave_transport_api::{EndpointId, TransportError, TransportIdentity};

use crate::admin_call::{Answered, Answering, Call, Listing, Removing, list, remove};
use crate::client::AssertingBinding;
use crate::identity_add::{Adding, AliasRule, Local, Seen, add, aliases_in_use, seen};
use crate::identity_remove::take_keys;
use crate::trust::{FirstSeed, IdentityTrustPort};

/// The store's replaces record, as step 1 and the settle use it:
/// [`HumanStore`]'s two calls, behind a trait so a test can refuse one.
pub trait ReplaceStore {
    /// Write that `new` replaces `old` ([`HumanStore::write_replaces`]).
    ///
    /// # Errors
    /// The store's.
    fn write_replaces(&mut self, old: &EndpointId, new: &EndpointId) -> Result<(), StoreError>;

    /// Discard the replacement by its new identity: its record and every
    /// row of `new`, in one transaction ([`HumanStore::discard_replacement`]).
    ///
    /// # Errors
    /// The store's.
    fn discard_replacement(&mut self, new: &EndpointId) -> Result<Option<EndpointId>, StoreError>;
}

impl ReplaceStore for HumanStore {
    fn write_replaces(&mut self, old: &EndpointId, new: &EndpointId) -> Result<(), StoreError> {
        Self::write_replaces(self, old, new)
    }

    fn discard_replacement(&mut self, new: &EndpointId) -> Result<Option<EndpointId>, StoreError> {
        Self::discard_replacement(self, new)
    }
}

/// How step 1, or one settle of its record, ended (§5.3, §5.4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReplaceOutcome {
    /// The new identity is registered: its add answered `added` or
    /// `unchanged`, or a list holds it while its key file is at its key
    /// path. The record is kept; steps 2 to 5 follow
    /// (`KeyReplaceUnfinished` while they have not run).
    Registered {
        /// The new identity.
        new: EndpointId,
        /// Its alias: the one the add sent, or the list's row's.
        alias: Option<String>,
    },
    /// A list holds the new identity and no key file is at its key path:
    /// no replacement is finished toward it (`KeyReplaceNewKeyMissing`).
    /// The record is kept.
    NewKeyMissing {
        /// The new identity.
        new: EndpointId,
    },
    /// Failed (§5.4): no record is left -- none was written, or it was
    /// discarded after a refused add -- and the old identity is as it was
    /// (`KeyReplaceFailed`).
    Failed,
    /// Not known (§5.4): the record is kept, and the next settle decides
    /// (`KeyReplaceUnknown`).
    Unknown {
        /// The new identity the kept record names.
        new: EndpointId,
    },
}

/// Where a running step 1 or settle is.
enum Stage {
    /// Step 1's acts on this device: the key pair, the record, the seal.
    Mint,
    /// A settle, before its list is asked.
    Settle,
    /// The list. `settling` is the settle's read, which decides from the
    /// id's row; step 1's reads the aliases in use alone, a failed list
    /// as an empty one, as Add's does (architect-cto's ruling,
    /// 2026-12-02).
    Listing { call: Call<Listing>, settling: bool },
    /// The add, and the alias it sent.
    Adding(Call<Adding>, String),
    /// The remove of a refused add's new identity.
    Removing(Call<Removing>),
}

/// What one stage leads to.
enum Next {
    Wait(Stage),
    Go(Stage),
    End(ReplaceOutcome),
}

/// A point step 1 has passed on this device, as [`Replace::observing`]
/// tells it: what a caller's test build ends the process at, to stand for
/// a kill there (`design/2026-10-24-identity-key.md` §9 item 24).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MintPoint {
    /// The key pair is generated; nothing is written yet.
    KeyGenerated,
    /// The record is written; the key is not sealed yet.
    Recorded,
    /// The key is sealed at the new identity's key path; no add is sent.
    Sealed,
}

/// What a caller is told at each [`MintPoint`].
pub type MintObserver = Box<dyn FnMut(MintPoint) + Send>;

/// One step 1 of a Replace, or one settle of its record.
pub struct Replace<A> {
    binding: Arc<A>,
    kinds: Vec<String>,
    alias_rule: AliasRule,
    /// The old card's name as the caller read it, which the alias is
    /// chosen from.
    name: String,
    /// The identity replaced: what step 1's record names first.
    old: Option<EndpointId>,
    /// The new identity, once step 1 wrote its record, or the one the
    /// settled record names.
    new: Option<EndpointId>,
    stage: Option<Stage>,
    /// Told each point step 1 passes; none by default.
    observer: Option<MintObserver>,
}

impl<A: AssertingBinding> Replace<A> {
    /// Step 1 of the Replace of `old`: `name` is the old card's name the
    /// alias is chosen from by `alias_rule`, `kinds` the client kinds of
    /// an identity. Nothing runs until [`Self::poll`].
    #[must_use]
    pub fn mint(
        binding: Arc<A>,
        kinds: Vec<String>,
        alias_rule: AliasRule,
        old: EndpointId,
        name: &str,
    ) -> Self {
        Self {
            binding,
            kinds,
            alias_rule,
            name: name.to_owned(),
            old: Some(old),
            new: None,
            stage: Some(Stage::Mint),
            observer: None,
        }
    }

    /// This step 1, telling `observer` each [`MintPoint`] it passes, in
    /// order, as it passes it
    /// (`each_mint_point_is_told_as_it_is_passed_and_none_on_a_settle`).
    /// A settle passes none.
    #[must_use]
    pub fn observing(mut self, observer: MintObserver) -> Self {
        self.observer = Some(observer);
        self
    }

    fn passed(&mut self, point: MintPoint) {
        if let Some(observer) = self.observer.as_mut() {
            observer(point);
        }
    }

    /// The settle of the record naming `new` (§5.3): the list, then the
    /// same add again where the list lacks `new`, its alias chosen from
    /// `name`, the old card's name as it is now. Nothing runs until
    /// [`Self::poll`].
    #[must_use]
    pub fn settle(
        binding: Arc<A>,
        kinds: Vec<String>,
        alias_rule: AliasRule,
        new: EndpointId,
        name: &str,
    ) -> Self {
        Self {
            binding,
            kinds,
            alias_rule,
            name: name.to_owned(),
            old: None,
            new: Some(new),
            stage: Some(Stage::Settle),
            observer: None,
        }
    }

    /// The new identity: once step 1 wrote its record, or the settled
    /// record's.
    #[must_use]
    pub const fn new_identity(&self) -> Option<&EndpointId> {
        self.new.as_ref()
    }

    /// Run as far as it goes without waiting, at `now` by the caller's
    /// clock: how it ended, or `None` while a call is waited for (and
    /// once it ended).
    pub fn poll<S: ReplaceStore + ?Sized>(
        &mut self,
        now: u64,
        local: &mut Local<'_, S>,
    ) -> Option<ReplaceOutcome> {
        loop {
            let stage = self.stage.take()?;
            match self.step(stage, now, local) {
                Next::Wait(stage) => {
                    self.stage = Some(stage);
                    return None;
                }
                Next::Go(stage) => self.stage = Some(stage),
                Next::End(outcome) => return Some(outcome),
            }
        }
    }

    fn step<S: ReplaceStore + ?Sized>(
        &mut self,
        stage: Stage,
        now: u64,
        local: &mut Local<'_, S>,
    ) -> Next {
        match stage {
            Stage::Mint => self.mint_here(now, local),
            Stage::Settle => Next::Go(Stage::Listing {
                call: list(&self.binding, now),
                settling: true,
            }),
            Stage::Listing { mut call, settling } => match call.poll(now) {
                None => Next::Wait(Stage::Listing { call, settling }),
                Some(answer) => {
                    // Dropped first, before the next call opens: an
                    // answered call has closed its connection, or its
                    // close still runs and is dropped here, the budget
                    // keeping its place for the close wait.
                    drop(call);
                    self.listed(answer, settling, now, local)
                }
            },
            Stage::Adding(mut call, alias) => match call.poll(now) {
                None => Next::Wait(Stage::Adding(call, alias)),
                Some(answer) => {
                    drop(call);
                    self.added(&answer, alias, now, local)
                }
            },
            Stage::Removing(mut call) => match call.poll(now) {
                None => Next::Wait(Stage::Removing(call)),
                Some(answer) => {
                    drop(call);
                    self.removed(&answer, local)
                }
            },
        }
    }

    /// The key pair, the record, then the seal: a record that cannot be
    /// written seals nothing and sends no add
    /// (`a_record_that_cannot_be_written_seals_nothing_and_sends_no_add`),
    /// and a seal that failed after the record is settled at once once
    /// its key path and platform key are emptied
    /// (`a_seal_that_fails_after_the_record_empties_the_key_path_and_settles_at_once`).
    fn mint_here<S: ReplaceStore + ?Sized>(&mut self, now: u64, local: &mut Local<'_, S>) -> Next {
        let Some(old) = self.old.clone() else {
            return Next::End(ReplaceOutcome::Failed);
        };
        let Ok(key) = IdentityKey::generate() else {
            return Next::End(ReplaceOutcome::Failed);
        };
        let new = key.endpoint().clone();
        self.passed(MintPoint::KeyGenerated);
        if local.store.write_replaces(&old, &new).is_err() {
            return Next::End(ReplaceOutcome::Failed);
        }
        self.new = Some(new.clone());
        self.passed(MintPoint::Recorded);
        if identity_key::install(local.paths, &key, local.cipher).is_err() {
            // What the seal left goes before anything is sent, so no add
            // can later find a key at the path (§5.3 step 1).
            if take_keys(local.paths, &new, local.cipher).is_err() {
                return Next::End(ReplaceOutcome::Unknown { new });
            }
            return Next::Go(Stage::Listing {
                call: list(&self.binding, now),
                settling: true,
            });
        }
        self.passed(MintPoint::Sealed);
        Next::Go(Stage::Listing {
            call: list(&self.binding, now),
            settling: false,
        })
    }

    /// The list's answer: step 1's gives the aliases in use; a settle's
    /// decides from the id's row, and a row it lacks sends the add again.
    fn listed<S: ReplaceStore + ?Sized>(
        &mut self,
        answer: Answered<Listing>,
        settling: bool,
        now: u64,
        local: &Local<'_, S>,
    ) -> Next {
        let Some(new) = self.new.clone() else {
            return Next::End(ReplaceOutcome::Failed);
        };
        let views = match answer {
            Answered::Answer(Ok(views)) => views,
            // A settle's list that failed keeps the record (§5.3, "a list
            // that failed"); step 1's reads as an empty one.
            Answered::Answer(Err(_)) | Answered::NoAnswer if settling => {
                return Next::End(ReplaceOutcome::Unknown { new });
            }
            Answered::Answer(Err(_)) | Answered::NoAnswer => Vec::new(),
        };
        if settling {
            match seen(&views, &new, local.paths) {
                Seen::Found(alias) => return Next::End(ReplaceOutcome::Registered { new, alias }),
                Seen::KeyGone => return Next::End(ReplaceOutcome::NewKeyMissing { new }),
                Seen::Unsure => return Next::End(ReplaceOutcome::Unknown { new }),
                // A list that lacks the id says nothing of whether the add
                // happened: the add is sent again.
                Seen::Absent => {}
            }
        }
        // The record holds no alias, so it is chosen again each time from
        // the name as it is now (A 2026-11-26 (ii)). A name that yields no
        // alias sends no add and keeps the record.
        let Ok(alias) = (self.alias_rule)(&self.name, &aliases_in_use(&views)) else {
            return Next::End(ReplaceOutcome::Unknown { new });
        };
        let alias = alias.as_str().to_owned();
        let call = add(
            &self.binding,
            endpoint_key::key_file_name(&new),
            alias.clone(),
            self.kinds.clone(),
            now,
        );
        Next::Go(Stage::Adding(call, alias))
    }

    /// The add's answer (§5.3: `added`/`unchanged` go on, `refused`
    /// discards, anything else keeps the record).
    fn added<S: ReplaceStore + ?Sized>(
        &mut self,
        answer: &Answered<Adding>,
        alias: String,
        now: u64,
        local: &Local<'_, S>,
    ) -> Next {
        let Some(new) = self.new.clone() else {
            return Next::End(ReplaceOutcome::Failed);
        };
        match answer {
            Answered::Answer(Ok(EndpointAddChange::Added(_) | EndpointAddChange::Unchanged(_))) => {
                Next::End(ReplaceOutcome::Registered {
                    new,
                    alias: Some(alias),
                })
            }
            // Whatever the reason, `alias_taken` included: the key path and
            // the platform key first, so an add applied late is refused
            // `key_missing`, and the remove only after them.
            Answered::Answer(Ok(EndpointAddChange::Refused { .. })) => {
                if take_keys(local.paths, &new, local.cipher).is_err() {
                    return Next::End(ReplaceOutcome::Unknown { new });
                }
                Next::Go(Stage::Removing(remove(&self.binding, new, now)))
            }
            Answered::Answer(Err(_)) | Answered::NoAnswer => {
                Next::End(ReplaceOutcome::Unknown { new })
            }
        }
    }

    /// The remove's answer: `removed` or `EndpointUnknown` discards the
    /// record with the new identity's rows; anything else keeps it.
    fn removed<S: ReplaceStore + ?Sized>(
        &mut self,
        answer: &Answered<Removing>,
        local: &mut Local<'_, S>,
    ) -> Next {
        let Some(new) = self.new.clone() else {
            return Next::End(ReplaceOutcome::Failed);
        };
        match answer {
            Answered::Answer(
                Ok(EndpointRemoveChange::Removed { .. }) | Err(TransportError::EndpointUnknown),
            ) => match local.store.discard_replacement(&new) {
                Ok(_) => Next::End(ReplaceOutcome::Failed),
                Err(_) => Next::End(ReplaceOutcome::Unknown { new }),
            },
            Answered::Answer(Ok(EndpointRemoveChange::Refused { .. }) | Err(_))
            | Answered::NoAnswer => Next::End(ReplaceOutcome::Unknown { new }),
        }
    }
}

/// How a trust copy ended (§5.3 step 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CopyEnd {
    /// Every peer both of the old identity's lists hold is held by the
    /// new identity in both of its lists.
    Copied {
        /// The peers this run wrote.
        copied: usize,
    },
    /// A write was answered `InvalidArgument`, read as the trust
    /// overlay's row bound (architect-cto's ruling R3, 2026-12-01).
    Full {
        /// The peers this run wrote before it.
        copied: usize,
    },
    /// The copy stopped at anything else.
    Stopped {
        /// The peers this run wrote before it.
        copied: usize,
        /// Why.
        why: CopyStop,
    },
}

/// What stopped a trust copy that was not the row bound.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CopyStop {
    /// The connection, a read or a write answered this error.
    Error(TransportError),
    /// A write was refused by name.
    Refused(TrustRefusal),
    /// A call was not answered within the wait, and was dropped.
    NoAnswer,
}

/// The plan, with the connection held for the first write; `None` when
/// none is left to write, the connection closed in the stage. A read
/// that failed closed it too.
type Planned<P> =
    Result<(Option<IdentityTrustPort<P>>, VecDeque<TransportIdentity>), TransportError>;
/// A write's answer, with the connection held for the next write; `None`
/// when the copy ends with this answer -- the last peer written, or
/// anything but `Set` -- the connection closed in the stage.
type Wrote<P> = (
    Option<IdentityTrustPort<P>>,
    Result<TrustChange, TransportError>,
);

enum CopyStage<P> {
    Reading(Call<Planned<P>>),
    Writing(Call<Wrote<P>>, VecDeque<TransportIdentity>),
}

/// The old identity's trusted set written as the new identity's (§5.3
/// step 2; Q-trust): on one `admin.trust` connection, the old identity's
/// two lists read and the peers both hold kept in the inbound answer's
/// order -- a peer in one list alone is not copied (architect-cto's
/// ruling, 2026-12-02) -- the new identity's read, and each peer it does
/// not already hold in both written, both directions in one
/// `admin.trust.set`, in that order, stopping at the first refusal.
/// Resuming is running it again: a peer already held is not written
/// twice (`a_copy_run_again_writes_only_the_peers_not_yet_held`).
///
/// Each call has its own wait from when it is sent, so a long copy is
/// not cut by the time its earlier writes took. The stage the copy ends
/// with closes the connection before it answers; a stage dropped at its
/// wait drops it.
pub struct TrustCopy<A: AssertingBinding> {
    stage: Option<CopyStage<A::Admin>>,
    copied: usize,
    binding: PhantomData<A>,
    /// Told the count this run has written after each peer's write is
    /// answered `Set`; none by default.
    observer: Option<Box<dyn FnMut(usize) + Send>>,
}

impl<A: AssertingBinding> TrustCopy<A> {
    /// The copy from `old` to `new`, on a connection `binding` opens and
    /// that asks `seed` first where given (as every trust connection does,
    /// `trust.rs`). Nothing is sent until [`Self::poll`].
    #[must_use]
    pub fn new(
        binding: &Arc<A>,
        old: EndpointId,
        new: EndpointId,
        seed: Option<FirstSeed>,
        now: u64,
    ) -> Self {
        let binding = Arc::clone(binding);
        let plan = Answering::closing(|keep| async move {
            let port = match IdentityTrustPort::open(&*binding, old, seed.as_ref()).await {
                Ok(port) => port,
                Err(e) => return Some(Err(e)),
            };
            let (port, from) = port.read_held().await;
            let from = match from {
                Ok(from) => from,
                Err(e) => return keep.then(Err(e), port.close()).await,
            };
            let (port, to) = port.rebind(new).read_held().await;
            let to = match to {
                Ok(to) => to,
                Err(e) => return keep.then(Err(e), port.close()).await,
            };
            let held: BTreeSet<TransportIdentity> = to.both.into_iter().map(|r| r.peer).collect();
            let left: VecDeque<TransportIdentity> = from
                .both
                .into_iter()
                .map(|r| r.peer)
                .filter(|peer| !held.contains(peer))
                .collect();
            if left.is_empty() {
                return keep.then(Ok((None, left)), port.close()).await;
            }
            Some(Ok((Some(port), left)))
        });
        Self {
            stage: Some(CopyStage::Reading(Call::answering(plan, now))),
            copied: 0,
            binding: PhantomData,
            observer: None,
        }
    }

    /// This copy, telling `observer` how many peers it has written each
    /// time a write is answered `Set`, before the next write is sent
    /// (`each_written_peer_is_told_before_the_next_write`).
    #[must_use]
    pub fn observing(mut self, observer: Box<dyn FnMut(usize) + Send>) -> Self {
        self.observer = Some(observer);
        self
    }

    /// Copy as far as it goes without waiting, at `now` by the caller's
    /// clock: how it ended, or `None` while a call is waited for (and
    /// once it ended).
    pub fn poll(&mut self, now: u64) -> Option<CopyEnd> {
        loop {
            match self.stage.take()? {
                CopyStage::Reading(mut call) => match call.poll(now) {
                    None => {
                        self.stage = Some(CopyStage::Reading(call));
                        return None;
                    }
                    Some(Answered::NoAnswer) => return Some(self.stopped(CopyStop::NoAnswer)),
                    Some(Answered::Answer(Err(e))) => {
                        return Some(self.stopped(CopyStop::Error(e)));
                    }
                    Some(Answered::Answer(Ok((port, left)))) => {
                        if let Some(end) = self.next(port, left, now) {
                            return Some(end);
                        }
                    }
                },
                CopyStage::Writing(mut call, left) => match call.poll(now) {
                    None => {
                        self.stage = Some(CopyStage::Writing(call, left));
                        return None;
                    }
                    Some(Answered::NoAnswer) => return Some(self.stopped(CopyStop::NoAnswer)),
                    Some(Answered::Answer((port, answer))) => match answer {
                        Ok(TrustChange::Set) => {
                            self.copied += 1;
                            if let Some(observer) = self.observer.as_mut() {
                                observer(self.copied);
                            }
                            if let Some(end) = self.next(port, left, now) {
                                return Some(end);
                            }
                        }
                        Ok(TrustChange::Refused(why)) => {
                            return Some(self.stopped(CopyStop::Refused(why)));
                        }
                        Err(TransportError::InvalidArgument) => {
                            return Some(CopyEnd::Full {
                                copied: self.copied,
                            });
                        }
                        Err(e) => return Some(self.stopped(CopyStop::Error(e))),
                    },
                },
            }
        }
    }

    /// The next peer's write, or the end once none is left. The write
    /// closes the connection when the copy ends with its answer: it was
    /// the last peer, or the answer is not `Set`.
    fn next(
        &mut self,
        port: Option<IdentityTrustPort<A::Admin>>,
        mut left: VecDeque<TransportIdentity>,
        now: u64,
    ) -> Option<CopyEnd> {
        let (port, peer) = match (port, left.pop_front()) {
            (_, None) => {
                return Some(CopyEnd::Copied {
                    copied: self.copied,
                });
            }
            (Some(port), Some(peer)) => (port, peer),
            // Not reached: a stage closes the connection only when the
            // copy ends with its answer, so a peer left has a connection
            // (a copy of several peers stops here otherwise:
            // `the_copy_writes_the_peers_both_old_lists_hold_in_the_inbound_order_on_one_connection`).
            (None, Some(_)) => {
                return Some(self.stopped(CopyStop::Error(TransportError::Internal)));
            }
        };
        let last = left.is_empty();
        let write = Answering::closing(|keep| async move {
            let (port, answer) = port.set(peer, true).await;
            if last || !matches!(answer, Ok(TrustChange::Set)) {
                return keep.then((None, answer), port.close()).await;
            }
            Some((Some(port), answer))
        });
        self.stage = Some(CopyStage::Writing(Call::answering(write, now), left));
        None
    }

    const fn stopped(&self, why: CopyStop) -> CopyEnd {
        CopyEnd::Stopped {
            copied: self.copied,
            why,
        }
    }
}

/// One identity of this client other than the replaced one and its new
/// one, as "Which line shows" reads it (§5.3): its two `admin.trust.list`
/// answers' set kinds, and how many peers both of its lists hold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OtherIdentity {
    /// The identity.
    pub endpoint: EndpointId,
    /// Whether it is the first identity, which has no Remove.
    pub first: bool,
    /// The set kind its inbound answer carried.
    pub inbound: EndpointSetKind,
    /// The set kind its outbound answer carried.
    pub outbound: EndpointSetKind,
    /// The peers both of its lists hold: whom its Trust page shows as
    /// trusted.
    pub trusted: usize,
}

impl OtherIdentity {
    /// Whether it holds its own set, both answers carrying `set: own`
    /// (architect-cto's ruling R1, 2026-12-01): only such an identity holds
    /// overlay rows its Remove trust frees.
    #[must_use]
    pub fn own_set(&self) -> bool {
        self.inbound == EndpointSetKind::Own && self.outbound == EndpointSetKind::Own
    }
}

/// The line under `KeyReplaceUnfinished` when step 2 stopped at the trust
/// overlay's row bound (§5.3, "Which line shows").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrustFullLine {
    /// `KeyReplaceTrustFull`, and `KeyReplaceTrustFullRemove` after it
    /// where `remove_line`.
    Full {
        /// Whether the node has an added identity other than the two of
        /// the replacement.
        remove_line: bool,
    },
    /// `KeyReplaceTrustFullOutside`.
    Outside,
    /// `KeyReplaceTrustFullInherited`.
    Inherited,
    /// The read was not answered: `KeyReplaceUnfinished` alone.
    Unread,
}

/// Which line shows (§5.3), from `others` -- every identity of this
/// client other than the replaced one and its new one, the first
/// identity turned off included -- or `None` where their read was not
/// answered. An identity other than the first is an added one, so
/// whether the node has an added identity other than the two is read
/// from `others` itself.
#[must_use]
pub fn which_line(others: Option<&[OtherIdentity]>) -> TrustFullLine {
    let Some(others) = others else {
        return TrustFullLine::Unread;
    };
    if others.iter().any(|o| o.own_set() && o.trusted > 0) {
        return TrustFullLine::Full {
            remove_line: others.iter().any(|o| !o.first),
        };
    }
    if others
        .iter()
        .any(|o| o.first && !o.own_set() && o.trusted > 0)
    {
        return TrustFullLine::Inherited;
    }
    TrustFullLine::Outside
}

/// The read "Which line shows" decides from: each of `others`' two trust
/// lists, on one `admin.trust` connection, asking `seed` first where given.
/// Any failure, or no answer within the wait, is the read not answered.
pub struct ReadingOthers {
    call: Option<Call<Option<Vec<OtherIdentity>>>>,
}

impl ReadingOthers {
    /// The read of `others`, each with whether it is the first identity.
    /// Nothing is sent until [`Self::poll`].
    #[must_use]
    pub fn new<A: AssertingBinding>(
        binding: &Arc<A>,
        others: Vec<(EndpointId, bool)>,
        seed: Option<FirstSeed>,
        now: u64,
    ) -> Self {
        let binding = Arc::clone(binding);
        let read = Answering::closing(|keep| async move {
            let mut others = others.into_iter();
            let Some((endpoint, first)) = others.next() else {
                return Some(Some(Vec::new()));
            };
            let Ok(mut port) =
                IdentityTrustPort::open(&*binding, endpoint.clone(), seed.as_ref()).await
            else {
                return Some(None);
            };
            let mut read = Vec::new();
            let mut at = Some((endpoint, first));
            while let Some((endpoint, first)) = at.take() {
                let (back, held) = port.rebind(endpoint.clone()).read_held().await;
                port = back;
                let Ok(held) = held else {
                    return keep.then(None, port.close()).await;
                };
                read.push(OtherIdentity {
                    endpoint,
                    first,
                    inbound: held.inbound,
                    outbound: held.outbound,
                    trusted: held.both.len(),
                });
                at = others.next();
            }
            keep.then(Some(read), port.close()).await
        });
        Self {
            call: Some(Call::answering(read, now)),
        }
    }

    /// The identities read, `Some(None)` where the read was not answered,
    /// or `None` while it is waited for (and once it ended).
    pub fn poll(&mut self, now: u64) -> Option<Option<Vec<OtherIdentity>>> {
        let answer = self.call.as_mut()?.poll(now)?;
        // Dropped first: an answered read closed its connection already, or at the bound its close still running is dropped
        // with it; an unanswered one is dropped with its connection.
        self.call = None;
        Some(match answer {
            Answered::Answer(read) => read,
            Answered::NoAnswer => None,
        })
    }
}
