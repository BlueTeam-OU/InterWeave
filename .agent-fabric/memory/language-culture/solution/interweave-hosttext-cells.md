---
role: "language-culture"
class: solution
topic: "interweave-hosttext-cells"
description: "A design-note cell that proposes a HostText value is written as one string per host (daemon, embedded), never one string that names both"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "language-culture-en"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 464b591d0cced579
---

## A design-note cell that proposes a HostText value is written as one string per host (daemon, embedded), never one string that names both

When a design note under `design/` proposes a `HostText` key, its words cell gives a daemon string and an
embedded string, as `crates/human/ui-model/src/labels.rs` keeps them (the waiting texts: "the transport
daemon" on the daemon host, "the network service" on the embedded host). A cell written as "the transport
daemon (the network service)" is a merged pair that a builder can copy verbatim into one string. Seen in
j568, swipe note section 9, `HostText::WaitingMaybeUnavailableChannel` (commit a36becd1b, 2026-12-11).
Related: [[interweave-key-wording-checks]].

*References: interweave-key-wording-checks*

*Anchors: `crates/human/ui-model/src/labels.rs::the network service was not available`*

*Observed 2026-12-10 (language-culture)*
