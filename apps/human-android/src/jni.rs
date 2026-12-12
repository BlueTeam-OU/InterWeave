// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The entry points the Kotlin side calls (`Native.kt`): the network
//! service's start, its wait for the end, its stop, the notices it posts,
//! the texts it shows, and what its network callback reports. Each catches a panic at the boundary
//! (`EnvUnowned::with_env`) and answers Java with a value, or a
//! `RuntimeException` on a JNI failure, never an unwind.

use std::ffi::CString;
use std::time::Duration;

use interweave_human_android_platform::AvailabilityMode;
use interweave_human_android_platform::facade::FacadeNote;
use interweave_human_android_platform::{
    EmbeddedRefused, Ended, FirstRun, IdentityRefused, Link, NetworkReport, NoticeOpened, Resealed,
    ServiceHost, ServiceLaunch, StartRefused, Started, Told, Transports, UnlockStatus,
    addresses_from_wire, locked_status, start_resealed, start_resealed_expecting,
};
use interweave_human_ui_model::{UiText, UncheckedRefused, fill, placeholder_en};
use interweave_human_ui_slint::{TouchSettings, snackbar_ms};
use interweave_transport_api::TransportIdentity;
use jni::{Env, EnvUnowned};

use crate::keystore::{KeystoreCipher, StoreKeystore};
use jni::errors::ThrowRuntimeExAndDefault;
use jni::objects::{JByteArray, JByteBuffer, JClass, JString};
use jni::sys::{jboolean, jfloat, jint, jlong};

/// The profile the app runs, as the android-e2e harness names it.
pub(crate) const PROFILE: &str = "human-android";

/// How long a stop lets exchanges in flight settle: what the runtime's
/// own tests use, and p2p-network-dev-01's word that it is enough (relay
/// 01a12498).
const GRACE: Duration = Duration::from_secs(1);

/// `Native.start`'s refusals, negative so they never read as a mode.
mod refused {
    use super::jint;
    pub(super) const NO_IDENTITY: jint = -1;
    pub(super) const PROFILE: jint = -2;
    pub(super) const RUNTIME: jint = -3;
    pub(super) const ENDPOINT: jint = -4;
    pub(super) const STORE_RECOVERY: jint = -5;
    pub(super) const STORE_PRIVATE: jint = -6;
    pub(super) const STORE_UNAVAILABLE: jint = -7;
    pub(super) const THREAD: jint = -8;
    pub(super) const RECOVERY_REQUIRED: jint = -9;
    pub(super) const USER_NOT_AUTHENTICATED: jint = -10;
    pub(super) const IDENTITY_UNAVAILABLE: jint = -11;
    /// Native.kt's `REFUSED_NETWORK_DENIED`: the Service answers it with
    /// the network-denied posture.
    pub(super) const NETWORK_DENIED: jint = -12;
    /// The Keystore invalidated the store key (ADR-0060 decision 6): the
    /// window shows the key-lost screen.
    pub(super) const STORE_KEY_INVALIDATED: jint = -13;
    /// Native.kt's `REFUSED_LOCK_HELD`: the runtime refused the start with
    /// the profile in use (`EmbeddedRefused::LockHeld`). A return or a
    /// recreation retries it (identity note section 6, A return or a
    /// recreation); the window's notice is `IdStartBusy`, told apart by
    /// the hub's `StoreAnswer::ProfileBusy`.
    pub(super) const LOCK_HELD: jint = -14;
    /// The record opened to another `PeerId` than C4's
    /// (`IdentityRefused::NotExpected`): nothing runs, and the screen held
    /// for the start answers it -- C4, or R2 after K1, R3 or R4 not reached
    /// after K1 (identity note section 6, A start from C4 after a failed
    /// read-back; An answer after the bound). Native.kt names no constant for it: the Service
    /// answers it as any refusal it does not tell apart.
    pub(super) const NOT_EXPECTED: jint = -15;
}

/// One line to the platform's log, under the app's tag. A started
/// Service has no Activity, so nothing has redirected stderr there.
pub(crate) fn log(line: &str) {
    log_at(ndk_sys::android_LogPriority::ANDROID_LOG_INFO, line);
}

/// The runtime's events to the platform's log, at their own priority
/// (`crate::platform_log` filters them).
fn log_event(level: tracing::Level, line: &str) {
    use ndk_sys::android_LogPriority as P;
    let priority = match level {
        tracing::Level::ERROR => P::ANDROID_LOG_ERROR,
        tracing::Level::WARN => P::ANDROID_LOG_WARN,
        tracing::Level::INFO => P::ANDROID_LOG_INFO,
        tracing::Level::DEBUG => P::ANDROID_LOG_DEBUG,
        tracing::Level::TRACE => P::ANDROID_LOG_VERBOSE,
    };
    log_at(priority, line);
}

fn log_at(priority: ndk_sys::android_LogPriority, line: &str) {
    let (Ok(tag), Ok(text)) = (
        CString::new("interweave"),
        CString::new(line.replace('\0', " ")),
    ) else {
        return;
    };
    #[allow(
        unsafe_code,
        reason = "the NDK's logging call: two valid C strings, read during the call only"
    )]
    // SAFETY: both pointers are to NUL-terminated strings that outlive the call.
    unsafe {
        ndk_sys::__android_log_write(
            i32::try_from(priority.0).unwrap_or(4),
            tag.as_ptr(),
            text.as_ptr(),
        );
    }
}

/// Send every panic's message and location to the platform's log, once
/// per process. Without it a panic leaves no trace: the default hook
/// writes to stderr, which Android discards, and the boundary's
/// `ThrowRuntimeExAndDefault` keeps a `&'static str` payload alone, so a
/// formatted panic reached Java as "non-string panic payload" (the j66
/// device run of 2026-10-14). The default hook still runs after it.
pub(crate) fn log_panics() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let default = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let payload = info.payload();
            let message = payload
                .downcast_ref::<&str>()
                .copied()
                .or_else(|| payload.downcast_ref::<String>().map(String::as_str))
                .unwrap_or("a panic with no message");
            let at = info
                .location()
                .map(|l| format!(" at {}:{}", l.file(), l.line()))
                .unwrap_or_default();
            let thread = std::thread::current();
            log(&format!(
                "panic on thread {}{at}: {message}",
                thread.name().unwrap_or("unnamed")
            ));
            default(info);
        }));
    });
}

/// The JVM calls it when `System.loadLibrary` loads this library: from
/// `Native.kt` for the Service, and from the instrumentation.
#[allow(unsafe_code, reason = "the JVM finds JNI_OnLoad by its unmangled name")]
#[unsafe(no_mangle)]
extern "system" fn JNI_OnLoad(
    _vm: *mut jni::sys::JavaVM,
    _reserved: *mut std::ffi::c_void,
) -> jint {
    log_panics();
    // The runtime's log, once per process: the Service's and the
    // instrumentation's alike load the library.
    let _ = crate::platform_log::install(log_event);
    jni::sys::JNI_VERSION_1_6
}

/// The identity the runtime starts with: the profile's record, unwrapped
/// by the Keystore through the embedded custody path (step 6) and resealed
/// to the configured unlock policy, with the unlock status the start leaves
/// -- or the refusal code of why there is none, after logging it, with
/// what the refused start learnt of the policy in force. A first run is
/// provisioned here in the debug build alone (android-platform's
/// `identity`); a release first run is onboarding's. A start told to
/// `expect` a `PeerId` -- C4's `IdStartUnchecked` -- is refused before
/// the reseal when the record opens to another, and provisions nothing
/// in any build (android-platform's `start_resealed_expecting`).
fn identity(
    env: &mut Env<'_>,
    app_data_dir: &str,
    expect: Option<&TransportIdentity>,
) -> Result<Started, (jint, Learnt, IdentityRefused)> {
    let cipher = KeystoreCipher::new(env).map_err(|e| {
        log(&format!("the Keystore cipher could not be reached: {e}"));
        (
            refused::IDENTITY_UNAVAILABLE,
            Learnt::Nothing,
            IdentityRefused::Unavailable(e.to_string()),
        )
    })?;
    // A first run creates its identity in the debug build alone, so an
    // instrumentation case starts with no person; the release build's
    // first run is step 7's onboarding, which the Activity enters first.
    let first_run = if cfg!(feature = "dev-stand-ins") {
        FirstRun::Create
    } else {
        FirstRun::Refuse
    };
    let dir = std::path::Path::new(app_data_dir);
    // The reseal runs before the host takes the profile's lock: one log
    // line when it did something or could not, never a word to the
    // person but the status.
    let resealed = match (crate::identity_hook::take(), expect) {
        (Some(why), _) => Err(why),
        (None, Some(expected)) => start_resealed_expecting(dir, PROFILE, &cipher, expected),
        (None, None) => start_resealed(dir, PROFILE, &cipher, first_run),
    };
    let started = resealed.map_err(|why| {
        let unlock = (why == IdentityRefused::UserNotAuthenticated)
            .then(|| locked_status(dir, PROFILE, ServiceHost::global().unlock_status()))
            .flatten();
        let learnt = if why.custody_ran() {
            Learnt::Status(unlock)
        } else {
            Learnt::Nothing
        };
        (refused_identity(&why), learnt, why)
    })?;
    match &started.resealed {
        Resealed::Unchanged | Resealed::Held => {}
        Resealed::Changed => {
            log("the identity was sealed again under the configured unlock policy");
        }
        Resealed::Pending { detail, .. } => log(&format!(
            "the identity's reseal is left for the next start: {detail}"
        )),
    }
    Ok(started)
}

/// What a start refused before its host learnt of the unlock policy.
enum Learnt {
    /// The custody step did not run: the last start's status stands.
    Nothing,
    /// The custody step ran: its status, `None` where the record gave none.
    Status(Option<UnlockStatus>),
}

/// The code a start with no identity answers Java with, after logging
/// why -- except a key that needs the person, which leaves no line
/// (ADR-0042 A 2026-10-20): it is retried at each continuation.
fn refused_identity(why: &IdentityRefused) -> jint {
    if *why != IdentityRefused::UserNotAuthenticated {
        log(&format!("no identity: {why:?}"));
    }
    match why {
        IdentityRefused::Unprovisioned => refused::NO_IDENTITY,
        IdentityRefused::RecoveryRequired(_) => refused::RECOVERY_REQUIRED,
        IdentityRefused::UserNotAuthenticated => refused::USER_NOT_AUTHENTICATED,
        IdentityRefused::Paths(_)
        | IdentityRefused::Unavailable(_)
        | IdentityRefused::Provisioning(_) => refused::IDENTITY_UNAVAILABLE,
        IdentityRefused::NotExpected(_) => refused::NOT_EXPECTED,
    }
}

/// `Native.startWithoutNetwork`'s answer when the posture runs: neither
/// mode, since no runtime runs to have one (Native.kt's `NETWORK_DENIED`).
const NETWORK_DENIED: jint = 2;

/// Write the first-run profile where there is none, in every build: the
/// identity's seal reads its unlock policy, and the runtime starts on it.
fn provision(app_data_dir: &str) -> Result<(), jint> {
    interweave_human_android_platform::provision_profile(
        std::path::Path::new(app_data_dir),
        PROFILE,
    )
    .map_err(|e| {
        log(&format!("the first-run profile could not be written: {e}"));
        refused::PROFILE
    })
}

/// The code a refusal answers Java with, after logging it.
fn refusal(why: &StartRefused) -> jint {
    log(&format!("the network service did not start: {why:?}"));
    match why {
        StartRefused::Runtime(EmbeddedRefused::NetworkDenied(_)) => refused::NETWORK_DENIED,
        StartRefused::Runtime(EmbeddedRefused::LockHeld(_)) => refused::LOCK_HELD,
        StartRefused::Runtime(_) => refused::RUNTIME,
        StartRefused::NoHumanEndpoint => refused::ENDPOINT,
        StartRefused::StoreNeedsRecovery => refused::STORE_RECOVERY,
        StartRefused::StoreKeyInvalidated => refused::STORE_KEY_INVALIDATED,
        StartRefused::StoreNotPrivate(_) => refused::STORE_PRIVATE,
        StartRefused::StoreUnavailable(_) => refused::STORE_UNAVAILABLE,
        StartRefused::Thread(_) => refused::THREAD,
        // The first identity's key or form 2: retried at the next start,
        // as an identity the record cannot give now is.
        StartRefused::FirstIdentity(_) => refused::IDENTITY_UNAVAILABLE,
    }
}

/// The store key's custody, reached from a native method's thread (a
/// natively attached one finds no app class): the Keystore bridge, or
/// the refusal code after logging why it could not be reached.
fn store_cipher(env: &mut Env<'_>) -> Result<StoreKeystore, jint> {
    KeystoreCipher::new(env)
        .map(|cipher| StoreKeystore(std::sync::Arc::new(cipher)))
        .map_err(|e| {
            log(&format!("the Keystore cipher could not be reached: {e}"));
            refused::STORE_UNAVAILABLE
        })
}

/// A refusal before the host was reached, said to the view as every
/// start's answer is: a store screen waiting on this start learns it was
/// refused (#377 review r3).
fn refused_early(code: jint) -> jint {
    ServiceHost::global().refused_before_start();
    code
}

fn start_without_network(env: &mut Env<'_>, app_data_dir: &str) -> jint {
    let cipher = match store_cipher(env) {
        Ok(cipher) => cipher,
        Err(code) => return refused_early(code),
    };
    if let Err(code) = provision(app_data_dir) {
        return refused_early(code);
    }
    let host = ServiceHost::global();
    let dir = std::path::Path::new(app_data_dir);
    let started = crate::platform_log::around_start(host, dir, PROFILE, || {
        host.start_without_network(dir, PROFILE, std::sync::Arc::new(cipher))
    });
    match started {
        Ok(()) => {
            log("no network access: the store is open and no runtime runs");
            log_start_notes(host);
            NETWORK_DENIED
        }
        Err(why) => refusal(&why),
    }
}

/// A start that ran with no identity key says why, by class, as the
/// desktop prints it: the person-facing state is the card page's. And
/// what the facade said for the log, by class only, as the desktop's
/// facade thread prints it: the last-front row names an identity
/// (no `FacadeNote` variant carries a field, the build's check where it
/// is declared; each class once, android-platform service
/// `a_class_said_twice_is_taken_once`).
fn log_start_notes(host: &ServiceHost) {
    if let Some(why) = host.identity_key_refused() {
        log(&format!("the identity's key is not usable: {why:?}"));
    }
    // Another held identity's, by kind alone: it holds its lease all the
    // same, and its page names the problem.
    for kind in host.other_identity_keys_refused() {
        log(&format!("another identity's key is not usable: {kind}"));
    }
    for note in host.take_facade_notes() {
        log(match note {
            FacadeNote::FrontUnread => {
                "the identity last in front could not be read; the start went on without it"
            }
            FacadeNote::FrontUnremembered => "the identity in front could not be remembered",
        });
    }
}

/// The start `Native.start` makes, told to `expect` a `PeerId` once C4's
/// `IdStartUnchecked` was pressed in this process (onboard's
/// `expected_start`).
fn start(env: &mut Env<'_>, app_data_dir: &str, expect: Option<&TransportIdentity>) -> jint {
    // The debug build's start hook: a start that has not answered yet
    // (add-a-peer §8 item 12). Off the Service's main thread, as all of
    // this is.
    let held = crate::start_hook::take();
    if !held.is_zero() {
        log(&format!(
            "start hook: the start waits {} ms",
            held.as_millis()
        ));
        std::thread::sleep(held);
    }
    // The profile first: a first run's identity is provisioned under the
    // unlock policy it configures.
    if let Err(code) = provision(app_data_dir) {
        // A refusal that says nothing of the record: a start that compares
        // answers it as `Unavailable` (identity note section 6, Its
        // results; An answer after the bound).
        if let Some(answer) = crate::unchecked_start::unprovisioned_answer(expect) {
            crate::onboard::unchecked_refused(answer);
            ServiceHost::global().refused_compared(None, false);
            return code;
        }
        return refused_early(code);
    }
    let started = match identity(env, app_data_dir, expect) {
        Ok(started) => started,
        Err((code, learnt, why)) => {
            let answer = crate::unchecked_start::unchecked_answer(expect, &why, |cause| {
                crate::onboard::recovery_start(std::path::Path::new(app_data_dir), cause)
            });
            // Another PeerId, or nothing said of the record: `Refused` with
            // Try again on Chats once no flow screen shows (section 6, An
            // answer after the bound). A screen held for this start answers
            // it first (onboard's `start_decided`): C4 in place, or Chats
            // with `Refused` focused; that screen's next ask takes the
            // notice away (`Hub::start_asked`). The prompt answers a refusal
            // for the person as for any start, and K1 a record that does
            // not open: the held screen's, or the one raised below.
            let compared = matches!(
                answer,
                Some(UncheckedRefused::OtherIdentity | UncheckedRefused::Unavailable)
            );
            // Before the hub hears the answer: the turn it wakes finds the
            // held screen's answer there (onboard's `start_decided`).
            if let Some(answer) = answer {
                crate::onboard::unchecked_refused(answer);
            }
            let host = ServiceHost::global();
            match learnt {
                // The store was not reached and Unlock's start may open
                // it: a discard's notice waits for that start.
                Learnt::Status(unlock) if code == refused::USER_NOT_AUTHENTICATED => {
                    host.refused_locked(unlock);
                }
                Learnt::Status(unlock) if compared => host.refused_compared(unlock, true),
                Learnt::Status(unlock) => host.refused_before_start_with(unlock),
                Learnt::Nothing if compared => host.refused_compared(None, false),
                Learnt::Nothing => host.refused_before_start(),
            }
            // K1 over whatever the window shows, as at a launch (identity
            // note section 3.4): the record no longer gives the identity.
            if let IdentityRefused::RecoveryRequired(cause) = why {
                crate::onboard::recovery_refused(std::path::Path::new(app_data_dir), &cause);
            }
            return code;
        }
    };
    let store_cipher = match store_cipher(env) {
        Ok(cipher) => cipher,
        Err(code) => {
            ServiceHost::global().refused_before_start_with(Some(started.unlock));
            return code;
        }
    };
    let host = ServiceHost::global();
    let dir = std::path::PathBuf::from(app_data_dir);
    let started = crate::platform_log::around_start(host, &dir, PROFILE, || {
        host.start(ServiceLaunch {
            app_data_dir: dir.clone(),
            profile: PROFILE.to_owned(),
            identity: started.identity,
            store_cipher: Box::new(store_cipher),
            unlock: Some(started.unlock),
        })
    });
    match started {
        Ok(()) => {
            // The networks reported before the runtime existed, which it
            // heard at its start: a count, no address.
            match host.network_told() {
                Some(told) => log(&format!(
                    "the runtime started with the networks: {}",
                    said(told)
                )),
                None => log("the runtime started before any network was reported"),
            }
            log_start_notes(host);
            match host.availability() {
                Some(AvailabilityMode::StayReachable) => 1,
                _ => 0,
            }
        }
        Err(why) => refusal(&why),
    }
}

/// `Native.start(appDataDir)`.
#[allow(
    unsafe_code,
    reason = "the JVM finds a native method by its unmangled name"
)]
#[unsafe(no_mangle)]
extern "system" fn Java_org_interweave_human_Native_start<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    app_data_dir: JString<'caller>,
) -> jint {
    env.with_env(|env| -> Result<jint, jni::errors::Error> {
        let app_data_dir = app_data_dir.try_to_string(env)?;
        // What the process expects of every start since C4's
        // `IdStartUnchecked` was pressed, read once so that the comparison
        // and its answer below name the one PeerId (`ExpectedStart`).
        let expect = crate::onboard::expected_start();
        let code = start(env, &app_data_dir, expect.as_ref());
        // Opened to that PeerId and running: no later start compares.
        crate::onboard::expected_answered(expect.as_ref(), code >= 0);
        // What the start left of the unlock policy, whatever it answered
        // (unlock note section 3).
        ServiceHost::global().say_unlock(std::path::Path::new(&app_data_dir), PROFILE);
        // Answered in a running process as in a fresh one: the window's
        // locked view and the prompt or notice for a refusal for the
        // person, the locked state ended by any other answer (unlock
        // note §11).
        if code == refused::USER_NOT_AUTHENTICATED {
            crate::onboard::refused_locked();
        } else {
            crate::onboard::start_answered(code >= 0);
        }
        Ok(code)
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

/// `Native.startWithoutNetwork(appDataDir)`.
#[allow(
    unsafe_code,
    reason = "the JVM finds a native method by its unmangled name"
)]
#[unsafe(no_mangle)]
extern "system" fn Java_org_interweave_human_Native_startWithoutNetwork<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    app_data_dir: JString<'caller>,
) -> jint {
    env.with_env(|env| -> Result<jint, jni::errors::Error> {
        let app_data_dir = app_data_dir.try_to_string(env)?;
        Ok(start_without_network(env, &app_data_dir))
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

/// `Native.waitNetworkAsk(timeoutMs)`: whether the person asked, from
/// the window, for the network access the platform withholds.
#[allow(
    unsafe_code,
    reason = "the JVM finds a native method by its unmangled name"
)]
#[unsafe(no_mangle)]
extern "system" fn Java_org_interweave_human_Native_waitNetworkAsk<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    timeout_ms: jlong,
) -> jboolean {
    env.with_env(|_| -> Result<jboolean, jni::errors::Error> {
        let timeout = Duration::from_millis(u64::try_from(timeout_ms).unwrap_or(0));
        Ok(crate::activity::NETWORK_ASK.wait(timeout))
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

/// `Native.waitHaptic(timeoutMs)`: true when a swipe armed since the last
/// call, within the timeout.
#[allow(
    unsafe_code,
    reason = "the JVM finds a native method by its unmangled name"
)]
#[unsafe(no_mangle)]
extern "system" fn Java_org_interweave_human_Native_waitHaptic<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    timeout_ms: jlong,
) -> jboolean {
    env.with_env(|_| -> Result<jboolean, jni::errors::Error> {
        let timeout = Duration::from_millis(u64::try_from(timeout_ms).unwrap_or(0));
        Ok(crate::activity::HAPTIC.wait(timeout))
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

/// `Native.touch(...)`: the platform's touch values, in dp -- which Slint's
/// logical pixels are on Android -- the snackbar's recommended time, and
/// the 12- or 24-hour setting.
#[allow(
    unsafe_code,
    clippy::too_many_arguments,
    reason = "the JVM finds a native method by its unmangled name"
)]
#[unsafe(no_mangle)]
extern "system" fn Java_org_interweave_human_Native_touch<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    slop: jfloat,
    edge_left: jfloat,
    edge_right: jfloat,
    rtl: jboolean,
    reduced_motion: jboolean,
    recommended_ms: jlong,
    hour24: jboolean,
    long_press_ms: jlong,
) {
    env.with_env(|_| -> Result<(), jni::errors::Error> {
        crate::activity::touch_changed(TouchSettings {
            slop,
            edge_left,
            edge_right,
            rtl,
            reduced_motion,
            snackbar_ms: snackbar_ms(u64::try_from(recommended_ms).unwrap_or(0)),
            hour24,
            long_press_ms: u64::try_from(long_press_ms).unwrap_or(500),
        });
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}

/// `Native.waitEnded()`.
#[allow(
    unsafe_code,
    reason = "the JVM finds a native method by its unmangled name"
)]
#[unsafe(no_mangle)]
extern "system" fn Java_org_interweave_human_Native_waitEnded<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
) -> jint {
    env.with_env(|_| -> Result<jint, jni::errors::Error> {
        Ok(match ServiceHost::global().wait_ended() {
            // Native.kt's ENDED_ values.
            Ended::NotRunning => 0,
            Ended::ShutdownRequested { .. } => 1,
            Ended::RuntimeEnded => 2,
            Ended::AvailabilityChanged(_) => 3,
        })
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

/// `Native.stop()`.
#[allow(
    unsafe_code,
    reason = "the JVM finds a native method by its unmangled name"
)]
#[unsafe(no_mangle)]
extern "system" fn Java_org_interweave_human_Native_stop<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
) -> jboolean {
    env.with_env(|_| -> Result<jboolean, jni::errors::Error> {
        let Some(stopped) = ServiceHost::global().stop(GRACE) else {
            return Ok(false);
        };
        log(&format!(
            "stopped: session closed {}, runtime {:?}",
            stopped.session_closed, stopped.runtime
        ));
        Ok(true)
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

/// `DebugHooks.refuseNextStoreOpen()`, the debug build's adb hook for
/// A16's discard (`app/src/debug/.../DebugHooks.kt`): the next start
/// refuses the store as one that needs recovery, once. Compiled only with
/// the debug build's stand-ins, so the release library carries no such
/// entry (`verifyReleaseNative`).
#[cfg(feature = "dev-stand-ins")]
#[allow(
    unsafe_code,
    reason = "the JVM finds a native method by its unmangled name"
)]
#[unsafe(no_mangle)]
extern "system" fn Java_org_interweave_human_DebugHooks_refuseNextStoreOpen<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
) {
    env.with_env(|_| -> Result<(), jni::errors::Error> {
        ServiceHost::global().refuse_next_store_open();
        log("store hook: the next start refuses the store as needing recovery");
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}

/// `DebugHooks.invalidateNextStoreKey()`, the debug build's adb hook for
/// K (identity note section 10 item 15): the next start refuses the store
/// as one whose key the Keystore invalidated, once. Debug only, as
/// [`Java_org_interweave_human_DebugHooks_refuseNextStoreOpen`].
#[cfg(feature = "dev-stand-ins")]
#[allow(
    unsafe_code,
    reason = "the JVM finds a native method by its unmangled name"
)]
#[unsafe(no_mangle)]
extern "system" fn Java_org_interweave_human_DebugHooks_invalidateNextStoreKey<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
) {
    env.with_env(|_| -> Result<(), jni::errors::Error> {
        ServiceHost::global().invalidate_next_store_key();
        log("store hook: the next start refuses the store as its key invalidated");
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}

/// `DebugHooks.refuseWrites()`, the debug build's adb hook for the
/// migration notice's acceptance item 9: the running start's store refuses
/// every write from now on, so the storage-degraded notice rises by the
/// real path. Debug only, as
/// [`Java_org_interweave_human_DebugHooks_refuseNextStoreOpen`].
#[cfg(feature = "dev-stand-ins")]
#[allow(
    unsafe_code,
    reason = "the JVM finds a native method by its unmangled name"
)]
#[unsafe(no_mangle)]
extern "system" fn Java_org_interweave_human_DebugHooks_refuseWrites<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
) {
    env.with_env(|_| -> Result<(), jni::errors::Error> {
        if ServiceHost::global().refuse_writes_now() {
            log("store hook: the open store now refuses every write");
        } else {
            log("store hook: no store is open to refuse writes");
        }
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}

/// `DebugHooks.arrive(identity)`, the debug build's adb hook for the
/// notice cases of identities acceptance 16 and 17 on a phone: an arrival
/// for the identity whose key `identity` names, counted as a received
/// message is (the hub's `arrival_hook`), with no message. A text that is
/// no derived key, and a key no held identity has, count nothing and say so. Debug only, as
/// [`Java_org_interweave_human_DebugHooks_refuseNextStoreOpen`].
#[cfg(feature = "dev-stand-ins")]
#[allow(
    unsafe_code,
    reason = "the JVM finds a native method by its unmangled name"
)]
#[unsafe(no_mangle)]
extern "system" fn Java_org_interweave_human_DebugHooks_arrive<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    identity: JString<'caller>,
) {
    use interweave_human_android_platform::hub::ArrivalHook;
    env.with_env(|env| -> Result<(), jni::errors::Error> {
        let identity = identity.try_to_string(env)?;
        match interweave_transport_api::EndpointId::parse_derived(identity) {
            Ok(id) => {
                log(match ServiceHost::global().hub().arrival_hook(&id) {
                    ArrivalHook::Counted => "arrival hook: an arrival counted",
                    ArrivalHook::ReadInWindow => {
                        "arrival hook: read in the window, nothing counted"
                    }
                    ArrivalHook::NotHeld => {
                        "arrival hook: no identity held by that key, nothing counted"
                    }
                });
            }
            Err(e) => log(&format!(
                "arrival hook: no identity's key ({e}); nothing counted"
            )),
        }
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}

/// `DebugHooks.seedContacts(contacts)`, the debug build's adb hook for
/// Remove from this contact and Move on a phone (identities section 10,
/// acceptance 18 and 19): `Ada=<peer>,<peer>;Cee=<peer>` written into the
/// next start's store as it opens, once
/// (`interweave_human_android_platform::contacts_hook`). A text it cannot
/// read arms nothing and says so. Debug only, as
/// [`Java_org_interweave_human_DebugHooks_refuseNextStoreOpen`].
#[cfg(feature = "dev-stand-ins")]
#[allow(
    unsafe_code,
    reason = "the JVM finds a native method by its unmangled name"
)]
#[unsafe(no_mangle)]
extern "system" fn Java_org_interweave_human_DebugHooks_seedContacts<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    contacts: JString<'caller>,
) {
    use interweave_human_android_platform::contacts_hook::parse_seed;
    env.with_env(|env| -> Result<(), jni::errors::Error> {
        let contacts = contacts.try_to_string(env)?;
        match parse_seed(&contacts) {
            Ok(seeds) => {
                ServiceHost::global().seed_contacts_next_open(seeds, log);
                log("contacts hook: the next start seeds the contacts");
            }
            Err(why) => log(&format!("contacts hook: refused ({why}); nothing armed")),
        }
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}

/// `DebugHooks.forgetContacts(contacts)`: every contact named in
/// `Ada;Cee`, or whose name a `0000ada*` begins, deleted from the next
/// start's store as it opens, once -- the end of a device case that
/// seeded them. Debug only, as
/// [`Java_org_interweave_human_DebugHooks_refuseNextStoreOpen`].
#[cfg(feature = "dev-stand-ins")]
#[allow(
    unsafe_code,
    reason = "the JVM finds a native method by its unmangled name"
)]
#[unsafe(no_mangle)]
extern "system" fn Java_org_interweave_human_DebugHooks_forgetContacts<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    contacts: JString<'caller>,
) {
    use interweave_human_android_platform::contacts_hook::parse_forget;
    env.with_env(|env| -> Result<(), jni::errors::Error> {
        let contacts = contacts.try_to_string(env)?;
        match parse_forget(&contacts) {
            Ok(names) => {
                ServiceHost::global().forget_contacts_next_open(names, log);
                log("contacts hook: the next start forgets the contacts");
            }
            Err(why) => log(&format!("contacts hook: refused ({why}); nothing armed")),
        }
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}

/// `DebugHooks.refuseNextIdentity()`, the debug build's adb hook for K1
/// raised over a screen (identity note section 10 item 15): the next
/// start answers `RecoveryRequired` as for a key the platform invalidated,
/// once, with the record left as it is, so K1 names its `PeerId` and a
/// restore with the right phrase is a real one. Debug only, as
/// [`Java_org_interweave_human_DebugHooks_refuseNextStoreOpen`].
#[cfg(feature = "dev-stand-ins")]
#[allow(
    unsafe_code,
    reason = "the JVM finds a native method by its unmangled name"
)]
#[unsafe(no_mangle)]
extern "system" fn Java_org_interweave_human_DebugHooks_refuseNextIdentity<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
) {
    env.with_env(|_| -> Result<(), jni::errors::Error> {
        crate::identity_hook::arm();
        log("identity hook: the next start answers that recovery is required");
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}

/// `DebugHooks.answerNextSealAlreadyProvisioned()`, the debug build's hook
/// for the Pixel 9a check of identity note section 10 item 18, armed from
/// the launch's extras (`DebugHooks.fromLaunch`): C4's next seal is
/// answered `AlreadyProvisioned`, nothing sealed, once. Debug only, as
/// [`Java_org_interweave_human_DebugHooks_refuseNextStoreOpen`].
#[cfg(feature = "dev-stand-ins")]
#[allow(
    unsafe_code,
    reason = "the JVM finds a native method by its unmangled name"
)]
#[unsafe(no_mangle)]
extern "system" fn Java_org_interweave_human_DebugHooks_answerNextSealAlreadyProvisioned<
    'caller,
>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
) {
    env.with_env(|_| -> Result<(), jni::errors::Error> {
        crate::seal_hook::arm();
        log("seal hook: C4's next seal answers AlreadyProvisioned");
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}

/// `DebugHooks.refuseNextStartsBusy(starts)`, the debug build's hook for
/// identity note section 9's acceptance 12 and 15 (`IdStartBusy`), armed
/// from the launch's extras (`DebugHooks.fromLaunch`): each of the next
/// `starts` service starts is refused with the profile in use
/// (`EmbeddedRefused::LockHeld`) after its custody step, as a profile
/// another host holds refuses it. With `holdStartMs` the refusal comes
/// after the bound. Debug only, as
/// [`Java_org_interweave_human_DebugHooks_refuseNextStoreOpen`].
#[cfg(feature = "dev-stand-ins")]
#[allow(
    unsafe_code,
    reason = "the JVM finds a native method by its unmangled name"
)]
#[unsafe(no_mangle)]
extern "system" fn Java_org_interweave_human_DebugHooks_refuseNextStartsBusy<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    starts: jint,
) {
    env.with_env(|_| -> Result<(), jni::errors::Error> {
        ServiceHost::global().refuse_next_starts_busy(u32::try_from(starts).unwrap_or(0));
        log(&format!(
            "busy-start hook: the next {starts} starts answer LockHeld"
        ));
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}

/// `DebugHooks.holdNextStart(ms)`, the debug build's hook for add-a-peer
/// §8 item 12's start that has not answered within the bound, armed from
/// the launch's extras (`DebugHooks.fromLaunch`): the next service start
/// waits `ms` before it runs, once. Debug only, as
/// [`Java_org_interweave_human_DebugHooks_refuseNextStoreOpen`].
#[cfg(feature = "dev-stand-ins")]
#[allow(
    unsafe_code,
    reason = "the JVM finds a native method by its unmangled name"
)]
#[unsafe(no_mangle)]
extern "system" fn Java_org_interweave_human_DebugHooks_holdNextStart<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    ms: jint,
) {
    env.with_env(|_| -> Result<(), jni::errors::Error> {
        let held = std::time::Duration::from_millis(u64::try_from(ms).unwrap_or(0));
        crate::start_hook::arm(held);
        log(&format!("start hook: the next start waits {ms} ms"));
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}

/// `DebugHooks.holdIdentityAdds(mode)`, the debug build's hook for
/// identities acceptance 10 and 11f, broadcast from adb (`HOLD_ADDS` 1,
/// `REFUSE_ADDS` 2, `RELEASE_ADDS` 0): each identity add then waits
/// before it is sent, or is answered as a refusal that created nothing,
/// and says so in the log (android-platform's `add_hold`), so a kill or a
/// stop of the service lands in a Create in flight by construction.
/// Debug only, as [`Java_org_interweave_human_DebugHooks_refuseNextStoreOpen`].
#[cfg(feature = "dev-stand-ins")]
#[allow(
    unsafe_code,
    reason = "the JVM finds a native method by its unmangled name"
)]
#[unsafe(no_mangle)]
extern "system" fn Java_org_interweave_human_DebugHooks_holdIdentityAdds<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    mode: jint,
) {
    env.with_env(|_| -> Result<(), jni::errors::Error> {
        use interweave_human_android_platform::add_hold::{Gate, Mode};
        let mode = Mode::from_code(mode);
        Gate::global().set(mode, log);
        log(&format!("add hook: identity adds meet {mode:?}"));
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}

/// `DebugHooks.armLeaveRace(race)`, the debug build's hook for the Leave
/// dialog's race of design/2026-12-03-channel-join-leave.md acceptance
/// 9d, broadcast from adb (`LEAVE_RACE`): `post`, `attempt` or
/// `post-held` races the next Leave dialog's counts, once, as the
/// desktop's `INTERWEAVE_TEST_LEAVE_RACE` does; any other value arms
/// nothing and says so (android-platform's `race_hook`). Debug only, as
/// [`Java_org_interweave_human_DebugHooks_refuseNextStoreOpen`].
#[cfg(feature = "dev-stand-ins")]
#[allow(
    unsafe_code,
    reason = "the JVM finds a native method by its unmangled name"
)]
#[unsafe(no_mangle)]
extern "system" fn Java_org_interweave_human_DebugHooks_armLeaveRace<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    race: JString<'caller>,
) {
    env.with_env(|env| -> Result<(), jni::errors::Error> {
        let race = race.try_to_string(env)?;
        log(&interweave_human_android_platform::race_hook::arm_leave(
            &race,
        ));
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}

/// `DebugHooks.armMoveRace(race)`, the debug build's hook for Move's race
/// of design/2026-11-04-identities.md F33 and acceptance 18, broadcast
/// from adb (`MOVE_RACE`): one of its six values races the next moment of
/// its kind of a Move dialog, once, as the desktop's
/// `INTERWEAVE_TEST_MOVE_RACE` does, and what it did is said in the log
/// where the desktop says it on standard error; any other value arms
/// nothing and says so (android-platform's `race_hook`). Debug only, as
/// [`Java_org_interweave_human_DebugHooks_refuseNextStoreOpen`].
#[cfg(feature = "dev-stand-ins")]
#[allow(
    unsafe_code,
    reason = "the JVM finds a native method by its unmangled name"
)]
#[unsafe(no_mangle)]
extern "system" fn Java_org_interweave_human_DebugHooks_armMoveRace<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    race: JString<'caller>,
) {
    env.with_env(|env| -> Result<(), jni::errors::Error> {
        let race = race.try_to_string(env)?;
        log(&interweave_human_android_platform::race_hook::arm_move(
            &race, log,
        ));
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}

/// `DebugHooks.holdSends(hold)`, the debug build's hook for the attempts'
/// hold of design/2026-12-03-channel-join-leave.md acceptance 9d,
/// broadcast from adb (`HOLD_SENDS`, `RELEASE_SENDS`): the hold file the
/// service's start named made or removed, as the desktop's
/// `INTERWEAVE_TEST_SEND_HOLD_FILE` names one; while it exists no pending
/// post is attempted (android-platform's `race_hook`). Debug only, as
/// [`Java_org_interweave_human_DebugHooks_refuseNextStoreOpen`].
#[cfg(feature = "dev-stand-ins")]
#[allow(
    unsafe_code,
    reason = "the JVM finds a native method by its unmangled name"
)]
#[unsafe(no_mangle)]
extern "system" fn Java_org_interweave_human_DebugHooks_holdSends<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    hold: jboolean,
) {
    env.with_env(|_| -> Result<(), jni::errors::Error> {
        log(&interweave_human_android_platform::race_hook::hold_sends(
            hold,
        ));
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}

/// `DebugHooks.holdNextStartReads(ms)`, the debug build's hook for
/// add-a-peer §8 item 12: the next start's address and trust reads each
/// answer `ms` after they were asked, once. Debug only, as
/// [`Java_org_interweave_human_DebugHooks_refuseNextStoreOpen`].
#[cfg(feature = "dev-stand-ins")]
#[allow(
    unsafe_code,
    reason = "the JVM finds a native method by its unmangled name"
)]
#[unsafe(no_mangle)]
extern "system" fn Java_org_interweave_human_DebugHooks_holdNextStartReads<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    ms: jint,
) {
    env.with_env(|_| -> Result<(), jni::errors::Error> {
        let held = std::time::Duration::from_millis(u64::try_from(ms).unwrap_or(0));
        ServiceHost::global().hub().hold_next_start_reads(held);
        log(&format!(
            "reads hook: the next start's reads answer {ms} ms after they are asked"
        ));
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}

/// `Native.beginNotices()`: the notice loop starts; the number its other
/// calls carry. A take an older loop makes after this is refused.
#[allow(
    unsafe_code,
    reason = "the JVM finds a native method by its unmangled name"
)]
#[unsafe(no_mangle)]
extern "system" fn Java_org_interweave_human_Native_beginNotices<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
) -> jlong {
    env.with_env(|_| -> Result<jlong, jni::errors::Error> {
        let relay = ServiceHost::global().hub().begin_notice_relay();
        Ok(jlong::try_from(relay).unwrap_or(jlong::MAX))
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

/// `Native.noticesNow()`: what to post for the notices as they are now,
/// changed or not (`NoticePlan::encode`); an answer with no alert
/// (`the_plan_now_is_answered_unchanged_and_never_alerts`).
#[allow(
    unsafe_code,
    reason = "the JVM finds a native method by its unmangled name"
)]
#[unsafe(no_mangle)]
extern "system" fn Java_org_interweave_human_Native_noticesNow<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
) -> JString<'caller> {
    env.with_env(|env| -> Result<JString<'caller>, jni::errors::Error> {
        JString::from_str(env, ServiceHost::global().hub().notice_plan_now().encode())
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

/// `Native.noticesCurrent(relay)`: whether `relay` is still the notice
/// loop `beginNotices` last started.
#[allow(
    unsafe_code,
    reason = "the JVM finds a native method by its unmangled name"
)]
#[unsafe(no_mangle)]
extern "system" fn Java_org_interweave_human_Native_noticesCurrent<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    relay: jlong,
) -> jboolean {
    env.with_env(|_| -> Result<jboolean, jni::errors::Error> {
        Ok(ServiceHost::global()
            .hub()
            .notice_relay_current(u64::try_from(relay).unwrap_or(0)))
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

/// `Native.awaitNotices(relay, timeoutMs)`: whether the notices changed
/// for `relay`, which is still the current loop at the answer; the change
/// is not taken (`waitNotices` takes it).
#[allow(
    unsafe_code,
    reason = "the JVM finds a native method by its unmangled name"
)]
#[unsafe(no_mangle)]
extern "system" fn Java_org_interweave_human_Native_awaitNotices<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    relay: jlong,
    timeout_ms: jlong,
) -> jboolean {
    env.with_env(|_| -> Result<jboolean, jni::errors::Error> {
        let timeout = Duration::from_millis(u64::try_from(timeout_ms).unwrap_or(0));
        let relay = u64::try_from(relay).unwrap_or(0);
        Ok(ServiceHost::global()
            .hub()
            .await_notice_change(relay, timeout))
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

/// `Native.waitNotices(relay, timeoutMs)`: what to post for the notices
/// (`NoticePlan::encode`), or null when they did not change or `relay` is
/// not the current loop at the take (the change then stays for the
/// current one).
#[allow(
    unsafe_code,
    reason = "the JVM finds a native method by its unmangled name"
)]
#[unsafe(no_mangle)]
extern "system" fn Java_org_interweave_human_Native_waitNotices<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    relay: jlong,
    timeout_ms: jlong,
) -> JString<'caller> {
    env.with_env(|env| -> Result<JString<'caller>, jni::errors::Error> {
        let timeout = Duration::from_millis(u64::try_from(timeout_ms).unwrap_or(0));
        let relay = u64::try_from(relay).unwrap_or(0);
        match ServiceHost::global()
            .hub()
            .wait_notice_plan_for(relay, timeout)
        {
            Some(plan) => JString::from_str(env, plan.encode()),
            None => Ok(JString::null()),
        }
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

/// `Native.noticeOpened(identity, news)`: a notification was opened; the
/// window applies it once its model is ready (`take_notice_open`).
#[allow(
    unsafe_code,
    reason = "the JVM finds a native method by its unmangled name"
)]
#[unsafe(no_mangle)]
extern "system" fn Java_org_interweave_human_Native_noticeOpened<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    identity: JString<'caller>,
    news: JString<'caller>,
) {
    env.with_env(|env| -> Result<(), jni::errors::Error> {
        let identity = identity.try_to_string(env)?;
        let news = news.try_to_string(env)?;
        ServiceHost::global()
            .hub()
            .notices()
            .opened(NoticeOpened::from_wire(&identity, &news));
        crate::activity::turn_soon();
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}

/// The text `Native.text(key, count)` answers, by `Text.kt`'s keys.
fn text(key: jint, count: jint) -> String {
    // The messages' count is no key of this: a notification's title
    // comes from the runtime's plan (`NoticePlan`).
    let key = match key {
        0 => UiText::ReachableChannel,
        1 => UiText::ReachableTitle,
        2 => UiText::ReachableBody,
        3 => UiText::MessagesChannel,
        5 => UiText::NetworkOffTitle,
        6 => UiText::NetworkOffBody,
        // The credential prompt's title, before Show my phrase (S1).
        7 => UiText::IdS1Title,
        8 => UiText::UnlockPromptTitle,
        // A key no Kotlin caller holds.
        _ => return String::new(),
    };
    fill(placeholder_en::text(key), &[("count", &count.to_string())])
}

/// `Native.text(key, count)`.
#[allow(
    unsafe_code,
    reason = "the JVM finds a native method by its unmangled name"
)]
#[unsafe(no_mangle)]
extern "system" fn Java_org_interweave_human_Native_text<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    key: jint,
    count: jint,
) -> JString<'caller> {
    env.with_env(|env| -> Result<JString<'caller>, jni::errors::Error> {
        JString::from_str(env, text(key, count))
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

/// One report of the Service's network callback, to the runtime
/// (`network` in android-platform). Never waits on a start
/// (`a_network_report_never_waits_on_a_start` pins it).
fn network(report: NetworkReport) {
    if let Some(told) = ServiceHost::global().network_report(report) {
        log(&format!(
            "the runtime was told the networks: {}",
            said(told)
        ));
    }
}

/// What the runtime was told, by count: the log names no address,
/// resolver or host.
fn said(told: Told) -> String {
    format!(
        "{} addresses ({} on no local network), {} resolvers, strict Private DNS {}",
        told.addresses,
        told.off_local_network,
        told.dns_servers
            .map_or_else(|| "unobserved".to_owned(), |n| n.to_string()),
        if told.strict_private_dns { "on" } else { "off" }
    )
}

/// `Native.networkWatching()`: the callback was registered.
#[allow(
    unsafe_code,
    reason = "the JVM finds a native method by its unmangled name"
)]
#[unsafe(no_mangle)]
extern "system" fn Java_org_interweave_human_Native_networkWatching<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
) {
    env.with_env(|_| -> Result<(), jni::errors::Error> {
        network(NetworkReport::Watching);
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}

/// `Native.networkLink(network, addresses, dnsServers, privateDns)`: a
/// network, the whole of it -- its addresses and its resolvers, each its
/// length then its bytes, and its Private DNS host when strict, else
/// null.
#[allow(
    unsafe_code,
    reason = "the JVM finds a native method by its unmangled name"
)]
#[unsafe(no_mangle)]
extern "system" fn Java_org_interweave_human_Native_networkLink<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    handle: jlong,
    addresses: JByteArray<'caller>,
    dns_servers: JByteArray<'caller>,
    private_dns: JString<'caller>,
) {
    env.with_env(|env| -> Result<(), jni::errors::Error> {
        let addresses = addresses_from_wire(&env.convert_byte_array(&addresses)?);
        let dns_servers = addresses_from_wire(&env.convert_byte_array(&dns_servers)?);
        let private_dns = if private_dns.is_null() {
            None
        } else {
            Some(private_dns.try_to_string(env)?)
        };
        network(NetworkReport::Link {
            network: handle.cast_unsigned(),
            link: Link {
                addresses,
                dns_servers,
                private_dns,
            },
        });
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}

/// `Native.networkTransports(network, vpn, cellular, satellite)`: what a
/// network's capabilities name, at every change of them; classified in
/// android-platform (`Transports::local`).
#[allow(
    unsafe_code,
    reason = "the JVM finds a native method by its unmangled name"
)]
#[unsafe(no_mangle)]
extern "system" fn Java_org_interweave_human_Native_networkTransports<'caller>(
    _env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    handle: jlong,
    vpn: jboolean,
    cellular: jboolean,
    satellite: jboolean,
) {
    network(NetworkReport::Transports {
        network: handle.cast_unsigned(),
        transports: Transports {
            vpn,
            cellular,
            satellite,
        },
    });
}

/// `Native.networkDefault(network)`: the default network, or 0 when there
/// is none (no network has handle 0: it is the platform's unset id).
#[allow(
    unsafe_code,
    reason = "the JVM finds a native method by its unmangled name"
)]
#[unsafe(no_mangle)]
extern "system" fn Java_org_interweave_human_Native_networkDefault<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    handle: jlong,
) {
    env.with_env(|_| -> Result<(), jni::errors::Error> {
        network(NetworkReport::Default {
            network: (handle != 0).then(|| handle.cast_unsigned()),
        });
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}

/// `Native.networkLost(network)`.
#[allow(
    unsafe_code,
    reason = "the JVM finds a native method by its unmangled name"
)]
#[unsafe(no_mangle)]
extern "system" fn Java_org_interweave_human_Native_networkLost<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    handle: jlong,
) {
    env.with_env(|_| -> Result<(), jni::errors::Error> {
        network(NetworkReport::Lost {
            network: handle.cast_unsigned(),
        });
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}

/// `Native.networkUnwatched()`: the callback was unregistered.
#[allow(
    unsafe_code,
    reason = "the JVM finds a native method by its unmangled name"
)]
#[unsafe(no_mangle)]
extern "system" fn Java_org_interweave_human_Native_networkUnwatched<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
) {
    env.with_env(|_| -> Result<(), jni::errors::Error> {
        network(NetworkReport::Unwatched);
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}

/// `Native.identityState(appDataDir, ready)`: whether the identity opens,
/// or where the identity screens start (onboard.rs's `state`); `ready`
/// once this process found it ready, when only a lock is asked. The Keystore
/// cipher is made here, on a thread the JVM called from, and kept for the
/// window's flow.
#[allow(
    unsafe_code,
    reason = "the JVM finds a native method by its unmangled name"
)]
#[unsafe(no_mangle)]
extern "system" fn Java_org_interweave_human_Native_identityState<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    app_data_dir: JString<'caller>,
    ready: jboolean,
) -> jint {
    let state = env
        .with_env(|env| -> Result<jint, jni::errors::Error> {
            let app_data_dir = app_data_dir.try_to_string(env)?;
            if provision(&app_data_dir).is_err() {
                crate::onboard::clear_authentication();
                return Ok(crate::onboard::state::READY);
            }
            let cipher = match KeystoreCipher::new(env) {
                Ok(cipher) => cipher,
                Err(e) => {
                    log(&format!("the Keystore cipher could not be reached: {e}"));
                    crate::onboard::clear_authentication();
                    return Ok(crate::onboard::state::READY);
                }
            };
            Ok(crate::onboard::identity_state(
                std::path::PathBuf::from(app_data_dir),
                cipher,
                ready,
            ))
        })
        .resolve::<ThrowRuntimeExAndDefault>();
    // Every return answers the window's wait, the early ones and a thrown
    // one included: onStart calls this before super.onStart(), which waits
    // on the window's thread (#309 review N5).
    crate::onboard::answered();
    state
}

/// `Native.waitIdentityAsk(timeoutMs)`: the identity screens' next ask of
/// the Activity (onboard.rs's `ask`) in its low `ASK_BITS`, its argument
/// above them, or 0.
#[allow(
    unsafe_code,
    reason = "the JVM finds a native method by its unmangled name"
)]
#[unsafe(no_mangle)]
extern "system" fn Java_org_interweave_human_Native_waitIdentityAsk<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    timeout_ms: jlong,
) -> jlong {
    env.with_env(|_| -> Result<jlong, jni::errors::Error> {
        let timeout = Duration::from_millis(u64::try_from(timeout_ms).unwrap_or(0));
        Ok(crate::onboard::ASKS.wait(timeout))
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

/// `Native.prompted(granted, unlock)`: the credential prompt's answer;
/// `unlock` when it was the Unlock prompt, whose cancel is a decline.
#[allow(
    unsafe_code,
    reason = "the JVM finds a native method by its unmangled name"
)]
#[unsafe(no_mangle)]
extern "system" fn Java_org_interweave_human_Native_prompted<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    granted: jboolean,
    unlock: jboolean,
) {
    env.with_env(|_| -> Result<(), jni::errors::Error> {
        crate::onboard::prompted(granted, unlock);
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}

/// `Native.shown(shown)`: an Activity's window started or stopped showing.
#[allow(
    unsafe_code,
    reason = "the JVM finds a native method by its unmangled name"
)]
#[unsafe(no_mangle)]
extern "system" fn Java_org_interweave_human_Native_shown<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    shown: jboolean,
) {
    env.with_env(|_| -> Result<(), jni::errors::Error> {
        crate::onboard::window_shown(shown);
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}

/// `Native.windowEnding(finishing)`: the Activity's `onDestroy`, before
/// its window's thread ends, says whether it is finishing.
#[allow(
    unsafe_code,
    reason = "the JVM finds a native method by its unmangled name"
)]
#[unsafe(no_mangle)]
extern "system" fn Java_org_interweave_human_Native_windowEnding<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    finishing: jboolean,
) {
    env.with_env(|_| -> Result<(), jni::errors::Error> {
        crate::onboard::window_ending(finishing);
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}

/// `Native.showingStarts()`: the showing `onStart` began starts the
/// service again, just after this returns.
#[allow(
    unsafe_code,
    reason = "the JVM finds a native method by its unmangled name"
)]
#[unsafe(no_mangle)]
extern "system" fn Java_org_interweave_human_Native_showingStarts<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
) {
    env.with_env(|_| -> Result<(), jni::errors::Error> {
        crate::onboard::showing_starts();
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}

/// `Native.launched()`: the Activity was created anew, not recreated.
#[allow(
    unsafe_code,
    reason = "the JVM finds a native method by its unmangled name"
)]
#[unsafe(no_mangle)]
extern "system" fn Java_org_interweave_human_Native_launched<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
) {
    env.with_env(|_| -> Result<(), jni::errors::Error> {
        crate::onboard::launched();
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}

/// `Native.restartAsked()`: the person's action restarts the service --
/// a network grant (unlock note §11, L1).
#[allow(
    unsafe_code,
    reason = "the JVM finds a native method by its unmangled name"
)]
#[unsafe(no_mangle)]
extern "system" fn Java_org_interweave_human_Native_restartAsked<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
) {
    env.with_env(|_| -> Result<(), jni::errors::Error> {
        crate::onboard::person_asked();
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}

/// `Native.offline(stopped)`: whether the service stopped for Show my
/// phrase.
#[allow(
    unsafe_code,
    reason = "the JVM finds a native method by its unmangled name"
)]
#[unsafe(no_mangle)]
extern "system" fn Java_org_interweave_human_Native_offline<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    stopped: jboolean,
) {
    env.with_env(|_| -> Result<(), jni::errors::Error> {
        crate::onboard::offline(stopped);
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}

/// `Native.showSecured()`: `FLAG_SECURE` is on for Show (activity.rs).
#[allow(
    unsafe_code,
    reason = "the JVM finds a native method by its unmangled name"
)]
#[unsafe(no_mangle)]
extern "system" fn Java_org_interweave_human_Native_showSecured<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
) {
    env.with_env(|_| -> Result<(), jni::errors::Error> {
        crate::activity::show_secured();
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}

/// `Native.cameraAvailable(present)`: whether the phone has a camera.
#[allow(
    unsafe_code,
    reason = "the JVM finds a native method by its unmangled name"
)]
#[unsafe(no_mangle)]
extern "system" fn Java_org_interweave_human_Native_cameraAvailable<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    present: jboolean,
) {
    env.with_env(|_| -> Result<(), jni::errors::Error> {
        crate::activity::camera_available(present);
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}

/// `Native.cameraFrame(width, height, rowStride, luma)`: one frame's luma
/// plane, a direct buffer the camera owns only for this call, so it is
/// copied out before the call returns (activity.rs).
#[allow(
    unsafe_code,
    reason = "the JVM finds a native method by its unmangled name; the frame is a direct buffer read in place"
)]
#[unsafe(no_mangle)]
extern "system" fn Java_org_interweave_human_Native_cameraFrame<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    width: jint,
    height: jint,
    stride: jint,
    luma: JByteBuffer<'caller>,
) {
    env.with_env(|env| -> Result<(), jni::errors::Error> {
        let (Ok(width), Ok(height), Ok(stride)) = (
            usize::try_from(width),
            usize::try_from(height),
            usize::try_from(stride),
        ) else {
            return Ok(());
        };
        let address = env.get_direct_buffer_address(&luma)?;
        let capacity = env.get_direct_buffer_capacity(&luma)?;
        if address.is_null() {
            return Ok(());
        }
        // SAFETY: the address and capacity are the JVM's for this direct
        // buffer, which the camera keeps valid until the call returns;
        // the slice is read here and copied, never kept.
        let plane = unsafe { std::slice::from_raw_parts(address.cast_const(), capacity) };
        crate::activity::camera_frame(width, height, stride, plane);
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}

/// `Native.cameraDenied(forGood)`: CAMERA refused at Scan a code.
#[allow(
    unsafe_code,
    reason = "the JVM finds a native method by its unmangled name"
)]
#[unsafe(no_mangle)]
extern "system" fn Java_org_interweave_human_Native_cameraDenied<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    for_good: jboolean,
) {
    env.with_env(|_| -> Result<(), jni::errors::Error> {
        crate::activity::camera_denied(for_good);
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}

/// `Native.photoPicked(request, bytes)`: the photo picker's answer to
/// `request`, `null` when nothing was chosen, empty when what was chosen
/// could not be opened (contact-cards design 5.2).
#[allow(
    unsafe_code,
    reason = "the JVM finds a native method by its unmangled name"
)]
#[unsafe(no_mangle)]
extern "system" fn Java_org_interweave_human_Native_photoPicked<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    request: jlong,
    bytes: JByteArray<'caller>,
) {
    env.with_env(|env| -> Result<(), jni::errors::Error> {
        let chosen = if bytes.is_null() {
            None
        } else {
            Some(env.convert_byte_array(&bytes)?)
        };
        if let Ok(request) = u64::try_from(request) {
            crate::activity::photo_picked(request, chosen);
        }
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}

/// `Native.photoRead(request, fd, leftMs)`: the file the picker chose for
/// `request`, opened, its descriptor handed over to be read here and
/// closed within `leftMs`, what the open left of the pick's deadline.
/// BLOCKS until it is read, given up, or past that deadline.
#[allow(
    unsafe_code,
    reason = "the JVM finds a native method by its unmangled name; the descriptor is owned from here on"
)]
#[unsafe(no_mangle)]
extern "system" fn Java_org_interweave_human_Native_photoRead<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    request: jlong,
    fd: jint,
    left_ms: jlong,
) {
    env.with_env(|_| -> Result<(), jni::errors::Error> {
        if fd < 0 {
            return Ok(());
        }
        // SAFETY: `ParcelFileDescriptor.detachFd` gave this descriptor up to
        // the caller, which hands it here and keeps no copy.
        let fd = unsafe { <std::os::fd::OwnedFd as std::os::fd::FromRawFd>::from_raw_fd(fd) };
        if let Ok(request) = u64::try_from(request) {
            let left = Duration::from_millis(u64::try_from(left_ms).unwrap_or(0));
            crate::activity::photo_read(request, fd, left);
        }
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}

/// `Native.cameraClosed()`: the camera stopped under the scan.
#[allow(
    unsafe_code,
    reason = "the JVM finds a native method by its unmangled name"
)]
#[unsafe(no_mangle)]
extern "system" fn Java_org_interweave_human_Native_cameraClosed<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
) {
    env.with_env(|_| -> Result<(), jni::errors::Error> {
        crate::activity::camera_closed();
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}

/// `Native.peerIdClip(mark)`: the `PeerId` an identity screen's Copy asked
/// to put on the clipboard under `mark` (`ask::CLIP_COPY`), taken once;
/// empty when a later copy replaced it.
#[allow(
    unsafe_code,
    reason = "the JVM finds a native method by its unmangled name"
)]
#[unsafe(no_mangle)]
extern "system" fn Java_org_interweave_human_Native_peerIdClip<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    mark: jlong,
) -> JString<'caller> {
    env.with_env(|env| -> Result<JString<'caller>, jni::errors::Error> {
        let text =
            u64::try_from(mark).map_or_else(|_| String::new(), |m| crate::activity::CLIP.take(m));
        JString::from_str(env, text)
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

/// `Native.peerIdRemovalDeferred(mark)`: the removal of the copy marked
/// `mark` (`ask::CLIP_REMOVE`) found the window unfocused, the device
/// locked, or no clip description from the platform, and waits again.
#[allow(
    unsafe_code,
    reason = "the JVM finds a native method by its unmangled name"
)]
#[unsafe(no_mangle)]
extern "system" fn Java_org_interweave_human_Native_peerIdRemovalDeferred<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    mark: jlong,
) {
    env.with_env(|_| -> Result<(), jni::errors::Error> {
        if let Ok(mark) = u64::try_from(mark) {
            crate::activity::peer_id_removal_deferred(mark);
        }
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}

/// `Native.deviceLocked(locked)`: `KeyguardManager.isDeviceLocked`, read
/// again by the Activity.
#[allow(
    unsafe_code,
    reason = "the JVM finds a native method by its unmangled name"
)]
#[unsafe(no_mangle)]
extern "system" fn Java_org_interweave_human_Native_deviceLocked<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    locked: jboolean,
) {
    env.with_env(|_| -> Result<(), jni::errors::Error> {
        crate::activity::device_locked(locked);
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}

/// `Native.settingsReturned()`: back from the app's system settings.
#[allow(
    unsafe_code,
    reason = "the JVM finds a native method by its unmangled name"
)]
#[unsafe(no_mangle)]
extern "system" fn Java_org_interweave_human_Native_settingsReturned<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
) {
    env.with_env(|_| -> Result<(), jni::errors::Error> {
        crate::activity::settings_returned();
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}

/// `Native.back()`: the platform's Back, for the window (activity.rs).
#[allow(
    unsafe_code,
    reason = "the JVM finds a native method by its unmangled name"
)]
#[unsafe(no_mangle)]
extern "system" fn Java_org_interweave_human_Native_back<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
) {
    env.with_env(|_| -> Result<(), jni::errors::Error> {
        crate::activity::back();
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}

/// `Native.waitLeave(timeoutMs)`: true when Back found no way back and the
/// Activity is to finish.
#[allow(
    unsafe_code,
    reason = "the JVM finds a native method by its unmangled name"
)]
#[unsafe(no_mangle)]
extern "system" fn Java_org_interweave_human_Native_waitLeave<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    timeout_ms: jlong,
) -> jboolean {
    env.with_env(|_| -> Result<jboolean, jni::errors::Error> {
        let timeout = Duration::from_millis(u64::try_from(timeout_ms).unwrap_or(0));
        Ok(crate::activity::LEAVE.wait(timeout))
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}
