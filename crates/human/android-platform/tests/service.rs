// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The Service's hold on the client, against the real embedded runtime on
//! the host: what the Service starts, what a view attached to it sees,
//! and what a stop leaves behind.

#![allow(clippy::expect_used, clippy::panic)]
#![cfg(unix)]

use std::os::unix::fs::PermissionsExt as _;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use interweave_human_android_platform::{
    AvailabilityMode, Ended, KeyUnlockPolicy, Link, NetworkReport, ResealFailure, ServiceHost,
    ServiceLaunch, StartRefused, StayReachable, StoreAnswer, ToView, UnlockStatus, ViewLink,
};
use interweave_human_android_platform::{provision_profile, stand_in};
use interweave_human_app_core::{Command, Update};
use interweave_human_client_api::{ClientEvent, SessionState};
use interweave_profile_config::{ProfileConfig, ProfilePaths, TrustBoundary};
use interweave_transport_embedded::EmbeddedRefused;

mod common;

const PROFILE: &str = "human";
const WAIT: Duration = Duration::from_secs(20);
const GRACE: Duration = Duration::from_secs(1);

/// An app data directory as the platform hands it over: private, under a
/// parent that is not (Android's `/data/user/0` is the system's).
struct App {
    _root: tempfile::TempDir,
    dir: PathBuf,
}

fn app() -> App {
    let root = tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()
        .expect("tempdir");
    let open = root.path().join("open");
    let dir = open.join("app");
    for (path, mode) in [(&open, 0o777), (&dir, 0o700)] {
        std::fs::create_dir(path).expect("mkdir");
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).expect("chmod");
    }
    App { _root: root, dir }
}

fn launch(app: &App) -> ServiceLaunch {
    ServiceLaunch {
        app_data_dir: app.dir.clone(),
        profile: PROFILE.to_owned(),
        identity: interweave_profile_identity::ProfileIdentity::generate(),
        store_cipher: Box::new(interweave_human_store::key_custody::FilesystemCustody),
        unlock: None,
    }
}

fn started(app: &App) -> ServiceHost {
    common::provision_first_identity(&app.dir, PROFILE);
    let service = ServiceHost::new();
    service.start(launch(app)).expect("started");
    service
}

fn attach(service: &ServiceHost) -> ViewLink {
    service.hub().attach(Arc::new(|| {}))
}

/// Take from `link` until `done` says so, or fail after [`WAIT`]. What
/// arrived after the message that satisfied it is kept in `held` for the
/// next call: a take hands over everything that waits, so the next thing
/// a test waits for may have come in the same take.
fn until(
    link: &mut ViewLink,
    held: &mut Vec<ToView>,
    what: &str,
    mut done: impl FnMut(&ToView) -> bool,
) {
    let deadline = Instant::now() + WAIT;
    loop {
        let mut waiting = std::mem::take(held);
        waiting.extend(link.take());
        if let Some(at) = waiting.iter().position(&mut done) {
            *held = waiting.split_off(at + 1);
            return;
        }
        assert!(Instant::now() < deadline, "no {what} within {WAIT:?}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// The view's first update from a facade: its windowed start.
fn is_listing(message: &ToView) -> bool {
    matches!(message, ToView::Update(_, u) if matches!(**u, Update::Started(_)))
}

fn is_ready(message: &ToView) -> bool {
    matches!(
        message,
        ToView::Update(_, u)
            if matches!(**u, Update::Client(ClientEvent::Session(SessionState::Ready { .. })))
    )
}

/// A view attached to a running service is told the one identity its
/// facade holds before anything of the start, then the listing and a
/// Ready session, every update naming that identity: the roster's first,
/// held alone and in front. Mutation: the facade loop tagging an update with any other
/// identity fails the `named` assert.
#[test]
fn a_started_service_gives_a_view_its_listing_then_a_ready_session() {
    let app = app();
    let service = started(&app);
    assert!(service.is_running());
    let mut link = attach(&service);
    let first = link.take();
    let Some(ToView::Held(held)) = first.first() else {
        panic!("the view hears the identities held first: {first:?}");
    };
    let held = held.clone();
    assert_eq!(
        held.held,
        vec![held.front.clone()],
        "one identity, in front"
    );
    assert!(
        matches!(first[1..], [ToView::Start(_), ToView::Running(true), ..]),
        "then that the service runs: {first:?}"
    );
    let named = |message: &ToView| {
        if let ToView::Update(identity, _) = message {
            assert_eq!(*identity, held.front, "named as the side speaks");
        }
    };
    first.iter().for_each(named);
    let mut listed = first.iter().any(is_listing);
    let mut ready = false;
    let deadline = Instant::now() + WAIT;
    while !(listed && ready) && Instant::now() < deadline {
        for message in link.take() {
            named(&message);
            if is_listing(&message) {
                listed = true;
            } else if is_ready(&message) {
                assert!(listed, "an update never precedes the view's listing");
                ready = true;
            }
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(listed && ready, "listed {listed}, ready {ready}");
    let stopped = service.stop(GRACE).expect("it ran");
    assert!(
        stopped.session_closed,
        "the session closed before the runtime stopped"
    );
    assert!(stopped.runtime.is_ok(), "{:?}", stopped.runtime);
}

#[test]
fn a_start_while_the_client_runs_changes_nothing() {
    let app = app();
    let service = started(&app);
    let mut link = attach(&service);
    let mut held = Vec::new();
    until(&mut link, &mut held, "listing", is_listing);
    service
        .start(launch(&app))
        .expect("a second start succeeds");
    assert!(service.is_running());
    let mut again = held;
    again.extend(link.take());
    assert!(
        !again
            .iter()
            .any(|m| matches!(m, ToView::Running(_)) || is_listing(m)),
        "the facade was not restarted under the view: {again:?}"
    );
    let _ = service.stop(GRACE);
}

const PENDING: UnlockStatus = UnlockStatus {
    in_force: KeyUnlockPolicy::UserPresence,
    configured: Some(KeyUnlockPolicy::BackgroundCompatible),
    pending: Some(ResealFailure::Keystore),
};

/// The status member is the start's that ran: a start redelivered to a
/// running client -- whose reseal found the profile held -- replaces
/// nothing, and a refused start says what it learnt only while nothing
/// runs. The restart diagnostic is the policy in force under the running
/// host's effective availability, and with no host the mode on disk: a
/// locked start's diagnostic (ADR-0041 A 2026-11-05).
#[test]
fn the_unlock_status_is_the_last_start_that_ran() {
    let app = app();
    common::provision_first_identity(&app.dir, PROFILE);
    let service = ServiceHost::new();
    assert_eq!(service.unlock_status(), None);
    assert_eq!(
        service.restart_requires_user_authentication(&app.dir, PROFILE),
        None,
        "no start learnt the policy"
    );
    service
        .start(ServiceLaunch {
            unlock: Some(PENDING),
            ..launch(&app)
        })
        .expect("started");
    assert_eq!(service.unlock_status(), Some(PENDING));
    assert_eq!(
        service.restart_requires_user_authentication(&app.dir, PROFILE),
        Some(false),
        "foreground-only, the first-run document's mode"
    );

    let held = UnlockStatus {
        pending: None,
        ..PENDING
    };
    service
        .start(ServiceLaunch {
            unlock: Some(held),
            ..launch(&app)
        })
        .expect("a second start succeeds");
    service.refused_before_start_with(None);
    assert_eq!(
        service.unlock_status(),
        Some(PENDING),
        "neither replaced it"
    );

    service.set_availability(Some(StayReachable)).expect("on");
    assert_eq!(
        service.restart_requires_user_authentication(&app.dir, PROFILE),
        Some(true)
    );
    let _ = service.stop(GRACE);
    assert_eq!(service.unlock_status(), Some(PENDING), "kept past a stop");
    assert_eq!(
        service.restart_requires_user_authentication(&app.dir, PROFILE),
        Some(true),
        "with no host, the overlay the choice wrote, read from disk"
    );
    service.refused_before_start_with(Some(UnlockStatus {
        in_force: KeyUnlockPolicy::BackgroundCompatible,
        ..PENDING
    }));
    assert_eq!(
        service.restart_requires_user_authentication(&app.dir, PROFILE),
        Some(false),
        "the policy in force, never the configured one"
    );

    service.refused_before_start_with(Some(held));
    assert_eq!(service.unlock_status(), Some(held), "a refused start's");
    service.refused_before_start();
    assert_eq!(
        service.unlock_status(),
        Some(held),
        "a refusal before custody keeps it"
    );
}

/// The unlock note's four facts reach the view (section 8's
/// precondition): `say_unlock` hands the hub the status member mapped to
/// the model's names with the restart diagnostic, counted by the starts
/// whose custody step ran -- a start that ran or was refused after it --
/// so a locked start or the Activity's check owes the P-up notice nothing
/// new (section 4).
#[test]
fn say_unlock_hands_the_view_the_four_facts_by_start() {
    use interweave_human_ui_model::{KeyUnlock, ResealLeft, UnlockFacts, UnlockReason};
    let app = app();
    common::provision_first_identity(&app.dir, PROFILE);
    let service = ServiceHost::new();
    let mut link = service.hub().attach(std::sync::Arc::new(|| {}));
    let said = |link: &mut interweave_human_android_platform::ViewLink| {
        link.take().into_iter().find_map(|m| match m {
            ToView::Unlock(said) => Some(said),
            _ => None,
        })
    };
    service.say_unlock(&app.dir, PROFILE);
    assert_eq!(
        said(&mut link).map(|s| (s.facts, s.start)),
        Some((None, 0)),
        "no start learnt the policy"
    );
    service
        .start(ServiceLaunch {
            unlock: Some(PENDING),
            ..launch(&app)
        })
        .expect("started");
    service.say_unlock(&app.dir, PROFILE);
    let facts = UnlockFacts {
        in_force: KeyUnlock::UserPresence,
        configured: Some(KeyUnlock::BackgroundCompatible),
        pending: Some(ResealLeft::Failed(UnlockReason::Keystore)),
        restart_needs_unlock: Some(false),
    };
    assert_eq!(
        said(&mut link).map(|s| (s.facts, s.start)),
        Some((Some(facts), 1))
    );
    let _ = service.stop(GRACE);

    service.refused_locked(Some(PENDING));
    service.locked_before_start(Some(PENDING));
    service.say_unlock(&app.dir, PROFILE);
    assert_eq!(said(&mut link), None, "a lock is no start: nothing new");
    service.refused_before_start_with(Some(UnlockStatus {
        pending: Some(ResealFailure::OldKeyRemains),
        configured: Some(KeyUnlockPolicy::UserPresence),
        ..PENDING
    }));
    service.say_unlock(&app.dir, PROFILE);
    let k = said(&mut link).expect("said");
    assert_eq!(k.start, 2, "a refusal after the reseal is a start");
    assert_eq!(
        k.facts.and_then(|f| f.pending),
        Some(ResealLeft::OldKeyRemains)
    );
}

/// The Activity's check asks the person before any start, so no start
/// sets the status: the check's own locked status is kept while nothing
/// runs, and the restart diagnostic answers from it with the mode on disk
/// (#577: a lock at the check left the status `None`). A running client
/// keeps its own.
#[test]
fn a_lock_at_the_activitys_check_gives_the_locked_view_its_status() {
    let app = app();
    common::provision_first_identity(&app.dir, PROFILE);
    let service = ServiceHost::new();
    service.locked_before_start(Some(PENDING));
    assert_eq!(service.unlock_status(), Some(PENDING), "no start ran");
    assert_eq!(
        service.restart_requires_user_authentication(&app.dir, PROFILE),
        Some(false),
        "the first-run document's mode, read from disk"
    );

    service.start(launch(&app)).expect("started");
    service.locked_before_start(Some(UnlockStatus {
        pending: None,
        ..PENDING
    }));
    assert_eq!(service.unlock_status(), None, "the running start's, kept");
    let _ = service.stop(GRACE);
}

#[test]
fn a_stop_releases_the_waiter_tells_the_view_and_frees_the_profile() {
    let app = app();
    let service = Arc::new(started(&app));
    let mut link = attach(&service);
    let mut held = Vec::new();
    until(&mut link, &mut held, "listing", is_listing);

    let waiting = Arc::clone(&service);
    let waiter = std::thread::spawn(move || waiting.wait_ended());
    // The waiter is parked in the runtime before the stop asks.
    std::thread::sleep(Duration::from_millis(200));
    let stopped = service.stop(GRACE).expect("it ran");
    assert!(stopped.runtime.is_ok(), "{:?}", stopped.runtime);
    assert_eq!(
        waiter.join().expect("the waiter returned"),
        Ended::ShutdownRequested { grace: GRACE }
    );
    until(&mut link, &mut held, "the service stopping", |m| {
        matches!(m, ToView::Running(false))
    });
    assert!(!service.is_running());
    assert_eq!(service.wait_ended(), Ended::NotRunning);
    assert!(service.stop(GRACE).is_none(), "nothing left to stop");

    // The profile lock went with the runtime: the same profile starts.
    service.start(launch(&app)).expect("started again");
    until(&mut link, &mut held, "the service running again", |m| {
        matches!(m, ToView::Running(true))
    });
    until(&mut link, &mut held, "a fresh listing", is_listing);
    let _ = service.stop(GRACE);
}

/// Owner's finding P2-2, through the running service: every command the
/// hub accepted before a stop is carried out and, within the stop's
/// grace, answered before the view hears the service stopped -- none is
/// dropped unanswered -- and one sent
/// once it stopped is handed back. Whether any is still queued when the
/// close is seen is timing: with the close's drain removed this fails in
/// about two runs of five. The drain itself is held without timing by
/// facade.rs's `closing_hands_back_every_command_accepted_before_it`.
#[test]
fn a_command_accepted_before_a_stop_is_answered() {
    let app = app();
    let service = started(&app);
    let mut link = attach(&service);
    let mut held = Vec::new();
    until(&mut link, &mut held, "listing", is_listing);
    let rows: Vec<_> = (1_000..1_200)
        .map(interweave_human_ui_model::RowId::from_stored)
        .collect();
    for row in &rows {
        assert!(service.hub().command(None, Command::MarkRead(*row)).is_ok());
    }
    let _ = service.stop(GRACE).expect("it ran");
    let mut answered = std::collections::BTreeSet::new();
    let deadline = Instant::now() + WAIT;
    'heard: loop {
        let mut waiting = std::mem::take(&mut held);
        waiting.extend(link.take());
        for message in waiting {
            match message {
                ToView::Update(_, update) => match *update {
                    Update::Done(Command::MarkRead(row))
                    | Update::Failed {
                        command: Command::MarkRead(row),
                        ..
                    } => {
                        answered.insert(row);
                    }
                    _ => {}
                },
                ToView::Running(false) => break 'heard,
                _ => {}
            }
        }
        assert!(Instant::now() < deadline, "no stop within {WAIT:?}");
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(
        answered.len(),
        rows.len(),
        "every accepted command answered before the stop"
    );
    assert_eq!(
        service.hub().command(None, Command::Reopen),
        Err(Command::Reopen),
        "handed back once stopped"
    );
}

/// `human-client-android.md`, a facade past its stop: a facade whose
/// command outlasts the stop's grace is retired at the stop -- the view
/// hears that nothing runs and no command is taken -- a discard is refused
/// while its thread lives, its command is answered to no view, and when it
/// ends after the next start the new facade lists again. What the test
/// holds is the command, at the loop; the interleaving on a device is not
/// this test's. Mutations: the close not retiring; the plan and the
/// discard each not asking for a live facade; an update not asking its
/// generation; the late end not owing the view a listing.
#[test]
fn a_facade_past_its_stop_publishes_nothing_and_holds_the_store_until_it_ends() {
    use interweave_human_android_platform::StoreActionRefused;
    use interweave_human_store::key_custody::FilesystemCustody;
    let app = app();
    let service = started(&app);
    let mut link = attach(&service);
    let mut held = Vec::new();
    until(&mut link, &mut held, "listing", is_listing);
    // A plan made while nothing holds the store, to be confirmed while
    // the retired facade still does.
    let _ = service.stop(GRACE).expect("it ran");
    let plan = service
        .plan_store_discard(&app.dir, PROFILE, &FilesystemCustody)
        .expect("control: nothing holds the store");
    service.start(launch(&app)).expect("started again");
    until(&mut link, &mut held, "listing", is_listing);

    let release = service.hub().hold_commands_for_test();
    let row = interweave_human_ui_model::RowId::from_stored(4_242);
    assert!(service.hub().command(None, Command::MarkRead(row)).is_ok());
    let stopped = service.stop(GRACE).expect("it ran");
    assert!(
        !stopped.session_closed,
        "the held command outlasted the grace"
    );
    until(&mut link, &mut held, "the stop said", |m| {
        matches!(m, ToView::Running(false))
    });
    assert_eq!(
        service.hub().command(None, Command::Reopen),
        Err(Command::Reopen)
    );
    assert!(matches!(
        service.plan_store_discard(&app.dir, PROFILE, &FilesystemCustody),
        Err(StoreActionRefused::Running)
    ));
    assert!(matches!(
        service.discard_store(&app.dir, PROFILE, &FilesystemCustody, plan.confirm()),
        Err(StoreActionRefused::Running)
    ));

    service.start(launch(&app)).expect("started again");
    until(&mut link, &mut held, "the next start", |m| {
        matches!(m, ToView::Running(true))
    });
    until(&mut link, &mut held, "the next start's listing", is_listing);
    drop(release);
    // The old facade answers its command before its thread ends, and its
    // end is what lists again: an answer reaching the view comes first.
    let answers = |m: &ToView| {
        matches!(m, ToView::Update(_, u) if matches!(
            &**u,
            Update::Done(Command::MarkRead(r)) | Update::Failed { command: Command::MarkRead(r), .. }
                if *r == row
        ))
    };
    let mut seen = Vec::new();
    until(&mut link, &mut held, "the listing again", |m| {
        seen.push(answers(m));
        is_listing(m)
    });
    assert!(
        !seen.contains(&true),
        "the retired facade's answer reached the view"
    );

    let _ = service.stop(GRACE).expect("it ran");
    assert!(
        service
            .plan_store_discard(&app.dir, PROFILE, &FilesystemCustody)
            .is_ok(),
        "control: with every facade ended the discard is planned"
    );
}

/// The network callback's reports (plan section 20 step 5) are taken
/// while a start runs, without waiting for it: the callback runs on the
/// platform's thread, and a start holds the client for as long as the
/// runtime, the store and the facade take to come up.
#[test]
fn a_network_report_never_waits_on_a_start() {
    let app = app();
    common::provision_first_identity(&app.dir, PROFILE);
    let service = Arc::new(ServiceHost::new());
    let _ = service.network_report(NetworkReport::Watching);
    let done = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let begun = Arc::new(std::sync::Barrier::new(2));
    let starting = {
        let (service, done, launch) = (Arc::clone(&service), Arc::clone(&done), launch(&app));
        let begun = Arc::clone(&begun);
        std::thread::spawn(move || {
            begun.wait();
            service.start(launch).expect("started");
            done.store(true, std::sync::atomic::Ordering::SeqCst);
        })
    };
    // The start takes the client first thing and holds it for tens of
    // milliseconds at the least, and a report takes microseconds: counted
    // from a moment the start surely holds it, a report that waited on
    // the start lets none through.
    begun.wait();
    std::thread::sleep(Duration::from_millis(5));
    let mut during_the_start = 0_u32;
    let network = 1;
    // A start that panics never sets `done`, and one that never returns
    // would spin this loop for ever: end on the thread's own end, and
    // fail at a deadline rather than hang the suite.
    let start_bound = Duration::from_secs(120);
    let deadline = Instant::now() + start_bound;
    while !done.load(std::sync::atomic::Ordering::SeqCst) && !starting.is_finished() {
        assert!(
            Instant::now() < deadline,
            "the start did not return within {start_bound:?}"
        );
        let _ = service.network_report(NetworkReport::Link {
            network,
            link: Link {
                addresses: vec![std::net::Ipv4Addr::new(10, 0, 0, 5).into()],
                ..Link::default()
            },
        });
        if !done.load(std::sync::atomic::Ordering::SeqCst) {
            during_the_start += 1;
        }
    }
    starting.join().expect("the start returned");
    assert!(
        during_the_start >= 100,
        "{during_the_start} reports overlapped the start: one waited on it"
    );
    // The slot's hold on the runtime does not keep it from its stop.
    let stopped = service.stop(GRACE).expect("it ran");
    assert!(stopped.runtime.is_ok(), "{:?}", stopped.runtime);
    let _ = service.network_report(NetworkReport::Lost { network });
}

/// The level the app's platform log is set to before a start is the
/// profile's own, as the start will read it.
#[test]
fn the_log_level_is_the_profiles_and_none_without_one() {
    let app = app();
    assert_eq!(
        interweave_human_android_platform::profile_log_level(&app.dir, PROFILE),
        None,
        "no profile yet"
    );
    common::provision_first_identity(&app.dir, PROFILE);
    let paths = ProfilePaths::resolve_embedded(
        PROFILE,
        TrustBoundary::new(&app.dir).expect("the boundary"),
    )
    .expect("the paths");
    let config = std::fs::read_to_string(paths.config_file()).expect("the config");
    assert_eq!(
        interweave_human_android_platform::profile_log_level(&app.dir, PROFILE),
        Some(interweave_human_android_platform::LogLevel::Info),
        "the first-run profile names none: the default"
    );
    std::fs::write(
        paths.config_file(),
        format!("{config}\nobservability: {{ log_level: warn }}\n"),
    )
    .expect("the config written");
    assert_eq!(
        interweave_human_android_platform::profile_log_level(&app.dir, PROFILE),
        Some(interweave_human_android_platform::LogLevel::Warn)
    );
}

/// The level the platform log follows once a start ran is the one the
/// runtime loaded: a start redelivered while it runs starts nothing, so
/// a file changed since does not speak for it.
#[test]
fn the_running_log_level_is_the_one_the_runtime_loaded() {
    let app = app();
    common::provision_first_identity(&app.dir, PROFILE);
    let service = ServiceHost::new();
    assert_eq!(service.log_level(), None, "nothing runs");
    service.start(launch(&app)).expect("started");
    let paths = ProfilePaths::resolve_embedded(PROFILE, TrustBoundary::new(&app.dir).expect("b"))
        .expect("paths");
    let config = std::fs::read_to_string(paths.config_file()).expect("read");
    std::fs::write(
        paths.config_file(),
        format!("{config}\nobservability: {{ log_level: warn }}\n"),
    )
    .expect("write");
    assert_eq!(
        interweave_human_android_platform::profile_log_level(&app.dir, PROFILE),
        Some(interweave_human_android_platform::LogLevel::Warn),
        "the control: the file now names warn"
    );
    service.start(launch(&app)).expect("redelivered");
    assert_eq!(
        service.log_level(),
        Some(interweave_human_android_platform::LogLevel::Info),
        "the running runtime's level, not the file's"
    );
    let _ = service.stop(GRACE);
    assert_eq!(service.log_level(), None, "nothing runs again");
}

#[test]
fn a_profile_no_endpoint_admits_is_refused_and_leaves_nothing_running() {
    let app = app();
    let human = common::provision_first_identity(&app.dir, PROFILE);
    let paths = ProfilePaths::resolve_embedded(PROFILE, TrustBoundary::new(&app.dir).expect("b"))
        .expect("paths");
    let good = std::fs::read_to_string(paths.config_file()).expect("read");
    let bad = good.replace(
        "allowed_client_kinds: [human-client]",
        "allowed_client_kinds: []",
    );
    assert_ne!(good, bad, "the control: the document names the kind");
    std::fs::write(paths.config_file(), &bad).expect("write");

    let service = ServiceHost::new();
    assert_eq!(
        service.start(launch(&app)),
        Err(StartRefused::NoHumanEndpoint)
    );
    assert!(!service.is_running());
    // The endpoint the Android profile names for its service decides,
    // not the first entry open to the kind; one that names no enabled
    // entry is refused by the profile's own validation, before the kind.
    let phone = interweave_test_support::endpoint_keys::endpoint_id("phone");
    let elsewhere = good.replace(
        &format!("\n    endpoint: {}\n", human.as_str()),
        &format!("\n    endpoint: {}\n", phone.as_str()),
    );
    assert_ne!(
        good, elsewhere,
        "the control: the document names the service's endpoint"
    );
    std::fs::write(paths.config_file(), &elsewhere).expect("write");
    assert!(matches!(
        service.start(launch(&app)),
        Err(StartRefused::Runtime(EmbeddedRefused::ProfileInvalid(_)))
    ));
    // Nor does another entry open to the kind stand in for it.
    let other = bad.replace(
        "discovery:",
        &format!(
            "    - key: {}.key\n      alias: other\n      enabled: true\n      \
             advertise: false\n      allowed_client_kinds: [human-client]\ndiscovery:",
            interweave_test_support::endpoint_keys::endpoint_id("other").as_str()
        ),
    );
    assert_ne!(bad, other, "the control: the second entry was added");
    std::fs::write(paths.config_file(), &other).expect("write");
    assert_eq!(
        service.start(launch(&app)),
        Err(StartRefused::NoHumanEndpoint)
    );
    assert!(!service.is_running());
    // The runtime it started was stopped: its lock is free again.
    std::fs::write(paths.config_file(), &good).expect("write");
    service
        .start(launch(&app))
        .expect("starts once the profile admits it");
    let _ = service.stop(GRACE);
}

/// The availability the Service decides on: the first-run profile's
/// default, foreground-only (ADR-0041: staying reachable is an opt-in),
/// and the profile's own field when it says stay-reachable.
#[test]
fn the_availability_is_the_profiles() {
    let app = app();
    let service = started(&app);
    assert_eq!(
        service.availability(),
        Some(AvailabilityMode::ForegroundOnly)
    );
    let _ = service.stop(GRACE);
    assert_eq!(service.availability(), None, "nothing runs");

    let paths = ProfilePaths::resolve_embedded(PROFILE, TrustBoundary::new(&app.dir).expect("b"))
        .expect("paths");
    let text = std::fs::read_to_string(paths.config_file()).expect("read");
    let reachable = text.replace(
        "\n  android:\n",
        "\n  android:\n    availability_mode: stay-reachable\n",
    );
    assert_ne!(text, reachable, "the control: the document was changed");
    std::fs::write(paths.config_file(), reachable).expect("write");
    service.start(launch(&app)).expect("started");
    assert_eq!(
        service.availability(),
        Some(AvailabilityMode::StayReachable)
    );
    let _ = service.stop(GRACE);
}

/// A runtime that ends on its own releases the Service's wait with that
/// outcome, not as a request; the stop after it releases the profile.
#[test]
fn a_runtime_that_ends_on_its_own_is_said_as_its_end() {
    let app = app();
    let service = Arc::new(started(&app));
    let waiting = Arc::clone(&service);
    let waiter = std::thread::spawn(move || waiting.wait_ended());
    std::thread::sleep(Duration::from_millis(200));
    service.end_runtime_for_test();
    assert_eq!(
        waiter.join().expect("the waiter returned"),
        Ended::RuntimeEnded
    );
    let stopped = service.stop(GRACE).expect("it ran");
    assert!(stopped.runtime.is_ok(), "{:?}", stopped.runtime);
    service
        .start(launch(&app))
        .expect("a fresh start after the end");
    let _ = service.stop(GRACE);
}

/// The person's Stay-reachable choice moves the effective availability,
/// and the Service's wait answers the new mode; removing the choice
/// brings the authored default back (ADR-0041 A 2026-10-10).
#[test]
fn the_persons_choice_changes_the_availability_and_says_so() {
    let app = app();
    let service = Arc::new(started(&app));
    assert_eq!(
        service.availability(),
        Some(AvailabilityMode::ForegroundOnly)
    );

    let waiting = Arc::clone(&service);
    let waiter = std::thread::spawn(move || waiting.wait_ended());
    std::thread::sleep(Duration::from_millis(200));
    service
        .set_availability(Some(StayReachable))
        .expect("the choice is written");
    assert_eq!(
        waiter.join().expect("the waiter returned"),
        Ended::AvailabilityChanged(AvailabilityMode::StayReachable)
    );
    assert_eq!(
        service.availability(),
        Some(AvailabilityMode::StayReachable)
    );

    // The Service restarts in the new mode; removing the choice there
    // returns to the authored default, said again.
    let _ = service.stop(GRACE);
    service.start(launch(&app)).expect("restarted");
    assert_eq!(
        service.availability(),
        Some(AvailabilityMode::StayReachable)
    );
    service
        .set_availability(None)
        .expect("the choice is removed");
    assert_eq!(
        service.wait_ended(),
        Ended::AvailabilityChanged(AvailabilityMode::ForegroundOnly)
    );
    let _ = service.stop(GRACE);
    assert!(
        service.set_availability(None).is_err(),
        "nothing to record a choice against while nothing runs"
    );
}

/// A provisioned profile is kept without writing anything: every start
/// provisions, and a data directory the app cannot write to -- full, or
/// read-only -- must not refuse a phone that already has its profile.
#[test]
fn a_provisioned_profile_is_kept_without_a_write() {
    let app = app();
    provision_profile(&app.dir, PROFILE).expect("provisioned");
    let paths = ProfilePaths::resolve_embedded(PROFILE, TrustBoundary::new(&app.dir).expect("b"))
        .expect("paths");
    let dir = paths.config_dir().to_owned();
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o500)).expect("chmod");
    let probe = std::fs::File::create(dir.join("probe"));
    let kept = provision_profile(&app.dir, PROFILE);
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).expect("chmod back");
    assert!(probe.is_err(), "the control: the directory takes no write");
    kept.expect("a provisioned profile is kept");
}

#[test]
fn the_first_run_profile_is_written_once_and_never_rewritten() {
    let app = app();
    provision_profile(&app.dir, PROFILE).expect("provisioned");
    let paths = ProfilePaths::resolve_embedded(PROFILE, TrustBoundary::new(&app.dir).expect("b"))
        .expect("paths");
    let mode = std::fs::metadata(paths.config_dir())
        .expect("stat")
        .permissions()
        .mode();
    assert_eq!(
        mode & 0o777,
        0o700,
        "the configuration directory is private"
    );
    let changed = format!(
        "{}# a person's change\n",
        std::fs::read_to_string(paths.config_file()).expect("read")
    );
    std::fs::write(paths.config_file(), &changed).expect("write");
    provision_profile(&app.dir, PROFILE).expect("again");
    assert_eq!(
        std::fs::read_to_string(paths.config_file()).expect("read"),
        changed
    );
}

/// No identity's endpoint is in the directory: the app has no control
/// that would take it out (`human-client-ui.md` §13). Form 1 names no
/// endpoint at all; form 2, which the first identity's seal writes,
/// names it unadvertised.
#[test]
fn the_first_run_profile_advertises_no_endpoint() {
    let app = app();
    provision_profile(&app.dir, PROFILE).expect("form 1");
    let paths = ProfilePaths::resolve_embedded(PROFILE, TrustBoundary::new(&app.dir).expect("b"))
        .expect("paths");
    let form_1 = ProfileConfig::load(&paths).expect("form 1 loads");
    assert!(
        form_1.endpoints.entries.is_empty(),
        "form 1 names an endpoint"
    );
    let id = interweave_transport_api::EndpointId::from_ed25519_public(&[7; 32]);
    interweave_profile_config::provision::provision_identity(&paths, &id).expect("form 2");
    let form_2 = ProfileConfig::load(&paths).expect("form 2 loads");
    assert!(
        !form_2.endpoints.entries.is_empty(),
        "form 2 names the identity"
    );
    for endpoint in &form_2.endpoints.entries {
        assert!(!endpoint.advertise, "{:?} is advertised", endpoint.id);
    }
}

/// M1 writes form 1 and nothing else: no endpoint key exists before the
/// person chose Create or Restore (ADR-0067 decision 4), so the
/// Activity's identity check, which provisions before Welcome, leaves
/// the state root without one. Mutation: a key directory made by the
/// provisioning fails it.
#[test]
fn provisioning_makes_no_endpoint_key_and_names_no_identity() {
    let app = app();
    provision_profile(&app.dir, PROFILE).expect("provisioned");
    let paths = ProfilePaths::resolve_embedded(PROFILE, TrustBoundary::new(&app.dir).expect("b"))
        .expect("paths");
    assert_eq!(
        std::fs::read_to_string(paths.config_file()).expect("read"),
        interweave_profile_config::provision::embedded_document(PROFILE),
        "M1 writes form 1"
    );
    let config = ProfileConfig::load(&paths).expect("form 1 loads");
    assert_eq!(config.runtime.android.endpoint, None, "no identity named");
    for dir in [
        interweave_profile_config::endpoint_key::ENDPOINT_KEYS_DIR,
        interweave_profile_config::endpoint_key::LEGACY_IDENTITY_KEYS_DIR,
    ] {
        assert!(
            !paths.state_dir().join(dir).exists(),
            "{dir}/ exists before Create or Restore"
        );
    }
}

/// An earlier release's first-run document (the marker, `- id: human`)
/// is replaced by form 1 at the next provisioning, which every start
/// runs before any load, and only once: what it wrote is kept after.
/// The same text without the marker is the person's, and stays.
/// Mutation: the early return on an existing file restored fails the
/// replacement; a replacement on every call fails the second read.
#[test]
fn an_earlier_releases_document_is_replaced_once_by_form_1() {
    let app = app();
    let paths = ProfilePaths::resolve_embedded(PROFILE, TrustBoundary::new(&app.dir).expect("b"))
        .expect("paths");
    stand_in::provision_replacing(&app.dir, PROFILE, &earlier_release_document())
        .expect("the earlier release's document");
    assert!(
        ProfileConfig::load(&paths).is_err(),
        "the control: the loader refuses the earlier release's entry"
    );
    provision_profile(&app.dir, PROFILE).expect("provisioned");
    let form_1 = interweave_profile_config::provision::embedded_document(PROFILE);
    assert_eq!(
        std::fs::read_to_string(paths.config_file()).expect("read"),
        form_1,
        "replaced by form 1"
    );
    ProfileConfig::load(&paths).expect("form 1 loads");
    let id = interweave_transport_api::EndpointId::from_ed25519_public(&[9; 32]);
    interweave_profile_config::provision::provision_identity(&paths, &id).expect("form 2");
    let form_2 = std::fs::read_to_string(paths.config_file()).expect("read");
    provision_profile(&app.dir, PROFILE).expect("again");
    assert_eq!(
        std::fs::read_to_string(paths.config_file()).expect("read"),
        form_2,
        "form 2 is kept: the replacement happens once"
    );

    let unmarked = earlier_release_document().replacen("# Written on first run", "# Mine", 1);
    stand_in::provision_replacing(&app.dir, PROFILE, &unmarked).expect("a person's document");
    provision_profile(&app.dir, PROFILE).expect("kept");
    assert_eq!(
        std::fs::read_to_string(paths.config_file()).expect("read"),
        unmarked,
        "a document without the marker is never replaced"
    );
}

/// The document every release before ADR-0067 wrote at first run, as
/// `main` at 86627ed46 has it.
fn earlier_release_document() -> String {
    format!(
        "{}: the embedded-android
# defaults. Trust, relays and AutoNAT servers arrive through the admin
# trust surface or onboarding, not here.
schema_version: 2
profile:
  name: {PROFILE}
runtime:
  deployment: embedded-android
  android:
    endpoint: human
ipc:
  enabled: false
transport:
  listen:
    addresses: [\"/ip4/0.0.0.0/tcp/0\"]
trust:
  policy: static-allowlist
  allowed_peers: []
endpoints:
  default_direct_endpoint: human
  entries:
    - id: human
      enabled: true
      advertise: false
      allowed_client_kinds: [human-client]
discovery:
  providers:
    - type: peer-cache
      enabled: true
      priority: 10
      config: {{}}
",
        interweave_profile_config::provision::EMBEDDED_DOCUMENT_MARKER
    )
}

/// The android-e2e cases' provisioning replaces what is there -- the
/// host names each start's profile -- where the app's own never does,
/// and it writes under the same private directory.
#[test]
fn the_cases_provisioning_replaces_the_profile_where_the_apps_keeps_it() {
    let app = app();
    provision_profile(&app.dir, PROFILE).expect("provisioned");
    stand_in::provision_replacing(&app.dir, PROFILE, "# the host's profile\n").expect("replaced");
    let paths = ProfilePaths::resolve_embedded(PROFILE, TrustBoundary::new(&app.dir).expect("b"))
        .expect("paths");
    assert_eq!(
        std::fs::read_to_string(paths.config_file()).expect("read"),
        "# the host's profile\n"
    );
    // The app's own start after a case's replacement keeps what the case
    // wrote.
    provision_profile(&app.dir, PROFILE).expect("the app's start");
    assert_eq!(
        std::fs::read_to_string(paths.config_file()).expect("read"),
        "# the host's profile\n",
        "the app's provisioning rewrote the case's profile"
    );

    let fresh = self::app();
    stand_in::provision_replacing(&fresh.dir, PROFILE, "# first\n").expect("on nothing");
    let paths = ProfilePaths::resolve_embedded(PROFILE, TrustBoundary::new(&fresh.dir).expect("b"))
        .expect("paths");
    let mode = std::fs::metadata(paths.config_dir())
        .expect("stat")
        .permissions()
        .mode();
    assert_eq!(
        mode & 0o777,
        0o700,
        "the configuration directory is private"
    );
}

/// The network-denied posture (human-client-android.md, "Runtime
/// permissions and the network-denied state"): the store opens and a view
/// gets its listing, told access is withheld; no runtime runs, so there is
/// no availability and no wait, and no session ever opens. A stop, then a
/// full start, is how a grant is answered: the view hears access again
/// and the session opens.
#[test]
fn without_network_the_store_opens_and_no_runtime_runs() {
    let app = app();
    common::provision_first_identity(&app.dir, PROFILE);
    let service = ServiceHost::new();
    service
        .start_without_network(
            &app.dir,
            PROFILE,
            std::sync::Arc::new(interweave_human_store::key_custody::FilesystemCustody),
        )
        .expect("the posture starts");
    assert!(service.is_running());
    assert!(service.is_network_denied());
    assert_eq!(service.availability(), None, "no runtime: no availability");
    assert_eq!(
        service.wait_ended(),
        Ended::NotRunning,
        "no runtime to wait on"
    );
    assert_eq!(
        service.start_without_network(
            &app.dir,
            PROFILE,
            std::sync::Arc::new(interweave_human_store::key_custody::FilesystemCustody)
        ),
        Ok(()),
        "a second start changes nothing"
    );

    let mut link = attach(&service);
    let mut held = Vec::new();
    until(&mut link, &mut held, "running", |m| {
        matches!(m, ToView::Running(true))
    });
    until(&mut link, &mut held, "access withheld", |m| {
        matches!(m, ToView::NetworkAccess(false))
    });
    until(&mut link, &mut held, "the listing", is_listing);
    // Long enough for a facade with a runtime behind it to be Ready (the
    // first test's start reaches it well inside this).
    let watched = Instant::now() + Duration::from_secs(2);
    while Instant::now() < watched {
        held.extend(link.take());
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(
        !held.iter().any(is_ready),
        "no session opens without a runtime: {held:?}"
    );

    let stopped = service.stop(GRACE).expect("it ran");
    assert_eq!(stopped.runtime, Ok(0), "no runtime to stop");
    assert!(!service.is_running());

    service
        .start(launch(&app))
        .expect("the full start after a grant");
    assert!(!service.is_network_denied(), "the control: a runtime runs");
    let mut held = Vec::new();
    until(&mut link, &mut held, "access again", |m| {
        matches!(m, ToView::NetworkAccess(true))
    });
    until(&mut link, &mut held, "a ready session", is_ready);
    let _ = service.stop(GRACE);
}

/// The posture refuses what the runtime would have refused, before it
/// opens anything: here a profile that was never written.
#[test]
fn without_network_a_missing_profile_is_refused_and_nothing_runs() {
    let app = app();
    let service = ServiceHost::new();
    let refused = service.start_without_network(
        &app.dir,
        PROFILE,
        std::sync::Arc::new(interweave_human_store::key_custody::FilesystemCustody),
    );
    assert!(
        matches!(
            refused,
            Err(StartRefused::Runtime(EmbeddedRefused::ProfileInvalid(_)))
        ),
        "{refused:?}"
    );
    assert!(!service.is_running());
}

/// The posture's promise, step 3: reading and Keep are LOCAL writes and
/// work exactly as ADR-0044 defines them with no runtime -- a read
/// deletes the unread row unless it is kept, and a kept read becomes a
/// kept row.
#[test]
fn without_network_a_message_is_read_and_kept_as_with_one() {
    use interweave_human_app_core::WindowCommand;
    use interweave_human_chat_protocol::{HumanChatV2, MessageKind, encode_outbound};
    use interweave_human_store::{
        AppMessageId, HumanStore, InboundOrigin, NewInbound, StoreOptions,
    };
    use interweave_human_ui_model::{Intent, UiModel, WindowInput};
    use interweave_transport_api::MediaType;

    let app = app();
    let me = common::provision_first_identity(&app.dir, PROFILE);
    let paths = ProfilePaths::resolve_embedded(PROFILE, TrustBoundary::new(&app.dir).expect("b"))
        .expect("paths");
    // A first posture start lays the profile's directories out; the store
    // is then seeded with two unread messages while nothing holds it,
    // opened as the identity the start opens it as.
    let service = ServiceHost::new();
    service
        .start_without_network(
            &app.dir,
            PROFILE,
            std::sync::Arc::new(interweave_human_store::key_custody::FilesystemCustody),
        )
        .expect("the posture starts");
    service.stop(GRACE).expect("it ran");
    {
        let mut store = HumanStore::open_profile(
            &paths,
            &interweave_human_store::key_custody::FilesystemCustody,
            &me,
            StoreOptions::default(),
        )
        .expect("the store");
        let peer = interweave_profile_identity::ProfileIdentity::generate()
            .transport_identity()
            .expect("a PeerId");
        for serial in [1_u8, 2] {
            let envelope = HumanChatV2 {
                v: 2,
                kind: MessageKind::Text,
                app_message_id: format!("{serial:032x}"),
                text: format!("message {serial}"),
                reply_to: None,
                sent_at_ms: None,
                from_endpoint: None,
            };
            let encoded = encode_outbound(&envelope, interweave_transport_api::MAX_PAYLOAD_BYTES)
                .expect("encodes");
            store
                .commit_unread_inbound(&NewInbound {
                    app_message_id: AppMessageId::parse(envelope.app_message_id.clone())
                        .expect("id"),
                    // A direct row records the endpoint its sender asserted,
                    // as the facade writes one.
                    origin: InboundOrigin {
                        peer: peer.clone(),
                        endpoint: Some(interweave_test_support::endpoint_keys::endpoint_id(
                            "human",
                        )),
                        channel: None,
                    },
                    media_type: Some(MediaType::parse(&encoded.media_type).expect("media type")),
                    payload: encoded.bytes,
                    received_at: u64::from(serial),
                    kind: interweave_human_store::InboundKind::Text,
                })
                .expect("committed unread");
        }
    }

    service
        .start_without_network(
            &app.dir,
            PROFILE,
            std::sync::Arc::new(interweave_human_store::key_custody::FilesystemCustody),
        )
        .expect("the posture starts again");
    let mut link = attach(&service);
    let mut held = Vec::new();
    let mut model = UiModel::new();
    let mut start = None;
    until(&mut link, &mut held, "the start", |m| match m {
        ToView::Update(_, u) => match &**u {
            Update::Started(s) => {
                start = Some((**s).clone());
                true
            }
            _ => false,
        },
        _ => false,
    });
    let start = start.expect("started");
    assert_eq!(start.summaries.len(), 1, "one conversation");
    assert_eq!(start.summaries[0].unread, 2, "both unread rows counted");
    let conversation = start.summaries[0].conversation.clone();
    model.started(start.pending, start.summaries, start.counted_through);
    // The conversation opened, as a person would: its page reads the rows.
    model.window_input(WindowInput::Opened(conversation));
    let mut asks = model.take_page_asks();
    assert_eq!(asks.len(), 1, "the opening's one page");
    let fetch = Command::Window(WindowCommand::FetchPage(Box::new(asks.remove(0))));
    assert!(
        service.hub().command(None, fetch).is_ok(),
        "a facade takes commands"
    );
    let mut page = None;
    until(&mut link, &mut held, "the page", |m| match m {
        ToView::Update(_, u) => match &**u {
            Update::Page(rows) => {
                page = Some((**rows).clone());
                true
            }
            _ => false,
        },
        _ => false,
    });
    let page = page.expect("paged");
    assert_eq!(page.unread.len(), 2, "both unread rows paged");
    let row_of = |text: &str| {
        page.unread
            .iter()
            .find(|r| r.envelope.text == text)
            .map(|r| r.row)
            .expect("the row")
    };
    let (kept_row, read_row) = (row_of("message 1"), row_of("message 2"));
    model.page_arrived(page);

    // Read both; keep one.
    for row in [kept_row, read_row] {
        assert!(
            service.hub().command(None, Command::MarkRead(row)).is_ok(),
            "a facade takes commands"
        );
        until(
            &mut link,
            &mut held,
            "the read",
            |m| matches!(m, ToView::Update(_, u) if matches!(**u, Update::Read(r) if r == row)),
        );
        model.read(row);
    }
    let keep = model
        .conversations()
        .iter()
        .flat_map(|c| model.messages(&c.key))
        .flat_map(|item| model.actions(item.key))
        .find_map(|intent| match intent {
            Intent::Keep { item, from } if from.1 == kept_row => Some(Command::Keep { item, from }),
            _ => None,
        })
        .expect("Keep offered on the read message");
    assert!(service.hub().command(None, keep).is_ok());
    until(
        &mut link,
        &mut held,
        "the keep",
        |m| matches!(m, ToView::Update(_, u) if matches!(**u, Update::Kept { .. })),
    );
    service.stop(GRACE).expect("it ran");

    let store = HumanStore::open_profile(
        &paths,
        &interweave_human_store::key_custody::FilesystemCustody,
        &me,
        StoreOptions::default(),
    )
    .expect("the store");
    assert!(
        store.unread_inbound().expect("unread").is_empty(),
        "a read deletes the unread row"
    );
    let kept = store.kept_inbound().expect("kept");
    assert_eq!(kept.len(), 1, "only the kept read survives");
    assert_eq!(kept[0].app_message_id.as_str(), format!("{:032x}", 1));
}

/// #309 F8: a view attaching to a facade that has run is told each pending
/// row's status as it is now, after its listing, without waiting for the
/// row's next attempt: the listing alone reads a pending row as a first
/// attempt ("Sending"), and the facade reports a row only when it changes.
#[test]
fn a_view_attaching_late_is_told_a_pending_rows_status_at_once() {
    use interweave_human_client_api::OutboundStatus;
    use interweave_human_ui_model::ConversationKey;

    let app = app();
    let service = started(&app);
    let mut first = attach(&service);
    let mut held = Vec::new();
    until(&mut first, &mut held, "a ready session", is_ready);
    // A peer this profile does not trust: the send needs the person and
    // the facade never retries it, so after this no event can stand in
    // for the late view's replay (#309 round 2, risk).
    let stranger = interweave_profile_identity::ProfileIdentity::generate()
        .transport_identity()
        .expect("a PeerId");
    assert!(
        service
            .hub()
            .command(
                None,
                Command::Send {
                    key: ConversationKey::Direct {
                        peer: stranger,
                        endpoint: None,
                    },
                    draft: "to nobody".to_owned(),
                }
            )
            .is_ok()
    );
    let settled = |status: &OutboundStatus| matches!(status, OutboundStatus::NeedsAttention { .. });
    let mut row = None;
    until(&mut first, &mut held, "a settled pending row", |message| {
        if let ToView::Update(_, update) = message
            && let Update::Client(ClientEvent::Outbound(outbound)) = &**update
            && settled(&outbound.status)
        {
            row = Some(outbound.row);
            return true;
        }
        false
    });
    let row = row.expect("a row");

    let mut late = attach(&service);
    let mut held = Vec::new();
    until(&mut late, &mut held, "the late view's listing", is_listing);
    let deadline = Instant::now() + Duration::from_millis(1_000);
    let told = loop {
        held.extend(late.take());
        let told = held.iter().any(|message| {
            matches!(message, ToView::Update(_, update)
                if matches!(&**update, Update::Client(ClientEvent::Outbound(o)) if o.row == row))
        });
        if told || Instant::now() > deadline {
            break told;
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    assert!(told, "the row's status came with the listing");
    service.stop(GRACE).expect("it ran");
}

/// A view attaching to a facade whose session is ready is told this
/// node's `PeerId` with its listing, as the Ready it missed would have
/// told it: Peers reads this device's own row by it.
#[test]
fn a_view_attaching_late_is_told_this_device() {
    let app = app();
    let service = started(&app);
    let mut first = attach(&service);
    let mut held = Vec::new();
    until(&mut first, &mut held, "a ready session", is_ready);
    let mut late = attach(&service);
    let mut held = Vec::new();
    until(
        &mut late,
        &mut held,
        "this device's PeerId",
        |message| matches!(message, ToView::Update(_, u) if matches!(**u, Update::ThisDevice(_))),
    );
    service.stop(GRACE).expect("it ran");
}

/// A stand-in for the Keystore's store key, sealing nothing (the secret
/// is the body) so it can be told to refuse as invalidated: what the
/// Service does with that refusal, not the Keystore, is what is tested
/// here (the Keystore is the device row's).
struct StoreKeystore {
    invalidated: std::sync::atomic::AtomicBool,
}

impl interweave_human_store::key_custody::KeyCipher for StoreKeystore {
    fn custody(&self) -> interweave_human_store::key_custody::Custody {
        interweave_human_store::key_custody::Custody::Keystore
    }

    fn seal(
        &self,
        _: &str,
        _: &[u8],
        secret: &[u8; 32],
    ) -> Result<Vec<u8>, interweave_human_store::key_custody::CipherFailure> {
        self.invalidated
            .store(false, std::sync::atomic::Ordering::SeqCst);
        Ok(secret.to_vec())
    }

    fn open(
        &self,
        _: &str,
        _: &[u8],
        sealed: &[u8],
    ) -> Result<zeroize::Zeroizing<[u8; 32]>, interweave_human_store::key_custody::CipherFailure>
    {
        if self.invalidated.load(std::sync::atomic::Ordering::SeqCst) {
            return Err(interweave_human_store::key_custody::CipherFailure::KeyInvalidated);
        }
        let secret: [u8; 32] = sealed
            .try_into()
            .map_err(|_| interweave_human_store::key_custody::CipherFailure::Unauthentic)?;
        Ok(zeroize::Zeroizing::new(secret))
    }

    fn retire(&self, _: &str) -> Result<(), interweave_human_store::key_custody::CipherFailure> {
        Ok(())
    }
}

/// ADR-0060 decision 6 on Android: an invalidated store key is its own
/// refusal, never recovery mode and never an identity condition; Discard
/// and recreate is refused while the client holds the store and, once it
/// is stopped and the person confirmed, removes the store and its key so
/// the next start recreates it.
#[test]
fn an_invalidated_store_key_refuses_the_start_and_discard_recreates_the_store() {
    use interweave_human_store::at_rest::DiscardScope;
    let app = app();
    common::provision_first_identity(&app.dir, PROFILE);
    let keystore = std::sync::Arc::new(StoreKeystore {
        invalidated: std::sync::atomic::AtomicBool::new(false),
    });
    let service = ServiceHost::new();
    service
        .start_without_network(&app.dir, PROFILE, keystore.clone())
        .expect("the first start makes the store and its key");
    assert!(matches!(
        service.plan_store_discard(&app.dir, PROFILE, &keystore),
        Err(interweave_human_android_platform::StoreActionRefused::Running)
    ));
    let _ = service.stop(GRACE);

    keystore
        .invalidated
        .store(true, std::sync::atomic::Ordering::SeqCst);
    assert_eq!(
        service.start_without_network(&app.dir, PROFILE, keystore.clone()),
        Err(StartRefused::StoreKeyInvalidated)
    );
    assert!(!service.is_running());
    // A view attached now hears which screen the refusal calls for, at
    // the hub's count: the opened first start, then this refusal.
    let mut link = service.hub().attach(Arc::new(|| {}));
    let refused = store_answers(&mut link);
    assert_eq!(
        refused,
        [(
            StoreAnswer::Refused(interweave_human_android_platform::StoreRefusal::KeyLost),
            2
        )],
        "the key-lost screen"
    );
    let health = service
        .store_health(&app.dir, PROFILE, &keystore)
        .expect("health");
    assert_eq!(
        health.key,
        interweave_human_store::at_rest::KeyPresence::Invalidated
    );

    let plan = service
        .plan_store_discard(&app.dir, PROFILE, &keystore)
        .expect("a plan");
    assert_eq!(plan.scope(), DiscardScope::Everything);
    assert!(plan.removes_key());
    let discarded = service
        .discard_store(&app.dir, PROFILE, &keystore, plan.confirm())
        .expect("discarded");
    assert_eq!(
        discarded.answered.count(),
        2,
        "the discard ends after the refusal's answer"
    );
    service
        .start_without_network(&app.dir, PROFILE, keystore.clone())
        .expect("the store is recreated under a new key");
    let opened = store_answers(&mut link);
    assert_eq!(
        opened,
        [(StoreAnswer::Opened, 3)],
        "the screen goes once a start opened the store, counted past the discard"
    );
    let _ = service.stop(GRACE);
}

/// The debug build's store hook (A16's discard): an armed refusal
/// refuses the next start's store as one that needs recovery, once, with
/// the files left as they were, so the recovery screen's discard is a
/// real one and the restart after it opens; the network start and the
/// network-denied start both meet it, and an unarmed start opens.
#[test]
fn the_store_hook_refuses_one_start_as_recovery_and_leaves_the_store() {
    use interweave_human_android_platform::StoreRefusal;
    use interweave_human_store::at_rest::DiscardScope;
    let app = app();
    // The custody the network start's launch seals the store key under.
    let custody = Arc::new(interweave_human_store::key_custody::FilesystemCustody);
    let service = started(&app);
    let _ = service.stop(GRACE);
    let mut link = service.hub().attach(Arc::new(|| {}));
    let _ = store_answers(&mut link);

    service.refuse_next_store_open();
    assert_eq!(
        service.start(launch(&app)),
        Err(StartRefused::StoreNeedsRecovery),
        "the network start meets the hook"
    );
    assert!(!service.is_running(), "and leaves nothing running");
    assert_eq!(
        store_answers(&mut link),
        [(StoreAnswer::Refused(StoreRefusal::Recovery), 2)],
        "the recovery screen"
    );
    service
        .start(launch(&app))
        .expect("once: the next start opens the same store");
    let _ = service.stop(GRACE);

    service.refuse_next_store_open();
    assert_eq!(
        service.start_without_network(&app.dir, PROFILE, custody.clone()),
        Err(StartRefused::StoreNeedsRecovery),
        "the network-denied start meets it too"
    );
    let plan = service
        .plan_store_discard(&app.dir, PROFILE, &*custody)
        .expect("the files are a store a plan reads");
    assert_eq!(plan.scope(), DiscardScope::Everything);
    service
        .discard_store(&app.dir, PROFILE, &*custody, plan.confirm())
        .expect("discarded");
    service
        .start_without_network(&app.dir, PROFILE, custody.clone())
        .expect("the discard's restart opens a new store");
    assert_eq!(
        store_answers(&mut link).last(),
        Some(&(StoreAnswer::Opened, 5))
    );
    let _ = service.stop(GRACE);
}

/// What the contacts hook said, in order: a test's own `say`.
static CONTACTS_SAID: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

fn contacts_said(line: &str) {
    CONTACTS_SAID
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .push(line.to_owned());
}

/// The debug build's contacts hook (identities section 10, acceptance 18
/// and 19 on a phone): a seed armed is written once at the next start's
/// store open -- Ada holding two routes, the second moved in from a
/// carrier that is gone, Cee one -- every route under the identity the
/// store opens as, and its line counts them; a forget armed deletes the
/// contacts it names at the next open and no other, and a start with
/// nothing armed writes nothing.
#[test]
fn the_contacts_hook_seeds_routes_at_the_next_open_and_forgets_them_by_name() {
    use interweave_human_android_platform::contacts_hook::{parse_forget, parse_seed};
    use interweave_human_store::{AcceptedCard, HumanStore, StoreOptions};
    use interweave_transport_api::TransportIdentity;
    let app = app();
    let me = common::provision_first_identity(&app.dir, PROFILE);
    let paths = ProfilePaths::resolve_embedded(PROFILE, TrustBoundary::new(&app.dir).expect("b"))
        .expect("paths");
    let custody = Arc::new(interweave_human_store::key_custody::FilesystemCustody);
    let open = || {
        HumanStore::open_profile(
            &paths,
            &interweave_human_store::key_custody::FilesystemCustody,
            &me,
            StoreOptions::default(),
        )
        .expect("the store")
    };
    let peer = || {
        interweave_profile_identity::ProfileIdentity::generate()
            .transport_identity()
            .expect("a peer id")
    };
    let (a1, a2, c1, k1) = (peer(), peer(), peer(), peer());
    let service = ServiceHost::new();
    service
        .start_without_network(&app.dir, PROFILE, custody.clone())
        .expect("the posture starts");
    service.stop(GRACE).expect("it ran");
    // A contact the case did not seed, which no forget names.
    open()
        .accept_card(
            &AcceptedCard {
                peer: &k1,
                endpoint: &me,
                name: "Kept",
                surname: None,
                identity_key: [9; 32],
                photo: None,
            },
            1,
        )
        .expect("accepted");
    let names = |store: &HumanStore| -> Vec<String> {
        let mut n: Vec<String> = store
            .contacts()
            .expect("contacts")
            .into_iter()
            .map(|c| c.display_name)
            .collect();
        n.sort();
        n
    };
    let holder = |store: &HumanStore, p: &TransportIdentity| {
        store
            .contact_for_route(p, &me)
            .expect("read")
            .map(|c| c.display_name)
    };

    let seeds = parse_seed(&format!(
        "Ada={},{};Cee={}",
        a1.as_str(),
        a2.as_str(),
        c1.as_str()
    ))
    .expect("parsed");
    service.seed_contacts_next_open(seeds, contacts_said);
    service
        .start_without_network(&app.dir, PROFILE, custody.clone())
        .expect("the seeded start");
    service.stop(GRACE).expect("it ran");
    {
        let store = open();
        assert_eq!(names(&store), ["Ada", "Cee", "Kept"], "no carrier left");
        assert_eq!(holder(&store, &a1).as_deref(), Some("Ada"));
        assert_eq!(holder(&store, &a2).as_deref(), Some("Ada"), "moved in");
        assert_eq!(holder(&store, &c1).as_deref(), Some("Cee"));
    }

    // Once: a start with nothing armed writes nothing more.
    service
        .start_without_network(&app.dir, PROFILE, custody.clone())
        .expect("a plain start");
    service.stop(GRACE).expect("it ran");
    assert_eq!(names(&open()), ["Ada", "Cee", "Kept"]);

    service.forget_contacts_next_open(parse_forget("Ada;Cee").expect("parsed"), contacts_said);
    service
        .start_without_network(&app.dir, PROFILE, custody.clone())
        .expect("the forgetting start");
    service.stop(GRACE).expect("it ran");
    assert_eq!(names(&open()), ["Kept"], "the named gone, the other kept");
    let said = CONTACTS_SAID
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    assert_eq!(
        said,
        [
            "contacts hook: 2 contacts seeded",
            "contacts hook: 2 contacts forgotten"
        ]
    );
}

/// The debug build's key hook (K, identity note section 10 item 15): an
/// armed refusal refuses the next start's store as one whose key the
/// Keystore invalidated, once, so K shows and the next start opens the
/// same store; armed after the recovery hook, it is the one met.
#[test]
fn the_key_hook_refuses_one_start_as_key_invalidated() {
    use interweave_human_android_platform::StoreRefusal;
    let app = app();
    let service = started(&app);
    let _ = service.stop(GRACE);
    let mut link = service.hub().attach(Arc::new(|| {}));
    let _ = store_answers(&mut link);

    service.refuse_next_store_open();
    service.invalidate_next_store_key();
    assert_eq!(
        service.start(launch(&app)),
        Err(StartRefused::StoreKeyInvalidated),
        "the last hook armed is met"
    );
    assert!(!service.is_running(), "and leaves nothing running");
    assert_eq!(
        store_answers(&mut link),
        [(StoreAnswer::Refused(StoreRefusal::KeyLost), 2)],
        "K"
    );
    service
        .start(launch(&app))
        .expect("once: the next start opens the same store");
    assert_eq!(
        store_answers(&mut link).last(),
        Some(&(StoreAnswer::Opened, 3))
    );
    let _ = service.stop(GRACE);
}

fn is_degraded(message: &ToView) -> bool {
    matches!(
        message,
        ToView::Update(_, u)
            if matches!(**u, Update::Client(ClientEvent::Session(SessionState::StorageDegraded)))
    )
}

/// The debug build's writes hook (migration notice acceptance item 9): a
/// running session's store refuses every write, the session degrades by
/// the facade's own tick and says `StorageDegraded`, and the hook ends
/// with the run: nothing to refuse while stopped, and the next start's
/// store is writable and ready. Mutation: `refuse_writes_now` without the
/// store's call leaves no `StorageDegraded` within the wait; `stop`
/// without `drop_store_hook` leaves the old connection's handle alive, so
/// the hook still answers `true` after the stop.
#[test]
fn the_writes_hook_degrades_the_running_session_and_ends_with_the_run() {
    let app = app();
    let service = started(&app);
    let mut link = attach(&service);
    let mut held = Vec::new();
    until(&mut link, &mut held, "ready", is_ready);

    assert!(service.refuse_writes_now(), "a store is open");
    until(&mut link, &mut held, "storage degraded", is_degraded);

    let _ = service.stop(GRACE);
    assert!(
        !service.refuse_writes_now(),
        "no store is open once the run has stopped"
    );
    service.start(launch(&app)).expect("the next start opens");
    let mut held = Vec::new();
    let mut link = attach(&service);
    until(&mut link, &mut held, "ready", is_ready);
    assert!(
        !held.iter().any(is_degraded),
        "the next start's store is writable"
    );
    let _ = service.stop(GRACE);
}

/// The store answers a view took from `link`, with the hub's count.
fn store_answers(link: &mut ViewLink) -> Vec<(StoreAnswer, u64)> {
    link.take()
        .into_iter()
        .filter_map(|m| match m {
            ToView::Store(answer, generation) => Some((answer, generation.count())),
            _ => None,
        })
        .collect()
}

/// A start refused for a reason no store screen shows answers so, never
/// as an opened store, whether the host refused it -- here no profile --
/// or the platform side did before reaching it (#377 review r3,
/// pre-existing); a start while the client runs answers nothing new.
#[test]
fn a_start_refused_elsewhere_answers_so_and_never_as_an_opened_store() {
    let app = app();
    let keystore = std::sync::Arc::new(StoreKeystore {
        invalidated: std::sync::atomic::AtomicBool::new(false),
    });
    let service = ServiceHost::new();
    let mut link = service.hub().attach(Arc::new(|| {}));
    assert!(store_answers(&mut link).is_empty(), "no start, no answer");
    assert!(
        service
            .start_without_network(&app.dir, PROFILE, keystore.clone())
            .is_err(),
        "no profile"
    );
    service.refused_before_start();
    assert_eq!(
        store_answers(&mut link),
        [
            (StoreAnswer::OtherRefusal, 1),
            (StoreAnswer::OtherRefusal, 2)
        ]
    );

    common::provision_first_identity(&app.dir, PROFILE);
    service
        .start_without_network(&app.dir, PROFILE, keystore.clone())
        .expect("started");
    service
        .start_without_network(&app.dir, PROFILE, keystore.clone())
        .expect("a start while running does nothing");
    service.refused_before_start();
    assert_eq!(
        store_answers(&mut link),
        [(StoreAnswer::Opened, 3)],
        "the second start and the late refusal changed nothing"
    );
    let _ = service.stop(GRACE);
}

/// A start refused until the person authenticates answers `Locked`, not
/// a refusal elsewhere: a discard's notice waits for the start Unlock
/// runs (unlock note §11, A16). It sets the locked view's status, and a
/// late one while the client runs changes nothing.
#[test]
fn a_start_refused_for_the_person_answers_locked() {
    let app = app();
    common::provision_first_identity(&app.dir, PROFILE);
    let service = ServiceHost::new();
    let mut link = service.hub().attach(Arc::new(|| {}));
    service.refused_locked(Some(PENDING));
    assert_eq!(store_answers(&mut link), [(StoreAnswer::Locked, 1)]);
    assert_eq!(service.unlock_status(), Some(PENDING), "the locked status");

    let held = UnlockStatus {
        pending: None,
        ..PENDING
    };
    service
        .start(ServiceLaunch {
            unlock: Some(held),
            ..launch(&app)
        })
        .expect("started");
    let _ = store_answers(&mut link);
    service.refused_locked(Some(PENDING));
    assert!(
        store_answers(&mut link).is_empty(),
        "a late refusal while the client runs answers nothing"
    );
    assert_eq!(
        service.unlock_status(),
        Some(held),
        "and keeps the running start's"
    );
    let _ = service.stop(GRACE);
}

/// The first run with the first identity's key sealed under `keystore`,
/// as onboarding seals it before form 2 names it; its id.
fn keystore_first_identity(
    app_data_dir: &std::path::Path,
    keystore: &StoreKeystore,
) -> interweave_transport_api::EndpointId {
    common::provision_first_identity_with(app_data_dir, PROFILE, |paths| {
        interweave_human_store::identity_key::create(paths, keystore)
            .expect("the key sealed")
            .endpoint()
            .clone()
    })
}

/// The identity in front as the first windowed start after a start
/// reports it.
fn listed_identity(service: &ServiceHost) -> Option<interweave_human_ui_model::IdentityView> {
    let mut link = attach(service);
    let mut held = Vec::new();
    let mut identity = None;
    until(&mut link, &mut held, "the start", |m| match m {
        ToView::Update(_, u) => match &**u {
            Update::Started(s) => {
                identity = Some(s.identity.clone());
                true
            }
            _ => false,
        },
        _ => false,
    });
    identity.expect("listed")
}

/// ADR-0063 decision 2 on Android, as ADR-0067 decision 5 left it: the
/// identity's key is sealed under the platform's custody at onboarding,
/// beside the store and outside it, and every start opens that key, the
/// same one each time; the record is the Keystore's, which the desktop's
/// filesystem floor cannot read.
#[test]
fn the_service_opens_the_identitys_key_sealed_under_the_keystore_at_every_start() {
    use interweave_human_store::identity_key::{
        self, FilesystemCustody, IdentityKeyError, IdentityKeyFileError,
    };
    let app = app();
    let keystore = std::sync::Arc::new(StoreKeystore {
        invalidated: std::sync::atomic::AtomicBool::new(false),
    });
    let sealed = keystore_first_identity(&app.dir, &keystore);
    let service = ServiceHost::new();
    service
        .start_without_network(&app.dir, PROFILE, keystore.clone())
        .expect("started");
    let first = listed_identity(&service).expect("the identity has its key");
    assert_eq!(first.endpoint, sealed, "the identity onboarding sealed");
    let _ = service.stop(GRACE);

    service
        .start_without_network(&app.dir, PROFILE, keystore.clone())
        .expect("started again");
    let again = listed_identity(&service).expect("the key opened");
    assert!(first.key.fingerprint().is_some(), "a key that opens");
    assert_eq!(again.key, first.key, "the same key");
    let _ = service.stop(GRACE);

    let paths =
        ProfilePaths::resolve_embedded(PROFILE, TrustBoundary::new(&app.dir).expect("a boundary"))
            .expect("paths");
    assert_eq!(
        identity_key::open(&paths, &first.endpoint, &FilesystemCustody).expect_err("sealed"),
        IdentityKeyFileError::Key(IdentityKeyError::SealedUnreadableHere),
        "the record is held at the Keystore's custody"
    );
}

/// #414 F3: a start that refuses the identity's key file runs with no
/// key and keeps the refusal's class for the platform log; the file is
/// left as it is, and a start that opens a key clears the refusal.
#[test]
fn a_refused_key_file_is_kept_for_the_log_and_left_as_it_is() {
    use interweave_human_store::identity_key;
    let app = app();
    let keystore = std::sync::Arc::new(StoreKeystore {
        invalidated: std::sync::atomic::AtomicBool::new(false),
    });
    keystore_first_identity(&app.dir, &keystore);
    let service = ServiceHost::new();
    service
        .start_without_network(&app.dir, PROFILE, keystore.clone())
        .expect("started");
    let first = listed_identity(&service).expect("the identity");
    assert!(first.key.fingerprint().is_some(), "a key");
    assert_eq!(service.identity_key_refused(), None);
    let _ = service.stop(GRACE);

    let paths =
        ProfilePaths::resolve_embedded(PROFILE, TrustBoundary::new(&app.dir).expect("a boundary"))
            .expect("paths");
    let file = identity_key::key_path(&paths, &first.endpoint);
    let good = std::fs::read(&file).expect("read");
    std::fs::write(&file, "not a record\n").expect("overwrite");
    service
        .start_without_network(&app.dir, PROFILE, keystore.clone())
        .expect("started with no key");
    assert_eq!(
        listed_identity(&service).expect("the identity").key,
        interweave_human_ui_model::OwnKey::Unusable(interweave_human_app_core::KeyProblem::Damaged),
        "no key, nothing signed, and its page says why"
    );
    assert_eq!(
        service.identity_key_refused(),
        Some(interweave_human_app_core::KeyProblem::Damaged)
    );
    let _ = service.stop(GRACE);
    assert_eq!(
        std::fs::read(&file).expect("read"),
        b"not a record\n",
        "left as it is"
    );

    std::fs::write(&file, &good).expect("restore");
    service
        .start_without_network(&app.dir, PROFILE, keystore.clone())
        .expect("started");
    assert_eq!(service.identity_key_refused(), None, "cleared");
    let _ = service.stop(GRACE);
}

/// The start without network reaches no embedded host, so it finishes M3
/// itself: form 1 beside one sealed first key (onboarding sealed it and
/// was cut short before writing form 2) starts on that key's identity
/// and leaves form 2; the control, form 1 with no key, is still refused.
#[test]
fn a_start_without_network_finishes_m3_beside_one_sealed_key() {
    use interweave_profile_config::endpoint_key;
    use interweave_profile_config::provision::embedded_identity_document;
    let control = app();
    provision_profile(&control.dir, PROFILE).expect("form 1");
    let service = ServiceHost::new();
    assert!(
        service
            .start_without_network(
                &control.dir,
                PROFILE,
                Arc::new(interweave_human_store::key_custody::FilesystemCustody),
            )
            .is_err(),
        "form 1 with no key does not start"
    );

    let app = app();
    provision_profile(&app.dir, PROFILE).expect("form 1");
    let paths = ProfilePaths::resolve_embedded(PROFILE, TrustBoundary::new(&app.dir).expect("b"))
        .expect("paths");
    let id = endpoint_key::mint_filesystem(&paths).expect("a sealed first key");
    let service = ServiceHost::new();
    service
        .start_without_network(
            &app.dir,
            PROFILE,
            Arc::new(interweave_human_store::key_custody::FilesystemCustody),
        )
        .expect("form 1 beside one key starts");
    service.stop(GRACE).expect("it ran");
    assert_eq!(
        std::fs::read_to_string(paths.config_file()).expect("config"),
        embedded_identity_document(PROFILE, &id),
        "form 2 names the key's id"
    );
}

/// With no endpoint overlay the Service holds a roster of the first
/// identity alone (plan section 30 step 3), which behaves as `main`'s lone facade
/// did: a command naming no identity runs as the one in front and is
/// answered under it; one naming an identity not held is not run, and
/// answers nothing; a switch to the identity in front changes nothing and
/// says nothing for the log. The last-front row names the first identity,
/// written by the start that read none (STATE.md, A 2026-12-18); that a
/// switch to the front writes nothing is not observable here, the row
/// naming the front already, and is pinned at app-core's
/// `set_front_swaps_and_writes_the_row_and_an_unchanged_front_writes_nothing`.
/// Mutations: an unheld command run as the front fails the `stranger`
/// assert; app-core `Roster::new` without its start's write fails the
/// last-front assert.
#[test]
fn the_first_identity_alone_runs_as_the_front_and_a_switch_to_it_writes_nothing() {
    use interweave_human_app_core::Crossing;
    use interweave_human_ui_model::RowId;

    let app = app();
    common::provision_first_identity(&app.dir, PROFILE);
    let service = ServiceHost::new();
    service
        .start_without_network(
            &app.dir,
            PROFILE,
            Arc::new(interweave_human_store::key_custody::FilesystemCustody),
        )
        .expect("the posture starts");
    let mut link = attach(&service);
    let mut held = Vec::new();
    let mut said = None;
    until(&mut link, &mut held, "the identities held", |m| {
        if let ToView::Held(h) = m {
            said = Some(h.clone());
            return true;
        }
        false
    });
    let said = said.expect("held");
    assert_eq!(said.held, vec![said.front.clone()], "the first alone");
    let front = said.front;
    until(&mut link, &mut held, "the listing", is_listing);

    let stranger = interweave_test_support::endpoint_keys::endpoint_id("stranger");
    let (unheld, asked) = (RowId::from_stored(2_000), RowId::from_stored(1_000));
    assert!(
        service
            .hub()
            .command(Some(stranger), Command::MarkRead(unheld))
            .is_ok()
    );
    assert!(service.hub().cross(Crossing::Front(front.clone())).is_ok());
    assert!(
        service
            .hub()
            .command(None, Command::MarkRead(asked))
            .is_ok()
    );
    let answered = |message: &ToView| match message {
        ToView::Update(identity, update) => match &**update {
            Update::Done(Command::MarkRead(row))
            | Update::Failed {
                command: Command::MarkRead(row),
                ..
            } => Some((identity.clone(), *row)),
            _ => None,
        },
        _ => None,
    };
    let mut seen = Vec::new();
    until(&mut link, &mut held, "the front's answer", |m| {
        let one = answered(m);
        seen.extend(one.clone());
        one.is_some_and(|(_, row)| row == asked)
    });
    // Carried out in the order sent: the unheld command, had it run,
    // was answered before this one.
    assert_eq!(seen, vec![(front.clone(), asked)], "stranger: not run");
    service.stop(GRACE).expect("it ran");

    assert!(service.take_facade_notes().is_empty(), "nothing said");
    let paths = ProfilePaths::resolve_embedded(PROFILE, TrustBoundary::new(&app.dir).expect("b"))
        .expect("paths");
    let store = interweave_human_store::HumanStore::open_profile(
        &paths,
        &interweave_human_store::key_custody::FilesystemCustody,
        &front,
        interweave_human_store::StoreOptions::default(),
    )
    .expect("the store");
    assert_eq!(
        store.last_front().expect("read"),
        Some(front),
        "the start's row, naming the first"
    );
}

/// The trust tests' view of the profile on disk, from the embedded
/// host's side: the operator's list and the endpoint overlay, which the
/// client never reads except through the daemon's answers.
struct TrustFiles {
    paths: ProfilePaths,
}

type PeerSet = std::collections::BTreeSet<interweave_transport_api::TransportIdentity>;

impl TrustFiles {
    fn new(app: &App) -> Self {
        let paths =
            ProfilePaths::resolve_embedded(PROFILE, TrustBoundary::new(&app.dir).expect("b"))
                .expect("paths");
        Self { paths }
    }

    fn operator_path(&self) -> PathBuf {
        interweave_profile_config::trust_overlay::TrustOverlay::path_for(&self.paths)
    }

    fn endpoint_path(&self) -> PathBuf {
        interweave_profile_config::endpoint_overlay::EndpointOverlay::path_for(&self.paths)
    }

    /// Put `peers` on the operator's list, before a start.
    fn operator_allows(&self, peers: &[&interweave_transport_api::TransportIdentity]) {
        let mut overlay = interweave_profile_config::trust_overlay::TrustOverlay::default();
        for peer in peers {
            overlay = overlay.set(&PeerSet::new(), peer, true).expect("a change");
        }
        overlay
            .write_within(&self.operator_path(), self.paths.boundary())
            .expect("the operator's list written");
    }

    fn operator_bytes(&self) -> Option<Vec<u8>> {
        std::fs::read(self.operator_path()).ok()
    }

    /// The endpoint's own sets, inbound then outbound, as the overlay
    /// carries them: `None` while it carries none for the endpoint.
    fn own_sets(
        &self,
        endpoint: &interweave_transport_api::EndpointId,
    ) -> Option<(PeerSet, PeerSet)> {
        let config = ProfileConfig::load(&self.paths).expect("the profile loads");
        let (overlay, _) =
            interweave_profile_config::endpoint_overlay::EndpointOverlay::read_within(
                &self.endpoint_path(),
                &config.endpoints,
                self.paths.boundary(),
            )
            .expect("the endpoint overlay reads");
        overlay
            .own_sets(endpoint)
            .map(|(i, o)| (i.peers().clone(), o.peers().clone()))
    }

    fn endpoint_bytes(&self) -> Option<Vec<u8>> {
        std::fs::read(self.endpoint_path()).ok()
    }

    fn endpoint_modified(&self) -> std::time::SystemTime {
        std::fs::metadata(self.endpoint_path())
            .and_then(|m| m.modified())
            .expect("mtime")
    }
}

fn some_peer() -> interweave_transport_api::TransportIdentity {
    interweave_profile_identity::ProfileIdentity::generate()
        .transport_identity()
        .expect("a peer id")
}

/// Ask the facade for the first identity's trust and wait for its answer.
fn read_trust(service: &ServiceHost, link: &mut ViewLink, held: &mut Vec<ToView>) {
    until(link, held, "the listing", is_listing);
    service
        .hub()
        .command(None, Command::ReadTrust)
        .expect("accepted");
    let mut answer = None;
    until(link, held, "the trust read", |m| match m {
        ToView::Update(_, u) => match &**u {
            Update::TrustRead(read) => {
                answer = Some(read.clone());
                true
            }
            _ => false,
        },
        _ => false,
    });
    assert!(matches!(answer, Some(Ok(_))), "the read: {answer:?}");
}

/// ADR-0067 decision 6 on the phone: the Service's first trust read finds
/// the first identity's own set, seeded from the operator's list by the
/// seed that ran before it, observed from the profile's files and not
/// from the client's claim. Mutation: transport-client's `open` never
/// asking the seed (`seed.filter(|_| false)`) leaves no set after the
/// read and fails the `own_sets` expect.
#[test]
fn the_first_start_gives_the_first_identity_its_own_trust_set_before_its_first_read() {
    let app = app();
    let first = common::provision_first_identity(&app.dir, PROFILE);
    let files = TrustFiles::new(&app);
    let operator = some_peer();
    files.operator_allows(&[&operator]);
    assert_eq!(files.own_sets(&first), None, "none before the start");

    let service = ServiceHost::new();
    service.start(launch(&app)).expect("started");
    let mut link = attach(&service);
    let mut held = Vec::new();
    read_trust(&service, &mut link, &mut held);
    let _ = service.stop(GRACE);

    let (inbound, outbound) = files
        .own_sets(&first)
        .expect("the first identity's own set");
    assert_eq!(inbound, [operator.clone()].into(), "inbound seeded");
    assert_eq!(outbound, [operator].into(), "outbound seeded");
}

/// A later start's seed answers present and writes nothing: the endpoint
/// overlay is the same bytes and the same file after a second start and
/// trust read, though the operator's list has changed since the seed
/// copied it. Mutations: profile-config's `seed_sets` answering `Created`
/// where it answers `AlreadyPresent` rewrites the overlay (the same
/// bytes, written atomically) and fails the mtime assert; no seed at all
/// leaves no overlay for the first start and fails its expect.
#[test]
fn a_later_start_seeds_nothing_and_writes_no_trust() {
    let app = app();
    let first = common::provision_first_identity(&app.dir, PROFILE);
    let files = TrustFiles::new(&app);
    let before = some_peer();
    files.operator_allows(&[&before]);

    let service = ServiceHost::new();
    service.start(launch(&app)).expect("started");
    let mut link = attach(&service);
    let mut held = Vec::new();
    read_trust(&service, &mut link, &mut held);
    let _ = service.stop(GRACE);
    let seeded = files.endpoint_bytes().expect("the overlay the seed wrote");
    let modified = files.endpoint_modified();

    files.operator_allows(&[&before, &some_peer()]);
    service.start(launch(&app)).expect("started again");
    let mut link = attach(&service);
    let mut held = Vec::new();
    read_trust(&service, &mut link, &mut held);
    let _ = service.stop(GRACE);

    assert_eq!(files.endpoint_bytes(), Some(seeded), "nothing written");
    assert_eq!(files.endpoint_modified(), modified, "not rewritten");
    let (inbound, _) = files.own_sets(&first).expect("still its own");
    assert_eq!(
        inbound,
        [before].into(),
        "the operator's later peer is not in it"
    );
}

/// A trust write from the phone names the first identity's endpoint: its
/// own set takes the peer and the operator's list stays what it was, to
/// the byte. Mutation: `set_identity_trust` writing the endpoint-less
/// method (the operator's list) leaves the own set without the peer and
/// changes the operator's bytes, failing both asserts.
#[test]
fn a_trust_write_from_the_phone_changes_the_first_identitys_set_alone() {
    use interweave_human_ui_model::TrustChange;

    let app = app();
    let first = common::provision_first_identity(&app.dir, PROFILE);
    let files = TrustFiles::new(&app);
    let operator = some_peer();
    files.operator_allows(&[&operator]);
    let operator_before = files.operator_bytes();

    let service = ServiceHost::new();
    service.start(launch(&app)).expect("started");
    let mut link = attach(&service);
    let mut held = Vec::new();
    read_trust(&service, &mut link, &mut held);

    let added = some_peer();
    service
        .hub()
        .command(
            None,
            Command::SetTrust(TrustChange {
                peer: added.clone(),
                allowed: true,
            }),
        )
        .expect("accepted");
    until(
        &mut link,
        &mut held,
        "the trust write's answer",
        |m| matches!(m, ToView::Update(_, u) if matches!(**u, Update::TrustSet { answer: Ok(_), .. })),
    );
    let _ = service.stop(GRACE);

    let (inbound, outbound) = files.own_sets(&first).expect("its own set");
    let both: PeerSet = [operator, added].into();
    assert_eq!((inbound, outbound), (both.clone(), both), "both members");
    assert_eq!(
        files.operator_bytes(),
        operator_before,
        "the operator's list"
    );
}
