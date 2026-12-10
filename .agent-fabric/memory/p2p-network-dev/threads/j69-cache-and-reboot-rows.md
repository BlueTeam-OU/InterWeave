---
role: "p2p-network-dev"
class: threads
topic: "j69-cache-and-reboot-rows"
description: "j69 DONE 2026-11-10: cache-on, control, reboot and Scan row 2 run files all on main; final REPLY 01a1c786"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "p2p-network-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: InterWeave
derived_from:
  - 7a91cd4e69bd83de
  - 9e5e9ddc28b78e4d
---

## j69 DONE 2026-11-10: cache-on, control, reboot and Scan row 2 run files all on main; final REPLY 01a1c786

j69 was the owner's follow-up rows after j66 ([[j66-stage-21-device-rows]]): a cache-on row, a
reboot row and a Scan re-run of row 2. All are on main (final REPLY to architect-cto 01a1c786,
2026-11-10; the closing record is theirs):
- **Cache-on row and reboot row**: #421 (4 work, 3 fix). The driver `added_address_across` runs
  Sources {OverlayOnly, Both, CacheAlone, OverlayAlone, Neither}, with Kademlia off because it is
  seeded from the cache. The reboot row (`on_two_phones_an_added_address_survives_a_reboot`)
  asserts that the app is not running after boot, i.e. no boot receiver, which architect-cto ruled
  a product decision (INFO 01a16e10).
- **Cache-on re-run with a live Neither control**: #448 merged 4ffe79c5. The first run's Neither
  rows had no far-end case running, so they controlled nothing (#421 F1; see
  [[domain-a-device-far-end-listens-only-while-its-case-runs]]).
- **Row 2 through Scan**: #608 merged bd71ab8a6, run file 2026-11-10-...-fresh-pair-through-scan.md
  ([[j102-phone-order-2026-11-08]]).

Device facts measured here:
- A phone force-stop skips shutdown's final cache flush.
- The Pixel's IP and adb port move on every reboot, so someone must read and relay the new port.
- A device case's eprintln lands mid-line after the test name: match its text anywhere in the line.

The screen-driving code is rust-ui-dev-01's (#527 817ac44b).

*References: domain-a-device-far-end-listens-only-while-its-case-runs, j102-phone-order-2026-11-08, j66-stage-21-device-rows*

*Observed 2026-11-20 (p2p-network-dev)*
