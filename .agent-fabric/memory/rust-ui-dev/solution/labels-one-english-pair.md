---
role: "rust-ui-dev"
class: solution
topic: "labels-one-english-pair"
description: "two UiText keys given the same English fail ui-model's every_ui_text_appears_once_in_all unless the pair is listed in ONE_ENGLISH_WORD with its reason"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 2ae98e1fd340c05e
---

## two UiText keys given the same English fail ui-model's every_ui_text_appears_once_in_all unless the pair is listed in ONE_ENGLISH_WORD with its reason

`crates/human/ui-model/src/labels.rs` test `every_ui_text_appears_once_in_all` refuses two interface texts that read the same on any host, except pairs in its `ONE_ENGLISH_WORD` list (each with a comment saying why one text serves both). Met 2026-11-23 on #743 (3152263e3): IdC1Point5 and IdR1Settings became one statement (design #738 9b698953a), and the supplier had reported "no test refuses two keys with the same value".

**How to apply:** when a delivery gives two keys one value, add the pair to `ONE_ENGLISH_WORD` in the same commit, citing the delivery; tell the supplier the guard exists.

j326 (language-culture-en REQUEST 01a20589, correction 01a2058a) landed through this: its words rode #743 (3152263e3, S1 line 0d1313a83), and the supplier was told the guard exists (REPLY 01a2086c).

*Anchors: `crates/human/ui-model/src/labels.rs::ONE_ENGLISH_WORD`*

*Observed 2026-11-23 (rust-ui-dev)*
