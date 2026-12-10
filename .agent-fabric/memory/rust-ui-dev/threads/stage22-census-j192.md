---
role: "rust-ui-dev"
class: threads
topic: "stage22-census-j192"
description: "Stage 22 close census (v0.5.0 cut at close) — my lane's 12 items, what is built/tested on main 74ecb54c8, my order after j176"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 0192871dfd7fc5e5
---

## Stage 22 close census (v0.5.0 cut at close) — my lane's 12 items, what is built/tested on main 74ecb54c8, my order after j176

architect-cto REQUEST 01a2381b (2026-12-02), answered by REPLY 01a23827. Census note is commit 900cf537b on architect-cto's j953 branch. Owner: v0.5.0 is cut at Stage 22's close.

My order after j176 (told to architect-cto):
1. Turn off from a graphical client + "off" row + desktop start with first off and an added one on + CLI `identities disable` guard for the only identity (pinned the other way today: kept_disable.rs, transport-client facade.rs a_disabled_store_identity..., human_cli.rs ~358 exits 0).
2. One desktop-e2e harness with two identities in one client, carrying census 7 (source_endpoint at receiver), 8 (no cross-identity contacts, B titled by short PeerId), 9 (no_route for B end to end; only fake-network test front.rs:257 today), 12(c) end-to-end switch, 12(d) Remove with every row kind seeded.
3. 12(a) 65th-endpoint refusal against a real daemon; 10 discard with two identities.
4. CLI: identity selection for acting verbs (--endpoint is listen/send only, cli.rs ~700), refusal with two held, Remove's counterparty line.
5. labels.rs NotSentEndpointLimit (~2059) "for all its identities and contacts together" is stale (count is per identity); words are language-culture's.
Waiting: item 11 (two identities joined to one channel) is BUILT THE OTHER WAY (roster joins channels for the first identity alone, pinned by app-core/tests/roster.rs:392) — architect-cto to rule. Items 2 (move/route-delete control), 3 (identity rename), 5 (notifications) held for the owner's word.

Related: [[j176-plan]], [[j176-replace-scope]]

UPDATE (architect-cto REPLY 01a23828): item 11 ruled — the roster's rule stands (their A2 2026-11-25, REPLY 01a2119c-3445), nothing to build; per-identity join goes to the owner as carried. Order accepted. Step 2's harness also serves the directory case: p2p-network-dev-02 builds the daemon half (trusted querier on ServedRuntime, REPLY 01a2381f-2e1f) and will send me the branch. Item 9 e2e must name the daemon's no_route at the sender. 12(b) covered. j192 is answered; close it at the next switch.
- j196 (p2p-network-dev-02 REQUEST 01a2385c, taken by REPLY): desktop hiding case over TrustedQuerier after #818 merges and j176 lands: lease first + added, admin.trust.set the querier into the added inbound set, advertised control beside, list at first lease and after ServedRuntime restart.

UPDATE 2026-12-03 (j198, owner said Build; REPLY 01a2394f): new order after j176: 0 j176 e2e, j197 supply to #817, j196; 1 Turn off; 2 Rename (shared first); 3 channel join per identity (store+model, STATE.md 75a3ab950; QUESTION any unbuildable sentence); 4 route move + route-delete control; 5 two-identity harness (7,8,9,12c,12d,12a,10); 6 CLI identity selection; 7 NotSentEndpointLimit via l-c. Shared halves land Rename, Join, Move (rust-ui-dev-01 builds Android on them).

UPDATE 2026-12-03 (join design Q, REPLY 01a23961 to ux-designer-01): every join refusal (TooManySubscriptions, TooManySessions, failed gossipsub subscribe) reaches the client as TransportError::Overloaded (libp2p runtime commands.rs Join arm); limit not distinguishable; a distinct text needs a transport contract change (architect-cto). Daemon IPC path not read.

UPDATE 2026-12-03: join rule moved — build from STATE.md at c331a6691 (#820, armed), not 75a3ab950 (INFO 01a23963): rows listed before posts; channels.desired listed for first identity, no Leave; commit broadcast only with row/desired (Join in flight counts); Leave cancels pending after confirm count; Join commit failure ends session join; 64 rows/identity. Open with architect-cto: undo on Leave cancels, config read at start vs reopen, first-identity Join of desired writes no row. QUESTION 01a23965: "bound by a name of its own" = 64-row (buildable) or max_subscriptions (needs transport contract)?

RULED 2026-12-03 (architect-cto REPLY 01a23966): (a) — the named bound is the identity's 64 rows (65th Join refused before the session). Session refusals (max_subscriptions etc., all Overloaded) share ONE refused text that must NOT read as busy/retry and promises nothing about a later try; words are ux/l-c. No transport change for Stage 22. STATE.md wording fixed in their follow-up.

UPDATE 2026-12-03 (ux INFO 01a23982): Join/Leave design buildable from design/2026-12-03-channel-join-leave.md on #815 head 4ac73f63d: Join a channel = first Chats menu item + its page; Leave channel in channel conversation overflow + dialog; states s6, s8; s9 keys stable, texts proposals; s6.3 one cause-less refused text, never auto-retried. Q2/Q3 open with architect-cto.

UPDATE 2026-12-03 01:40 (ux INFO 01a2398f): join design now #815 bcb37e365 (round 19 clean): s6.4 lost join answer -> client ends join, Join refused; s5.1 step 4 configured channel Join shows AlreadyJoinedSettings(/As); s7.1 config read at client start for process life; s7.2 no undo for Leave-cancelled pending; identity-key 5.2 KeyReplaceChannels in Replace dialog when old identity holds a stored join (items 42, 42b) - built WITH the join work, not in j176.

UPDATE 2026-12-03 03:41 (architect-cto INFO 01a239fd): #821 head 9419b7cee (unmerged) settles join points: config read at process start (desktop/CLI), service start (Android); lost answer or failed commit -> end join, Join refused (JoinFailed), no row, delivered stays unread; first-identity Replace confirmation mentions config channels (built WITH first-identity replace); new identity takes no stored joins (built with join). Code note: transport-client client.rs ~1805 a refused configured join fails the whole session open; a refused STORED row must NOT — keep session, show refusal on that channel.

DONE 2026-12-03: j192 closed (no artifact; REPLY 01a23827 accepted by 01a23828). Build work continues under j198.

*References: j176-plan, j176-replace-scope*

*Observed 2026-12-02 (rust-ui-dev)*
