# InterWeave implementation repository layout

The repository now has two deliberately separate halves:

- [`architecture/`](./architecture/README.md) is the frozen specification/source of truth.
- `apps/`, `crates/`, `tests/`, `fixtures/`, `test-data/`, `packaging/`, `spikes/`, and `xtask/` are tracked implementation landing zones. `third_party/` holds vendored dependency sources under their own licences (ADR-0051); it is not a landing zone for first-party code. `assets/` holds the project's images — the icon, its generator and the register of every image and its use (`assets/README.md`); it is not a code landing zone either.

There are production Rust crates under `crates/` and `tests/`, activated one canonical stage at a time. `apps/` holds six programs: `transport-daemon` and `transportctl` (Stage 13), `human-desktop` (Stage 15), `claude-channel` (Stage 16), `human-android` with its Gradle project (`apps/human-android/android/`, Stage 17) and `human-cli` (Stage 21). `packaging/` holds the Linux release archive's user units and install scripts (`packaging/linux/`), the Android release run (`packaging/android/`) and the Claude Code plugin (`packaging/claude-plugin/`); `packaging/macos` and `packaging/windows` hold only their READMEs, postponed indefinitely on the owner's word of 2026-10-28 (plan §22). Every release ships under one version, the root `Cargo.toml`'s (ADR-0065), and plan §22 records each.

**Stages 0-22 are complete. No stage is open.** (`stage-23-none-open`: the value keeps the number the next stage would take, §26.) Stage 22 (§30, several user identities in one client, opened 2026-11-19) closed on §30's closing record, on the owner's word; Stage 17 closed 2026-10-22 on §20's closing record, Stage 20 (§28, ADR-0055) closed 2026-10-19; Stage 21 (§29, contacts, cards and the encrypted store) closed 2026-10-25 on §29's closing record; Stage 18 (§21, the adversarial and security gate) and Stage 19 (§22, packaging, migration and release) closed 2026-11-21 on their closing records. What each stage did not prove is carried by name in its closing record.
Stage 16 closed 2026-10-06 on the plan record (#174), steps 2 and 3 (#194, #199) and steps 4 and 5 (#203): the Claude Code Channel bridge against two real daemons and inside Claude Code 2.1.288.
Stage 15 closed 2026-10-06 on the plan record (#175), rust-ui-dev's batches B1 (#176), B2+B3 (#178), B4 (#181, after ADR-0054's vendoring #179), B5 (#183), B6+B7 (#187), B8 (#191) and B9 (#200), p2p-network-dev's R1 (#180, #184) and R2 (#186, #190), the contract texts (#189) and the external-review fixes (#192): the desktop human client as a shipped binary, proved against two daemons without a person. Stage 16 had run beside it since 2026-10-03 (#174).
Stage 14 closed 2026-10-03 on the plan record (#161), the batches 2+4+3
(#166), 5 (#167), 6 (#168), 7 (#169) and 8 (#170) and the rust-ui-dev
remit (#163): the facade, the store's application tables, the render and
presentation models and the reference Slint views, the in-memory fake
passing the same conformance functions as the real bindings, HumanChatV2
across two daemons, and the envelope contract `active` with the close;
the plan's §17 closing record carries what it did not prove.
Stage 13 closed 2026-10-01 on the IPC v2 batches (#144, #145, #147, #151,
#154, #156, #157), the composition hardening (#159), the ledger audit
(#160) and the `peer.disconnected` producer (#162): the daemon, the IPC
client library passing the in-process binding's conformance suite over
real sockets, `transportctl`, and every `ipc` contract `active` with the
close; the plan's §16 closing record carries what it did not prove.
Stage 12 closed 2026-09-28 on the four composition batches (#135, #137,
#138, #139), the connectivity contracts flipping to `active` with the
close; the plan's §15 closing record carries what it did not prove.
Stage 11 closed 2026-09-27: SPIKE-004's phase A (2026-09-01) authorized
the AutoNAT/Relay/DCUtR work and its phase B — the real-NAT matrix — ran
as a containerised NAT row and five node rows, closed by the record of
2026-09-26 (effective on its landing), with four owner-deferred limits
carried by name in the plan's §14 closing record; the connectivity
contracts stayed `approved` until the composition root served them, in Stage 12. Stage 13 was the daemon and desktop IPC v2. The virtual root [`Cargo.toml`](./Cargo.toml) lists the active members and is authoritative — deliberately not restated here, because the copy of this sentence that named a roster went stale twice while the manifest stayed correct. `workspace.metadata.interweave.status` records the open stage, or that none is, in one machine-readable place. `workspace.metadata.interweave` records the remaining planned member/test paths without making them buildable; when a canonical bottom-up stage starts, add a crate manifest only for the crate/package being implemented and add that path to `[workspace].members` in the same change.

The toolchain is pinned in [`rust-toolchain.toml`](./rust-toolchain.toml), and edition, MSRV, inherited lints, shared dependency versions and the release profile are declared once at the workspace root. `cargo xtask ci` runs formatting, lints, tests, every tree check and every self-test in one pass.

See [`architecture/docs/architecture/implementation-repository-layout.md`](./architecture/docs/architecture/implementation-repository-layout.md) and [`architecture/adr/0045-implementation-repository-layout.md`](./architecture/adr/0045-implementation-repository-layout.md) for the normative placement rules.
Project and machine-facing namespace selection is frozen by [ADR-0047](./architecture/adr/0047-interweave-project-and-wire-namespace.md): display name **InterWeave**, machine/wire namespace `interweave`.

## Canonical construction order

The implementation SHALL follow [`architecture/roadmap/BOTTOM-UP-IMPLEMENTATION-PLAN.md`](./architecture/roadmap/BOTTOM-UP-IMPLEMENTATION-PLAN.md) and [ADR-0046](./architecture/adr/0046-bottom-up-implementation-order.md).

The historical numbered phases remain scope/release labels. They are **not** the literal dependency order. In particular, root connection/dial admission must be implemented and tested before Kademlia, AutoNAT, Relay, or DCUtR are enabled.

Canonical milestones are M1 contracts/domain, M2 authenticated local-network transport, M3 complete network engine, M4 desktop integrations, and M5 Android/security/packaging release.
