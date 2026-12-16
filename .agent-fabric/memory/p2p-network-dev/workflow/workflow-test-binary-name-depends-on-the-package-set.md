---
role: "p2p-network-dev"
class: workflow
topic: "workflow-test-binary-name-depends-on-the-package-set"
description: "one test target gets a different target/debug/deps hash when built alone than with other -p packages; run the path cargo printed, never a remembered one"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "p2p-network-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: InterWeave
derived_from:
  - 70ae8a3c6c6eecc5
---

## one test target gets a different target/debug/deps hash when built alone than with other -p packages; run the path cargo printed, never a remembered one

`cargo test --no-run -p interweave-security-tests --test kademlia_adversarial`
built `kademlia_adversarial-23bd5c05335f72cc`; the same target built together
with `-p interweave-transport-libp2p` built `kademlia_adversarial-b599a5dfefab77c6`
(feature unification changes the metadata hash). On #886 (j168, 2026-12-11) a
script hard-coded the second name after a build of the first kind: it ran the
stale binary, reported the F1 fix passing in 0.2 s (impossible with its 2 s
grace) and a mutation "uncaught" that was in fact caught.
**Why:** a stale binary passes or fails silently for code that is not there;
the only tell was a run time the code could not produce.
**How to apply:** take the binary from the build's own `Executable ...` line
(`grep -o "target/debug/deps/<test>-[0-9a-f]*" <log>`), copy it aside, run the
copy. A run time that contradicts the code is a stale binary until proved
otherwise. Related: [[workflow-rebuild-after-a-mutation-before-copying-a-binary]].

*References: workflow-rebuild-after-a-mutation-before-copying-a-binary*

*Anchors: `tests/security/tests/kademlia_adversarial.rs::a_trusted_peer_violating_the_kad_wire_format_loses_each_stream_and_the_subject_answers`*

*Observed 2026-12-11 (p2p-network-dev)*
