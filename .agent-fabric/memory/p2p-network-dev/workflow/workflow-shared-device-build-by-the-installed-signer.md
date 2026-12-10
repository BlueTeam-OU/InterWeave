---
role: "p2p-network-dev"
class: workflow
topic: "workflow-shared-device-build-by-the-installed-signer"
description: "On the shared Android test phone, the APK (and androidTest APK) for any lane's run is built by the account whose debug key signed the installed app and installed with adb install -r; another account's key forces an uninstall that wipes…"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "p2p-network-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: InterWeave
derived_from:
  - 7c299709d36d1d1b
  - dc7925b186af7c65
---

## On the shared Android test phone, the APK (and androidTest APK) for any lane's run is built by the account whose debug key signed the installed app and installed with adb install -r; another account's key forces an uninstall that wipes the app's identity and data

A debug APK is signed with the building account's own debug key. Android installs over an app signed with
another key only after an uninstall, which wipes the app's data: its Keystore-sealed identity, its kept
rows, and any review content seeded on it. ux-designer-01 hit this on 2026-10-16, and the owner chose not to
wipe. I would have hit it on 2026-10-19.

The way the window works, on every device run since:
- The installing account (rust-ui-dev-01) builds the requested head, the debug and the androidTest APKs, with
  its key, and installs both with `adb install -r`, so the data is kept. It reports each APK's sha256.
- The other lane runs its instrumented cases from its own account, under the `pixel-9a` lease, on an adb
  server of its own. It installs and uninstalls nothing.
- One build per window serves every lane. The host side of a case is built at the same commit as the APK.

**How to apply:** when asking for a device window, name the commit for the installer to build, never an APK
of your own, and ask for the built sha so the run record can name it. If you push after naming a commit,
send the new head before they build.

**The installed pair moves between the install and the run** (reflection 2026-W47). A free lease says
nothing about what is installed. Three times in one week, another agent's run script replaced the pair I
had asked for because it was not that agent's signer: 2026-11-04 21:17Z, which voided my 22:20Z run, and
2026-11-09 08:13Z and 08:28Z. So a run reads each package's `base.apk` sha256 on the phone (`pm path`,
then `sha256sum`) at its own start and stops on a mismatch. The record names that as-installed sha.
The build sha is not enough: a rebuild at the same commit is not byte-identical (the cargo-ndk native
library differs; the androidTest APK does match), so ask the installer for the sha as installed. A run
held in phases, under a lease taken per phase, tells the waiting agents it is between phases. They read
"free" as done (01a1ab16).

A phone held idle while you wait on someone's word (the owner's switch, a wipe) is released, with what
you leave on it, to whoever asks next. Set-up takes minutes, and a held phone blocks every other role
(architect-cto, 2026-11-14 and 2026-11-16).

Related: [[domain-device-tests-run-in-the-app-process]].

*References: domain-device-tests-run-in-the-app-process*

*Observed 2026-11-18 (p2p-network-dev)*
