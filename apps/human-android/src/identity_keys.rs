// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! Whether the profile's state root holds the identities' keys, which K1
//! reads before it takes a phrase (src/onboard.rs): on every target, so
//! the host tests it.

use interweave_profile_config::ProfilePaths;

/// Whether the state root holds a key directory: `endpoint-keys/`, where
/// every endpoint's key lives from Stage 22 (ADR-0067), or the
/// `identity-keys/` a release before it wrote. The legacy directory still
/// counts because the first start of a Stage 22 build reads its keys
/// (`open_legacy`) and re-seals them under their derived ids
/// (`first_identity`), so a restore over such a state keeps them. With
/// neither, K1's restore gives every identity a new key and says so first
/// (IDENTITY-RECOVERY.md section Restore semantics item 12). Anything
/// there but a real directory -- a file, or a link, even one to a
/// directory -- is no key a restore keeps, so it counts as none: the
/// store refuses any link there as `DirUnsafe` (`keys_dir_is_safe`) and
/// never follows it.
pub(crate) fn holds(paths: &ProfilePaths) -> bool {
    [
        interweave_human_store::identity_key::ENDPOINT_KEYS_DIR,
        interweave_human_store::identity_key::IDENTITY_KEYS_DIR,
    ]
    .iter()
    .any(|dir| {
        std::fs::symlink_metadata(paths.state_dir().join(dir))
            .is_ok_and(|meta| meta.file_type().is_dir())
    })
}

/// K1's `new_keys` (src/onboard.rs `recovery_start`): true only when the
/// paths resolved and the root holds no key directory. Unresolved paths
/// name no `PeerId` either, so K1 offers no restore and the line has
/// nowhere to show.
pub(crate) fn new_keys(paths: Option<&ProfilePaths>) -> bool {
    paths.is_some_and(|resolved| !holds(resolved))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use interweave_profile_config::TrustBoundary;

    use super::*;

    /// A scratch app data directory, removed however the test ends.
    struct Scratch(PathBuf);

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// Item 12's fact as K1 reads it: no key directory under the profile's
    /// state root, or a file in its place, is none; `endpoint-keys/` is
    /// held, and so is a legacy `identity-keys/` a Stage 22 build has yet
    /// to migrate. Mutations: `.exists()` for the real-directory test holds
    /// the file and fails the file case; `Path::is_dir` for it follows a
    /// link and fails the link case (as run: fails on "a link to a
    /// directory is no key directory: endpoint-keys"); dropping either directory from the list
    /// fails that directory's case.
    #[test]
    fn key_directories_count_only_as_a_directory_under_the_state_root() {
        use interweave_human_store::identity_key::{ENDPOINT_KEYS_DIR, IDENTITY_KEYS_DIR};

        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let scratch = Scratch(std::env::temp_dir().join(format!(
            "interweave-identity-keys-{}-{nanos}",
            std::process::id()
        )));
        std::fs::create_dir(&scratch.0).expect("scratch");
        let paths = TrustBoundary::new(&scratch.0)
            .and_then(|boundary| ProfilePaths::resolve_embedded("test", boundary))
            .expect("paths");
        assert!(!holds(&paths), "fresh state");
        std::fs::create_dir_all(paths.state_dir()).expect("state dir");

        for dir in [ENDPOINT_KEYS_DIR, IDENTITY_KEYS_DIR] {
            let keys = paths.state_dir().join(dir);
            std::fs::write(&keys, b"").expect("a file in its place");
            assert!(!holds(&paths), "a file is no key directory: {dir}");

            std::fs::remove_file(&keys).expect("rm");
            std::fs::create_dir(&keys).expect("key directory");
            assert!(holds(&paths), "the directory, even empty: {dir}");

            std::fs::remove_dir(&keys).expect("rmdir");
            assert!(!holds(&paths), "removed again: {dir}");

            // A link to a real directory is followed by `is_dir` and
            // refused by the store, so it is none here.
            let target = scratch.0.join("elsewhere");
            std::fs::create_dir_all(&target).expect("link target");
            std::os::unix::fs::symlink(&target, &keys).expect("link");
            assert!(
                !holds(&paths),
                "a link to a directory is no key directory: {dir}"
            );
            std::fs::remove_file(&keys).expect("rm link");
        }
    }

    /// K1 says new keys only on resolved paths with no key directory:
    /// the `!` of [`new_keys`] and its `is_some_and` are pinned here, on
    /// the function `recovery_start` computes its field with. Mutations
    /// (as run): the `!` dropped fails on "fresh state says new keys";
    /// `is_some_and` for `is_none_or` fails on "unresolved paths say
    /// nothing". That `recovery_start` calls this is not pinned on the
    /// host (onboard.rs is Android-only).
    #[test]
    fn k1_says_new_keys_only_with_resolved_paths_and_no_key_directory() {
        let scratch = Scratch(std::env::temp_dir().join(format!(
            "interweave-new-keys-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos())
        )));
        std::fs::create_dir(&scratch.0).expect("scratch");
        let paths = TrustBoundary::new(&scratch.0)
            .and_then(|boundary| ProfilePaths::resolve_embedded("test", boundary))
            .expect("paths");
        assert!(!new_keys(None), "unresolved paths say nothing");
        assert!(new_keys(Some(&paths)), "fresh state says new keys");
        std::fs::create_dir_all(paths.state_dir().join("endpoint-keys")).expect("keys");
        assert!(!new_keys(Some(&paths)), "a held directory says none");
    }

    /// Every identity's key lies under the app data directory Android
    /// hands the runtime (`applicationInfo.dataDir`, the `root` domain of
    /// the backup rules), and the shipped rules exclude that domain, and
    /// its device-protected twin, from cloud backup and device transfer
    /// whole: no backup set carries a key (human-client-ui.md section 13;
    /// ADR-0063 decision 2; ADR-0060 decision 8). The rules' every domain
    /// is the tree check's (`check_android_contacts_and_backup.py`); this
    /// ties the key's place to one of them. Mutation: the `root`
    /// exclusion dropped from either section fails it.
    #[test]
    fn an_identity_key_lies_under_a_domain_every_backup_rule_excludes() {
        const RULES: &str =
            include_str!("../android/app/src/main/res/xml/data_extraction_rules.xml");
        // A scratch directory in `dataDir`'s place: the boundary needs it
        // to exist.
        let scratch = Scratch(std::env::temp_dir().join(format!(
            "interweave-backup-key-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos())
        )));
        std::fs::create_dir(&scratch.0).expect("scratch");
        let app_data = scratch.0.clone();
        let paths = TrustBoundary::new(&app_data)
            .and_then(|boundary| ProfilePaths::resolve_embedded("default", boundary))
            .expect("paths");
        let human = interweave_test_support::endpoint_keys::endpoint_id("human");
        let key = interweave_human_store::identity_key::key_path(&paths, &human);
        assert!(
            key.starts_with(&app_data),
            "the key outside the app data directory: {}",
            key.display()
        );
        for section in ["cloud-backup", "device-transfer"] {
            let body = RULES
                .split(&format!("<{section}>"))
                .nth(1)
                .and_then(|rest| rest.split(&format!("</{section}>")).next())
                .unwrap_or_else(|| panic!("no <{section}>"));
            for domain in ["root", "device_root"] {
                assert!(
                    body.contains(&format!("<exclude domain=\"{domain}\" path=\".\" />")),
                    "<{section}> keeps the {domain} domain, where the key is"
                );
            }
            assert!(!body.contains("<include"), "<{section}> re-admits data");
        }
    }
}
