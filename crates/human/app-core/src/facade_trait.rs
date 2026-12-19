// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The facade a root drives, as one trait: the roster a client composes,
//! or one facade side alone. Held here, not in a root, so another client
//! can name the same seam; the desktop does today. No tokio and no platform code.

use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use interweave_human_store::StoreError;
use interweave_human_transport_client::{AssertingBinding, SessionBinding};
use interweave_human_ui_model::HeldIdentity;
use interweave_local_client_api::AdminBinding;
use interweave_transport_api::EndpointId;

use crate::facade::FacadeSide;
use crate::protocol::{AddAct, AddTold, Command, IdentityAct, IdentityTold, Start};
use crate::roster::{ParkedForm, Roster, Routed, SwitchOutcome};

/// What a root's facade thread drives: the roster a client composes
/// (the desktop's `ipc.rs`), or one facade side alone, as a test builds one. Each
/// answers by identity, so what crosses to the window names the identity
/// it is for.
pub trait Facade {
    /// The identities held, in held order.
    fn held(&self) -> Vec<EndpointId>;
    /// The identity in front.
    fn front(&self) -> EndpointId;
    /// Each identity's windowed start, in held order.
    fn start(&mut self) -> Vec<(EndpointId, Result<Start, StoreError>)>;
    /// One turn of every identity.
    fn turn(&mut self, now: u64) -> impl Future<Output = Routed>;
    /// Carry out `command` as `identity`; `None` when it is not held.
    fn execute(
        &mut self,
        identity: &EndpointId,
        command: Command,
        now: u64,
    ) -> impl Future<Output = Option<Routed>>;
    /// [`Self::execute`] for a command pressed at `asked_at` and taken up
    /// at `now`, on the caller's clock: the own card's Save and a Share are bound to
    /// [`crate::CHANGE_QUEUE_WAIT_MS`] from the press. A facade that
    /// bounds no command by its press takes `asked_at` as `now`.
    fn execute_asked(
        &mut self,
        identity: &EndpointId,
        command: Command,
        asked_at: u64,
        now: u64,
    ) -> impl Future<Output = Option<Routed>> {
        let _ = asked_at;
        self.execute(identity, command, now)
    }
    /// Bring `to` in front.
    fn set_front(&mut self, to: &EndpointId) -> SwitchOutcome;
    /// Close every session.
    fn close(&mut self) -> impl Future<Output = ()>;
    /// Whether the row naming the identity last in front could not be
    /// read, so the start fell back to another: said once, by class.
    fn front_unread(&self) -> bool {
        false
    }
    /// The held identities as the view is told them, when they changed
    /// since last told; `None` otherwise, and from a facade that names
    /// none.
    fn held_identities(&mut self) -> Option<Vec<HeldIdentity>> {
        None
    }
    /// The identities held since this was last asked, each with its
    /// windowed start: one made while the facade runs, held with no
    /// restart. None from a facade that holds no more than it was built
    /// with.
    fn take_held_more(&mut self) -> Vec<(EndpointId, Result<Start, StoreError>)> {
        Vec::new()
    }
    /// Carry out what the person did with the add form or the list of
    /// identities. A facade that cannot add does nothing and tells
    /// nothing, so no Create is offered.
    fn add(&mut self, act: AddAct, now: u64) {
        let _ = (act, now);
    }
    /// What came of the add form's acts and of the settles since last
    /// asked; none from a facade that cannot add.
    fn take_add_told(&mut self) -> Vec<AddTold> {
        Vec::new()
    }
    /// The open add form's state, to give the facade that follows when
    /// the network service stops and starts under the form
    /// ([`Roster::park_form`]); none from a facade that holds no form.
    fn park_form(&mut self) -> Option<ParkedForm> {
        None
    }
    /// Take over the form the facade before this one parked, before its
    /// first turn ([`Roster::adopt_form`]); nothing from a facade that
    /// holds no form.
    fn adopt_form(&mut self, parked: ParkedForm) {
        let _ = parked;
    }
    /// An older facade may still park its form: hold the settle and defer
    /// every act on the form until [`Facade::release_form`]
    /// ([`Roster::hold_form`]).
    fn hold_form(&mut self) {}
    /// The older facades ended, the last leaving `parked`; the acts
    /// deferred are carried out after it is adopted
    /// ([`Roster::release_form`]).
    fn release_form(&mut self, parked: Option<ParkedForm>, now: u64) {
        let _ = (parked, now);
    }
    /// Whether the hub still serves this facade, as a flag the hub clears
    /// when it retires the facade, read before each step on the add form
    /// ([`Roster::serve_while`]). A facade that holds no form ignores it.
    fn serve_while(&mut self, serving: Arc<AtomicBool>) {
        let _ = serving;
    }
    /// The hub no longer serves this facade: it takes no step on the add
    /// form and parks it as it stands ([`Roster::stop_serving`]).
    fn stop_serving(&mut self) {}
    /// Carry out what the person did that changes an identity, asked at
    /// `asked_at` and taken up at `now`, on the caller's clock
    /// ([`Roster::change`]). A facade that changes no identity does
    /// nothing and tells nothing.
    fn change(&mut self, act: IdentityAct, asked_at: u64, now: u64) -> impl Future<Output = ()> {
        let _ = (act, asked_at, now);
        std::future::ready(())
    }
    /// What came of the identity acts since last asked; none from a
    /// facade that changes no identity.
    fn take_change_told(&mut self) -> Vec<IdentityTold> {
        Vec::new()
    }
    /// TEST/DEBUG BUILDS ONLY (`check_shipped_test_hooks.sh`): what
    /// races Move's dialog of `identity` at `moment`
    /// ([`FacadeSide::race_move`]): its updates, routed, and the line to say;
    /// `None` when nothing races then, and from a facade with no store.
    #[cfg(feature = "test-hooks")]
    fn race_move(
        &mut self,
        identity: &EndpointId,
        moment: &crate::test_hooks::MoveMoment,
    ) -> Option<(Routed, String)> {
        let _ = (identity, moment);
        None
    }
    /// TEST/DEBUG BUILDS ONLY (`check_shipped_test_hooks.sh`): every held
    /// identity does what a real `ClientEvent::UnreadInStore` does
    /// ([`Roster::relist_as_unread_in_store`]), its updates routed to it;
    /// none from a facade with no store.
    #[cfg(feature = "test-hooks")]
    fn relist_as_unread_in_store(&mut self) -> Routed {
        Vec::new()
    }
}

impl<B: SessionBinding, A: AssertingBinding> Facade for Roster<B, A> {
    fn held(&self) -> Vec<EndpointId> {
        Roster::held(self).cloned().collect()
    }
    fn front(&self) -> EndpointId {
        Roster::front(self).clone()
    }
    fn start(&mut self) -> Vec<(EndpointId, Result<Start, StoreError>)> {
        Roster::start(self)
    }
    async fn turn(&mut self, now: u64) -> Routed {
        Roster::turn(self, now).await
    }
    async fn execute(
        &mut self,
        identity: &EndpointId,
        command: Command,
        now: u64,
    ) -> Option<Routed> {
        Roster::execute(self, identity, command, now).await
    }
    async fn execute_asked(
        &mut self,
        identity: &EndpointId,
        command: Command,
        asked_at: u64,
        now: u64,
    ) -> Option<Routed> {
        Roster::execute_asked(self, identity, command, asked_at, now).await
    }
    fn set_front(&mut self, to: &EndpointId) -> SwitchOutcome {
        Roster::set_front(self, to)
    }
    async fn close(&mut self) {
        Roster::close(self).await;
    }
    fn front_unread(&self) -> bool {
        Roster::front_unread(self).is_some()
    }
    fn held_identities(&mut self) -> Option<Vec<HeldIdentity>> {
        Roster::held_if_changed(self)
    }
    fn take_held_more(&mut self) -> Vec<(EndpointId, Result<Start, StoreError>)> {
        Roster::take_held_more(self)
    }
    fn add(&mut self, act: AddAct, now: u64) {
        Roster::add(self, act, now);
    }
    fn take_add_told(&mut self) -> Vec<AddTold> {
        Roster::take_add_told(self)
    }
    fn park_form(&mut self) -> Option<ParkedForm> {
        Roster::park_form(self)
    }
    fn adopt_form(&mut self, parked: ParkedForm) {
        Roster::adopt_form(self, parked);
    }
    fn hold_form(&mut self) {
        Roster::hold_form(self);
    }
    fn release_form(&mut self, parked: Option<ParkedForm>, now: u64) {
        Roster::release_form(self, parked, now);
    }
    fn serve_while(&mut self, serving: Arc<AtomicBool>) {
        Roster::serve_while(self, serving);
    }
    fn stop_serving(&mut self) {
        Roster::stop_serving(self);
    }
    async fn change(&mut self, act: IdentityAct, asked_at: u64, now: u64) {
        Roster::change(self, act, asked_at, now).await;
    }
    fn take_change_told(&mut self) -> Vec<IdentityTold> {
        Roster::take_change_told(self)
    }
    #[cfg(feature = "test-hooks")]
    fn race_move(
        &mut self,
        identity: &EndpointId,
        moment: &crate::test_hooks::MoveMoment,
    ) -> Option<(Routed, String)> {
        Roster::race_move(self, identity, moment)
    }
    #[cfg(feature = "test-hooks")]
    fn relist_as_unread_in_store(&mut self) -> Routed {
        Roster::relist_as_unread_in_store(self)
    }
}

/// One facade side alone: one identity, the one its store speaks as,
/// always in front.
impl<B: SessionBinding, A: AdminBinding> Facade for FacadeSide<B, A> {
    fn held(&self) -> Vec<EndpointId> {
        vec![self.speaks_as().clone()]
    }
    fn front(&self) -> EndpointId {
        self.speaks_as().clone()
    }
    fn start(&mut self) -> Vec<(EndpointId, Result<Start, StoreError>)> {
        vec![(self.speaks_as().clone(), FacadeSide::start(self))]
    }
    async fn turn(&mut self, now: u64) -> Routed {
        let updates = FacadeSide::turn(self, now).await;
        vec![(self.speaks_as().clone(), updates)]
    }
    async fn execute(
        &mut self,
        identity: &EndpointId,
        command: Command,
        now: u64,
    ) -> Option<Routed> {
        if identity != self.speaks_as() {
            return None;
        }
        let updates = FacadeSide::execute(self, command, now).await;
        Some(vec![(identity.clone(), updates)])
    }
    async fn execute_asked(
        &mut self,
        identity: &EndpointId,
        command: Command,
        asked_at: u64,
        now: u64,
    ) -> Option<Routed> {
        if identity != self.speaks_as() {
            return None;
        }
        let updates = FacadeSide::execute_asked(self, command, asked_at, now).await;
        Some(vec![(identity.clone(), updates)])
    }
    fn set_front(&mut self, _to: &EndpointId) -> SwitchOutcome {
        SwitchOutcome::Unchanged
    }
    async fn close(&mut self) {
        FacadeSide::close(self).await;
    }
    /// A Leave's counts and its Leave alone: a side carries out the acts
    /// on its own identity's channels, as a roster's side does, so a root
    /// that drives one side runs the same code.
    async fn change(&mut self, act: IdentityAct, asked_at: u64, now: u64) {
        self.change_alone(act, asked_at, now);
    }
    fn take_change_told(&mut self) -> Vec<IdentityTold> {
        FacadeSide::take_change_told(self)
    }
    #[cfg(feature = "test-hooks")]
    fn race_move(
        &mut self,
        identity: &EndpointId,
        moment: &crate::test_hooks::MoveMoment,
    ) -> Option<(Routed, String)> {
        if identity != self.speaks_as() {
            return None;
        }
        let (updates, line) = FacadeSide::race_move(self, moment)?;
        Some((vec![(identity.clone(), updates)], line))
    }
    #[cfg(feature = "test-hooks")]
    fn relist_as_unread_in_store(&mut self) -> Routed {
        let updates = FacadeSide::relist_as_unread_in_store(self);
        vec![(self.speaks_as().clone(), updates)]
    }
}
