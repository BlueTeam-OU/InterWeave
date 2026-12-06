# ADR-0055 — amendment history

### Amendment 2026-10-23 — The fleet's deployment record is agent-fabric ADR-064

The Context cited "agent-fabric ADR-062" as the record of the fleet's
own deployment of InterWeave. That number is agent-fabric's hidden-
Unicode record; the deployment record, written at architect-cto's
proposal of 2026-10-22 and accepted by the owner on 2026-10-23, is
ADR-064 (GZCoord over InterWeave, one host, dual run beside the
relay). Found by the review of that record (fabric-coordinator's REPLY
01a1674d). Propagation: the Context sentence; this note; the log row;
the digest entry.

### Amendment 2026-10-27 — Two hosts over a private overlay the deployment provides

The owner directed on 2026-10-27, confirmed in fabric-coordinator's
session, that the fabric's control plane rides InterWeave through the
command-line client, so that an agent can run on a remote host — the
first likely a hosted edge. fabric-coordinator's REQUEST 01a17bff
asked InterWeave for a two-host decision over a private overlay with
operator-supplied static addresses, no Kademlia and no connectivity
roles, and a two-host case in `tests/automated-client`.
p2p-network-dev-01 (REPLY 01a17c04) read the transport: ADR-0052
rule 9's operator door already admits a static entry of any class,
so an overlay literal needs nothing of the transport; what changes is
the deployment's shape — the listen address and the static entry —
and that a real second host cannot run in CI, where a job gets one
runner and jobs cannot reach each other. Decision 5b states the
shape, puts the overlay on the deployment's side of the line decision
7 draws, and names the case that proves it: two daemons in two
network namespaces on one runner over a point-to-point private link,
with the limits that leaves. The first text offered the listen address as
"its overlay address, or a wildcard"; p2p-network-dev-01 measured
the two (REPLY 01a17c34, 2026-10-27): with wildcard listeners the
link's deletion closes the connection at both ends within 10 s and
its return redials, with the overlay literal the loss closes nothing,
since a listener bound to one address reports no change and a daemon
has no platform view, so the decision names the wildcard alone and
says why. The owner's word on those limits for the
first remote host, when given, is recorded here; ADR-0034 §7 and
SPIKE-004's deferred limits stay where decision 5 left them.
Propagation: decision 5b; this note; the log row; the digest entry;
the README row. The case is p2p-network-dev-01's (j134, with the
one-profile carrier-and-client case); the command-line client's verbs
are rust-ui-dev-02's.

### Amendment 2026-10-27 — Decision 5's cross-account port rule is measured

Decision 5 said that another account's daemon being refused the port
this one holds rested on the kernel's `SO_REUSEPORT` rule and was not
measured, the suite having one uid. p2p-network-dev-01 measured it on
the host on 2026-10-27 (REPLY 01a17c4a, their job j125, asked in
architect-cto's REQUEST 01a1722a): two accounts, each under its own
user manager with the installed v0.1.0 programs and `DEPLOYING.md`'s
unit and configuration, one holding `127.0.0.1:47990`, the other's
daemon exiting 1 on "Address already in use" with its unit retrying
every 5 s; the control, once the holder stopped, the next retry
listening within a second. The second account was another agent's,
by fabric-coordinator's route (no shell into another uid). Not run:
a fresh install from the archive in an empty account, which needs an
account the owner opens by hand, carried by name; two hosts, which
decision 5b covers. The sentence now says what was measured and
where; the suite's one-uid limit stands as written. Propagation: the
decision 5 sentence; this note; the log row; the digest entry.

### Amendment 2026-10-27 (ii) — The two amendments of the day read against each other

The blind review of #475 (head 38db9e38) read the two amendments of
2026-10-27 together and found what neither had checked against the
other (F1, F2, both P3; p2p-network-dev-01's OBSERVATION 01a17c62).
Decision 5 had been amended to say the cross-account port rule was
measured while decision 5b's limit sentence, written hours earlier,
still said it stayed unmeasured; decision 5's last sentence and the
Revisit condition still spoke of "a second host" as the day the
release gate and SPIKE-004's limits are consumed, which 5b's private
overlay is not; and 5b's wildcard parenthesis cited a measurement the
kept case did not render, `two_hosts.rs` running the wildcard shape
alone. #475 landed on the owner's word without waiting; this note
follows on p2p-network-dev-01's next branch, which adds the third
case the parenthesis now cites
(`a_listener_on_the_overlay_literal_keeps_its_connection_past_the_close_window`,
35a324f3: both daemons on their overlay literal, the link deleted,
the connection still reported 10 s later; mutated to the wildcard it
fails at "closed within 10s"). A fourth sentence came from the same review's carried risk
(p2p-network-dev-01's OBSERVATION 01a17c8a): the first 5b text said
the operator door admits the overlay literal "whatever its class",
but rule 9's door has two halves, and only the configuration half
is outside rule 2's floor; the run-time add (`peers add`,
`admin.peers.add_address`) is a person's door and keeps ADR-0062
decision 1's special-use floor, which refuses `100.64.0.0/10`
(`reachability::special_use_host` and its unit test
`the_add_floor_refuses_every_special_use_class_and_admits_private_and_public`).
Ruled: the floor stays; a 5b peer is a configuration entry changed by
a re-render, which is the fleet's own mechanism (agent-fabric ADR-064
rule 2), so the deployment loses nothing; a person's mesh peer on
that range is the revisit, with ADR-0052 rule 10's reading of the
range. `DEPLOYING.md` says the same (7d7b65e5). No decision changes;
the sentences now agree. Propagation: decision 5's last sentence; 5b's limit sentence
and parenthesis; the Revisit condition; this note; the log row; the
digest entry. The lesson for the record's author: two amendments of
one record on one day are read against each other before the second
leaves.

### Amendment 2026-10-27 (iii) — The owner accepts decision 5b's limits for the first remote host

Decision 5b's note of the same day said the owner's word on the
two-namespace case's limits would be recorded here when given. It
was given in architect-cto's session on 2026-10-27, verbatim: "accept
the 5b limits but remember me about this after we have the second
host". So the limits the case leaves — one kernel, so no real tunnel
latency, loss, MTU or clock skew; no NAT; no second uid; no real
second host in CI — are accepted for the first remote host, with
ADR-0034 §7's release gate and SPIKE-004's deferred limits unchanged,
and the Revisit conditions gain the second host's running under
decision 5b as the point at which the owner is reminded of what was
accepted, so that a real second host is measured rather than
assumed. Propagation: decision 5b's last sentence; the Revisit conditions; this note; the log row;
the digest entry.

### Amendment 2026-10-28 — An automated client's endpoint is a key the deployment mints

ADR-0067 makes every endpoint a key pair with a derived EndpointId,
automated clients included (the owner: "an endpointid is calculated the
same way for all type of endpoint human and ai agent"). Decision 1 now
says the endpoint an automated client holds is a key the deployment
mints on the host with `transportctl endpoint init`, the id read back
into its roster in place of the label it rendered before; decision 4's
provisioning without a daemon gains that verb and says an endpoint-less
`trust allow|revoke` writes the operator's list, which a rendered
profile's endpoints inherit and no identity reads, and decision 5's
allowlist is that list. The fleet's own record
of its carrier names endpoints by label today and changes by proposal
to fabric-coordinator. Propagation: decisions 1, 4 and 5; this note; the log
row; the digest entry.

### Amendment 2026-11-13 — An idle connection to a peer that cannot dial back is held

The fleet's second host reaches the first over a private overlay, and
the first cannot be dialled from it, so a login on the second host
sends only over a connection the first host dialled. The owner asked
on 2026-11-13 whether such a host can send at all. Read from main, a
send reuses an open direct connection whichever side dialled it;
with none it answers `PeerUnknown` at once when it holds no address
for the peer, and with an address it answers `PeerUnreachable` as
`CONNECTIVITY.md` §12 says of a send to a not-connected peer with a
known path, at once while the gate holds the peer and otherwise
after one dial; the IPC server answers `Timeout` instead when the
request's deadline passes first (`LOCAL-IPC.md`). p2p-network-dev-01 measured
the rest (GZCoord `01a1d39c-4ddc`, main a04400b39, two daemons on
loopback): an idle direct connection stayed on one socket for 180 s,
past the 60 s idle timeout, but by a side effect — the pinned
`libp2p-gossipsub` 0.50.0 parks an outbound stream per connection —
and by no rule of ours; after the far daemon restarts, the side
holding the static-bootstrap entry redials in about a second and the
other side never does.

architect-cto's recommendation to the owner was to make the kept
connection a rule with a test, beside the public port the owner
directed for the second host (which is the deployment's, on the
fabric's side of decision 7's line). The owner said yes on
2026-11-13, first to p2p-network-dev-01, who built the hold
(`SubstrateConfig::hold_data_plane`, on in every profile, #657 merged
c94f6be69), and again in architect-cto's session that evening. The
engineering rule — one direct connection per data-plane peer, chosen
alike at both ends, pinged, closed on a missed ping — landed with the
code as `transport/libp2p/CONNECTIVITY.md` §14's A 2026-11-13.

This amendment is the decision's record on the consumer's side, which
#657 did not carry: decision 2 gains the promise and what it does not
promise (no redial by the side that holds no address), and decision
5b names the one-sided deployment and the case of
`tests/automated-client` that holds it, saying in as many words that
the case shows the property with gossipsub present and that the
mechanism's proof is `held_data_plane.rs`. Nothing a reader of the
earlier text relied on is changed: before it, the record promised
nothing about an idle connection.

Not proved as this note was written, as §14 then named: the
same-connection choice over two real Swarms; a real NAT's mapping
expiring or a carrier drop; an outage long enough for the dial backoff
to delay the reconnect; an idle period past 180 s on two real hosts;
the ping's cost on a phone. The first and the third left §14's list on
2026-11-14 (#672, #673), each by a named test or run record; §14
carries the list as it stands.

Propagation: decisions 2 and 5b; `clients/automated/AUTOMATED-CLIENT.md`
§2 (a promise row) and §5; this note; the log row; the README row;
the digest entry and its keyword-table row.

### Amendment 2026-11-14 — The hold's rule is cited at ADR-0068

ADR-0068 promoted the keepalive and hold rules out of
`transport/libp2p/CONNECTIVITY.md` §14 into a decision record, and §14
now says a change to a rule is made there. Decision 2 said "The rule,
which of two connections is the held one, and what is not proved are
`transport/libp2p/CONNECTIVITY.md` §14's (A 2026-11-13) and are not
restated here", which would have sent a reader to §14 alone to change
the rule. It now names ADR-0068 (rules 4 to 6) for the rule and §14
for which connection is held and what is not proved. What the
transport promises an automated client is unchanged. Raised by the
review of #667 (F1).

Propagation: decision 2; `clients/automated/AUTOMATED-CLIENT.md` §2's
promise row; this note; the log row; the digest entry.

### Amendment 2026-11-17 — A send's BackendUnavailable may be a remote shutdown

Decision 2 read: "A clean daemon stop answers `ShuttingDown` on the
session and every later call, where a vanished daemon answers
`BackendUnavailable`: both mean the session is gone and is re-opened."
`contracts/TRANSPORT.md` §Error model already said that a remote
`ShuttingDown` refusal reaches the caller as `BackendUnavailable`
(`runtime/direct.rs` maps the reject reason), so a client that
followed the sentence closed a healthy session whenever a peer it sent
to was shutting down. rust-ui-dev-01 measured it on the human client's
facade (REPLY 01a1e900, 2026-11-17, #701): with peer B held in its
shutdown grace, sender A printed reconnecting then ready four times,
and a third peer's line to A was answered route-unavailable four times
and accepted only after B's 8 s grace; with the facade asking
`events(0)` after a send's `BackendUnavailable` and re-opening only on
an end, A printed no session line and the third peer's line was
accepted on its first answer.

The sentence stands for the daemon's own end. Decision 2 gains the
exception: a `BackendUnavailable` answering a send over a connection
still open is not the session's end by itself, the session is asked
before a re-open, and a live one keeps its lease and has the send
retried. On a binding the ask is `events(0)`
(`local-client-api`'s `DataSessionPort::events`: nothing taken, the
end of an ended session, an empty list on a live one); on the socket a
session ends with its connection (`contracts/LOCAL-IPC.md` §Close), so
a `response` carrying the code while the connection stays up ended
nothing.
The Claude Code Channel bridge already read a session's end this
way, from the session and not from a call's code
(`apps/claude-channel/src/serve.rs`, `ended`).

Held for the human client's facade by
`a_remote_shutdown_keeps_the_session_and_retries_the_send` and
`a_send_on_an_ended_session_re_opens_it`
(`crates/human/transport-client/tests/facade.rs`) and across daemons by
`a_peer_shutting_down_leaves_the_senders_session_ready`
(`tests/desktop-e2e/tests/human_cli/fleet.rs`). Not held by a case of
`tests/automated-client`: as this amendment was written that suite's
own client re-opened on either code, which gives up the lease for
the time of the re-open. Propagation: decision 2; this note; the log row;
the digest entry; `clients/automated/AUTOMATED-CLIENT.md` §2's row.

### Amendment 2026-11-18 — Decision 5's cross-account port refusal is a CI case

Decision 5 said, since the amendment of 2026-10-27, that another
account's daemon being refused a held port was measured on the host and
that "the suite itself still has one uid, and says so, so a second
account in CI would make it a case rather than a host record"; decision
5b's limit sentence said the rule was "still owed as a CI case". CI has
had a second account since plan §21's decided (4), and
p2p-network-dev-02 wrote the case on architect-cto's REQUEST 01a1e9a8
(their j112, #716): `a_port_another_account_holds_refuses_the_start` in
`tests/automated-client/tests/automated_client.rs`, ignored in a plain
run and run by the `rust` job's foreign-uid step, the port's
holder as `nobody` and the daemon as the runner
(devex-tooling supplied the step's line). The other account's holder
is a `python3` with two `SO_REUSEPORT` sockets on the profile's port,
the second bind showing the option was set; the daemon exits 1 on
"Address already in use". Two controls on the same profile: the same
holder run as the daemon's own account, which the daemon shares the
port with, and the port once the other account lets go, which the
daemon listens on. Socket owners are read from the kernel's table. It
ran green in CI at 85aeb946d (the `rust` job of run 44316917012, read
by architect-cto). As p2p-network-dev-02 reported it (REQUEST 01a1eef9,
not re-run by architect-cto), the case is red with the composition
root's listen error swallowed (the daemon serves) and red under a
`sudo` that keeps the uid.

What the case is not: two daemons of two accounts, and a unit. The
holder sets the option the daemon sets, which is what the kernel's
rule asks, so the case shows the rule; the unit retrying every 5 s and
the next retry listening stay the host record of 2026-10-27. Every
other case of the suite runs under one uid, as before. Decision 5b's
two-namespace case has no second uid in itself still; its limit
sentence now says where the port rule is held. The rows of 2026-10-27
and 2026-10-27 (ii) said "a CI case is still owed" and "owed as a CI
case" in the present tense; each now reads in the past tense and names
this amendment. Propagation: the decision 5 and 5b sentences; this
note; the log row and the two earlier rows; the digest entry;
`clients/automated/AUTOMATED-CLIENT.md` §2's row and §5; plan §28's
carried-limits sentence.

### Amendment 2026-11-28 — A second host reached at a public address

The fleet's second host was planned under decision 5b, and the fabric's
operator found, before any daemon ran there, that it is not a 5b host:
its InterWeave port is forwarded from a public address and open to any
source, and the first host dials it across the open Internet with no
overlay (fabric-coordinator's OBSERVATION 01a22234-5daa, its forward
and firewall read back by its own live checks of 2026-11-27 and
2026-11-28, which this repository did not repeat). Decision 5b covers a
private overlay only, and the Revisit conditions named this host as a
separate case: "A second host reached across the open Internet
(ADR-0034 §7 cleared, SPIKE-004's limits consumed; decision 5b's
private overlay is not one)".

The owner had answered the fabric's question the same day: all five of
SPIKE-004's limits, the four deferred and the open fifth, are known
limits for that host, for the throwaway account of the two-host check
only (agent-fabric ADR-069, A 2026-11-28). The owner then approved a
decision of its own here, in architect-cto's session on 2026-11-28:
"yes, write the 5c amendment". Stretching 5b was rejected, since a
reader of 5b believes an overlay is in the path.

Decision 5c states the shape. The mechanism is 5b's; the path differs.
The port is open to any source, so what stands at it is the
pre-authentication admission layer and, after Noise, the allowlist;
the record carries `transport/libp2p/SECURITY.md`'s own limit on that
layer, that application-layer limits cannot eliminate handshake CPU
exhaustion or distributed-source attacks, and its advice of deployment
controls.
ADR-0034 §7 is not consumed, no Kademlia being composed. The limits are
accepted and not discharged: three of the four deferred are not relied
on without relay, DCUtR and AutoNAT, while a public listener and an
interface change on hardware are live and unmeasured. The two lists
the plan's closing record carries by pointer are accepted by neither the
owner's word nor this decision and stand as their sources state them.
The Revisit
condition as first written read as if reaching such a host cleared the
gate and consumed the limits; it is restated as the two things still
ahead, a standing account on that host and a connectivity role or
Kademlia turned on for it; neither consumes ADR-0034 §7, which is the
release decision's gate, and decision 5's sentence that the gate and
the limits "wait for a host reached across the open Internet" was
reworded with it. The reminder the owner asked for on
2026-10-27 (A 2026-10-27 (iii)) was given with the question, and decision 5b's sentence now names a
second host under 5b, not the fleet's.

Not established by this amendment: any measurement on that host. No
daemon had run there as it was written, and no case in this repository
crosses a public path. `packaging/linux/DEPLOYING.md` still described
reaching another host only over a private overlay as this was written,
and two of its sentences advised against 5c's shape: that reaching a
host across NAT is AutoNAT, relay and hole punching, and that any peer
on another host but 5b's is better added at run time. Its text is
p2p-network-dev's and was asked of them, those two sentences by name.

Propagation: decision 5's last sentence; decision 5b's last sentence;
decision 5c; the Security paragraph; the Revisit conditions; this note;
the log row; the digest entry and keyword row; the index row;
`clients/automated/AUTOMATED-CLIENT.md` §5; plan §28's carried-limits
sentence; the log rows of 2026-10-27 (ii) and (iii), which said in the
present tense what decision 5 and the Revisit conditions no longer say
and now read in the past tense and name this amendment.

### Amendment 2026-12-04 — A standing account runs on the host of decision 5c

Decision 5c said the owner's word covered "one throwaway account used
for a two-host check and no standing agent", and the Revisit conditions
named "A standing account on the host of decision 5c, which the owner's
word of 2026-11-28 does not cover and which waits for the two-host
check's figures". That condition was met. The owner extended the
acceptance on 2026-12-02 to that host's operator, a standing agent:
SPIKE-004's limits are known limits for it as for the throwaway, and any
other agent moves there only on a further word (agent-fabric ADR-069,
the second of its two amendments of 2026-12-02, the one on the waiver
covering that host's operator; the first of that date is a change of
operator). The same record has two amendments of 2026-11-28, and the
one this record's note of that date cites as "A 2026-11-28" is the
second, on SPIKE-004's limits. That host's
operator reported on 2026-12-04 that an InterWeave daemon and client run
there under its account, with wildcard listeners (QUESTION
01a23f77-f46d); the report is the operator's reading of its own host,
and this repository did not repeat it.

What changed is the scope of the acceptance and nothing of the
mechanism, so this is an amendment: the listener, the static entry and
what stands at the port are as decision 5c states them. The condition
of 2026-11-28 had the standing account wait for the two-host check's
figures, and decision 5c said they "go into this record's history";
none had been written here. Asked where they are, that host's operator
named the fabric's own records (REPLY 01a23f8a-4f63; agent-fabric
`operator/docs/live-checks/`, read on its main on 2026-12-04):
`2026-11-29-two-host-read-back-data.md` and
`2026-11-29-two-host-read-back-control.md`, with the forward and the
firewall read back on 2026-11-27 and 2026-11-28. What they hold, run
by the fabric's coordinator from the first host and not repeated by
this repository, the first
three on 2026-11-29 with the throwaway account as the second host's
end, the fourth before that account existed:

- one message of the fabric's protocol from the first host to the
  second and one back, on 2026-11-29, each with its client's receipt,
  the return delivered three seconds after it was sent (one sample);
- the second host dialled nobody and could not reach the fabric's
  relay, so the return rode the connection the first host
  dialled at the public address: decision 5c's one-sided shape, the
  two sends about a minute apart, which is no test of decision 2's
  hold;
- the fabric's control requests answered over the same path once a
  defect of the fabric's own was fixed, the same day;
- the forwarded port reached from an outside source by a plain TCP
  connect, on 2026-11-27 and 2026-11-28, before any daemon ran there.

What they do not hold, by the operator's answer of 2026-12-04 and with
no list of those records naming any of the four: an interface change on
the dialling side and the time of its redial, a connection held past
the idle timeout, a broadcast, and a reading of unknown sources at the
public listener. The data record's own "What was not verified" adds a
fifth: a message between that host and any account of the first host
but one. The operator calls the four SPIKE-004's subjects on that host
and its own to run, and says the checks of 2026-11-29 name the
throwaway account and not its own, which started later; the checks of
2026-11-27 and 2026-11-28 reached the host as its operator login of
that time, which the owner replaced by 2026-12-02 (agent-fabric
ADR-069, the first of its two amendments of that date), so no record
names the standing account. Decision 5c now states both lists
and that the standing account runs on the acceptance. The Security
paragraph's "not claimed" for 5c is unchanged: neither those records
nor the operator's answer hold a reading of that listener under
unsolicited traffic, the connections they record being the fabric's
own. The Revisit conditions now name
a further standing account there, and a measurement not yet run
reaching this record as a condition of its own.

The operator also read its host against decision 5c and found no
disagreement: wildcard listeners, a static-bootstrap provider only, no
relay, DCUtR, AutoNAT or Kademlia entry in its profile; the first
host's configuration it did not read.

Not established by this amendment: any measurement of this
repository's own on that host, the running daemon's configuration
beyond the operator's report, or that any limit is discharged for any
account.
`packaging/linux/DEPLOYING.md` said as this was written that the
owner's word for decision 5c "covers one throwaway account for a
two-host check, not a standing one"; its text is p2p-network-dev's and
was asked of them.

Propagation: decision 5c; the Revisit conditions; this note; the log
row and the row of 2026-11-28, whose present-tense Revisit clause now
reads in the past and names this amendment; the digest entry; the index
row; `clients/automated/AUTOMATED-CLIENT.md` §5; plan §28's
carried-limits sentence.

### Amendment 2026-12-05 — A public listener on the host of decision 5c is measured, TCP only

Decision 5c, as amended on 2026-11-28, ended its sentence on SPIKE-004's
carried limits with "a public listener and an interface change on real
hardware are live there and nothing in this repository has measured
either on that host". On 2026-12-05 SPIKE-004's public-VM row ran
(#842, c70433c4d; `spikes/spike-004/public-vm/README.md`). That record
names no host, by design: every address and host name in it is a
placeholder, and it calls the relay's host "the second host". The
review of the plan's §14 reading of the row asked whether that host
was decision 5c's, in which case the sentence had gone stale on the
day the row landed. architect-cto asked p2p-network-dev, who ran the
row, and the answer of 2026-12-05 was yes: the record's second host is
this decision's, and this record may say so citing the spike record by
path.

What the body now says, and how far:

- the sentence is put in the past tense as true when written, and
  points at the measurement;
- the measurement: a throwaway profile with the relay and AutoNAT
  server roles on, on the owner's word of 2026-11-29 for the row,
  listened on the forwarded port and was reached over TCP by two
  daemons of the first host across nine hours (windows A and B, three
  runs of the pair, the last holding its connections for 8 h 50 min);
  the profile was removed afterwards;
- it is not decision 5c's mechanism. 5c composes no connectivity role
  and the standing deployment's roles stay off; the run's roles are
  ADR-0035's subject, and what the row is worth to SPIKE-004's limit is
  the plan's §14 reading (narrowed, not discharged), not this record's;
- whether that VM is "real hardware" in the carried limit's sense is
  not established, and the body says so in those words;
- by the spike record's "What was not measured" and its table of
  ADR-0035's rules, the run had no interface change ("out of this
  row"), read no unknown source at the listener (rule 5: no
  unauthorized peer was tried and the relay records no per-peer count)
  and sent no application message, which covers the broadcast and the
  message with another account. The record lists no redial either way:
  its transcripts show reconnects refused under `PeerBackoff`
  (nineteen in window A, where the circuit was denied, and one a
  second after the dialer's start in the last run) and one refused `RouteHeld` at the relay's stop, and none
  of those follows an interface change, which is the redial decision
  5c names. The hold past the idle timeout is in none
  of the record's lists, and this reading gives its reason: the
  connections unchanged after 8 h 50 min were each daemon's to the
  relay, carrying a reservation or a circuit, and decision 2's hold is
  of an idle direct connection to an allowed data-plane peer. The one
  direct connection the record shows, pair 1's, was between two
  daemons of the first host; its one read came about 2 min 20 s after
  that pair's dialer started (the session notes, about 10:25:40Z),
  under the 180 s idle timeout, the record logging no time for the
  upgrade, and the pair was stopped at 10:26Z. So the five measurements the
  amendment of 2026-12-04 lists as not run stand as listed, the
  Revisit condition that waits for one of them is not met, and the
  Security paragraph's "not claimed" for 5c is unchanged.

Not established, by the same answer: whether the throwaway login that
ran the relay was the two-host check's of 2026-11-29 or another, the
fabric's coordinator having provisioned it. The body therefore names no
account for the run, and the owner's words on accounts there
(2026-11-28, 2026-12-02) are read as before.

"No case here crosses a public path" became "no test case here": the
sentence was about the test suites, and a spike record now does cross
one.

**Propagation.** Two texts carried the earlier state as a copy and are
restated with this amendment: `AUTOMATED-CLIENT.md` §5, which said that
what is measured on that host "is the fabric's record of one message
each way", and the carried-limits sentence of the plan's §28, which
said a second host "is unmeasured by this repository on two machines".
Both now name the spike row beside the fabric's record; §5's "no case
crosses two machines" stands, a spike record being no test case.
`packaging/linux/DEPLOYING.md`'s sentence that nothing is measured on a
public path is p2p-network-dev's text and was already behind the row
when the row landed; it is reported to that role and not edited here.

**The Revisit condition on a connectivity role.** One condition reads
"Kademlia or a connectivity role turned on for a host reached across
the open Internet (then SPIKE-004's limits are relied on there and no
longer only carried, so the acceptance is put to the owner again;
…)".
With the host named, the run meets its first half word for word: relay
and AutoNAT server roles were on at that host for nine hours. The body
now says how that is read. The owner was asked before the run and not
after. The tree carries the owner's word of 2026-11-29 in two places,
and only one is the answer. ADR-0035's amendment of that date, "A
relay server may serve an operator-declared address", records the
owner choosing a rule when asked whether the fleet's publicly
addressed second host should be able to relay, and its own "Not
decided here" says no host's relay role is turned on by it. The word
for the row, of the same date, is carried by the spike record's
opening: the public-VM row on a second host with the relay and
AutoNAT server roles on, as a throwaway account, removed afterwards,
making no host a standing relay. The body cites the spike record for
it. So the
condition is answered for that run, and it stands unspent for a
connectivity role on any profile that stays on that host. The limits
were the run's subject and were relied on by no deployment during it.
