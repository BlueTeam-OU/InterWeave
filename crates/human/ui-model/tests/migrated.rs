// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The migration notice as a model holds it
//! (design/2026-11-19-stage22-migration-notice.md §3 to §5): told by the
//! root, the banner and the dialog's lines follow it, and OK is offered
//! only while the banner is wanted.

use interweave_human_ui_model::{
    Intent, MigratedCounts, MigratedLine, MigratedNotice, UiModel, UiText,
};

fn counts() -> MigratedCounts {
    MigratedCounts {
        not_sent: 1,
        kept: 4,
        ..MigratedCounts::default()
    }
}

/// A fresh model wants no banner and offers no OK; told a shown notice,
/// it wants the banner, gives its lines and offers OK; told it was
/// acknowledged, none of the three. Mutation: `offers` answering true for
/// `AcknowledgeMigrated` fails the first and last.
#[test]
fn ok_is_offered_only_while_the_banner_is_wanted() {
    let mut model = UiModel::new();
    assert!(!model.migrated_banner());
    assert!(!model.offers(&Intent::AcknowledgeMigrated));
    assert!(model.migrated_lines().is_empty());

    model.migrated_notice(MigratedNotice::Absent.found(Some(counts())));
    assert!(model.migrated_banner());
    assert!(model.offers(&Intent::AcknowledgeMigrated));
    assert_eq!(
        model.migrated_lines(),
        [
            MigratedLine {
                text: UiText::MigratedNotSentOne,
                n: 1
            },
            MigratedLine {
                text: UiText::MigratedKept,
                n: 4
            },
        ]
    );

    model.migrated_notice(model.migrated().acknowledged());
    assert!(!model.migrated_banner());
    assert!(!model.offers(&Intent::AcknowledgeMigrated));
    assert!(model.migrated_lines().is_empty());
}
