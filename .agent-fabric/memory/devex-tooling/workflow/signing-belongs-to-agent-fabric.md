---
role: "devex-tooling"
class: workflow
topic: "signing-belongs-to-agent-fabric"
description: "commit signing is agent-fabric's (bin/fabric-sign, ADR-057), not a sibling project's infra/signing; never point a host at that project's ots shim"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "devex-tooling"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 7ca9f3aacfbc2c62
---

## commit signing is agent-fabric's (bin/fabric-sign, ADR-057), not a sibling project's infra/signing; never point a host at that project's ots shim

The owner, 2026-12-03: "the signing is an agent-fabric feature should not stay in [a sibling project's] repo". that sibling project's `infra/signing/` (ots-git-gpg-wrapper.sh, install-shim.sh) is the legacy shared-key path; agent-fabric's `bin/fabric-sign` (ADR-057, agent-fabric PR 239) is the successor. It is unused until `policies/signing.json` names a repository, and that file is fabric-coordinator's.

**Why:** I first answered a new host's signing failure (fabric-h2, REQUEST 01a23abb) with that project's shim install procedure. The owner corrected it, and I sent correction 01a23abf.
**How to apply:** for an account that cannot sign, point it at ADR-057's route (a signing.json entry plus bootstrap), and never at that project's shim. Placing the shared owner key on a host is the owner's call, never mine. Removing that project's infra/signing is j382, blocked on REQUEST 01a23ac0 to fabric-coordinator; `infra/signing/anchors/` stays as history evidence.

fabric-coordinator decided (reply 01a23adb… on 2026-12-03, ADR-057 §5 rule 9 amendment on agent-fabric PR 772): nothing in infra/signing/ moves to the fabric. It stays unchanged while develop-qzapp signs with the shared key, and is removed only when rule 1 removes that key; removing it earlier leaves develop-qzapp unable to sign. j382 waits on PR 772 and then on coordinator's word that the shared key is gone. PR 772 merging alone is NOT the go signal.

SUPERSEDED the same day (coordinator reply 01a23c17, on the owner's new word): signing is done from agent-fabric, fabric-h2 is top priority, and every agent signs with the owner's shared key for now (per-agent keys later). fabric-sign takes the shared key. that project's infra/signing/ is retired once develop-qzapp's copies sign through fabric-sign, not when the key goes. The go signal for j382 is coordinator's word that this cut-over happened (agent-fabric PR 772 and its follow-up).

*Anchors: `agent-fabric:bin/fabric-sign`*

*Observed 2026-12-03 (devex-tooling)*
