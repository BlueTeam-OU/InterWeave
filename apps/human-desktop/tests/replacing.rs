// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The window carries Replace with a new identity, headless
//! (design/2026-10-24-identity-key.md §5.1 to §5.4 and §8; acceptance
//! 22 and 23's window halves): the person's presses on an added
//! identity's page, by accessible name in the headless view, cross the
//! model side and the real facade thread to the roster; the dialog opens
//! with its counts, Replace runs the step, and its end switches the
//! window to the new identity, its page showing `KeyReplaced` focused;
//! what the window logs of it is a class.
//!
//! Over app-core's scripted device (its `tests/changes`, the one the
//! roster's own replacement tests use): the fake network for the
//! sessions, an admin binding whose endpoint list, add, remove, default
//! change and trust are scripted, a real store on disk and a real
//! `endpoint-keys/` under a private directory; the real facade thread.
//!
//! What this does NOT prove: the daemon's add, remove and trust overlay
//! (`crates/transport/composition`'s), a real window, a screen reader,
//! and the switch's transition, which the desktop does not draw.
//!
//! Every key here is TEST-ONLY (generated into a temporary directory).

#![cfg(unix)]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

#[path = "../../../crates/human/app-core/tests/changes/mod.rs"]
mod changes;
mod common;

use std::cell::RefCell;
use std::sync::Arc;
use std::time::Duration;

use changes::{Device, human};
use interweave_human_app_core::Opener;
use interweave_human_desktop::app::{App, SlintSurface};
use interweave_human_desktop::facade_thread::FacadeThread;
use interweave_human_store::identity_key;
use interweave_human_ui_model::{RuntimeHost, UiText, isolated, placeholder_en};
use interweave_human_ui_slint::{CardsPage, View};
use interweave_transport_api::EndpointId;
use slint::ComponentHandle as _;

struct NoLinks;

impl Opener for NoLinks {
    fn open(&mut self, _destination: &str) {}
    fn ask_network_access(&mut self) {}
    fn authenticate(&mut self) {}
}

thread_local! {
    /// The lines this test's thread wrote: the pump runs on it.
    static LINES: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

fn record(line: &str) {
    LINES.with(|lines| lines.borrow_mut().push(line.to_owned()));
}

fn lines() -> Vec<String> {
    LINES.with(|lines| lines.borrow().clone())
}

fn logged(class: &str) -> bool {
    lines().iter().any(|l| l.starts_with(class))
}

fn text(t: UiText) -> &'static str {
    placeholder_en::text(t)
}

type Window = App<SlintSurface, NoLinks>;

/// The first identity in front and the default; one added identity, its
/// card "Added 0", its key file gone -- "missing", which offers Replace.
struct Desk {
    app: Window,
    device: Device,
    old: EndpointId,
}

impl Desk {
    fn open() -> Self {
        let device = Device::new(1);
        let old = device.added(0);
        std::fs::remove_file(identity_key::key_path(&device.paths, &old)).expect("the key gone");
        // The trust dimension answered, every identity an empty own set:
        // unset, it answers as the trait's default, and the copy stops.
        device.script(|s| s.trust = Some(std::collections::BTreeMap::new()));
        let mut roster = device.roster(Some(human()));
        // Each identity's own key, as the desktop's `ipc.rs` sets it: the
        // added one's reads "missing".
        for endpoint in [human(), old.clone()] {
            if let Some(side) = roster.side_mut(&endpoint) {
                side.set_key_source(interweave_human_app_core::KeySource::new(
                    device.paths.clone(),
                    endpoint,
                    Box::new(identity_key::FilesystemCustody),
                ));
            }
        }
        let thread = FacadeThread::spawn(move || Ok(roster), || Ok(true), Arc::new(|| {}), |_| {})
            .expect("the facade thread");
        thread_local! {
            static PLATFORM: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
        }
        if !PLATFORM.replace(true) {
            i_slint_backend_testing::init_no_event_loop();
        }
        let view = View::new(RuntimeHost::Daemon).expect("a window");
        view.window()
            .window()
            .set_size(slint::LogicalSize::new(1000.0, 2000.0));
        let app = App::new(SlintSurface(view), NoLinks, thread).with_log(record);
        let mut desk = Self { app, device, old };
        desk.until("both identities held", |d| d.held().len() == 2);
        desk
    }

    fn window(&self) -> &interweave_human_ui_slint::AppWindow {
        self.app.side().surface().0.window()
    }

    fn turn(&mut self) {
        self.app.pump();
        i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(5));
        slint::platform::update_timers_and_animations();
    }

    fn until(&mut self, what: &str, done: impl Fn(&Self) -> bool) {
        let wait = common::Wait::on(what);
        while !done(self) {
            wait.check_showing(|| {
                format!(
                    "page {:?}, focus {:?}, key block {:?} {:?}, held {:?}, log {:?}",
                    self.window().get_cards_page(),
                    self.window().get_focus_id(),
                    self.window().get_own_key_reason(),
                    self.app
                        .side()
                        .model()
                        .identities()
                        .held()
                        .iter()
                        .map(|h| (h.card_name.clone(), h.key_problem.clone()))
                        .collect::<Vec<_>>(),
                    self.held(),
                    lines()
                )
            });
            self.turn();
            std::thread::sleep(Duration::from_millis(10));
        }
        self.turn();
    }

    fn held(&self) -> Vec<String> {
        self.app
            .side()
            .model()
            .identities()
            .held()
            .iter()
            .map(|h| h.key.as_str().to_owned())
            .collect()
    }

    fn shows(&self, label: &str) -> bool {
        i_slint_backend_testing::ElementHandle::find_by_accessible_label(self.window(), label)
            .next()
            .is_some()
    }

    fn press(&mut self, label: &str) {
        let found: Vec<_> =
            i_slint_backend_testing::ElementHandle::find_by_accessible_label(self.window(), label)
                .collect();
        assert!(!found.is_empty(), "a control named {label:?}");
        found[found.len() - 1].invoke_accessible_default_action();
        self.turn();
    }
}

/// Acceptance 22 and 23 through the window: on the added identity's page
/// (behind the front), Replace with a new identity opens the dialog once
/// its counts are read, focus on Cancel; its Replace runs the step
/// through the facade thread; the end switches the window to the new
/// identity -- in front, the old one gone from the list -- whose page
/// shows `KeyReplaced` naming both, focused; the log names classes.
/// Mutations: `App::pump` not handing the change acts to the facade (the
/// dialog never opens); the model side's switch on `Replaced` not owed
/// (the front stays the first identity).
#[test]
fn replace_through_the_window_switches_to_the_new_identity() {
    let mut desk = Desk::open();
    desk.window().invoke_id_your_identities();
    desk.until("Your identities", |d| {
        d.window().get_cards_page() == CardsPage::Identities
    });
    desk.window().invoke_id_list_chosen(1);
    desk.until("the added identity's page, its block", |d| {
        d.window().get_cards_page() == CardsPage::OwnCard && d.shows(text(UiText::KeyReplace))
    });
    assert!(desk.shows(text(UiText::KeyMissing)));
    desk.press(text(UiText::KeyReplace));
    desk.until("the dialog, its counts read", |d| {
        d.window().get_id_replace().open && logged("identity: the replace dialog's count")
    });
    assert_eq!(desk.window().get_focus_id(), "id-replace-cancel");
    desk.press(text(UiText::KeyReplaceConfirm));
    desk.until("replaced", |_| logged("identity: replaced"));
    let old = desk.old.clone();
    desk.until("the new identity in front, its line focused", |d| {
        d.app
            .side()
            .front()
            .is_some_and(|f| *f != human() && *f != old)
            && d.window().get_focus_id() == "own-key-replaced"
    });
    let new = desk.app.side().front().cloned().expect("a front");
    assert!(
        !desk.held().contains(&old.as_str().to_owned()),
        "{:?}",
        desk.held()
    );
    assert!(desk.held().contains(&new.as_str().to_owned()));
    assert_eq!(desk.window().get_cards_page(), CardsPage::OwnCard);
    let line = desk.window().get_own_key_replaced().to_string();
    assert!(line.contains(&isolated("Added 0")), "{line:?}");
    assert!(desk.device.key_file(&new), "the new key sealed");
    for l in lines() {
        assert!(
            !l.contains(old.as_str()) && !l.contains(new.as_str()) && !l.contains("Added 0"),
            "{l:?}"
        );
    }
    assert!(desk.app.close(Duration::from_secs(10)));
}
