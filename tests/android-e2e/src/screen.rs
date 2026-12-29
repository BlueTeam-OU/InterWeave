// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The app's own screens on a phone, stepped as a person with a keyboard
//! steps them: plan section 29 row 2 through Show, Add (by the camera's
//! Scan or by the field) and the trust step, in the app's normal process
//! rather than a case's (`app_lifecycle.rs`'s shape).
//!
//! The host cannot see the screen: Slint draws no accessibility tree on
//! Android, and Show is a secured window, so a screencap of it is black.
//! What it reads instead is the debug build's trace (ui-slint's
//! `src/trace.rs`, the `ui-trace` feature): a logcat line per change of
//! page, focus and the Peers steps' outcomes, in kinds only. A key
//! goes in by `adb shell input keyevent`; [`Screens::tab_to`] presses TAB
//! until the trace names the control, and a step waits for the outcome
//! line it expects. Nothing is pressed on a count of TABs: a TAB that
//! lands elsewhere is seen, and the step fails naming where focus was.
//!
//! Each step answers `{case, result, detail}`, as the cases do, and never
//! panics: the driver decides what a failed step means. A step done is
//! the screen's answer, never the request: a Trust reports done on
//! `block:<h>=trusted`, which the view draws only once the runtime has
//! answered the set, after writing it (`LOCAL-IPC.md`'s trust overlay), so
//! a stop after a done step loses nothing.
//!
//! What this does NOT prove: what the screen looks like or says (the
//! trace names kinds, not text or layout); what a screen reader reads
//! (none reads this tree on Android); that a person can reach a control
//! by touch; and, for the field route, Show on the other phone, whose
//! code text comes from the `own_addresses` case.

use std::process::{Command, Output};
use std::time::{Duration, Instant};

use interweave_android_e2e_cases::keys;
use serde_json::{Map, Value, json};

use crate::adb::PACKAGE;
use crate::back_run;

/// What every trace line starts with (ui-slint's `trace::PREFIX`).
pub const TRACE: &str = "ui-trace ";

/// How many TABs [`Screens::tab_to`] presses before it gives up: more
/// than any page here has controls, so a control never reached is not
/// on the page.
const TABS: usize = 40;

/// How many TABs [`Screens::read_whole`] presses before it gives up: a
/// cut row's preview of autolinks holds some 20 link controls, which
/// follow its Read the whole message and come before the next row's.
const READ_TABS: usize = 80;

/// How long a TAB's focus line may take to come.
const TAB_PATIENCE: Duration = Duration::from_secs(3);

/// How long the trace must be quiet for focus to count as settled.
const QUIET: Duration = Duration::from_millis(700);

/// The most stops a TAB cycle of a list page is read over, to see a
/// removed row gone ([`Screens::until_gone`]).
const CYCLE_STOPS: usize = 100;

/// How often the log is read while waiting.
const POLL: Duration = Duration::from_millis(250);

/// One step's answer: `{case, result, detail}`.
pub type Step = Map<String, Value>;

/// The app on one phone, by its `adb -s` serial.
pub struct Screens {
    serial: String,
    /// The adb program: `adb` on the PATH, a stand-in in this module's
    /// tests.
    program: std::ffi::OsString,
    /// The trace lines read so far since the launch cleared the log.
    seen: Vec<String>,
    /// How many of `seen` a wait has already consumed.
    read: usize,
    /// The focus key the trace last named.
    focus: String,
    /// The app's other lines on its tag (the runtime's start among
    /// them), as last read: what a failed step cannot be judged without.
    app: Vec<String>,
}

impl Screens {
    /// The app on the phone with `serial`; nothing is sent yet.
    #[must_use]
    pub fn new(serial: &str) -> Self {
        Self {
            serial: serial.to_owned(),
            program: "adb".into(),
            seen: Vec::new(),
            read: 0,
            focus: String::new(),
            app: Vec::new(),
        }
    }

    /// Start the app from nothing: force-stop it (focus survives an
    /// `am start` of a running activity, so a step never starts from
    /// where the last left focus), clear the log, launch, and wait for
    /// the conversation list to be the page the app settles on: once the
    /// trace says the start no longer waits on Connect's reads
    /// (`connect=` not-owed, settled or open). Owed and deferred are
    /// waited past within `patience`: a deferred start decides again only
    /// in a fresh model, when the service's running state changes, so a
    /// read that keeps failing ends the step naming the last phase.
    /// A phone that owes onboarding's Connect (no peer, no trust entry)
    /// settles on Connect, and the step fails saying so: every later
    /// step starts from Chats, and leaving Connect writes the profile.
    pub fn launch(&mut self, patience: Duration) -> Step {
        let name = "launch";
        if let Err(why) = self.unlocked() {
            return step(name, false, why);
        }
        let _ = self.adb(&["shell", "am", "force-stop", PACKAGE]);
        if let Err(why) = self.adb_ok(&["logcat", "-c"]) {
            return step(name, false, why);
        }
        (self.seen, self.read, self.focus, self.app) = (Vec::new(), 0, String::new(), Vec::new());
        let launched = self
            .front()
            .and_then(|()| self.wait_all(0, &["page=conversations"], patience))
            .and_then(|()| {
                self.wait_until(patience, |seen| match last_of(seen, "connect=") {
                    Some("not-owed" | "settled" | "open") => None,
                    other => Some(format!(
                        "connect= line saying the start decided (last {other:?})"
                    )),
                })
            })
            .and_then(|()| match last_of(&self.seen, "page=") {
                Some("conversations") => self.app_takes_keys(),
                Some("connect") => Err(format!(
                    "the app settled on Connect, which a phone with no peer and no trust entry owes; the driver starts from Chats and does not leave Connect, which writes the profile; {}",
                    self.where_now()
                )),
                _ => Err(format!(
                    "the app left the conversation list on its own; {}",
                    self.where_now()
                )),
            });
        self.answer(name, launched)
    }

    /// Conversations -> the app's menu -> Peers, with both lists read.
    pub fn open_peers(&mut self, patience: Duration) -> Step {
        let opened = self
            .open_menu(patience)
            .and_then(|()| self.press("app-peers", &["page=peers"], patience));
        self.answer("open_peers", opened)
    }

    /// The first Read the whole message TAB reaches whose focus key is
    /// not in `opened`, pressed, and the reader's first frame: the step
    /// carries the row's focus key as `read` and the trace's `ms`, from
    /// the press reaching the view to that frame (design/2026-11-04-
    /// long-message.md A5). What reaches the phone before the view, the
    /// key's way through `input` and the platform, is not in it.
    pub fn read_whole(&mut self, opened: &[String], patience: Duration) -> Step {
        let name = "read_whole";
        let reached = self.tab_until("a Read the whole message not yet opened", READ_TABS, |f| {
            f.starts_with("read:") && !opened.iter().any(|o| o == f)
        });
        if let Err(why) = reached {
            return step(name, false, why);
        }
        let read = self.focus.clone();
        let from = self.seen.len();
        let drawn = self
            .key("KEYCODE_ENTER")
            .and_then(|()| self.wait_all(from, &["page=reader"], patience))
            .and_then(|()| self.said(from, "reader=drawn ", patience));
        let mut out = self.timed(name, drawn);
        out.insert("read".to_owned(), Value::String(read));
        out
    }

    /// Show source, or Show formatted, in the open reader.
    pub fn reader_switch(&mut self) -> Step {
        // The switch draws no page: the next End line names the form it
        // measured, which is the check.
        let switched = self
            .tab_to("reader-source")
            .and_then(|()| self.key("KEYCODE_ENTER"))
            .and_then(|()| self.settle().map(drop));
        self.answer("reader_switch", switched)
    }

    /// End in the open reader, its list focused first, and the trace's
    /// time to the frame that shows the list at its end: the step carries
    /// `ms`, `frames`, `at-end` and the reader's `form` (A5).
    pub fn reader_end(&mut self, patience: Duration) -> Step {
        let ended = self.tab_to("reader-scroll").and_then(|()| {
            let from = self.seen.len();
            self.key("KEYCODE_MOVE_END")?;
            self.said(from, "reader=end ", patience)
        });
        self.timed("reader_end", ended)
    }

    /// The first card proposal's Accept TAB reaches, pressed, and focus
    /// settled after it. The trace has no line for a card's outcome, so
    /// the step answers that the press was taken, not what it did: the
    /// caller reads the screen.
    pub fn accept_card(&mut self, patience: Duration) -> Step {
        let pressed = self
            .press("proposal-accept:", &[], patience)
            .and_then(|()| self.settle().map(drop));
        self.answer("accept_card", pressed)
    }

    /// Back from a conversation to Chats.
    pub fn back_to_conversations(&mut self, patience: Duration) -> Step {
        let left = self.back(&["page=conversations"], patience);
        self.answer("back_to_conversations", left)
    }

    /// Back from the reader to its conversation, focus on the row's Read
    /// the whole message (section 5.4).
    pub fn close_reader(&mut self, patience: Duration) -> Step {
        let closed = self.back(&["page=conversation"], patience).and_then(|()| {
            self.settle()?;
            if self.focus.starts_with("read:") {
                Ok(())
            } else {
                Err(format!(
                    "focus left on {:?}, not a Read the whole message",
                    self.focus
                ))
            }
        });
        self.answer("close_reader", closed)
    }

    /// The first Read the whole message TAB reaches whose focus key is
    /// not in `opened`, pressed, and Back sent `after` the press whatever
    /// the reader has drawn by then: a person who leaves while it opens
    /// (design/2026-11-04-long-message.md A5). With `second`, a second
    /// Back follows the first by that long. `on_row` runs once focus is on
    /// the row, before the keys: a recording started there spans the keys
    /// and not the TABs.
    ///
    /// The keys come from one process on the phone, the androidTest APK's
    /// `KeySender` ([`back_run::sender_command`]), each press's send time
    /// read on the uptime clock as it is injected; the trace is read again
    /// from a monotonic logcat on the same clock. The step's result is
    /// [`back_run::judge`]'s verdict on `run`, `void` being neither pass
    /// nor fail, and it carries `read`; `drawn`, whether the reader's
    /// first screen was drawn before it closed; the uptimes `enter-at`,
    /// `back-at`, `back2-at`, `drawn-at`, `closed-at` and `left-at` that
    /// exist; and `back-to-close-ms` and `first-screen-shown-ms` where
    /// both ends exist. A round with one Back also needs focus back on
    /// the opened row's Open the whole message to pass; with two, focus
    /// is the chat list's. A failure of the harness itself -- the sender
    /// did not run, or the trace could not be timed -- is a fail naming
    /// it, with the sender's stdout, never judged.
    pub fn read_whole_then_back(
        &mut self,
        opened: &[String],
        after: Duration,
        second: Option<Duration>,
        run: back_run::Run,
        patience: Duration,
        on_row: impl FnOnce(),
    ) -> Step {
        let name = "read_whole_then_back";
        let reached = self.tab_until("a Read the whole message not yet opened", READ_TABS, |f| {
            f.starts_with("read:") && !opened.iter().any(|o| o == f)
        });
        if let Err(why) = reached {
            return step(name, false, why);
        }
        let read = self.focus.clone();
        on_row();
        let from = self.seen.len();
        let mut presses = vec![("ENTER", Duration::ZERO), ("BACK", after)];
        presses.extend(second.map(|gap| ("BACK", gap)));
        let pages: &[&str] = if second.is_some() {
            &["page=reader", "page=conversation", "page=conversations"]
        } else {
            &["page=reader", "page=conversation"]
        };
        let sent = self.sender(&presses);
        // A wait that runs out is not the verdict: a missing page is the
        // judge's to call fail or void. The settle lets a step past the
        // ones waited for show, so more steps than asked are seen.
        let waited = self
            .wait_all(from, pages, patience)
            .and_then(|()| self.settle().map(drop));
        let timed = self.run_trace(from);
        // The harness's own failure -- a sender that did not run, a trace
        // that cannot be timed -- is a fail naming it, never the app's
        // fail nor a void A5 would send back to ux-designer.
        let (sent_out, trace) = match (sent, timed) {
            (Ok(out), Ok(trace)) => (out, trace),
            (sent, timed) => {
                let said = sent.as_ref().ok().map(|out| format!("sender said {out:?}"));
                let why = [sent.err(), timed.err(), said]
                    .into_iter()
                    .flatten()
                    .collect::<Vec<_>>();
                let mut out = step(name, false, format!("the harness: {}", why.join("; ")));
                out.insert("read".to_owned(), Value::String(read));
                return out;
            }
        };
        let detail = match &waited {
            Err(why) => format!("{why}; sender said {sent_out:?}"),
            Ok(()) => self.where_now(),
        };
        let t = back_run::times(&back_run::sent_times(&sent_out), &trace);
        let focus_ok = second.is_some() || self.focus == read;
        let verdict = match back_run::judge(run, &t, &trace) {
            // Its own row's control, not any: a conversation of several
            // cut rows has an earlier one to land on by mistake.
            back_run::Verdict::Pass if !focus_ok => back_run::Verdict::Fail(format!(
                "focus left on {:?}, not the opened row's {read:?}",
                self.focus
            )),
            v => v,
        };
        let mut out = match verdict {
            back_run::Verdict::Pass => step(name, true, detail),
            back_run::Verdict::Fail(why) => step(name, false, format!("{why}; {detail}")),
            back_run::Verdict::Void(why) => {
                let mut out = step(name, false, format!("{why}; {detail}"));
                out.insert(keys::RESULT.to_owned(), json!(back_run::VOID));
                out
            }
        };
        out.insert("read".to_owned(), Value::String(read));
        out.insert(
            "drawn".to_owned(),
            json!(if t.drawn.is_some() { "yes" } else { "no" }),
        );
        let stamps = [
            ("enter-at", t.enter),
            ("back-at", t.back),
            ("back2-at", t.back2),
            ("drawn-at", t.drawn),
            ("closed-at", t.closed),
            ("left-at", t.left),
            ("back-to-close-ms", t.back_to_close()),
            ("first-screen-shown-ms", t.first_screen_shown()),
        ];
        for (key, at) in stamps {
            if let Some(at) = at {
                out.insert(key.to_owned(), Value::String(at.to_string()));
            }
        }
        out
    }

    /// `KeySender`'s presses sent on the phone, its stdout. It prints a
    /// line for each press, sent or not, so a sender that ended in error
    /// or printed fewer is an error carrying its stdout as well as its
    /// stderr, since its reason is printed there.
    fn sender(&self, presses: &[(&str, Duration)]) -> Result<String, String> {
        let command = back_run::sender_command(presses);
        match self.adb(&["shell", &command]) {
            Err(e) => Err(format!("adb shell {command}: {e}")),
            Ok(out) => {
                let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
                let lines = back_run::sent_times(&stdout).len();
                if out.status.success() && lines == presses.len() {
                    Ok(stdout)
                } else {
                    Err(format!(
                        "the key sender ended {}: {:?} {:?}",
                        out.status,
                        stdout.trim_end(),
                        String::from_utf8_lossy(&out.stderr).trim_end()
                    ))
                }
            }
        }
    }

    /// The trace's lines from `from` on, each with its uptime: a monotonic
    /// logcat read once and held against the raw trace already seen, so a
    /// line is never paired with another's time -- a trace line whose
    /// time cannot be read is an error ([`back_run::monotonic_trace`]),
    /// and a line in the one that is not in the other at its place is too.
    fn run_trace(&mut self, from: usize) -> Result<Vec<(u64, String)>, String> {
        self.poll()?;
        let log = self.adb_ok(&[
            "logcat",
            "-d",
            "-v",
            "threadtime",
            "-v",
            "monotonic",
            "-s",
            "interweave:I",
        ])?;
        let timed = back_run::monotonic_trace(&log)?;
        let texts: Vec<&String> = timed.iter().map(|(_, l)| l).collect();
        let seen: Vec<&String> = self.seen.iter().collect();
        if texts.len() < seen.len() || texts[..seen.len()] != seen[..] {
            return Err(format!(
                "the monotonic logcat's trace ({} lines) is not the trace seen ({} lines)",
                texts.len(),
                seen.len()
            ));
        }
        Ok(timed[from..seen.len()].to_vec())
    }

    /// Show my address, its code drawn (`show=shown`), then Back to
    /// Peers. The code's text is not read here: the screen is secured
    /// and the trace carries none of it, so the other phone's field gets
    /// it from the `own_addresses` case.
    pub fn show(&mut self, patience: Duration) -> Step {
        let shown = self
            .press("show-my-address", &["show=shown"], patience)
            .and_then(|()| self.back(&["show=closed"], patience));
        self.answer("show", shown)
    }

    /// Show my address held open for the other phone's camera: the step
    /// ends with the code drawn; [`Self::close_show`] closes it.
    pub fn hold_show(&mut self, patience: Duration) -> Step {
        let shown = self.press("show-my-address", &["show=shown"], patience);
        self.answer("hold_show", shown)
    }

    /// Back from a Show [`Self::hold_show`] left open.
    pub fn close_show(&mut self, patience: Duration) -> Step {
        let closed = self.back(&["show=closed"], patience);
        self.answer("close_show", closed)
    }

    /// Peers -> the add page, its first step.
    pub fn open_add(&mut self, patience: Duration) -> Step {
        let opened = self.press("add-address", &["page=peers-add"], patience);
        self.answer("open_add", opened)
    }

    /// Back from the add page to Peers, nothing added.
    pub fn leave_add(&mut self, patience: Duration) -> Step {
        let left = self.back(&["page=peers"], patience);
        self.answer("leave_add", left)
    }

    /// Chats -> the app's menu -> its last item, then the cards page with
    /// its title focused (identities F4): Your identities when two or
    /// more are held, the identity's own card when one is (cards section
    /// 4). The trace names the page `cards` for both, so
    /// [`Self::open_add_identity`] tells them apart by the controls TAB
    /// reaches.
    pub fn open_identities_page(&mut self, patience: Duration) -> Step {
        let opened = self.open_menu(patience).and_then(|()| {
            self.press(
                "app-own-card",
                &["page=cards", "focus=cards-title"],
                patience,
            )
        });
        self.answer("open_identities_page", opened)
    }

    /// From the page [`Self::open_identities_page`] opened, the add
    /// identity form, focus on its Name field (identities F5): by the
    /// list's Add an identity when it stands there, else by the card
    /// editor's overflow and its Add another identity (identities 6.1,
    /// 6.2). The step carries `opener`, the focus key of the control
    /// that opened the form -- `identities-add` or `own-options` --
    /// which is where Back gives focus back.
    pub fn open_add_identity(&mut self, patience: Duration) -> Step {
        let name = "open_add_identity";
        let reached = self.tab_until(
            "the list's Add an identity or the card editor's overflow",
            TABS,
            |f| f == "identities-add" || f == "own-options",
        );
        if let Err(why) = reached {
            return step(name, false, why);
        }
        let opener = self.focus.clone();
        let from = self.seen.len();
        let entered = self.key("KEYCODE_ENTER").and_then(|()| {
            if opener == "own-options" {
                // The menu's first item takes focus when it opens.
                self.wait_all(from, &["focus=own-add-another"], patience)?;
                let from = self.seen.len();
                self.key("KEYCODE_ENTER")?;
                self.wait_all(from, &["focus=add-name"], patience)
            } else {
                self.wait_all(from, &["focus=add-name"], patience)
            }
        });
        let mut out = self.answer(name, entered);
        out.insert("opener".to_owned(), Value::String(opener));
        out
    }

    /// `text` typed into the control whose focus key is `key`, which TAB
    /// reaches first. The same keys as the address field's: a lowercase
    /// letter, a digit, `/`, `.` or `-` and nothing else ([`typable`]).
    pub fn type_into(&mut self, key: &str, text: &str) -> Step {
        let name = "type_into";
        if !typable(text) {
            return step(
                name,
                false,
                format!(
                    "{text:?} holds a character `input text` would mangle or key events cannot type"
                ),
            );
        }
        let typed = self
            .tab_to(key)
            .and_then(|()| self.adb_ok(&["shell", "input", "text", text]).map(drop));
        self.answer(name, typed)
    }

    /// The control whose focus key is `key` reached by TAB and pressed
    /// with ENTER, and every one of `then` seen after the press: any
    /// control the trace names, for a case whose step has no method of
    /// its own.
    pub fn press_control(&mut self, key: &str, then: &[&str], patience: Duration) -> Step {
        let pressed = self.press(key, then, patience);
        self.answer("press_control", pressed)
    }

    /// Focus settled where it is, then TAB pressed until it returns to
    /// the key it started on, at most `limit` times: the step carries
    /// `cycle`, the focus keys visited in order from the first, space
    /// separated (a TAB that moved no focus line is `(none)`), and fails
    /// if focus never came back.
    pub fn tab_cycle(&mut self, limit: usize) -> Step {
        let name = "tab_cycle";
        let cycled = self.settle().and_then(|_| {
            let start = self.focus.clone();
            let mut visited = vec![start.clone()];
            for _ in 0..limit {
                self.key("KEYCODE_TAB")?;
                let moved = self.settle()?;
                if moved && self.focus == start {
                    return Ok((visited, true));
                }
                visited.push(if moved {
                    self.focus.clone()
                } else {
                    "(none)".to_owned()
                });
            }
            Ok((visited, false))
        });
        match cycled {
            Err(why) => step(name, false, why),
            Ok((visited, closed)) => {
                let mut out = if closed {
                    step(name, true, self.where_now())
                } else {
                    step(
                        name,
                        false,
                        format!(
                            "{limit} TABs never came back to {:?}; focus went {visited:?}",
                            visited[0]
                        ),
                    )
                };
                out.insert("cycle".to_owned(), Value::String(visited.join(" ")));
                out
            }
        }
    }

    /// The identity switch on Chats opened and its `row` (0 is the first
    /// identity) chosen: `identity-switch` focused again is the switch
    /// back in its place (identities F3), and the trace's `front=<row>`
    /// line the identity now in front (the debug build says it at the
    /// attach and at every change of the front, by its place in the held
    /// list), so the step is done only when that identity is the one the
    /// window acts as.
    pub fn switch_to(&mut self, row: usize, patience: Duration) -> Step {
        let switched = self
            .press(
                "identity-switch",
                &["focus=identity-switcher-title"],
                patience,
            )
            .and_then(|()| {
                self.press(
                    &format!("identity-row:{row}"),
                    &["focus=identity-switch"],
                    patience,
                )
            })
            .and_then(|()| self.wait_front(row, patience));
        self.answer("switch_to", switched)
    }

    /// The identity in front, by its place in the held list, as the
    /// trace last said it: `None` before the app has said one since the
    /// launch.
    #[must_use]
    pub fn identity_in_front(&self) -> Option<usize> {
        front_in(&self.seen)
    }

    /// The trace's `front=` line naming `row`, waited for: the identity
    /// in front is that one.
    pub fn front_is(&mut self, row: usize, patience: Duration) -> Step {
        let waited = self.wait_front(row, patience);
        self.answer("front_is", waited)
    }

    fn wait_front(&mut self, row: usize, patience: Duration) -> Result<(), String> {
        self.wait_until(patience, |seen| {
            (front_in(seen) != Some(row))
                .then(|| format!("front={row} (the last said: {:?})", last_of(seen, "front=")))
        })
    }

    /// The debug build's adb hook `hook` fired (`DebugHooks.kt`: `STOP`,
    /// `START`, `HOLD_ADDS`, `RELEASE_ADDS`, `RESTART`), by a broadcast
    /// to the app. Only the broadcast is checked: what the hook did is
    /// the app's own line, which the case waits for. A Service that does
    /// not run has registered no receiver, and the broadcast then goes
    /// nowhere, saying nothing.
    pub fn fire_hook(&mut self, hook: &str) -> Step {
        let action = format!("org.interweave.human.debug.{hook}");
        let fired = self
            .adb_ok(&["shell", "am", "broadcast", "-a", &action, "-p", PACKAGE])
            .and_then(|out| {
                if out.contains("Broadcast completed") {
                    Ok(())
                } else {
                    Err(format!("the broadcast of {hook} did not complete: {out}"))
                }
            });
        self.answer("fire_hook", fired)
    }

    /// [`Self::fire_hook`] with one string extra, `--es name value`: the
    /// hooks that take a text (`ARRIVE`'s identity, `SEED_CONTACTS`'
    /// and `FORGET_CONTACTS`' contacts). `value` is passed through the
    /// phone's shell in single quotes, so it may hold `;` and `,` but
    /// not a quote.
    pub fn fire_hook_with(&mut self, hook: &str, name: &str, value: &str) -> Step {
        let label = "fire_hook_with";
        if value.contains('\'') {
            return step(label, false, format!("{value:?} holds a quote"));
        }
        let action = format!("org.interweave.human.debug.{hook}");
        let quoted = format!("'{value}'");
        let fired = self
            .adb_ok(&[
                "shell",
                "am",
                "broadcast",
                "-a",
                &action,
                "-p",
                PACKAGE,
                "--es",
                name,
                &quoted,
            ])
            .and_then(|out| {
                if out.contains("Broadcast completed") {
                    Ok(())
                } else {
                    Err(format!("the broadcast of {hook} did not complete: {out}"))
                }
            });
        self.answer(label, fired)
    }

    /// Chats -> the conversation whose row TAB reaches first, drawn.
    ///
    /// For a profile whose first conversation is the case's own. A
    /// case that runs on a person's phone, under the first identity,
    /// opens its conversation by handle (`press_control` of
    /// `conversation:<handle>`): the first row there is the owner's, and
    /// opening it marks its unread messages read.
    pub fn open_conversation(&mut self, patience: Duration) -> Step {
        let opened = self.press("conversation:", &["page=conversation"], patience);
        self.answer("open_conversation", opened)
    }

    /// Chats -> the app's menu -> Contacts, the cards page with its
    /// title focused, as every cards page opens; the list's first row,
    /// `contact:0`, is the contact the client's one order puts first.
    pub fn open_contacts(&mut self, patience: Duration) -> Step {
        let opened = self.open_menu(patience).and_then(|()| {
            self.press(
                "app-contacts",
                &["page=cards", "focus=cards-title"],
                patience,
            )
        });
        self.answer("open_contacts", opened)
    }

    /// TAB pressed until focus is on `key` (a prefix ending in `:`
    /// matches any handle), nothing pressed on it: for a case that
    /// presses the control some other way than ENTER.
    pub fn reach(&mut self, key: &str) -> Step {
        let reached = self.tab_to(key);
        self.answer("reach", reached)
    }

    /// The focus key the trace last named, as the last step settled it.
    #[must_use]
    pub fn focus(&self) -> &str {
        &self.focus
    }

    /// In an open direct conversation, its options (`more-options`,
    /// `ui/app.slint`: the conversation page's overflow button), the
    /// menu's Share my card (`share-card`, `ui/app.slint` ~12269, drawn
    /// in a direct conversation: `share-offered`) and the sheet's
    /// confirm (`share-confirm`, ~13840, drawn when the card has a name
    /// and a key: otherwise the sheet offers `share-open-card`, and
    /// this step fails naming where focus went). Each control is reached
    /// by TAB and pressed with ENTER, so the step is done when the
    /// confirm was pressed and focus settled after it. The trace has no
    /// line for a card's outcome (as for [`Self::accept_card`]): the
    /// step answers that the press was taken, and the counterparty says
    /// what arrived.
    pub fn share_card(&mut self, patience: Duration) -> Step {
        let shared = self
            .press("more-options", &[], patience)
            .and_then(|()| self.press("share-card", &[], patience))
            .and_then(|()| self.press("share-confirm", &[], patience))
            .and_then(|()| self.settle().map(drop));
        self.answer("share_card", shared)
    }

    /// From Chats, a conversation with the case's own `contact` opened:
    /// the app's menu, Contacts (`app-contacts`), that contact's row
    /// (`contact:<handle>`) and its first route's
    /// Open conversation (`route-open:<handle>`), whose trace line is
    /// `page=conversation`. That route's direct conversation is opened
    /// "an empty one when nothing of it is held" (ui-slint `cards.rs`'s
    /// `open_route`), which is the new conversation of the identity in
    /// front (contact-cards 5.7.4: no flow of its own is built).
    /// The contact is a [`CaseContact`], the one row a Contacts handle
    /// can be proved to name: Contacts' handles are positions in name
    /// order, so no other row is pressed
    /// (`a_contact_is_the_cases_only_when_the_identity_held_none_before`),
    /// and Contacts is read again just before the press: a list that is
    /// not exactly that contact's row fails the step with the row
    /// unpressed ([`Self::still_sole`],
    /// `a_contact_is_pressed_only_while_it_is_the_identitys_sole_one`).
    /// Needs the identity in front to hold the contact.
    pub fn start_conversation_with_contact(
        &mut self,
        contact: &CaseContact,
        patience: Duration,
    ) -> Step {
        let handle = contact.handle();
        let started = self
            .open_menu(patience)
            .and_then(|()| {
                self.press(
                    "app-contacts",
                    &["page=cards", "focus=cards-title"],
                    patience,
                )
            })
            .and_then(|()| self.still_sole(contact))
            .and_then(|()| self.press(&format!("contact:{handle}"), &[], patience))
            .and_then(|()| self.press("route-open:", &["page=conversation"], patience));
        self.answer("start_conversation_with_contact", started)
    }

    /// In an open conversation, `text` typed into its composer
    /// (`composer`, which TAB reaches; [`typable`]: a lowercase letter, a
    /// digit, `/`, `.` or `-`, no space) and Send (`send`, `ui/app.slint`
    /// ~11125) pressed. Done when the press was taken and focus settled:
    /// the trace has no line for a message leaving, so the counterparty
    /// says whether it did.
    pub fn send_message(&mut self, text: &str, patience: Duration) -> Step {
        let name = "send_message";
        if !typable(text) {
            return step(
                name,
                false,
                format!("{text:?} holds a character key events cannot type into the composer"),
            );
        }
        let sent = self
            .tab_to("composer")
            .and_then(|()| self.adb_ok(&["shell", "input", "text", text]).map(drop))
            .and_then(|()| self.press("send", &[], patience))
            .and_then(|()| self.settle().map(drop));
        self.answer(name, sent)
    }

    /// In an open conversation, Hide conversation (`more-options`, then
    /// `hide-conversation`), and the list shown again
    /// (`page=conversations`).
    pub fn hide_conversation(&mut self, patience: Duration) -> Step {
        let hidden = self
            .press("more-options", &[], patience)
            .and_then(|()| self.press("hide-conversation", &["page=conversations"], patience));
        self.answer("hide_conversation", hidden)
    }

    /// On Contacts, the case's own `contact` opened (`contact:<handle>`),
    /// its app bar's overflow (`contact-options`) and the menu's Delete
    /// contact (`contact-delete`), which deletes at once, and the handle
    /// gone from the list: the app stays on Contacts after a delete. Only a [`CaseContact`] is
    /// deleted: Contacts' handles are positions in name order, and a
    /// position under an identity that held contacts before can be the
    /// owner's
    /// (`a_contact_is_the_cases_only_when_the_identity_held_none_before`);
    /// and Contacts is read again just before the press, a list that is
    /// not exactly that contact's row failing the step with nothing
    /// pressed ([`Self::still_sole`],
    /// `a_contact_is_pressed_only_while_it_is_the_identitys_sole_one`).
    pub fn delete_contact(&mut self, contact: &CaseContact, patience: Duration) -> Step {
        let handle = contact.handle();
        let deleted = self
            .still_sole(contact)
            .and_then(|()| self.press(&format!("contact:{handle}"), &[], patience))
            .and_then(|()| self.press("contact-options", &[], patience))
            .and_then(|()| self.press("contact-delete", &[], patience))
            .and_then(|()| self.settle().map(drop))
            .and_then(|()| self.until_gone("contact:", handle, patience));
        self.answer("delete_contact", deleted)
    }

    /// On Peers, the row `handle`'s menu (`row-menu:<handle>`), its
    /// Remove (`row-remove:<handle>`), and the row gone from the page: a
    /// Remove the model drops, or one the daemon refuses or fails, leaves
    /// the row drawn, and the step fails naming what the page shows.
    pub fn remove_peer_row(&mut self, handle: &str, patience: Duration) -> Step {
        let removed = self
            .press(&format!("row-menu:{handle}"), &[], patience)
            .and_then(|()| self.press(&format!("row-remove:{handle}"), &[], patience))
            .and_then(|()| self.settle().map(drop))
            .and_then(|()| self.until_gone("row-menu:", handle, patience));
        self.answer("remove_peer_row", removed)
    }

    /// On Contacts, the handles of its rows (`contact:<handle>`), read by
    /// one TAB cycle like [`Self::held_handles`], from a list the app has
    /// read: a cycle holding Try again (`contacts-try-again`, drawn while
    /// the contacts are unread) fails, and so does one with no row and no
    /// `contacts-empty` heading (the progress row of a read still running
    /// is no focus stop); `a_contacts_read_is_one_the_app_answered` pins
    /// that parse. `ui/app.slint` draws the heading whenever the model's
    /// contacts state is `Read` with no row, and `Read` is also the state
    /// of an identity's model before its start has arrived. So an empty
    /// answer means no contact held once the identity has started: the
    /// cases read an identity after its switch or launch has settled, and
    /// nothing here tells a started identity from one still starting.
    ///
    /// # Errors
    /// The cycle's own failure, or the list not read, naming its controls.
    pub fn read_contacts(
        &mut self,
        limit: usize,
    ) -> Result<std::collections::BTreeSet<String>, String> {
        self.read_cycle(limit)
            .and_then(|cycle| contacts_answered(&cycle))
    }

    /// On Contacts, the list read again ([`Self::read_contacts`]) and
    /// `Ok` when it is exactly `contact`'s row: what a press of that row
    /// waits on, since a row added under the identity after
    /// [`CaseContact::sole`] proved it would move the positions
    /// (`a_contact_is_pressed_only_while_it_is_the_identitys_sole_one`).
    fn still_sole(&mut self, contact: &CaseContact) -> Result<(), String> {
        let held = self.read_contacts(CYCLE_STOPS)?;
        let handle = contact.handle();
        if held.len() == 1 && held.contains(handle) {
            return Ok(());
        }
        Err(format!(
            "contact:{handle} is no longer the identity's sole contact: Contacts holds {held:?}, \
             so its position may name another row; nothing pressed; {}",
            self.where_now()
        ))
    }

    /// The handles of the controls whose focus key is `prefix` followed
    /// by a handle (`row-menu:`, `contact:`, `conversation:`, `remove:`)
    /// on the page in front, read by one TAB cycle of at most `limit`
    /// stops. A handle is the view's number for a drawn control, not a
    /// peer's name. On Chats, Trust and Peers (`conversation:`,
    /// `remove:`, `row-menu:`) within one launch it is given to one row
    /// and not given again (ui-slint `Handles`,
    /// `a_handle_is_given_once_even_after_its_key_is_dropped`), so a case
    /// compares counts, or sets taken in the same launch. Chats' and
    /// Trust's are the row's under its identity (`IdentityHandles`); a
    /// Peers row is the profile's, the same under every identity, and
    /// keeps its handle across a switch and back to an identity that has
    /// not read Peers or holds an older read without the row, as row 0 does
    /// when the host is added under row 1 (`AddressHandles`,
    /// `a_rows_handle_survives_an_identity_that_has_not_read_peers`,
    /// `a_rows_handle_survives_an_identity_holding_an_older_read`).
    /// Contacts' `contact:` handles are not `Handles`: each is the row's position
    /// in name order (ui-slint `cards.rs`, `render_contacts`), so a set
    /// difference there names the last position, not the new row, and a
    /// contact is acted on only as a [`CaseContact`]
    /// (`a_contact_is_the_cases_only_when_the_identity_held_none_before`).
    ///
    /// # Errors
    /// The cycle's own failure: focus did not come back.
    pub fn held_handles(
        &mut self,
        prefix: &str,
        limit: usize,
    ) -> Result<std::collections::BTreeSet<String>, String> {
        self.read_cycle(limit)
            .map(|cycle| handles_in(&cycle, prefix))
    }

    /// The focus keys of one TAB cycle of the page in front, space
    /// separated ([`Self::tab_cycle`]'s `cycle`), for [`Self::held_handles`]
    /// and a failure that names what the page shows.
    ///
    /// # Errors
    /// The cycle's own failure: focus did not come back.
    fn read_cycle(&mut self, limit: usize) -> Result<String, String> {
        // One TAB first, so the cycle starts on the page in front: the
        // focus a page opens with can still read as the control that
        // opened it on another page (`app-trust` from the menu, the
        // Pixel 9a, 2026-12-10), and a cycle from there does not close.
        //
        // Up to three reads, 3 s apart: a control that leaves the page
        // while the cycle runs -- a snackbar's `undo`, gone after a
        // delete's few seconds (the Pixel 9a, 2026-12-10) -- leaves a
        // cycle that does not come back to its start, and the next read
        // starts on the page as it settled.
        let mut cycle = Step::new();
        for attempt in 0..3 {
            if attempt > 0 {
                std::thread::sleep(Duration::from_secs(3));
            }
            self.key("KEYCODE_TAB")?;
            cycle = self.tab_cycle(limit);
            if cycle.get(keys::RESULT).and_then(Value::as_str) == Some(keys::PASS) {
                break;
            }
        }
        if cycle.get(keys::RESULT).and_then(Value::as_str) != Some(keys::PASS) {
            return Err(format!("{cycle:?}"));
        }
        Ok(cycle
            .get("cycle")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned())
    }

    /// The page's `prefix` controls read again, a second apart, until
    /// `handle` is not among them: what says a removal took. Fails once
    /// `patience` has passed with it still drawn, naming every control
    /// the page showed at the last read.
    fn until_gone(&mut self, prefix: &str, handle: &str, patience: Duration) -> Result<(), String> {
        let deadline = Instant::now() + patience;
        loop {
            let cycle = self.read_cycle(CYCLE_STOPS)?;
            if !handles_in(&cycle, prefix).contains(handle) {
                return Ok(());
            }
            if Instant::now() >= deadline {
                return Err(format!(
                    "{prefix}{handle} still drawn {patience:?} after its removal; the page's controls: {cycle}; {}",
                    self.where_now()
                ));
            }
            std::thread::sleep(Duration::from_secs(1));
        }
    }

    /// The page the trace last named (`page=<kind>`), `None` before any.
    #[must_use]
    pub fn page(&self) -> Option<&str> {
        last_of(&self.seen, "page=")
    }

    /// On Trust (Settings) of the identity in front, the row `handle`'s
    /// Remove (`remove:<handle>`), the dialog's first focus Do not change
    /// (`trust-cancel`), its confirm (`trust-confirm`), and the row gone
    /// from the page: a refused or failed removal leaves the row drawn,
    /// and the step fails naming what the page shows. The handle is the
    /// caller's, found by difference ([`the_one_new`]) within one launch,
    /// where a handle stands for one peer and is not given again.
    pub fn remove_trust_row(&mut self, handle: &str, patience: Duration) -> Step {
        let removed = self
            .press(
                &format!("remove:{handle}"),
                &["focus=trust-cancel"],
                patience,
            )
            .and_then(|()| self.press("trust-confirm", &[], patience))
            .and_then(|()| self.settle().map(drop))
            .and_then(|()| self.until_gone("remove:", handle, patience));
        self.answer("remove_trust_row", removed)
    }

    /// The field route: `line` typed into the address field (one line:
    /// `input text` types no newline, and the field splits on newlines
    /// alone), Add pressed, the add answered `added` and its trust step
    /// drawn. A note the add page shows instead -- a refusal, a failure
    /// -- or another result (`unchanged`, `checked`) ends the wait at
    /// once, named.
    pub fn add_by_field(&mut self, line: &str, patience: Duration) -> Step {
        let name = "add_by_field";
        if !typable(line) {
            return step(
                name,
                false,
                format!(
                    "{line:?} holds a character `input text` would mangle or key events \
                     cannot type (a capital or a shifted symbol: Slint 1.18.1's limit, \
                     not yet measured on 1.19.1)"
                ),
            );
        }
        let added = self
            .tab_to("address-field")
            .and_then(|()| self.adb_ok(&["shell", "input", "text", line]).map(drop))
            .and_then(|()| self.tab_to("add-action"))
            .and_then(|()| {
                let from = self.seen.len();
                self.key("KEYCODE_ENTER")?;
                self.wait_answer(
                    from,
                    &["add=added lines=1", "page=peers-add-trust"],
                    patience,
                )
            });
        self.answer(name, added)
    }

    /// The paste route, for an address whose capitals the keys cannot
    /// type: with the address on the clipboard (`OwnersClip`), the address
    /// field reached and Ctrl+V sent (`counterparty::paste_shell`), Add
    /// pressed, the add answered `added` and its trust step drawn. The
    /// chord's own line must say `sent` (API 30's `KeySender`); an empty
    /// field would trace `note=address-needed` and a bare `PeerId`
    /// `note=refused:grammar`, which end the wait named.
    pub fn add_by_paste(&mut self, patience: Duration) -> Step {
        let pasted = self.paste_and_add("added", patience);
        self.answer("add_by_paste", pasted)
    }

    /// [`Self::add_by_paste`] for an address the profile already holds
    /// under another identity: peers are profile-level, one per address,
    /// so the add answers `unchanged` and still draws the trust step
    /// (trust is per identity). Any other answer fails.
    pub fn add_by_paste_held(&mut self, patience: Duration) -> Step {
        let pasted = self.paste_and_add("unchanged", patience);
        self.answer("add_by_paste_held", pasted)
    }

    fn paste_and_add(&mut self, kind: &str, patience: Duration) -> Result<(), String> {
        self.adb_ok(&["shell", "getprop", "ro.build.version.sdk"])
            .and_then(|out| crate::counterparty::sdk_level(&out))
            .and_then(|sdk| {
                self.tab_to("address-field")?;
                let mut args = vec!["shell".to_owned()];
                args.extend(crate::counterparty::paste_shell(sdk));
                let args: Vec<&str> = args.iter().map(String::as_str).collect();
                let out = self.adb_ok(&args)?;
                if !crate::counterparty::keeps_app_running(sdk) {
                    crate::counterparty::paste_sent(&out)?;
                }
                self.tab_to("add-action")?;
                let from = self.seen.len();
                self.key("KEYCODE_ENTER")?;
                self.wait_answer_as(
                    from,
                    kind,
                    &[&format!("add={kind} lines=1"), "page=peers-add-trust"],
                    patience,
                )
            })
    }

    /// The camera route: Scan pressed, the viewfinder open, and the add
    /// answered `added` with its trust step drawn once the camera read
    /// the other phone's code -- which needs the phones facing each
    /// other, and the camera granted. A note the add page shows -- the
    /// camera denied, the code refused -- or another result (`unchanged`
    /// on a phone already holding the address, `checked`) ends the wait,
    /// named, as on the field route.
    pub fn add_by_scan(&mut self, patience: Duration) -> Step {
        let scanned = self.tab_to("scan-code").and_then(|()| {
            let from = self.seen.len();
            self.key("KEYCODE_ENTER")?;
            self.wait_scanned(from, patience)
        });
        self.answer("add_by_scan", scanned)
    }

    /// A scan's answer among the trace's lines from `from` on: the scan
    /// page, the trust step and the add's `added`, or a note or another
    /// result seen first.
    fn wait_scanned(&mut self, from: usize, patience: Duration) -> Result<(), String> {
        self.wait_answer(from, &["page=peers-scan"], patience)?;
        self.wait_answer(from, &["page=peers-add-trust"], patience)?;
        // A scan adds every line the code carries: how many is the
        // other phone's, so only the kind is asked -- and any result
        // ends the wait, since `unchanged` draws the trust step too.
        self.wait_until(patience, |seen| {
            result_in(&seen[from..])
                .is_none()
                .then(|| "add= result".to_owned())
        })?;
        answered(&self.seen[from..], &[]).unwrap_or_else(Err)
    }

    /// The trust step's one block: Trust pressed, and the block trusted.
    pub fn trust(&mut self, patience: Duration) -> Step {
        let trusted = self.tab_to("block-trust:").and_then(|()| {
            let handle = self
                .focus
                .strip_prefix("block-trust:")
                .map(str::to_owned)
                .ok_or_else(|| format!("focus on {:?}, not a block's Trust", self.focus))?;
            let from = self.seen.len();
            self.key("KEYCODE_ENTER")?;
            self.wait_all(from, &[&format!("block:{handle}=trusted")], patience)
        });
        self.answer("trust", trusted)
    }

    /// A cold launch of a profile whose key waits for the person
    /// (`user-presence`, past its validity): the conversation list with
    /// the window offline and the notice that asks for authentication,
    /// from the first render. Connect is not waited for: its reads need
    /// the runtime, which the locked key holds back.
    ///
    /// A keyguard up here fails the step rather than asking for an
    /// unlock: the unlock would open the key's window again, the very
    /// state this launch must not be in, so the person is asked before
    /// the validity wait (`identity_lines`'s `locked_launch`), not after.
    pub fn launch_locked(&mut self, patience: Duration) -> Step {
        let name = "launch_locked";
        if let Err(why) = self.awake_unasked() {
            return step(name, false, why);
        }
        let _ = self.adb(&["shell", "am", "force-stop", PACKAGE]);
        if let Err(why) = self.adb_ok(&["logcat", "-c"]) {
            return step(name, false, why);
        }
        (self.seen, self.read, self.focus, self.app) = (Vec::new(), 0, String::new(), Vec::new());
        let launched = self.front().and_then(|()| {
            self.wait_all(
                0,
                &[
                    "page=conversations",
                    "connectivity=offline",
                    "notice=authentication-needed",
                ],
                patience,
            )
        });
        self.answer(name, launched)
    }

    /// Conversations -> the app's menu -> Trust (Settings), where Show
    /// recovery phrase is.
    pub fn open_trust(&mut self, patience: Duration) -> Step {
        let opened = self
            .open_menu(patience)
            .and_then(|()| self.press("app-trust", &["page=trust"], patience));
        self.answer("open_trust", opened)
    }

    /// Trust -> Show recovery phrase: S1, before any prompt.
    pub fn open_phrase(&mut self, patience: Duration) -> Step {
        let opened = self.press("show-phrase", &["identity=s1"], patience);
        self.answer("open_phrase", opened)
    }

    /// S1's primary: the credential prompt for the words asked.
    pub fn ask_words(&mut self, patience: Duration) -> Step {
        let asked = self.press("identity-primary", &["prompt=phrase"], patience);
        self.answer("ask_words", asked)
    }

    /// The person's grant, and the words page drawn: `prompt=granted`,
    /// then `identity=s2`, both after `from` ([`Self::mark`]).
    pub fn words_shown(&mut self, from: usize, patience: Duration) -> Step {
        let shown = self.wait_all(from, &["prompt=granted", "identity=s2"], patience);
        self.answer("words_shown", shown)
    }

    /// Back from the words: the flow closed.
    pub fn close_words(&mut self, patience: Duration) -> Step {
        let closed = self.back(&["identity=closed"], patience);
        self.answer("close_words", closed)
    }

    /// Recents pressed while the prompt shows: the platform ends it as
    /// the person's cancel (`onError` 10 on the A40), `prompt=cancelled`.
    pub fn leave_by_recents(&mut self, patience: Duration) -> Step {
        let from = self.seen.len();
        let left = self
            .key("KEYCODE_APP_SWITCH")
            .and_then(|()| self.wait_all(from, &["prompt=cancelled"], patience));
        self.answer("leave_by_recents", left)
    }

    /// The app brought back to the front, not relaunched: its task
    /// resumed.
    pub fn bring_back(&mut self) -> Step {
        let back = self.front();
        self.answer("bring_back", back)
    }

    /// The locked notice's Unlock: the unlock prompt asked.
    pub fn unlock(&mut self, patience: Duration) -> Step {
        let asked = self.press("notice", &["prompt=unlock"], patience);
        self.answer("unlock", asked)
    }

    /// A cold launch onto the identity flow's `screen` (`w` on a first
    /// run, `k1` when the identity's key cannot be opened), its trace line
    /// seen: the onboarding pages, where `launch` waits for Conversations.
    pub fn launch_to_identity(&mut self, screen: &str, patience: Duration) -> Step {
        let name = "launch_to_identity";
        if let Err(why) = self.unlocked() {
            return step(name, false, why);
        }
        let _ = self.adb(&["shell", "am", "force-stop", PACKAGE]);
        if let Err(why) = self.adb_ok(&["logcat", "-c"]) {
            return step(name, false, why);
        }
        (self.seen, self.read, self.focus, self.app) = (Vec::new(), 0, String::new(), Vec::new());
        let want = format!("identity={screen}");
        let launched = self
            .front()
            .and_then(|()| self.wait_all(0, &[want.as_str()], patience));
        self.answer(name, launched)
    }

    /// Welcome's secondary, Restore: R1.
    pub fn open_restore(&mut self, patience: Duration) -> Step {
        let opened = self.press("identity-secondary", &["identity=r1"], patience);
        self.answer("open_restore", opened)
    }

    /// The screen's primary, Enter recovery phrase on R1 and on K1: R2.
    pub fn open_phrase_entry(&mut self, patience: Duration) -> Step {
        let opened = self.press("identity-primary", &["identity=r2"], patience);
        self.answer("open_phrase_entry", opened)
    }

    /// Back from an identity screen, and every one of `then` after it.
    pub fn identity_back(&mut self, then: &[&str], patience: Duration) -> Step {
        let left = self.back(then, patience);
        self.answer("identity_back", left)
    }

    /// Every one of `wants` among the lines after `from`.
    pub fn lines_after(&mut self, from: usize, wants: &[&str], patience: Duration) -> Step {
        let seen = self.wait_all(from, wants, patience);
        self.answer("lines_after", seen)
    }

    /// No line starting with `prefix` after `from` for all of `quiet`:
    /// a step that fails on the first such line. The positive control
    /// is the caller's: a line the same prefix carries that it waited
    /// for before.
    pub fn none_after(&mut self, from: usize, prefix: &str, quiet: Duration) -> Step {
        let start = format!("{TRACE}{prefix}");
        let deadline = Instant::now() + quiet;
        let held = loop {
            if let Err(why) = self.poll() {
                break Err(why);
            }
            while self.next_focus().is_some() {}
            if let Some(l) = self.seen[from..].iter().find(|l| l.starts_with(&start)) {
                break Err(format!("{l:?} within {quiet:?}; {}", self.where_now()));
            }
            if Instant::now() >= deadline {
                break Ok(());
            }
            std::thread::sleep(POLL);
        };
        self.answer("none_after", held)
    }

    /// How many trace lines have been read: the index a later wait
    /// reads from.
    #[must_use]
    pub fn mark(&self) -> usize {
        self.seen.len()
    }

    /// Every trace line read so far, for a run file.
    #[must_use]
    pub fn trace(&self) -> &[String] {
        &self.seen
    }

    /// The app's lines on its tag that are not the trace, as last read
    /// since the launch cleared the log: a step that failed on a page
    /// waiting for the runtime (`notice=no-daemon`) is judged by them.
    #[must_use]
    pub fn app_log(&self) -> &[String] {
        &self.app
    }

    fn answer(&self, name: &str, done: Result<(), String>) -> Step {
        match done {
            Ok(()) => step(name, true, self.where_now()),
            Err(why) => step(name, false, why),
        }
    }

    /// Chats' options button pressed and the app's menu open. The menu
    /// is the window's own: no render draws it, so the trace has no line
    /// for it opening; its first entry taking focus is the sign
    /// (`MenuItem`'s first takes focus when the menu opens). That entry is
    /// Join a channel (app.slint's chats-menu-items), so every step into
    /// the menu waits here and a reorder is one line to change.
    fn open_menu(&mut self, patience: Duration) -> Result<(), String> {
        self.press("app-options", &["focus=app-join"], patience)
    }

    /// Focus moved to `key`, ENTER pressed, and every one of `then` seen
    /// after the press, in any order: one render writes its page line
    /// before its outcome lines.
    fn press(&mut self, key: &str, then: &[&str], patience: Duration) -> Result<(), String> {
        self.tab_to(key)?;
        let from = self.seen.len();
        self.key("KEYCODE_ENTER")?;
        self.wait_all(from, then, patience)
    }

    /// Back pressed, and every one of `then` seen after it.
    ///
    /// The soft keyboard is hidden first: while it is up the platform
    /// spends a Back on it and the app never sees one, and a page whose
    /// opening focuses a text field (the add page's address field) has
    /// it up.
    fn back(&mut self, then: &[&str], patience: Duration) -> Result<(), String> {
        self.settle()?;
        self.hide_keyboard()?;
        let from = self.seen.len();
        self.key("KEYCODE_BACK")?;
        self.wait_all(from, then, patience)
    }

    /// Back spent on the soft keyboard if it is up, and its going waited
    /// for; nothing pressed when it is down, since that Back would reach
    /// the app.
    fn hide_keyboard(&mut self) -> Result<(), String> {
        if !self.keyboard_up()? {
            return Ok(());
        }
        self.key("KEYCODE_BACK")?;
        let deadline = Instant::now() + TAB_PATIENCE;
        loop {
            if Instant::now() >= deadline {
                return Err(format!(
                    "the soft keyboard still up {TAB_PATIENCE:?} after a Back"
                ));
            }
            if !self.keyboard_up()? {
                return Ok(());
            }
            std::thread::sleep(POLL);
        }
    }

    /// Whether the input method shows its window, by the platform's own
    /// `mInputShown`, which API 30 and API 36 both print, at different
    /// places on a line ([`keyboard_shown`]).
    fn keyboard_up(&self) -> Result<bool, String> {
        let out = self.dump(&["input_method"])?;
        keyboard_shown(&out).ok_or_else(|| "dumpsys input_method printed no mInputShown".to_owned())
    }

    /// TAB until the trace names `key` (a prefix ending in `:` matches
    /// any of its handles), or fail naming where focus went.
    ///
    /// Judged on the SETTLED focus, never on the first focus line after
    /// a TAB: a page moves focus on its own as it opens (Peers to its
    /// title), and that line, read as a TAB's answer, pressed ENTER one
    /// control late (the 2026-10-25 Pixel run: Add opened for Show).
    fn tab_to(&mut self, key: &str) -> Result<(), String> {
        self.tab_until(&format!("{key:?}"), TABS, |focus| {
            if key.ends_with(':') {
                focus.starts_with(key)
            } else {
                focus == key
            }
        })
    }

    /// TAB, at most `tabs` times, until the settled focus is `at`, or fail
    /// naming `what` and where focus went.
    fn tab_until(
        &mut self,
        what: &str,
        tabs: usize,
        at: impl Fn(&str) -> bool,
    ) -> Result<(), String> {
        self.settle()?;
        if at(&self.focus) {
            return Ok(());
        }
        let mut visited = Vec::new();
        for _ in 0..tabs {
            self.key("KEYCODE_TAB")?;
            let moved = self.settle()?;
            visited.push(if moved {
                self.focus.clone()
            } else {
                "(no focus line)".to_owned()
            });
            if at(&self.focus) {
                return Ok(());
            }
        }
        Err(format!(
            "{tabs} TABs never reached {what}; focus went {visited:?} on {}",
            self.where_now()
        ))
    }

    /// Read the trace until it has been quiet for [`QUIET`] (at most
    /// [`TAB_PATIENCE`]), following focus through what it read; whether
    /// focus moved.
    fn settle(&mut self) -> Result<bool, String> {
        let deadline = Instant::now() + TAB_PATIENCE;
        let mut quiet_since = Instant::now();
        let mut moved = false;
        loop {
            self.poll()?;
            let mut read_any = false;
            while self.next_focus().is_some() {
                moved = true;
                read_any = true;
            }
            let now = Instant::now();
            if read_any {
                quiet_since = now;
            }
            if now.duration_since(quiet_since) >= QUIET || now >= deadline {
                return Ok(moved);
            }
            std::thread::sleep(POLL);
        }
    }

    /// The next unread focus line's key, consuming the lines up to it.
    /// A wait never depends on what was consumed: it reads the lines
    /// from the index its key press was sent at.
    fn next_focus(&mut self) -> Option<String> {
        while self.read < self.seen.len() {
            let line = &self.seen[self.read];
            self.read += 1;
            if let Some(focus) = line
                .strip_prefix(TRACE)
                .and_then(|l| l.strip_prefix("focus="))
            {
                self.focus = focus.to_owned();
                return Some(self.focus.clone());
            }
        }
        None
    }

    /// The rest of the first trace line after `from` that starts with
    /// `prefix`, waited for.
    fn said(&mut self, from: usize, prefix: &str, patience: Duration) -> Result<String, String> {
        let want = format!("{TRACE}{prefix}");
        self.wait_until(patience, |seen| {
            (!seen[from..].iter().any(|l| l.starts_with(&want))).then(|| format!("{prefix:?}"))
        })?;
        Ok(self.seen[from..]
            .iter()
            .find_map(|l| l.strip_prefix(&want))
            .unwrap_or_default()
            .to_owned())
    }

    /// `name`'s answer, its detail where it stands and each `key=value`
    /// of a timing line as a field of its own.
    fn timed(&self, name: &str, said: Result<String, String>) -> Step {
        match said {
            Ok(line) => {
                let mut out = step(name, true, self.where_now());
                for (k, v) in fields(&line) {
                    out.insert(k.to_owned(), Value::String(v.to_owned()));
                }
                out
            }
            Err(why) => step(name, false, why),
        }
    }

    /// Wait until every line of `wants` is among the trace's lines from
    /// index `from` on, following focus through what is read.
    fn wait_all(&mut self, from: usize, wants: &[&str], patience: Duration) -> Result<(), String> {
        let lines: Vec<String> = wants.iter().map(|w| format!("{TRACE}{w}")).collect();
        self.wait_until(patience, |seen| {
            let missing: Vec<&str> = wants
                .iter()
                .zip(&lines)
                .filter(|(_, l)| !seen[from..].contains(l))
                .map(|(w, _)| *w)
                .collect();
            if missing.is_empty() {
                None
            } else {
                Some(format!("{missing:?}"))
            }
        })
    }

    /// Every one of `wants` seen from `from` on, or an add page's note
    /// or a result other than `added` seen first, which fails the wait
    /// naming it: a note is the add's answer as much as a result is.
    fn wait_answer(
        &mut self,
        from: usize,
        wants: &[&str],
        patience: Duration,
    ) -> Result<(), String> {
        self.wait_answer_as(from, "added", wants, patience)
    }

    /// [`Self::wait_answer`] for an add whose expected result is `kind`
    /// (`added`, or `unchanged` for an address the profile already holds).
    fn wait_answer_as(
        &mut self,
        from: usize,
        kind: &str,
        wants: &[&str],
        patience: Duration,
    ) -> Result<(), String> {
        self.wait_until(patience, |seen| {
            answered_as(&seen[from..], kind, wants).err()
        })?;
        answered_as(&self.seen[from..], kind, wants).unwrap_or_else(Err)
    }

    /// Poll until `missing` says nothing is missing, or fail naming what
    /// it says was.
    fn wait_until(
        &mut self,
        patience: Duration,
        missing: impl Fn(&[String]) -> Option<String>,
    ) -> Result<(), String> {
        let deadline = Instant::now() + patience;
        loop {
            self.poll()?;
            while self.next_focus().is_some() {}
            let Some(what) = missing(&self.seen) else {
                return Ok(());
            };
            if Instant::now() >= deadline {
                return Err(format!(
                    "no {what} within {patience:?}; {}",
                    self.where_now()
                ));
            }
            std::thread::sleep(POLL);
        }
    }

    /// The trace lines logged since the launch, read again whole: the
    /// app's lines go to the `interweave` tag (apps/human-android's
    /// jni.rs), and the log was cleared at the launch.
    fn poll(&mut self) -> Result<(), String> {
        let log = self.adb_ok(&["logcat", "-d", "-v", "raw", "-s", "interweave:I"])?;
        let lines = trace_lines(&log);
        if lines.len() < self.seen.len() || lines[..self.seen.len()] != self.seen[..] {
            return Err(format!(
                "the trace went back on itself (the log cleared or cut under the run): {} lines seen, {} now",
                self.seen.len(),
                lines.len()
            ));
        }
        self.seen = lines;
        self.app = app_lines(&log);
        Ok(())
    }

    /// Where the trace says the app is: its last page, the focus, and
    /// the last lines, for a step's detail.
    fn where_now(&self) -> String {
        let page = last_of(&self.seen, "page=").unwrap_or("(none)");
        let tail = &self.seen[self.seen.len().saturating_sub(8)..];
        format!(
            "page {page}, focus {:?}; last trace lines {tail:?}",
            self.focus
        )
    }

    /// The phone awake and unlocked, as [`crate::platform::until_unlocked`]
    /// says and on this serial: a launch behind a secure keyguard never
    /// ends, so a locked phone asks the person and is waited out, and
    /// one still locked after the patience fails the launch naming it.
    fn unlocked(&self) -> Result<(), String> {
        let patience = crate::platform::UNLOCK_PATIENCE;
        self.key("KEYCODE_WAKEUP")?;
        let locked = || crate::platform::keyguard_showing(&self.dump(&["window"])?);
        if !locked()? {
            return Ok(());
        }
        eprintln!(
            "PERSON: on the phone {}, unlock it (within {patience:?})",
            self.serial
        );
        let deadline = Instant::now() + patience;
        while locked()? {
            if Instant::now() >= deadline {
                return Err(format!("the phone stayed locked for {patience:?}"));
            }
            std::thread::sleep(Duration::from_secs(1));
        }
        Ok(())
    }

    /// The app's window is the one key events reach. A system window in
    /// front -- the platform's permission prompt the app raises at launch
    /// on API 33+ while notifications are not granted, the notification
    /// shade, a keyguard -- takes every key the driver sends, and the
    /// trace then says nothing at all: fail here naming it instead.
    fn app_takes_keys(&self) -> Result<(), String> {
        let (window, app) = crate::platform::input_focus(&self.dump(&["window"])?)?;
        let ours = format!("{PACKAGE}/");
        if window.as_deref().is_some_and(|w| w.starts_with(&ours)) {
            return Ok(());
        }
        let prompt = app
            .as_deref()
            .is_some_and(|a| a.contains("GrantPermissionsActivity"));
        Err(format!(
            "key events go to window {window:?} (focused app {app:?}), not the app's{}",
            if prompt {
                ": the platform's permission prompt is in front; after a pm clear on API 33+ \
                 grant android.permission.POST_NOTIFICATIONS before the run"
            } else {
                ""
            }
        ))
    }

    /// `dumpsys <args>` on this serial, whole ([`crate::platform::dump_ended`]).
    fn dump(&self, args: &[&str]) -> Result<String, String> {
        let mut words = vec!["shell"];
        words.extend(crate::platform::dump_command(args));
        crate::platform::dump_ended(&self.adb_ok(&words)?)
    }

    /// The phone woken and found unlocked, asking no one: a keyguard up
    /// is an error naming why it cannot be asked for.
    fn awake_unasked(&self) -> Result<(), String> {
        self.key("KEYCODE_WAKEUP")?;
        if crate::platform::keyguard_showing(&self.dump(&["window"])?)? {
            return Err("the phone locked during the validity wait: an unlock now would open the user-presence key's window, so the launch cannot ask for one".to_owned());
        }
        Ok(())
    }

    /// `am start` of the main activity: launches it, or brings its task
    /// to the front. Refused behind a keyguard, asking no one: there
    /// `am start -W` waits with no end (51 minutes on the A40), so a
    /// step that may ask the person calls [`Self::unlocked`] first, and
    /// one that must not ([`Self::launch_locked`]) fails here instead.
    fn front(&self) -> Result<(), String> {
        if crate::platform::keyguard_showing(&self.dump(&["window"])?)? {
            return Err(format!(
                "the phone {} is locked: am start -W would wait behind the keyguard with no end",
                self.serial
            ));
        }
        self.adb_ok(&[
            "shell",
            "am",
            "start",
            "-W",
            "-n",
            &format!("{PACKAGE}/.MainActivity"),
        ])
        .map(drop)
    }

    fn key(&self, code: &str) -> Result<(), String> {
        self.adb_ok(&["shell", "input", "keyevent", code]).map(drop)
    }

    fn adb(&self, args: &[&str]) -> std::io::Result<Output> {
        Command::new(&self.program)
            .args(["-s", &self.serial])
            .args(args)
            .output()
    }

    fn adb_ok(&self, args: &[&str]) -> Result<String, String> {
        match self.adb(args) {
            Err(e) => Err(format!("adb {}: {e}", args.join(" "))),
            Ok(out) if !out.status.success() => Err(format!(
                "adb {} ended {}: {}",
                args.join(" "),
                out.status,
                String::from_utf8_lossy(&out.stderr).trim_end()
            )),
            Ok(out) => Ok(String::from_utf8_lossy(&out.stdout).into_owned()),
        }
    }
}

/// What the trace last said after `key` (`page=`, `connect=`), if it
/// said it at all.
fn last_of<'a>(seen: &'a [String], key: &str) -> Option<&'a str> {
    seen.iter()
        .rev()
        .find_map(|l| l.strip_prefix(TRACE).and_then(|l| l.strip_prefix(key)))
}

/// The identity in front the trace last said, by its place in the held
/// list (`front=<n>`).
fn front_in(seen: &[String]) -> Option<usize> {
    last_of(seen, "front=").and_then(|v| v.parse().ok())
}

/// The trace's lines in a `raw` logcat, in order.
#[must_use]
pub fn trace_lines(log: &str) -> Vec<String> {
    log.lines()
        .map(str::trim_end)
        .filter(|l| l.starts_with(TRACE))
        .map(str::to_owned)
        .collect()
}

/// The lines of a `raw` logcat that are not the trace's, in order.
#[must_use]
pub fn app_lines(log: &str) -> Vec<String> {
    log.lines()
        .map(str::trim_end)
        .filter(|l| !l.is_empty() && !l.starts_with(TRACE))
        .map(str::to_owned)
        .collect()
}

/// Whether `input text` types `line` as it is: it reads `%s` as a space,
/// the device shell would read its metacharacters, and it sends key
/// events, whose Shift the app's Slint 1.18.1 backend dropped
/// (apps/human-android/README.md): no capital and no shifted symbol
/// reached the field. 1.19.1's backend reads the key's meta state, which
/// no phone has measured yet, so the rule stands until one does: a
/// `PeerId` has capitals, so the field route does not take one over adb; a lowercased one is refused as not
/// an address (A40 and Pixel, 2026-11-08/09).
fn typable(line: &str) -> bool {
    !line.is_empty()
        && line
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '/' | '.' | '-'))
}

/// The handles after `prefix` among the focus keys of a TAB cycle (space
/// separated, as [`Screens::tab_cycle`] carries them), each once: the
/// controls of one kind that the page drew.
fn handles_in(cycle: &str, prefix: &str) -> std::collections::BTreeSet<String> {
    cycle
        .split(' ')
        .filter_map(|k| k.strip_prefix(prefix))
        .map(str::to_owned)
        .collect()
}

/// Contacts' row handles off a TAB `cycle`, or why the list it shows is
/// not one the app read ([`Screens::read_contacts`]).
fn contacts_answered(cycle: &str) -> Result<std::collections::BTreeSet<String>, String> {
    let keys: Vec<&str> = cycle.split(' ').collect();
    if keys.contains(&"contacts-try-again") {
        return Err(format!(
            "Contacts are unread: the page draws Try again (contacts-try-again); its controls: {cycle}"
        ));
    }
    let held = handles_in(cycle, "contact:");
    if held.is_empty() && !keys.contains(&"contacts-empty") {
        return Err(format!(
            "Contacts are not read yet: no row and no contacts-empty heading; its controls: {cycle}"
        ));
    }
    Ok(held)
}

/// The one handle in `after` that `before` did not hold: what a case's
/// own step made, found by difference so that no step acts on a row the
/// case did not make (the first identity's rows are the owner's).
///
/// # Errors
/// None new, or several: naming what `what` found.
pub fn the_one_new(
    what: &str,
    before: &std::collections::BTreeSet<String>,
    after: &std::collections::BTreeSet<String>,
) -> Result<String, String> {
    let new: Vec<&String> = after.difference(before).collect();
    match new.as_slice() {
        [one] => Ok((*one).clone()),
        _ => Err(format!(
            "{what}: expected one new handle, found {new:?} (before {before:?}, after {after:?})"
        )),
    }
}

/// A Contacts row the case can prove is its own: the identity in front
/// held no contact before the case's step and holds exactly one after.
///
/// Contacts' handles are positions in name order (ui-slint `cards.rs`,
/// `render_contacts`), not `Handles`: a difference of two reads always
/// names the last position, whichever row is new, so under an identity
/// that held contacts before it can name one of the owner's. Only the
/// sole contact of an identity that held none is provably the case's,
/// and this type is built from nothing else ([`Self::sole`]), so a step
/// that presses or deletes a contact
/// ([`Screens::start_conversation_with_contact`],
/// [`Screens::delete_contact`]) cannot be handed another row
/// (`a_contact_is_the_cases_only_when_the_identity_held_none_before`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaseContact(String);

impl CaseContact {
    /// The case's contact, from Contacts read `before` the case's step
    /// and `after` it, under the same identity in the same launch.
    ///
    /// # Errors
    /// `before` held a contact: positional handles cannot tell the case's
    /// contact from the owner's, and nothing may act on Contacts; or
    /// `after` holds none, or several.
    pub fn sole(
        what: &str,
        before: &std::collections::BTreeSet<String>,
        after: &std::collections::BTreeSet<String>,
    ) -> Result<Self, String> {
        holds_no_contact(what, before)?;
        let mut only = after.iter();
        match (only.next(), only.next()) {
            (Some(one), None) => Ok(Self(one.clone())),
            _ => Err(format!(
                "{what}: expected exactly one contact after none, found {after:?}"
            )),
        }
    }

    /// The row's handle: `contact:<handle>` on Contacts.
    #[must_use]
    pub fn handle(&self) -> &str {
        &self.0
    }
}

/// `Ok` when Contacts read `before` a case's step holds no row, the one
/// state a [`CaseContact`] can come from; otherwise why: Contacts'
/// handles are positions in name order, so a later read could not tell
/// a contact the case makes from one the identity held. A case calls it
/// before it makes anything under the identity, to make nothing it
/// could not remove
/// (`a_contact_is_the_cases_only_when_the_identity_held_none_before`).
///
/// # Errors
/// `before` holds a contact, named with the count and its handles.
pub fn holds_no_contact(
    what: &str,
    before: &std::collections::BTreeSet<String>,
) -> Result<(), String> {
    if before.is_empty() {
        return Ok(());
    }
    Err(format!(
        "{what}: the identity held {} contact(s) before the case's ({before:?}); \
         Contacts' handles are positions in name order, which cannot tell the \
         case's contact from the owner's, so the case acts on no Contacts row here",
        before.len()
    ))
}

/// The first add-page note among trace `lines`, by kind: `none` is not
/// one, since Add pressed again clears the last note before its answer.
fn note_in(lines: &[String]) -> Option<&str> {
    lines.iter().find_map(|l| {
        l.strip_prefix(TRACE)?
            .strip_prefix("note=")
            .filter(|kind| *kind != "none")
    })
}

/// The first add result among trace `lines`, after its `add=`: a kind
/// and its `lines=` (`unchanged lines=1`). `add=waiting` and `add=none`
/// carry no `lines=` and are not one.
fn result_in(lines: &[String]) -> Option<&str> {
    lines.iter().find_map(|l| {
        l.strip_prefix(TRACE)?
            .strip_prefix("add=")
            .filter(|r| r.contains(" lines="))
    })
}

/// `mInputShown` out of `dumpsys input_method`, the first one printed:
/// the service's own, above any client's state it lists after. A token
/// anywhere on its line: API 36 (the Pixel) prints it alone, API 30 (the
/// A40) after `mShowRequested=` and its kin on one line.
fn keyboard_shown(dump: &str) -> Option<bool> {
    dump.split_whitespace()
        .find_map(|t| t.strip_prefix("mInputShown="))
        .and_then(|v| match v {
            "true" => Some(true),
            "false" => Some(false),
            _ => None,
        })
}

/// A trace line's `key=value` words.
fn fields(line: &str) -> impl Iterator<Item = (&str, &str)> {
    line.split(' ').filter_map(|w| w.split_once('='))
}

fn step(case: &str, passed: bool, detail: String) -> Step {
    let mut out = Map::new();
    out.insert(keys::CASE.to_owned(), json!(case));
    out.insert(
        keys::RESULT.to_owned(),
        json!(if passed { keys::PASS } else { keys::FAIL }),
    );
    out.insert(keys::DETAIL.to_owned(), Value::String(detail));
    out
}

/// An add's answer among `seen`, the trace's lines since its key press:
/// `Ok` with the answer once a note or a result other than `added`
/// shows -- the failure naming it, whatever else is missing -- or once
/// every one of `wants` shows; `Err` naming what is still missing while
/// none has.
fn answered(seen: &[String], wants: &[&str]) -> Result<Result<(), String>, String> {
    answered_as(seen, "added", wants)
}

/// [`answered`] for an add expected to answer `kind`: any other result
/// fails the wait naming it, so a wrong answer is not taken for the
/// expected one (`an_add_is_held_to_the_result_it_expects`).
fn answered_as(seen: &[String], kind: &str, wants: &[&str]) -> Result<Result<(), String>, String> {
    if let Some(note) = note_in(seen) {
        return Ok(Err(format!("answered note={note}")));
    }
    let expected = format!("{kind} ");
    if let Some(result) = result_in(seen).filter(|r| !r.starts_with(&expected)) {
        return Ok(Err(format!("answered add={result}")));
    }
    let missing: Vec<&str> = wants
        .iter()
        .filter(|w| !seen.contains(&format!("{TRACE}{w}")))
        .copied()
        .collect();
    if missing.is_empty() {
        Ok(Ok(()))
    } else {
        Err(format!("{missing:?}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fmt::Write as _;

    #[test]
    fn the_trace_is_read_out_of_the_apps_other_lines() {
        let log = "the runtime started\nui-trace page=conversations\r\nui-trace focus=app-options\n  ui-trace not at the start\nui-trace show=shown\n";
        assert_eq!(
            trace_lines(log),
            [
                "ui-trace page=conversations",
                "ui-trace focus=app-options",
                "ui-trace show=shown"
            ]
        );
    }

    #[test]
    fn the_page_and_connect_are_the_last_the_trace_named() {
        let seen = |lines: &[&str]| lines.iter().map(|&l| l.to_owned()).collect::<Vec<_>>();
        let owed = seen(&[
            "ui-trace page=conversations",
            "ui-trace connect=owed",
            "ui-trace focus=app-options",
            "ui-trace connect=deferred",
            "ui-trace connect=owed",
            "ui-trace page=connect",
            "ui-trace connect=open",
            "ui-trace focus=connect-continue",
        ]);
        assert_eq!(last_of(&owed, "page="), Some("connect"));
        assert_eq!(last_of(&owed, "connect="), Some("open"));
        let waiting = seen(&["ui-trace page=conversations", "ui-trace connect=owed"]);
        assert_eq!(last_of(&waiting, "page="), Some("conversations"));
        assert_eq!(last_of(&waiting, "connect="), Some("owed"));
        assert_eq!(
            last_of(&seen(&["ui-trace focus=app-options"]), "page="),
            None
        );
    }

    #[test]
    fn the_keyboard_is_read_from_the_first_input_shown_line() {
        let up = "Input method service state:\n  mImeWindowVis=3\n  mInputShown=true\n  mInputShown=false\n";
        assert_eq!(keyboard_shown(up), Some(true));
        let down = "  mImeWindowVis=0\r\n      mInputShown=false\r\n";
        assert_eq!(keyboard_shown(down), Some(false));
        let api30 = "  mShowRequested=true mShowExplicitlyRequested=false mShowForced=false mInputShown=true\n  mInputShown=false\n";
        assert_eq!(keyboard_shown(api30), Some(true));
        assert_eq!(keyboard_shown("mImeWindowVis=0\n"), None);
        assert_eq!(keyboard_shown("mInputShown=maybe\n"), None);
    }

    #[test]
    fn the_apps_other_lines_are_every_line_the_trace_is_not() {
        let log = "the runtime started\nui-trace page=conversations\r\n\n  ui-trace not at the start\nstart answered 0\r\n";
        assert_eq!(
            app_lines(log),
            [
                "the runtime started",
                "  ui-trace not at the start",
                "start answered 0"
            ]
        );
    }

    #[test]
    fn only_an_address_input_text_types_as_it_is_is_typed() {
        assert!(typable("/ip4/192.168.100.6/tcp/4001/p2p"));
        assert!(typable("/dns4/peer-1.example/udp/4001/quic-v1"));
        for line in [
            "",
            "a b",
            "a%sb",
            "a;b",
            "a'b",
            "a\nb",
            "a$b",
            "a&b",
            // Key events lose Shift: a capital, `:` and `_` arrive changed.
            "/ip4/192.168.100.6/tcp/4001/p2p/12D3KooWExample",
            "/ip6/fe80::1/udp/4001/quic-v1",
            "a_b",
        ] {
            assert!(!typable(line), "{line:?}");
        }
    }

    /// Whether a stand-in call is a dump, by the command word
    /// `dump_command` builds (`tests/dump_reads.rs` keeps the word there).
    fn dumps(call: &str) -> bool {
        call.contains(crate::platform::dump_command(&[])[0])
    }

    /// Key focus on the app's own window, as the Pixel printed it.
    const APP_FOCUS: &str = "  mCurrentFocus=Window{1a2b u0 org.interweave.human/org.interweave.human.MainActivity}\n  mFocusedApp=ActivityRecord{77 u0 org.interweave.human/.MainActivity t9}";

    /// A stand-in adb in a scratch directory: a `dumpsys window` shows
    /// the keyguard for its first `locked` calls, logcat holds `trace`,
    /// and every call is appended to `calls`, one line each.
    fn stand_in(locked: u32, trace: &str) -> (tempfile::TempDir, Screens) {
        stand_in_focus(locked, trace, APP_FOCUS)
    }

    /// [`stand_in`], its `dumpsys window` printing `focus` too: the
    /// `mCurrentFocus=` and `mFocusedApp=` lines.
    fn stand_in_focus(locked: u32, trace: &str, focus: &str) -> (tempfile::TempDir, Screens) {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path().display();
        let script = format!(
            r#"#!/bin/sh
echo "$*" >> {d}/calls
case "$*" in
  *dumpsys*)
    n=$(grep -c dumpsys {d}/calls)
    if [ "$n" -le {locked} ]; then echo "  isKeyguardShowing=true"; else echo "  isKeyguardShowing=false"; fi
    printf '%s\n' "{focus}"
    echo IW_END=0 ;;
  *logcat\ -d*) printf '%s\n' "{trace}" ;;
  *am\ broadcast*) echo "Broadcast completed: result=0" ;;
  *KeySender*) cat {d}/sender 2>/dev/null ;;
esac
"#
        );
        let program = dir.path().join("adb");
        write_script(&program, &script);
        let mut screens = Screens::new("stand-in");
        screens.program = program.into();
        (dir, screens)
    }

    /// Writes `text` to `path` as an executable script, by a child `sh`: the
    /// writable descriptor is that child's, not this process's. Tests
    /// run on threads of one process: a child another thread forks between a
    /// write's open and its close inherits the descriptor until that child
    /// execs, and running the script meanwhile fails `ETXTBSY` ("Text file
    /// busy"), met in a full `cargo xtask ci` on 2026-11-21.
    fn write_script(path: &std::path::Path, text: &str) {
        use std::io::Write as _;
        let mut child = std::process::Command::new("/bin/sh")
            .args(["-c", "cat > \"$1\" && chmod 755 \"$1\"", "sh"])
            .arg(path)
            .stdin(std::process::Stdio::piped())
            .spawn()
            .expect("sh writes the script");
        child
            .stdin
            .take()
            .expect("its stdin")
            .write_all(text.as_bytes())
            .expect("the script's text");
        assert!(
            child.wait().expect("sh ends").success(),
            "the script written"
        );
    }

    fn calls(dir: &tempfile::TempDir) -> Vec<String> {
        let calls = std::fs::read_to_string(dir.path().join("calls")).unwrap_or_default();
        calls.lines().map(str::to_owned).collect()
    }

    /// A logcat holding each trace line twice, as the raw read and the
    /// monotonic read print it: the stand-in answers every `logcat -d`
    /// with the same text, and each reader keeps only its own form.
    fn both_forms(raw: &[&str], timed: &[(&str, &str)]) -> String {
        let mut log: Vec<String> = raw.iter().map(|l| format!("ui-trace {l}")).collect();
        log.extend(
            timed
                .iter()
                .map(|(at, l)| format!("  {at}  4321  4330 I interweave: ui-trace {l}")),
        );
        log.join("\n")
    }

    #[test]
    fn a_back_run_whose_sender_printed_no_press_is_the_harnesss_fail_never_judged() {
        // The stand-in's shell prints nothing for the sender: had the
        // round been judged it would be void (no send time) and go back
        // to ux-designer.
        let (_dir, mut s) = stand_in(0, "ui-trace page=conversation\nui-trace focus=read:0");
        let step = s.read_whole_then_back(
            &[],
            Duration::from_millis(90),
            None,
            back_run::Run::Single {
                within: Duration::from_secs(1),
            },
            Duration::from_millis(50),
            || {},
        );
        assert_eq!(step.get(keys::RESULT), Some(&json!(keys::FAIL)), "{step:?}");
        let detail = step
            .get(keys::DETAIL)
            .and_then(|v| v.as_str())
            .unwrap_or("");
        assert!(
            detail.starts_with("the harness: the key sender ended"),
            "{detail}"
        );
        assert_eq!(step.get("read"), Some(&json!("read:0")));
    }

    #[test]
    fn a_back_run_whose_trace_cannot_be_timed_is_the_harnesss_fail_never_judged() {
        // The sender sent every press and the pages came, but the log
        // has no monotonic form: judged, the round would fail as "the
        // reader never closed".
        let (dir, mut s) = stand_in(
            0,
            "ui-trace page=conversation\nui-trace focus=read:0\nui-trace page=reader\nui-trace page=conversation",
        );
        std::fs::write(
            dir.path().join("sender"),
            "sent ENTER 1000\nsent BACK 1090\n",
        )
        .unwrap();
        let step = s.read_whole_then_back(
            &[],
            Duration::from_millis(90),
            None,
            back_run::Run::Single {
                within: Duration::from_secs(1),
            },
            Duration::from_millis(50),
            || {},
        );
        assert_eq!(step.get(keys::RESULT), Some(&json!(keys::FAIL)), "{step:?}");
        let detail = step
            .get(keys::DETAIL)
            .and_then(|v| v.as_str())
            .unwrap_or("");
        assert!(
            detail.starts_with("the harness: the monotonic logcat"),
            "{detail}"
        );
        assert!(
            detail.contains("sent BACK 1090"),
            "the sender's stdout: {detail}"
        );
    }

    #[test]
    fn a_run_trace_gives_the_runs_lines_their_uptimes() {
        let log = both_forms(
            &["page=conversation", "page=reader", "page=conversation"],
            &[
                ("100.000", "page=conversation"),
                ("101.250", "page=reader"),
                ("101.900", "page=conversation"),
            ],
        );
        let (_dir, mut s) = stand_in(0, &log);
        assert_eq!(
            s.run_trace(1),
            Ok(vec![
                (101_250, "ui-trace page=reader".to_owned()),
                (101_900, "ui-trace page=conversation".to_owned()),
            ])
        );
    }

    #[test]
    fn a_run_trace_unlike_the_raw_trace_is_never_timed() {
        // One line differs at its place: no time is paired with it.
        let log = both_forms(
            &["page=reader", "reader=drawn ms=412", "page=conversation"],
            &[
                ("101.250", "page=reader"),
                ("101.600", "page=conversation"),
                ("101.900", "page=conversation"),
            ],
        );
        let (_dir, mut s) = stand_in(0, &log);
        assert!(s.run_trace(0).is_err());
        // One line's time unreadable: an error, not a shift onto the next.
        let log = both_forms(
            &["page=reader", "page=conversation", "page=conversation"],
            &[
                ("101.250", "page=reader"),
                ("101.6", "page=conversation"),
                ("101.900", "page=conversation"),
            ],
        );
        let (_dir, mut s) = stand_in(0, &log);
        assert!(s.run_trace(0).is_err());
    }

    #[test]
    fn a_timing_line_is_waited_for_and_its_fields_answered() {
        let (_dir, mut s) = stand_in(
            0,
            "ui-trace page=reader\nui-trace reader=end ms=1250 frames=4 at-end=yes form=formatted",
        );
        let said = s.said(0, "reader=end ", Duration::from_millis(50));
        assert_eq!(
            said.as_deref(),
            Ok("ms=1250 frames=4 at-end=yes form=formatted")
        );
        let step = s.timed("reader_end", said);
        assert_eq!(step.get(keys::RESULT), Some(&json!(keys::PASS)), "{step:?}");
        for (k, v) in [
            ("ms", "1250"),
            ("frames", "4"),
            ("at-end", "yes"),
            ("form", "formatted"),
        ] {
            assert_eq!(step.get(k), Some(&json!(v)), "{k} in {step:?}");
        }
        // A line that never comes fails the step, naming what it waited for.
        let said = s.said(0, "reader=drawn ", Duration::from_millis(50));
        let step = s.timed("read_whole", said);
        assert_eq!(step.get(keys::RESULT), Some(&json!(keys::FAIL)), "{step:?}");
        assert!(
            step.get(keys::DETAIL)
                .and_then(Value::as_str)
                .is_some_and(|d| d.contains("reader=drawn")),
            "{step:?}"
        );
    }

    /// The front is the last `front=` line the trace said, a number, and
    /// a switch is done only when it is the row asked. Mutations:
    /// `front_in` reading the first line -- the `Some(1)` assert fails;
    /// `wait_front` left out of `switch_to` is held by the case, not here.
    #[test]
    fn the_front_is_the_last_line_the_trace_said() {
        let (_dir, mut s) = stand_in(0, "ui-trace front=0\nui-trace focus=a\nui-trace front=1");
        assert_eq!(s.identity_in_front(), None, "nothing read yet");
        let patience = Duration::from_millis(50);
        assert_eq!(
            s.front_is(1, patience).get(keys::RESULT),
            Some(&json!(keys::PASS))
        );
        assert_eq!(s.identity_in_front(), Some(1));
        let step = s.front_is(0, patience);
        assert_eq!(step.get(keys::RESULT), Some(&json!(keys::FAIL)), "{step:?}");
        let (_dir, mut s) = stand_in(0, "ui-trace front=x");
        assert_eq!(
            s.front_is(0, patience).get(keys::RESULT),
            Some(&json!(keys::FAIL)),
            "a line that is no number names no identity"
        );
    }

    /// A hook is one broadcast to the app's package, and a broadcast that
    /// does not complete fails the step. Mutation: the package left out
    /// of the call -- the call assert fails.
    #[test]
    fn a_hook_is_a_broadcast_to_the_app() {
        let (dir, mut s) = stand_in(0, "");
        let step = s.fire_hook("STOP");
        assert_eq!(step.get(keys::RESULT), Some(&json!(keys::PASS)), "{step:?}");
        assert_eq!(
            calls(&dir),
            [format!(
                "-s stand-in shell am broadcast -a org.interweave.human.debug.STOP -p {PACKAGE}"
            )]
        );
    }

    /// `wait_answer` ends on a note, named, on the wanted lines alone,
    /// and fails naming what never came (#608 F3, F6).
    #[test]
    fn an_adds_wait_ends_on_its_note_or_its_results() {
        let wants = ["add=added lines=1", "page=peers-add-trust"];
        let patience = Duration::from_millis(50);
        let (_dir, mut s) = stand_in(
            0,
            "ui-trace focus=add-action\nui-trace note=refused:grammar",
        );
        let why = s.wait_answer(0, &wants, patience).unwrap_err();
        // The note's own answer, not a timeout whose trace tail shows it.
        assert!(why.starts_with("answered note=refused:grammar"), "{why}");
        let (_dir, mut s) = stand_in(
            0,
            "ui-trace add=added lines=1\nui-trace page=peers-add-trust",
        );
        assert_eq!(s.wait_answer(0, &wants, patience), Ok(()));
        // The wait itself fails, not a read after it.
        let (_dir, mut s) = stand_in(0, "ui-trace add=added lines=1");
        let why = s.wait_answer(0, &wants, patience).unwrap_err();
        assert!(
            why.contains("page=peers-add-trust") && why.contains("within"),
            "{why}"
        );
    }

    /// `add_by_scan`'s wait ends on the add page's note, named, before
    /// the scan page or after it, and passes on the scan's results.
    #[test]
    fn a_scans_wait_ends_on_its_note_or_its_results() {
        let patience = Duration::from_millis(50);
        let (_dir, mut s) = stand_in(0, "ui-trace focus=scan-code\nui-trace note=camera-denied");
        let why = s.wait_scanned(0, patience).unwrap_err();
        assert!(why.starts_with("answered note=camera-denied"), "{why}");
        let (_dir, mut s) = stand_in(
            0,
            "ui-trace page=peers-scan\nui-trace note=refused:own-address",
        );
        let why = s.wait_scanned(0, patience).unwrap_err();
        assert!(
            why.starts_with("answered note=refused:own-address"),
            "{why}"
        );
        let (_dir, mut s) = stand_in(
            0,
            "ui-trace page=peers-scan\nui-trace note=none\nui-trace page=peers-add-trust\nui-trace add=added lines=2",
        );
        assert_eq!(s.wait_scanned(0, patience), Ok(()));
        // Any other result is the scan's answer, named, not a timeout
        // (#608 F13): after the trust step or before it.
        for trace in [
            "ui-trace page=peers-scan\nui-trace page=peers-add-trust\nui-trace add=unchanged lines=2",
            "ui-trace page=peers-scan\nui-trace add=checked lines=1\nui-trace page=peers-add-trust",
        ] {
            let (_dir, mut s) = stand_in(0, trace);
            let why = s.wait_scanned(0, Duration::from_secs(2)).unwrap_err();
            assert!(why.starts_with("answered add="), "{why}");
            assert!(!why.contains("within"), "{why}");
        }
    }

    #[test]
    fn no_am_start_runs_behind_a_keyguard() {
        let (dir, mut s) = stand_in(u32::MAX, "ui-trace page=conversations");
        let why = s.front().unwrap_err();
        assert!(why.contains("locked"), "{why}");
        let r = s.bring_back();
        assert_eq!(r.get(keys::RESULT), Some(&json!(keys::FAIL)), "{r:?}");
        let r = s.launch_locked(Duration::from_millis(50));
        assert_eq!(r.get(keys::RESULT), Some(&json!(keys::FAIL)), "{r:?}");
        let calls = calls(&dir);
        assert!(calls.iter().any(|c| dumps(c)), "{calls:?}");
        assert!(!calls.iter().any(|c| c.contains("am start")), "{calls:?}");
    }

    /// `launch` ends on the app's own window taking the keys, and fails
    /// naming a system window in front -- the permission prompt with
    /// what grants it, or any other -- once the start decided (#608 F15).
    #[test]
    fn a_launch_fails_naming_a_system_window_that_takes_the_keys() {
        let trace = "ui-trace page=conversations\nui-trace connect=settled";
        let patience = Duration::from_millis(200);
        let (_dir, mut s) = stand_in(0, trace);
        let r = s.launch(patience);
        assert_eq!(r.get(keys::RESULT), Some(&json!(keys::PASS)), "{r:?}");
        let detail = |r: &Step| {
            r.get(keys::DETAIL)
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned()
        };
        let prompt = "  mCurrentFocus=Window{2e297f1 u0 NotificationShade}\n  mFocusedApp=ActivityRecord{145622583 u0 com.android.permissioncontroller/.permission.ui.GrantPermissionsActivity t2046}";
        let (_dir, mut s) = stand_in_focus(0, trace, prompt);
        let r = s.launch(patience);
        assert_eq!(r.get(keys::RESULT), Some(&json!(keys::FAIL)), "{r:?}");
        let why = detail(&r);
        assert!(
            why.contains("NotificationShade")
                && why.contains("GrantPermissionsActivity")
                && why.contains("POST_NOTIFICATIONS"),
            "{why}"
        );
        // Another window: named, with no grant to suggest.
        let shade = "  mCurrentFocus=Window{2e297f1 u0 NotificationShade}\n  mFocusedApp=ActivityRecord{77 u0 org.interweave.human/.MainActivity t9}";
        let (_dir, mut s) = stand_in_focus(0, trace, shade);
        let r = s.launch(patience);
        assert_eq!(r.get(keys::RESULT), Some(&json!(keys::FAIL)), "{r:?}");
        let why = detail(&r);
        assert!(
            why.contains("NotificationShade") && !why.contains("POST_NOTIFICATIONS"),
            "{why}"
        );
    }

    #[test]
    fn a_launch_to_identity_waits_for_the_unlock_before_it_starts() {
        let (dir, mut s) = stand_in(2, "ui-trace identity=w");
        let r = s.launch_to_identity("w", Duration::from_secs(5));
        assert_eq!(r.get(keys::RESULT), Some(&json!(keys::PASS)), "{r:?}");
        let calls = calls(&dir);
        let start = calls
            .iter()
            .position(|c| c.contains("am start"))
            .expect("an am start");
        let dumps = calls[..start].iter().filter(|c| dumps(c)).count();
        assert!(dumps >= 3, "the start after the keyguard went: {calls:?}");
    }

    #[test]
    fn a_note_is_found_by_its_kind_and_nothing_else_is() {
        let lines = |l: &[&str]| l.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        assert_eq!(note_in(&lines(&["ui-trace add=waiting"])), None);
        assert_eq!(note_in(&lines(&["ui-trace notice=none"])), None);
        assert_eq!(note_in(&lines(&["ui-trace note=none"])), None);
        assert_eq!(
            note_in(&lines(&[
                "ui-trace note=none",
                "ui-trace add=waiting",
                "ui-trace focus=address-field",
                "ui-trace note=refused:grammar",
            ])),
            Some("refused:grammar")
        );
    }

    /// `add_by_field`'s doc: a note the add page shows ends the wait at
    /// once, named, whatever the wanted lines are doing (#608 F3).
    #[test]
    fn a_note_ends_an_adds_wait_named_and_results_alone_pass_it() {
        let lines = |l: &[&str]| l.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        let wants = ["add=added lines=1", "page=peers-add-trust"];
        assert_eq!(
            answered(
                &lines(&["ui-trace focus=add-action", "ui-trace note=refused:grammar"]),
                &wants
            ),
            Ok(Err("answered note=refused:grammar".to_owned())),
            "the note, with every wanted line missing"
        );
        assert_eq!(
            answered(
                &lines(&[
                    "ui-trace add=added lines=1",
                    "ui-trace page=peers-add-trust",
                    "ui-trace note=failed",
                ]),
                &wants
            ),
            Ok(Err("answered note=failed".to_owned())),
            "a note beside the results still fails"
        );
        assert_eq!(
            answered(
                &lines(&[
                    "ui-trace add=waiting",
                    "ui-trace add=unchanged lines=1",
                    "ui-trace page=peers-add-trust",
                ]),
                &wants
            ),
            Ok(Err("answered add=unchanged lines=1".to_owned())),
            "another result ends the wait, named (#608 F13)"
        );
        assert_eq!(
            answered(
                &lines(&["ui-trace add=waiting", "ui-trace add=none"]),
                &wants
            ),
            Err("[\"add=added lines=1\", \"page=peers-add-trust\"]".to_owned()),
            "waiting and none are no result"
        );
        assert_eq!(
            answered(
                &lines(&[
                    "ui-trace add=added lines=1",
                    "ui-trace page=peers-add-trust"
                ]),
                &wants
            ),
            Ok(Ok(()))
        );
        assert_eq!(
            answered(
                &lines(&["ui-trace add=added lines=1", "ui-trace note=none"]),
                &wants
            ),
            Err("[\"page=peers-add-trust\"]".to_owned()),
            "still waiting, naming what is missing"
        );
    }

    #[test]
    fn a_step_is_the_cases_shape() {
        let s = step("trust", false, "why".to_owned());
        assert_eq!(s.get(keys::CASE), Some(&json!("trust")));
        assert_eq!(s.get(keys::RESULT), Some(&json!(keys::FAIL)));
        assert_eq!(s.get(keys::DETAIL), Some(&json!("why")));
    }

    /// A stand-in adb whose logcat shows the trace as the keys make it
    /// happen: each `(n, line)` is shown once `n` key events were sent
    /// (`input keyevent`), the way a phone answers a press with the
    /// lines that press causes. Every call is appended to `calls`.
    fn scripted(trace: &[(usize, &str)]) -> (tempfile::TempDir, Screens) {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path().display();
        let mut lines = String::new();
        for (n, l) in trace {
            writeln!(lines, "{n} ui-trace {l}").unwrap();
        }
        std::fs::write(dir.path().join("trace"), lines).unwrap();
        let script = format!(
            r#"#!/bin/sh
echo "$*" >> {d}/calls
case "$*" in
  *logcat\ -d*)
    n=$(grep -c 'input keyevent' {d}/calls)
    awk -v n="$n" '$1 <= n {{ $1 = ""; sub(/^ /, ""); print }}' {d}/trace ;;
esac
"#
        );
        let program = dir.path().join("adb");
        write_script(&program, &script);
        let mut screens = Screens::new("stand-in");
        screens.program = program.into();
        (dir, screens)
    }

    /// What was sent to the phone as input, in order: `TAB`, `ENTER`, or
    /// `text <text>`.
    fn inputs(dir: &tempfile::TempDir) -> Vec<String> {
        calls(dir)
            .iter()
            .filter_map(|c| c.split_once("shell input ").map(|(_, rest)| rest))
            .map(|rest| {
                rest.strip_prefix("keyevent KEYCODE_")
                    .unwrap_or(rest)
                    .to_owned()
            })
            .collect()
    }

    /// Sharing a card goes by the conversation's options, Share my card
    /// and the sheet's confirm, in that order, and is done when the
    /// confirm was pressed. Mutation: `share_card` pressing
    /// `share-confirm` without `share-card` first -- the stand-in's
    /// trace never reaches the confirm and the step fails.
    #[test]
    fn a_card_is_shared_by_the_options_the_menu_item_and_the_sheets_confirm() {
        let (dir, mut s) = scripted(&[
            (0, "focus=composer"),
            (1, "focus=more-options"),
            (2, "focus=hide-conversation"),
            (3, "focus=share-card"),
            (4, "focus=share-cancel"),
            (5, "focus=share-confirm"),
        ]);
        let step = s.share_card(Duration::from_millis(200));
        assert_eq!(step.get(keys::RESULT), Some(&json!(keys::PASS)), "{step:?}");
        assert_eq!(
            inputs(&dir),
            ["TAB", "ENTER", "TAB", "ENTER", "TAB", "ENTER"],
            "options, Share my card, confirm"
        );
        assert_eq!(s.focus(), "share-confirm");
    }

    /// A sheet that offers Open my card in place of the confirm (a card
    /// with no name or no key) fails the step, and presses no confirm.
    #[test]
    fn a_sheet_with_no_confirm_fails_the_share() {
        let (_dir, mut s) = scripted(&[
            (0, "focus=composer"),
            (1, "focus=more-options"),
            (2, "focus=share-card"),
            (3, "focus=share-cancel"),
            (4, "focus=share-open-card"),
        ]);
        let step = s.share_card(Duration::from_millis(200));
        assert_eq!(step.get(keys::RESULT), Some(&json!(keys::FAIL)), "{step:?}");
    }

    /// A new conversation is opened from a contact's first
    /// route, by Contacts in the app's menu, and is done on the
    /// `page=conversation` line. Without that line the step fails.
    #[test]
    fn a_conversation_is_started_from_a_contacts_route_and_done_on_its_page() {
        let trace = |with_page: bool| {
            let mut t = vec![
                (0, "focus=conversations-heading"),
                (1, "focus=app-options"),
                (2, "focus=app-join"),
                (3, "focus=app-trust"),
                (4, "focus=app-peers"),
                (5, "focus=app-contacts"),
                (6, "page=cards"),
                (6, "focus=cards-title"),
                // The read just before the press: one TAB onto the page,
                // then its cycle back to `contact:0`.
                (7, "focus=contact:0"),
                (8, "focus=close-cards"),
                (9, "focus=cards-title"),
                (10, "focus=contact:0"),
                (11, "focus=close-cards"),
                (12, "focus=route-open:4"),
            ];
            if with_page {
                t.push((13, "page=conversation"));
            }
            t
        };
        let none = std::collections::BTreeSet::new();
        let contact = CaseContact::sole(
            "x",
            &none,
            &std::collections::BTreeSet::from(["0".to_owned()]),
        )
        .expect("the sole contact of an identity that held none");
        let (dir, mut s) = scripted(&trace(true));
        let step = s.start_conversation_with_contact(&contact, Duration::from_millis(200));
        assert_eq!(step.get(keys::RESULT), Some(&json!(keys::PASS)), "{step:?}");
        assert_eq!(
            inputs(&dir),
            [
                "TAB", "ENTER", "TAB", "TAB", "TAB", "ENTER", "TAB", "TAB", "TAB", "TAB", "ENTER",
                "TAB", "ENTER"
            ]
        );
        let (_dir, mut s) = scripted(&trace(false));
        let step = s.start_conversation_with_contact(&contact, Duration::from_millis(200));
        assert_eq!(step.get(keys::RESULT), Some(&json!(keys::FAIL)), "{step:?}");
    }

    /// A message is typed into the composer before Send is looked for,
    /// and a text the keys cannot type is refused with nothing sent.
    /// Mutation: `send_message` pressing Send before typing -- the
    /// sequence assert fails.
    #[test]
    fn a_message_is_typed_into_the_composer_and_then_sent() {
        let (dir, mut s) = scripted(&[
            (0, "focus=conversation-title"),
            (1, "focus=composer"),
            (2, "focus=send"),
        ]);
        let step = s.send_message("hello-1", Duration::from_millis(200));
        assert_eq!(step.get(keys::RESULT), Some(&json!(keys::PASS)), "{step:?}");
        assert_eq!(
            inputs(&dir),
            ["TAB", "text hello-1", "TAB", "ENTER"],
            "the text in the composer, then Send"
        );
        for refused in ["Hello", "two words", ""] {
            let (dir, mut s) = scripted(&[(0, "focus=composer")]);
            let step = s.send_message(refused, Duration::from_millis(200));
            assert_eq!(
                step.get(keys::RESULT),
                Some(&json!(keys::FAIL)),
                "{refused:?}"
            );
            assert!(calls(&dir).is_empty(), "{refused:?} sent something");
        }
    }

    /// A Contacts row is the case's, and can be pressed or deleted, only
    /// when the identity held no contact before the case's step and holds
    /// exactly one after: Contacts' handles are positions in name order,
    /// so with any contact held before, the difference names the last
    /// position -- here "2", the owner's "zoe" while the host's "host" is
    /// "1" -- and no `CaseContact` is made; `holds_no_contact`, the check
    /// a case makes before its step, refuses the same `before`. Mutation:
    /// `sole` without its `holds_no_contact` check, falling back to the
    /// difference -- the assert "a positional handle under an identity
    /// that held contacts" gets `Ok("2")` and fails; `holds_no_contact`
    /// always `Ok` -- that assert fails too.
    #[test]
    fn a_contact_is_the_cases_only_when_the_identity_held_none_before() {
        let set = |h: &[&str]| {
            h.iter()
                .map(|s| (*s).to_owned())
                .collect::<std::collections::BTreeSet<_>>()
        };
        // Before: "ada" 0, "zoe" 1. After the host's card: "ada" 0,
        // "host" 1, "zoe" 2.
        let held = CaseContact::sole("x", &set(&["0", "1"]), &set(&["0", "1", "2"]));
        assert!(
            held.as_ref()
                .is_err_and(|e| e.contains("cannot tell the case's contact from the owner's")),
            "a positional handle under an identity that held contacts: {held:?}"
        );
        assert!(
            CaseContact::sole("x", &set(&["0"]), &set(&["0"])).is_err(),
            "held one, none new"
        );
        // What a case checks before it makes anything under an identity.
        assert!(
            holds_no_contact("x", &set(&["0"]))
                .is_err_and(|e| e.contains("cannot tell the case's contact from the owner's")),
            "an identity holding a contact is refused before the case's step"
        );
        assert_eq!(holds_no_contact("x", &set(&[])), Ok(()));
        assert_eq!(
            CaseContact::sole("x", &set(&[]), &set(&["0"])).map(|c| c.handle().to_owned()),
            Ok("0".to_owned()),
            "the sole contact of an identity that held none"
        );
        assert!(
            CaseContact::sole("x", &set(&[]), &set(&[])).is_err(),
            "none after"
        );
        assert!(
            CaseContact::sole("x", &set(&[]), &set(&["0", "1"])).is_err(),
            "several after none"
        );
    }

    /// The case's own row is the one handle `after` holds and `before`
    /// did not; none or several is no answer, and the owner's rows,
    /// held before, are never it. Mutation: taking the first of `after`
    /// -- the owner's row "1" would be returned and the assert fails.
    #[test]
    fn the_one_new_handle_is_found_by_difference_and_only_when_one() {
        let set = |h: &[&str]| {
            h.iter()
                .map(|s| (*s).to_owned())
                .collect::<std::collections::BTreeSet<_>>()
        };
        assert_eq!(
            the_one_new("x", &set(&["1", "2"]), &set(&["1", "2", "7"])),
            Ok("7".to_owned())
        );
        assert!(
            the_one_new("x", &set(&["1"]), &set(&["1"])).is_err(),
            "none"
        );
        assert!(
            the_one_new("x", &set(&["1"]), &set(&["1", "5", "6"])).is_err(),
            "several"
        );
    }

    /// An add expected `unchanged` (an address held under another
    /// identity) passes on that result and fails on `added`, and the
    /// reverse. Mutation: `answered_as` ignoring `kind` -- one of the
    /// two asserts fails.
    #[test]
    fn an_add_is_held_to_the_result_it_expects() {
        let lines = |l: &[&str]| l.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        let held = lines(&[
            "ui-trace add=unchanged lines=1",
            "ui-trace page=peers-add-trust",
        ]);
        let wants = ["add=unchanged lines=1", "page=peers-add-trust"];
        assert_eq!(answered_as(&held, "unchanged", &wants), Ok(Ok(())));
        assert_eq!(
            answered_as(&held, "added", &["add=added lines=1"]),
            Ok(Err("answered add=unchanged lines=1".to_owned()))
        );
        let made = lines(&[
            "ui-trace add=added lines=1",
            "ui-trace page=peers-add-trust",
        ]);
        assert_eq!(
            answered_as(&made, "unchanged", &wants),
            Ok(Err("answered add=added lines=1".to_owned()))
        );
    }

    /// A trust row's Remove goes by its own control, the dialog's confirm
    /// and a read of the page, and is done only once the row is no longer
    /// drawn; a row still drawn after the confirm (a refused or failed
    /// removal) fails the step. Mutation: `remove_trust_row` without its
    /// `until_gone` -- the refused run passes and the second assert fails.
    #[test]
    fn a_trust_row_is_removed_only_when_it_leaves_the_page() {
        let trace = |refused: bool| {
            let after = if refused {
                "focus=remove:5"
            } else {
                "focus=trust-title"
            };
            vec![
                (0, "page=trust"),
                (0, "focus=trust-title"),
                (1, "focus=remove:3"),
                (2, "focus=remove:5"),
                (3, "focus=trust-cancel"),
                (4, "focus=trust-confirm"),
                (5, after),
                // The read: one TAB onto the page, then its cycle.
                (6, "focus=trust-add"),
                (7, "focus=trust-title"),
                (8, "focus=remove:3"),
                (
                    9,
                    if refused {
                        "focus=remove:5"
                    } else {
                        "focus=trust-add"
                    },
                ),
                (10, "focus=trust-add"),
            ]
        };
        let (dir, mut s) = scripted(&trace(false));
        let step = s.remove_trust_row("5", Duration::from_millis(200));
        assert_eq!(step.get(keys::RESULT), Some(&json!(keys::PASS)), "{step:?}");
        assert_eq!(
            inputs(&dir)[..5],
            ["TAB", "TAB", "ENTER", "TAB", "ENTER"],
            "its own Remove (past another row's), then the confirm"
        );
        let (_dir, mut s) = scripted(&trace(true));
        let step = s.remove_trust_row("5", Duration::from_millis(200));
        assert_eq!(step.get(keys::RESULT), Some(&json!(keys::FAIL)), "{step:?}");
        let detail = step
            .get(keys::DETAIL)
            .and_then(Value::as_str)
            .unwrap_or_default();
        assert!(detail.contains("remove:5 still drawn"), "{detail}");
    }

    /// A Peers row's Remove goes by its own menu and Remove, and is done
    /// only once the row is no longer drawn; a row still drawn after the
    /// Remove (dropped, refused or failed) fails the step. Mutation:
    /// `remove_peer_row` without its `until_gone` -- the refused run
    /// passes and the second assert fails.
    #[test]
    fn a_peers_row_is_removed_only_when_it_leaves_the_page() {
        let trace = |refused: bool| {
            vec![
                (0, "page=peers"),
                (0, "focus=peers-title"),
                (1, "focus=row-menu:1"),
                (2, "focus=row-menu:4"),
                (3, "focus=row-remove:4"),
                (
                    4,
                    if refused {
                        "focus=row-menu:4"
                    } else {
                        "focus=peers-title"
                    },
                ),
                // The read: one TAB onto the page, then its cycle.
                (5, "focus=peers-add"),
                (6, "focus=peers-title"),
                (7, "focus=row-menu:1"),
                (
                    8,
                    if refused {
                        "focus=row-menu:4"
                    } else {
                        "focus=peers-add"
                    },
                ),
                (9, "focus=peers-add"),
            ]
        };
        let (dir, mut s) = scripted(&trace(false));
        let step = s.remove_peer_row("4", Duration::from_millis(200));
        assert_eq!(step.get(keys::RESULT), Some(&json!(keys::PASS)), "{step:?}");
        assert_eq!(
            inputs(&dir)[..4],
            ["TAB", "TAB", "ENTER", "ENTER"],
            "its own menu (past another row's), then its Remove"
        );
        let (_dir, mut s) = scripted(&trace(true));
        let step = s.remove_peer_row("4", Duration::from_millis(200));
        assert_eq!(step.get(keys::RESULT), Some(&json!(keys::FAIL)), "{step:?}");
        let detail = step
            .get(keys::DETAIL)
            .and_then(Value::as_str)
            .unwrap_or_default();
        assert!(detail.contains("row-menu:4 still drawn"), "{detail}");
    }

    /// A control named with its handle is pressed on that row, TAB
    /// passing the rows of the same kind before it: what every step that
    /// acts on "the case's row, not the list's first" rests on. Mutation:
    /// `tab_to` matching a key's kind (`conversation:`) for a full key --
    /// ENTER lands on `conversation:3` and the step fails.
    #[test]
    fn a_control_is_pressed_by_its_own_handle_past_other_rows() {
        let (dir, mut s) = scripted(&[
            (0, "focus=conversations-heading"),
            (1, "focus=conversation:3"),
            (2, "focus=conversation:7"),
            (3, "page=conversation"),
        ]);
        let step = s.press_control(
            "conversation:7",
            &["page=conversation"],
            Duration::from_millis(500),
        );
        assert_eq!(step.get(keys::RESULT), Some(&json!(keys::PASS)), "{step:?}");
        assert_eq!(inputs(&dir), ["TAB", "TAB", "ENTER"]);
    }

    /// Contacts is read only from a list the app answered: Try again
    /// drawn fails the read naming it, no row and no `contacts-empty`
    /// heading (a read still running) fails it, and the heading alone
    /// reads as none held. Mutation: `contacts_answered` without its
    /// `contacts-empty` check -- the assert "no row and no heading is no
    /// read" gets `Ok({})` and fails; without its Try again check -- the
    /// assert "Try again is named" gets the other refusal and fails.
    #[test]
    fn a_contacts_read_is_one_the_app_answered() {
        let read = |mid: &str| {
            let (_dir, mut s) = scripted(&[
                (0, "page=cards"),
                (0, "focus=cards-title"),
                (1, mid),
                (2, "focus=close-cards"),
                (3, "focus=cards-title"),
                (4, mid),
            ]);
            s.read_contacts(10)
        };
        assert_eq!(
            read("focus=contacts-empty"),
            Ok(std::collections::BTreeSet::new()),
            "the heading of a read list with no row"
        );
        assert_eq!(
            read("focus=contact:0"),
            Ok(["0".to_owned()].into()),
            "a row"
        );
        let unread = read("focus=contacts-try-again");
        assert!(
            unread.as_ref().is_err_and(|e| e.contains("Try again")),
            "Try again is named: {unread:?}"
        );
        let (_dir, mut s) = scripted(&[
            (0, "page=cards"),
            (0, "focus=cards-title"),
            (1, "focus=close-cards"),
            (2, "focus=cards-title"),
            (3, "focus=close-cards"),
        ]);
        let reading = s.read_contacts(10);
        assert!(
            reading.as_ref().is_err_and(|e| e.contains("not read yet")),
            "no row and no heading is no read: {reading:?}"
        );
    }

    /// A contact is pressed, to delete it or to start a conversation, only
    /// while Contacts, read again just before the press, is exactly its
    /// row: with another row drawn the step fails and nothing is pressed
    /// on Contacts. Mutation: `delete_contact` without its `still_sole`
    /// -- the assert "the read, then the row, the overflow and its
    /// Delete" fails; `start_conversation_with_contact` without it -- the assert
    /// "a start under a second row fails" fails.
    #[test]
    fn a_contact_is_pressed_only_while_it_is_the_identitys_sole_one() {
        let contact = CaseContact::sole(
            "x",
            &std::collections::BTreeSet::new(),
            &std::collections::BTreeSet::from(["0".to_owned()]),
        )
        .expect("the sole contact of an identity that held none");
        // Delete: on Contacts, the read, the row, the overflow, its
        // Delete (the menu's first item, focused as it opens), and the
        // read that finds it gone.
        let (dir, mut s) = scripted(&[
            (0, "page=cards"),
            (0, "focus=cards-title"),
            (1, "focus=contact:0"),
            (2, "focus=close-cards"),
            (3, "focus=cards-title"),
            (4, "focus=contact:0"),
            (5, "focus=contact-title"),
            (6, "focus=contact-options"),
            (7, "focus=contact-delete"),
            (8, "focus=cards-title"),
            (9, "focus=contacts-empty"),
            (10, "focus=close-cards"),
            (11, "focus=cards-title"),
            (12, "focus=contacts-empty"),
        ]);
        let step = s.delete_contact(&contact, Duration::from_millis(200));
        assert_eq!(step.get(keys::RESULT), Some(&json!(keys::PASS)), "{step:?}");
        assert_eq!(
            inputs(&dir)[..8],
            ["TAB", "TAB", "TAB", "TAB", "ENTER", "TAB", "ENTER", "ENTER"],
            "the read, then the row, the overflow and its Delete"
        );
        let (dir, mut s) = scripted(&[
            (0, "page=cards"),
            (0, "focus=cards-title"),
            (1, "focus=contact:0"),
            (2, "focus=contact:1"),
            (3, "focus=close-cards"),
            (4, "focus=cards-title"),
            (5, "focus=contact:0"),
            (6, "focus=contact-title"),
            (7, "focus=contact-options"),
            (8, "focus=contact-delete"),
        ]);
        let step = s.delete_contact(&contact, Duration::from_millis(200));
        assert_eq!(
            step.get(keys::RESULT),
            Some(&json!(keys::FAIL)),
            "a delete under a second row fails: {step:?}"
        );
        assert!(
            !inputs(&dir).iter().any(|i| i == "ENTER"),
            "nothing pressed under a second row: {:?}",
            inputs(&dir)
        );
        let detail = step
            .get(keys::DETAIL)
            .and_then(Value::as_str)
            .unwrap_or_default();
        assert!(
            detail.contains("no longer the identity's sole contact"),
            "{detail}"
        );
        // Start: the menu, Contacts, then the same read finding two rows.
        let (dir, mut s) = scripted(&[
            (0, "focus=conversations-heading"),
            (1, "focus=app-options"),
            (2, "focus=app-join"),
            (3, "focus=app-trust"),
            (4, "focus=app-peers"),
            (5, "focus=app-contacts"),
            (6, "page=cards"),
            (6, "focus=cards-title"),
            (7, "focus=contact:0"),
            (8, "focus=contact:1"),
            (9, "focus=close-cards"),
            (10, "focus=cards-title"),
            (11, "focus=contact:0"),
            (12, "focus=close-cards"),
            (13, "focus=route-open:4"),
            (14, "page=conversation"),
        ]);
        let step = s.start_conversation_with_contact(&contact, Duration::from_millis(200));
        assert_eq!(
            step.get(keys::RESULT),
            Some(&json!(keys::FAIL)),
            "a start under a second row fails: {step:?}"
        );
        assert_eq!(
            inputs(&dir).iter().filter(|i| *i == "ENTER").count(),
            2,
            "no row pressed after the menu's two ENTERs: {:?}",
            inputs(&dir)
        );
    }

    /// The handles of one kind of control are read off a TAB cycle by
    /// their prefix, each once. Mutation: matching a prefix without its
    /// colon -- `contact-delete` would be a handle, and the assert fails.
    #[test]
    fn the_handles_of_a_kind_are_read_off_a_cycle_by_prefix() {
        let cycle = "close-cards contact:3 contact:9 contact-delete contact:3 row-menu:1";
        assert_eq!(
            handles_in(cycle, "contact:"),
            ["3", "9"].map(str::to_owned).into()
        );
        assert_eq!(
            handles_in(cycle, "remove:"),
            std::collections::BTreeSet::new()
        );
    }
}
