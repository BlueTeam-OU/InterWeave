// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The desktop human client's required end-to-end cases (plan section 18,
//! "Required desktop E2E"): one named test per bullet, each against real
//! daemons started by `common/`'s harness, the client the shipped
//! `human-desktop` binary on a real display. Where a case needs a person
//! -- to read, keep, or hear the window -- it reads and presses the
//! window over AT-SPI as a screen reader does (`a11y.rs`), the display's
//! focus given as a window manager would and a key and a click as a
//! person makes them (`display.rs`).

#![cfg(unix)]
#![allow(clippy::expect_used, clippy::panic)]

// The daemon's harness, p2p-network-dev's; shared with the suite's other
// targets.
#[path = "../common/mod.rs"]
mod common;

mod a11y;
mod accessibility;
mod adding;
mod card_save;
mod card_share;
mod channels;
mod chat;
mod cli_list;
mod clipboard;
mod codes;
mod content_free_logs;
mod daemon_link;
mod damaged;
mod display;
mod endpoints;
mod harness;
mod identities;
mod identities_acts;
mod identities_remove_live;
mod identities_two;
mod identity_change_refused;
mod kept_disable;
mod lifecycle;
mod migrated;
mod moving;
mod moving_races;
mod offer;
mod opening;
mod package;
mod peers_held;
mod peers_undo;
mod reading;
mod refusal;
mod release;
mod removing;
mod replaced_lacking;
mod replacing_first;
mod replacing_refused;
mod retention;
mod ring;
mod storage;
mod superseded;
mod switch_snackbar;
mod taken_out;
mod trust;
mod turning_off;
mod window;
mod world;
