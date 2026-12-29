// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The window carries Replace with a new identity, headless
//! (design/2026-10-24-identity-key.md §5.1 to §5.4 and §8; acceptance
//! 22 and 23's window halves): the person's presses on an added
//! identity's page, by accessible name in the headless view, cross the
//! model side and the real facade thread to the roster; the dialog opens
//! with its counts, Replace runs the step, and its end switches the
//! window to the new identity, its page showing `KeyReplaced` focused;
//! what the window logs of it is a class. The first identity, held alone,
//! is replaced from the page Your card opens, its step 5 a turning off
//! (ADR-0067 decision 5, A 2026-12-03), and a desk opened again over the
//! same files shows `KeyReplacedBy` and offers Turn on (acceptance 23 and
//! 46 (d) and (k)).
//!
//! Over app-core's scripted device (its `tests/changes`, the one the
//! roster's own replacement tests use): the fake network for the
//! sessions, an admin binding whose endpoint list, add, remove, default
//! change and trust are scripted, a real store on disk and a real
//! `endpoint-keys/` under a private directory; the real facade thread.
//!
//! What this does NOT prove: the daemon's add, remove, turning off and
//! trust overlay (`crates/transport/composition`'s; the shipped pair's
//! turning off of the first identity is
//! `tests/desktop-e2e/tests/human_app/replacing_first.rs`), the desktop's
//! own `ipc.rs` (these desks build its roster as it does), a real window,
//! a screen reader, and the switch's transition, which the desktop does
//! not draw.
//!
//! Every key here is TEST-ONLY (generated into a temporary directory).

#![cfg(unix)]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

#[path = "../../../crates/human/app-core/tests/changes/mod.rs"]
mod changes;
mod common;

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use changes::{Device, Step, WALL, human, view};
use interweave_human_app_core::Opener;
use interweave_human_desktop::app::{App, SlintSurface};
use interweave_human_desktop::facade_thread::FacadeThread;
use interweave_human_store::identity_key;
use interweave_human_store::{OwnCard, StoreOptions};
use interweave_human_ui_model::{IdentityState, RuntimeHost, UiText, isolated, placeholder_en};
use interweave_human_ui_slint::{CardsPage, View};
use interweave_transport_api::EndpointId;
use slint::ComponentHandle as _;
use slint::Model as _;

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
type Held = interweave_human_app_core::Roster<changes::Data, changes::Admins>;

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
        let roster = device.roster(Some(human()));
        Self::over(device, roster, old, 2)
    }

    /// The window over `roster`, built on `device`, once it holds `held`
    /// identities: each one's own key source set as the desktop's
    /// `ipc.rs` sets it, so an identity with no key file reads "missing".
    fn over(device: Device, mut roster: Held, old: EndpointId, held: usize) -> Self {
        let endpoints: Vec<EndpointId> = roster.held().cloned().collect();
        for endpoint in endpoints {
            if let Some(side) = roster.side_mut(&endpoint) {
                side.set_key_source(interweave_human_app_core::KeySource::new(
                    device.paths.clone(),
                    endpoint,
                    Box::new(identity_key::FilesystemCustody),
                ));
            }
        }
        // A case that opens a second desk reads that desk's lines.
        LINES.with(|lines| lines.borrow_mut().clear());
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
        desk.until("every identity held", |d| d.held().len() == held);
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

/// The first identity's card name.
const FIRST_NAME: &str = "Ada";

/// The first identity held alone, the default, its card "Ada", its key
/// file absent -- "missing", which offers Replace (identity-key §5.1);
/// the roster built as the desktop's `ipc.rs` builds it, cleaning and
/// replacing the first identity.
fn first_alone() -> Desk {
    first_alone_over(StoreOptions::default())
}

/// [`first_alone`] over a store opened with `options`.
fn first_alone_over(options: StoreOptions) -> Desk {
    let device = Device::new(0);
    device
        .open(StoreOptions::default())
        .set_own_card(
            &OwnCard {
                endpoint: human(),
                name: FIRST_NAME.to_owned(),
                surname: None,
                photo: None,
                person_saved: true,
            },
            WALL,
        )
        .expect("its card");
    device.script(|s| {
        s.trust = Some(BTreeMap::new());
        let mut first = view(&human());
        first.default = true;
        s.listed = vec![first];
    });
    let roster = device
        .roster_with(
            device.open(options),
            Some(human()),
            Arc::new(identity_key::FilesystemCustody),
        )
        .cleaning()
        .replacing_first();
    Desk::over(device, roster, human(), 1)
}

impl Desk {
    fn state_of(&self, endpoint: &EndpointId) -> Option<IdentityState> {
        self.app
            .side()
            .model()
            .identities()
            .held()
            .iter()
            .find(|h| h.key.as_str() == endpoint.as_str())
            .map(|h| h.state)
    }

    /// The text of the key block's lines read before its action.
    fn before(&self) -> Vec<String> {
        self.window()
            .get_own_key_before()
            .iter()
            .map(|l| l.text.to_string())
            .collect()
    }

    /// The records with their second mark.
    fn marks(&self) -> Vec<(EndpointId, EndpointId, bool)> {
        self.device
            .open(StoreOptions::default())
            .replaces()
            .expect("the record reads")
            .into_iter()
            .map(|r| (r.old, r.new, r.turned_off))
            .collect()
    }

    fn sent(&self, step: &Step) -> usize {
        self.device.log.count(|s| s == step)
    }
}

/// The words of `t` after its `{identity}`, which the dialog fills.
fn after_identity(t: UiText) -> &'static str {
    text(t)
        .split("{identity}")
        .nth(1)
        .expect("names the identity")
}

/// Replace on the first identity held alone, from the page Your card
/// opens, confirmed: the new identity it ends in front.
fn replace_the_first_alone(desk: &mut Desk) -> EndpointId {
    desk.press(text(UiText::AppOptions));
    desk.until("the app's menu", |d| d.shows(text(UiText::OwnCardTitle)));
    desk.press(text(UiText::OwnCardTitle));
    desk.until("the first identity's page, its block", |d| {
        d.window().get_cards_page() == CardsPage::OwnCard && d.shows(text(UiText::KeyReplace))
    });
    assert!(desk.shows(text(UiText::KeyMissing)));
    desk.press(text(UiText::KeyReplace));
    desk.until("the dialog", |d| d.window().get_id_replace().open);
    let said: Vec<String> = desk
        .window()
        .get_id_replace()
        .lines
        .iter()
        .map(|l| l.to_string())
        .collect();
    assert!(
        said.iter()
            .any(|l| l.contains(after_identity(UiText::KeyReplaceTurnsOff))),
        "KeyReplaceTurnsOff: {said:?}"
    );
    assert_eq!(desk.window().get_focus_id(), "id-replace-cancel");
    desk.press(text(UiText::KeyReplaceConfirm));
    desk.until("the new identity in front, its line focused", |d| {
        d.app.side().front().is_some_and(|f| *f != human())
            && d.window().get_focus_id() == "own-key-replaced"
    });
    desk.app.side().front().cloned().expect("a front")
}

/// ADR-0067 decision 5 (A 2026-12-03), identity-key §5.1 to §5.4 and
/// acceptance 22 and 46 (k), through the window: the first identity held
/// alone is offered Replace on the page Your card opens; its dialog says
/// it is then turned off; Replace sends `set_enabled(first, false)` and
/// no remove, sets the record's second mark, and switches the window to
/// the new identity, in front, whose page shows `KeyReplaced` naming the
/// first, focused. The first identity is kept, reads off, and the log
/// names classes, never an id or the card's name. Mutation: the roster
/// built without `replacing_first` -- the confirm is refused,
/// nothing is sent and the front never changes.
#[test]
fn replacing_the_first_identity_alone_turns_it_off_and_switches_to_the_new_one() {
    let mut desk = first_alone();
    let new = replace_the_first_alone(&mut desk);
    desk.until("the first reads off", |d| {
        d.state_of(&human()) == Some(IdentityState::Unavailable)
    });
    assert_eq!(desk.held(), [human().as_str(), new.as_str()]);
    assert_eq!(desk.window().get_cards_page(), CardsPage::OwnCard);
    let line = desk.window().get_own_key_replaced().to_string();
    assert!(line.contains(&isolated(FIRST_NAME)), "{line:?}");
    assert!(desk.device.key_file(&new), "the new key sealed");
    assert_eq!(desk.sent(&Step::Enabled(human(), false)), 1);
    assert_eq!(
        desk.device
            .log
            .count(|s| matches!(s, Step::Removed { endpoint, .. } if *endpoint == human())),
        0,
        "never removed"
    );
    assert_eq!(desk.marks(), [(human(), new.clone(), true)]);
    for class in [
        "identity: replaced",
        "identity: replaced, the first identity kept",
    ] {
        assert!(
            lines().iter().any(|l| l == class),
            "{class:?}: {:?}",
            lines()
        );
    }
    for l in lines() {
        assert!(
            !l.contains(human().as_str()) && !l.contains(new.as_str()) && !l.contains(FIRST_NAME),
            "{l:?}"
        );
    }
    assert!(desk.app.close(Duration::from_secs(10)));
}

/// Acceptance 23 and 46 (d), the next start: a desk opened again over the
/// same files, the record marked and the first identity off on the
/// device, shows `KeyReplacedBy` on the first identity's page with no
/// Replace and no Finish replacing, and its overflow offers Turn on,
/// which turns it on with the record kept; its block reads
/// `KeyCannotShareOff` while it is off and `KeyCannotShare` once Turn on
/// ends (acceptance 48 (b)). Mutations: ui-model's block offering Replace
/// beside `KeyReplacedBy` -- Replace is drawn; ui-slint drawing
/// `KeyCannotShare` whatever the state -- no `KeyCannotShareOff`. (The
/// reopened roster built without `replacing_first` passes: a marked
/// record is read and told `ReplacedBy` whatever the roster replaces.)
#[test]
fn a_desk_opened_after_it_shows_replaced_by_and_offers_turn_on() {
    let mut desk = first_alone();
    let new = replace_the_first_alone(&mut desk);
    desk.until("the first reads off", |d| {
        d.state_of(&human()) == Some(IdentityState::Unavailable)
    });
    assert!(desk.app.close(Duration::from_secs(10)));
    let Desk { mut device, .. } = desk;

    // As the next start finds it: the new identity held after the first,
    // the default; the first off on the device (the fake applied the
    // turning off) and in the list.
    device.added.push(new.clone());
    device.script(|s| {
        s.steps.clear();
        let mut first = view(&human());
        first.enabled = false;
        let mut next = view(&new);
        next.default = true;
        s.listed = vec![first, next];
    });
    let roster = device
        .roster(Some(new.clone()))
        .cleaning()
        .replacing_first();
    let mut desk = Desk::over(device, roster, human(), 2);
    desk.window().invoke_id_your_identities();
    desk.until("Your identities", |d| {
        d.window().get_cards_page() == CardsPage::Identities
    });
    desk.window().invoke_id_list_chosen(0);
    let by = text(UiText::KeyReplacedBy)
        .split("{new}")
        .nth(1)
        .expect("names the new identity");
    desk.until("the first identity's page reads KeyReplacedBy", |d| {
        d.window().get_cards_page() == CardsPage::OwnCard
            && d.before().iter().any(|l| l.contains(by))
    });
    assert!(desk.shows(text(UiText::KeyMissing)));
    assert!(!desk.shows(text(UiText::KeyReplace)), "no Replace");
    assert!(!desk.shows(text(UiText::KeyReplaceFinish)), "no Finish");
    assert_eq!(desk.state_of(&human()), Some(IdentityState::Unavailable));
    // Acceptance 48 (b): off, the consequence line says so.
    assert!(desk.shows(text(UiText::KeyCannotShareOff)), "off");
    assert!(!desk.shows(text(UiText::KeyCannotShare)), "off");
    desk.press(text(UiText::IdentityOptions));
    desk.until("Turn on offered", |d| d.shows(text(UiText::TurnOnIdentity)));
    // The fake lists what it was scripted with: the device's list after
    // the Turn on names the first identity on, as a daemon's would.
    desk.device.script(|s| s.listed[0].enabled = true);
    desk.press(text(UiText::TurnOnIdentity));
    desk.until("turned on", |_| {
        logged("identity: an identity was turned on")
    });
    desk.until("KeyCannotShare in its place", |d| {
        d.shows(text(UiText::KeyCannotShare)) && !d.shows(text(UiText::KeyCannotShareOff))
    });
    assert_eq!(desk.sent(&Step::Enabled(human(), true)), 1);
    assert_eq!(desk.sent(&Step::Enabled(human(), false)), 0);
    assert_eq!(desk.marks(), [(human(), new, true)], "the record kept");
    assert!(desk.app.close(Duration::from_secs(10)));
}

/// `KeyReplaceRefused`'s Replace form, or its Finish replacing form where
/// `finishing`, naming `name`.
fn refused_line(name: &str, finishing: bool) -> String {
    let t = if finishing {
        UiText::KeyReplaceRefusedFinish
    } else {
        UiText::KeyReplaceRefused
    };
    text(t).replace("{identity}", &isolated(name))
}

/// How many key files the device holds.
fn key_files(device: &Device) -> usize {
    std::fs::read_dir(device.paths.state_dir().join("endpoint-keys")).map_or(0, Iterator::count)
}

impl Desk {
    /// As [`Desk::open`], over a store that is degraded from its open (a
    /// one-page quota): `StorageDegraded` shown before any press.
    fn open_degraded() -> Self {
        let device = Device::new(1);
        let old = device.added(0);
        std::fs::remove_file(identity_key::key_path(&device.paths, &old)).expect("the key gone");
        device.script(|s| s.trust = Some(std::collections::BTreeMap::new()));
        let tight = device.open(StoreOptions { max_pages: Some(1) });
        let roster = device.roster_with(
            tight,
            Some(human()),
            Arc::new(identity_key::FilesystemCustody),
        );
        Self::over(device, roster, old, 2)
    }

    /// The old identity's page, opened from Your identities (behind the
    /// front), its block offering Replace.
    fn old_page(&mut self) {
        self.window().invoke_id_your_identities();
        self.until("Your identities", |d| {
            d.window().get_cards_page() == CardsPage::Identities
        });
        self.window().invoke_id_list_chosen(1);
        self.until("the added identity's page, its block", |d| {
            d.window().get_cards_page() == CardsPage::OwnCard && d.shows(text(UiText::KeyReplace))
        });
    }

    /// Replace pressed, its dialog drawn -- with no `KeyReplaceRefused`
    /// left on the page, which the press removed -- and confirmed.
    fn confirm_replace(&mut self) {
        self.press(text(UiText::KeyReplace));
        self.until("the dialog", |d| d.window().get_id_replace().open);
        assert_eq!(
            self.window().get_own_key_refused().as_str(),
            "",
            "gone when the dialog opens"
        );
        self.press(text(UiText::KeyReplaceConfirm));
    }

    /// Until the page shows `line` as `KeyReplaceRefused`, focused.
    fn until_refused(&mut self, line: &str) {
        self.until("KeyReplaceRefused, focused", |d| {
            d.window().get_own_key_refused().as_str() == line
                && d.window().get_focus_id() == "own-key-refused"
        });
    }

    /// Put focus on the page's title, away from the block.
    fn focus_title(&mut self) {
        let window = self.window();
        window.set_focus_target("cards-title".into());
        window.set_focus_seq(window.get_focus_seq() + 1);
        self.turn();
    }

    /// The `replaces` records naming `old` as replaced.
    fn records_of(&self, old: &EndpointId) -> usize {
        self.marks().iter().filter(|(o, _, _)| o == old).count()
    }

    /// Shift+Tab, then a turn.
    fn backtab(&mut self) {
        let key: slint::SharedString = slint::platform::Key::Backtab.into();
        let window = self.window().window();
        window.dispatch_event(slint::platform::WindowEvent::KeyPressed { text: key.clone() });
        window.dispatch_event(slint::platform::WindowEvent::KeyReleased { text: key });
        self.turn();
    }
}

/// Identity-key acceptance 44's first run through the window: the store
/// degraded (the session told so, which shows `StorageDegraded`), Replace confirmed on the added
/// identity's page (behind the front) is refused before step 1 -- the
/// Replace form of `KeyReplaceRefused` under Replace, which stays, no
/// `KeyReplacing`, focus on the line, Shift+Tab from it on Replace --
/// with no key file, record or administrative add made and the list as
/// it was. Pressed and confirmed again: the line gone as the dialog
/// opens, then shown and focused again. The page left and opened again
/// shows no line. Mutations: `page_turn` not handing the front's line to
/// the page's model -- the page behind the front never draws it; the
/// line not dropped once its page is left
/// (`Identities::keep_refused_on_its_page` emptied) -- it is drawn on
/// the page opened again.
#[test]
fn a_refusal_on_a_page_behind_the_front_shows_and_goes_with_the_page() {
    let mut desk = Desk::open_degraded();
    desk.old_page();
    // The session says the store is degraded (what shows
    // `StorageDegraded`) before any press.
    desk.until("the store degraded", |_| logged("session storage degraded"));
    let keys = key_files(&desk.device);
    let held = desk.held();
    desk.confirm_replace();
    desk.until_refused(&refused_line("Added 0", false));
    assert!(logged("identity: replace refused, nothing changed"));
    assert!(
        desk.shows(text(UiText::KeyReplace)),
        "Replace still offered"
    );
    assert_eq!(desk.window().get_own_key_progress().as_str(), "");
    assert_eq!(key_files(&desk.device), keys, "no key file");
    assert_eq!(
        desk.device.log.count(|s| matches!(s, Step::Added { .. })),
        0,
        "no administrative add"
    );
    let old = desk.old.clone();
    assert_eq!(desk.records_of(&old), 0, "no record");
    assert_eq!(desk.held(), held, "no identity listed beyond those");
    desk.backtab();
    assert_eq!(desk.window().get_focus_id(), "own-key-replace");

    desk.focus_title();
    desk.confirm_replace();
    desk.until_refused(&refused_line("Added 0", false));

    assert!(desk.window().invoke_handle_back(), "Back taken");
    desk.until("Your identities again", |d| {
        d.window().get_cards_page() == CardsPage::Identities
    });
    desk.window().invoke_id_list_chosen(1);
    desk.until("the page again", |d| {
        d.window().get_cards_page() == CardsPage::OwnCard && d.shows(text(UiText::KeyReplace))
    });
    assert_eq!(desk.window().get_own_key_refused().as_str(), "", "not kept");
    assert!(desk.app.close(Duration::from_secs(10)));
}

impl Desk {
    /// Your card from the app's menu: the first identity's own card page,
    /// no page of Your identities over it, its block offering Replace.
    fn your_card(&mut self) {
        self.press(text(UiText::AppOptions));
        self.until("the app's menu", |d| d.shows(text(UiText::OwnCardTitle)));
        self.press(text(UiText::OwnCardTitle));
        self.until("Your card, its block", |d| {
            d.window().get_cards_page() == CardsPage::OwnCard && d.shows(text(UiText::KeyReplace))
        });
    }

    /// How many lines this desk logged as `class`.
    fn logged_times(class: &str) -> usize {
        lines().iter().filter(|l| *l == class).count()
    }
}

/// Identity-key §5.4 ("Refused before step 1": nothing is stored, so a
/// reopened page does not show it) and acceptance 44's last bullet, on
/// the page Your card opens with one identity held, its key missing and
/// the store degraded: Replace confirmed there is refused, the line shown
/// and focused; Back, then Your card again -- no line. Refused again
/// while the person is on Chats (a press sent by the test's seam), Your
/// card opened afterwards shows no line either. Mutations: ui-model's
/// `shown_page` taking the front's card as shown with no page open -- the
/// line drawn on Your card opened again; ui-slint's `tell_own_card` not
/// telling the page -- no line drawn on Your card at all.
#[test]
fn a_refusal_on_your_card_is_gone_when_your_card_opens_again() {
    use interweave_human_app_core::IdentityAct;
    let mut desk = first_alone_over(StoreOptions { max_pages: Some(1) });
    desk.your_card();
    desk.until("the store degraded", |_| logged("session storage degraded"));
    desk.confirm_replace();
    desk.until_refused(&refused_line(FIRST_NAME, false));
    let refused = "identity: replace refused, nothing changed";
    assert_eq!(Desk::logged_times(refused), 1);

    assert!(desk.window().invoke_handle_back(), "Back taken");
    desk.until("Your card left", |d| {
        d.window().get_cards_page() != CardsPage::OwnCard
    });
    desk.your_card();
    desk.turn();
    assert_eq!(
        desk.window().get_own_key_refused().as_str(),
        "",
        "not on Your card opened again"
    );

    // Refused while Your card is not open.
    assert!(desk.window().invoke_handle_back(), "Back taken");
    desk.until("Your card left", |d| {
        d.window().get_cards_page() != CardsPage::OwnCard
    });
    desk.app
        .side_mut()
        .send_change_for_test(IdentityAct::Replace {
            identity: human(),
            told: 0,
        });
    desk.turn();
    desk.until("refused again", |_| Desk::logged_times(refused) == 2);
    desk.your_card();
    desk.turn();
    assert_eq!(
        desk.window().get_own_key_refused().as_str(),
        "",
        "none kept for Your card closed"
    );
    assert!(desk.app.close(Duration::from_secs(10)));
}

/// Acceptance 44's second run: the `replaces` records cannot be read (the
/// table hidden by a second connection), and Replace confirmed shows the
/// Replace form, focused, Replace still offered, nothing minted. A press
/// that reaches the client by no page -- sent to it directly by the
/// test's seam -- is answered the same way, never with silence: Replace
/// in its Replace form, Finish replacing in its Finish replacing form.
/// Mutations: `ReplaceRefused` told without its action -- the Finish
/// replacing form never shows; ui-model's refusal answered only for a
/// press it asked -- the direct press shows nothing.
#[test]
fn a_refusal_with_unreadable_records_answers_every_press() {
    use interweave_human_app_core::IdentityAct;
    let mut desk = Desk::open();
    desk.old_page();
    let keys = key_files(&desk.device);
    let hide = |desk: &Desk, sql: &str| {
        desk.device
            .sql()
            .execute_batch(sql)
            .expect("the table renamed");
    };
    hide(&desk, "ALTER TABLE replaces RENAME TO replaces_hidden;");
    desk.confirm_replace();
    desk.until_refused(&refused_line("Added 0", false));
    assert!(
        desk.shows(text(UiText::KeyReplace)),
        "Replace still offered"
    );
    assert_eq!(key_files(&desk.device), keys, "no key file");

    let old = desk.old.clone();
    desk.focus_title();
    desk.app
        .side_mut()
        .send_change_for_test(IdentityAct::FinishReplacing {
            identity: old.clone(),
            told: None,
        });
    desk.turn();
    desk.until_refused(&refused_line("Added 0", true));
    assert!(logged(
        "identity: finish replacing refused, nothing changed"
    ));
    desk.focus_title();
    desk.app
        .side_mut()
        .send_change_for_test(IdentityAct::Replace {
            identity: old,
            told: 0,
        });
    desk.turn();
    desk.until_refused(&refused_line("Added 0", false));
    hide(&desk, "ALTER TABLE replaces_hidden RENAME TO replaces;");
    assert_eq!(key_files(&desk.device), keys, "no key file");
    assert_eq!(
        desk.device.log.count(|s| matches!(s, Step::Added { .. })),
        0
    );
    assert!(desk.app.close(Duration::from_secs(10)));
}

/// Acceptance 44's third run, with another identity's replacement held
/// in its add (the seam starts it while the dialog is open): the old
/// identity's block offers no action while it runs, the dialog's Replace
/// is refused, and `KeyReplaceRefused` is the block's last line, focused;
/// Shift+Tab from it reaches the page's control before the block, never
/// `KeyNoNewKey` or another line of the block. Nothing is written for the
/// old identity. (The line as a Tab stop of its own is ui-slint's mutation,
/// `a_refusal_with_no_action_drawn_is_the_last_line`.)
#[test]
fn a_refusal_while_another_replacement_runs_is_the_blocks_last_line() {
    use interweave_human_app_core::IdentityAct;
    let device = Device::new(2);
    let old = device.added(0);
    let other = device.added(1);
    std::fs::remove_file(identity_key::key_path(&device.paths, &old)).expect("the key gone");
    device.script(|s| {
        s.trust = Some(std::collections::BTreeMap::new());
        s.adds.push_back(changes::Reply::Holds);
    });
    let roster = device.roster(Some(human()));
    let mut desk = Desk::over(device, roster, old.clone(), 3);
    desk.old_page();
    desk.press(text(UiText::KeyReplace));
    desk.until("the dialog", |d| d.window().get_id_replace().open);
    desk.app
        .side_mut()
        .send_change_for_test(IdentityAct::Replace {
            identity: other,
            told: 0,
        });
    desk.turn();
    desk.until("the other replacement runs", |d| {
        logged("identity: replace running") && !d.shows(text(UiText::KeyReplace))
    });
    let held = desk.held();
    desk.press(text(UiText::KeyReplaceConfirm));
    desk.until_refused(&refused_line("Added 0", false));
    assert!(!desk.shows(text(UiText::KeyReplace)), "no action offered");
    assert_eq!(desk.window().get_own_key_progress().as_str(), "");
    assert_eq!(desk.records_of(&old), 0, "nothing for the old identity");
    assert_eq!(desk.held(), held);
    desk.backtab();
    let before = desk.window().get_focus_id().to_string();
    assert!(
        !before.is_empty() && !before.starts_with("own-key"),
        "the page's control before the block: {before:?}"
    );
    assert!(desk.app.close(Duration::from_secs(10)));
}

/// The page shows `KeyNoNewKey`, then `KeyReplaceNeedsName`, and no
/// Replace (identity-key §5.1, a card with no name).
fn reads_needs_name(desk: &Desk) -> bool {
    desk.window().get_cards_page() == CardsPage::OwnCard
        && desk.shows(text(UiText::KeyNoNewKey))
        && desk.shows(text(UiText::KeyReplaceNeedsName))
        && !desk.shows(text(UiText::KeyReplace))
}

/// The page shows Replace in the line's place, and no line.
fn reads_replace(desk: &Desk) -> bool {
    desk.window().get_cards_page() == CardsPage::OwnCard
        && desk.shows(text(UiText::KeyReplace))
        && !desk.shows(text(UiText::KeyReplaceNeedsName))
}

/// `given` saved on the page drawn, as the person's Save does: the page
/// closes (cards §5.2), the held row names the card.
fn save_name(desk: &mut Desk, endpoint: &EndpointId, given: &str) {
    desk.window().set_own_given(given.into());
    desk.window().invoke_own_card_save();
    let endpoint = endpoint.clone();
    desk.until("the Save written, the page closed", |d| {
        d.window().get_cards_page() != CardsPage::OwnCard
            && d.app.side().model().identities().held().iter().any(|h| {
                h.key.as_str() == endpoint.as_str() && h.card_name.as_deref() == Some(given)
            })
    });
}

/// Your card, from the app's menu.
fn open_your_card(desk: &mut Desk) {
    desk.press(text(UiText::AppOptions));
    desk.until("the app's menu", |d| d.shows(text(UiText::OwnCardTitle)));
    desk.press(text(UiText::OwnCardTitle));
}

/// Identity-key §5.1 and acceptance 21 (j258), through the window: an
/// added identity whose card was never written (its row deleted here, as
/// a refused card write leaves it) and whose key file is gone shows
/// `KeyNoNewKey`, then `KeyReplaceNeedsName`, and no Replace; a Save of a
/// name closes the page, and the page opened again shows Replace in the
/// line's place. Mutation (as run): `set_own_key_needs_name` not called
/// in ui-slint's `render_replace_block` -- the first wait runs out.
#[test]
fn an_added_identity_with_no_card_reads_needs_name_until_a_name_is_saved() {
    let device = Device::new(1);
    let old = device.added(0);
    std::fs::remove_file(identity_key::key_path(&device.paths, &old)).expect("the key gone");
    device
        .sql()
        .execute(
            "DELETE FROM own_cards WHERE endpoint_id = ?1",
            [old.as_str()],
        )
        .expect("no card");
    device.script(|s| s.trust = Some(std::collections::BTreeMap::new()));
    let roster = device.roster(Some(human()));
    let mut desk = Desk::over(device, roster, old.clone(), 2);
    let open_row = |desk: &mut Desk| {
        desk.window().invoke_id_your_identities();
        desk.until("Your identities", |d| {
            d.window().get_cards_page() == CardsPage::Identities
        });
        desk.window().invoke_id_list_chosen(1);
    };
    open_row(&mut desk);
    desk.until("the added identity's page, the line", reads_needs_name);
    save_name(&mut desk, &old, "Grace");
    open_row(&mut desk);
    desk.until("the page again, Replace", reads_replace);
    assert!(desk.app.close(Duration::from_secs(10)));
}

/// Identity-key §5.1 and acceptance 21 (Q10, j258), through the window:
/// the first identity held alone, its card never saved and its key file
/// absent, on the page Your card opens shows `KeyNoNewKey`, then
/// `KeyReplaceNeedsName`, and no Replace; a Save of a name closes the
/// page, and Your card opened again shows Replace. The desktop's root
/// always says it replaces the first identity (`App::new`), so a client
/// that does not is not built here: ui-model's and ui-slint's tests and
/// android-platform's `ViewSide` test hold that case. Mutation (as run):
/// `set_own_key_needs_name` not called in ui-slint's
/// `render_replace_block` -- the first wait runs out.
#[test]
fn the_first_identity_never_saved_reads_needs_name_until_a_name_is_saved() {
    let device = Device::new(0);
    device.script(|s| {
        s.trust = Some(BTreeMap::new());
        let mut first = view(&human());
        first.default = true;
        s.listed = vec![first];
    });
    let roster = device
        .roster_with(
            device.open(StoreOptions::default()),
            Some(human()),
            Arc::new(identity_key::FilesystemCustody),
        )
        .cleaning()
        .replacing_first();
    let mut desk = Desk::over(device, roster, human(), 1);
    open_your_card(&mut desk);
    desk.until("Your card, the line", reads_needs_name);
    save_name(&mut desk, &human(), FIRST_NAME);
    open_your_card(&mut desk);
    desk.until("Your card again, Replace", reads_replace);
    assert!(desk.app.close(Duration::from_secs(10)));
}
