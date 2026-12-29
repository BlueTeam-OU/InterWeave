// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//
// What every test binary of this crate shares.
#![allow(dead_code, clippy::expect_used, clippy::panic)]

use std::path::Path;

/// A temporary directory made owner-only AT CREATION, whatever the umask.
///
/// `tempfile` creates with the process umask, so under umask 002 with a
/// shared primary group a bare `tempfile::tempdir()` is group-writable,
/// and the store's ancestor rule (ADR-0028 A 2026-10-08) refuses it: the
/// test fails at its setup, not at what it tests. Under umask 022 a bare
/// tempdir is 0755, which the rule accepts, so nothing else would notice
/// the mode going missing: the helper checks its own result, and every
/// test that uses it fails if it is not 0700.
pub(crate) fn private_tempdir() -> tempfile::TempDir {
    private_tempdir_in(std::env::temp_dir())
}

/// [`private_tempdir`] under `dir`.
pub(crate) fn private_tempdir_in(dir: impl AsRef<Path>) -> tempfile::TempDir {
    let mut builder = tempfile::Builder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        builder.permissions(std::fs::Permissions::from_mode(0o700));
    }
    let temp = builder.tempdir_in(dir).expect("tempdir");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let mode = std::fs::metadata(temp.path())
            .expect("stat")
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o700, "a private tempdir is owner-only");
    }
    temp
}

/// Run `body` on a thread of its own, on a runtime of its own, and wait
/// up to `deadline` for its value: a body that waits for a daemon that
/// never answers fails the test with `what` instead of hanging the suite.
///
/// The worker is joined before its value is returned, so its runtime, the
/// tasks still on it, the stores the body opened and the thread's own
/// locals are gone before the test can end. Returning on the value alone
/// let the last test of a binary return while its worker still dropped
/// them, and the binary's exit freed under them: `double free or
/// corruption` after a pass (#975, CI run 51884993393). A body that
/// panics is the test's panic, with its own words.
/// `the_worker_has_ended_when_its_value_is_returned` and
/// `a_body_that_panics_fails_the_test_with_its_own_words` in
/// `cleaning.rs` are the tests.
pub(crate) fn on_own_runtime<T, F>(
    deadline: std::time::Duration,
    what: &str,
    body: impl FnOnce() -> F + Send + 'static,
) -> T
where
    T: Send + 'static,
    F: std::future::Future<Output = T>,
{
    let (done, ended) = std::sync::mpsc::channel();
    let worker = std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("a runtime");
        let _ = done.send(runtime.block_on(body()));
    });
    match ended.recv_timeout(deadline) {
        Ok(value) => {
            worker.join().expect("the worker ends once it has sent");
            value
        }
        Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => std::panic::resume_unwind(
            worker
                .join()
                .expect_err("a worker that sent nothing panicked"),
        ),
        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
            panic!("{what}: not within {deadline:?}")
        }
    }
}
