// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! TEST BUILDS ONLY (feature `e2e-cases`): the app's own client as an
//! android-e2e case drives it (`interweave-android-e2e-cases`'
//! `AppClient`) -- a view attached to the service's hub, as the window
//! attaches, so a case sends and reads through what the window does.
//! The instrumentation on the phone and the host's stand-in for it both
//! use this, so the two runners hand a case the same thing.

use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::Duration;

use interweave_android_e2e_cases::{AppClient, Handed, Tap};
use interweave_human_app_core::{Command, Update};

use crate::hub::{Hub, StoreAnswer, ToView, ViewLink};

/// A view on the hub, for a case.
pub struct HubClient {
    hub: Arc<Hub>,
    link: ViewLink,
    woken: Arc<(Mutex<bool>, Condvar)>,
    tap: Tap,
    /// The service was seen running: a later `Running(false)` is its end.
    running: bool,
}

impl HubClient {
    /// Attach to `hub`, as the window does, reading what crossed from
    /// `tap` (the one [`crate::ServiceHost::start_recording`] was given).
    /// It takes the hub's one view slot: an attached window is detached.
    #[must_use]
    pub fn attach(hub: &Arc<Hub>, tap: Tap) -> Self {
        let woken = Arc::new((Mutex::new(false), Condvar::new()));
        let notify = {
            let woken = Arc::clone(&woken);
            Arc::new(move || {
                let (flag, ready) = &*woken;
                *flag.lock().unwrap_or_else(PoisonError::into_inner) = true;
                ready.notify_all();
            })
        };
        Self {
            hub: Arc::clone(hub),
            link: hub.attach(notify),
            woken,
            tap,
            running: false,
        }
    }
}

impl AppClient for HubClient {
    fn command(&mut self, command: Command) -> bool {
        self.hub.command(None, command).is_ok()
    }

    fn updates(&mut self, wait: Duration) -> Result<Vec<Update>, String> {
        {
            let (flag, ready) = &*self.woken;
            let woken = flag.lock().unwrap_or_else(PoisonError::into_inner);
            let (mut woken, _) = ready
                .wait_timeout_while(woken, wait, |woken| !*woken)
                .unwrap_or_else(PoisonError::into_inner);
            *woken = false;
        }
        let mut updates = Vec::new();
        for message in self.link.take() {
            match message {
                ToView::Running(true) => self.running = true,
                ToView::Running(false) if self.running => {
                    return Err("the app's service stopped".to_owned());
                }
                ToView::Running(false)
                // Which start runs: the case waits on whether one does.
                | ToView::Start(_)
                // Whose the updates are: the case's client holds one
                // identity and sends as the one in front.
                | ToView::Held(_)
                | ToView::HeldAt(..)
                // Nor an identity held later, nor what an add came to:
                // the case sends no add act.
                | ToView::HeldMore(_)
                | ToView::Add(_)
                // Nor what an identity act came to: none is sent.
                | ToView::Identity(_)
                // The identities' rows: nothing a case exchanges.
                | ToView::Identities(_)
                | ToView::NetworkAccess(true)
                | ToView::AuthenticationNeeded(false)
                // What the person's Trust page says of the unlock policy:
                // nothing a case exchanges.
                | ToView::Unlock(_)
                // A refused start's notice: the service not running says it.
                | ToView::StartBusy(_)
                | ToView::StartRefused(_)
                // The migration notice's OK: the case presses none.
                | ToView::MigratedAcknowledged
                // The Shares running: the case shares no card.
                | ToView::SharesRunning(_)
                // Nor a replacement: none runs in a case.
                | ToView::ReplacedWaits(_)
                // An answer that calls for no store screen: a start refused
                // elsewhere leaves the service not running, which the case waits on.
                | ToView::Store(
                    StoreAnswer::Opened
                    | StoreAnswer::OtherRefusal
                    | StoreAnswer::ProfileBusy
                    | StoreAnswer::Locked,
                    _,
                ) => {}
                // The store refused the start: the case cannot run.
                ToView::Store(StoreAnswer::Refused(why), _) => {
                    return Err(format!("the message store refused the start: {why:?}"));
                }
                // The case's profile is background-compatible: a need to
                // authenticate means the case cannot run, so it ends.
                ToView::AuthenticationNeeded(true) => {
                    return Err("the profile waits for the person's authentication".to_owned());
                }
                // The case's profile adds no identity: the facade holds
                // the first alone, so every update is its.
                ToView::Update(_, update) => updates.push(*update),
                // The service runs the network-denied posture: the case's
                // exchange cannot happen, so it ends, saying why.
                ToView::NetworkAccess(false) => {
                    return Err("the platform withholds network access".to_owned());
                }
                ToView::ListingFailed => {
                    return Err("the store could not be listed for the view".to_owned());
                }
            }
        }
        if self.link.lost() {
            return Err("the hub detached the view".to_owned());
        }
        Ok(updates)
    }

    fn handed(&self) -> Vec<Handed> {
        self.tap
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}
