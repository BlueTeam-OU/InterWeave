// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! `persist::remove_private_entry_within`: the one entry at a private
//! path taken as ADR-0063 decision 2 has Remove take the key path -- one
//! unlink, or one removal of an empty directory; nothing there is nothing
//! to take; a directory that holds anything is left and said; any other
//! failure is an error with the entry still there. With it
//! `persist::remove_private_within`'s absence, synced like its removal.

#![allow(clippy::expect_used, clippy::panic)]
#![cfg(target_os = "linux")]

use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};

use interweave_profile_config::persist::{
    EntryRemoval, remove_private_entry_within, remove_private_within,
};
use interweave_profile_config::{PersistError, TrustBoundary};

/// A boundary at `app/` and an owner-only `app/keys/` under it, the
/// layout of a key directory beneath the state root.
fn keys() -> (tempfile::TempDir, TrustBoundary, PathBuf) {
    let root = tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()
        .expect("tempdir");
    let app = root.path().join("app");
    let keys = app.join("keys");
    for dir in [&app, &keys] {
        std::fs::create_dir(dir).expect("mkdir");
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700)).expect("chmod");
    }
    let boundary = TrustBoundary::new(&app).expect("a boundary");
    (root, boundary, keys)
}

fn present(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok()
}

#[test]
fn a_file_is_unlinked() {
    let (_root, boundary, keys) = keys();
    let entry = keys.join("id.key");
    std::fs::write(&entry, b"key").expect("write");
    assert_eq!(
        remove_private_entry_within(&entry, &boundary).expect("removed"),
        EntryRemoval::Removed
    );
    assert!(!present(&entry));
}

#[test]
fn an_empty_directory_is_removed() {
    let (_root, boundary, keys) = keys();
    let entry = keys.join("id.key");
    std::fs::create_dir(&entry).expect("mkdir");
    assert_eq!(
        remove_private_entry_within(&entry, &boundary).expect("removed"),
        EntryRemoval::Removed
    );
    assert!(!present(&entry));
}

/// Left with what it holds, answered as left, and not an error; the
/// same directory emptied is then removed (the control that the answer
/// came from its contents).
#[test]
fn a_directory_that_holds_anything_is_left_and_said() {
    let (_root, boundary, keys) = keys();
    let entry = keys.join("id.key");
    std::fs::create_dir(&entry).expect("mkdir");
    let inside = entry.join("not-ours");
    std::fs::write(&inside, b"x").expect("write");
    assert_eq!(
        remove_private_entry_within(&entry, &boundary).expect("left, not an error"),
        EntryRemoval::NonEmptyDirectoryLeft
    );
    assert_eq!(std::fs::read(&inside).expect("still there"), b"x");

    std::fs::remove_file(&inside).expect("empty it");
    assert_eq!(
        remove_private_entry_within(&entry, &boundary).expect("removed"),
        EntryRemoval::Removed
    );
    assert!(!present(&entry));
}

/// A link is a non-directory entry: unlinked, and the directory it names,
/// which holds something, untouched.
#[test]
fn a_link_is_unlinked_and_what_it_names_is_untouched() {
    let (root, boundary, keys) = keys();
    let target = root.path().join("elsewhere");
    std::fs::create_dir(&target).expect("mkdir");
    std::fs::write(target.join("file"), b"x").expect("write");
    let entry = keys.join("id.key");
    std::os::unix::fs::symlink(&target, &entry).expect("link");
    assert_eq!(
        remove_private_entry_within(&entry, &boundary).expect("removed"),
        EntryRemoval::Removed
    );
    assert!(!present(&entry));
    assert_eq!(std::fs::read(target.join("file")).expect("untouched"), b"x");
}

#[test]
fn nothing_there_is_absent() {
    let (_root, boundary, keys) = keys();
    assert_eq!(
        remove_private_entry_within(&keys.join("id.key"), &boundary).expect("absent"),
        EntryRemoval::Absent
    );
    assert_eq!(
        remove_private_entry_within(&keys.join("gone").join("id.key"), &boundary)
            .expect("no directory is absent too"),
        EntryRemoval::Absent
    );
}

/// In a directory this user may not write, a file and an empty directory
/// are each an error with the entry still there; the same entries once
/// the directory is writable again are removed (the control that the
/// refusal was the mode's).
#[test]
fn an_entry_this_user_may_not_remove_is_an_error_and_stays() {
    let (_root, boundary, keys) = keys();
    let file = keys.join("file.key");
    let dir = keys.join("dir.key");
    std::fs::write(&file, b"key").expect("write");
    std::fs::create_dir(&dir).expect("mkdir");
    std::fs::set_permissions(&keys, std::fs::Permissions::from_mode(0o500)).expect("chmod");
    for entry in [&file, &dir] {
        let refused = remove_private_entry_within(entry, &boundary);
        assert!(
            matches!(
                &refused,
                Err(PersistError::Io(e)) if e.kind() == std::io::ErrorKind::PermissionDenied
            ),
            "{entry:?}: {refused:?}"
        );
        assert!(present(entry), "{entry:?} still there");
    }

    std::fs::set_permissions(&keys, std::fs::Permissions::from_mode(0o700)).expect("chmod");
    for entry in [&file, &dir] {
        assert_eq!(
            remove_private_entry_within(entry, &boundary).expect("removed"),
            EntryRemoval::Removed
        );
        assert!(!present(entry));
    }
}

/// A removal whose directory cannot be synced afterwards is `Unsynced`,
/// with the entry gone: the error says whether the absence survives a
/// crash, not that the removal failed. A `0300` directory can be written
/// and searched but not opened, which is what the sync needs; the
/// precondition is asserted rather than skipped, so a run where it does
/// not hold (as root) fails instead of passing vacuously.
#[test]
fn a_removal_whose_directory_cannot_be_synced_says_so() {
    let (_root, boundary, keys) = keys();
    let entry = keys.join("id.key");
    std::fs::write(&entry, b"key").expect("write");
    std::fs::set_permissions(&keys, std::fs::Permissions::from_mode(0o300)).expect("chmod");
    assert!(
        std::fs::File::open(&keys).is_err(),
        "precondition: a 0300 directory cannot be opened by this user"
    );
    let refused = remove_private_entry_within(&entry, &boundary);
    std::fs::set_permissions(&keys, std::fs::Permissions::from_mode(0o700)).expect("chmod back");
    assert!(
        matches!(refused, Err(PersistError::Unsynced(_))),
        "{refused:?}"
    );
    assert!(!present(&entry), "the entry is gone");
}

/// Make `dir` 0300 -- written and searched, never opened, so its sync
/// fails -- run `f`, and put 0700 back before anything is asserted. The
/// precondition is asserted, so a run as root fails rather than passing.
fn with_unsyncable<T>(dir: &Path, f: impl FnOnce() -> T) -> T {
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o300)).expect("chmod");
    let opened = std::fs::File::open(dir).is_ok();
    let out = f();
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700)).expect("chmod back");
    assert!(
        !opened,
        "precondition: a 0300 directory cannot be opened by this user"
    );
    out
}

/// A Remove asked again after an `Unsynced` must not answer `Absent` while
/// the earlier unlink's absence is still unsynced: an absent entry in a
/// directory that exists is synced as a removal is, so the second ask is
/// `Unsynced` too, and `Absent` once the directory can be synced (the
/// control that the answer came from the sync, not from the absence).
#[test]
fn an_absence_is_answered_only_once_its_directory_is_synced() {
    let (_root, boundary, keys) = keys();
    let entry = keys.join("id.key");
    std::fs::write(&entry, b"key").expect("write");
    let (first, again) = with_unsyncable(&keys, || {
        (
            remove_private_entry_within(&entry, &boundary),
            remove_private_entry_within(&entry, &boundary),
        )
    });
    assert!(matches!(first, Err(PersistError::Unsynced(_))), "{first:?}");
    assert!(!present(&entry), "the entry is gone");
    assert!(
        matches!(again, Err(PersistError::Unsynced(_))),
        "an absence whose directory cannot be synced is not answered Absent: {again:?}"
    );
    assert_eq!(
        remove_private_entry_within(&entry, &boundary).expect("synced now"),
        EntryRemoval::Absent
    );
}

/// The same for `remove_private_within`, the file-only removal the stores'
/// keys and the availability overlay take: its `Ok(false)` comes after
/// the directory is synced, with the same control.
#[test]
fn a_file_removals_absence_is_answered_only_once_its_directory_is_synced() {
    let (_root, boundary, keys) = keys();
    let entry = keys.join("store.key");
    std::fs::write(&entry, b"key").expect("write");
    let (first, again) = with_unsyncable(&keys, || {
        (
            remove_private_within(&entry, &boundary),
            remove_private_within(&entry, &boundary),
        )
    });
    assert!(matches!(first, Err(PersistError::Unsynced(_))), "{first:?}");
    assert!(!present(&entry), "the file is gone");
    assert!(
        matches!(again, Err(PersistError::Unsynced(_))),
        "an absence whose directory cannot be synced is not Ok(false): {again:?}"
    );
    assert!(!remove_private_within(&entry, &boundary).expect("synced now"));
}
