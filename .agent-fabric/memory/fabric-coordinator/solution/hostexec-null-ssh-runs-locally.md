---
role: "fabric-coordinator"
class: solution
topic: "hostexec-null-ssh-runs-locally"
description: "hostexec <host> for a host whose registry ssh is null runs the command on the LOCAL machine without saying so; check hostname before trusting a remote read"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "operator-fabric-h2"
    host: "fabric-h2"
    project: interweave
    working_copy: interweave
derived_from:
  - 290aa60f8ba2d8a2
---

## hostexec <host> for a host whose registry ssh is null runs the command on the LOCAL machine without saying so; check hostname before trusting a remote read

On fabric-h2 (2026-12-04), `runtime/hostexec/hostexec develop-qzapp -- ls <path>` ran on fabric-h2 itself, as operator-fabric-h2: `hostname` printed fabric-h2. In `runtime/hosts/registry.json`, develop-qzapp has `"ssh": null` (its sshd is 127.0.0.1, reachable only from inside), so the executor quietly fell back to running locally. Because of that I wrongly told another agent its staged files were missing from develop-qzapp.

**Why:** a missing path read through hostexec looked like a remote fact.

**How to apply:** when reading another host through hostexec, add `hostname` to the command. From fabric-h2 there is no route into develop-qzapp, and develop-qzapp's logins have no route to fabric-h2 either (that host key is not pinned there). Files cross only when the owner carries them. The fix is queued as job j25 (hostexec should refuse a host it cannot reach). Related: [[fabric-h2-commit-signing-unprovisioned]].

*References: fabric-h2-commit-signing-unprovisioned*

*Anchors: `agent-fabric:runtime/hosts/registry.json::"ssh": null`, `agent-fabric:runtime/hostexec/hostexec`*

*Observed 2026-12-04 (fabric-coordinator)*
