// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The numbers a view keeps a seen-mark against.
//!
//! A view outlives the models it draws: Android makes a fresh `UiModel`
//! at each change of the service's running state and keeps others set
//! aside, all under the one view. A view carries a request out -- a focus
//! request, an outcome, a snackbar to announce -- when its number is above
//! the last it carried out, so the numbers of every model come from one
//! sequence. Counted per model from one, a fresh model's first request had
//! the number the model before it last asked by, and the view dropped it
//! (j378: Your identities opened after a service restart kept focus on the
//! menu item). The model-level test is `ui-model`'s `tests/peers.rs`
//! `a_fresh_models_marks_are_above_the_model_before_its`, the view's
//! `a_fresh_models_first_focus_request_is_carried_out`: each fails when
//! Peers' or Identities' `ask_focus` counter goes back to per model, and
//! only that counter. The view's rule of keeping the highest mark seen is
//! held by the kept-model tests its comments name, in `ui-slint`.

use std::sync::atomic::{AtomicU64, Ordering};

/// The last mark handed out. Zero is no mark: a view's seen-mark starts
/// there, and a model that never asked holds it.
static LAST: AtomicU64 = AtomicU64::new(0);

/// A mark above every mark handed out before it, in any model of this
/// process. Marks are compared within one process, so a counter that
/// restarts with the process is enough.
pub(crate) fn next_mark() -> u64 {
    LAST.fetch_add(1, Ordering::Relaxed) + 1
}

#[cfg(test)]
mod tests {
    use super::next_mark;

    #[test]
    fn marks_rise_in_each_thread_and_are_handed_out_once() {
        let threads: Vec<_> = (0..4)
            .map(|_| std::thread::spawn(|| (0..200).map(|_| next_mark()).collect::<Vec<_>>()))
            .collect();
        let mut all = Vec::new();
        for t in threads {
            let marks = t.join().expect("a thread");
            assert!(marks.windows(2).all(|w| w[0] < w[1]), "rising in a thread");
            assert_ne!(marks[0], 0, "zero is no mark");
            all.extend(marks);
        }
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), 800, "no mark handed out twice");
    }
}
