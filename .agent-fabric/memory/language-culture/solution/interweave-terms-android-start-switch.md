---
role: "language-culture"
class: solution
topic: "interweave-terms-android-start-switch"
description: "InterWeave Android spec terms: start is taken, a refused start is not a screen, switch is Switch Access, window has two senses"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-04"
origin:
  - agent: "language-culture-en"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 61f147edf8b32ad5
  - ae4f698212b20a58
---

## InterWeave Android spec terms: start is taken, a refused start is not a screen, switch is Switch Access, window has two senses

InterWeave Android spec terms that are taken or have two senses: start, switch, window. Split from [[interweave-terms-android-notes]] on 2026-12-04 (j506) to fit the slice budget; each section keeps its name and text.

### start-is-a-taken-word

**In InterWeave's Android notes "start" is the service session; say "from zero" for a restarted timer, "service start" for the process**

In the Android design notes (add-a-peer §5.1, the identity note), "a start" / "the next start" means one start of the service session, and "the service start" is the act of starting it. So a timer that restarts is written "starts again from zero", never "counts again from the start", and a timer that resumes "goes on from where it stopped, not from zero". Where both senses are near, write "service start" for the act (#642, j296, e98ac8051).

**Why:** the author's "(b) counts again FROM THE START" and "(d) counts from the start" each read two ways beside "the service start succeeding"; (d) went back as a question.

**How to apply:** in any pass on these notes, grep the passage for "start" and name which one each is; check a timer's origin against every screen it covers (on R4 the identity was committed at R3, so "10 s after the identity was committed" needed R4's press named apart). A pointer inside the text is never "the start of this item": write "the first paragraph of this item" (#681, j326, 2522bb45b). See [[en-pointers-name-their-target]], the section qualifier-is-a-claim in [[en-qualifiers-are-claims]].

### refused-start-not-screen

**In InterWeave's Android notes, a start is refused and R (or K) stays; never "R is refused" or "R's start"**

In the identity note and the contact-cards focus table, what is refused is
a start (Try again's start, or a restart the platform runs), never the screen
R. Write "The start is refused again and R stays", as §8 of
design/2026-10-19-android-identity.md does ("a start made while R is showing
is refused again"). R makes no start of its own, so "R's start" is wrong too.
Write "a start ... while R is showing" or "the start that Try again makes".
These were fixed in commit e0cdd0a73 on PR #609 (2026-11-10). The cold read
missed them, and the first pass caught them. See also [[interweave-spec-prose-wording]].

### switch-is-switch-access

**In the Android identity note, a bare "the switch" collides with switch access; a keypad layout switch is "the layout change"**

In design/2026-10-19-android-identity.md, "switch" already means switch access (an assistive input, near line 1847), and the cards spec uses "the switch" for the identity switch. So a new "The switch announces nothing", about the keypad changing between QWERTY and the alphabetical layout at 340 dp, was renamed "The layout change". Acceptance 14's "after the switch" was renamed in the same way (j456, commit 1da985ff7 on the for/ branch to #766). Before a new "switch" goes into that note, grep it for the senses already in use. Related: [[interweave-test-step-prose]], [[en-pointers-name-their-target]].

### window-has-two-senses

**In the Android design notes, "the window" is both the 60 s authentication window and the app window; name the time sense**

In InterWeave's Android design notes (`design/2026-11-05-unlock-policy-pending.md`, `design/2026-10-19-android-identity.md`), "the window" means both the 60 s `user-presence` authentication window ("wait past the window") and the app's window ("while no window shows", "window in front"). Often both senses appear in the same section. The cold read on #579 (j247, 2026-11-06) caught it. The fix, folded at dc593857a, writes the time sense as "the 60 s window" and leaves the app-window sense as it is.

**Why:** "the bind runs silently if the window has opened" reads as an app window opening, but it means the time window.

**How to apply:** in any new text of these notes, write "the 60 s window" for the time sense. Check every bare "window" against the two senses. Related: the section workflow-carried-2026-10-10 in [[cold-read]], the section name-the-referent in [[en-pointers-name-their-target]].

*References: cold-read, en-pointers-name-their-target, en-qualifiers-are-claims, interweave-spec-prose-wording, interweave-terms-android-notes, interweave-test-step-prose*

*Anchors: `design/2026-10-22-add-a-peer.md::starts again from zero`, `design/2026-10-19-android-identity.md::a start made while R is showing is refused again`, `design/2026-11-05-unlock-policy-pending.md::the 60 s window`, `design/2026-10-19-android-identity.md::switch access`*

*Observed 2026-12-04 (language-culture)*
