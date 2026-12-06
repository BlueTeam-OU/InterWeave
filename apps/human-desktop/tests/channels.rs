// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The window carries Join and Leave of a channel, headless
//! (design/2026-12-03-channel-join-leave.md §5 to §8, acceptance 2, 8 and
//! 9b's window halves; `architecture/clients/human/STATE.md`, "An
//! identity's joined channels"): the person's presses on the Join page,
//! a conversation's overflow and the Leave dialog, by accessible name in
//! the headless view, cross the model side and the real facade thread to
//! the roster, and what it tells lands on the page, the list, the
//! conversation and the snackbar; what the window logs of them is a
//! class, never a channel's id.
//!
//! Over app-core's scripted device (its `tests/changes`, whose sessions
//! log every join and leave and can refuse one): the fake network for the
//! sessions, a real store on disk and a real `endpoint-keys/` under a
//! private directory; the real facade thread, its store faults laid as
//! app-core's test hooks lay them.
//!
//! What this does NOT prove: a real daemon's subscription table, a real
//! window, a screen reader (the desktop e2e's `channels.rs` and the
//! design's `TalkBack` rows).
//!
//! Every key here is TEST-ONLY (generated into a temporary directory).

#![cfg(unix)]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

#[path = "../../../crates/human/app-core/tests/changes/mod.rs"]
mod changes;
mod common;

use std::cell::RefCell;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use changes::{Device, human};
use interweave_human_app_core::test_hooks::{Fault, StoreFaults};
use interweave_human_app_core::{CHANGE_QUEUE_WAIT_MS, Opener};
use interweave_human_desktop::app::{App, SlintSurface};
use interweave_human_desktop::facade_thread::FacadeThread;
use interweave_human_store::StoreOptions;
use interweave_human_ui_model::{
    ConversationKey, RuntimeHost, UiText, drawn_channel, placeholder_en,
};
use interweave_human_ui_slint::View;
use interweave_transport_api::{ChannelId, EndpointId};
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

fn text(t: UiText) -> &'static str {
    placeholder_en::text(t)
}

fn ch(name: &str) -> ChannelId {
    ChannelId::parse(name).expect("valid")
}

type Window = App<SlintSurface, NoLinks>;

/// The first identity in front and `added` more, over the scripted device;
/// the store faults laid on the first identity's facade.
struct Desk {
    app: Window,
    device: Device,
    faults: Arc<StoreFaults>,
    /// How many times the facade thread asked the window for a turn:
    /// the only thing that wakes a quiet window.
    wakes: Arc<AtomicUsize>,
}

impl Desk {
    /// `prepare` writes to the store before the roster opens it.
    fn open(added: usize, prepare: impl FnOnce(&Device)) -> Self {
        let device = Device::new(added);
        prepare(&device);
        let mut roster = device.roster(Some(human()));
        let faults = Arc::new(StoreFaults::default());
        roster
            .side_mut(&human())
            .expect("held")
            .lay_store_faults(Arc::clone(&faults));
        LINES.with(|lines| lines.borrow_mut().clear());
        let wakes = Arc::new(AtomicUsize::new(0));
        let woken = Arc::clone(&wakes);
        let thread = FacadeThread::spawn(
            move || Ok(roster),
            || Ok(true),
            Arc::new(move || {
                woken.fetch_add(1, Ordering::SeqCst);
            }),
            |_| {},
        )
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
        let mut desk = Self {
            app,
            device,
            faults,
            wakes,
        };
        let held = added + 1;
        desk.until("every identity leased and its channels told", |d| {
            d.device.node.open_sessions() == held
                && (held == 1 || d.app.side().model().identities().held().len() == held)
                && d.app
                    .side()
                    .model()
                    .channel_standing(&ch("probe"))
                    .is_some()
        });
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
                    "focus {:?}, page {:?}, rows {:?}, log {:?}",
                    self.window().get_focus_id(),
                    self.window().get_join_page(),
                    self.rows(),
                    lines()
                )
            });
            self.turn();
            std::thread::sleep(Duration::from_millis(10));
        }
        self.turn();
    }

    fn labelled(&self, label: &str) -> Vec<i_slint_backend_testing::ElementHandle> {
        i_slint_backend_testing::ElementHandle::find_by_accessible_label(self.window(), label)
            .collect()
    }

    fn press(&mut self, label: &str) {
        let found = self.labelled(label);
        assert!(!found.is_empty(), "a control named {label:?}");
        found[found.len() - 1].invoke_accessible_default_action();
        self.turn();
    }

    /// The Chats rows' titles, in order.
    fn rows(&self) -> Vec<String> {
        let rows = self.window().get_conversations();
        (0..rows.row_count())
            .filter_map(|i| rows.row_data(i))
            .filter(|r| !r.leaving)
            .map(|r| r.title.to_string())
            .collect()
    }

    /// The Join page opened from the Chats menu, `typed` in its field and
    /// Join pressed.
    fn join(&mut self, typed: &str) {
        self.press(text(UiText::AppOptions));
        self.press(text(UiText::JoinChannelTitle));
        self.until("the Join page", |d| d.window().get_join_page().open);
        self.window().set_join_field(typed.into());
        self.window().invoke_join_edited(typed.into());
        self.window().invoke_join_pressed();
        self.turn();
    }

    fn front(&self) -> Option<EndpointId> {
        self.app.side().front().cloned()
    }

    /// The conversation of `channel` opened, as a pick from the list.
    fn open_channel(&mut self, channel: &ChannelId) {
        self.app
            .side()
            .surface()
            .0
            .select(ConversationKey::Channel(channel.clone()));
        let header = format!("#{}", channel.as_str());
        self.until("the conversation open", |d| {
            d.window().get_header_title().as_str().contains(&header)
        });
    }

    /// The open channel's Leave dialog, its counts read.
    fn open_leave(&mut self) {
        self.window().invoke_open_overflow_menu();
        self.turn();
        self.press(text(UiText::LeaveChannel));
        self.until("the Leave dialog, its counts read", |d| {
            d.window().get_leave_dialog().open
        });
    }

    /// The channel snackbar's text, empty while none shows.
    fn snack(&self) -> String {
        if self.window().get_chan_snack_shown() {
            self.window().get_chan_snack_text().to_string()
        } else {
            String::new()
        }
    }

    /// The identity's stored joins, by name.
    fn joined(&self, identity: &EndpointId) -> Vec<String> {
        self.device
            .joined(identity)
            .iter()
            .map(|c| c.as_str().to_owned())
            .collect()
    }

    /// The joins and leaves sessions leasing `identity` asked, by name.
    fn asked(&self, identity: &EndpointId) -> (Vec<String>, Vec<String>) {
        let named = |v: &Vec<(EndpointId, ChannelId)>| {
            v.iter()
                .filter(|(e, _)| e == identity)
                .map(|(_, c)| c.as_str().to_owned())
                .collect::<Vec<_>>()
        };
        self.device
            .log
            .with(|s| (named(&s.joins), named(&s.leaves)))
    }

    fn close(mut self) {
        assert!(self.app.close(Duration::from_secs(10)));
    }
}

/// What the window logs of a channel is a class, never its id
/// (`human-client-ui.md` §13's content-free log, as `log_lines.rs` holds
/// the other lines: the desktop e2e's `content_free_logs.rs` counts a
/// body and a card's fields as content, and this window logs no id of
/// any kind).
fn no_line_names(channels: &[&str]) {
    for line in lines() {
        for channel in channels {
            assert!(!line.contains(channel), "{line:?} names {channel}");
        }
    }
}

/// Acceptance 2's window half (STATE.md: "A Join ... acts as the identity
/// in front"): with B in front, a Join through the page commits B's stored
/// join and B's session joins the channel; A, behind, has no stored join
/// of it, its session joined nothing of it, and its Chats does not list
/// it. Mutation: the model side carrying a Join out as the first identity
/// -- A's session joins it.
#[test]
fn a_join_under_the_identity_behind_is_never_made() {
    let mut desk = Desk::open(1, |_| {});
    let b = desk.device.added(0);
    assert!(desk.app.switch(&b), "switched");
    desk.until("B in front", |d| d.front().as_ref() == Some(&b));
    desk.join("#jointest.one");
    desk.until("joined", |d| {
        !d.window().get_join_page().open
            && d.snack() == format!("Joined {}", drawn_channel(&ch("jointest.one")))
    });
    assert_eq!(desk.joined(&b), ["jointest.one"]);
    assert!(desk.asked(&b).0.contains(&"jointest.one".to_owned()));
    assert!(desk.joined(&human()).is_empty(), "A has no stored join");
    assert!(
        !desk.asked(&human()).0.contains(&"jointest.one".to_owned()),
        "A's session joined nothing of it"
    );
    assert!(desk.rows().iter().any(|r| r.contains("#jointest.one")));
    assert!(desk.app.switch(&human()));
    desk.until("A in front", |d| d.front().as_ref() == Some(&human()));
    assert!(
        !desk.rows().iter().any(|r| r.contains("#jointest.one")),
        "not on A's Chats: {:?}",
        desk.rows()
    );
    no_line_names(&["jointest"]);
    desk.close();
}

/// Acceptance 8's window half: with the store made to refuse the stored
/// join's commit, the page shows "Not joined:", the id and `JoinFailed`,
/// Join enabled again; no stored join is written, and the client ends the
/// session's join. Mutation: the roster not told the commit's failure --
/// the page shows the channel joined.
#[test]
fn a_join_whose_commit_the_store_refuses_shows_failed_and_the_session_holds_no_join() {
    let mut desk = Desk::open(0, |_| {});
    desk.faults.set_join_commit(Fault::Fail);
    desk.join("refusedcommit");
    desk.until("refused", |d| {
        d.window().get_join_page().reason.as_str() == text(UiText::JoinFailed)
    });
    let page = desk.window().get_join_page();
    assert!(page.open && page.join_enabled && !page.running);
    assert_eq!(page.lead.as_str(), text(UiText::JoinRefusedLead));
    assert!(desk.joined(&human()).is_empty(), "no stored join");
    desk.until("the session's join ended", |d| {
        d.asked(&human()).1.contains(&"refusedcommit".to_owned())
    });
    no_line_names(&["refusedcommit"]);
    desk.close();
}

/// Identities §4 and STATE.md: each identity lists its own stored joins,
/// before any post, and none of another's: A's Chats lists A's channel and
/// not B's, and a switch to B lists B's and not A's. Mutation: the model
/// side telling every model the first identity's joins -- B lists A's.
#[test]
fn a_switch_shows_the_other_identitys_channels_and_none_of_this_ones() {
    let mut desk = Desk::open(1, |device| {
        let store = device.open(StoreOptions::default());
        let mut as_a = store.handle_speaking_as(human());
        as_a.add_channel_join(&ch("alphaone"), 1).expect("A's row");
        let mut as_b = store.handle_speaking_as(device.added(0));
        as_b.add_channel_join(&ch("betatwo"), 1).expect("B's row");
    });
    desk.until("A's channel listed", |d| {
        d.rows().iter().any(|r| r.contains("#alphaone"))
    });
    assert!(!desk.rows().iter().any(|r| r.contains("#betatwo")));
    let b = desk.device.added(0);
    assert!(desk.app.switch(&b));
    desk.until("B's channel listed", |d| {
        d.front().as_ref() == Some(&b) && d.rows().iter().any(|r| r.contains("#betatwo"))
    });
    assert!(
        !desk.rows().iter().any(|r| r.contains("#alphaone")),
        "{:?}",
        desk.rows()
    );
    no_line_names(&["alphaone", "betatwo"]);
    desk.close();
}

/// A Leave's acts are made by the turn (the view's channel input, taken
/// there), not ahead of it, and the window pumps only when something wakes
/// it: the press's own pump must hand them to the facade thread. Driven as
/// a quiet window is: Leave channel pressed, then a pump only on the facade
/// thread's wake -- its answer with the counts opens the dialog; Leave
/// pressed, then no pump at all -- the stored join is deleted and the
/// session leaves. The other cases here pump in a loop (`Desk::until`),
/// whose next pump takes what the last one's turn left, so they cannot see
/// it. Mutation: the pump not taking the change acts after its turn --
/// no wake comes, and the Leave is never carried out.
#[test]
fn a_leave_pressed_reaches_the_facade_in_the_same_pump() {
    let news = ch("quietleave");
    let mut desk = Desk::open(0, |device| {
        device
            .open(StoreOptions::default())
            .add_channel_join(&news, 1)
            .expect("a row");
    });
    desk.until("listed", |d| {
        d.rows().iter().any(|r| r.contains("#quietleave"))
    });
    desk.open_channel(&news);
    desk.window().invoke_open_overflow_menu();
    desk.turn();

    // Leave channel, one pump; then pumps only as the facade wakes it.
    let mut seen = desk.wakes.load(Ordering::SeqCst);
    desk.press(text(UiText::LeaveChannel));
    let wait = common::Wait::on("the Leave dialog opened by the facade's wake alone");
    while !desk.window().get_leave_dialog().open {
        wait.check_showing(|| format!("wakes {seen}, log {:?}", lines()));
        let now = desk.wakes.load(Ordering::SeqCst);
        if now > seen {
            seen = now;
            desk.app.pump();
        } else {
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    // Leave, one pump; then none: the facade carries it out unwoken.
    desk.press(text(UiText::LeaveAction));
    let wait = common::Wait::on("the Leave carried out with no pump after the press's");
    while !(desk.joined(&human()).is_empty()
        && desk.asked(&human()).1.contains(&"quietleave".to_owned()))
    {
        wait.check_showing(|| format!("joined {:?}, log {:?}", desk.joined(&human()), lines()));
        std::thread::sleep(Duration::from_millis(10));
    }
    let left = format!("Left {}", drawn_channel(&news));
    desk.until("ConfirmLeft", |d| d.snack() == left);
    no_line_names(&["quietleave"]);
    desk.close();
}

/// Design §7.2 and acceptance 9b: a command held ahead of Leave's delete on
/// the facade's queue past `CHANGE_QUEUE_WAIT_MS` from the press -- the
/// own-card read every facade turn makes, held -- makes the Leave delete
/// nothing: `LeaveFailed` with Try again, the stored join still there, the
/// composer still shown, focus on the overflow button (F13). Try again,
/// nothing held, leaves: `ConfirmLeft`, the stored join gone, the left
/// line with Join again focused (F7, F10). About seven seconds of real
/// time. Mutation: the window not stamping the press's moment on the act
/// -- the Leave runs and ends done.
#[test]
fn a_leave_held_on_the_queue_past_five_seconds_ends_failed_and_changed_nothing() {
    let news = ch("heldleave");
    let mut desk = Desk::open(0, |device| {
        device
            .open(StoreOptions::default())
            .add_channel_join(&news, 1)
            .expect("a row");
    });
    desk.until("listed", |d| {
        d.rows().iter().any(|r| r.contains("#heldleave"))
    });
    desk.open_channel(&news);
    desk.open_leave();
    assert_eq!(desk.window().get_focus_id(), "leave-cancel", "F6");
    desk.faults.set_cards_read(Fault::Hold);
    // The facade's next turn takes the held read and holds its thread.
    for _ in 0..30 {
        desk.turn();
        std::thread::sleep(Duration::from_millis(10));
    }
    desk.press(text(UiText::LeaveAction));
    let pressed = std::time::Instant::now();
    while pressed.elapsed() < Duration::from_millis(CHANGE_QUEUE_WAIT_MS + 1_000) {
        desk.turn();
        std::thread::sleep(Duration::from_millis(50));
    }
    desk.faults.set_cards_read(Fault::Pass);
    let failed = format!(
        "Could not leave {}. Nothing was changed.",
        drawn_channel(&news)
    );
    desk.until("LeaveFailed", |d| d.snack() == failed);
    assert!(!desk.window().get_leave_dialog().open, "the dialog closed");
    assert_eq!(desk.joined(&human()), ["heldleave"], "nothing changed");
    assert!(desk.window().get_composer_enabled(), "the composer stays");
    assert_eq!(
        desk.window().get_chan_snack_action().as_str(),
        text(UiText::TryAgain)
    );
    desk.until("F13", |d| d.window().get_focus_id() == "more-options");

    let id = desk.window().get_chan_snack_id();
    desk.window().invoke_chan_snack_pressed(id);
    let left = format!("Left {}", drawn_channel(&news));
    desk.until("ConfirmLeft", |d| d.snack() == left);
    assert!(desk.joined(&human()).is_empty(), "the stored join gone");
    assert_eq!(
        desk.window().get_chan_line().said.as_str(),
        text(UiText::ChannelLeftLine)
    );
    desk.until("F10", |d| {
        d.window().get_focus_id() == "channel-line-button"
    });
    no_line_names(&["heldleave"]);
    desk.close();
}
