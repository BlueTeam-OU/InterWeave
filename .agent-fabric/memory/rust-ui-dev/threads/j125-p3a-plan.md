---
role: "rust-ui-dev"
class: threads
topic: "j125-p3a-plan"
description: "j125 P3a (Stage 22 step 1 wiring without admin.endpoints) plan facts and the A0-A7/U1-U6 questions, 2026-11-25"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 8bee568f1c5f7d7c
---

## j125 P3a (Stage 22 step 1 wiring without admin.endpoints) plan facts and the A0-A7/U1-U6 questions, 2026-11-25

code-plan report 2026-11-25 on 36a12d2ba (fold of main into the j125 branch). Verified by me on the tree:
- A0 GATE: plan s30 lines 8175-8179 order "ADR-0067 batch, then admin add/remove/set_advertise, then steps 1-3";
  only no-id-form work is allowed before. P3a may not be allowed until the methods land — asked architect-cto.
- IPC: 16 connections total / 4 admin by default (LOCAL-IPC.md:179, ceilings 64/16 profile-config ipc.rs:99-113);
  each TransportClient keeps a standing admin.status port (client.rs:1168) -> N clients exhaust admin at ~4.
- store.rs:798 truncate_wal: "ONE CONNECTION IS ASSUMED" -> a handle per identity must amend + test it.
Design proposed: held list = first authored human-client entry + overlay `added` admitting human-client (never
leasable_endpoints whole); one HumanStore handle (speaking_as) + TransportClient + FacadeSide per identity;
only first reads status (TransportClient::without_status builder); app-core Roster<B,A> polls sides concurrently
(futures-util), Standing summaries before start; one UiModel per identity made at first front; switch order:
drain events vs old front, act, close old snackbar, surface.front_changed(), swap; last-in-front in store settings
row. ~11 commits (store x2, fake self-test, transport-client, ui-model prose, app-core x3, ui-slint, desktop, e2e
over a hand-planted added entry like apps/transportctl/tests/endpoint.rs:349). With 8 view commits -> past 16:
land views first or split.
Questions A1 slots/Overloaded, A2 channels join, A3 lease an added entry before set_advertise, A4 trust per
identity first?, A5 held list + creation order, A6 connection per identity, A7 settings row text owner.
U1-U6 to ux-designer (Chats between switch and listing, read-unkept kept across switch, Your identities before
the page, refused-slot row text, row order, cross-fade) — held until A0 is ruled.

RULED 2026-11-25 by architect-cto (REPLY 01a2119c-3445, full: fabric-history --thread 01a2119c-3445-7d4e-83cc-be751e9ec342 --full):
- A0 YES on condition: a build from that head holds the FIRST identity and no other, behaves as main for it; first
  leases as today, no advertise assertion until set_advertise. A3: before the methods the held list is the first
  alone; an `added` entry is not leased.
- A4: Add unreachable until every trust act carries the front identity's endpoint + first's seed runs; trust per
  identity lands before or with Add.
- A1: one status port, first identity's client; Overloaded data conn = identity cannot act now, retry at today's
  pace; open order: front, then default, then list order; never close one identity's session for another.
- A2: first identity alone joins channels.desired.
- A5: held list as proposed via profile-config readers; check "first authored human-client entry" == what main
  leases today (tell before building if it can differ). Order: first, then own_cards.created_at, id tiebreak. Add
  that clause to the ux-designer-01 questions (contact-cards.md 5.1 is theirs).
- A6: ONE SHARED CONNECTION — a handle per identity = shared conn + local_endpoint_id; store health is one for all
  (cannot commit unread -> every identity releases). No store.rs:798 amendment; test that two handles share one conn.
- A7: settings row, written at switch, lost with discard; missing/unknown id -> default if an identity, else first.
- architect-cto supplies the s30 note, s13 slot row/order, STATE.md on a for/ branch off my j125 branch; REQUEST to fold follows.
2026-11-25 later: architect-cto REPLY 01a2119e: CLI --endpoint stays as #752 until the CLI identity verbs, then resolves
within A5's list and refuses a later authored entry by a reason of its own (name mine). ux-designer-01 REPLY 01a2119f:
U1-U6 queued as their j185, none blocks binding the model.
PR #761 OPENED (views + j131 record folded, head 43341b0c5, 10 work/0 fix, not boundary). Owed before review: fold
architect-cto's for/ text supply (REQUEST to come), full suite, blind review, post, arm. LC REQUEST 01a211a0 to
language-culture-en for the 28 PLACEHOLDER (en) keys (labels.rs 1542-1630). Wiring = next batch, after #761 merges.
2026-11-25: folded architect-cto's e5592d726 (texts, j150) at 42cb8219d, pushed; j150 to mark delivered (start/deliver
needs j125 paused — do after a commit). LC REPLY 01a211a6: final English applied in the tree (4 changed, NotSent split
InOther/InOthers by one_other, 28 markers out) — commit with trailer "Supplier-Review: one cold read (Explore,
sonnet) of the 28 composed texts, with where each is shown and the defined terms"; then full suite, review, arm #761.
Store A6 agent (code-high) STOPPED by weekly rate limit (resets 2026-11-26 19:00 Europe/Rome); partial work in
worktree ~/projects/interweave/.claude/worktrees/agent-a3607906f137a330e (branch worktree-agent-a3607906f137a330e),
it was appending unit tests to store.rs. Resume it by SendMessage after the reset, or read its diff.
U1-U6 ANSWERED (provisional until merged) by ux-designer-01 REPLY 01a21307, identities.md on their branch 3241b0b4c:
U1 old rows leave at once; empty until read; >250 ms ChatsLoading progress row; fail -> ChatsLoadFailed + Try again
(focus to switch, F23). U2 keep each identity's model (SESSION_ITEM_CAP each). U3 hidden. U4 both IdentityUnavailable,
Overloaded no Try again; StorageDegraded notice once, no identity named. U5 architect-cto's order. U6 new rows fade in
150 ms, no cross-fade, none under reduced motion. Acceptance 27-31; case 27 needs a delayable/failable store read in tests.
HANDOFF 2026-11-25 ~15:30Z: #761 head af9c9fe47 (final English committed+pushed, 12 work/0 fix). j150 DELIVERED.
Next in a fresh session: fold origin/main (8 commits), workspace tests --no-fail-fast under with_display + cargo
xtask checks, then fabric-review brief + code-review dispatch on the folded head, fabric-pr post-review 761, arm
(>= 8 work: review is the gate; not boundary). Then wiring batch (new branch after #761 merges): store A6 agent
resumes after the rate-limit reset; U1-U6 answers above.
2026-11-25 ~16:30Z session 3e0d10a5: r1 review posted on df05e5b5 (F1-F5 P2,P2,P3x3, judged real); fixes a243a9998..fedf75f6a
pushed (fix agent). r2 re-review on fedf75f6: F1-F5 fixed, F6 P3 (vacuous assert) -> fixed 8667f1126 (mutation: branch break
fails going_back_to_one). Then folded origin/main (43 commits, admin.endpoints batch) at fa87e8e00, NOT yet pushed;
workspace suite running. r2 report at scratchpad report-761-r2.md NOT POSTED: GitHub Pull Requests major outage
("unexpected end of JSON input" x3). Next: post r2 (fabric-pr post-review 761 < report-761-r2.md), push, then a full
mode:review over merge-base..HEAD (fold inside a re-review range breaks coverage), post, arm. Flakes OBSERVATION to
rust-services-dev-01 (01a21354): fake.rs:2402 and claude_channel.rs:2097 failed under load, 3/3 pass alone.
2026-11-25 ~16:45Z: #761 ARMED on 8667f1126 (12 work, 6 fix) on the owner's "arm 761"; r2 posted after GitHub's PR outage,
r3 Finding: none. Local fold of main was dropped unpushed (main's 43 commits = admin.endpoints batch, no human crates).
Next: wiring batch on a new branch after merge; carried risks from r1-r3: snackbar one-at-a-time depends on root, focus on
switch-snackbar timeout, one-identity Unavailable disables Send with no reason (main kept Send active) — settle in wiring.
2026-11-25 ~18:00Z: #761 MERGED 9657c8e42 (12w/6f). Wiring batch branch develop-qzapp/rust-ui-dev-02/feat/j125-stage22-step1-wiring
(off 9657c8e42, in the j125 working copy). Old A6 agent not resumable (other session); its partial diff saved as scratchpad
store-a6-partial.patch (applies to main; store untouched on main since) and handed to a new code-high agent to finish
(shared Arc<Mutex<Core>>, handle_speaking_as). Next after store: transport-client without_status, app-core Roster, ui-slint, desktop, e2e.
2026-11-25 ~19:00Z: store A6 DONE ae4717e66 on the wiring branch (pushed; Arc<Mutex<Core>>, handle_speaking_as, 4 tests +
panic test, M1-M5 mutations). transport-client without_status agent dispatched. admin.endpoints add/remove/set_advertise
ARE ON MAIN -> plan s30 note says first-alone clause ends; asked architect-cto (a) build decision 5 now vs (b) keep
first-alone this batch (my proposal), QUESTION 01a213dc. Building only what is the same under both until the ruling.
RULED (b) by architect-cto REPLY 01a213de: this batch holds the first identity alone, leases as main; roster takes any length,
composition hands one entry. NEXT batch = held list widens + set_advertise assertion before every lease (first's included)
in ONE batch, plus LC request for the refusal notice; no release tagged without the assertion; Add still unreachable.
architect-cto supplies a dated s30 note to my wiring branch (fold it when the REQUEST comes).
HANDOFF 2026-11-25 ~19:30Z (session 3e0d10a5 bound to j151 after delivering it; fresh session needed for j125):
Wiring branch develop-qzapp/rust-ui-dev-02/feat/j125-stage22-step1-wiring pushed at 7e4e7eed2 (ae4717e66 store + architect-cto's
s30 note fold, j151 delivered). NOT YET ON THE BRANCH: transport-client without_status = commit f012d0a64 on local branch
worktree-agent-a1cc0067c6d79bfca (worktree ~/projects/interweave/.claude/worktrees/agent-a1cc0067c6d79bfca): cherry-pick it,
push, then remove that worktree + branch. Reviewed by me: reads_status guard in tick_connectivity AND set_connectivity (pushed
ServerState ignored too: accepted); test a_client_that_reads_no_status_opens_no_admin_connection (Counting fake), both mutations fail.
Its note: trust_port/peers_port open short admin conns per call -> roster routes trust/address acts through one client at a time.
NEXT: app-core roster.rs Roster<B,A> (one FacadeSide per held identity, front, switch order A1, last-front settings row A7,
composition hands ONE entry per ruling (b)), then desktop composition + ui-slint binding, then e2e; then PR, full suite, review, arm.
Told rust-ui-dev-01 (REPLY 01a213e9): generic bindings, Roster name provisional, PR number when it opens (their j315 blocks on it).
2026-11-25 ~19:45Z (fresh session 8e01611e): without_status cherry-picked as e38f2f30b, pushed; agent worktree a1cc0067 + branch removed.
app-core Roster + store last-front settings row dispatched to a code-high worktree agent (base e38f2f30b); on its report: review diff,
cherry-pick onto the wiring branch, push. Then desktop composition + ui-slint binding, e2e, PR.
ux-designer-01 REPLY 01a2141c (2026-11-25): U1-U6 final on #762 (armed 0ceeb9ffe), §5.4 changed vs 01a21307: off-front read lands in
that identity's model, nothing drawn; switch back during pending read starts no 2nd read, 250 ms from read start; off-front failure
shows no row, next switch back re-reads (also after switch away while failure shown); rows arrive silent, focus stays;
ChatsLoadFailed announced once if shown on Chats; F21 covers config-Off + no lease; acceptance 31 = three identities; 27 = six runs.
MINE TO SETTLE (PR #762 comment 7171882366), at the ui-slint/e2e step: how acc. 31's three identities are held without §6.1's list
(likely: roster/model tests with a planted list, composition holds first alone); store-read delay/fail hook for 27 (candidate:
app-core test_hooks StoreFaults / with_store_faults); adb sequence for rust-ui-dev-01's R2-after-K1 runs. Pre-existing: Switcher
always carries IdentitiesTitle (ui-model identities.rs:443-450) though §6.1 hides it until its page exists — fix in ui-model.
2026-11-25 ~20:30Z: Roster landed on wiring branch: 1702f6e2c store last_front row, c7d560817 store own_card_created_at, bdd1d0b5d
app-core roster.rs (Roster::new/turn/execute/switch/close, FrontChange hooks drain/answered/close_switch_snackbar/front_changed,
first-alone tests incl. roster-of-one == FacadeSide). Pushed. OPEN DESIGN for desktop step: switch() calls FrontChange on the
facade thread, but the model is on the toolkit thread -> likely model side does drain/close/front_changed itself, sends commands
then a Switch message; roster then wants a plain set_front (+row). U2 one UiModel per identity needs ModelSide refactor
(Surface owned by value; add front-changed hook on Surface). Agent choices to confirm: no-card identities sort after carded;
failed last-front write leaves switch done; turns sequential (a slow open holds others' turn for that pass).
2026-11-26: model-side + desktop wiring dispatched (code-high, base bdd1d0b5d): model side does drain/send/close snackbar/surface
front_changed then a switch message; Roster gets set_front (replaces FrontChange); identity-tagged crossing wrapper; one UiModel
per identity behind one Surface; desktop ipc.rs/facade_thread.rs build Roster with others empty. Main is 74 commits ahead: fold
before review. Then e2e, PR, full suite, review, arm.
2026-11-26: architect-cto REQUEST 01a21551 (queued j152): pending-add record (ADR-0061 d.7 A 2026-11-26, STATE.md l.45 on #766)
built with the desktop add-form batch. REPLIED 01a21552: joins j152 after j125 + held-list/set_advertise batch + A4 trust per
identity; asked bound (propose IDENTITY_CAP rows) and which discard (store discard orphans a sealed key). Nothing before #766 merges.
RULED architect-cto REPLY 01a21553 (j152 pending-add): bound 64 rows, no eviction, past it = cannot be written (no seal/key/add,
form says as store failure); settle at start + list open runs before form opens. "Discard" = the form's alone; a store discard
(ADR-0060 d.6) takes the rows, deletes no key, runs no settle, no dir scan: residue accepted. Text lands in their j874 after #766;
if j152 starts before it is on main, tell architect-cto and they supply it to my branch; cite 01a21553 until then.
2026-11-26 ~03:00Z: model side + desktop landed: acce0f433 app-core (Crossing{Command,Front}, ModelSide::switch/hold/apply_as,
behind Vec, Roster::set_front replaces switch/FrontChange), a78ddbf4d human-desktop (Roster in ipc.rs, ToFacade::Front, Held
OnceLock, Profile.default). Folded origin/main (97) clean, pushed. Full suite running (scratchpad suite-wiring.txt). Not built:
switch renders on next turn; front_changed surface does nothing (drafts/window place); held_changed not fed. design §5.4 is on
#762 (unmerged at the time). Next: suite green -> open PR (count work commits; < 8 needs architect-cto word) -> review -> arm.
2026-11-26: suite green (rc 0) on 1f14da8cb (fold). PR #769 OPENED (8 work, boundary: 9 files; >=8 work so review is the gate).
r1 blind review dispatched on 3782a9afb..1f14da8cb (request scratchpad review-769.yaml, brief-769.md, session 8e01611e).
Told rust-ui-dev-01 the PR (INFO 01a215de). Next: post-review 769, judge findings, fix, re-review, arm.
#769 r1 POSTED on 1f14da8cb (pullrequestreview-6068158824): 0 P1/P2, F1-F3 P3 (root facts only on front model; last_front read
error swallowed; OverBound->Degraded under untested "never"). Judgement dispatched. Then fix (Answers: trailer), re-review via
fabric-review next review-769.yaml --pr 769 --head <new>, post, arm (8 work).
#769 r1 judged: F1 partly (daemon fact real; Android-only facts never meet a switch), F2 real, F3 partly (mislabel real; claim
pinned by headless.rs over_the_real_binding_with_no_daemon...). All unreachable in this build. Fix agent dispatched (code-medium,
base 1f14da8cb): RootFacts on ModelSide, Roster::front_unread reported once, facade build error carries its class.
#769 fixes pushed: 8cfc58757 F1 RootFacts, 5834981a7 F2 front_unread, f8c856779 F3 FacadeFault (rusqlite dev-dep in desktop).
r1 saved (fabric-review save 769 1, from the working copy). r2 re-review dispatched on 1f14da8cb..f8c856779 (review-769-rr2.json).
Next: post r2, arm if clean (8 work, 3 fix).
#769 r2 POSTED+saved on f8c856779 (F1-F3 fixed; F4, F5 P3 new, judged real). Fixes: 5bd018686 F4 (line "start went on without
it"), 4d9d8e744 F5 (debug_assert behind.is_empty in start_busy/start_refused/unlock_facts + 3 should_panic tests). Pushed.
r3 dispatched on f8c856779..4d9d8e744 (review-769-rr3.json). Next: post r3, save 3, arm (8 work, 5 fix) if Finding: none.
#769 r3 posted+saved (Finding: none, F1-F5 fixed). ARMED on 4d9d8e744 (8 work, 5 fix, boundary, count rule). wait-merged running.
Carried risks for the next batch (held list widens): silent drops on held-set mismatch (apply_as/execute/set_front unheld), turn
sequential (blocking open stalls all), problem/log lines name no identity, F5 guard debug-only, front_changed surface no-op,
held_changed not fed. After merge: tell rust-ui-dev-01 merge sha; j125 next = held list widens + set_advertise batch (architect-cto).
2026-11-26 ~05:30Z: #769 MERGED 6580777f1 (8w/5f). Told rust-ui-dev-01 (INFO 01a21640, incl. set_front rename + F5 assert note).
NEXT j125 batch (new branch off main): held list widens (first + human-client `added` entries via profile-config readers, A5
order) + set_advertise assertion before EVERY lease incl. first, ONE batch; LC request for the refusal notice text; no release
without the assertion; Add still unreachable (A4). Carry #769's risks list (above). Then view: held_changed feed, front_changed
surface (drafts/window place), switch render; ux §5.4 + acc. 27-31 (on #762) and the 3 questions on #762 comment 7171882366.
2026-11-26 next batch: branch develop-qzapp/rust-ui-dev-02/feat/j125-stage22-held-list-advertise (off 6580777f1, nothing committed).
Plan (Plan agent, verified ADR-0061 d.5 + LOCAL-IPC:474 + plan s30 ~8494): assertion in TransportClient::open (client.rs:1167-1191)
as a polled future on a short Endpoints admin conn; any non-Ok = NotHidden; held list = first authored human-client +
overlay added (EndpointOverlay::read_within); FromFacade::Held feed of HeldIdentity; TryAgain intent -> Command::Reopen as that
identity; SessionProblem::NotHidden in client-api; texts already in labels.rs. ASKED architect-cto QUESTION 01a216b4-60bd
(daemon-down = Reconnecting?, Android/CLI scope, blind vs read-first, missing key/alias fallback, overlay default, e2e seam)
and p2p-network-dev QUESTION 01a216b4-61c0 (set_advertise fail/block seam). Build only what is the same under every answer.
p2p answers (both holders, REPLY 01a216b5-d5bf -01, 01a216b5-e764 -02): no fault seam in the daemon binary, none planned
(fault switch in shipped daemon = architect-cto boundary decision). composition runtime test-hooks: fail_publishes(n) ->
set_advertise BackendUnavailable; hold_next_endpoint_publish() blocks (PublishHold reached/release); fail_overlay_writes -> Internal.
Plan: fail/block cases = transport-client over a REAL in-process composition runtime built with test-hooks (as
composition/tests/endpoint_set.rs), plus scripted AdminPort unit tests; e2e = success + re-assert after daemon restart. -02 offers a
tests/support helper or a test-only daemon build on REQUEST. Daemon-real alternatives: SIGSTOP (block), stop+send+kill (fail).
Lesson: a TO-ROLE QUESTION reached both p2p holders, both answered.
RULED architect-cto REPLY 01a216b6 (2026-11-26): 1 daemon absent (BackendUnavailable/ShuttingDown/admin lost) = Reconnecting,
answered non-Ok incl. CapabilityDenied + ProtocolUnsupported = NotHidden+Try again; say in PR if admin-missing-beside-live-data
can't be told apart. 2 desktop+Android assert (type-enforced, not a flag); CLI --endpoint never asserts (stated where composed);
if Android can't fit, it stays first-alone like main till its batch. 3 blind set_advertise(false). 4 added entry w/ missing key =
held in key-missing (not leased/asserted); unreadable overlay never = "no added" (ux draws; asked ux-designer-01 QUESTION
01a216b7, interim: start error); first w/o alias -> card name else ShortEndpoint, nothing written. 5 default = overlay
effective().default if held (added incl.); front = last row if held, else that default, else first. 6 fail/block = scripted
admin tests mutation-checked; exit gate (b) "observed from daemon's side" unmet for those two -> name in PR body. architect-cto
supplies s30 note + s13 text on a for/ branch once the batch has a first commit: TELL THEM THE BRANCH then.
Branch fast-forwarded to 93e1f2cae. Assertion agent (code-high) dispatched.
ux-designer-01 REPLY 01a216bb: unreadable overlay = (b) start refusal on the existing refusal screen (provisional until j194 text on
#772 or next; they send the sha). Screen says: file path + reason per EndpointOverlayError class (cannot be read / not private /
too large / not expected format; LabelMember + CarryConflict keep their named command), nothing deleted, fix or restore then start
again, no in-app repair, no "start without it". Exit EX_CONFIG unless NotPrivate -> EX_NOPERM (my call: match store/lock = NOPERM).
New labels -> language-culture-en request when built.
ux final (provisional) REPLY 01a216cb: identities §6.1 "The list cannot be read at start", acceptance 32, §16 U7, commit 0ff6b6fda
on #772. Present overlay + read fails (any EndpointOverlayError) = refusal window, path = overlay's, key RefusalIdentitiesUnreadable
(new, LC words); NotPrivate -> existing RefusalNotPrivate. No Try again, no Delete stored data, Close only. Exit 78, 77 not private.
ABSENT overlay = first identity alone as today.
2026-11-26 ~09:15Z: assertion batch landed on branch held-list-advertise (pushed d8a0a2278, 6 work): 72738534b client-api NotHidden,
262614c0d local-client-fake set_advertise (p2p lane? REQUEST 01a216e8-08a7 to p2p-network-dev-02: ack/take; don't arm without it),
7e40cfb16 transport-client (TransportClient::new asserts, for_command_line doesn't; AssertingBinding; classify_assertion; plan
hunk DROPPED - plan is architect-cto's), f993e6939 app-core bound, 1c38078af human-cli, d8a0a2278 android-e2e real runtime test.
Sent architect-cto REPLY 01a216e8-079b: branch for their for/ supply, plan s30 sentences now false (~8477), failed publish =
BackendUnavailable = Reconnecting (can't tell from lost conn), questions Timeout->Reconnecting?, Overloaded->Reconnecting?.
NOT built yet: NotHidden -> IdentityState mapping, held list widening (profile overlay read, refusal case 32
RefusalIdentitiesUnreadable), HeldIdentity feed, TryAgain->Reopen, KeySource per identity, default from overlay.
p2p-network-dev-02 REPLY 01a216e9: 262614c0d ACKNOWLEDGED, rides my PR as is (fake is p2p's lane); offers a scripted fail/hold
switch in the fake as a commit to fold on request. Held-list agent (code-high, base d8a0a2278) dispatched: overlay read,
refusal case 32 (RefusalIdentitiesUnreadable PLACEHOLDER), key-missing held, overlay default, HeldIdentity feed, TryAgain->Reopen.
2026-11-26 ~09:00Z: folded architect-cto 35acd7f21 (ff; plan s30 note + s13 advertise bullet). e7b436e1b Overloaded -> Retry
(ruling B; row = IdentityUnavailable "No room", no Try again; told held-list agent via SendMessage). ux REPLY 01a2170d-19ce:
Timeout -> Starting unbroken between attempts, no Try again (provisional, their j197). REPLY 01a2170d-81cd to architect-cto
(fold done). j153 still QUEUED: deliver it ("commit 35acd7f21 on <branch>") when j125 next pauses/delivers (one active job).
Pushed e7b436e1b. Held-list agent running (base d8a0a2278 -> cherry-pick onto e7b436e1b; conflicts unlikely).
ux REPLY 01a2171f: §5.2 Starting item written (ae39cbd16 on #773, provisional): Timeout -> Starting unbroken; a Try-again retry
keeps Starting{after_try_again: true} (Try again disabled + progress) until an attempt is ANSWERED; acceptance 15 gains block x2
then succeed. Passed to the held-list agent.
rust-ui-dev-01 QUESTION 01a2172a (j315 Android step 3): asked to move Facade trait to app-core + make start_busy/start_refused/
unlock_facts RootFacts. REPLIED 01a2172b: I take move 1 in THIS batch (own app-core commit, names unchanged), send sha+PR; they
build on main after merge (or I split it out if they need it sooner). Move 2 not needed while first-alone; design question for
the multi-identity Android batch (model mutates those facts). OWED: the Facade-trait-to-app-core commit after the held-list agent.
rust-ui-dev-01 REQUEST 01a2172c (queued j154): cut the Facade trait move to app-core AHEAD as its own PR (their j315 batch built
on it); deliver PR number + merge sha to them. Agent (code-medium, worktree, checkout origin/main) dispatched. Plan: push its branch
as develop-qzapp/rust-ui-dev-02/refactor/facade-trait-app-core, open PR (my one open PR), blind review, arm on architect-cto's
word (<8 work; rust-ui-dev-01 offered to ask). Then j125 batch PR after it merges (one open PR per agent). Item 2 settled.
ux CORRECTION REPLY 01a21746 (2df5c3d1e on #773): session notice slot still shows Reconnecting / NoDaemon as today during
Starting; only row/switcher/composer read Starting. Acceptance 15 checks notice shows Reconnecting until lease. Told agent.
rust-services-dev-01 REPLY 01a21763: #761 flakes closed: fake.rs ingress_refused fixed by #774 (1c301afa9); desktop-e2e
"pull 1: PeerUnknown" = daemon race, p2p-network-dev-01 j233 e9553fe4a (not on main yet). If it reappears before j233 lands: known.
j154: PR #775 OPENED (facade trait -> app-core, 383e8da79 + 80b5d633f, base b585bddb3, 2 work). Blind review dispatched
(review-775.yaml). Then post, ask architect-cto for --authorization word (<8), arm, wait-merged, tell rust-ui-dev-01 PR + merge sha.
Agent worktree agent-aabd7bba195c28187 (branch facade-trait-move + worktree-agent-...) to remove after the agent's background ends.
#775 r1+r2 posted (Finding none at 6fe547d55, 2w/1f). Asked architect-cto for AUTHORIZES (REQUEST 01a21779-700a); then fabric-pr arm 775 --authorization <id>.
#775 tree checks FAILED: unused dep interweave-local-client-api in human-desktop after the move; move agent fixing (Kind: work). New head needs new architect-cto AUTHORIZES + re-review of the commit. Lesson: a move that narrows imports must run check_unused_dependencies.sh.
2026-11-26 ~12:00Z: #775 MERGED 3cd6eed91 (3w/1f, architect-cto word x2; CI caught unused local-client-api dep). Told
rust-ui-dev-01 (REPLY 01a217b5-5026). j154: deliver when j125 pauses (with j153). Move worktree agent-aabd7bba locked by dead pid.
Held-list commits on branch: f0fbde3a5..553f9d801 (retrying_for_room, RefusalIdentitiesUnreadable PLACEHOLDER, ShortEndpoint name,
held_list, feed/key-missing/TryAgain, desktop, e2e identities.rs). Pushed. ~14 work + 35acd7f21.
Agent dispatched (base 553f9d801): route switch intents (switcher drawn but Choose did nothing), HeldChange focus hint, fix e2e
daemon_link (admin.endpoints on admin socket) + release.rs no-rewrite (allow advertise delta), assertion Overloaded -> for-room test.
SENT: LC REQUEST 01a217b6-29d8 (language-culture-en: login is develop-qzapp/language-culture-en, no -01) for the label; ux QUESTION
01a217b6-90c0 (key-missing added row: Unavailable or own state?); architect-cto REQUEST 01a217b6-930e (close s30 first-alone note).
ux: #773 merged; timeout = Starting final on main.
architect-cto REPLY 01a217b7: s30 close-note supply taken (their j886), branch develop-qzapp/architect-cto-01/for/rust-ui-dev-02/j125-held-list-plan-note off 553f9d801; REQUEST with sha follows -> fold unrebased.
LC REPLY 01a217b9: final English for RefusalIdentitiesUnreadable applied (uncommitted at write time; commit trailer
"Supplier-Review: language-culture-en, two passes and a cold read of the composed text" + Kind: work).
CONFLICT FOUND by ux-designer-01 (REPLY 01a217b8-dc12): ADR-0067 d.5 on main says a key-missing endpoint HOLDS its lease and
routes, signs nothing; architect-cto's 01a216b6 item 4 said "not leased, not asserted"; my branch built not-leased for added
(FacadeSide::lease_only_with_key, cb5c052e0). ux asked architect-cto QUESTION 01a217b8-da3b. Don't add a variant; if ruled leased,
remove lease_only_with_key (row = KeyStateRow per identity-key 4.2, normal As line); if not leased, ux specs a new state.
RULED: key-missing added identity LEASES (architect-cto REQUEST 01a217bd-e3d0, queued j155; ux REPLY 01a217be-ba71: KeyStateRow on
page row only, switcher/composer "As {identity}", never Unavailable for a missing key, no new variant). Folded c5fc37918 at
e67a111ea (pushed). Told the switch agent to remove lease_only_with_key + replace its test. REPLY 01a217bf-6a25 to architect-cto:
note's held order "overlay's order" != branch (A5: created_at then id) -> asked which; hold PR until agreed. j155 deliver with PR.
architect-cto REPLY 01a217c0: A5 order holds (roster right); note corrected 7753dc0b1, FOLDED (pushed).

### 2026-11-26 ~14:45Z
Switch agent's 6 commits picked as 20ab0aa25..4955c3dc5, pushed. Folding origin/main (81): one conflict, facade_thread.rs — took main's side (trait lives in app-core) and moved held_identities into app-core facade_trait.rs. Next: clippy, full suite with_display + human_app e2e + checks, open PR, review, arm (>=8 work). Unbuilt by ruling-need: unsaved-edit guard on switch (no IdentityIntent answers discard), OpenIdentities only closes switcher, SlintSurface doesn't forward front_changed — carry in PR body.
### 2026-11-26 later
#778 OPEN, head c4c54cc2d (24 work, 0 fix). Suite 5994/0, human_app 58/0/3. Blind review dispatched (review-778.yaml, brief-778.md in scratchpad). Replies sent: architect-cto 01a21865-c674 (sha 1252c2148), rust-ui-dev-01 01a21865-c736 (file list). Next: post review, fix findings, arm (>=8, no word needed).
#778 ARMED at daa3d8e17 (24 work, 1 fix), count rule; r1 F1-F3 comment fixes, r2 clean. R1 (disabled added entry) and R2 (spurious after-try-again) judged not reachable; R1 has no runtime test of set_advertise on a disabled endpoint (p2p lane, crates/transport/composition/tests/endpoint_set.rs) — offer as OBSERVATION. After merge: mark j153/j154 delivered, j152 next.
### 2026-11-26 DONE batch: #778 MERGED 4fa05c3ac (25 work, 1 fix), count rule
j153/j154/j155 done. j125 paused. Carried for the next j125 batch, each needing a ui-model/ui-slint ruling or page: unsaved-edit guard on a switch (no IdentityIntent answers discard), OpenIdentities only closes the switcher (no Your identities page), SlintSurface does not forward front_changed. Told: p2p-network-dev-01 OBSERVATION 01a21875 (no runtime test of set_advertise on a disabled endpoint); rust-ui-dev-01 REPLY 01a218a0 (Android roster_config aliases empty; fill when held rows are wired). Next job j152 pending-add record.

*Observed 2026-11-26 (rust-ui-dev)*
