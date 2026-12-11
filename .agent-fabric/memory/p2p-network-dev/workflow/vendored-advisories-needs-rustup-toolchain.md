---
role: "p2p-network-dev"
class: workflow
topic: "vendored-advisories-needs-rustup-toolchain"
description: "check_vendored_advisories.sh exits 2 \"cargo-deny is not installed\" on develop-qzapp; run it with RUSTUP_TOOLCHAIN=<rust-toolchain.toml channel>"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "p2p-network-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 29dafd06f140b466
---

## check_vendored_advisories.sh exits 2 "cargo-deny is not installed" on develop-qzapp; run it with RUSTUP_TOOLCHAIN=<rust-toolchain.toml channel>

tools/checks/check_vendored_advisories.sh probes `cd / && cargo deny --version`. On develop-qzapp the `cargo` on PATH is a rustup proxy with no default toolchain. Outside the repository it finds no rust-toolchain.toml, so the probe fails and the script exits 2 with "cargo-deny is not installed", although cargo-deny 0.20.2 is installed. `RUSTUP_TOOLCHAIN=1.99.1 tools/checks/check_vendored_advisories.sh` runs it properly (measured 2026-12-01, j252, PR #806). Exit 2 means "not evaluated", never a pass.

Same job: RUSTSEC-2026-0626 (snow < 0.10.2, Noise handshake rollback) was cleared by `cargo update -p snow --precise 0.10.2`. snow 0.10.2's RustCrypto dependencies (chacha20poly1305 0.11, aes-gcm 0.11) are compiled for wasm32 only, which `cargo tree --target <triple>` shows; Linux and Android stay on ring.

Landed: #806 merged 441f9e939 (2026-12-01) on architect-cto's below-minimum word. Its review's P3 F1 was about prose only, answered in the PR body, and lifted at arm with `--defer "<head8>:F1" "<why>"`. Since snow 0.10.1, `ring-resolver` no longer turns on `std`, so the native Noise build is no_std and drops blake2 0.10.6, sha2 0.10.9, getrandom 0.3.4 and ring/std. CI's `android check` is the only Android compile proof: this host has no NDK clang, and check_android_target.sh also needs a JDK.

*Anchors: `tools/checks/check_vendored_advisories.sh::cargo-deny is not installed`*

*Observed 2026-12-01 (p2p-network-dev)*
