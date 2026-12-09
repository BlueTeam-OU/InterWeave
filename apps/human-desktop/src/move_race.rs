// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! TEST/DEBUG BUILDS ONLY: Move's race hook on the desktop
//! (design/2026-11-04-identities.md section 11, F33, and acceptance 18).
//! Each pump tells the facade thread where the front's Move dialog stands
//! -- its picker opened, its confirmation shown -- once per dialog and
//! stage, and the race `INTERWEAVE_TEST_MOVE_RACE` names acts there, once
//! in the process, through the store's own calls (app-core's
//! `FacadeSide::race_move`), saying on standard error what it did, or
//! that it wrote nothing and why:
//!
//! ```text
//! cargo build -p interweave-human-desktop --features test-hooks
//! INTERWEAVE_TEST_MOVE_RACE=delete-chosen human-desktop ...
//! human-desktop: test-hooks: move race delete-chosen: deleted the chosen contact
//! ```
//!
//! Compiled under this app's `test-hooks` feature, off by default, as
//! `src/refuse_writes.rs` is, and under `cfg(test)` for its unit tests, so
//! the binary a workspace test run builds carries none of it;
//! `tools/checks/check_shipped_test_hooks.sh` fails a shipped build whose
//! graph turns it on.

use interweave_human_app_core::test_hooks::MoveMoment;
use interweave_human_ui_model::UiModel;

/// Where `model`'s Move dialog stands, when it stands somewhere `seen`
/// was not told yet: each dialog's picker and its confirmation are told
/// once (`each_stage_of_a_dialog_is_told_once`).
pub(crate) fn moment_to_send(
    model: &UiModel,
    seen: &mut Option<(u64, bool)>,
) -> Option<MoveMoment> {
    let dialog = model.move_dialog()?;
    let key = MoveMoment::key(dialog);
    if *seen == Some(key) {
        return None;
    }
    *seen = Some(key);
    Some(MoveMoment::of(dialog))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::panic)]

    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use i_slint_backend_testing::ElementHandle;
    use interweave_human_app_core::test_hooks::{MoveRace, StoreFaults};
    use interweave_human_app_core::{FacadeSide, Opener};
    use interweave_human_store::{AcceptedCard, HumanStore, StoreOptions};
    use interweave_human_transport_client::{ClientConfig, TransportClient};
    use interweave_human_ui_model::{
        ContactView, MoveInput, RouteView, RuntimeHost, UiText, fill, isolated, placeholder_en,
        short_peer,
    };
    use interweave_human_ui_slint::View;
    use interweave_local_client_fake::{FakeConfig, FakeEndpoint, FakeNetwork};
    use interweave_profile_identity::ProfileIdentity;
    use interweave_test_support::endpoint_keys::endpoint_id;
    use interweave_transport_api::{EndpointId, TransportIdentity};
    use slint::ComponentHandle as _;

    use super::*;
    use crate::app::{App, SlintSurface};
    use crate::facade_thread::FacadeThread;

    fn human() -> EndpointId {
        endpoint_id("human")
    }

    fn peer() -> TransportIdentity {
        ProfileIdentity::generate()
            .transport_identity()
            .expect("peer")
    }

    fn contact(id: &str, peers: &[&TransportIdentity]) -> ContactView {
        ContactView {
            contact_id: id.to_owned(),
            name: id.to_owned(),
            name_from_card: true,
            name_at: None,
            photo_from_card: None,
            photo_at: None,
            photo: None,
            routes: peers
                .iter()
                .map(|p| RouteView {
                    peer: (*p).clone(),
                    endpoint: human(),
                    fingerprint: None,
                })
                .collect(),
        }
    }

    /// Each dialog's picker and confirmation are told once, and a dialog
    /// opened again is told again; no dialog, nothing. Mutation: `seen`
    /// not consulted -- every pump tells the picker again.
    #[test]
    fn each_stage_of_a_dialog_is_told_once() {
        let (p, q) = (peer(), peer());
        let mut model = UiModel::new();
        model.contacts_listed(vec![contact("Ada", &[&p]), contact("Bea", &[&q])]);
        let mut seen = None;
        assert_eq!(moment_to_send(&model, &mut seen), None, "no dialog");
        let _ = model.move_input(MoveInput::Open {
            source: "Ada".to_owned(),
            peer: p.clone(),
            endpoint: human(),
        });
        let id = model.move_dialog().expect("shown").id;
        assert!(matches!(
            moment_to_send(&model, &mut seen),
            Some(MoveMoment::PickerOpened { listed, .. }) if listed == ["Bea"]
        ));
        assert_eq!(moment_to_send(&model, &mut seen), None, "once");
        let _ = model.move_input(MoveInput::Choose { dialog: id, row: 0 });
        assert!(matches!(
            moment_to_send(&model, &mut seen),
            Some(MoveMoment::ConfirmationShown { chosen, last: true, .. }) if chosen == "Bea"
        ));
        assert_eq!(moment_to_send(&model, &mut seen), None, "once");
        let _ = model.move_input(MoveInput::Cancel { dialog: id });
        let _ = model.move_input(MoveInput::Open {
            source: "Ada".to_owned(),
            peer: p,
            endpoint: human(),
        });
        assert!(
            matches!(
                moment_to_send(&model, &mut seen),
                Some(MoveMoment::PickerOpened { .. })
            ),
            "a new dialog, told again"
        );
    }

    struct NoLinks;

    impl Opener for NoLinks {
        fn open(&mut self, _destination: &str) {
            panic!("no link is activated in these tests");
        }

        fn ask_network_access(&mut self) {
            panic!("not reported by the desktop root");
        }

        fn authenticate(&mut self) {
            panic!("not reported by the desktop root");
        }
    }

    type Desktop = App<SlintSurface, NoLinks>;

    fn turn(app: &mut Desktop) {
        for _ in 0..2 {
            slint::platform::update_timers_and_animations();
            let _ =
                i_slint_backend_testing::ElementQuery::from_root(app.side().surface().0.window())
                    .find_first();
        }
        app.pump();
    }

    fn until(app: &mut Desktop, what: &str, done: impl Fn(&Desktop) -> bool) {
        let end = Instant::now() + Duration::from_secs(60);
        while !done(app) {
            assert!(Instant::now() < end, "waited for {what}");
            turn(app);
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn press(app: &mut Desktop, label: &str) {
        let found: Vec<ElementHandle> =
            ElementHandle::find_by_accessible_label(app.side().surface().0.window(), label)
                .filter(|e| {
                    e.id()
                        .is_none_or(|id| !id.ends_with("announce-a") && !id.ends_with("announce-b"))
                })
                .collect();
        let Some(first) = found.first() else {
            panic!("a control labelled {label:?}");
        };
        first.invoke_accessible_default_action();
        turn(app);
    }

    fn text(t: UiText) -> &'static str {
        placeholder_en::text(t)
    }

    fn spoken(name: &str) -> String {
        interweave_human_ui_model::cluster::spoken(&isolated(name), text(UiText::ReplacedCharacter))
            .into_owned()
    }

    /// Identities acceptance 18 through the real facade thread and store,
    /// the race laid through the facade's faults: with Ada's route's
    /// picker listing Bea alone, the hook deletes Bea as the picker
    /// opens; Bea stays listed, and Move to her moves nothing and says
    /// `MoveRouteNotMoved`, Ada keeping her route. Mutation: the pump not
    /// telling the facade the picker opened (Bea is then not deleted, and
    /// the Move moves the route).
    #[test]
    fn a_contact_deleted_while_the_picker_shows_stays_listed_and_move_says_not_moved() {
        // The confirmation's moment, which the laid race does not take,
        // falls through to the race the environment names
        // (`FacadeSide::race_move`): this test assumes none.
        assert!(
            std::env::var_os(interweave_human_app_core::test_hooks::MOVE_RACE_VARIABLE).is_none(),
            "INTERWEAVE_TEST_MOVE_RACE is set: this test lays its own race and assumes no \
             other, since a moment it does not take reads the environment's; unset it to run it"
        );
        let (a, _b) = FakeNetwork::pair(
            FakeConfig {
                peer: peer(),
                endpoints: vec![FakeEndpoint::open(human(), false)],
                default_endpoint: Some(human()),
                queue_bound: 16,
            },
            FakeConfig {
                peer: peer(),
                endpoints: vec![FakeEndpoint::open(human(), false)],
                default_endpoint: Some(human()),
                queue_bound: 16,
            },
        );
        // The store refuses a directory others can read.
        let dir = {
            use std::os::unix::fs::PermissionsExt as _;
            tempfile::Builder::new()
                .permissions(std::fs::Permissions::from_mode(0o700))
                .tempdir()
                .expect("a directory")
        };
        let path = dir.path().join("human.sqlite3");
        let mut store = HumanStore::open(&path, &human(), StoreOptions::default()).expect("store");
        let (p, q) = (peer(), peer());
        for (name, at) in [("Ada", &p), ("Bea", &q)] {
            store
                .accept_card(
                    &AcceptedCard {
                        peer: at,
                        endpoint: &human(),
                        name,
                        surname: None,
                        identity_key: [9; 32],
                        photo: None,
                    },
                    1,
                )
                .expect("accepted");
        }
        let watch = store.handle_speaking_as(human());
        let laid = Arc::new(StoreFaults::default());
        laid.set_move_race(MoveRace::DeleteOnlyTarget);
        i_slint_backend_testing::init_no_event_loop();
        let view = View::new(RuntimeHost::Daemon).expect("a window");
        view.window()
            .window()
            .set_size(slint::LogicalSize::new(1000.0, 700.0));
        view.window().show().expect("shown");
        let thread = FacadeThread::spawn(
            move || {
                let client = TransportClient::new(
                    a.clone(),
                    a,
                    store,
                    ClientConfig {
                        client_kind: "human-client".to_owned(),
                        endpoints: vec![human()],
                        channels: vec![],
                        max_payload_bytes: 49_152,
                    },
                    Box::new(|| 1_786_600_000_000),
                    0,
                )
                .expect("facade");
                Ok(FacadeSide::new(client, || 1_786_600_000_000).with_store_faults(laid))
            },
            || Ok(true),
            Arc::new(|| {}),
            |_| {},
        )
        .expect("the facade thread");
        let mut app = App::new(SlintSurface(view), NoLinks, thread).with_log(|_| {});
        until(&mut app, "the contacts", |app| {
            app.side().model().contacts().len() == 2
        });
        press(&mut app, text(UiText::AppOptions));
        press(&mut app, text(UiText::ContactsTitle));
        until(&mut app, "the list", |app| {
            ElementHandle::find_by_accessible_label(app.side().surface().0.window(), &spoken("Ada"))
                .next()
                .is_some()
        });
        press(&mut app, &spoken("Ada"));
        let menu = fill(
            text(UiText::RouteMenu),
            &[(
                "routetitle",
                &fill(
                    text(UiText::DirectTitle),
                    &[
                        ("peer", &short_peer(p.as_str())),
                        ("route", human().as_str()),
                    ],
                ),
            )],
        );
        until(&mut app, "Ada's page", |app| {
            ElementHandle::find_by_accessible_label(app.side().surface().0.window(), &menu)
                .next()
                .is_some()
        });
        press(&mut app, &menu);
        press(&mut app, text(UiText::MoveRoute));
        until(&mut app, "Bea deleted under the picker", |app| {
            app.side().model().contacts().len() == 1
        });
        let dialog = app
            .side()
            .model()
            .move_dialog()
            .expect("the picker")
            .clone();
        assert_eq!(dialog.rows.len(), 1, "Bea stays listed");
        press(&mut app, &spoken("Bea"));
        until(&mut app, "the confirmation", |app| {
            app.side()
                .model()
                .move_dialog()
                .is_some_and(|d| d.confirmation.is_some())
        });
        press(&mut app, text(UiText::Move));
        until(&mut app, "not moved", |app| {
            app.side().model().snackbar().is_some_and(|s| {
                s.confirms == interweave_human_ui_model::Confirmation::RouteNotMoved
            })
        });
        assert_eq!(app.side().model().move_dialog(), None);
        let routes = watch.contacts().expect("read");
        assert_eq!(routes.len(), 1, "Ada alone");
        assert_eq!(routes[0].routes.len(), 1, "her route not moved");
        assert!(app.close(Duration::from_secs(5)));
    }
}
