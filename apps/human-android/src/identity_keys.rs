// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! Whether the profile's state root holds the identities' keys, which K1
//! reads before it takes a phrase (src/onboard.rs): on every target, so
//! the host tests it.

use std::path::Path;

use interweave_human_store::identity_key::{ENDPOINT_KEYS_DIR, IDENTITY_KEYS_DIR};
use interweave_profile_config::ProfilePaths;
use interweave_profile_config::endpoint_key::{KEY_FILE_SUFFIX, parse_key_file_name};
use interweave_profile_config::provision::FIRST_IDENTITY_ALIAS;

/// Whether the state root holds an identity key (IDENTITY-RECOVERY.md
/// section Restore semantics item 12), by NAME alone: no record is opened,
/// and an entry so named counts whatever it is (a file, a directory or a
/// link).
///
/// - `endpoint-keys/`, where every endpoint's key lives from Stage 22
///   (ADR-0067), holds one when it is a real directory with an entry whose
///   name is a key file the store lists: `<derived EndpointId>.key`
///   (profile-config's `parse_key_file_name`, which the store's `sealed`
///   reads the directory with). A name that merely ends in `.key` is no
///   key.
/// - The legacy `identity-keys/` a release before it wrote holds one only
///   when it is a real directory with an entry named exactly `human.key`:
///   the record the first start of a Stage 22 build reads (`open_legacy`
///   with `FIRST_IDENTITY_ALIAS`) and re-seals under its derived id
///   (`first_identity`), so a restore over it keeps that key. Any other
///   name there is read by nothing.
///
/// An empty directory holds none, and neither does a file (not a link) in
/// the directory's place. A link in that place, to a directory or to
/// anything else, HOLDS: the store refuses it as `DirUnsafe`
/// (`keys_dir_is_safe`) with the fix named and makes no new key, so the
/// keys behind it open again once the directory is put back, and saying
/// every identity gets a new key would be false (ADR-0063 decision 1).
/// With no key held, K1's restore gives every identity a new key and says
/// so first.
///
/// A key directory that cannot be looked at, a directory that is real but
/// cannot be listed, or a `human.key` whose name cannot be checked, counts
/// as HELD. The two ways to be wrong are not
/// equal: a false "held" only leaves out a sentence telling the person the
/// restore makes new keys, while a false "none" tells them a key is lost
/// that a restore would have kept. When it cannot be told, the state is not
/// fresh.
pub(crate) fn holds(paths: &ProfilePaths) -> bool {
    let state = paths.state_dir();
    dir_holds(&state.join(ENDPOINT_KEYS_DIR), |dir| {
        match std::fs::read_dir(dir) {
            // An entry that cannot be read is one more thing there.
            Ok(mut entries) => entries.any(|entry| {
                entry.map_or(true, |e| {
                    e.file_name()
                        .to_str()
                        .is_some_and(|name| parse_key_file_name(name).is_ok())
                })
            }),
            Err(_) => true,
        }
    }) || dir_holds(&state.join(IDENTITY_KEYS_DIR), |dir| {
        let record = dir.join(format!("{FIRST_IDENTITY_ALIAS}{KEY_FILE_SUFFIX}"));
        match std::fs::symlink_metadata(record) {
            Ok(_) => true,
            Err(err) => err.kind() != std::io::ErrorKind::NotFound,
        }
    })
}

/// `holds_key(dir)` when `dir` is a real directory; held for a link there,
/// whatever it leads to (the store refuses it and keeps the keys behind
/// it); none for anything else there and for no such path. A path that cannot be looked
/// at (any error but not-found, such as a state root that cannot be
/// searched) holds, as an unlistable directory does: when it cannot be
/// told, the state is not fresh.
fn dir_holds(dir: &Path, holds_key: impl FnOnce(&Path) -> bool) -> bool {
    match std::fs::symlink_metadata(dir) {
        Ok(meta) if meta.file_type().is_symlink() => true,
        Ok(meta) => meta.file_type().is_dir() && holds_key(dir),
        Err(err) => err.kind() != std::io::ErrorKind::NotFound,
    }
}

/// K1's `new_keys` (src/onboard.rs `recovery_start`): true only when the
/// paths resolved and the root holds no identity key ([`holds`]). Unresolved paths
/// name no `PeerId` either, so K1 offers no restore and the line has
/// nowhere to show.
pub(crate) fn new_keys(paths: Option<&ProfilePaths>) -> bool {
    paths.is_some_and(|resolved| !holds(resolved))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use interweave_profile_config::TrustBoundary;
    use interweave_profile_config::endpoint_key::key_file_name;

    use super::*;

    /// A scratch app data directory, removed however the test ends.
    struct Scratch(PathBuf);

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// A scratch state root and its paths, the state directory made.
    fn state(tag: &str) -> (Scratch, ProfilePaths) {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let scratch = Scratch(std::env::temp_dir().join(format!(
            "interweave-identity-keys-{tag}-{}-{nanos}",
            std::process::id()
        )));
        std::fs::create_dir(&scratch.0).expect("scratch");
        let paths = TrustBoundary::new(&scratch.0)
            .and_then(|boundary| ProfilePaths::resolve_embedded("test", boundary))
            .expect("paths");
        std::fs::create_dir_all(paths.state_dir()).expect("state dir");
        (scratch, paths)
    }

    /// `dir` under the state root, made a real directory.
    fn made(paths: &ProfilePaths, dir: &str) -> PathBuf {
        let path = paths.state_dir().join(dir);
        std::fs::create_dir(&path).expect("key directory");
        path
    }

    /// Item 12's fact as K1 reads it, for `endpoint-keys/`: no directory,
    /// an empty one, one with a name that is no key file the store lists
    /// (`x.txt`, and `notes.key`, which ends in `.key` but is no derived
    /// id) hold none; one with a `<derived EndpointId>.key` name holds.
    /// Mutations (as run):
    /// `parse_key_file_name(name).is_ok()` for `name.ends_with(".key")` fails
    /// on "endpoint-keys/ with only notes.key holds none"; for `false` it
    /// fails on "endpoint-keys/ with a derived-id name holds"; the
    /// `endpoint-keys/` branch pointed at another name fails the same assert.
    #[test]
    fn endpoint_keys_hold_a_key_only_with_a_derived_id_key_file_name() {
        let (_scratch, paths) = state("endpoint");
        assert!(!holds(&paths), "no directory at all");
        let keys = made(&paths, ENDPOINT_KEYS_DIR);
        assert!(!holds(&paths), "an empty endpoint-keys/ holds none");
        std::fs::write(keys.join("x.txt"), b"").expect("x.txt");
        assert!(!holds(&paths), "endpoint-keys/ with only x.txt holds none");
        std::fs::write(keys.join("notes.key"), b"").expect("notes.key");
        assert!(
            !holds(&paths),
            "endpoint-keys/ with only notes.key holds none"
        );
        let id = interweave_test_support::endpoint_keys::endpoint_id("human");
        std::fs::write(keys.join(key_file_name(&id)), b"").expect("derived-id key file");
        assert!(holds(&paths), "endpoint-keys/ with a derived-id name holds");
    }

    /// The legacy directory holds only the record first start and Restore
    /// re-seal, `human.key`. Mutations (as run): `Ok(_) => true` for `false`
    /// fails on "identity-keys/ with human.key holds"; checking the directory
    /// itself in place of `human.key` fails on "an empty identity-keys/ holds
    /// none"; the `identity-keys/` branch dropped fails on "identity-keys/
    /// with human.key holds".
    #[test]
    fn identity_keys_hold_a_key_only_with_human_dot_key() {
        let (_scratch, paths) = state("legacy");
        let keys = made(&paths, IDENTITY_KEYS_DIR);
        assert!(!holds(&paths), "an empty identity-keys/ holds none");
        std::fs::write(keys.join("other.key"), b"").expect("other.key");
        assert!(
            !holds(&paths),
            "identity-keys/ with only other.key holds none"
        );
        std::fs::write(keys.join("human.key"), b"").expect("human.key");
        assert!(holds(&paths), "identity-keys/ with human.key holds");
    }

    /// `human.key` is the alias `first_identity` seals under, not a
    /// literal of this file. Mutation (as run): the record's
    /// name built from `other` in place of the alias fails its neighbours,
    /// on "identity-keys/ with only other.key holds none" and "a directory
    /// named human.key counts"; this test pins the constant itself.
    #[test]
    fn the_legacy_record_is_the_first_identitys_alias() {
        assert_eq!(FIRST_IDENTITY_ALIAS, "human");
    }

    /// A file in a key directory's place, populated or not, is none.
    /// Mutation (as run): `meta.file_type().is_dir()`
    /// for `true` fails on "a file in the place of endpoint-keys/ holds
    /// none".
    #[test]
    fn a_file_in_the_place_of_a_key_directory_holds_none() {
        for (dir, assertion) in [
            (ENDPOINT_KEYS_DIR, "a file in the place of endpoint-keys/"),
            (IDENTITY_KEYS_DIR, "a file in the place of identity-keys/"),
        ] {
            let (_scratch, paths) = state("file");
            std::fs::write(paths.state_dir().join(dir), b"").expect("file");
            assert!(!holds(&paths), "{assertion} holds none");
        }
    }

    /// A link in a key directory's place holds, whatever it leads to: a
    /// populated directory, an empty one, a file, or nothing (dangling).
    /// The store refuses it and keeps the keys behind it, so the state is
    /// not fresh. Mutation (as run): the `is_symlink()` arm removed fails
    /// on "a link to an empty directory in the place of endpoint-keys/
    /// holds".
    #[test]
    fn a_link_in_the_place_of_a_key_directory_holds_whatever_it_leads_to() {
        for dir in [ENDPOINT_KEYS_DIR, IDENTITY_KEYS_DIR] {
            for leads_to in [
                "an empty directory",
                "a populated directory",
                "a file",
                "nothing",
            ] {
                let (scratch, paths) = state("link");
                let target = scratch.0.join("elsewhere");
                match leads_to {
                    "an empty directory" => std::fs::create_dir(&target).expect("target"),
                    "a populated directory" => {
                        let id = interweave_test_support::endpoint_keys::endpoint_id("human");
                        std::fs::create_dir(&target).expect("target");
                        std::fs::write(target.join(key_file_name(&id)), b"").expect("key file");
                        std::fs::write(target.join("human.key"), b"").expect("human.key");
                    }
                    "a file" => std::fs::write(&target, b"").expect("target"),
                    _ => {}
                }
                std::os::unix::fs::symlink(&target, paths.state_dir().join(dir)).expect("link");
                assert!(
                    holds(&paths),
                    "a link to {leads_to} in the place of {dir}/ holds"
                );
            }
        }
    }

    /// An entry counts by its name whatever it is: a directory named
    /// `<derived EndpointId>.key` and one named `human.key`.
    /// Mutation (as run): `Ok(_) => true` for `false` fails on
    /// "a directory named human.key counts"; parse ok for `false` fails on
    /// "a directory with a derived-id name counts".
    #[test]
    fn an_entry_counts_by_its_name_whatever_it_is() {
        let (_scratch, paths) = state("entry-endpoint");
        let keys = made(&paths, ENDPOINT_KEYS_DIR);
        let id = interweave_test_support::endpoint_keys::endpoint_id("human");
        std::fs::create_dir(keys.join(key_file_name(&id))).expect("derived-id directory");
        assert!(holds(&paths), "a directory with a derived-id name counts");

        let (_scratch, paths) = state("entry-legacy");
        let keys = made(&paths, IDENTITY_KEYS_DIR);
        std::fs::create_dir(keys.join("human.key")).expect("human.key directory");
        assert!(holds(&paths), "a directory named human.key counts");
    }

    /// A real directory that cannot be listed holds: the state is not
    /// fresh. Skipped as root, which lists anything. Mutations (as run): `Err(_) => true` for
    /// `false` fails on "an unlistable endpoint-keys holds"; `!= NotFound` for
    /// `false` fails on "an unlistable identity-keys holds".
    #[test]
    fn a_key_directory_that_cannot_be_listed_holds() {
        use std::os::unix::fs::PermissionsExt;

        for dir in [ENDPOINT_KEYS_DIR, IDENTITY_KEYS_DIR] {
            let (_scratch, paths) = state("unlistable");
            let keys = made(&paths, dir);
            std::fs::set_permissions(&keys, std::fs::Permissions::from_mode(0o000))
                .expect("chmod 000");
            let listable = std::fs::read_dir(&keys).is_ok();
            let held = holds(&paths);
            // So the scratch can be removed.
            std::fs::set_permissions(&keys, std::fs::Permissions::from_mode(0o700))
                .expect("chmod 700");
            if listable {
                eprintln!("skipped: this account lists a mode-000 directory (root)");
                return;
            }
            assert!(held, "an unlistable {dir} holds");
        }
    }

    /// A key directory that cannot even be looked at holds: here the state
    /// root cannot be searched, so `symlink_metadata` of either directory
    /// fails with a permission error. Skipped as root. Mutation (as run):
    /// `dir_holds`'s error arm `!= NotFound` for `false` fails on "a state
    /// root that cannot be searched holds".
    #[test]
    fn a_key_directory_that_cannot_be_looked_at_holds() {
        use std::os::unix::fs::PermissionsExt;

        let (_scratch, paths) = state("unsearchable");
        let root = paths.state_dir().to_path_buf();
        std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o600)).expect("chmod 600");
        let searchable = std::fs::symlink_metadata(root.join(ENDPOINT_KEYS_DIR))
            .err()
            .is_none_or(|err| err.kind() != std::io::ErrorKind::PermissionDenied);
        let held = holds(&paths);
        // So the scratch can be removed.
        std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o700)).expect("chmod 700");
        if searchable {
            eprintln!("skipped: this account searches a mode-600 directory (root)");
            return;
        }
        assert!(held, "a state root that cannot be searched holds");
    }

    /// K1 says new keys only on resolved paths with no identity key:
    /// the `!` of [`new_keys`] and its `is_some_and` are pinned here, on
    /// the function `recovery_start` computes its field with. Mutations
    /// (as run): the `!` dropped fails on "fresh state says new keys";
    /// `is_some_and` for `is_none_or` fails on "unresolved paths say
    /// nothing". That `recovery_start` calls this is not pinned on the
    /// host (onboard.rs is Android-only).
    #[test]
    fn k1_says_new_keys_only_with_resolved_paths_and_no_identity_key() {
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
        let keys = paths.state_dir().join("endpoint-keys");
        std::fs::create_dir_all(&keys).expect("keys");
        assert!(new_keys(Some(&paths)), "an empty directory holds no key");
        let id = interweave_test_support::endpoint_keys::endpoint_id("human");
        std::fs::write(keys.join(key_file_name(&id)), b"").expect("key");
        assert!(!new_keys(Some(&paths)), "a held key says none");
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
