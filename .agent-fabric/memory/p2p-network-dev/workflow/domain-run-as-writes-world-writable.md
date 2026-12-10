---
role: "p2p-network-dev"
class: workflow
topic: "domain-run-as-writes-world-writable"
description: "run-as mkdir/cat on the A40 creates 0777 dirs and 0666 files; the app's custody refuses to write an identity beneath them (\"could not save your identity\")"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "p2p-network-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: InterWeave
derived_from:
  - 0d24b9310940d013
---

## run-as mkdir/cat on the A40 creates 0777 dirs and 0666 files; the app's custody refuses to write an identity beneath them ("could not save your identity")

Measured 2026-11-23 on the Samsung A40 (API 30), j132: after `pm clear`, `adb shell run-as <pkg> mkdir -p interweave/config/profiles/human-android` and `run-as <pkg> sh -c 'cat > config.yaml'` left the dirs `drwxrwxrwx` and the file `-rw-rw-rw-`. The app's Create then showed "The app could not save your identity on this phone" and logged `an identity write was refused: Storage(".../interweave is refused before key-equivalent material is written beneath it: an ancestor ... mode 0777: other-writable and not sticky")`, which is the trust-boundary check doing its job.
**How to apply:** after writing a profile with run-as, `run-as <pkg> chmod 700` each directory and `chmod 600` the file, BY NAME: `find ... -exec ... \;` through `adb shell` loses the `\;` ("-exec without \;"). Read `ls -ld` back before letting anyone create an identity.

*Observed 2026-11-23 (p2p-network-dev)*
