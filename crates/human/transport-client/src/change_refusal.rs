// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! TEST/DEBUG BUILDS ONLY (`check_shipped_test_hooks.sh`; the crate's
//! `test-hooks` feature): while a file exists at the path
//! [`REFUSE_IDENTITY_CHANGES_FILE_VARIABLE`] names, every identity change of
//! this module's two kinds -- an endpoint made the default
//! ([`DefaultChange`](crate::DefaultChange)), an endpoint turned on or off
//! ([`EnabledChange`](crate::EnabledChange)) -- that STARTS is ended
//! [`DefaultEnd::Refused`](crate::DefaultEnd::Refused) at once, nothing sent
//! and no connection opened, as a daemon that refused it by name ends one.
//! The rest of the path (the roster's turn, the model, the snackbar and its
//! focus) is the real one: the client shows `IdentityChangeFailed` and changes
//! nothing. That is what design/2026-10-21-contact-cards.md acceptance 25
//! and design/2026-11-04-identities.md acceptance 14a need to run a refused
//! Make default, Turn off, Turn on or an Undo of one.
//!
//! The file is looked at when each change starts, so a test lays and
//! removes it at the moments it chooses: a Make default done, the file laid,
//! its Undo refused. A change already running is not touched. Unset or
//! empty, nothing is refused. Every refusal says so on standard error, one
//! line `human-desktop: test-hooks: identity change refused ...`, which an
//! end-to-end case waits for.

use std::path::{Path, PathBuf};

use interweave_transport_api::EndpointId;

/// The variable naming the file whose existence refuses identity changes.
pub const REFUSE_IDENTITY_CHANGES_FILE_VARIABLE: &str =
    "INTERWEAVE_TEST_REFUSE_IDENTITY_CHANGES_FILE";

/// The refusal file named in the environment, if any.
pub(crate) fn env_file() -> Option<PathBuf> {
    std::env::var_os(REFUSE_IDENTITY_CHANGES_FILE_VARIABLE)
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
}

/// What the hook says when it refuses a change, or `None` when `file`
/// names no existing file. `what` is the change in words.
pub(crate) fn refusal(file: Option<&Path>, what: &str, endpoint: &EndpointId) -> Option<String> {
    file.filter(|f| f.exists()).map(|f| {
        format!(
            "human-desktop: test-hooks: identity change refused ({what} {}): {} exists",
            endpoint.as_str(),
            f.display()
        )
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::panic)]

    use interweave_test_support::endpoint_keys::endpoint_id;

    use super::*;

    #[test]
    fn it_refuses_while_the_file_exists_and_only_then() {
        let dir = tempfile::tempdir().expect("dir");
        let file = dir.path().join("refuse");
        let endpoint = endpoint_id("a");
        assert!(refusal(None, "make default", &endpoint).is_none());
        assert!(refusal(Some(&file), "make default", &endpoint).is_none());
        std::fs::write(&file, b"").expect("laid");
        let line = refusal(Some(&file), "make default", &endpoint).expect("refused");
        assert!(
            line.starts_with("human-desktop: test-hooks: identity change refused"),
            "{line}"
        );
        std::fs::remove_file(&file).expect("removed");
        assert!(refusal(Some(&file), "make default", &endpoint).is_none());
    }
}
