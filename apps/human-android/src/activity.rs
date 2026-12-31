// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The Activity's side: the views on the platform's `NativeActivity`,
//! attached to the network service's session through the hub. The
//! session is the Service's: an Activity destroyed or rotated detaches,
//! and the next one attaches and lists the store again.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, LazyLock, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use interweave_human_android_platform::start_rules::StartRules;
use interweave_human_android_platform::{ServiceHost, ViewLink, ViewSide, onboarding};
use interweave_human_app_core::{ModelSide, Opener, Problem, Surface};
use interweave_human_ui_model::{
    AddIntent, IdentityIntent, RuntimeHost, UiModel, ViewEvent, WindowEvent,
};
use interweave_human_ui_slint::{
    ActivityEvent, AndroidApp, ClipMark, PeerIdClipboard, PhotoPick, PhotoRequest, ShowOpen,
    TouchSettings, View, after, defer, init_android, invoke_on_window,
};
use interweave_transport_api::EndpointId;

use crate::jni::{PROFILE, log};

/// The view, shared by every model side the Activity makes: one per
/// attach and one per change of the service's running state
/// (android-platform's `ViewSide`), since a service that starts again
/// starts its store from new.
/// The flag: a fresh model reads it, and has not yet been told what the
/// view reported to the last one.
struct AndroidSurface(Rc<RefCell<View>>, bool);

impl Surface for AndroidSurface {
    fn render(&mut self, model: &UiModel) {
        self.0.borrow_mut().render(model);
    }

    fn take_events(&mut self, model: &UiModel) -> Vec<ViewEvent> {
        self.0.borrow_mut().take_events(model)
    }

    // The open conversation's window, the avatars in view and the
    // Contacts list's Try again, as on the desktop: without them a
    // windowed start opens no conversation and reads no page.
    fn take_window(&mut self) -> Vec<WindowEvent> {
        let mut view = self.0.borrow_mut();
        if std::mem::take(&mut self.1) {
            view.forget_window_reports();
        }
        view.take_window_events()
    }

    // The view outlives each model the Activity makes over it: the open
    // conversation and the avatars in view are reported to the new one,
    // or it pages nothing and drops the conversation's arrivals. Marked
    // here and forgotten at the next take, which holds the view already:
    // a model is made wherever a message is applied, and the view is not
    // borrowed for it.
    fn model_made(&mut self) {
        self.1 = true;
    }

    // The switch, the switcher's rows, the switch's snackbar and an
    // identity's Try again, as the desktop's window reports them: the
    // model side takes them before its turn (android-platform's
    // `ViewSide::take_identity_acts`).
    fn take_identity_intents(&mut self) -> Vec<IdentityIntent> {
        self.0.borrow_mut().take_identity_intents()
    }

    // An unsaved edit holds the switch until the person answers
    // (cards §5.2; `ModelSide::take_identity_acts`).
    fn unsaved_edit(&self) -> bool {
        self.0.borrow().unsaved_edit()
    }

    // The view holds the old front's open conversation, composer text and
    // pages, which the next render would otherwise draw over the new
    // front's model; what closing those pages tells the old front's model
    // goes back to it, as on the desktop.
    fn front_changed(
        &mut self,
        _old: &EndpointId,
        _new: &EndpointId,
        left: &UiModel,
    ) -> Vec<ViewEvent> {
        self.0.borrow_mut().front_changed(left)
    }

    fn show_chats(&mut self) {
        self.0.borrow().show_chats();
    }

    // A notification of the identity in front: its Chats; a page closes,
    // and a conversation beside the list stays
    // (`ModelSide::open_notification`).
    fn show_front_chats(&mut self) {
        self.0.borrow().show_front_chats();
    }

    // The add form's presses, which the model side turns into the acts
    // of the roster's add (`ViewSide::take_add_acts`).
    fn take_add_intents(&mut self) -> Vec<AddIntent> {
        self.0.borrow_mut().take_add_intents()
    }

    // The page of an identity behind the front, drawn from its own model
    // and carried out as it (`ViewSide::page_turn`).
    fn render_page(&mut self, model: &UiModel) {
        self.0.borrow_mut().render_page(model);
    }

    fn take_page_events(&mut self, model: &UiModel) -> Vec<ViewEvent> {
        self.0.borrow_mut().take_page_events(model)
    }
}

/// The person's ask for network access, raised on the window's thread
/// and taken by the Activity's Kotlin thread (`Native.waitNetworkAsk`),
/// which shows the platform's prompt or the app's settings. Asks made
/// before one is taken count as one.
pub(crate) struct Ask {
    asked: Mutex<bool>,
    changed: Condvar,
}

impl Ask {
    const fn new() -> Self {
        Self {
            asked: Mutex::new(false),
            changed: Condvar::new(),
        }
    }

    fn raise(&self) {
        *self.asked.lock().unwrap_or_else(PoisonError::into_inner) = true;
        self.changed.notify_all();
    }

    /// Wait at most `timeout` for an ask, and take it: true when there
    /// was one.
    pub(crate) fn wait(&self, timeout: Duration) -> bool {
        let asked = self.asked.lock().unwrap_or_else(PoisonError::into_inner);
        let (mut asked, _) = self
            .changed
            .wait_timeout_while(asked, timeout, |asked| !*asked)
            .unwrap_or_else(PoisonError::into_inner);
        std::mem::take(&mut *asked)
    }
}

pub(crate) static NETWORK_ASK: Ask = Ask::new();

/// A swipe armed: the Activity plays the platform's haptic tick, on its
/// own thread's wait (`Native.waitHaptic`), so nothing here calls into
/// the JVM.
pub(crate) static HAPTIC: Ask = Ask::new();

/// Back reached a screen with no way back: the Activity finishes, as the
/// platform would (`Native.waitLeave`).
pub(crate) static LEAVE: Ask = Ask::new();

thread_local! {
    // The window, for Back, whether the chats or the identity screens
    // show.
    static VIEW: RefCell<Option<Rc<RefCell<View>>>> = const { RefCell::new(None) };
    // Whether Show my address is open on this window, read without
    // borrowing the view, which may be borrowed when a frame's off runs.
    static SHOW_OPEN: RefCell<Option<ShowOpen>> = const { RefCell::new(None) };
}

/// Whether Show my address is open on this Activity's window, its
/// addresses perhaps drawn: `onboard::secure_off` then leaves
/// `FLAG_SECURE` on. Android-only wiring with no automated test of its
/// own: `ShowOpen` is ui-slint's (`the_open_state_follows_openings_and_closings`),
/// the decision `ready_check::secure_may_clear`'s, and no device case
/// ends a K1 over an open Show, which needs a restore (#619 F1).
pub(crate) fn show_open() -> bool {
    SHOW_OPEN.with(|slot| slot.borrow().as_ref().is_some_and(ShowOpen::get))
}

/// `Native.back`: the platform's Back, given to the window; when no screen
/// takes it, the Activity is asked to finish.
pub(crate) fn back() {
    invoke_on_window(|| {
        let handled = VIEW.with(|view| {
            view.borrow()
                .as_ref()
                .and_then(|view| view.try_borrow().ok().map(|view| view.back()))
        });
        match handled {
            Some(true) => defer(turn),
            Some(false) => LEAVE.raise(),
            // The view is busy: try again once it is free.
            None => defer(back),
        }
    });
}

/// Whether the phone has a camera (`Native.cameraAvailable`), read before
/// the window exists.
static CAMERA_PRESENT: AtomicBool = AtomicBool::new(false);

/// `Native.cameraAvailable`: Scan a code is offered only with a camera.
pub(crate) fn camera_available(present: bool) {
    CAMERA_PRESENT.store(present, Ordering::SeqCst);
    with_view(move |view| view.offer_scans(present, false, false));
}

/// The time the viewfinder last drew a frame: frames are drawn at most
/// every [`PREVIEW_EVERY`], and every one is read for a code.
static PREVIEWED: Mutex<Option<Instant>> = Mutex::new(None);
const PREVIEW_EVERY: Duration = Duration::from_millis(100);

/// `Native.cameraFrame`, on the camera's own thread: the frame is read for
/// a code there, off the window's thread, and drawn there at most every
/// [`PREVIEW_EVERY`].
pub(crate) fn camera_frame(width: usize, height: usize, stride: usize, plane: &[u8]) {
    let Some(len) = width.checked_mul(height) else {
        return;
    };
    if width == 0 || height == 0 || stride < width {
        return;
    }
    let Some(needed) = stride
        .checked_mul(height - 1)
        .and_then(|n| n.checked_add(width))
    else {
        return;
    };
    if plane.len() < needed {
        return;
    }
    let mut luma = Vec::with_capacity(len);
    for row in 0..height {
        let start = row * stride;
        luma.extend_from_slice(&plane[start..start + width]);
    }
    let text = match interweave_human_ui_slint::code::read_luma(width, height, &luma) {
        interweave_human_ui_slint::code::CodeRead::Text(text) => Some(text),
        interweave_human_ui_slint::code::CodeRead::NoCode => None,
    };
    let draw = {
        let mut last = PREVIEWED.lock().unwrap_or_else(PoisonError::into_inner);
        let now = Instant::now();
        let due = last.is_none_or(|t| now.duration_since(t) >= PREVIEW_EVERY);
        if due {
            *last = Some(now);
        }
        due
    };
    if !draw && text.is_none() {
        return;
    }
    // Assumed, not read: a back camera whose sensor sits a quarter turn
    // clockwise from the phone's portrait, as the Pixel 9a's does, so its
    // landscape frames are turned for the drawing. A sensor mounted the
    // other way, or a front camera, draws upside down or mirrored until
    // the sensor's orientation is passed with the frame (#418 F4).
    // Reading needs no turn.
    let (luma_drawn, dw, dh) = if draw && width > height {
        (
            interweave_human_ui_slint::code::turned_clockwise(&luma, width, height),
            height,
            width,
        )
    } else {
        (luma, width, height)
    };
    let (w, h) = (
        u32::try_from(dw).unwrap_or(0),
        u32::try_from(dh).unwrap_or(0),
    );
    with_view(move |view| {
        if draw {
            view.camera_frame(w, h, &luma_drawn);
        }
        if let Some(text) = &text {
            view.camera_read(text);
        }
    });
}

/// `Native.cameraDenied`: the CAMERA permission refused at Scan a code.
pub(crate) fn camera_denied(for_good: bool) {
    with_view(move |view| view.camera_denied(for_good));
}

/// `Native.photoPicked`: what the photo picker came to for `request` --
/// the image's bytes, empty when they could not be read, or `None` when
/// nothing was chosen. The view takes it only as the answer to its latest
/// request.
pub(crate) fn photo_picked(request: u64, chosen: Option<Vec<u8>>) {
    // Handed over once: `with_view` may run its task again on a retry.
    let chosen = Mutex::new(Some(chosen));
    with_view(move |view| {
        if let Some(chosen) = chosen.lock().ok().and_then(|mut c| c.take()) {
            view.photo_picked(PhotoRequest(request), chosen);
        }
    });
}

/// `Native.photoRead`: the chosen file for `request`, read within what
/// the open left of the pick's deadline (`left`) unless a newer pick, the
/// editor's close or the Activity's end gives it up first (j68 P3-1;
/// #483 F4: one deadline for the open and the read).
pub(crate) fn photo_read(request: u64, fd: std::os::fd::OwnedFd, left: Duration) {
    let deadline = Instant::now() + left.min(crate::photo_import::PHOTO_DEADLINE);
    match PHOTO_IMPORTS.read(request, fd, deadline) {
        crate::photo_import::Read::Bytes(bytes) => photo_picked(request, Some(bytes)),
        crate::photo_import::Read::Unusable => photo_picked(request, Some(Vec::new())),
        crate::photo_import::Read::NotWanted => {}
    }
}

/// The own card editor's picks: the latest the only one read.
static PHOTO_IMPORTS: std::sync::LazyLock<crate::photo_import::Imports> =
    std::sync::LazyLock::new(crate::photo_import::Imports::new);

/// `Native.cameraClosed`: the camera stopped under the scan.
pub(crate) fn camera_closed() {
    with_view(|view| view.camera_closed());
}

/// The identity screens' copy on its way to the Kotlin side
/// (`Native.peerIdClip`).
pub(crate) static CLIP: crate::clip_slot::ClipSlot = crate::clip_slot::ClipSlot::new();

/// The app's own copy of an identity screen's `PeerId` (identity note
/// sections 5 and 6): the Activity's Kotlin side puts it on the clipboard
/// with its mark in the clip's label, and clears it later only if the
/// primary clip's description still carries that label, reading no
/// content -- so the platform shows no notice that the app read the
/// clipboard. Android-only wiring with no automated test of its own: the
/// view's half is ui-slint's `tests/peer_id_copied.rs`, the marks
/// `clip_slot.rs`'s, and the platform's the Pixel 9a check of acceptance
/// 18, through the debug build's `sealAlreadyProvisioned` launch extra.
struct AndroidClipboard;

impl PeerIdClipboard for AndroidClipboard {
    fn copy(&self, peer_id: &str) -> ClipMark {
        use crate::onboard::{ASKS, ask};
        let mark = CLIP.put(peer_id);
        ASKS.push_with(ask::CLIP_COPY, mark);
        ClipMark(mark)
    }

    fn remove_if_marked(&self, mark: ClipMark) {
        use crate::onboard::{ASKS, ask};
        ASKS.push_with(ask::CLIP_REMOVE, mark.0);
    }
}

/// `Native.deviceLocked`: the Activity read `KeyguardManager.isDeviceLocked`
/// again -- at a resume, a change of the window's focus, and the unlock's
/// `ACTION_USER_PRESENT`: a removal of the app's copy waits while it is
/// locked (identity note section 6).
pub(crate) fn device_locked(locked: bool) {
    with_view(move |view| view.set_device_locked(locked));
}

/// `Native.peerIdRemovalDeferred`: the Kotlin side found the window
/// unfocused, the device locked, or no clip description from the platform
/// when the removal reached it.
pub(crate) fn peer_id_removal_deferred(mark: u64) {
    with_view(move |view| view.peer_id_removal_deferred(ClipMark(mark)));
}

/// A credential prompt was answered: the trace says where focus stands
/// once the answer has settled, after what the answer asked of the window
/// (ui-slint's trace.rs).
#[cfg(feature = "ui-trace")]
pub(crate) fn trace_focus_settled() {
    with_view(|view| view.trace_focus_settled());
}

/// The locked notice is to take focus once it shows on Chats or a
/// conversation (unlock note §11, F11 and F12): asked of the window that
/// shows, or, with none yet -- a recreation's starts before its window --
/// of the next one made.
pub(crate) fn focus_locked_notice() {
    NOTICE_FOCUS.store(true, Ordering::SeqCst);
    invoke_on_window(apply_notice_focus);
}

static NOTICE_FOCUS: AtomicBool = AtomicBool::new(false);

/// `Refused` is to take focus once it shows on Chats or a conversation:
/// Chats opened in place of a held R2, R3 or R4 whose compared start was
/// refused before the bound (identity note section 8, A compared start
/// answered before the bound). Asked as [`focus_locked_notice`] is.
pub(crate) fn focus_refused_notice() {
    REFUSED_FOCUS.store(true, Ordering::SeqCst);
    invoke_on_window(apply_notice_focus);
}

static REFUSED_FOCUS: AtomicBool = AtomicBool::new(false);

/// K1 over the window that shows, for a start the Service made that
/// answered `RecoveryRequired` (onboard.rs, `recovery_refused`); with no
/// window, nothing here: the next window's check answers recovery for the
/// K1 kept, and that window opens it (`ready_state`).
pub(crate) fn raise_recovery() {
    let Some(view) = VIEW.with(|view| view.borrow().clone()) else {
        return;
    };
    if view.try_borrow_mut().is_err() {
        defer(raise_recovery);
        return;
    }
    crate::onboard::raise_recovery(&view);
}

fn apply_notice_focus() {
    let applied = VIEW.with(|view| {
        view.borrow().as_ref().map(|view| {
            view.try_borrow().map(|view| {
                if NOTICE_FOCUS.swap(false, Ordering::SeqCst) {
                    view.focus_locked_notice();
                }
                if REFUSED_FOCUS.swap(false, Ordering::SeqCst) {
                    view.focus_refused_notice();
                }
            })
        })
    });
    match applied {
        Some(Ok(())) => defer(turn),
        Some(Err(_)) => defer(apply_notice_focus),
        None => {}
    }
}

/// `Native.settingsReturned`: back from the app's system settings.
pub(crate) fn settings_returned() {
    with_view(|view| view.settings_returned());
}

/// Run `task` on the window's view at its next turn, then a turn of the
/// root; tried again while the view is busy, dropped with no window.
fn with_view(task: impl Fn(&mut View) + Send + Sync + 'static) {
    let task: Arc<dyn Fn(&mut View) + Send + Sync> = Arc::new(task);
    invoke_on_window(move || run_on_view(&task));
}

fn run_on_view(task: &Arc<dyn Fn(&mut View) + Send + Sync>) {
    let applied = VIEW.with(|view| {
        view.borrow().as_ref().map(|view| {
            view.try_borrow_mut()
                .map(|mut view| task(&mut view))
                .is_ok()
        })
    });
    match applied {
        Some(true) => defer(turn),
        Some(false) => {
            let task = Arc::clone(task);
            defer(move || run_on_view(&task));
        }
        None => {}
    }
}

/// `Native.showSecured`: the Activity set `FLAG_SECURE` as Show asked, so
/// the window may draw its addresses.
pub(crate) fn show_secured() {
    invoke_on_window(|| {
        let applied = VIEW.with(|view| {
            view.borrow().as_ref().and_then(|view| {
                view.try_borrow_mut()
                    .ok()
                    .map(|mut view| view.show_secured())
            })
        });
        match applied {
            Some(()) => defer(turn),
            // The view is busy: try again once it is free.
            None => defer(show_secured),
        }
    });
}

/// The platform's touch values as the Activity last read them
/// (`Native.touch`): kept for a window that starts after they were read.
static TOUCH: Mutex<Option<TouchSettings>> = Mutex::new(None);

/// The Activity read its touch values again -- at its start, at a resume,
/// at a layout change: the window takes them.
pub(crate) fn touch_changed(settings: TouchSettings) {
    *TOUCH.lock().unwrap_or_else(PoisonError::into_inner) = Some(settings);
    invoke_on_window(apply_touch);
}

fn apply_touch() {
    let settings = *TOUCH.lock().unwrap_or_else(PoisonError::into_inner);
    let Some(settings) = settings else {
        return;
    };
    // The window's view, the chats attached or not: the identity screens
    // that show before them read the snackbar's time too (identity note
    // section 5).
    let applied = on_window_view(|view| view.set_touch_settings(settings));
    if !applied {
        defer(apply_touch);
    }
}

/// Run `f` on the window's view, if there is one; false, and `f` not
/// run, while the view is borrowed, for the caller to defer.
fn on_window_view(f: impl FnOnce(&View)) -> bool {
    VIEW.with(|slot| {
        let Some(view) = slot.borrow().as_ref().map(Rc::clone) else {
            return true;
        };
        let Ok(view) = view.try_borrow() else {
            return false;
        };
        f(&view);
        true
    })
}

/// The app left the foreground: the snackbar closes (swipe spec §5).
fn stopped() {
    // The identity screens' copy confirmation too, chats attached or not;
    // it never shows again on the return (identity note sections 5, 7).
    if !on_window_view(View::close_peer_id_copied) {
        defer(stopped);
        return;
    }
    let applied = ROOT.with(|root| {
        let Ok(root) = root.try_borrow() else {
            return false;
        };
        if let Some(root) = root.as_ref() {
            let view = root.view.borrow();
            view.close_snackbar();
            // Never left on screen unasked: the background, or the
            // screen locked (add-a-peer §5.4). The camera stops with the
            // Activity, so its viewfinder closes too.
            view.leave_show();
            view.camera_closed();
        }
        true
    });
    if applied {
        defer(turn);
    } else {
        defer(stopped);
    }
}

/// What the window opens outside itself: links not yet -- the platform's
/// intent is a later step, and a link pressed now is logged, never
/// followed -- and the ask for network access, which the Activity's
/// Kotlin side carries out.
struct AndroidOpener;

impl Opener for AndroidOpener {
    fn open(&mut self, _destination: &str) {
        log("a link was pressed: opening links is not built yet on Android");
    }

    fn ask_network_access(&mut self) {
        NETWORK_ASK.raise();
    }

    fn authenticate(&mut self) {
        crate::onboard::authenticate();
    }

    fn connect_settled(&mut self) {
        if let Some((dir, _)) = crate::onboard::platform()
            && let Err(why) = onboarding::set_connect_owed(&dir, PROFILE, false)
        {
            // Left set, Connect is decided again at the next start, and
            // opens only if the device still knows no one.
            log(&format!("clearing the connect-owed marker: {why:?}"));
        }
    }

    fn unlock_line_seen(&mut self, start: u64) {
        ServiceHost::global().hub().unlock_line_seen(start);
    }

    fn retry_start(&mut self) {
        crate::onboard::retry_start();
    }
}

/// The rules of a start with Connect owed (add-a-peer section 5.1;
/// android-platform's `start_rules` says them and tests them). The
/// process's, not a window's: a window the system ends and makes again
/// while the service runs is not a launch, and shows what the start
/// decided, its bound going on and what the earlier window opened still
/// counting.
static RULES: Mutex<StartRules> = Mutex::new(StartRules::new());

/// The clock of those rules, the process's as they are.
static EPOCH: LazyLock<Instant> = LazyLock::new(Instant::now);

fn rules() -> MutexGuard<'static, StartRules> {
    // Each of the rules' calls leaves them whole: nothing half-written.
    RULES.lock().unwrap_or_else(PoisonError::into_inner)
}

struct Root {
    view: Rc<RefCell<View>>,
    side: ViewSide<AndroidSurface, AndroidOpener>,
    link: ViewLink,
    /// The front's index as the trace last said it, so a line comes at
    /// the attach and at each change and not at every turn.
    #[cfg(feature = "ui-trace")]
    traced_front: Option<usize>,
}

impl Root {
    /// A window's root: Chats shows at it from here, and what is opened
    /// from it counts against an owed Connect (add-a-peer §5.1), together
    /// with what an earlier window of this start opened.
    fn new_window(view: Rc<RefCell<View>>) -> Self {
        // The line the recreation device cases read (D1, D3 and D7 of
        // device-runs/identity-recreation-cases.md): here, not in
        // `attach`, so a lost link's reattach is not counted with it.
        log("the chats attach to the window");
        rules().new_window(view.borrow().opened_from_chats());
        Self::attach(view)
    }

    fn attach(view: Rc<RefCell<View>>) -> Self {
        let link = ServiceHost::global().hub().attach(Arc::new(|| {
            invoke_on_window(turn);
        }));
        let surface = Rc::clone(&view);
        Self {
            // Each fresh model -- a service restart makes one -- asks the
            // marker again, so a Connect a start left undecided is owed to
            // the next (add-a-peer §5.1).
            side: ViewSide::new(move || {
                let mut side =
                    ModelSide::new(AndroidSurface(Rc::clone(&surface), false), AndroidOpener);
                if crate::onboard::platform()
                    .is_some_and(|(dir, _)| onboarding::connect_owed(&dir, PROFILE))
                {
                    side.connect_owed();
                }
                side
            })
            // The Service's roster is always given its add factory
            // (`service.rs`, `Roster::adding`): every model made, at an
            // attach and at each change of the running state, can add
            // and carries the pages behind the front
            // (`ViewSide::adding`), and the identity acts, which the
            // same roster carries out (`Roster::change`,
            // `ViewSide::changing`), the first identity's replacement
            // among them (`Roster::replacing_first`,
            // `ViewSide::replacing_first`).
            .adding()
            .changing()
            .replacing_first(),
            view,
            link,
            #[cfg(feature = "ui-trace")]
            traced_front: None,
        }
    }

    /// The identity in front, in the debug trace: once it is known, and
    /// again at each switch (`ViewSide::front_index`).
    #[cfg(feature = "ui-trace")]
    fn trace_front(&mut self) {
        let index = self.side.front_index();
        if index.is_some() && index != self.traced_front {
            self.traced_front = index;
            if let Some(index) = index {
                log(&interweave_human_ui_slint::front_line(index));
            }
        }
    }

    /// A later start was asked for: what is opened from Chats counts
    /// against its owed Connect from here, not from the launch (§5.1).
    fn start_asked(&mut self) {
        let opened = self.view.borrow().opened_from_chats();
        rules().count_from(opened);
    }

    /// A held C4's or R4's start that ran and ended -- on a
    /// foreground-only profile, Home let go of the service -- is over
    /// undecided: the screen goes into Chats, Connect stays owed and
    /// nothing is deferred, and the count of openings begins here, so the
    /// start made at the return is a launch, judged by the launch rule
    /// and not by this start's screen or bound (add-a-peer §5.1,
    /// Interruptions). Asked as soon as the hub's messages are applied:
    /// before a lost link's reattach makes a side that never saw the stop,
    /// and before the rules' turn, so a return's start drained in the same
    /// pump is judged as a launch from that turn.
    /// The rule is `ViewSide::start_ended`'s, host-tested there.
    fn held_ended(&mut self) {
        let Some(asked_at) = crate::onboard::held_start() else {
            return;
        };
        if self.side.start_ended(asked_at) {
            rules().count_from(self.view.borrow().opened_from_chats());
            crate::onboard::start_decided();
        }
    }

    /// A held C4's or R4's start, decided or past its bound: the screen
    /// goes (§5.1). Asked after the turn, whose reads may have decided it.
    fn held_rule(&mut self) {
        let Some(asked_at) = crate::onboard::held_start() else {
            return;
        };
        if crate::onboard::hold_bound_passed() {
            // Deferred now, so the trace says it for this start; a service
            // that has not answered makes its own model when it does, and
            // that one is deferred at once.
            self.side.side_mut().connect_defer();
            let refused = !self.side.running() && self.side.start_decided(asked_at);
            let mut carried = rules();
            carried.bound_passed(asked_at, refused);
            carried.remember(&self.side);
            drop(carried);
            crate::onboard::start_decided();
        } else if self.side.start_decided(asked_at) && !crate::onboard::flow_answers_refusal() {
            // Refused with the profile in use before the bound: the
            // screen stays, with `IdStartBusy` and Try again (identity
            // note section 6; `ViewSide::start_busy`).
            if self.side.start_busy(asked_at) {
                crate::onboard::start_busy();
            } else {
                crate::onboard::start_decided();
            }
        }
    }

    /// A notification the person opened (identities §9), applied once
    /// the model is made and the identities held are known -- an open
    /// that came earlier waits in the hub, the latest of them
    /// (`Notices::opened`) -- and the transition it began, timed. The
    /// Activity's `onNewIntent` or `onCreate` hands it over after the
    /// unlock: the lock screen's entry is handed over once the keyguard is
    /// past (the Activity's own ordering, checked on a device). An opening
    /// a stop took from under the share sheet's Share waits the same way,
    /// and one opened since replaces it (`ViewSide::open_owed`).
    fn open_notice(&mut self) {
        let hub = ServiceHost::global().hub();
        let now = u64::try_from(EPOCH.elapsed().as_millis()).unwrap_or(u64::MAX);
        if hub.notices().open_waits()
            && self.side.notice_open_ready()
            && let Some(opened) = hub.notices().take_opened()
        {
            self.side
                .open_notification(&opened, now, |crossing| hub.cross(crossing));
        } else {
            self.side.open_owed(now, |crossing| hub.cross(crossing));
        }
        if let Some(ends) = self.side.opening_turn(now) {
            after(Duration::from_millis(ends.saturating_sub(now)), turn);
        }
    }

    /// One turn: what the hub sent, applied; the person's commands, to
    /// the facade.
    fn pump(&mut self) {
        let hub = ServiceHost::global().hub();
        for message in self.link.take() {
            // A change of the service's running state starts a fresh model
            // either way (android-platform's ViewSide says why).
            if self.side.apply(message).is_err() {
                log("the message store could not be listed");
            }
        }
        // The share sheet closes at every stop, the lock's included, as
        // Cancel closes it (contact-cards design 5.3; ViewSide::take_stopped).
        if self.side.take_stopped() {
            self.view.borrow_mut().close_share_at_stop();
        }
        if let Some(problem) = self.side.take_held_refused() {
            log(&format!("the identities held were not taken: {problem:?}"));
        }
        // What an add act or a settle came to, by class, for the platform
        // log: the form and the list show what concerns them, and a
        // settle at the start, told with no form open, is seen only here.
        for class in self.side.take_add_classes() {
            log(&format!("identity add: {class}"));
        }
        // What an identity act or a contact's route act came to, and one
        // no facade took: the class alone, never the identity, its alias,
        // its card's name, a contact or a route (app-core's
        // `every_identity_told_class_names_no_id_alias_or_name`;
        // android-platform's
        // `an_own_card_save_logs_a_rename_and_a_refusal_naming_nothing` and
        // `a_contacts_route_acts_log_by_class_naming_nothing`).
        for class in self.side.take_change_classes() {
            log(&format!("identity change: {class}"));
        }
        // Before a reattach can replace the side, whose stop record it
        // reads (j280 review round 1, risk 1).
        self.held_ended();
        // The last start's answer: the store's screen in place of the
        // chats, gone once a start opened the store or the restart after a
        // discard was refused elsewhere (ADR-0060; store::follow).
        crate::store::follow(&self.view, self.side.store_answer());
        if self.link.lost() {
            // Detached by the hub: attach again, and start from a listing.
            // The same launch: a deferral the rules owe is the next
            // model's, which the fresh attach makes, and the start's bound
            // and decision go on.
            let view = Rc::clone(&self.view);
            rules().reattached();
            *self = Self::attach(view);
            defer(turn);
            return;
        }
        // The rules of a start with Connect owed, then the model's turn,
        // in that order (start_rules::StartRules::turn says why). An
        // opening the turn has yet to take is counted already, so the
        // reads it settles open nothing over it.
        let opened = self.view.borrow().opened_from_chats();
        // The person's acts on the identities before the turn, as on the
        // desktop: a switch sends the old front's acts as its own ahead of
        // its crossing, and the turn below then asks as the new front.
        let now = u64::try_from(EPOCH.elapsed().as_millis()).unwrap_or(u64::MAX);
        // A replacement's switch carried over a stop or from the window
        // before: a notification opened while it waited for the service is
        // opened first, so the switch drops it as it is carried out, rather
        // than carrying it out after the switch (contact-cards design 5.3,
        // "An opening held with the switch"; ViewSide::switch_owed).
        let switch_owed = self.side.switch_owed();
        if switch_owed {
            self.open_notice();
        }
        if self
            .side
            .take_identity_acts(now, |crossing| hub.cross(crossing))
        {
            log("a command found no running network service");
        }
        if !switch_owed {
            self.open_notice();
        }
        // What switch waits here, for a window made again (Hub::replaced_waits).
        if let Some(waits) = self.side.take_replaced_report() {
            hub.replaced_waits(waits);
        }
        #[cfg(feature = "ui-trace")]
        self.trace_front();
        // The front's commands, by name once the hub said what the facade
        // holds: before that the one model is the front's, whichever it
        // is (android-platform's `ToFacade::Command`).
        let front = self.side.side().front().cloned();
        // The list's and the form's acts, in the person's order -- the
        // list's Add just taken among them -- before the turn, whose
        // render then shows what they did to the form.
        if self.side.take_add_acts(|act| hub.add(act)) {
            log("an identity add found no running network service");
        }
        // After the form's acts, as the desktop's pump takes them: what
        // changes an identity (app-core's `IdentityAct`), stamped by the
        // hub with the press's moment. One no facade took is dropped,
        // said by class. The acts the turn itself makes (a channel's
        // Leave) the rules' turn hands over after its commands, in this
        // same turn.
        let _ = self
            .side
            .take_identity_change_acts(|act| hub.identity_act(act));
        let held = crate::onboard::held_start().is_some();
        let turned = rules().turn(
            &mut self.side,
            held,
            opened,
            now,
            |command| hub.command(front.clone(), command),
            |act| hub.identity_act(act),
        );
        // What the turn's own acts came to, said in the turn that made
        // them rather than at whatever next wakes the window.
        for class in self.side.take_change_classes() {
            log(&format!("identity change: {class}"));
        }
        // DEBUG BUILDS ONLY: where the front's Move dialog stands now, told
        // once per dialog and stage, after the turn's commands, so a race
        // armed from adb acts on what the dialog shows (android-platform's
        // race_hook; the desktop's pump does the same).
        #[cfg(feature = "dev-stand-ins")]
        if let Some((identity, moment)) = self.side.move_moment()
            && !hub.race_move(identity, moment)
        {
            log("race hook: no running network service took the Move dialog's moment");
        }
        if turned.started {
            #[cfg(feature = "ui-trace")]
            log(&interweave_human_ui_slint::start_line(
                interweave_human_ui_slint::TracedStart::Running,
            ));
        }
        if let Some(wait) = turned.wake_in_ms {
            after(Duration::from_millis(wait), turn);
        }
        for command in turned.refused {
            // Failed explicitly, so the model lets go of it and says so,
            // rather than holding it in flight with no answer (owner's
            // finding P2-2).
            log("a command found no running network service");
            self.side.refused(command);
        }
        // The page of an identity behind the front, drawn from its own
        // model; what the person did there is carried out as it.
        if self.side.page_turn(|crossing| hub.cross(crossing)) {
            log("a command found no running network service");
        }
        // After the page's turn, whose handed-back commands are classed
        // too: each class is said in the turn that made it.
        for class in self.side.take_change_classes() {
            log(&format!("identity change: {class}"));
        }
        for problem in self.side.side_mut().take_problems() {
            match problem {
                Problem::Command { why, .. } => log(&format!("a command failed: {why:?}")),
                Problem::UnreadNotListed(why) => {
                    log(&format!("unread messages could not be read again: {why:?}"));
                }
                Problem::CardsNotRead(why) => {
                    log(&format!("cards or contacts could not be read: {why:?}"));
                }
                Problem::ShareNotRecorded(why) => {
                    log(&format!(
                        "a card was accepted and its share could not be recorded yet: {why:?}"
                    ));
                }
                // The class alone, as the desktop's line (its
                // `a_migration_row_that_cannot_be_read_is_logged_once_by_the_class`).
                Problem::MigratedNotRead(why) => {
                    log(&format!(
                        "what the update removed could not be read: {why:?}"
                    ));
                }
            }
        }
        self.held_rule();
    }
}

thread_local! {
    // The window side, on the Activity's thread only; the facade thread
    // reaches it through `invoke_on_window`, which runs on this thread.
    static ROOT: RefCell<Option<Root>> = const { RefCell::new(None) };
}

/// A later start was asked for (`onboard::person_asked`), from any
/// thread: on the window's, once no turn holds the root, what is opened
/// from Chats counts from there. That is at least one hop of the event
/// loop after the ask, so an opening queued within it counts as one made
/// before the ask. Most asks come from a screen or a prompt over Chats;
/// a discard shows Chats just before its ask. No root yet: the attach
/// that makes one starts the count itself.
pub(crate) fn start_asked() {
    fn now() {
        let applied = ROOT.with(|root| {
            let Ok(mut root) = root.try_borrow_mut() else {
                return false;
            };
            if let Some(root) = root.as_mut() {
                root.start_asked();
            }
            true
        });
        if !applied {
            defer(now);
        }
    }
    invoke_on_window(now);
}

/// A turn of the window side, soon: a held screen's bound passed.
pub(crate) fn turn_soon() {
    defer(turn);
}

/// One turn of the window side, if it is there and not already turning.
fn turn() {
    ROOT.with(|root| {
        if let Ok(mut root) = root.try_borrow_mut() {
            if let Some(root) = root.as_mut() {
                root.pump();
            }
        } else {
            defer(turn);
        }
    });
}

/// The window gained or lost the person's focus: reads follow it, and
/// so do the notices (a focused window reads what arrives).
fn focus(focused: bool) {
    ServiceHost::global().hub().set_focused(focused);
    // The window's own, chats attached or not: a removal of the app's copy
    // waits for it (identity note section 6).
    with_view(move |view| view.set_clipboard_focus(focused));
    let applied = ROOT.with(|root| {
        let Ok(root) = root.try_borrow() else {
            return false;
        };
        if let Some(root) = root.as_ref() {
            root.view.borrow_mut().set_window_focused(focused);
        }
        true
    });
    if applied {
        defer(turn);
    } else {
        defer(move || focus(focused));
    }
}

/// Called by the `NativeActivity` glue on a thread of its own, once per
/// Activity instance.
#[allow(
    unsafe_code,
    clippy::no_mangle_with_rust_abi,
    reason = "android-activity's glue calls android_main by its unmangled name with the Rust ABI"
)]
#[unsafe(no_mangle)]
fn android_main(app: AndroidApp) {
    crate::jni::log_panics();
    log("android_main: the Activity's views start");
    if let Err(e) = init_android(app, |event| match event {
        ActivityEvent::Focus(focused) => focus(focused),
        ActivityEvent::Stop => stopped(),
        ActivityEvent::Destroy => {
            // The window and its editor go: a read for either is not
            // wanted (the Activity cancels its open itself).
            PHOTO_IMPORTS.abandon();
            ServiceHost::global().hub().set_focused(false);
        }
    }) {
        log(&format!("the views' platform could not be set: {e}"));
        return;
    }
    // Before the first window lays out any text: the scripts fonts.xml
    // names by file alone draw as boxes without it (j424 D2).
    match interweave_human_ui_slint::complete_font_fallbacks() {
        Ok(added) => log(&format!(
            "font fallbacks: {} keys completed, {} symbol families",
            added.keys, added.symbols
        )),
        Err(e) => log(&format!("font fallbacks left as they are: {e}")),
    }
    let mut view = match View::new(RuntimeHost::Embedded) {
        Ok(view) => view,
        Err(e) => {
            log(&format!("no window: {e}"));
            return;
        }
    };
    // From Android 13 (API 33) the platform confirms a copy itself, and a
    // snackbar of the app's would say it twice (#304 F11).
    if AndroidApp::sdk_version() >= 33 {
        view.set_copy_feedback(interweave_human_ui_slint::CopyFeedback::Platform);
    }
    // Copy PeerId makes the app's own copy, marked, which IdAlreadyCreated
    // takes off the clipboard again (identity note section 6).
    view.set_peer_id_clipboard(Rc::new(AndroidClipboard));
    // The debug build's trace, for the screen-driving tests: kinds only,
    // never text, an address or a PeerId (ui-slint's trace.rs).
    #[cfg(feature = "ui-trace")]
    view.on_trace(log);
    let handle = view.handle();
    view.set_wake(|| defer(turn));
    view.on_haptic(|| HAPTIC.raise());
    // Show my address draws this device's addresses only in a secured
    // window, as the phrase pages do (add-a-peer §5.4).
    let show_open = view.guard_show(|on| {
        use crate::onboard::{ASKS, ask};
        if on {
            ASKS.push(ask::SHOW_SECURE);
        } else {
            crate::onboard::secure_off();
        }
    });
    SHOW_OPEN.with(|slot| *slot.borrow_mut() = Some(show_open));
    // Scan a code: the Activity's camera, on while the viewfinder is open
    // (add-a-peer §5.5), offered only on a phone that has one.
    view.camera_hook(|on| {
        use crate::onboard::{ASKS, ask};
        ASKS.push(if on {
            ask::CAMERA_START
        } else {
            ask::CAMERA_STOP
        });
    });
    view.on_open_settings(|| {
        use crate::onboard::{ASKS, ask};
        ASKS.push(ask::OPEN_SETTINGS);
    });
    // The own card's photo: Android's photo picker, which needs no
    // permission (contact-cards design section 3).
    view.photo_picker_hook(|pick| {
        use crate::onboard::{ASKS, ask};
        match pick {
            PhotoPick::Open(PhotoRequest(request)) => {
                PHOTO_IMPORTS.begin(request);
                ASKS.push_with(ask::PICK_PHOTO, request);
            }
            PhotoPick::Abandon => {
                PHOTO_IMPORTS.abandon();
                ASKS.push(ask::PHOTO_CANCEL);
            }
        }
    });
    view.offer_scans(CAMERA_PRESENT.load(Ordering::SeqCst), false, false);
    let view = Rc::new(RefCell::new(view));
    VIEW.with(|slot| *slot.borrow_mut() = Some(Rc::clone(&view)));
    // No identity yet, or one the phone lost: the identity screens first,
    // and the chats attach once the flow hands over (onboard.rs).
    let attach = {
        let view = Rc::clone(&view);
        move || {
            // Weak: the window holds the callback, and a strong view in it
            // would keep the window alive past the Activity.
            let weak = Rc::downgrade(&view);
            view.borrow().offer_show_phrase(move || {
                let weak = weak.clone();
                defer(move || {
                    if let Some(view) = weak.upgrade() {
                        crate::onboard::show_phrase(&view);
                    }
                });
            });
            let view = Rc::clone(&view);
            ROOT.with(|root| *root.borrow_mut() = Some(Root::new_window(view)));
            defer(turn);
        }
    };
    if !crate::onboard::start(&view, attach.clone()) {
        attach();
    }
    // Values the Activity read before this window existed.
    defer(apply_touch);
    defer(apply_notice_focus);
    defer(turn);
    if let Err(e) = handle.run() {
        log(&format!("the event loop ended: {e}"));
    }
    // The Activity is gone. An identity flow it showed is kept for the
    // next window, whose thread is another, unless the Activity finished
    // (onboard.rs, window_ended):
    // done here, before the glue lets onDestroy return and the platform
    // makes the next instance (BLOCKED on a device run: case D1 of
    // apps/human-android/device-runs/identity-recreation-cases.md, whose
    // new window shows Welcome if the flow is parked late). Its link goes
    // with it, and the hub detaches
    // it on its next send. The session stays the Service's.
    crate::onboard::window_ended();
    ROOT.with(|root| root.borrow_mut().take());
    VIEW.with(|slot| slot.borrow_mut().take());
    SHOW_OPEN.with(|slot| slot.borrow_mut().take());
    log("android_main: the Activity's views end");
}
