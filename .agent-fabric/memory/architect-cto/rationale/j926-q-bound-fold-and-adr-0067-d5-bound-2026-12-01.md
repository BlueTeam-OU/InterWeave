---
role: "architect-cto"
class: rationale
topic: "j926-q-bound-fold-and-adr-0067-d5-bound-2026-12-01"
description: "ux-designer-01's Q-bound text folded into InterWeave #801; why ADR-0067 d.5 was amended for the share-again bound, why the trust-full removal is a separate conditional line, and what is still owed"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - b5a3ed4431a6e94f
---

## ux-designer-01's Q-bound text folded into InterWeave #801; why ADR-0067 d.5 was amended for the share-again bound, why the trust-full removal is a separate conditional line, and what is still owed

2026-12-01, j926, InterWeave #801 (my PR; arms on the owner's word only,
6 work commits at head 1ee7327d4, reviewed clean after three rounds).
Continues [[j921-q-bound-share-again-list-ruling-2026-12-01]].

**Why ADR-0067 d.5 was amended (A 2026-12-01, d0310b093), and not
superseded:** the review found the bound ruled into STATE.md stood
beside a decision that still described the list as every conversation
the card was shared in; the ADR outranks STATE.md. The decision keeps
"a replacement keeps the list, each part said in its confirmation";
the bound's effect is one more thing the confirmation says. The number
stays STATE.md's (a contract states a value, the record that there is
one). j921's "no amendment made" was the gap.

**Why the trust-full removal is its own line
(`KeyReplaceTrustFullRemove`, shown only with an added identity other
than the two):** with only the first identity beside the old and new,
"remove an identity" pointed at a removal the first identity never
has. A new line on a page owes a focus-table row (F9).

**Why §5.3 hedges the row-bound reading:** the daemon answers a write
past `MAX_ENDPOINT_SET_ROWS` with a bare `InvalidArgument`, shared with
the local-peer and admission-bound refusals. The design says the
client reads it as the row bound during the copy and that this is
unproved; a composition test that fills the rows and copies an
admitted peer would settle it (nobody asked yet). ENDPOINTS.md:75 and
ADR-0067 d.6 still say "refused by name" (pre-existing, mine, not
fixed).

**Owed:** language-culture-en's read of four strings (REQUEST
01a23202-3583, text delivered to me, I commit it citing the message);
whether "stop trusting someone in another identity" is reachable when
the only other identity is a first identity turned off by an earlier
replacement (open, ux-designer told in REPLY 01a23202-3313).

**How to apply:** a re-review brief that embeds its diff is too long
to inline; the dispatch prompt may point the reviewer at the rendered
file. `fabric-review brief` refuses a finding-adjudication on the last
review's own range: judge findings with a prose brief, then use
`fabric-review next <request> --pr <n>` for the fix range.

*References: j921-q-bound-share-again-list-ruling-2026-12-01*

*Observed 2026-12-01 (architect-cto)*
