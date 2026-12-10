---
role: "rust-ui-dev"
class: threads
topic: "j201-progress"
description: "j201 KeyReplaceRefused line: spec source, what was dispatched, what is out of scope"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 7514d55d5d0c6b12
---

## j201 KeyReplaceRefused line: spec source, what was dispatched, what is out of scope

j201 (2026-12-06): Replace / Finish replacing refused before step 1 shows `KeyReplaceRefused`.
- Spec: design/2026-10-24-identity-key.md §5.4 "Refused before step 1", §8 focus row, acceptance 44; on main via #815 (ae9b6688a). ux-designer-01 REPLY 01a23a57 ruled (a); words final per language-culture (j502, 9edfdecf1).
- Desktop only: Android offers no Replace.
- Core already told `IdentityTold::ReplaceRefused(id)` for every cause; it lacked the action (Replace vs Finish), needed for a press the model did not ask (44 run 4 seam).
- Dispatched code-high from 513a70ec8: app-core told value with action, ui-model line + focus, ui-slint render, human-desktop headless tests, replacing_first.rs doc. New desktop-e2e cases for 44 are NOT in j201 (seams absent in shipped binary; separate job).
- Next: cherry-pick, full suite, PR, blind review, arm (under 8 work commits needs architect-cto's word).

Related: [[j176-plan]]

UPDATE 2026-12-06: agent commits cherry-picked (ui-model, app-core, ui-slint, human-desktop, e2e doc), plus my 4541cdb81 (channels.rs e2e doc, architect-cto OBSERVATION 01a24c14, REPLY 01a24c15); main folded b83818963. Refusal for a page not in front: nothing shown (choice in commit msgs). QUESTION 01a24c31 to ux-designer-01: Q1 line before Unknown vs last line when held off; Q2 KeyReplaceUnfinished still a Tab stop. Not built at desktop level: 44 run 4 (new id of kept record), store recovers, settle-held third run. Owed after suite: replacing_first.rs doc says KeyReplaceChannels (42) "not built" (it is, in ui-slint) -> say "not run here".

UPDATE 2026-12-06 later: suite green on b83818963; main folded again (a7ec1c013, docs only); ff6176c7a fixed replacing_first KeyReplaceChannels doc. PR #850 OPEN at ff6176c7a, 7 work commits (under 8: arm needs architect-cto's word via --authorization). Round-1 blind review dispatched; request in session scratchpad review-850.yaml (range a7ec1c013..ff6176c7a). Waiting: review, ux QUESTION 01a24c31.

UPDATE: round 1 posted (review 6212408406 on ff6176c7a, saved round-1): F1 P2 line survives leaving front's own Your card (page None), F2 P3 ClosePage/CloseIdentities clears untested, F3 P3 never/only comments name no test. Judgement dispatched. Risk R1 = same as ux QUESTION Q1.

UPDATE: round-1 judged: F1 F2 F3 all REAL, introduced (F2's doc line is replacing.rs:583-586). F1 real only with page None: one identity's menu Your card, or share sheet Open your card. Fix agent dispatched from ff6176c7a (review-fix commits, Answers: F1/F2/F3). Then: cherry-pick, suite, re-review (fabric-review next review-850.yaml --pr 850 --head <new>), ask architect-cto's word (7w).

UPDATE: round-1 fixes cherry-picked 2f247a085..0b0adc66d (6 review-fix; F1 via IdentityIntent::OwnCard + CardScreens::tell_own_card on render; ClosePage/CloseIdentities clears deleted as redundant; refused_shown filter removed). Not pushed yet; suite2 running. Open: held_changed's keep_refused call and tell_own_card's once-guard untested (carry as known limit). Next: push, re-review ff6176c7a..0b0adc66d (fabric-review next review-850.yaml --pr 850 --head 0b0adc66d).

UPDATE 22:19Z: ux REPLY 01a24d70-7f70: Q1/Q2 queued as their j257 (high); answer + spec sentence later. #850 waits on it before arm.

UPDATE (later): folded origin/main incl. #851 (rust-ui-dev-01: Android now offers Replace of an added identity; android-platform tests/replacing.rs). Android reaches KeyReplaceRefused through shared ModelSide + ui-slint but nothing tests it there: PR known limit + follow-up job. suite4 running on the fold; then push, re-review ff6176c7a..HEAD.

UPDATE 2026-12-07: e764986bd (android-platform tests match ReplaceRefused {..}; #851 used old shape -> fold broke compile), main folded c19c9f8f8. suite5 running; then push, re-review ff6176c7a..c19c9f8f8, cto word (8w now?).

UPDATE: ux REPLY 01a24d9d: Q1 (a) Q2 (a) as built; spec f3e8fc543 on their j257 branch (unpushed, goes with their next design PR). New acceptance-44 bullet: held settle keeps action off (Unknown; Unfinished + Shift+Tab) -- check the held-off Unfinished Shift+Tab case is tested; else carry to j228. PR body: drop "open with ux" limit, cite 01a24d9d.

UPDATE 2026-12-07: suite6 GREEN on c19c9f8f8 (Android target + workspace). Pushed; gate 8w/6f -> no word needed. Round-2 = FULL review over merge-base 7fb4413b3..c19c9f8f8 (fold after fixes made rr range carry main files); request review-850-r2.yaml; round-1 chain may need adjudication at arm (like #819). PR body updated (ux ruling, j228 limits).

UPDATE: round 2 posted (6214392919 on c19c9f8f8, full, 16/16 read): F1-F3 judged fixed; F4 P3 certain: clears in switch_now/open_notification/start untested (direct entry points skip act). Pre-existing: protocol.rs ReplaceRefused doc omits degraded/unreadable causes. Risks: OwnCard dropped at PRESS_CAP; focus on ReplacedByUnknown->ReplacedBy (pre-existing gap). Judging F4 + risk1 now.

UPDATE: F4 judged REAL P3 (switch_now clear deleted -> line reappears after Close-without-saving switch then OpenRow old page; start clear unreachable). Risk 1 NOT REAL (desktop app.rs pump and Android activity.rs pump drain identity acts before any render); hardening optional, carry in PR body. Fix agent dispatched from c19c9f8f8 (tests calling discard_confirmed/open_notification/start directly + protocol.rs ReplaceRefused doc). Then re-review c19c9f8f8..new head (no fold in between!), arm with --basis (8w).

UPDATE: F4 fix cherry-picked b80352c56 (tests for start/switch_now/open_notification clears; start clear kept, keep would hold the line) + b006b7fcc (protocol ReplaceRefused doc); pushed b006b7fcc. Round-3 re-review dispatched (fabric-review next review-850-r2.yaml -> rr2 json; range c19c9f8f8..b006b7fcc). suite7 (ui-model+app-core) running. Then save 850 3, post, arm --basis.

UPDATE: round 3 posted (6214527990 on b006b7fcc) clean, saved round-3. PR body: review rounds + carried risks. arm --dry-run PASSES (8w, boundary armed on count rule, no open findings in 2 chains). Waiting suite7 (btce1etrl) then arm for real.

UPDATE: suite7 green; #850 ARMED at b006b7fcc (8w/8f) 2026-12-07; wait-merged running. After merge: j201 done/deliver (REPLY ux 01a23a18 thread? ux not waiting; tell ux-designer-01 #850 merged), start j228/j230 per order (j230 branch after #850 armed — REPLY promised branch name with fold).

DONE 2026-12-07: #850 MERGED d425ca412 (8w/8f); j201 closed. Follow-ups: j228 (Android + e2e for 44, held-settle Shift+Tab bullet), j230 (Leave two counts, new branch, REPLY cto with branch), j229 (after #853).

*References: j176-plan*

*Observed 2026-12-06 (rust-ui-dev)*
