---
role: "ux-designer"
class: workflow
topic: "pixel-photo-picker-test-photos"
description: "how to run a photo-picker device review on the Pixel without touching the owner's photos — synthetic images, pick by tree, clean up"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 53d4fe6b386b89aa
---

## how to run a photo-picker device review on the Pixel without touching the owner's photos — synthetic images, pick by tree, clean up

The owner's word (2026-10-26): push synthetic images, pick only those, delete them afterwards; crop or delete any picker screenshot that shows the owner's photos.
How it went on the Pixel (Android Photo Picker, PhotoPickerActivity bottom sheet, 2026-10-26): the picker's Albums show only Camera, Screenshots and Downloads, so pick by the uiautomator tree (content-desc like "Photo taken on 26 Oct 2026, 6:41:54") and crop to my tiles only.
Cleanup at the end: delete /sdcard/Pictures/InterWeave-test and rescan (media store count 0), set the card back to no photo, restore Do Not Disturb.
Related: [[j65-photo-step-device-review]], [[end-device-run-in-known-state]], [[workflow-carried-2026-10-18]].

*References: end-device-run-in-known-state, j65-photo-step-device-review, workflow-carried-2026-10-18*

*Observed 2026-11-20 (ux-designer)*
