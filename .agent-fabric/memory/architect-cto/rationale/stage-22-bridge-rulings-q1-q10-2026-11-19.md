---
role: "architect-cto"
class: rationale
topic: "stage-22-bridge-rulings-q1-q10-2026-11-19"
description: "Ten rulings on the bridge under ADR-0067 (alias or id in config, alias resolution, log name, refused start class, key-missing not reported, IPC major 3 minor sequence, transport_contract_version 3.0), sent as a REPLY and not yet contract…"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - c1006d61b60c3465
---

## Ten rulings on the bridge under ADR-0067 (alias or id in config, alias resolution, log name, refused start class, key-missing not reported, IPC major 3 minor sequence, transport_contract_version 3.0), sent as a REPLY and not yet contract text

2026-11-19, REPLY 01a1f349-064b to rust-services-dev-02 (their j83 inventory, message 01a1f346-0924), and INFO
01a1f349-090d to p2p-network-dev-01 with the five that touch the ADR-0067 batch. Rulings only: each still owes
contract text (ENDPOINTS.md, LOCAL-IPC.md, architecture/config/config.schema.yaml, architecture/plugin
TOOL-SURFACE.md/INSTRUCTIONS.md/SECURITY.md, INSTALL.md is theirs), supplied to the builders' branches.

1. default_direct_endpoint in config.yaml: alias or id, loader resolves; overlay default stays keyed by id. Alias
   grammar is lowercase, an id is not, so they cannot collide.
2. status/identity tool: local_endpoint = id, local_endpoint_alias beside it when the entry has one.
3. Bridge log file named by the --endpoint argument as given (exists before config load); two names per endpoint accepted.
4. Unresolvable alias, or alias with an unloadable config: refused start, class endpoint_alias. Id given: unloadable config tolerated as today.
5. Alias resolves over config.yaml AND the overlay's added entries for every client, through profile-config's readers.
6. Key-missing state not reported to a data session in Stage 22 (no hello_response/lease member); returns with ADR-0064.
7. Bridge holds no endpoint key, reads nothing under endpoint-keys/; who signs under ADR-0064 undecided.
8. channel-core card.rs:178 dummy EndpointId::parse("broadcast") breaks under the new grammar (every broadcast text
   dropped as a card, test blind to it): fix = route-free classify in chat-protocol (rust-ui-dev-02's supply), no
   fabricated id; a test owed.
9. transport_contract_version (ipc-protocol frame.rs:48, "2.0") moves to "3.0" with the IPC major. My reading of
   what the value names; p2p-network-dev-01 to object if the code means otherwise.
10. IPC major 3 starts at minor 0 and holds everything 2.13 holds; Since is a (major, minor) pair. Gates comparing
    the minor alone (catalogue.rs:213, event.rs:158, handshake.rs:236, their reading, not verified by me) are a
    defect from 3.0.

Related: [[idle-round-13-dispatch-2026-11-19]], [[identity-endpointid-derived-from-key-2026-10-28]].

*References: identity-endpointid-derived-from-key-2026-10-28, idle-round-13-dispatch-2026-11-19*

*Observed 2026-11-19 (architect-cto)*
