// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The command line's `identities list` beside the shipped desktop client
//! (plan §30's note of 2026-11-28, ruling 4's first condition): the list
//! reads the store's pending-add record with a read-only read that takes
//! no lock, so a desktop that starts, holds the store and writes it while
//! the list runs again and again is neither refused nor failed, and the
//! list is never refused for the desktop's lock. The record's own
//! conditions -- no id a record names printed, a store that does not open
//! said on stderr with the exit unchanged -- are `human_cli.rs`'s, against
//! the daemon alone, since a running desktop settles any record it did
//! not just write.
//!
//! What this does not prove: that a read lands inside any one statement
//! of the desktop's -- a run is placed only against the case's own
//! phases (each start, each batch of writes), not against the desktop's
//! statements -- and Android, whose store no command line reads.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::common::{Home, human, package_binary};
use crate::harness::{self as app, until_lease};
use crate::world::{Peer, envelope, two_daemons, until_rows};

/// One run of `interweave-human identities list --json` for a home, as a
/// script runs it: the environment cleared, the home's XDG roots set.
#[derive(Clone)]
struct ListRun {
    binary: std::path::PathBuf,
    roots: interweave_profile_config::XdgRoots,
    profile: String,
}

impl ListRun {
    fn of(home: &Home) -> Self {
        Self {
            binary: package_binary("interweave-human", "interweave-human-cli"),
            roots: home.roots.clone(),
            profile: home.paths.profile().to_owned(),
        }
    }

    /// One run; a run the daemon's admin socket refuses `Overloaded` --
    /// its four admin slots held, by the desktop's own short connections
    /// at its start (its status, trust, address and endpoint-list reads
    /// and its advertise assertion) beside this one -- is run again after
    /// a pause, at most [`OVERLOADED_RETRIES`] times, and counted: that is
    /// the daemon's bound, not the store's, which this case is about.
    /// The run's time is its last try's, the one whose output is judged.
    fn run(&self, overloaded: &mut usize) -> Ran {
        for _ in 0..OVERLOADED_RETRIES {
            let ran = self.run_once();
            if ran.out.status.code() == Some(1)
                && String::from_utf8_lossy(&ran.out.stderr).contains("refused: Overloaded")
            {
                *overloaded += 1;
                std::thread::sleep(Duration::from_millis(250));
                continue;
            }
            return ran;
        }
        self.run_once()
    }

    fn run_once(&self) -> Ran {
        let roots = &self.roots;
        let started = Instant::now();
        let out = std::process::Command::new(&self.binary)
            .env_clear()
            .env("XDG_CONFIG_HOME", &roots.config_home)
            .env("XDG_DATA_HOME", &roots.data_home)
            .env("XDG_STATE_HOME", &roots.state_home)
            .env("XDG_CACHE_HOME", &roots.cache_home)
            .env(
                "XDG_RUNTIME_DIR",
                roots.runtime_dir.as_deref().expect("a runtime dir"),
            )
            .args(["--profile", &self.profile, "identities", "list", "--json"])
            .stdin(std::process::Stdio::null())
            .output()
            .expect("interweave-human runs");
        Ran {
            started,
            ended: Instant::now(),
            out,
        }
    }
}

/// How many times one run is tried again for the daemon's admin bound.
const OVERLOADED_RETRIES: usize = 5;

/// A run, when its process started and ended, and what it printed.
struct Ran {
    started: Instant,
    ended: Instant,
    out: std::process::Output,
}

/// When each finished run's process was alive, shared with the case so
/// it can wait for a run before it starts the desktop and after the last
/// write.
type Finished = Arc<Mutex<Vec<(Instant, Instant)>>>;

/// Waits until a finished run satisfies `met`, for at most a minute.
async fn until_run(finished: &Finished, what: &str, met: impl Fn(Instant, Instant) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        if finished
            .lock()
            .expect("the runs")
            .iter()
            .any(|&(started, ended)| met(started, ended))
        {
            return;
        }
        assert!(Instant::now() < deadline, "no run {what} in a minute");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

/// Holds a batch after its first message until a whole run fits between
/// that message and the rest, so the batch's phase is met by placement
/// and not by the pace of the loop: a run the daemon refuses `Overloaded`
/// pauses the loop longer than a batch of writes takes on a fast host.
async fn mid_batch(finished: &Finished) {
    let delivered = Instant::now();
    until_run(finished, "inside a batch", |started, _| {
        started >= delivered
    })
    .await;
}

/// A span of the case's own that the runs must meet: some run's process
/// alive at an instant inside it.
struct Phase {
    name: &'static str,
    from: Instant,
    to: Instant,
}

impl Phase {
    fn met_by(&self, ran: &Ran) -> bool {
        ran.started <= self.to && ran.ended >= self.from
    }
}

/// Every phase and every run, in milliseconds from `t0`.
fn timeline(t0: Instant, phases: &[Phase], runs: &[Ran]) -> String {
    let ms = |at: Instant| at.saturating_duration_since(t0).as_millis();
    let phases = phases.iter().map(|phase| {
        format!(
            "phase {}: {}..{} ms",
            phase.name,
            ms(phase.from),
            ms(phase.to)
        )
    });
    let runs = runs
        .iter()
        .map(|ran| format!("run: {}..{} ms", ms(ran.started), ms(ran.ended)));
    phases.chain(runs).collect::<Vec<_>>().join("\n")
}

fn said(out: &std::process::Output) -> String {
    format!(
        "exit {:?}\nstdout:\n{}\nstderr:\n{}",
        out.status.code(),
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

/// What the desktop writes to its log when a store read or write failed
/// ("... could not be read", "... could not be listed", "... could not
/// be recorded yet"), a command failed ("<name> failed: <class>"), or the
/// store opened degraded ("storage degraded"):
/// `apps/human-desktop/tests/log_lines.rs` holds each line to its class.
/// A start refused for the store or its lock never leases, which the
/// case's own wait for the lease fails on.
const STORE_TROUBLE: [&str; 3] = ["storage degraded", "could not", " failed: "];

/// The list run in a loop from before the desktop's first start, through
/// that start (the store made), messages committed, a stop, a second
/// start (the store opened again: migration check and log truncate) and
/// more messages committed, until the last is committed. Every run exits
/// 0 and is never refused for the desktop's lock; every run from the
/// first lease on reads the record (no note) and prints the first
/// identity; both desktops lease, commit every message and log nothing of
/// a store that failed or degraded. The control is placement, not a count
/// of runs, which measures the host's speed: a run ended before the first
/// start, a run was alive during each start (start to lease) and each
/// batch of writes (lease to the batch's last row), and a run started
/// after the last row. The case waits for the first, the last and a run
/// inside each batch; a run during a start is the loop's pace alone (a
/// start took 700-850 ms here, the loop's longest gap about 620 ms).
/// Mutation: the list taking the human
/// client's lock as the data verbs do -- seen failing as the desktop's
/// start refused, "this profile's window is already open", its lease
/// never held (a run while a desktop holds the lock would exit 4).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn identities_list_runs_while_the_desktop_holds_the_store_and_writes() {
    let world = two_daemons().await;
    let lister = ListRun::of(&world.a);
    let stop = Arc::new(AtomicBool::new(false));
    let loop_stop = Arc::clone(&stop);
    let finished = Finished::default();
    let loop_finished = Arc::clone(&finished);
    let t0 = Instant::now();
    let looped = std::thread::spawn(move || {
        let mut runs = Vec::new();
        let mut overloaded = 0;
        while !loop_stop.load(Ordering::Relaxed) {
            let ran = lister.run(&mut overloaded);
            loop_finished
                .lock()
                .expect("the runs")
                .push((ran.started, ran.ended));
            runs.push(ran);
            // Paced: back to back, the runs' admin connections outran the
            // daemon's release of them and one was refused `Overloaded`
            // (seen once in seven runs of this case), a bound of the
            // daemon's admin socket and not of the store.
            std::thread::sleep(Duration::from_millis(100));
        }
        (runs, overloaded)
    });

    until_run(&finished, "before the first start", |_, _| true).await;
    let first_start = Instant::now();
    let mut first = app::start(&world.a);
    until_lease(&world.a.binding(), true, &first).await;
    let leased = Instant::now();
    let mut peer = Peer::new(&world.b);
    peer.until("B ready", || world.logs(), Peer::is_ready).await;
    for serial in 1..=5 {
        let message = envelope(serial, "while the list runs");
        peer.deliver(&world.a_peer, Some(human()), &message, || world.logs())
            .await;
        if serial == 1 {
            mid_batch(&finished).await;
        }
    }
    until_rows(&world.a, "unread_inbound", 5, || first.log()).await;
    let first_written = Instant::now();
    assert!(first.terminate().success(), "{}", first.log());

    let second_start = Instant::now();
    let mut second = app::start(&world.a);
    until_lease(&world.a.binding(), true, &second).await;
    let second_leased = Instant::now();
    for serial in 6..=10 {
        let message = envelope(serial, "while the list runs again");
        peer.deliver(&world.a_peer, Some(human()), &message, || world.logs())
            .await;
        if serial == 6 {
            mid_batch(&finished).await;
        }
    }
    until_rows(&world.a, "unread_inbound", 10, || second.log()).await;
    let second_written = Instant::now();
    // A few turns of the window's loop over what it committed, and a run
    // started after the last row.
    tokio::time::sleep(Duration::from_secs(1)).await;
    until_run(&finished, "after the last row", |started, _| {
        started >= second_written
    })
    .await;

    stop.store(true, Ordering::Relaxed);
    let (runs, overloaded) = looped.join().expect("the loop");
    // Said, so a run that met the admin bound is seen, never hidden.
    eprintln!(
        "{} runs, {overloaded} refused Overloaded and run again",
        runs.len()
    );
    assert!(second.running(), "{}", second.report());
    assert!(second.terminate().success(), "{}", second.log());

    // The control: the runs met both starts and both batches of writes.
    let phases = [
        Phase {
            name: "the first start",
            from: first_start,
            to: leased,
        },
        Phase {
            name: "the first writes",
            from: leased,
            to: first_written,
        },
        Phase {
            name: "the second start",
            from: second_start,
            to: second_leased,
        },
        Phase {
            name: "the second writes",
            from: second_leased,
            to: second_written,
        },
    ];
    eprintln!("{}", timeline(t0, &phases, &runs));
    assert!(
        runs.iter().any(|ran| ran.ended <= first_start),
        "no run before the first start"
    );
    for phase in &phases {
        assert!(
            runs.iter().any(|ran| phase.met_by(ran)),
            "no run met {}:\n{}",
            phase.name,
            timeline(t0, &phases, &runs)
        );
    }
    assert!(
        runs.iter().any(|ran| ran.started >= second_written),
        "no run after the last row"
    );
    for ran in &runs {
        assert_eq!(ran.out.status.code(), Some(0), "{}", said(&ran.out));
    }
    let human_id = human().as_str().to_owned();
    for ran in runs.iter().filter(|ran| ran.started >= leased) {
        let stderr = String::from_utf8_lossy(&ran.out.stderr);
        assert!(
            !stderr.contains("could not be read"),
            "the record read: {}",
            said(&ran.out)
        );
        let first_row = String::from_utf8_lossy(&ran.out.stdout)
            .lines()
            .next()
            .map(|line| serde_json::from_str::<serde_json::Value>(line).expect("a JSON line"));
        assert_eq!(
            first_row.as_ref().and_then(|row| row["endpoint"].as_str()),
            Some(human_id.as_str()),
            "{}",
            said(&ran.out)
        );
    }
    for log in [first.log(), second.log()] {
        assert!(log.contains("human-desktop: session"), "a live log: {log}");
        for trouble in STORE_TROUBLE {
            assert!(
                !log.contains(trouble),
                "{trouble:?} in the desktop's log:\n{log}"
            );
        }
    }
}
