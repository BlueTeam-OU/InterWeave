// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! Peers by address (`design/2026-10-22-add-a-peer.md`, ADR-0062) through
//! the model's public surface: what each input asks of the runtime, and
//! what each answer leaves on show. Isolation only: the runtime's
//! answers are given here as the facade would hand them over.

#![allow(clippy::expect_used, clippy::panic)]

use interweave_human_client_api::{
    AddressAnswer, AddressChangeFailure, AddressList, AddressOrigin, AddressOutcome,
    AddressProblem, AddressRefused, LineAdded, PeerAddress, TrustList, TrustProblem, TrustRow,
    TrustSetFailure,
};
use interweave_human_ui_model::{
    AddNote, AddResult, Barred, BlockHeld, BlockProblem, BlockState, BlockView, CODE_LINES, Intent,
    LineSelection, ListProblem, PeersFocus, PeersInput, PeersSnack, Refusal, RowReadBack, RowState,
    ScanControl, ScanVerdict, SnackHold, TYPED_LINES, TrustChange, TrustLine, UiModel,
};
use interweave_profile_identity::ProfileIdentity;
use interweave_test_support::endpoint_keys::endpoint_id;
use interweave_transport_api::TransportIdentity;

fn peer() -> TransportIdentity {
    ProfileIdentity::generate()
        .transport_identity()
        .expect("a peer")
}

fn at(p: &TransportIdentity) -> String {
    format!("/ip4/192.168.1.20/tcp/4001/p2p/{}", p.as_str())
}

fn added(p: &TransportIdentity) -> PeerAddress {
    PeerAddress {
        address: at(p),
        peer: Some(p.clone()),
        origin: AddressOrigin::AddedHere,
        dialled: true,
    }
}

fn list(rows: &[PeerAddress]) -> AddressList {
    AddressList {
        addresses: rows.to_vec(),
    }
}

fn input(m: &mut UiModel, i: PeersInput) -> Vec<Intent> {
    m.peers_input(i)
}

/// A model with the trust list and the address list read.
fn opened(me: &TransportIdentity, trusted: &[TransportIdentity], rows: &[PeerAddress]) -> UiModel {
    let mut m = UiModel::new();
    let asked = input(&mut m, PeersInput::Opened);
    assert_eq!(asked, vec![Intent::ReadTrust, Intent::ReadAddresses]);
    m.trust_settings_mut().read(Ok(TrustList {
        local_peer: Some(me.clone()),
        allowed: trusted.iter().cloned().map(TrustRow::added_here).collect(),
    }));
    m.addresses_read(Ok(list(rows)));
    m
}

/// The facade's answer shape, `Ok` by construction here.
#[allow(clippy::unnecessary_wraps)]
fn answer(
    outcome: AddressOutcome,
    rows: &[PeerAddress],
) -> Result<AddressAnswer, AddressChangeFailure> {
    Ok(AddressAnswer {
        outcome,
        list: Ok(list(rows)),
    })
}

fn focus(m: &UiModel) -> Option<PeersFocus> {
    m.peers().focus().0
}

/// Where the last row's own change sends focus from its place (section
/// 5.2): a removal's answer asks no focus outright.
fn landed(m: &UiModel) -> Option<PeersFocus> {
    m.peers().read_back().0.map(|back| back.focus)
}

/// ADR-0062 decision 8: the notice keys on two facts, the address list
/// empty and the trust set empty, each read; either gaining an entry
/// hides it, and an unread or unreadable list claims nothing.
#[test]
fn the_no_reach_notice_shows_on_two_empty_lists_and_nothing_else() {
    let (me, them) = (peer(), peer());
    let mut m = UiModel::new();
    assert!(!m.no_reach(), "nothing read: no claim");

    let m2 = opened(&me, &[], &[]);
    assert!(m2.no_reach(), "both read and empty");
    assert!(
        !opened(&me, std::slice::from_ref(&them), &[]).no_reach(),
        "a trusted peer, no address"
    );
    assert!(
        !opened(&me, &[], &[added(&them)]).no_reach(),
        "an address, no trust"
    );

    let _ = input(&mut m, PeersInput::Opened);
    m.trust_settings_mut().read(Ok(TrustList {
        local_peer: Some(me),
        allowed: Vec::new(),
    }));
    m.addresses_read(Err(AddressProblem::Unavailable));
    assert!(!m.no_reach(), "an unreadable list is unknown, not empty");
    assert_eq!(m.peers().list_problem(), Some(ListProblem::Unavailable));
}

/// A list a change may have altered since it was read is no fact for
/// the notice, though its rows stay on show as last read: a lost add
/// whose read back fails, and a Trust made whose list could not be
/// read again, each leave it hidden until a read succeeds.
#[test]
fn the_no_reach_notice_claims_nothing_on_a_list_a_change_may_have_altered() {
    let (me, them) = (peer(), peer());

    let mut m = opened(&me, &[], &[]);
    let _ = input(&mut m, PeersInput::OpenAdd);
    let _ = input(&mut m, PeersInput::FieldChanged(at(&them)));
    let _ = input(&mut m, PeersInput::Add);
    m.addresses_added(
        &[at(&them)],
        Err(AddressChangeFailure::Unconfirmed(
            AddressProblem::Unavailable,
        )),
    );
    assert!(!m.no_reach(), "the add may have been made");
    assert_eq!(m.peers_turn(), Some(Intent::ReadAddresses));
    m.addresses_read(Err(AddressProblem::Unavailable));
    assert!(!m.no_reach(), "its read back failed: still unknown");
    m.addresses_read(Ok(list(&[])));
    assert!(m.no_reach(), "a read that succeeds is the fact again");

    let mut t = opened(&me, &[], &[]);
    t.trust_settings_mut().set(
        TrustChange {
            peer: them.clone(),
            allowed: true,
        },
        Err(TrustSetFailure::MadeNotReadBack(TrustProblem::Unavailable)),
    );
    assert!(!t.no_reach(), "trust made, its list not read back");
    assert_eq!(
        t.trust_settings_mut().take_reread(),
        Some(Intent::ReadTrust)
    );
    t.trust_settings_mut().read(Err(TrustProblem::Unavailable));
    assert!(!t.no_reach(), "the read again failed: still unknown");
    t.trust_settings_mut().read(Ok(TrustList {
        local_peer: Some(me),
        allowed: vec![TrustRow::added_here(them)],
    }));
    assert!(!t.no_reach(), "read: a trusted peer");
}

/// A typed line, trimmed, is one add; its untrusted peer gets a block;
/// Trust on the block is the confirmed change, and once trust lists the
/// peer the page closes with the trusted snackbar, focus on its opener.
#[test]
fn a_typed_address_is_added_then_its_peer_trusted_from_its_block() {
    let (me, them) = (peer(), peer());
    let mut m = opened(&me, &[], &[]);
    assert!(input(&mut m, PeersInput::OpenAdd).is_empty());
    assert_eq!(focus(&m), Some(PeersFocus::Field { select: None }));
    let _ = input(
        &mut m,
        PeersInput::FieldChanged(format!(" \t{}  \r\n\r\n", at(&them))),
    );
    assert_eq!(
        input(&mut m, PeersInput::Add),
        vec![Intent::AddAddresses(vec![at(&them)])]
    );
    assert!(
        input(&mut m, PeersInput::Add).is_empty(),
        "one add at a time"
    );

    m.addresses_added(
        &[at(&them)],
        answer(
            AddressOutcome::Added {
                peer: Some(them.clone()),
            },
            &[added(&them)],
        ),
    );
    assert_eq!(
        m.peers().add_result(),
        Some(&AddResult::Added {
            lines: 1,
            peers: vec![them.clone()]
        })
    );
    assert_eq!(m.peers().field(), "", "the added line leaves the field");
    assert_eq!(focus(&m), Some(PeersFocus::Block(them.clone())));
    assert_eq!(
        m.peers().rows(m.trust_settings())[0].state,
        RowState::NeedsTrust,
        "an address grants no trust"
    );

    let change = TrustChange {
        peer: them.clone(),
        allowed: true,
    };
    assert_eq!(
        input(&mut m, PeersInput::Trust(them.clone())),
        vec![Intent::SetTrust(change.clone())]
    );
    assert_eq!(
        m.peers().blocks(m.trust_settings())[0].state,
        BlockState::Trusting
    );
    m.trust_settings_mut().set(
        change,
        Ok(TrustList {
            local_peer: Some(me),
            allowed: vec![TrustRow::added_here(them.clone())],
        }),
    );
    assert_eq!(m.peers_turn(), None);
    assert!(
        !m.peers().add_open(),
        "every block decided: the page closes"
    );
    assert_eq!(m.peers().snack().0, Some(&PeersSnack::PeerTrusted));
    assert_eq!(focus(&m), Some(PeersFocus::Opener));
    assert_eq!(
        m.peers().rows(m.trust_settings())[0].state,
        RowState::Trusted
    );
}

/// An empty field, and a field of more lines than one add carries, send
/// nothing: each says why, the long one selecting from the line past the
/// bound.
#[test]
fn an_empty_or_too_long_field_sends_nothing() {
    let me = peer();
    let mut m = opened(&me, &[], &[]);
    let _ = input(&mut m, PeersInput::OpenAdd);
    let _ = input(&mut m, PeersInput::FieldChanged(" \n\t\r\n".to_owned()));
    assert!(input(&mut m, PeersInput::Add).is_empty());
    assert_eq!(m.peers().add_page_note(), Some(&AddNote::AddressNeeded));
    let _ = input(&mut m, PeersInput::FieldChanged("x".to_owned()));
    assert_eq!(
        m.peers().add_page_note(),
        None,
        "goes once the field is not empty"
    );

    // As many typed lines as a code holds are one add; one more is
    // refused whole, never split into several adds.
    let full: Vec<String> = (0..TYPED_LINES).map(|_| at(&peer())).collect();
    let mut f = opened(&me, &[], &[]);
    let _ = input(&mut f, PeersInput::OpenAdd);
    let _ = input(&mut f, PeersInput::FieldChanged(full.join("\r\n")));
    assert_eq!(
        input(&mut f, PeersInput::Add),
        vec![Intent::AddAddresses(full)]
    );
    assert_eq!(
        TYPED_LINES, CODE_LINES,
        "a typed add holds what a code does"
    );
    let many: Vec<String> = (0..=TYPED_LINES).map(|_| at(&peer())).collect();
    let _ = input(&mut m, PeersInput::FieldChanged(many.join("\n")));
    assert!(input(&mut m, PeersInput::Add).is_empty());
    assert_eq!(
        m.peers().add_page_note(),
        Some(&AddNote::TooManyLines {
            lines: TYPED_LINES + 1
        })
    );
    assert_eq!(
        focus(&m),
        Some(PeersFocus::Field {
            select: Some(LineSelection::From(TYPED_LINES))
        })
    );
    assert!(!m.peers().busy(), "nothing was sent");
}

/// The client's two scan rules refuse before anything is sent, and any
/// one line refuses the code; a code that is no address list keeps the
/// viewfinder open; a scan with an address in the field is never taken.
#[test]
fn a_scan_is_taken_whole_or_refused_whole_before_it_is_sent() {
    let me = peer();
    let mut m = opened(&me, &[], &[]);
    let _ = input(&mut m, PeersInput::OpenAdd);

    let _ = input(&mut m, PeersInput::FieldChanged(at(&peer())));
    let _ = input(&mut m, PeersInput::ScanPressed(ScanControl::Camera));
    assert!(!m.peers().scan_open(), "an address in the field");
    assert_eq!(m.peers().add_page_note(), Some(&AddNote::ScanAfterField));
    let _ = input(&mut m, PeersInput::FieldChanged(String::new()));
    assert_eq!(m.peers().add_page_note(), None);
    let _ = input(&mut m, PeersInput::ScanPressed(ScanControl::Camera));
    assert!(m.peers().scan_open());

    let _ = input(&mut m, PeersInput::ScanPressed(ScanControl::Camera));
    assert_eq!(
        m.scanned("https://example.org"),
        (ScanVerdict::NotAddress, None)
    );
    assert!(m.peers().scan_open(), "the viewfinder stays open");

    let dns = format!("/dns4/peer.example.net/tcp/4001/p2p/{}", peer().as_str());
    let code = format!("{}\n{dns}", at(&peer()));
    let _ = input(&mut m, PeersInput::ScanPressed(ScanControl::Camera));
    assert_eq!(m.scanned(&code), (ScanVerdict::Taken, None));
    assert_eq!(
        m.peers().add_page_note(),
        Some(&AddNote::Refused {
            line: dns.clone(),
            why: Refusal::DnsFromScan
        })
    );
    assert_eq!(m.peers().field(), "", "a scan never enters the field");

    let long: Vec<String> = (0..=CODE_LINES).map(|_| at(&peer())).collect();
    let _ = input(&mut m, PeersInput::ScanPressed(ScanControl::Camera));
    assert_eq!(m.scanned(&long.join("\n")), (ScanVerdict::Taken, None));
    assert!(matches!(
        m.peers().add_page_note(),
        Some(AddNote::Refused {
            why: Refusal::TooMany,
            ..
        })
    ));

    let good = vec![at(&peer()), at(&peer())];
    let _ = input(&mut m, PeersInput::ScanPressed(ScanControl::Camera));
    assert_eq!(
        m.scanned(&good.join("\r\n")),
        (ScanVerdict::Taken, Some(Intent::AddAddresses(good)))
    );

    // The same DNS line typed is the person's own: sent.
    let mut typed = opened(&me, &[], &[]);
    let _ = input(&mut typed, PeersInput::OpenAdd);
    let _ = input(&mut typed, PeersInput::FieldChanged(dns.clone()));
    assert_eq!(
        input(&mut typed, PeersInput::Add),
        vec![Intent::AddAddresses(vec![dns])]
    );
}

/// The runtime's refusals are rendered by name, nothing stored; one of a
/// line selects that line -- the device at its bound names the first new
/// line past it -- and one of the whole add, the list off, selects
/// nothing, the caret at the end (§5.3); a removal's refusal answering an
/// add is a failure, never a reason: nothing was written. A superseded
/// add is decided on its read back
/// (`a_superseded_add_is_decided_on_its_list_read_back`).
#[test]
fn each_runtime_refusal_is_named_and_stores_nothing() {
    let me = peer();
    for (refused, expected) in [
        (AddressRefused::Grammar, Some(Refusal::Grammar)),
        (AddressRefused::SpecialUse, Some(Refusal::SpecialUse)),
        (AddressRefused::Bound, Some(Refusal::Limit)),
        (AddressRefused::ListOff, Some(Refusal::ListOff)),
        (AddressRefused::Configured, None),
    ] {
        let mut m = opened(&me, &[], &[]);
        let _ = input(&mut m, PeersInput::OpenAdd);
        let line = "/ip4/127.0.0.1/tcp/1/p2p/x".to_owned();
        let _ = input(&mut m, PeersInput::FieldChanged(line.clone()));
        let _ = input(&mut m, PeersInput::Add);
        m.addresses_added(
            std::slice::from_ref(&line),
            answer(AddressOutcome::Refused(refused), &[]),
        );
        match expected {
            Some(why) => {
                assert_eq!(
                    m.peers().add_page_note(),
                    Some(&AddNote::Refused {
                        line: line.clone(),
                        why
                    }),
                    "{refused:?}"
                );
                let select = if why.names_line() {
                    LineSelection::Line(line.clone())
                } else {
                    LineSelection::End
                };
                assert_eq!(
                    focus(&m),
                    Some(PeersFocus::Field {
                        select: Some(select)
                    }),
                    "{refused:?}"
                );
                assert_eq!(
                    why.names_line(),
                    !matches!(why, Refusal::ListOff),
                    "{refused:?}"
                );
            }
            None => assert_eq!(m.peers().add_page_note(), Some(&AddNote::Failed)),
        }
        assert_eq!(m.peers().add_result(), None);
        assert_eq!(m.peers().field(), line, "the field is kept");
    }
}

/// §5.7's outcomes for a failed add: not written, not permitted,
/// incompatible below 2.7, and a multi-line add a 2.7/2.8 runtime does
/// not take.
#[test]
fn a_failed_add_says_what_is_true() {
    let me = peer();
    let one = vec![at(&peer())];
    let two = vec![at(&peer()), at(&peer())];
    let cases = [
        (&one, AddressProblem::Internal, AddNote::Failed),
        (&one, AddressProblem::Unavailable, AddNote::Failed),
        (
            &one,
            AddressProblem::NotPermitted,
            AddNote::Barred(Barred::NotPermitted),
        ),
        (
            &one,
            AddressProblem::Incompatible,
            AddNote::Barred(Barred::Incompatible),
        ),
        (
            &two,
            AddressProblem::Incompatible,
            AddNote::SeveralIncompatible { lines: 2 },
        ),
    ];
    for (lines, problem, note) in cases {
        let mut m = opened(&me, &[], &[]);
        let _ = input(&mut m, PeersInput::OpenAdd);
        let _ = input(&mut m, PeersInput::FieldChanged(lines.join("\n")));
        let sent = input(&mut m, PeersInput::Add);
        assert_eq!(sent, vec![Intent::AddAddresses(lines.clone())]);
        m.addresses_added(lines, Err(AddressChangeFailure::NotMade(problem)));
        assert_eq!(m.peers().add_page_note(), Some(&note), "{problem:?}");
        let barred = matches!(note, AddNote::Barred(_));
        // Not permitted or incompatible: the line under Add; else Add,
        // to add again (§8).
        let want = if barred {
            PeersFocus::AddNote
        } else {
            PeersFocus::AddButton
        };
        assert_eq!(focus(&m), Some(want), "{problem:?}");
        assert_eq!(
            m.peers().list_problem().is_some(),
            barred,
            "only a barred change bars the list"
        );
        assert_eq!(m.peers_turn(), None, "nothing to read back");
    }
}

/// A lost answer reads the list back before anything is said: every line
/// listed is accepted as checked, any line missing is an add not made,
/// and a failed read is unknown.
#[test]
fn a_lost_add_answer_is_decided_on_the_list_read_back() {
    let (me, them) = (peer(), peer());
    let line = at(&them);
    let lost = || {
        Err(AddressChangeFailure::Unconfirmed(
            AddressProblem::Unavailable,
        ))
    };
    let start = || {
        let mut m = opened(&me, &[], &[]);
        let _ = input(&mut m, PeersInput::OpenAdd);
        let _ = input(&mut m, PeersInput::FieldChanged(line.clone()));
        let _ = input(&mut m, PeersInput::Add);
        m.addresses_added(std::slice::from_ref(&line), lost());
        assert_eq!(m.peers().add_page_note(), Some(&AddNote::Checking));
        assert_eq!(m.peers_turn(), Some(Intent::ReadAddresses));
        m
    };

    let mut listed = start();
    listed.addresses_read(Ok(list(&[added(&them)])));
    assert_eq!(
        listed.peers().add_result(),
        Some(&AddResult::Checked { lines: 1 })
    );
    assert_eq!(focus(&listed), Some(PeersFocus::Block(them.clone())));

    let mut missing = start();
    missing.addresses_read(Ok(list(&[])));
    assert_eq!(missing.peers().add_page_note(), Some(&AddNote::Failed));
    assert_eq!(missing.peers().field(), line, "the field is kept");

    // An add is all or none: a read back listing one of two lines shows
    // the other was there before and this add was not made.
    let other = peer();
    let two = vec![at(&other), line.clone()];
    let mut partly = opened(&me, &[], &[added(&other)]);
    let _ = input(&mut partly, PeersInput::OpenAdd);
    let _ = input(&mut partly, PeersInput::ScanPressed(ScanControl::Camera));
    // A scan's lines: one add, never in the field.
    let _ = input(&mut partly, PeersInput::Scanned(two.join("\n")));
    partly.addresses_added(&two, lost());
    let _ = partly.peers_turn();
    partly.addresses_read(Ok(list(&[added(&other)])));
    assert_eq!(partly.peers().add_page_note(), Some(&AddNote::Failed));
    assert_eq!(partly.peers().add_result(), None, "nothing shown as added");

    let mut unread = start();
    unread.addresses_read(Err(AddressProblem::Unavailable));
    assert_eq!(
        unread.peers().add_page_note(),
        Some(&AddNote::Unknown { lines: 1 })
    );
    assert_eq!(focus(&unread), Some(PeersFocus::AddButton));
}

/// Remove runs at once with Undo; Undo adds the address again; a row the
/// configuration turned off has no Undo; a configured row is never
/// removed.
#[test]
fn a_removal_offers_undo_unless_the_list_is_off() {
    let (me, a, b) = (peer(), peer(), peer());
    let mut m = opened(&me, std::slice::from_ref(&a), &[added(&a), added(&b)]);

    assert_eq!(
        input(&mut m, PeersInput::Remove(at(&a))),
        vec![Intent::RemoveAddress(at(&a))]
    );
    m.address_removed(&at(&a), answer(AddressOutcome::Removed, &[added(&b)]));
    assert_eq!(
        m.peers().snack().0,
        Some(&PeersSnack::Removed {
            address: at(&a),
            trusted: true,
            undo: true
        })
    );
    assert_eq!(
        landed(&m),
        Some(PeersFocus::Row(at(&b))),
        "the row shown before it: b, newest, is shown first"
    );

    assert_eq!(
        input(&mut m, PeersInput::Undo),
        vec![Intent::AddAddresses(vec![at(&a)])]
    );
    m.addresses_added(
        &[at(&a)],
        answer(
            AddressOutcome::Added {
                peer: Some(a.clone()),
            },
            &[added(&a), added(&b)],
        ),
    );
    assert_eq!(m.peers().snack().0, None);
    assert_eq!(focus(&m), Some(PeersFocus::Row(at(&a))));
    assert!(!m.peers().add_open(), "an Undo opens no add page");

    let off = PeerAddress {
        dialled: false,
        ..added(&b)
    };
    let mut m = opened(&me, &[], &[off]);
    let _ = input(&mut m, PeersInput::Remove(at(&b)));
    m.address_removed(&at(&b), answer(AddressOutcome::Removed, &[]));
    assert_eq!(
        m.peers().snack().0,
        Some(&PeersSnack::Removed {
            address: at(&b),
            trusted: false,
            undo: false
        })
    );
    assert!(input(&mut m, PeersInput::Undo).is_empty());
    assert_eq!(landed(&m), Some(PeersFocus::AddAddress), "no row left");

    let configured = PeerAddress {
        origin: AddressOrigin::Configured,
        ..added(&a)
    };
    let mut m = opened(&me, &[], &[configured]);
    assert!(input(&mut m, PeersInput::Remove(at(&a))).is_empty());
}

/// A row's Trust opens the trust step for its peer alone: the page is
/// open with one block, and step one -- the field and Add -- is not on
/// show, so nothing drawn is a control a press would not reach. Add an
/// address opens step one.
#[test]
fn a_rows_trust_opens_the_trust_step_without_step_one() {
    let (me, a) = (peer(), peer());
    let mut m = opened(&me, &[], &[added(&a)]);
    assert!(!m.peers().step_one_shown(), "no page");

    let _ = input(&mut m, PeersInput::TrustRow(at(&a)));
    assert!(m.peers().add_open());
    assert_eq!(m.peers().blocks(m.trust_settings()).len(), 1);
    assert!(!m.peers().step_one_shown(), "the trust step alone");

    let mut m = opened(&me, &[], &[]);
    let _ = input(&mut m, PeersInput::OpenAdd);
    assert!(m.peers().step_one_shown());
    let _ = input(&mut m, PeersInput::FieldChanged(at(&a)));
    let _ = input(&mut m, PeersInput::Add);
    m.addresses_added(
        &[at(&a)],
        answer(
            AddressOutcome::Added {
                peer: Some(a.clone()),
            },
            &[added(&a)],
        ),
    );
    assert!(!m.peers().step_one_shown(), "step one done: its result");
}

/// Focus after a removal walks the rows as Peers shows them -- added
/// newest first, then the configuration's -- never the runtime's order:
/// the next row shown, else the previous; and an Undo refused goes as
/// after the Remove it undid (§8).
#[test]
fn focus_after_a_removal_follows_the_rows_as_shown() {
    let (me, a, b, c, cfg) = (peer(), peer(), peer(), peer(), peer());
    let configured = PeerAddress {
        origin: AddressOrigin::Configured,
        ..added(&cfg)
    };
    // The runtime's order: the configuration's first, then A, B, C as
    // added. Shown: C, B, A, then the configured row.
    let rows = [configured.clone(), added(&a), added(&b), added(&c)];
    let mut m = opened(&me, &[], &rows);
    let shown: Vec<String> = m
        .peers()
        .rows(m.trust_settings())
        .into_iter()
        .map(|r| r.address)
        .collect();
    assert_eq!(shown, vec![at(&c), at(&b), at(&a), at(&cfg)]);

    let _ = input(&mut m, PeersInput::Remove(at(&b)));
    let after = [configured.clone(), added(&a), added(&c)];
    m.address_removed(&at(&b), answer(AddressOutcome::Removed, &after));
    assert_eq!(
        landed(&m),
        Some(PeersFocus::Row(at(&a))),
        "B's next row shown"
    );

    let _ = input(&mut m, PeersInput::Undo);
    m.addresses_added(
        &[at(&b)],
        answer(AddressOutcome::Refused(AddressRefused::Bound), &after),
    );
    assert_eq!(
        m.peers().snack().0,
        Some(&PeersSnack::UndoRefused(Refusal::Limit))
    );
    assert_eq!(
        focus(&m),
        Some(PeersFocus::Row(at(&a))),
        "as after the Remove"
    );

    let _ = input(&mut m, PeersInput::SnackClosed { from_action: false });
    let _ = input(&mut m, PeersInput::Remove(at(&a)));
    let after = [configured, added(&c)];
    m.address_removed(&at(&a), answer(AddressOutcome::Removed, &after));
    assert_eq!(
        focus(&m),
        Some(PeersFocus::Row(at(&cfg))),
        "the oldest added row's next row shown is the configured one"
    );
}

/// An Undo the runtime refuses leaves the address removed with that
/// refusal's own words; one whose call fails offers Try again, which adds
/// it again.
#[test]
fn a_refused_or_failed_undo_leaves_the_address_removed() {
    let (me, a) = (peer(), peer());
    let removed = |m: &mut UiModel| {
        let _ = input(m, PeersInput::Remove(at(&a)));
        m.address_removed(&at(&a), answer(AddressOutcome::Removed, &[]));
        let _ = input(m, PeersInput::Undo);
    };

    let mut m = opened(&me, &[], &[added(&a)]);
    removed(&mut m);
    m.addresses_added(
        &[at(&a)],
        answer(AddressOutcome::Refused(AddressRefused::Bound), &[]),
    );
    assert_eq!(
        m.peers().snack().0,
        Some(&PeersSnack::UndoRefused(Refusal::Limit))
    );
    assert!(input(&mut m, PeersInput::TryAgain).is_empty());

    let mut m = opened(&me, &[], &[added(&a)]);
    removed(&mut m);
    m.addresses_added(
        &[at(&a)],
        Err(AddressChangeFailure::NotMade(AddressProblem::Unavailable)),
    );
    assert_eq!(
        m.peers().snack().0,
        Some(&PeersSnack::UndoFailed { address: at(&a) })
    );
    assert_eq!(
        input(&mut m, PeersInput::TryAgain),
        vec![Intent::AddAddresses(vec![at(&a)])]
    );
}

/// A removal not made keeps the row and offers Try again, focus on the
/// row's menu; a lost answer is decided on the list read back.
#[test]
fn a_failed_or_lost_removal_is_said_truly() {
    let (me, a) = (peer(), peer());
    let mut m = opened(&me, &[], &[added(&a)]);
    let _ = input(&mut m, PeersInput::Remove(at(&a)));
    m.address_removed(
        &at(&a),
        Err(AddressChangeFailure::NotMade(AddressProblem::Unavailable)),
    );
    assert_eq!(
        m.peers().snack().0,
        Some(&PeersSnack::RemoveFailed { address: at(&a) })
    );
    assert_eq!(landed(&m), Some(PeersFocus::RowMenu(at(&a))));
    assert_eq!(
        input(&mut m, PeersInput::TryAgain),
        vec![Intent::RemoveAddress(at(&a))]
    );

    let lost = || {
        Err(AddressChangeFailure::Unconfirmed(
            AddressProblem::Unavailable,
        ))
    };
    let mut still = opened(&me, &[], &[added(&a)]);
    let _ = input(&mut still, PeersInput::Remove(at(&a)));
    still.address_removed(&at(&a), lost());
    assert_eq!(still.peers_turn(), Some(Intent::ReadAddresses));
    still.addresses_read(Ok(list(&[added(&a)])));
    assert_eq!(
        still.peers().snack().0,
        Some(&PeersSnack::RemoveFailed { address: at(&a) })
    );

    let mut gone = opened(&me, &[], &[added(&a)]);
    let _ = input(&mut gone, PeersInput::Remove(at(&a)));
    gone.address_removed(&at(&a), lost());
    let _ = gone.peers_turn();
    gone.addresses_read(Ok(list(&[])));
    assert!(matches!(
        gone.peers().snack().0,
        Some(PeersSnack::Removed { undo: true, .. })
    ));

    let mut unread = opened(&me, &[], &[added(&a)]);
    let _ = input(&mut unread, PeersInput::Remove(at(&a)));
    unread.address_removed(&at(&a), lost());
    let _ = unread.peers_turn();
    unread.addresses_read(Err(AddressProblem::Internal));
    assert_eq!(
        unread.peers().snack().0,
        Some(&PeersSnack::RemoveUnknown { address: at(&a) })
    );
    assert_eq!(
        landed(&unread),
        Some(PeersFocus::SnackAction),
        "on the snackbar's Try again"
    );
    assert_eq!(
        unread.peers().list(),
        Some(&list(&[added(&a)])),
        "the row stays as last read"
    );
    assert_eq!(unread.peers().list_problem(), None);
}

/// The facade's answer to a change refused `superseded`, its list read
/// back as `list`.
#[allow(clippy::unnecessary_wraps)]
fn superseded(
    line: Option<usize>,
    list: Result<AddressList, AddressProblem>,
) -> Result<AddressAnswer, AddressChangeFailure> {
    let outcome = match line {
        Some(line) => AddressOutcome::RefusedLine {
            why: AddressRefused::Superseded,
            line,
        },
        None => AddressOutcome::Refused(AddressRefused::Superseded),
    };
    Ok(AddressAnswer { outcome, list })
}

/// An add refused `superseded` is decided on its list read back, as a
/// lost add's is (§5.7's superseded table): every line listed, as
/// checked with step two; a line missing, or the read failing,
/// `AddSuperseded` with the field kept and focus on Add -- never the
/// not-written `AddFailed` nor `AddUnknown` -- and no read beyond the one
/// made.
#[test]
fn a_superseded_add_is_decided_on_its_list_read_back() {
    let me = peer();
    let (a, b) = (peer(), peer());
    let lines = vec![at(&a), at(&b)];
    let add = |m: &mut UiModel, field: &str| {
        let _ = input(m, PeersInput::OpenAdd);
        let _ = input(m, PeersInput::FieldChanged(field.to_owned()));
        let asked = input(m, PeersInput::Add);
        assert!(matches!(asked[..], [Intent::AddAddresses(_)]), "{asked:?}");
    };

    // Listed: the other change added it; as an add read back as checked.
    let mut m = opened(&me, &[], &[]);
    add(&mut m, &at(&a));
    m.addresses_added(&[at(&a)], superseded(None, Ok(list(&[added(&a)]))));
    assert_eq!(
        m.peers().add_result(),
        Some(&AddResult::Checked { lines: 1 })
    );
    assert_eq!(m.peers().blocks(m.trust_settings())[0].peer, a);
    assert_eq!(m.peers_turn(), None, "the list was read once");

    // A line missing, one line and several (the refusal naming a line).
    for (sent, line) in [(vec![at(&a)], None), (lines.clone(), Some(1))] {
        let mut m = opened(&me, &[], &[]);
        add(&mut m, &sent.join("\n"));
        m.addresses_added(&sent, superseded(line, Ok(list(&[added(&b)]))));
        assert_eq!(
            m.peers().add_page_note(),
            Some(&AddNote::Superseded { lines: sent.len() })
        );
        assert_eq!(m.peers().add_result(), None);
        assert_eq!(m.peers().field(), sent.join("\n"), "the field is kept");
        assert_eq!(focus(&m), Some(PeersFocus::AddButton));
        assert_eq!(m.peers().list(), Some(&list(&[added(&b)])), "as read back");
        assert_eq!(m.peers_turn(), None, "the list was read once");
    }

    // The read failing: the same line, which claims nothing of the list,
    // and nothing read again.
    let mut m = opened(&me, &[], &[]);
    add(&mut m, &at(&a));
    m.addresses_added(&[at(&a)], superseded(None, Err(AddressProblem::Internal)));
    assert_eq!(
        m.peers().add_page_note(),
        Some(&AddNote::Superseded { lines: 1 })
    );
    assert_eq!(focus(&m), Some(PeersFocus::AddButton));
    assert_eq!(m.peers_turn(), None, "the one read made, and it failed");
}

/// The lines an earlier add left unknown stay unknown through a
/// superseded add whose read back failed, which still says
/// `AddSuperseded`; a read back that succeeds settles them, listed or
/// not (§5.7, "unsettled lines") -- listed, after an add of another
/// line, too.
#[test]
fn a_superseded_add_settles_unknown_lines_only_by_its_read() {
    let (me, a, b) = (peer(), peer(), peer());
    // A left unknown; an add of B superseded, its read back listing A
    // and not B; A again, writing nothing: its own outcome, AddFailed.
    let mut m = opened(&me, &[], &[]);
    let _ = input(&mut m, PeersInput::OpenAdd);
    let _ = input(&mut m, PeersInput::FieldChanged(at(&a)));
    let _ = input(&mut m, PeersInput::Add);
    m.addresses_added(
        &[at(&a)],
        Err(AddressChangeFailure::Unconfirmed(
            AddressProblem::Unavailable,
        )),
    );
    let _ = m.peers_turn();
    m.addresses_read(Err(AddressProblem::Internal));
    let _ = input(&mut m, PeersInput::FieldChanged(at(&b)));
    let _ = input(&mut m, PeersInput::Add);
    m.addresses_added(&[at(&b)], superseded(None, Ok(list(&[added(&a)]))));
    assert_eq!(
        m.peers().add_page_note(),
        Some(&AddNote::Superseded { lines: 1 })
    );
    let _ = input(&mut m, PeersInput::FieldChanged(at(&a)));
    let _ = input(&mut m, PeersInput::Add);
    m.addresses_added(
        &[at(&a)],
        Err(AddressChangeFailure::NotMade(AddressProblem::Internal)),
    );
    assert_eq!(
        m.peers().add_page_note(),
        Some(&AddNote::Failed),
        "settled by the read that listed it"
    );

    let lost = || {
        Err(AddressChangeFailure::Unconfirmed(
            AddressProblem::Unavailable,
        ))
    };
    let wrote_nothing = || Err(AddressChangeFailure::NotMade(AddressProblem::Internal));
    for read in [false, true] {
        let mut m = opened(&me, &[], &[]);
        let _ = input(&mut m, PeersInput::OpenAdd);
        let _ = input(&mut m, PeersInput::FieldChanged(at(&a)));
        let _ = input(&mut m, PeersInput::Add);
        m.addresses_added(&[at(&a)], lost());
        assert_eq!(m.peers_turn(), Some(Intent::ReadAddresses));
        m.addresses_read(Err(AddressProblem::Internal));
        assert_eq!(
            m.peers().add_page_note(),
            Some(&AddNote::Unknown { lines: 1 })
        );

        let _ = input(&mut m, PeersInput::Add);
        let back = if read {
            Ok(list(&[]))
        } else {
            Err(AddressProblem::Internal)
        };
        m.addresses_added(&[at(&a)], superseded(None, back));
        assert_eq!(
            m.peers().add_page_note(),
            Some(&AddNote::Superseded { lines: 1 }),
            "never AddUnknown, read {read}"
        );

        let _ = input(&mut m, PeersInput::Add);
        m.addresses_added(&[at(&a)], wrote_nothing());
        let expected = if read {
            AddNote::Failed
        } else {
            AddNote::Unknown { lines: 1 }
        };
        assert_eq!(m.peers().add_page_note(), Some(&expected), "read {read}");
    }
}

/// An add carrying a line any earlier add on the page left unknown is
/// judged by that line (§5.7, "unsettled lines"): every add left unknown
/// counts, not only the latest; one that writes nothing still says
/// `AddUnknown`, never `AddFailed`; a refusal wrote nothing and settles
/// nothing (its read back failing); and one answered unchanged reads
/// `AddedChecked`, never `AddedUnchanged`, since the earlier write may be
/// what stored it.
#[test]
fn an_add_carrying_an_unsettled_line_is_judged_by_it() {
    let (me, a, b) = (peer(), peer(), peer());
    let leave_unknown = |m: &mut UiModel, line: String| {
        let _ = input(m, PeersInput::FieldChanged(line.clone()));
        let _ = input(m, PeersInput::Add);
        m.addresses_added(
            &[line],
            Err(AddressChangeFailure::Unconfirmed(
                AddressProblem::Unavailable,
            )),
        );
        assert_eq!(m.peers_turn(), Some(Intent::ReadAddresses));
        m.addresses_read(Err(AddressProblem::Internal));
        assert_eq!(
            m.peers().add_page_note(),
            Some(&AddNote::Unknown { lines: 1 })
        );
    };
    let add = |m: &mut UiModel, line: String, answer| {
        let _ = input(m, PeersInput::FieldChanged(line.clone()));
        let _ = input(m, PeersInput::Add);
        m.addresses_added(&[line], answer);
    };
    let wrote_nothing = || Err(AddressChangeFailure::NotMade(AddressProblem::Internal));

    // A then B left unknown: A, the earlier, still counts.
    let mut m = opened(&me, &[], &[]);
    let _ = input(&mut m, PeersInput::OpenAdd);
    leave_unknown(&mut m, at(&a));
    leave_unknown(&mut m, at(&b));
    add(&mut m, at(&a), wrote_nothing());
    assert_eq!(
        m.peers().add_page_note(),
        Some(&AddNote::Unknown { lines: 1 }),
        "the earlier add's line"
    );
    // Answered unchanged: the earlier write may be what stored it.
    add(
        &mut m,
        at(&a),
        answer(AddressOutcome::Unchanged, &[added(&a), added(&b)]),
    );
    assert_eq!(
        m.peers().add_result(),
        Some(&AddResult::Checked { lines: 1 })
    );

    // A refusal whose read back failed settles nothing: the next add
    // writing nothing is still unknown. (Its read back succeeding would
    // decide the line, as any read started after the add does.)
    let mut m = opened(&me, &[], &[]);
    let _ = input(&mut m, PeersInput::OpenAdd);
    leave_unknown(&mut m, at(&a));
    add(
        &mut m,
        at(&a),
        Ok(AddressAnswer {
            outcome: AddressOutcome::Refused(AddressRefused::Bound),
            list: Err(AddressProblem::Internal),
        }),
    );
    add(&mut m, at(&a), wrote_nothing());
    assert_eq!(
        m.peers().add_page_note(),
        Some(&AddNote::Unknown { lines: 1 }),
        "the refusal decided nothing"
    );
}

/// An `AddUnknown` said for an unsettled line is about the lines of the
/// add it reports (§5.7): a later successful read decides those lines and
/// no other add's, and an edit leaving the field holding none of them
/// takes the note away -- also when the latest add left unknown was
/// another line, or none is left (a refusal ended it).
#[test]
fn an_unknown_said_for_an_unsettled_line_is_decided_by_its_own_lines() {
    let (me, a, b) = (peer(), peer(), peer());
    let leave_unknown = |m: &mut UiModel, line: String| {
        let _ = input(m, PeersInput::FieldChanged(line.clone()));
        let _ = input(m, PeersInput::Add);
        m.addresses_added(
            &[line],
            Err(AddressChangeFailure::Unconfirmed(
                AddressProblem::Unavailable,
            )),
        );
        assert_eq!(m.peers_turn(), Some(Intent::ReadAddresses));
        m.addresses_read(Err(AddressProblem::Internal));
    };
    let add = |m: &mut UiModel, line: String, answer| {
        let _ = input(m, PeersInput::FieldChanged(line.clone()));
        let _ = input(m, PeersInput::Add);
        m.addresses_added(&[line], answer);
    };
    let wrote_nothing = || Err(AddressChangeFailure::NotMade(AddressProblem::Internal));
    let unknown_about_a = |b_left_latest: bool| {
        let mut m = opened(&me, &[], &[]);
        let _ = input(&mut m, PeersInput::OpenAdd);
        leave_unknown(&mut m, at(&a));
        if b_left_latest {
            leave_unknown(&mut m, at(&b));
        } else {
            add(
                &mut m,
                at(&a),
                Ok(AddressAnswer {
                    outcome: AddressOutcome::Refused(AddressRefused::Bound),
                    list: Err(AddressProblem::Internal),
                }),
            );
        }
        add(&mut m, at(&a), wrote_nothing());
        assert_eq!(
            m.peers().add_page_note(),
            Some(&AddNote::Unknown { lines: 1 }),
            "the premise, B latest {b_left_latest}"
        );
        m
    };

    for b_left_latest in [true, false] {
        // A read showing B and not A: a verdict on A, never on B.
        let mut m = unknown_about_a(b_left_latest);
        m.addresses_read(Ok(list(&[added(&b)])));
        assert_eq!(
            m.peers().add_page_note(),
            Some(&AddNote::Failed),
            "A decided missing, B latest {b_left_latest}"
        );
        assert_eq!(m.peers().add_result(), None, "no result for B");

        // A read showing A: decided stored.
        let mut m = unknown_about_a(b_left_latest);
        m.addresses_read(Ok(list(&[added(&a)])));
        assert_eq!(
            m.peers().add_result(),
            Some(&AddResult::Checked { lines: 1 }),
            "A decided stored, B latest {b_left_latest}"
        );

        // An edit to a line other than A takes the note away.
        let mut m = unknown_about_a(b_left_latest);
        let _ = input(&mut m, PeersInput::FieldChanged(at(&b)));
        assert_eq!(
            m.peers().add_page_note(),
            None,
            "edited away, B latest {b_left_latest}"
        );
    }
}

/// A removal refused `superseded` is decided on its list read back: the
/// row listed, `RemoveSuperseded` with no action and focus on the row's
/// menu; not listed, as Remove done, its snackbar with Undo; the read
/// failing, Peers unreadable with the read's line, focus on it, nothing
/// read again. No Try again in any (§5.7, §8).
#[test]
fn a_superseded_removal_is_decided_on_its_list_read_back() {
    let (me, a, b) = (peer(), peer(), peer());
    let remove = |m: &mut UiModel| {
        assert_eq!(
            input(m, PeersInput::Remove(at(&a))),
            vec![Intent::RemoveAddress(at(&a))]
        );
    };

    let mut m = opened(&me, &[], &[added(&a), added(&b)]);
    remove(&mut m);
    m.address_removed(&at(&a), superseded(None, Ok(list(&[added(&a), added(&b)]))));
    assert_eq!(
        m.peers().snack().0,
        Some(&PeersSnack::RemoveSuperseded { address: at(&a) })
    );
    assert_eq!(landed(&m), Some(PeersFocus::RowMenu(at(&a))));
    assert!(
        input(&mut m, PeersInput::TryAgain).is_empty(),
        "no Try again"
    );
    assert!(input(&mut m, PeersInput::Undo).is_empty(), "no Undo");
    assert_eq!(m.peers_turn(), None, "the list was read once");

    let mut m = opened(&me, &[], &[added(&a), added(&b)]);
    remove(&mut m);
    m.address_removed(&at(&a), superseded(None, Ok(list(&[added(&b)]))));
    assert!(matches!(
        m.peers().snack().0,
        Some(PeersSnack::Removed { undo: true, .. })
    ));
    assert_eq!(landed(&m), Some(PeersFocus::Row(at(&b))));

    let mut m = opened(&me, &[], &[added(&a)]);
    remove(&mut m);
    m.address_removed(&at(&a), superseded(None, Err(AddressProblem::Unavailable)));
    assert_eq!(m.peers().list(), None);
    assert_eq!(m.peers().list_problem(), Some(ListProblem::Unavailable));
    assert_eq!(m.peers().snack().0, None);
    assert_eq!(focus(&m), Some(PeersFocus::ListProblem));
    assert_eq!(m.peers_turn(), None, "the one read made, and it failed");
}

/// An Undo refused `superseded` is decided the same way: the row listed,
/// as Undo done, the row back and focus on it; not listed,
/// `UndoSuperseded` with no action and focus as after the Remove; the
/// read failing, Peers unreadable (§5.7, §8).
#[test]
fn a_superseded_undo_is_decided_on_its_list_read_back() {
    let (me, a, b) = (peer(), peer(), peer());
    let removed = |m: &mut UiModel| {
        let _ = input(m, PeersInput::Remove(at(&a)));
        m.address_removed(&at(&a), answer(AddressOutcome::Removed, &[added(&b)]));
        assert_eq!(
            input(m, PeersInput::Undo),
            vec![Intent::AddAddresses(vec![at(&a)])]
        );
    };

    let mut m = opened(&me, &[], &[added(&a), added(&b)]);
    removed(&mut m);
    m.addresses_added(
        &[at(&a)],
        superseded(None, Ok(list(&[added(&a), added(&b)]))),
    );
    assert_eq!(m.peers().snack().0, None);
    assert_eq!(focus(&m), Some(PeersFocus::Row(at(&a))));

    let mut m = opened(&me, &[], &[added(&a), added(&b)]);
    removed(&mut m);
    m.addresses_added(&[at(&a)], superseded(None, Ok(list(&[added(&b)]))));
    assert_eq!(
        m.peers().snack().0,
        Some(&PeersSnack::UndoSuperseded { address: at(&a) })
    );
    assert_eq!(focus(&m), Some(PeersFocus::Row(at(&b))), "as after Remove");
    assert!(
        input(&mut m, PeersInput::TryAgain).is_empty(),
        "no Try again"
    );
    assert!(input(&mut m, PeersInput::Undo).is_empty(), "no Undo");

    let mut m = opened(&me, &[], &[added(&a), added(&b)]);
    removed(&mut m);
    m.addresses_added(&[at(&a)], superseded(None, Err(AddressProblem::Internal)));
    assert_eq!(m.peers().list(), None);
    assert_eq!(m.peers().list_problem(), Some(ListProblem::Failed));
    assert_eq!(focus(&m), Some(PeersFocus::ListProblem));
    assert_eq!(m.peers_turn(), None);
}

/// Rows read newest added first, then the configuration's, each in its
/// state against the trust list.
#[test]
fn rows_are_newest_added_first_then_configured_in_their_states() {
    let (me, t, u, c) = (peer(), peer(), peer(), peer());
    let configured = PeerAddress {
        origin: AddressOrigin::Configured,
        dialled: false,
        ..added(&c)
    };
    let m = opened(
        &me,
        std::slice::from_ref(&t),
        &[configured, added(&t), added(&u)],
    );
    let rows: Vec<(String, RowState)> = m
        .peers()
        .rows(m.trust_settings())
        .into_iter()
        .map(|r| (r.address, r.state))
        .collect();
    assert_eq!(
        rows,
        vec![
            (at(&u), RowState::NeedsTrust),
            (at(&t), RowState::Trusted),
            (at(&c), RowState::ProviderOff),
        ]
    );
}

/// At the bound, or with the list off, Add an address opens nothing and
/// says why under itself; the list off when it is both.
#[test]
fn add_an_address_opens_nothing_at_the_bound_or_with_the_list_off() {
    let me = peer();
    let full: Vec<PeerAddress> = (0..64).map(|_| added(&peer())).collect();
    let mut m = opened(&me, &[], &full);
    let _ = input(&mut m, PeersInput::OpenAdd);
    assert!(!m.peers().add_open());
    assert_eq!(m.peers().add_note(), Some(Refusal::Limit));
    assert_eq!(focus(&m), Some(PeersFocus::AddAddressNote));

    let off = PeerAddress {
        dialled: false,
        ..added(&peer())
    };
    let mut m = opened(&me, &[], std::slice::from_ref(&off));
    let _ = input(&mut m, PeersInput::OpenAdd);
    assert_eq!(m.peers().add_note(), Some(Refusal::ListOff));

    // Both: off, since no removal mends it (§5.2).
    let both: Vec<PeerAddress> = std::iter::once(off)
        .chain((0..63).map(|_| added(&peer())))
        .collect();
    let mut m = opened(&me, &[], &both);
    let _ = input(&mut m, PeersInput::OpenAdd);
    assert!(!m.peers().add_open());
    assert_eq!(m.peers().add_note(), Some(Refusal::ListOff));
}

/// Two untrusted peers in one add are two blocks; Not now on one moves
/// focus to the other; deciding both closes the page with the added
/// snackbar, since not every block was trusted. A trust write that fails
/// shows in its block, which stays undecided.
#[test]
fn several_peers_are_several_blocks_each_decided_on_its_own() {
    let (me, a, b) = (peer(), peer(), peer());
    let mut m = opened(&me, &[], &[]);
    let _ = input(&mut m, PeersInput::OpenAdd);
    let lines = vec![at(&a), at(&b)];
    let _ = input(&mut m, PeersInput::ScanPressed(ScanControl::Camera));
    // A scan's lines: one add, never in the field.
    let _ = input(&mut m, PeersInput::Scanned(lines.join("\n")));
    m.addresses_added(
        &lines,
        answer(
            AddressOutcome::Added { peer: None },
            &[added(&a), added(&b)],
        ),
    );
    assert_eq!(
        m.peers().add_result(),
        Some(&AddResult::Added {
            lines: 2,
            peers: vec![a.clone(), b.clone()]
        })
    );

    let change = TrustChange {
        peer: a.clone(),
        allowed: true,
    };
    let _ = input(&mut m, PeersInput::Trust(a.clone()));
    m.trust_settings_mut().set(
        change,
        Err(TrustSetFailure::NotMade(TrustProblem::Unavailable)),
    );
    let _ = m.peers_turn();
    assert_eq!(
        m.peers().blocks(m.trust_settings())[0],
        BlockView {
            peer: a.clone(),
            state: BlockState::Undecided,
            problem: Some(BlockProblem::Trust(TrustProblem::Unavailable)),
        }
    );
    assert_eq!(focus(&m), Some(PeersFocus::BlockProblem(a.clone())));

    let _ = input(&mut m, PeersInput::NotNow(a.clone()));
    assert_eq!(focus(&m), Some(PeersFocus::Block(b.clone())));
    let _ = input(&mut m, PeersInput::NotNow(b));
    assert!(!m.peers().add_open());
    assert_eq!(m.peers().snack().0, Some(&PeersSnack::Added));
}

/// A peer already trusted gets no block: with none, the page closes on
/// the add with the added snackbar. (This profile's own address never
/// reaches an add: `this_devices_own_address_is_refused_before_sending`.)
#[test]
fn an_add_for_a_trusted_peer_closes_at_once() {
    let (me, t, u) = (peer(), peer(), peer());
    let mut m = opened(&me, &[t.clone(), u.clone()], &[]);
    let _ = input(&mut m, PeersInput::OpenAdd);
    let lines = vec![at(&t), at(&u)];
    let _ = input(&mut m, PeersInput::ScanPressed(ScanControl::Camera));
    // A scan's lines: one add, never in the field.
    let _ = input(&mut m, PeersInput::Scanned(lines.join("\n")));
    m.addresses_added(
        &lines,
        answer(
            AddressOutcome::Added { peer: None },
            &[added(&t), added(&u)],
        ),
    );
    assert!(!m.peers().add_open());
    assert_eq!(m.peers().snack().0, Some(&PeersSnack::Added));
    assert_eq!(focus(&m), Some(PeersFocus::Opener));
}

/// Back while an add is on its way closes the page at once, focus on its
/// opener (ux-designer-01's REPLY 01a167bf, #396): the add goes on, its
/// outcome no page's to show -- no note, no snackbar -- and the list it
/// brings, or the read a lost answer owes, shows what is stored. A
/// scanned line the runtime refuses, the page still open, is never
/// selected in the field, which it never entered: focus goes to the note.
#[test]
fn back_on_an_add_on_its_way_closes_its_page_and_a_refused_scan_focuses_its_note() {
    let me = peer();
    let sent_scan = |m: &mut UiModel, line: &str| {
        let _ = input(m, PeersInput::OpenAdd);
        let _ = input(m, PeersInput::ScanPressed(ScanControl::Camera));
        let (_, sent) = m.scanned(line);
        assert_eq!(sent, Some(Intent::AddAddresses(vec![line.to_owned()])));
    };

    let mut m = opened(&me, &[], &[]);
    let line = at(&peer());
    sent_scan(&mut m, &line);
    m.addresses_added(
        std::slice::from_ref(&line),
        answer(AddressOutcome::Refused(AddressRefused::SpecialUse), &[]),
    );
    assert_eq!(focus(&m), Some(PeersFocus::Note));
    assert_eq!(m.peers().field(), "");
    let _ = input(&mut m, PeersInput::Close);
    assert!(!m.peers().add_open(), "step one closes once answered");
    assert_eq!(focus(&m), Some(PeersFocus::Opener));

    // Back while it is on its way: closed at once, the answer unsaid.
    let p = peer();
    let mut m = opened(&me, &[], &[]);
    sent_scan(&mut m, &at(&p));
    let _ = input(&mut m, PeersInput::Close);
    assert!(!m.peers().add_open(), "closed at once");
    assert_eq!(focus(&m), Some(PeersFocus::Opener));
    let asked = m.peers().focus().1;
    m.addresses_added(
        &[at(&p)],
        answer(
            AddressOutcome::Added {
                peer: Some(p.clone()),
            },
            &[added(&p)],
        ),
    );
    assert!(!m.peers().add_open());
    assert_eq!(m.peers().snack().0, None, "no snackbar");
    assert_eq!(m.peers().focus().1, asked, "focus left where Back put it");
    assert_eq!(m.peers().rows(m.trust_settings()).len(), 1, "the row");

    // Its answer lost: the read it owes shows the row, nothing said.
    let mut m = opened(&me, &[], &[]);
    sent_scan(&mut m, &at(&p));
    let _ = input(&mut m, PeersInput::Close);
    m.addresses_added(
        &[at(&p)],
        Err(AddressChangeFailure::Unconfirmed(
            AddressProblem::Unavailable,
        )),
    );
    assert_eq!(m.peers_turn(), Some(Intent::ReadAddresses));
    m.addresses_read(Ok(list(&[added(&p)])));
    assert!(!m.peers().add_open());
    assert_eq!(m.peers().snack().0, None);
    assert_eq!(focus(&m), Some(PeersFocus::Opener));
    assert_eq!(m.peers().rows(m.trust_settings()).len(), 1);

    // Typed, its answer lost, Back while its check is on its way; the
    // read shows it not stored: still nothing said, focus where it was.
    let mut m = opened(&me, &[], &[]);
    let _ = input(&mut m, PeersInput::OpenAdd);
    let _ = input(&mut m, PeersInput::FieldChanged(at(&p)));
    let _ = input(&mut m, PeersInput::Add);
    m.addresses_added(
        &[at(&p)],
        Err(AddressChangeFailure::Unconfirmed(
            AddressProblem::Unavailable,
        )),
    );
    assert!(m.peers().busy(), "its check on its way");
    let _ = input(&mut m, PeersInput::Close);
    assert!(!m.peers().add_open(), "closed at once");
    assert_eq!(m.peers_turn(), Some(Intent::ReadAddresses));
    m.addresses_read(Ok(list(&[])));
    assert_eq!(m.peers().add_page_note(), None);
    assert_eq!(focus(&m), Some(PeersFocus::Opener), "no Add to focus");

    // The same, its read failing too: unknown, and still nothing said.
    let mut m = opened(&me, &[], &[]);
    let _ = input(&mut m, PeersInput::OpenAdd);
    let _ = input(&mut m, PeersInput::FieldChanged(at(&p)));
    let _ = input(&mut m, PeersInput::Add);
    m.addresses_added(
        &[at(&p)],
        Err(AddressChangeFailure::Unconfirmed(
            AddressProblem::Unavailable,
        )),
    );
    let _ = input(&mut m, PeersInput::Close);
    let _ = m.peers_turn();
    let asked = m.peers().focus().1;
    m.addresses_read(Err(AddressProblem::Unavailable));
    assert_eq!(m.peers().add_page_note(), None);
    assert!(
        m.peers().focus().1 == asked || focus(&m) == Some(PeersFocus::ListProblem),
        "no Add to focus: {:?}",
        focus(&m)
    );
}

/// An add from the page answered not permitted leaves Peers with no list
/// on show: a `RemoveFailed` snackbar shown under the page goes with it,
/// nothing in its place (section 5.7).
#[test]
fn a_barred_add_takes_a_failed_removals_snackbar_away() {
    let (me, a, b) = (peer(), peer(), peer());
    let mut m = opened(&me, &[], &[added(&a)]);
    let _ = input(&mut m, PeersInput::Remove(at(&a)));
    m.address_removed(
        &at(&a),
        Err(AddressChangeFailure::NotMade(AddressProblem::Unavailable)),
    );
    assert_eq!(
        m.peers().snack().0,
        Some(&PeersSnack::RemoveFailed { address: at(&a) }),
        "control: on show"
    );
    let _ = input(&mut m, PeersInput::OpenAdd);
    let _ = input(&mut m, PeersInput::FieldChanged(at(&b)));
    let _ = input(&mut m, PeersInput::Add);
    m.addresses_added(
        &[at(&b)],
        Err(AddressChangeFailure::NotMade(AddressProblem::NotPermitted)),
    );
    assert_eq!(m.peers().list(), None, "control: no list on show");
    assert_eq!(m.peers().snack().0, None);
}

/// A removal answered not permitted puts Peers in its unreadable state,
/// focus on that line, with no snackbar; Try again that then reads the
/// list focuses as when Peers opens.
#[test]
fn a_barred_removal_makes_peers_unreadable_and_try_again_reopens_it() {
    let (me, a) = (peer(), peer());
    let mut m = opened(&me, &[], &[added(&a)]);
    let _ = input(&mut m, PeersInput::Remove(at(&a)));
    m.address_removed(
        &at(&a),
        Err(AddressChangeFailure::NotMade(AddressProblem::NotPermitted)),
    );
    assert_eq!(
        m.peers().list_problem(),
        Some(ListProblem::Barred(Barred::NotPermitted))
    );
    assert_eq!(m.peers().list(), None, "nothing read is shown");
    assert_eq!(m.peers().snack().0, None);
    assert_eq!(focus(&m), Some(PeersFocus::ListProblem));

    assert_eq!(
        input(&mut m, PeersInput::ReadAgain),
        vec![Intent::ReadAddresses]
    );
    m.addresses_read(Ok(list(&[added(&a)])));
    assert_eq!(m.peers().list_problem(), None);
    assert_eq!(focus(&m), Some(PeersFocus::Title));
}

/// A removal whose answer and read back were both lost is read again
/// once its snackbar leaves.
#[test]
fn an_unknown_removal_is_read_again_when_its_snackbar_leaves() {
    let (me, a) = (peer(), peer());
    let mut m = opened(&me, &[], &[added(&a)]);
    let _ = input(&mut m, PeersInput::Remove(at(&a)));
    m.address_removed(
        &at(&a),
        Err(AddressChangeFailure::Unconfirmed(
            AddressProblem::Unavailable,
        )),
    );
    assert_eq!(m.peers_turn(), Some(Intent::ReadAddresses));
    m.addresses_read(Err(AddressProblem::Unavailable));
    assert_eq!(
        m.peers().snack().0,
        Some(&PeersSnack::RemoveUnknown { address: at(&a) })
    );
    assert_eq!(m.peers_turn(), None, "not while the snackbar is up");
    let _ = input(&mut m, PeersInput::SnackClosed { from_action: false });
    assert_eq!(m.peers_turn(), Some(Intent::ReadAddresses));
    // That read failing too: Peers unreadable, focus on why.
    m.addresses_read(Err(AddressProblem::Unavailable));
    assert_eq!(m.peers().list_problem(), Some(ListProblem::Unavailable));
    assert_eq!(focus(&m), Some(PeersFocus::ListProblem));
}

/// A Trust whose answer was lost is checked on the trust list read
/// back: not listed, the block says the trust was not made and stays
/// undecided.
#[test]
fn a_lost_trust_answer_read_back_unlisted_is_not_made() {
    let (me, them) = (peer(), peer());
    let mut m = opened(&me, &[], &[]);
    let _ = input(&mut m, PeersInput::OpenAdd);
    let _ = input(&mut m, PeersInput::FieldChanged(at(&them)));
    let _ = input(&mut m, PeersInput::Add);
    m.addresses_added(
        &[at(&them)],
        answer(
            AddressOutcome::Added {
                peer: Some(them.clone()),
            },
            &[added(&them)],
        ),
    );
    let change = TrustChange {
        peer: them.clone(),
        allowed: true,
    };
    let _ = input(&mut m, PeersInput::Trust(them.clone()));
    m.trust_settings_mut().set(
        change,
        Err(TrustSetFailure::Unconfirmed(TrustProblem::Unavailable)),
    );
    let _ = m.peers_turn();
    assert_eq!(
        m.peers().blocks(m.trust_settings())[0].state,
        BlockState::Checking
    );
    assert_eq!(
        m.trust_settings_mut().take_reread(),
        Some(Intent::ReadTrust)
    );
    m.trust_settings_mut().read(Ok(TrustList {
        local_peer: Some(me),
        allowed: Vec::new(),
    }));
    let _ = m.peers_turn();
    assert_eq!(
        m.peers().blocks(m.trust_settings())[0],
        BlockView {
            peer: them.clone(),
            state: BlockState::Undecided,
            problem: Some(BlockProblem::NotMade),
        }
    );
    assert_eq!(focus(&m), Some(PeersFocus::BlockProblem(them)));
}

/// A Trust refused because another admin connection's later change of
/// the peer stands is checked on the trust list read again: not listed,
/// the block says why it was not made; listed -- the other change
/// trusted it -- it is trusted, with no problem. Nothing is retried.
#[test]
fn a_superseded_trust_is_checked_and_says_why_it_was_not_made() {
    for listed in [false, true] {
        let (me, them) = (peer(), peer());
        let mut m = opened(&me, &[], &[]);
        let _ = input(&mut m, PeersInput::OpenAdd);
        let _ = input(&mut m, PeersInput::FieldChanged(at(&them)));
        let _ = input(&mut m, PeersInput::Add);
        m.addresses_added(
            &[at(&them)],
            answer(
                AddressOutcome::Added {
                    peer: Some(them.clone()),
                },
                &[added(&them)],
            ),
        );
        let change = TrustChange {
            peer: them.clone(),
            allowed: true,
        };
        let _ = input(&mut m, PeersInput::Trust(them.clone()));
        m.trust_settings_mut()
            .set(change, Err(TrustSetFailure::Superseded));
        let _ = m.peers_turn();
        assert_eq!(
            m.peers().blocks(m.trust_settings())[0].state,
            BlockState::Checking
        );
        assert_eq!(
            m.trust_settings_mut().take_reread(),
            Some(Intent::ReadTrust)
        );
        let allowed = if listed {
            vec![TrustRow::added_here(them.clone())]
        } else {
            Vec::new()
        };
        m.trust_settings_mut().read(Ok(TrustList {
            local_peer: Some(me),
            allowed,
        }));
        let _ = m.peers_turn();
        let blocks = m.peers().blocks(m.trust_settings());
        if listed {
            // The other change trusted it: the step is done, no problem.
            assert!(blocks.iter().all(|b| b.problem.is_none()), "{blocks:?}");
        } else {
            assert_eq!(
                blocks[0],
                BlockView {
                    peer: them.clone(),
                    state: BlockState::Undecided,
                    problem: Some(BlockProblem::Superseded),
                }
            );
            assert_eq!(focus(&m), Some(PeersFocus::BlockProblem(them)));
        }
        assert_eq!(m.trust_settings_mut().take_reread(), None, "read once");
    }
}

/// A superseded Trust whose trust list cannot be read again says so in
/// its own line, never `TrustStepUnknown`: its trust not known, Trust and
/// Not now kept. Nothing is pending after it, so a Trust again that
/// writes nothing is `TrustFailed`'s class; and a later read the person
/// did not ask for, started after the refusal, decides the block by the
/// Trust's own outcomes (§5.3).
#[test]
fn a_superseded_trust_left_unread_is_decided_by_a_later_read() {
    for later in [None, Some(false), Some(true)] {
        let (me, them) = (peer(), peer());
        let mut m = opened(&me, &[], &[]);
        let _ = input(&mut m, PeersInput::OpenAdd);
        let _ = input(&mut m, PeersInput::FieldChanged(at(&them)));
        let _ = input(&mut m, PeersInput::Add);
        m.addresses_added(
            &[at(&them)],
            answer(
                AddressOutcome::Added {
                    peer: Some(them.clone()),
                },
                &[added(&them)],
            ),
        );
        let change = TrustChange {
            peer: them.clone(),
            allowed: true,
        };
        let _ = input(&mut m, PeersInput::Trust(them.clone()));
        m.trust_settings_mut()
            .set(change.clone(), Err(TrustSetFailure::Superseded));
        let _ = m.peers_turn();
        assert_eq!(
            m.trust_settings_mut().take_reread(),
            Some(Intent::ReadTrust)
        );
        m.trust_settings_mut().read(Err(TrustProblem::Unavailable));
        let _ = m.peers_turn();
        assert_eq!(
            m.peers().blocks(m.trust_settings())[0],
            BlockView {
                peer: them.clone(),
                state: BlockState::Undecided,
                problem: Some(BlockProblem::SupersededUnread),
            }
        );
        assert_eq!(focus(&m), Some(PeersFocus::BlockProblem(them.clone())));
        assert!(!m.trust_settings().is_pending(&them));
        match later {
            None => {
                // Trust again, writing nothing: no Trust is pending.
                let _ = input(&mut m, PeersInput::Trust(them.clone()));
                m.trust_settings_mut().set(
                    change,
                    Err(TrustSetFailure::NotMade(TrustProblem::Internal)),
                );
                let _ = m.peers_turn();
                assert_eq!(
                    m.peers().blocks(m.trust_settings())[0].problem,
                    Some(BlockProblem::Trust(TrustProblem::Internal))
                );
            }
            Some(trusted) => {
                // Peers reading the trust set again, unasked.
                assert_eq!(m.trust_settings_mut().opened(), Some(Intent::ReadTrust));
                let allowed = if trusted {
                    vec![TrustRow::added_here(them.clone())]
                } else {
                    Vec::new()
                };
                m.trust_settings_mut().read(Ok(TrustList {
                    local_peer: Some(me),
                    allowed,
                }));
                let _ = m.peers_turn();
                let blocks = m.peers().blocks(m.trust_settings());
                assert!(m.peers().add_open(), "the page stays open");
                assert_eq!(
                    focus(&m),
                    Some(PeersFocus::BlockProblem(them.clone())),
                    "focus not moved by the read"
                );
                if trusted {
                    assert_eq!(blocks[0].state, BlockState::Trusted);
                    assert_eq!(blocks[0].problem, None);
                } else {
                    assert_eq!(blocks[0].state, BlockState::Undecided);
                    assert_eq!(blocks[0].problem, Some(BlockProblem::Superseded));
                }
            }
        }
    }
}

/// A Trust the runtime answered as made, though its trust list could
/// not be read back (`MadeNotReadBack`), is known and trusted (§5.3):
/// never shown as not saved, and the one-block page closes on it, with
/// no read back to wait for.
#[test]
fn a_trust_made_but_not_read_back_is_trusted() {
    let (me, them) = (peer(), peer());
    let mut m = opened(&me, &[], &[]);
    let _ = input(&mut m, PeersInput::OpenAdd);
    let _ = input(&mut m, PeersInput::FieldChanged(at(&them)));
    let _ = input(&mut m, PeersInput::Add);
    m.addresses_added(
        &[at(&them)],
        answer(
            AddressOutcome::Added {
                peer: Some(them.clone()),
            },
            &[added(&them)],
        ),
    );
    let _ = input(&mut m, PeersInput::Trust(them.clone()));
    m.trust_settings_mut().set(
        TrustChange {
            peer: them,
            allowed: true,
        },
        Err(TrustSetFailure::MadeNotReadBack(TrustProblem::Unavailable)),
    );
    let _ = m.peers_turn();
    assert!(!m.peers().add_open(), "decided: the page closes");
    assert_eq!(m.peers().snack().0, Some(&PeersSnack::PeerTrusted));
}

/// With the address list read and the trust list not the daemon's word,
/// no row claims a trust state and one line says why, with Try again
/// where a retry can mend it (§5.2's trust unread): Try again that
/// succeeds shows the states and puts focus on the title; one that fails
/// keeps the line and focus on Try again. A Remove there claims no
/// trust, and Not now on a block claims none either.
#[test]
fn an_unread_trust_list_is_said_and_no_row_guesses_its_trust() {
    let (me, t) = (peer(), peer());
    let states = |m: &UiModel| -> Vec<RowState> {
        m.peers()
            .rows(m.trust_settings())
            .into_iter()
            .map(|r| r.state)
            .collect()
    };
    let unread = || {
        let mut m = UiModel::new();
        let _ = input(&mut m, PeersInput::Opened);
        m.trust_settings_mut().read(Err(TrustProblem::Unavailable));
        m.addresses_read(Ok(list(&[added(&t)])));
        m
    };

    let mut m = unread();
    assert_eq!(states(&m), vec![RowState::TrustUnknown]);
    assert_eq!(
        m.peers().trust_line(m.trust_settings()),
        Some(TrustLine::Unread { retry: true })
    );
    assert_eq!(
        input(&mut m, PeersInput::TrustReadAgain),
        vec![Intent::ReadTrust]
    );
    m.trust_settings_mut().read(Err(TrustProblem::Unavailable));
    let _ = m.peers_turn();
    assert_eq!(focus(&m), Some(PeersFocus::TrustRetry), "failed: kept");
    let _ = input(&mut m, PeersInput::TrustReadAgain);
    m.trust_settings_mut().read(Ok(TrustList {
        local_peer: Some(me.clone()),
        allowed: vec![TrustRow::added_here(t.clone())],
    }));
    let _ = m.peers_turn();
    assert_eq!(focus(&m), Some(PeersFocus::Title), "read: as on opening");
    assert_eq!(m.peers().trust_line(m.trust_settings()), None);
    assert_eq!(states(&m), vec![RowState::Trusted]);

    // Refused: its own line, no Try again.
    let mut m = UiModel::new();
    let _ = input(&mut m, PeersInput::Opened);
    m.trust_settings_mut().read(Err(TrustProblem::NotPermitted));
    m.addresses_read(Ok(list(&[added(&t)])));
    assert_eq!(
        m.peers().trust_line(m.trust_settings()),
        Some(TrustLine::NotPermitted)
    );

    // A Trust made but not read back: the kept list is no fact either.
    let mut m = opened(&me, &[], &[added(&t)]);
    assert_eq!(states(&m), vec![RowState::NeedsTrust]);
    m.trust_settings_mut().set(
        TrustChange {
            peer: t.clone(),
            allowed: true,
        },
        Err(TrustSetFailure::MadeNotReadBack(TrustProblem::Unavailable)),
    );
    assert_eq!(states(&m), vec![RowState::TrustUnknown]);
    assert_eq!(
        m.peers().trust_line(m.trust_settings()),
        Some(TrustLine::Unread { retry: true })
    );

    // A Remove while trust is unread claims no trust, though the list as
    // last read held the peer.
    let mut m = opened(&me, std::slice::from_ref(&t), &[added(&t)]);
    let _ = input(&mut m, PeersInput::Opened);
    m.trust_settings_mut().read(Err(TrustProblem::Unavailable));
    let _ = input(&mut m, PeersInput::Remove(at(&t)));
    m.address_removed(&at(&t), answer(AddressOutcome::Removed, &[]));
    assert_eq!(
        m.peers().snack().0,
        Some(&PeersSnack::Removed {
            address: at(&t),
            trusted: false,
            undo: true
        })
    );

    // Not now on a block whose peer's trust is not known: two peers, so
    // the page stays open on the decided block.
    let mut m = unread();
    let _ = input(&mut m, PeersInput::OpenAdd);
    let (u, v) = (peer(), peer());
    let two = vec![at(&u), at(&v)];
    let _ = input(&mut m, PeersInput::ScanPressed(ScanControl::Camera));
    let _ = input(&mut m, PeersInput::Scanned(two.join("\n")));
    m.addresses_added(
        &two,
        answer(
            AddressOutcome::Added { peer: None },
            &[added(&t), added(&u), added(&v)],
        ),
    );
    let _ = input(&mut m, PeersInput::NotNow(u.clone()));
    let blocks = m.peers().blocks(m.trust_settings());
    assert_eq!(blocks[0].peer, u);
    assert_eq!(blocks[0].state, BlockState::LaterUnknown);

    // The address list unreadable too: its line stands alone.
    let mut m = UiModel::new();
    let _ = input(&mut m, PeersInput::Opened);
    m.trust_settings_mut().read(Err(TrustProblem::Unavailable));
    m.addresses_read(Err(AddressProblem::Unavailable));
    assert_eq!(m.peers().trust_line(m.trust_settings()), None);
}

/// A trust list kept after a failed read is no fact for step two either:
/// an add of a peer it holds still gets its block, and a row's Trust
/// opens an undecided block whose Trust is proposed and whose Not now
/// claims no trust -- never "Trusted" or "Peer trusted" from that list.
#[test]
fn a_kept_trust_list_decides_no_block() {
    let (me, p) = (peer(), peer());
    let stale = || {
        let mut m = opened(&me, std::slice::from_ref(&p), &[added(&p)]);
        let _ = input(&mut m, PeersInput::Opened);
        m.trust_settings_mut().read(Err(TrustProblem::Unavailable));
        assert!(m.trust_settings().list().is_some_and(|l| l.allows(&p)));
        m
    };

    // An add of another address of P: its block, undecided.
    let mut m = stale();
    let other = format!("/ip4/192.168.1.21/tcp/4001/p2p/{}", p.as_str());
    let _ = input(&mut m, PeersInput::OpenAdd);
    let _ = input(&mut m, PeersInput::FieldChanged(other.clone()));
    let _ = input(&mut m, PeersInput::Add);
    let mut second = added(&p);
    second.address = other.clone();
    m.addresses_added(
        std::slice::from_ref(&other),
        answer(
            AddressOutcome::Added {
                peer: Some(p.clone()),
            },
            &[added(&p), second],
        ),
    );
    let blocks = m.peers().blocks(m.trust_settings());
    assert_eq!(blocks.len(), 1, "P's block, though the kept list holds P");
    assert_eq!(blocks[0].state, BlockState::Undecided);

    // A row's Trust: the step reads the set itself, the block undecided,
    // its Trust proposed, Not now unknown.
    let mut m = stale();
    assert_eq!(
        input(&mut m, PeersInput::TrustRow(at(&p))),
        vec![Intent::ReadTrust]
    );
    assert_eq!(
        m.peers().blocks(m.trust_settings())[0].state,
        BlockState::Undecided
    );
    let asked = input(&mut m, PeersInput::Trust(p.clone()));
    assert_eq!(
        asked,
        vec![Intent::SetTrust(TrustChange {
            peer: p.clone(),
            allowed: true,
        })],
        "the block's Trust goes to the daemon"
    );
    let mut m = stale();
    let _ = input(&mut m, PeersInput::TrustRow(at(&p)));
    let _ = input(&mut m, PeersInput::NotNow(p.clone()));
    assert_ne!(m.peers().snack().0, Some(&PeersSnack::PeerTrusted));
}

/// What a block knows of its peer is its own: in a step of two blocks,
/// one Trust answered as made stays Trusted when the other's answer is
/// lost and the trust list goes unconfirmed, and Done says so.
#[test]
fn one_blocks_lost_trust_leaves_anothers_known_answer() {
    let (me, a, b) = (peer(), peer(), peer());
    let mut m = opened(&me, &[], &[]);
    let _ = input(&mut m, PeersInput::OpenAdd);
    let two = vec![at(&a), at(&b)];
    let _ = input(&mut m, PeersInput::ScanPressed(ScanControl::Camera));
    let _ = input(&mut m, PeersInput::Scanned(two.join("\n")));
    m.addresses_added(
        &two,
        answer(
            AddressOutcome::Added { peer: None },
            &[added(&a), added(&b)],
        ),
    );
    let _ = input(&mut m, PeersInput::Trust(a.clone()));
    m.trust_settings_mut().set(
        TrustChange {
            peer: a.clone(),
            allowed: true,
        },
        Ok(TrustList {
            local_peer: Some(me),
            allowed: vec![TrustRow::added_here(a.clone())],
        }),
    );
    let _ = m.peers_turn();
    let _ = input(&mut m, PeersInput::Trust(b.clone()));
    m.trust_settings_mut().set(
        TrustChange {
            peer: b.clone(),
            allowed: true,
        },
        Err(TrustSetFailure::Unconfirmed(TrustProblem::Unavailable)),
    );
    let _ = m.peers_turn();
    let blocks = m.peers().blocks(m.trust_settings());
    assert_eq!(blocks[0].state, BlockState::Trusted, "A's answer stands");
    assert_eq!(blocks[1].state, BlockState::Checking);
}

/// A Try again on a failed Undo that fails again goes as the first did,
/// to the row after the removed one (section 8), not the first row shown.
#[test]
fn a_second_failed_undo_keeps_its_focus() {
    let (me, a, b, c) = (peer(), peer(), peer(), peer());
    // Shown C, B, A.
    let mut m = opened(&me, &[], &[added(&a), added(&b), added(&c)]);
    let _ = input(&mut m, PeersInput::Remove(at(&b)));
    let after = [added(&a), added(&c)];
    m.address_removed(&at(&b), answer(AddressOutcome::Removed, &after));
    assert_eq!(landed(&m), Some(PeersFocus::Row(at(&a))));
    let failed = || Err(AddressChangeFailure::NotMade(AddressProblem::Unavailable));
    let _ = input(&mut m, PeersInput::Undo);
    m.addresses_added(&[at(&b)], failed());
    assert_eq!(
        focus(&m),
        Some(PeersFocus::Row(at(&a))),
        "the first failure"
    );
    assert_eq!(
        input(&mut m, PeersInput::TryAgain),
        vec![Intent::AddAddresses(vec![at(&b)])]
    );
    m.addresses_added(&[at(&b)], failed());
    assert_eq!(
        focus(&m),
        Some(PeersFocus::Row(at(&a))),
        "failed again: as the first"
    );
}

/// An Undo whose answer is lost and whose read back fails is unknown:
/// its snackbar offers Try again, and focus goes there (section 8).
#[test]
fn an_unknown_undo_focuses_its_try_again() {
    let (me, a) = (peer(), peer());
    let mut m = opened(&me, &[], &[added(&a)]);
    let _ = input(&mut m, PeersInput::Remove(at(&a)));
    m.address_removed(&at(&a), answer(AddressOutcome::Removed, &[]));
    let _ = input(&mut m, PeersInput::Undo);
    m.addresses_added(
        &[at(&a)],
        Err(AddressChangeFailure::Unconfirmed(
            AddressProblem::Unavailable,
        )),
    );
    assert_eq!(m.peers_turn(), Some(Intent::ReadAddresses));
    m.addresses_read(Err(AddressProblem::Unavailable));
    assert_eq!(
        m.peers().snack().0,
        Some(&PeersSnack::UndoUnknown { address: at(&a) })
    );
    assert_eq!(focus(&m), Some(PeersFocus::SnackAction));
}

/// A read deciding an Undo left unknown, its line on show and nothing
/// asked since, goes as the Undo answered would: focus asked on its row,
/// outright (section 8, `UndoUnknown`: "then as Undo by its answer").
#[test]
fn a_read_deciding_an_unknown_undo_on_show_asks_focus_on_its_row() {
    let (me, a) = (peer(), peer());
    let mut m = opened(&me, &[], &[added(&a)]);
    let _ = input(&mut m, PeersInput::Remove(at(&a)));
    m.address_removed(&at(&a), answer(AddressOutcome::Removed, &[]));
    let _ = input(&mut m, PeersInput::Undo);
    m.addresses_added(
        &[at(&a)],
        Err(AddressChangeFailure::Unconfirmed(
            AddressProblem::Unavailable,
        )),
    );
    let _ = m.peers_turn();
    m.addresses_read(Err(AddressProblem::Unavailable));
    assert_eq!(
        m.peers().snack().0,
        Some(&PeersSnack::UndoUnknown { address: at(&a) }),
        "control: on show"
    );
    let asked = m.peers().focus().1;
    m.addresses_read(Ok(list(&[added(&a)])));
    assert_eq!(focus(&m), Some(PeersFocus::Row(at(&a))));
    assert!(m.peers().focus().1 > asked, "asked outright");
}

/// An Undo left unknown whose snackbar has gone: `a` was removed and
/// restored, the restoring's answer and first read back both lost. The
/// add page, when asked for, was opened while the Undo awaited its answer
/// (opening it afterwards would ask focus, which a later act is). Nothing
/// has asked focus since the line was said; the read that decides it is
/// the next one that arrives, as the one a session becoming ready starts.
fn undo_unknown_closed(me: &TransportIdentity, a: &TransportIdentity, add_page: bool) -> UiModel {
    let mut m = opened(me, &[], &[added(a)]);
    let _ = input(&mut m, PeersInput::Remove(at(a)));
    m.address_removed(&at(a), answer(AddressOutcome::Removed, &[]));
    let _ = input(&mut m, PeersInput::Undo);
    if add_page {
        let _ = input(&mut m, PeersInput::OpenAdd);
        assert!(m.peers().add_open(), "the add page is open");
    }
    m.addresses_added(
        &[at(a)],
        Err(AddressChangeFailure::Unconfirmed(
            AddressProblem::Unavailable,
        )),
    );
    let _ = m.peers_turn();
    m.addresses_read(Err(AddressProblem::Unavailable));
    assert_eq!(
        m.peers().snack().0,
        Some(&PeersSnack::UndoUnknown { address: at(a) }),
        "control: on show"
    );
    let _ = input(&mut m, PeersInput::SnackClosed { from_action: false });
    assert_eq!(m.peers().snack().0, None, "gone");
    m
}

/// A read deciding that Undo, the snackbar gone and nothing asked since,
/// moves no focus and arms no read back (section 8). Listing the address:
/// the row is back and `UndoCheckedListed` is announced once, with no
/// snackbar. Not listing it: `UndoFailed` shows, nothing announced.
fn undo_decided_after_its_snackbar_went(add_page: bool, listed_now: bool) {
    let case = format!("add page {add_page}, listed {listed_now}");
    let (me, a) = (peer(), peer());
    let mut m = undo_unknown_closed(&me, &a, add_page);
    let (focus_before, back_before) = (m.peers().focus(), m.peers().read_back());
    let said_before = m.peers().undo_checked_listed();
    let rows = if listed_now { vec![added(&a)] } else { vec![] };
    m.addresses_read(Ok(list(&rows)));
    assert_eq!(m.peers().focus(), focus_before, "{case}: no focus asked");
    assert_eq!(m.peers().read_back(), back_before, "{case}: no read back");
    if listed_now {
        assert!(
            m.peers().list().is_some_and(|l| l.addresses.len() == 1),
            "{case}: the row is back"
        );
        assert_eq!(m.peers().snack().0, None, "{case}: no visible line");
        let said = m.peers().undo_checked_listed();
        assert!(said > said_before, "{case}: announced");
        // Once: a later read says nothing more.
        m.addresses_read(Ok(list(&rows)));
        assert_eq!(m.peers().undo_checked_listed(), said, "{case}: once");
    } else {
        assert_eq!(
            m.peers().snack().0,
            Some(&PeersSnack::UndoFailed { address: at(&a) }),
            "{case}"
        );
        assert_eq!(
            m.peers().undo_checked_listed(),
            said_before,
            "{case}: nothing announced"
        );
    }
}

#[test]
fn a_read_listing_an_undo_left_unknown_after_its_snackbar_went_asks_no_focus() {
    undo_decided_after_its_snackbar_went(false, true);
}

#[test]
fn a_read_not_listing_an_undo_left_unknown_after_its_snackbar_went_asks_no_focus() {
    undo_decided_after_its_snackbar_went(false, false);
}

#[test]
fn a_read_listing_an_undo_left_unknown_after_its_snackbar_went_asks_no_focus_with_the_add_page_open()
 {
    undo_decided_after_its_snackbar_went(true, true);
}

#[test]
fn a_read_not_listing_an_undo_left_unknown_after_its_snackbar_went_asks_no_focus_with_the_add_page_open()
 {
    undo_decided_after_its_snackbar_went(true, false);
}

/// The control: with the snackbar's own line on show a read deciding the
/// Undo announces no `UndoCheckedListed` (it asks focus on its row,
/// `a_read_deciding_an_unknown_undo_on_show_asks_focus_on_its_row`).
#[test]
fn a_read_deciding_an_unknown_undo_on_show_announces_no_checked_listed() {
    let (me, a) = (peer(), peer());
    let mut m = opened(&me, &[], &[added(&a)]);
    let _ = input(&mut m, PeersInput::Remove(at(&a)));
    m.address_removed(&at(&a), answer(AddressOutcome::Removed, &[]));
    let _ = input(&mut m, PeersInput::Undo);
    m.addresses_added(
        &[at(&a)],
        Err(AddressChangeFailure::Unconfirmed(
            AddressProblem::Unavailable,
        )),
    );
    let _ = m.peers_turn();
    m.addresses_read(Err(AddressProblem::Unavailable));
    let said = m.peers().undo_checked_listed();
    m.addresses_read(Ok(list(&[added(&a)])));
    assert_eq!(m.peers().undo_checked_listed(), said);
}

/// A `RemoveFailed` that lands once a failed read has left Peers
/// unreadable (section 5.7) shows no snackbar, asks no focus and arms no
/// read back: a later read, with or without the row, says no row gone,
/// and listing it shows it with nothing said.
#[test]
fn a_failed_removal_landing_on_unreadable_peers_asks_nothing_and_says_nothing_then_a_read_without_its_row()
 {
    failed_removal_on_unreadable_peers(false, false);
}

#[test]
fn a_failed_removal_landing_on_unreadable_peers_asks_nothing_and_says_nothing_then_a_read_with_its_row()
 {
    failed_removal_on_unreadable_peers(true, false);
}

/// As above, but the Remove is the Try again of a `RemoveFailed` already
/// on show, whose read back was armed for the same row's menu: the later
/// removal that lands with no list leaves that one saying no row gone.
#[test]
fn a_failed_removals_try_again_landing_on_unreadable_peers_leaves_no_row_gone_for_a_later_read() {
    failed_removal_on_unreadable_peers(false, true);
}

fn failed_removal_on_unreadable_peers(row_listed: bool, after_try_again: bool) {
    let case = format!("row listed {row_listed}, after try again {after_try_again}");
    let (me, a, b) = (peer(), peer(), peer());
    let mut m = opened(&me, &[], &[added(&a), added(&b)]);
    let not_made = || Err(AddressChangeFailure::NotMade(AddressProblem::Unavailable));
    if after_try_again {
        let _ = input(&mut m, PeersInput::Remove(at(&b)));
        m.address_removed(&at(&b), not_made());
        assert_eq!(
            m.peers().snack().0,
            Some(&PeersSnack::RemoveFailed { address: at(&b) }),
            "{case}: control: on show"
        );
        let _ = input(&mut m, PeersInput::TryAgain);
    } else {
        let _ = input(&mut m, PeersInput::Opened);
        let _ = input(&mut m, PeersInput::Remove(at(&b)));
    }
    m.addresses_read(Err(AddressProblem::Unavailable));
    assert!(m.peers().list().is_none(), "{case}: unreadable");
    let before = (
        m.peers().focus(),
        m.peers().read_back(),
        m.peers().snack().1,
    );
    m.address_removed(&at(&b), not_made());
    assert_eq!(m.peers().snack().0, None, "{case}: no snackbar");
    assert_eq!(m.peers().focus(), before.0, "{case}: no focus asked");
    assert_eq!(m.peers().snack().1, before.2, "{case}: nothing said");
    if !after_try_again {
        assert_eq!(m.peers().read_back(), before.1, "{case}: no read back");
    }
    let rows = if row_listed {
        vec![added(&a), added(&b)]
    } else {
        vec![added(&a)]
    };
    m.addresses_read(Ok(list(&rows)));
    assert!(!m.peers().read_back_row_gone(), "{case}: no row gone");
    assert!(!m.peers().focus_row_gone(), "{case}");
    assert_eq!(m.peers().snack().0, None, "{case}: nothing said");
    assert_eq!(
        m.peers().list().map(|l| l.addresses.len()),
        Some(rows.len()),
        "{case}"
    );
}

/// A block a trust read shows trusted is decided as its own Trust would
/// be: a row's trust step opened with trust unread closes once its read
/// lists the peer, focus on that row; and an add's block made before the
/// opening read answered settles the same way (§5.3).
#[test]
fn a_block_a_read_shows_trusted_settles_its_step() {
    let (me, p) = (peer(), peer());
    let listing = |m: &mut UiModel| {
        m.trust_settings_mut().read(Ok(TrustList {
            local_peer: Some(me.clone()),
            allowed: vec![TrustRow::added_here(p.clone())],
        }));
        let _ = m.peers_turn();
    };

    let mut m = UiModel::new();
    let _ = input(&mut m, PeersInput::Opened);
    m.trust_settings_mut().read(Err(TrustProblem::Unavailable));
    m.addresses_read(Ok(list(&[added(&p)])));
    assert_eq!(
        input(&mut m, PeersInput::TrustRow(at(&p))),
        vec![Intent::ReadTrust]
    );
    listing(&mut m);
    assert!(!m.peers().add_open(), "decided by the read: closed");
    assert_eq!(focus(&m), Some(PeersFocus::Row(at(&p))));

    // The add answered before the opening trust read.
    let mut m = UiModel::new();
    let _ = input(&mut m, PeersInput::Opened);
    m.addresses_read(Ok(list(&[])));
    let _ = input(&mut m, PeersInput::OpenAdd);
    let _ = input(&mut m, PeersInput::FieldChanged(at(&p)));
    let _ = input(&mut m, PeersInput::Add);
    m.addresses_added(
        &[at(&p)],
        answer(
            AddressOutcome::Added {
                peer: Some(p.clone()),
            },
            &[added(&p)],
        ),
    );
    assert_eq!(m.peers().blocks(m.trust_settings()).len(), 1);
    listing(&mut m);
    assert!(!m.peers().add_open(), "the opening read decided it");
}

/// Two rows name one peer: the trust step a row's Trust opens returns
/// focus to that row, not the other -- here the newest, shown first and
/// last in the runtime's order (§8).
#[test]
fn a_rows_trust_returns_focus_to_that_row() {
    let (me, p) = (peer(), peer());
    let mut second = added(&p);
    second.address = format!("/ip4/192.168.1.21/tcp/4001/p2p/{}", p.as_str());
    let mut m = opened(&me, &[], &[added(&p), second.clone()]);
    let rows = m.peers().rows(m.trust_settings());
    assert_eq!(rows[0].address, second.address, "newest first");
    let _ = input(&mut m, PeersInput::TrustRow(second.address.clone()));
    let _ = input(&mut m, PeersInput::NotNow(p.clone()));
    assert_eq!(
        focus(&m),
        Some(PeersFocus::Row(second.address)),
        "the row shown first, whose Trust it was"
    );
}

/// An Undo answered as added whose list could not be read back focuses
/// the restored row once a read lists it -- not before, when no such row
/// is drawn.
#[test]
fn an_undo_restored_unread_focuses_its_row_once_read() {
    let (me, a, b) = (peer(), peer(), peer());
    let mut m = opened(&me, &[], &[added(&a), added(&b)]);
    let _ = input(&mut m, PeersInput::Remove(at(&a)));
    m.address_removed(&at(&a), answer(AddressOutcome::Removed, &[added(&b)]));
    let _ = input(&mut m, PeersInput::Undo);
    let before = m.peers().focus().1;
    m.addresses_added(
        &[at(&a)],
        Ok(AddressAnswer {
            outcome: AddressOutcome::Added {
                peer: Some(a.clone()),
            },
            list: Err(AddressProblem::Unavailable),
        }),
    );
    assert_eq!(m.peers().focus().1, before, "no row to focus yet");
    assert_eq!(m.peers_turn(), Some(Intent::ReadAddresses));
    m.addresses_read(Ok(list(&[added(&a), added(&b)])));
    assert_eq!(focus(&m), Some(PeersFocus::Row(at(&a))));
}

/// A trust step opened while the trust line's Try again is on its way
/// keeps its focus when that read answers: the title is the page's.
#[test]
fn a_trust_retry_answered_under_a_trust_step_keeps_its_focus() {
    let (me, p) = (peer(), peer());
    let mut m = UiModel::new();
    let _ = input(&mut m, PeersInput::Opened);
    m.trust_settings_mut().read(Err(TrustProblem::Unavailable));
    m.addresses_read(Ok(list(&[added(&p)])));
    assert_eq!(
        input(&mut m, PeersInput::TrustReadAgain),
        vec![Intent::ReadTrust]
    );
    let _ = input(&mut m, PeersInput::TrustRow(at(&p)));
    m.trust_settings_mut().read(Ok(TrustList {
        local_peer: Some(me),
        allowed: Vec::new(),
    }));
    let _ = m.peers_turn();
    assert_eq!(focus(&m), Some(PeersFocus::Block(p)));
}

/// A restored row parked for focus is dropped with the list a failed
/// read takes away: the list's Try again that succeeds then goes to
/// Peers' title, as on opening (§8), not to that row.
#[test]
fn a_parked_restored_row_gives_way_to_the_lists_try_again() {
    let (me, a, b) = (peer(), peer(), peer());
    let mut m = opened(&me, &[], &[added(&a), added(&b)]);
    let _ = input(&mut m, PeersInput::Remove(at(&a)));
    m.address_removed(&at(&a), answer(AddressOutcome::Removed, &[added(&b)]));
    let _ = input(&mut m, PeersInput::Undo);
    m.addresses_added(
        &[at(&a)],
        Ok(AddressAnswer {
            outcome: AddressOutcome::Added {
                peer: Some(a.clone()),
            },
            list: Err(AddressProblem::Unavailable),
        }),
    );
    assert_eq!(m.peers_turn(), Some(Intent::ReadAddresses));
    m.addresses_read(Err(AddressProblem::Unavailable));
    assert_eq!(focus(&m), Some(PeersFocus::ListProblem));
    assert_eq!(
        input(&mut m, PeersInput::ReadAgain),
        vec![Intent::ReadAddresses]
    );
    m.addresses_read(Ok(list(&[added(&a), added(&b)])));
    assert_eq!(focus(&m), Some(PeersFocus::Title));
}

/// The add page's one closing snackbar says what step one did (§5.3):
/// an add that added nothing closes on its own unchanged line, with no
/// step two or after Not now; an add read back as checked closes on the
/// checked line; never "added" unless it read so.
#[test]
fn the_closing_snackbar_says_what_the_add_did() {
    let (me, t, u) = (peer(), peer(), peer());
    // Every line already there, its peer trusted: no step two.
    let mut m = opened(&me, std::slice::from_ref(&t), &[added(&t)]);
    let _ = input(&mut m, PeersInput::OpenAdd);
    let _ = input(&mut m, PeersInput::FieldChanged(at(&t)));
    let _ = input(&mut m, PeersInput::Add);
    m.addresses_added(&[at(&t)], answer(AddressOutcome::Unchanged, &[added(&t)]));
    assert!(!m.peers().add_open());
    assert_eq!(
        m.peers().snack().0,
        Some(&PeersSnack::AddedUnchanged { lines: 1 })
    );

    // Already there, its peer not trusted: Not now closes on the same.
    let mut m = opened(&me, &[], &[added(&u)]);
    let _ = input(&mut m, PeersInput::OpenAdd);
    let _ = input(&mut m, PeersInput::FieldChanged(at(&u)));
    let _ = input(&mut m, PeersInput::Add);
    m.addresses_added(&[at(&u)], answer(AddressOutcome::Unchanged, &[added(&u)]));
    let _ = input(&mut m, PeersInput::NotNow(u.clone()));
    assert_eq!(
        m.peers().snack().0,
        Some(&PeersSnack::AddedUnchanged { lines: 1 })
    );

    // A lost answer read back as listed: checked, not "added".
    let mut m = opened(&me, std::slice::from_ref(&t), &[]);
    let _ = input(&mut m, PeersInput::OpenAdd);
    let _ = input(&mut m, PeersInput::FieldChanged(at(&t)));
    let _ = input(&mut m, PeersInput::Add);
    m.addresses_added(
        &[at(&t)],
        Err(AddressChangeFailure::Unconfirmed(
            AddressProblem::Unavailable,
        )),
    );
    assert_eq!(m.peers_turn(), Some(Intent::ReadAddresses));
    m.addresses_read(Ok(list(&[added(&t)])));
    assert!(!m.peers().add_open());
    assert_eq!(
        m.peers().snack().0,
        Some(&PeersSnack::AddedChecked { lines: 1 })
    );
}

/// A row naming this device reads as this device's own address, with no
/// trust state and no Trust, whatever the trust list says -- read or
/// unread -- and its Trust opens no step (§5.2, §5.3).
#[test]
fn this_devices_own_row_offers_no_trust() {
    let me = peer();
    let state = |m: &UiModel| m.peers().rows(m.trust_settings())[0].state;
    let mut m = opened(&me, &[], &[added(&me)]);
    assert_eq!(state(&m), RowState::ThisDevice);
    assert!(input(&mut m, PeersInput::TrustRow(at(&me))).is_empty());
    assert!(!m.peers().add_open(), "no trust step for this device");
    let _ = input(&mut m, PeersInput::Opened);
    m.trust_settings_mut().read(Err(TrustProblem::Unavailable));
    assert_eq!(state(&m), RowState::ThisDevice, "trust unread too");
}

/// A row whose peer a step-two Trust was just answered as made for reads
/// Trusted though the trust list is not read back yet (§5.2), and the
/// list read back speaks for it from then on.
#[test]
fn a_row_trusted_from_this_page_reads_trusted_before_the_read_back() {
    let (me, them) = (peer(), peer());
    let state = |m: &UiModel| m.peers().rows(m.trust_settings())[0].state;
    let mut m = opened(&me, &[], &[]);
    let _ = input(&mut m, PeersInput::OpenAdd);
    let _ = input(&mut m, PeersInput::FieldChanged(at(&them)));
    let _ = input(&mut m, PeersInput::Add);
    m.addresses_added(
        &[at(&them)],
        answer(
            AddressOutcome::Added {
                peer: Some(them.clone()),
            },
            &[added(&them)],
        ),
    );
    let _ = input(&mut m, PeersInput::Trust(them.clone()));
    m.trust_settings_mut().set(
        TrustChange {
            peer: them.clone(),
            allowed: true,
        },
        Err(TrustSetFailure::MadeNotReadBack(TrustProblem::Unavailable)),
    );
    let _ = m.peers_turn();
    assert!(!m.peers().add_open());
    assert_eq!(state(&m), RowState::Trusted, "just confirmed here");
    assert_eq!(
        m.trust_settings_mut().take_reread(),
        Some(Intent::ReadTrust)
    );
    // Revoked elsewhere meanwhile: the list read back is the word.
    m.trust_settings_mut().read(Ok(TrustList {
        local_peer: Some(me),
        allowed: Vec::new(),
    }));
    let _ = m.peers_turn();
    assert_eq!(state(&m), RowState::NeedsTrust);
    // And a later failed read leaves it unknown, never Trusted again.
    m.trust_settings_mut().read(Err(TrustProblem::Unavailable));
    let _ = m.peers_turn();
    assert_eq!(state(&m), RowState::TrustUnknown);
}

/// The trust line's Try again answered with a failure no retry mends --
/// not permitted, or incompatible -- leaves no Try again drawn, so focus
/// goes to the line that says why (§8), never to the gone control.
#[test]
fn a_trust_retry_refused_focuses_the_line() {
    let p = peer();
    for refused in [TrustProblem::NotPermitted, TrustProblem::Incompatible] {
        let mut m = UiModel::new();
        let _ = input(&mut m, PeersInput::Opened);
        m.trust_settings_mut().read(Err(TrustProblem::Unavailable));
        m.addresses_read(Ok(list(&[added(&p)])));
        assert_eq!(
            input(&mut m, PeersInput::TrustReadAgain),
            vec![Intent::ReadTrust]
        );
        m.trust_settings_mut().read(Err(refused));
        let _ = m.peers_turn();
        assert_eq!(focus(&m), Some(PeersFocus::TrustLine), "{refused:?}");
    }
}

/// With no trust read ever answered, the session's `PeerId` still names
/// this device's own row: `ThisDevice`, and no trust step from it.
#[test]
fn this_device_is_known_from_the_session_without_trust() {
    let me = peer();
    let mut m = UiModel::new();
    let _ = input(&mut m, PeersInput::Opened);
    m.trust_settings_mut().read(Err(TrustProblem::Unavailable));
    m.this_device(me.clone());
    m.addresses_read(Ok(list(&[added(&me)])));
    assert!(m.trust_settings().list().is_none(), "trust never read");
    assert_eq!(
        m.peers().rows(m.trust_settings())[0].state,
        RowState::ThisDevice
    );
    assert!(input(&mut m, PeersInput::TrustRow(at(&me))).is_empty());
    assert!(!m.peers().add_open());
}

/// Unreadable Peers (§5.2, §8): Try again reads both lists while trust
/// is unread; a Try again that fails -- barred or not -- puts focus on
/// the problem line; a failed opening read leaves it on the title.
#[test]
fn unreadable_peers_try_again_focus_and_reads() {
    let me = peer();
    let mut m = UiModel::new();
    let _ = input(&mut m, PeersInput::Opened);
    m.trust_settings_mut().read(Err(TrustProblem::Unavailable));
    m.addresses_read(Err(AddressProblem::Unavailable));
    assert_eq!(
        focus(&m),
        Some(PeersFocus::Title),
        "the opening read failing"
    );
    assert_eq!(
        input(&mut m, PeersInput::ReadAgain),
        vec![Intent::ReadAddresses, Intent::ReadTrust]
    );
    m.addresses_read(Err(AddressProblem::NotPermitted));
    assert_eq!(focus(&m), Some(PeersFocus::ListProblem), "barred retry");

    // A kept list whose opening read fails: focus stays on the title.
    let mut m = opened(&me, &[], &[]);
    let _ = input(&mut m, PeersInput::Opened);
    m.addresses_read(Err(AddressProblem::Unavailable));
    assert_eq!(focus(&m), Some(PeersFocus::Title));
    let _ = input(&mut m, PeersInput::ReadAgain);
    m.addresses_read(Err(AddressProblem::Unavailable));
    assert_eq!(focus(&m), Some(PeersFocus::ListProblem), "failed retry");
}

/// Step two's focus (§8): Trust pressed goes to the block's waiting
/// line while its answer is awaited; unconfirmed, to its state line; with nothing
/// undecided while another Trust is awaited, to Done; and a Trust made
/// never sends focus to an earlier block's problem line.
#[test]
fn step_two_focus_follows_each_blocks_own_answer() {
    let (me, a, b) = (peer(), peer(), peer());
    let two = vec![at(&a), at(&b)];
    let start = || {
        let mut m = opened(&me, &[], &[]);
        let _ = input(&mut m, PeersInput::OpenAdd);
        let _ = input(&mut m, PeersInput::ScanPressed(ScanControl::Camera));
        let _ = input(&mut m, PeersInput::Scanned(two.join("\n")));
        m.addresses_added(
            &two,
            answer(
                AddressOutcome::Added { peer: None },
                &[added(&a), added(&b)],
            ),
        );
        m
    };
    let change = |p: &TransportIdentity| TrustChange {
        peer: p.clone(),
        allowed: true,
    };

    let mut m = start();
    let _ = input(&mut m, PeersInput::Trust(b.clone()));
    assert_eq!(
        focus(&m),
        Some(PeersFocus::BlockState(b.clone())),
        "awaited: its waiting line"
    );
    assert_eq!(
        m.peers().blocks(m.trust_settings())[1].state,
        BlockState::Trusting
    );
    let _ = input(&mut m, PeersInput::NotNow(a.clone()));
    assert_eq!(
        focus(&m),
        Some(PeersFocus::Done),
        "none undecided, B awaited"
    );
    m.trust_settings_mut().set(
        change(&b),
        Err(TrustSetFailure::Unconfirmed(TrustProblem::Unavailable)),
    );
    let _ = m.peers_turn();
    assert_eq!(
        focus(&m),
        Some(PeersFocus::BlockState(b.clone())),
        "unconfirmed"
    );

    // B's Trust fails, then A's is made: A's next is B's title.
    let mut m = start();
    let _ = input(&mut m, PeersInput::Trust(b.clone()));
    m.trust_settings_mut().set(
        change(&b),
        Err(TrustSetFailure::NotMade(TrustProblem::Unavailable)),
    );
    let _ = m.peers_turn();
    assert_eq!(focus(&m), Some(PeersFocus::BlockProblem(b.clone())));
    let _ = input(&mut m, PeersInput::Trust(a.clone()));
    m.trust_settings_mut().set(
        change(&a),
        Ok(TrustList {
            local_peer: Some(me.clone()),
            allowed: vec![TrustRow::added_here(a.clone())],
        }),
    );
    let _ = m.peers_turn();
    assert_eq!(
        focus(&m),
        Some(PeersFocus::Block(b.clone())),
        "never B's old problem"
    );

    // Not now on a block whose Trust was pressed keeps its last line,
    // and its Trust (§5.3): A still undecided keeps the page open.
    let mut m = start();
    let _ = input(&mut m, PeersInput::Trust(b.clone()));
    m.trust_settings_mut().set(
        change(&b),
        Err(TrustSetFailure::NotMade(TrustProblem::Unavailable)),
    );
    let _ = m.peers_turn();
    let _ = input(&mut m, PeersInput::NotNow(b.clone()));
    let blocks = m.peers().blocks(m.trust_settings());
    assert_eq!(blocks[1].peer, b);
    assert_eq!(blocks[1].state, BlockState::Later);
    assert_eq!(
        blocks[1].problem,
        Some(BlockProblem::Trust(TrustProblem::Unavailable)),
        "its last line stands"
    );
}

/// A Try again of an unknown change that writes nothing leaves it
/// unknown (§5.7): the snackbar stays, never "still removed" or "still
/// in the list", and focus stays on its Try again.
#[test]
fn an_unknown_change_stays_unknown_after_a_retry_that_writes_nothing() {
    let (me, a, b) = (peer(), peer(), peer());
    let lost = || {
        Err(AddressChangeFailure::Unconfirmed(
            AddressProblem::Unavailable,
        ))
    };
    let not_written = || Err(AddressChangeFailure::NotMade(AddressProblem::Unavailable));

    let mut m = opened(&me, &[], &[added(&a), added(&b)]);
    let _ = input(&mut m, PeersInput::Remove(at(&a)));
    m.address_removed(&at(&a), lost());
    let _ = m.peers_turn();
    m.addresses_read(Err(AddressProblem::Unavailable));
    assert_eq!(
        m.peers().snack().0,
        Some(&PeersSnack::RemoveUnknown { address: at(&a) })
    );
    let said = m.peers().snack().1;
    let _ = input(&mut m, PeersInput::TryAgain);
    let back = m.peers().read_back().1;
    m.address_removed(&at(&a), not_written());
    assert_eq!(
        m.peers().snack().0,
        Some(&PeersSnack::RemoveUnknown { address: at(&a) })
    );
    assert_ne!(
        m.peers().snack().1,
        said,
        "said again, for the screen reader"
    );
    assert!(m.peers().read_back().1 > back, "its own read back, anew");
    assert_eq!(landed(&m), Some(PeersFocus::SnackAction));

    let mut m = opened(&me, &[], &[added(&a), added(&b)]);
    let _ = input(&mut m, PeersInput::Remove(at(&a)));
    m.address_removed(&at(&a), answer(AddressOutcome::Removed, &[added(&b)]));
    let _ = input(&mut m, PeersInput::Undo);
    m.addresses_added(&[at(&a)], lost());
    let _ = m.peers_turn();
    m.addresses_read(Err(AddressProblem::Unavailable));
    assert_eq!(
        m.peers().snack().0,
        Some(&PeersSnack::UndoUnknown { address: at(&a) })
    );
    let _ = input(&mut m, PeersInput::TryAgain);
    m.addresses_added(&[at(&a)], not_written());
    assert_eq!(
        m.peers().snack().0,
        Some(&PeersSnack::UndoUnknown { address: at(&a) })
    );
}

/// A focus target not drawn because Peers became unreadable meanwhile
/// goes to the problem line (§8): here a decided step two whose list a
/// failed re-read took away.
#[test]
fn a_target_gone_with_the_list_focuses_the_problem_line() {
    let (me, t) = (peer(), peer());
    let mut m = opened(&me, &[], &[]);
    let _ = input(&mut m, PeersInput::OpenAdd);
    let _ = input(&mut m, PeersInput::FieldChanged(at(&t)));
    let _ = input(&mut m, PeersInput::Add);
    m.addresses_added(
        &[at(&t)],
        Ok(AddressAnswer {
            outcome: AddressOutcome::Added {
                peer: Some(t.clone()),
            },
            list: Err(AddressProblem::Unavailable),
        }),
    );
    assert_eq!(m.peers_turn(), Some(Intent::ReadAddresses));
    m.addresses_read(Err(AddressProblem::Unavailable));
    let _ = input(&mut m, PeersInput::NotNow(t));
    assert!(!m.peers().add_open());
    assert_eq!(focus(&m), Some(PeersFocus::ListProblem));
}

/// With both the session's and the trust list's `PeerId` known, the
/// session's names this device's row: it is the one a ready session
/// gave, and the list as kept could be from a read before it.
#[test]
fn the_sessions_peer_id_names_this_device_over_the_trust_lists() {
    let (me, other) = (peer(), peer());
    // The trust list as read names `other` as local; the session, `me`.
    let mut m = opened(&other, &[], &[added(&me), added(&other)]);
    m.this_device(me.clone());
    let states: Vec<(String, RowState)> = m
        .peers()
        .rows(m.trust_settings())
        .into_iter()
        .map(|r| (r.address, r.state))
        .collect();
    assert!(
        states.contains(&(at(&me), RowState::ThisDevice)),
        "{states:?}"
    );
    assert!(
        states.contains(&(at(&other), RowState::NeedsTrust)),
        "{states:?}"
    );
}

/// An add left unknown -- its answer lost, its read back failed -- stays
/// unknown when Add again on the same line writes nothing, said again;
/// an add of another line that writes nothing says so of itself (§5.7).
#[test]
fn an_unknown_add_stays_unknown_after_a_retry_that_writes_nothing() {
    let (me, a, b) = (peer(), peer(), peer());
    let not_written = || Err(AddressChangeFailure::NotMade(AddressProblem::Unavailable));
    let mut m = opened(&me, &[], &[]);
    let _ = input(&mut m, PeersInput::OpenAdd);
    let _ = input(&mut m, PeersInput::FieldChanged(at(&a)));
    let _ = input(&mut m, PeersInput::Add);
    m.addresses_added(
        &[at(&a)],
        Err(AddressChangeFailure::Unconfirmed(
            AddressProblem::Unavailable,
        )),
    );
    assert_eq!(m.peers_turn(), Some(Intent::ReadAddresses));
    m.addresses_read(Err(AddressProblem::Unavailable));
    assert_eq!(
        m.peers().add_page_note(),
        Some(&AddNote::Unknown { lines: 1 })
    );
    let said = m.peers().add_note_said().1;

    assert_eq!(
        input(&mut m, PeersInput::Add),
        vec![Intent::AddAddresses(vec![at(&a)])]
    );
    m.addresses_added(&[at(&a)], not_written());
    assert_eq!(
        m.peers().add_page_note(),
        Some(&AddNote::Unknown { lines: 1 }),
        "never AddFailed: the first add may have landed"
    );
    assert_ne!(m.peers().add_note_said().1, said, "said again");
    assert_eq!(focus(&m), Some(PeersFocus::AddButton));

    let _ = input(&mut m, PeersInput::FieldChanged(at(&b)));
    let _ = input(&mut m, PeersInput::Add);
    m.addresses_added(&[at(&b)], not_written());
    assert_eq!(
        m.peers().add_page_note(),
        Some(&AddNote::Failed),
        "of itself"
    );
}

/// The unknown stays with the change, not the snackbar (§5.7): a Try
/// again whose snackbar closed -- timed out, or swiped away -- before its
/// answer wrote nothing still says the change is unknown, shown anew,
/// focus on its Try again; for an Undo as for a removal.
#[test]
fn an_unknown_change_outlives_its_snackbar_closing_mid_retry() {
    let (me, a, b) = (peer(), peer(), peer());
    let lost = || {
        Err(AddressChangeFailure::Unconfirmed(
            AddressProblem::Unavailable,
        ))
    };
    let not_written = || Err(AddressChangeFailure::NotMade(AddressProblem::Unavailable));

    let mut m = opened(&me, &[], &[added(&a), added(&b)]);
    let _ = input(&mut m, PeersInput::Remove(at(&a)));
    m.address_removed(&at(&a), answer(AddressOutcome::Removed, &[added(&b)]));
    let _ = input(&mut m, PeersInput::Undo);
    m.addresses_added(&[at(&a)], lost());
    let _ = m.peers_turn();
    m.addresses_read(Err(AddressProblem::Unavailable));
    let _ = input(&mut m, PeersInput::TryAgain);
    let _ = input(&mut m, PeersInput::SnackClosed { from_action: false });
    assert_eq!(m.peers().snack().0, None, "closed mid-retry");
    m.addresses_added(&[at(&a)], not_written());
    assert_eq!(
        m.peers().snack().0,
        Some(&PeersSnack::UndoUnknown { address: at(&a) }),
        "never UndoFailed"
    );
    assert_eq!(focus(&m), Some(PeersFocus::SnackAction));

    let mut m = opened(&me, &[], &[added(&a), added(&b)]);
    let _ = input(&mut m, PeersInput::Remove(at(&a)));
    m.address_removed(&at(&a), lost());
    let _ = m.peers_turn();
    m.addresses_read(Err(AddressProblem::Unavailable));
    let _ = input(&mut m, PeersInput::TryAgain);
    let _ = input(&mut m, PeersInput::SnackClosed { from_action: false });
    m.address_removed(&at(&a), not_written());
    assert_eq!(
        m.peers().snack().0,
        Some(&PeersSnack::RemoveUnknown { address: at(&a) }),
        "never RemoveFailed"
    );

    // Until a read shows it: the list read back lists the row, so it is
    // known again, and a removal that writes nothing says so.
    let _ = input(&mut m, PeersInput::SnackClosed { from_action: false });
    assert_eq!(m.peers_turn(), Some(Intent::ReadAddresses));
    m.addresses_read(Ok(list(&[added(&a), added(&b)])));
    let _ = input(&mut m, PeersInput::Remove(at(&a)));
    m.address_removed(&at(&a), not_written());
    assert_eq!(
        m.peers().snack().0,
        Some(&PeersSnack::RemoveFailed { address: at(&a) }),
        "known again after the read"
    );
}

/// A block whose Trust was left unknown keeps that line when its Trust
/// again writes nothing, focus on it (§5.7); never the Trust page's
/// "Nothing was changed".
#[test]
fn an_unknown_trust_stays_unknown_after_a_retry_that_writes_nothing() {
    let (me, them) = (peer(), peer());
    let mut m = opened(&me, &[], &[]);
    let _ = input(&mut m, PeersInput::OpenAdd);
    let _ = input(&mut m, PeersInput::FieldChanged(at(&them)));
    let _ = input(&mut m, PeersInput::Add);
    m.addresses_added(
        &[at(&them)],
        answer(
            AddressOutcome::Added {
                peer: Some(them.clone()),
            },
            &[added(&them)],
        ),
    );
    let change = TrustChange {
        peer: them.clone(),
        allowed: true,
    };
    let _ = input(&mut m, PeersInput::Trust(them.clone()));
    m.trust_settings_mut().set(
        change.clone(),
        Err(TrustSetFailure::Unconfirmed(TrustProblem::Unavailable)),
    );
    let _ = m.peers_turn();
    assert_eq!(
        m.trust_settings_mut().take_reread(),
        Some(Intent::ReadTrust)
    );
    m.trust_settings_mut().read(Err(TrustProblem::Unavailable));
    let _ = m.peers_turn();
    assert_eq!(
        m.peers().blocks(m.trust_settings())[0].problem,
        Some(BlockProblem::Unknown)
    );

    let _ = input(&mut m, PeersInput::Trust(them.clone()));
    m.trust_settings_mut().set(
        change,
        Err(TrustSetFailure::NotMade(TrustProblem::Unavailable)),
    );
    let _ = m.peers_turn();
    assert_eq!(
        m.peers().blocks(m.trust_settings())[0].problem,
        Some(BlockProblem::Unknown),
        "still unknown: the first Trust may have landed"
    );
    assert_eq!(focus(&m), Some(PeersFocus::BlockProblem(them.clone())));

    // Refused is an answer, not a no-write: it says so.
    let _ = input(&mut m, PeersInput::Trust(them.clone()));
    m.trust_settings_mut().set(
        TrustChange {
            peer: them.clone(),
            allowed: true,
        },
        Err(TrustSetFailure::NotMade(TrustProblem::Refused)),
    );
    let _ = m.peers_turn();
    assert_eq!(
        m.peers().blocks(m.trust_settings())[0].problem,
        Some(BlockProblem::Trust(TrustProblem::Refused))
    );
}

/// While a Trust on a `PeerId` is pending -- its answer lost, no read that
/// started after it has succeeded -- a Trust on it that writes nothing,
/// wherever it is made, is a retry of an unknown change and reads
/// unknown (§5.3, §5.7). Another peer's not-written Trust says so.
#[test]
fn a_rows_trust_after_a_lost_trust_on_its_peer_is_unknown() {
    let (me, p, q) = (peer(), peer(), peer());
    let mut m = opened(&me, &[], &[added(&p), added(&q)]);
    // The Trust page's change for P was lost, its read back failed.
    m.trust_settings_mut().set(
        TrustChange {
            peer: p.clone(),
            allowed: true,
        },
        Err(TrustSetFailure::Unconfirmed(TrustProblem::Unavailable)),
    );
    let _ = m.trust_settings_mut().take_reread();
    m.trust_settings_mut().read(Err(TrustProblem::Unavailable));
    assert!(
        m.trust_settings().is_pending(&p),
        "pending: lost, not read back"
    );

    let _ = input(&mut m, PeersInput::TrustRow(at(&p)));
    let _ = input(&mut m, PeersInput::Trust(p.clone()));
    m.trust_settings_mut().set(
        TrustChange {
            peer: p.clone(),
            allowed: true,
        },
        Err(TrustSetFailure::NotMade(TrustProblem::Unavailable)),
    );
    let _ = m.peers_turn();
    assert_eq!(
        m.peers().blocks(m.trust_settings())[0].problem,
        Some(BlockProblem::Unknown),
        "still unknown"
    );

    // Q's not-written Trust is no retry: it says so of itself.
    let _ = input(&mut m, PeersInput::NotNow(p.clone()));
    let _ = input(&mut m, PeersInput::TrustRow(at(&q)));
    let _ = input(&mut m, PeersInput::Trust(q.clone()));
    m.trust_settings_mut().set(
        TrustChange {
            peer: q.clone(),
            allowed: true,
        },
        Err(TrustSetFailure::NotMade(TrustProblem::Unavailable)),
    );
    let _ = m.peers_turn();
    assert_eq!(
        m.peers().blocks(m.trust_settings())[0].problem,
        Some(BlockProblem::Trust(TrustProblem::Unavailable))
    );
}

/// A read ends only the Trusts sent before it started: one on its way
/// when a Trust was lost leaves that Trust pending; one started after
/// ends it (§5.3).
#[test]
fn a_read_ends_only_the_trusts_sent_before_it() {
    let (me, p) = (peer(), peer());
    let mut m = opened(&me, &[], &[added(&p)]);
    let t = m.trust_settings_mut();
    assert_eq!(t.opened(), Some(Intent::ReadTrust), "a read on its way");
    let change = t.propose_allow_of(&p).expect("proposed");
    assert_eq!(
        t.confirm(&change),
        Some(Intent::SetTrust(change.clone())),
        "sent while the read is on its way"
    );
    t.set(
        change,
        Err(TrustSetFailure::Unconfirmed(TrustProblem::Unavailable)),
    );
    let empty = || {
        Ok(TrustList {
            local_peer: None,
            allowed: Vec::new(),
        })
    };
    t.read(empty());
    assert!(
        t.is_pending(&p),
        "that read started before the Trust was lost"
    );
    assert_eq!(t.opened(), Some(Intent::ReadTrust));
    t.read(empty());
    assert!(!t.is_pending(&p), "a read started after it ends it");

    // Lost again, then a Trust answered as made: known, no longer pending.
    let lose = |t: &mut interweave_human_ui_model::TrustSettings, answer| {
        let change = t.propose_allow_of(&p).expect("proposed");
        let _ = t.confirm(&change);
        t.set(change, answer);
    };
    lose(
        t,
        Err(TrustSetFailure::Unconfirmed(TrustProblem::Unavailable)),
    );
    assert!(t.is_pending(&p));
    lose(
        t,
        Err(TrustSetFailure::MadeNotReadBack(TrustProblem::Unavailable)),
    );
    assert!(!t.is_pending(&p), "answered as made");
}

/// The contact names on a row's `PeerId` (§5.2): every contact of the
/// identity in front with a route on it, one name each, in the contacts'
/// one order (`contact_order`, human-client-ui.md section 3), and none
/// for another `PeerId`. Mutation: the lowercase-then-exact-name order
/// this replaced puts "Ben" before "ben" and "Åke" last.
#[test]
fn a_rows_contact_names_are_every_contact_on_its_peer_in_order() {
    use interweave_human_ui_model::{ContactView, RouteView};
    let (p, q) = (peer(), peer());
    let contact = |id: &str, name: &str, on: &TransportIdentity, endpoint: &str| ContactView {
        contact_id: id.to_owned(),
        name: name.to_owned(),
        name_from_card: true,
        name_at: None,
        photo_from_card: None,
        photo_at: None,
        photo: None,
        routes: vec![RouteView {
            peer: on.clone(),
            endpoint: endpoint_id(endpoint),
            fingerprint: None,
        }],
    };
    let mut m = UiModel::new();
    m.contacts_listed(vec![
        contact("1", "zoe", &p, "work"),
        contact("2", "Smith, John", &p, "home"),
        contact("3", "Alice", &q, "home"),
        contact("4", "Mum and Dad", &p, "family"),
        contact("5", "Ben", &p, "b1"),
        contact("6", "Åke", &p, "a"),
        contact("7", "ben", &p, "b2"),
    ]);
    assert_eq!(
        m.contact_names_on(&p),
        ["Åke", "ben", "Ben", "Mum and Dad", "Smith, John", "zoe"]
    );
    assert_eq!(m.contact_names_on(&q), vec!["Alice".to_owned()]);
    assert!(m.contact_names_on(&peer()).is_empty());
}

/// Focus after a removal skips a neighbour the list read back no longer
/// has -- another administrator removed it meanwhile -- for the nearest
/// row still there, else Add an address (§8).
#[test]
fn focus_after_a_removal_skips_rows_removed_elsewhere() {
    let (me, a, b, c) = (peer(), peer(), peer(), peer());
    // Shown C, B, A. B is removed; A went too, elsewhere.
    let mut m = opened(&me, &[], &[added(&a), added(&b), added(&c)]);
    let _ = input(&mut m, PeersInput::Remove(at(&b)));
    m.address_removed(&at(&b), answer(AddressOutcome::Removed, &[added(&c)]));
    assert_eq!(landed(&m), Some(PeersFocus::Row(at(&c))), "A is gone: C");

    let mut m = opened(&me, &[], &[added(&a), added(&b), added(&c)]);
    let _ = input(&mut m, PeersInput::Remove(at(&b)));
    m.address_removed(&at(&b), answer(AddressOutcome::Removed, &[]));
    assert_eq!(landed(&m), Some(PeersFocus::AddAddress), "none left");
}

/// Any list read that succeeds is the runtime's word and ends what was
/// unknown (§5.7, "until a read shows it"): a read back that shows an
/// add not made, or a list that came with another row's answer. A retry
/// that writes nothing after it says not written.
#[test]
fn a_read_that_shows_it_ends_an_unknown_change() {
    let (me, a, b) = (peer(), peer(), peer());
    let lost = || {
        Err(AddressChangeFailure::Unconfirmed(
            AddressProblem::Unavailable,
        ))
    };
    let not_written = || Err(AddressChangeFailure::NotMade(AddressProblem::Unavailable));

    // An add: unknown, then lost again with a read back that does not
    // list it, then a retry that writes nothing.
    let mut m = opened(&me, &[], &[]);
    let _ = input(&mut m, PeersInput::OpenAdd);
    let _ = input(&mut m, PeersInput::FieldChanged(at(&a)));
    let _ = input(&mut m, PeersInput::Add);
    m.addresses_added(&[at(&a)], lost());
    let _ = m.peers_turn();
    m.addresses_read(Err(AddressProblem::Unavailable));
    assert_eq!(
        m.peers().add_page_note(),
        Some(&AddNote::Unknown { lines: 1 })
    );
    let _ = input(&mut m, PeersInput::Add);
    m.addresses_added(&[at(&a)], lost());
    let _ = m.peers_turn();
    m.addresses_read(Ok(list(&[])));
    assert_eq!(m.peers().add_page_note(), Some(&AddNote::Failed));
    let _ = input(&mut m, PeersInput::Add);
    m.addresses_added(&[at(&a)], not_written());
    assert_eq!(
        m.peers().add_page_note(),
        Some(&AddNote::Failed),
        "the read showed it: not unknown"
    );

    // A removal: unknown, then another row's answer brings a list that
    // still has it, then a retry that writes nothing.
    let mut m = opened(&me, &[], &[added(&a), added(&b)]);
    let _ = input(&mut m, PeersInput::Remove(at(&a)));
    m.address_removed(&at(&a), lost());
    let _ = m.peers_turn();
    m.addresses_read(Err(AddressProblem::Unavailable));
    let _ = input(&mut m, PeersInput::Remove(at(&b)));
    m.address_removed(&at(&b), answer(AddressOutcome::Removed, &[added(&a)]));
    let _ = input(&mut m, PeersInput::Remove(at(&a)));
    m.address_removed(&at(&a), not_written());
    assert_eq!(
        m.peers().snack().0,
        Some(&PeersSnack::RemoveFailed { address: at(&a) }),
        "B's answer listed A: known not removed"
    );
}

/// Focus never goes to a row the list on show no longer has -- an Undo
/// answered added whose list read back lacks the row, another
/// administrator having removed it meanwhile: the row after its place
/// takes it, else Add an address (§8).
#[test]
fn focus_never_goes_to_a_row_the_list_no_longer_has() {
    let (me, a, b) = (peer(), peer(), peer());
    let mut m = opened(&me, &[], &[added(&a), added(&b)]);
    let _ = input(&mut m, PeersInput::Remove(at(&a)));
    m.address_removed(&at(&a), answer(AddressOutcome::Removed, &[added(&b)]));
    let _ = input(&mut m, PeersInput::Undo);
    m.addresses_added(
        &[at(&a)],
        answer(
            AddressOutcome::Added {
                peer: Some(a.clone()),
            },
            &[added(&b)],
        ),
    );
    assert_eq!(focus(&m), Some(PeersFocus::Row(at(&b))), "A is gone: B");

    let mut m = opened(&me, &[], &[added(&a)]);
    let _ = input(&mut m, PeersInput::Remove(at(&a)));
    m.address_removed(&at(&a), answer(AddressOutcome::Removed, &[]));
    let _ = input(&mut m, PeersInput::Undo);
    m.addresses_added(
        &[at(&a)],
        answer(
            AddressOutcome::Added {
                peer: Some(a.clone()),
            },
            &[],
        ),
    );
    assert_eq!(focus(&m), Some(PeersFocus::AddAddress), "no row at all");
}

/// A read decides an unknown change whichever way it shows it (§5.7): a
/// plain read listing an unknown add's line settles it as checked; one
/// lacking an unknown removal's address settles it as removed. A list
/// that came with another row's answer and shows the change made leaves
/// it unknown -- a retry that writes nothing then still says so, never a
/// not-written text whose claim the list contradicts.
#[test]
fn a_read_decides_an_unknown_change_either_way() {
    let (me, a, b) = (peer(), peer(), peer());
    let lost = || {
        Err(AddressChangeFailure::Unconfirmed(
            AddressProblem::Unavailable,
        ))
    };
    let not_written = || Err(AddressChangeFailure::NotMade(AddressProblem::Unavailable));

    // An add: unknown, then a plain read (a session ready again) lists it.
    let mut m = opened(&me, &[], &[]);
    let _ = input(&mut m, PeersInput::OpenAdd);
    let _ = input(&mut m, PeersInput::FieldChanged(at(&a)));
    let _ = input(&mut m, PeersInput::Add);
    m.addresses_added(&[at(&a)], lost());
    let _ = m.peers_turn();
    m.addresses_read(Err(AddressProblem::Unavailable));
    assert_eq!(m.read_addresses(), Some(Intent::ReadAddresses));
    m.addresses_read(Ok(list(&[added(&a)])));
    assert_eq!(
        m.peers().add_result(),
        Some(&AddResult::Checked { lines: 1 }),
        "the read showed it saved: checked"
    );

    // A removal: unknown, then a plain read lacks it: removed.
    let mut m = opened(&me, &[], &[added(&a), added(&b)]);
    let _ = input(&mut m, PeersInput::Remove(at(&a)));
    m.address_removed(&at(&a), lost());
    let _ = m.peers_turn();
    m.addresses_read(Err(AddressProblem::Unavailable));
    assert_eq!(m.read_addresses(), Some(Intent::ReadAddresses));
    m.addresses_read(Ok(list(&[added(&b)])));
    assert!(
        matches!(m.peers().snack().0, Some(PeersSnack::Removed { address, .. }) if *address == at(&a)),
        "{:?}",
        m.peers().snack().0
    );

    // A removal: unknown, its snackbar still up, then an add's answer
    // brings a list lacking it -- shown made, so not ended -- and the
    // snackbar's Try again that writes nothing stays unknown.
    let mut m = opened(&me, &[], &[added(&a), added(&b)]);
    let _ = input(&mut m, PeersInput::Remove(at(&a)));
    m.address_removed(&at(&a), lost());
    let _ = m.peers_turn();
    m.addresses_read(Err(AddressProblem::Unavailable));
    let _ = input(&mut m, PeersInput::OpenAdd);
    let other = format!("/ip4/192.168.1.30/tcp/4001/p2p/{}", b.as_str());
    let _ = input(&mut m, PeersInput::FieldChanged(other.clone()));
    let _ = input(&mut m, PeersInput::Add);
    m.addresses_added(
        &[other],
        answer(
            AddressOutcome::Refused(AddressRefused::Grammar),
            &[added(&b)],
        ),
    );
    let _ = input(&mut m, PeersInput::Close);
    assert_eq!(
        m.peers().snack().0,
        Some(&PeersSnack::RemoveUnknown { address: at(&a) })
    );
    assert_eq!(
        input(&mut m, PeersInput::TryAgain),
        vec![Intent::RemoveAddress(at(&a))]
    );
    m.address_removed(&at(&a), not_written());
    assert_eq!(
        m.peers().snack().0,
        Some(&PeersSnack::RemoveUnknown { address: at(&a) }),
        "never \"still in the list\": the last list lacked it"
    );
}

/// A row focus is judged against what is drawn when it is read: a read
/// that drops the row after the ask -- another administrator's removal,
/// read before the view draws -- sends focus to the row after its place
/// as last drawn, else the one before, else Add an address, as after a
/// Remove, and says why (`focus_row_gone`, §8). It covers every ask of a
/// row: a row's trust step closing, an Undo. A failed removal's menu is
/// no ask but where the removal's read back sends focus from its place
/// (§5.2): the read re-aims that read back the same way and asks no
/// focus (`landed`), the row gone after the person's act on it
/// (`read_back_row_gone`; ui-slint's
/// `a_failed_removals_row_a_read_drops_is_said_as_focus_moves`).
#[test]
fn a_row_focus_asked_before_a_read_lands_on_what_is_drawn() {
    let (me, a, b, c) = (peer(), peer(), peer(), peer());
    // Added rows show newest first: C, B, A.
    let rows = [added(&a), added(&b), added(&c)];
    // A row's trust step, closed after a read dropped its row: the row
    // after B's place, not the first shown.
    let mut m = opened(&me, &[], &rows);
    let _ = input(&mut m, PeersInput::TrustRow(at(&b)));
    m.addresses_read(Ok(list(&[added(&a), added(&c)])));
    let _ = input(&mut m, PeersInput::Close);
    assert_eq!(focus(&m), Some(PeersFocus::Row(at(&a))), "after B: A");
    assert!(m.peers().focus_row_gone(), "said gone");
    // The last row shown gone: the one before it.
    let mut m = opened(&me, &[], &rows);
    let _ = input(&mut m, PeersInput::TrustRow(at(&a)));
    m.addresses_read(Ok(list(&[added(&b), added(&c)])));
    let _ = input(&mut m, PeersInput::Close);
    assert_eq!(focus(&m), Some(PeersFocus::Row(at(&b))), "before A: B");
    // A row's trust step closed with its row still there says nothing.
    let mut m = opened(&me, &[], &rows);
    let _ = input(&mut m, PeersInput::TrustRow(at(&a)));
    let _ = input(&mut m, PeersInput::Close);
    assert_eq!(focus(&m), Some(PeersFocus::Row(at(&a))));
    assert!(!m.peers().focus_row_gone());

    // A failed removal's menu, its row dropped by a read after the
    // answer,
    // and its Try again failing once the row has gone.
    let mut m = opened(&me, &[], &rows);
    let _ = input(&mut m, PeersInput::Remove(at(&b)));
    m.address_removed(
        &at(&b),
        Err(AddressChangeFailure::NotMade(AddressProblem::Unavailable)),
    );
    assert_eq!(landed(&m), Some(PeersFocus::RowMenu(at(&b))));
    m.addresses_read(Ok(list(&[added(&a), added(&c)])));
    assert_eq!(landed(&m), Some(PeersFocus::Row(at(&a))), "read after");
    assert!(m.peers().read_back_row_gone(), "acted on, then dropped");
    let _ = input(&mut m, PeersInput::TryAgain);
    m.address_removed(
        &at(&b),
        Err(AddressChangeFailure::NotMade(AddressProblem::Unavailable)),
    );
    assert_eq!(landed(&m), Some(PeersFocus::Row(at(&a))), "asked after");

    // An Undo whose list read back lacks its row, which the Remove had
    // taken off the list drawn: the row keeps its place from before.
    let mut m = opened(&me, &[], &rows);
    let _ = input(&mut m, PeersInput::Remove(at(&b)));
    m.address_removed(
        &at(&b),
        answer(AddressOutcome::Removed, &[added(&a), added(&c)]),
    );
    let _ = input(&mut m, PeersInput::Undo);
    m.addresses_added(
        &[at(&b)],
        answer(
            AddressOutcome::Added {
                peer: Some(b.clone()),
            },
            &[added(&a), added(&c)],
        ),
    );
    assert_eq!(focus(&m), Some(PeersFocus::Row(at(&a))), "after B: A");
    assert!(m.peers().focus_row_gone());
}

/// A target the person did not act on, dropped by a read before focus
/// gets there, is moved on with no `PeerRowGoneAfterAct` (section 8's
/// first row-gone row is for a row acted on). The row after a removed
/// one is no focus asked but where the removal's read back sends focus
/// from its place (section 5.2): the read re-aims it at the drawn
/// neighbour, asking no focus and saying nothing. A focus ask the app
/// placed, an Undo refused's, is
/// `an_undo_refused_focus_is_placed_not_acted_on`. The control: an
/// Undo's row, acted on, is said.
#[test]
fn a_placed_focus_target_a_read_drops_is_not_said_as_acted_on() {
    let (me, a, b, c) = (peer(), peer(), peer(), peer());
    // Added rows show newest first: C, B, A.
    let mut m = opened(&me, &[], &[added(&a), added(&b), added(&c)]);
    let _ = input(&mut m, PeersInput::Remove(at(&b)));
    let asked = m.peers().focus().1;
    m.address_removed(
        &at(&b),
        answer(AddressOutcome::Removed, &[added(&a), added(&c)]),
    );
    assert_eq!(landed(&m), Some(PeersFocus::Row(at(&a))), "after B: A");
    m.addresses_read(Ok(list(&[added(&c)])));
    assert_eq!(
        landed(&m),
        Some(PeersFocus::Row(at(&c))),
        "A gone: on to the one before its place"
    );
    assert_eq!(m.peers().focus().1, asked, "no focus asked");
    assert!(
        !m.peers().read_back_row_gone(),
        "A was placed, not acted on"
    );

    let mut m = opened(&me, &[], &[added(&a), added(&b), added(&c)]);
    let _ = input(&mut m, PeersInput::Remove(at(&b)));
    m.address_removed(
        &at(&b),
        answer(AddressOutcome::Removed, &[added(&a), added(&c)]),
    );
    let _ = input(&mut m, PeersInput::Undo);
    m.addresses_added(
        &[at(&b)],
        answer(
            AddressOutcome::Added {
                peer: Some(b.clone()),
            },
            &[added(&a), added(&b), added(&c)],
        ),
    );
    assert_eq!(focus(&m), Some(PeersFocus::Row(at(&b))), "the Undo's row");
    m.addresses_read(Ok(list(&[added(&a), added(&c)])));
    assert!(m.peers().focus_row_gone(), "acted on, then dropped");
}

/// A removal left unknown is read again when its snackbar goes, and that
/// read is its read back (section 5.7): without the row, as Remove done,
/// the snackbar with Undo; with it, `RemoveFailed`. Focus is decided by
/// where it is when the read answers (section 8), which only the view
/// knows: the model asks for none and says where focus goes from that
/// row -- the row after it, else the one before, else Add an address;
/// or the row's menu button -- with nothing said of a row gone.
#[test]
fn a_removal_unknown_read_again_without_its_row_is_as_remove_done() {
    let (me, a, b, c) = (peer(), peer(), peer(), peer());
    for kept in [false, true] {
        // Added rows show newest first: C, B, A.
        let mut m = opened(&me, &[], &[added(&a), added(&b), added(&c)]);
        removal_unknown(&mut m, &b);
        let before = (focus(&m), m.peers().read_back().1);
        let _ = input(&mut m, PeersInput::SnackClosed { from_action: false });
        assert_eq!(m.peers_turn(), Some(Intent::ReadAddresses));
        assert_eq!(focus(&m), before.0, "nothing moves while it reads");
        let rows = if kept {
            vec![added(&a), added(&b), added(&c)]
        } else {
            vec![added(&a), added(&c)]
        };
        m.addresses_read(Ok(list(&rows)));
        let (snack, focus_on) = if kept {
            (
                matches!(m.peers().snack().0, Some(PeersSnack::RemoveFailed { address }) if *address == at(&b)),
                PeersFocus::RowMenu(at(&b)),
            )
        } else {
            (
                matches!(
                    m.peers().snack().0,
                    Some(PeersSnack::Removed { address, undo: true, .. }) if *address == at(&b)
                ),
                PeersFocus::Row(at(&a)),
            )
        };
        assert!(snack, "kept {kept}: {:?}", m.peers().snack().0);
        assert_eq!(focus(&m), before.0, "kept {kept}: no focus asked");
        let (back, count) = m.peers().read_back();
        assert_ne!(count, before.1, "kept {kept}");
        assert_eq!(
            back,
            Some(RowReadBack {
                row: at(&b),
                focus: focus_on,
                snack: false,
            }),
            "kept {kept}"
        );
        assert!(!m.peers().focus_row_gone());
        assert!(!m.peers().read_back_row_gone(), "kept {kept}");
    }
}

/// A Remove answered `RemoveFailed` aims its read back at its row's
/// menu; a read that no longer lists the row before focus reached it
/// makes that read back the first row-gone row's (section 8): row-gone,
/// on the row drawn after it -- and still so when the read back is read
/// again after a further read, until a read lists the row again.
#[test]
fn a_failed_removals_row_a_read_drops_is_gone_after_act() {
    let (me, a, b, c) = (peer(), peer(), peer(), peer());
    // Added rows show newest first: C, B, A.
    let mut m = failed_removal(&me, &a, &b, &c);
    m.addresses_read(Ok(list(&[added(&a), added(&c)])));
    assert!(m.peers().read_back_row_gone(), "acted on, then dropped");
    assert_eq!(landed(&m), Some(PeersFocus::Row(at(&a))), "the row after");
    assert!(!m.peers().focus_row_gone(), "no focus asked");
    m.addresses_read(Ok(list(&[added(&a), added(&c)])));
    assert!(m.peers().read_back_row_gone(), "read again");
    m.addresses_read(Ok(list(&[added(&a), added(&b), added(&c)])));
    assert!(!m.peers().read_back_row_gone(), "listed again");
    assert_eq!(landed(&m), Some(PeersFocus::RowMenu(at(&b))));
}

/// The control: the same read still listing the row is no row gone.
#[test]
fn a_failed_removals_row_still_listed_is_not_gone() {
    let (me, a, b, c) = (peer(), peer(), peer(), peer());
    let mut m = failed_removal(&me, &a, &b, &c);
    assert!(!m.peers().read_back_row_gone(), "as answered");
    m.addresses_read(Ok(list(&[added(&a), added(&b), added(&c)])));
    assert!(!m.peers().read_back_row_gone());
    assert_eq!(landed(&m), Some(PeersFocus::RowMenu(at(&b))));
}

fn failed_removal(
    me: &TransportIdentity,
    a: &TransportIdentity,
    b: &TransportIdentity,
    c: &TransportIdentity,
) -> UiModel {
    let mut m = opened(me, &[], &[added(a), added(b), added(c)]);
    let _ = input(&mut m, PeersInput::Remove(at(b)));
    m.address_removed(
        &at(b),
        Err(AddressChangeFailure::NotMade(AddressProblem::Unavailable)),
    );
    assert_eq!(
        m.peers().snack().0,
        Some(&PeersSnack::RemoveFailed { address: at(b) })
    );
    assert_eq!(landed(&m), Some(PeersFocus::RowMenu(at(b))));
    m
}

/// A Remove refused `superseded` and read back with its row
/// (`RemoveSuperseded`) aims at the row's menu, no row gone; a later read
/// dropping the row makes it the first row-gone row's (section 8).
#[test]
fn a_superseded_removals_row_a_later_read_drops_is_gone_after_act() {
    let (me, a, b, c) = (peer(), peer(), peer(), peer());
    let rows = [added(&a), added(&b), added(&c)];
    let mut m = opened(&me, &[], &rows);
    let _ = input(&mut m, PeersInput::Remove(at(&b)));
    m.address_removed(&at(&b), superseded(None, Ok(list(&rows))));
    assert_eq!(
        m.peers().snack().0,
        Some(&PeersSnack::RemoveSuperseded { address: at(&b) })
    );
    assert!(!m.peers().read_back_row_gone(), "read back with the row");
    m.addresses_read(Ok(list(&[added(&a), added(&c)])));
    assert!(m.peers().read_back_row_gone(), "then dropped");
    assert_eq!(landed(&m), Some(PeersFocus::Row(at(&a))));
}

/// A snackbar saying the row stays, `RemoveFailed` or
/// `RemoveSuperseded`, shows only while the list on show has the row
/// (section 5.7): a read dropping the row takes it away with no new
/// snackbar in its place, and names the row for the view's focus
/// (`snack_taken`).
#[test]
fn a_failed_removals_snackbar_goes_with_its_row() {
    snack_with_its_row(false, true);
}

/// The control: a read still listing the row keeps the snackbar,
/// unmarked.
#[test]
fn a_failed_removals_snackbar_stays_while_its_row_is_listed() {
    snack_with_its_row(false, false);
}

#[test]
fn a_superseded_removals_snackbar_goes_with_its_row() {
    snack_with_its_row(true, true);
}

#[test]
fn a_superseded_removals_snackbar_stays_while_its_row_is_listed() {
    snack_with_its_row(true, false);
}

fn snack_with_its_row(superseded_kind: bool, dropped: bool) {
    let case = format!("superseded {superseded_kind}, dropped {dropped}");
    let (me, a, b, c) = (peer(), peer(), peer(), peer());
    let rows = [added(&a), added(&b), added(&c)];
    let mut m = opened(&me, &[], &rows);
    let _ = input(&mut m, PeersInput::Remove(at(&b)));
    let said = if superseded_kind {
        m.address_removed(&at(&b), superseded(None, Ok(list(&rows))));
        PeersSnack::RemoveSuperseded { address: at(&b) }
    } else {
        m.address_removed(
            &at(&b),
            Err(AddressChangeFailure::NotMade(AddressProblem::Unavailable)),
        );
        PeersSnack::RemoveFailed { address: at(&b) }
    };
    let (shown, mark) = m.peers().snack();
    assert_eq!(shown, Some(&said), "{case}: on show");
    assert_eq!(m.peers().snack_taken().0, None, "{case}");
    let rows = if dropped {
        vec![added(&a), added(&c)]
    } else {
        rows.to_vec()
    };
    m.addresses_read(Ok(list(&rows)));
    if dropped {
        assert_eq!(m.peers().snack().0, None, "{case}: none in its place");
        assert_eq!(m.peers().snack_taken().0, Some(at(&b).as_str()), "{case}");
    } else {
        assert_eq!(m.peers().snack(), (Some(&said), mark), "{case}: kept");
        assert_eq!(m.peers().snack_taken().0, None, "{case}");
    }
}

/// A read that fails shows no list, so no list on show has the row: a
/// `RemoveFailed` or `RemoveSuperseded` snackbar goes, focus to Peers'
/// problem line, and no row is named for row-gone text (sections 5.7
/// and 8).
#[test]
fn a_failed_read_takes_a_failed_removals_snackbar_away() {
    for (superseded_kind, reopened) in [(false, false), (true, false), (false, true)] {
        let case = format!("superseded {superseded_kind}, reopened {reopened}");
        let (me, a, b, c) = (peer(), peer(), peer(), peer());
        let rows = [added(&a), added(&b), added(&c)];
        let mut m = opened(&me, &[], &rows);
        let _ = input(&mut m, PeersInput::Remove(at(&b)));
        if superseded_kind {
            m.address_removed(&at(&b), superseded(None, Ok(list(&rows))));
        } else {
            m.address_removed(
                &at(&b),
                Err(AddressChangeFailure::NotMade(AddressProblem::Unavailable)),
            );
        }
        assert!(m.peers().snack().0.is_some(), "{case}: on show");
        // Peers opened again: its read, failing, would leave focus on the
        // title; taking the snackbar away, it sends focus to the problem
        // line instead, wherever focus was on Peers (section 5.7).
        if reopened {
            let _ = input(&mut m, PeersInput::Opened);
        }
        let asked = m.peers().focus().1;
        m.addresses_read(Err(AddressProblem::Unavailable));
        assert_eq!(m.peers().snack().0, None, "{case}: taken away");
        assert_eq!(m.peers().snack_taken().0, None, "{case}: no row gone");
        assert_eq!(focus(&m), Some(PeersFocus::ListProblem), "{case}");
        assert!(m.peers().focus().1 > asked, "{case}: asked anew");
    }
}

/// The control: a read that fails keeps any other snackbar, as before.
#[test]
fn a_failed_read_keeps_a_remove_dones_snackbar() {
    let (me, a, b) = (peer(), peer(), peer());
    let mut m = opened(&me, &[], &[added(&a), added(&b)]);
    let _ = input(&mut m, PeersInput::Remove(at(&b)));
    m.address_removed(&at(&b), answer(AddressOutcome::Removed, &[added(&a)]));
    let shown = m.peers().snack();
    assert!(shown.0.is_some());
    let shown = (shown.0.cloned(), shown.1);
    m.addresses_read(Err(AddressProblem::Unavailable));
    let after = m.peers().snack();
    assert_eq!((after.0.cloned(), after.1), shown);
}

/// The outcome and the dropping read both reach the model before the
/// view draws: the snackbar never shows (section 5.7) -- for an answer
/// whose own list lacks the row, and for a read landing after the
/// answer -- and the row is the first row-gone row's.
#[test]
fn a_failed_removal_with_its_row_dropped_before_any_render_shows_no_snackbar() {
    let (me, a, b, c) = (peer(), peer(), peer(), peer());
    for by_answer in [true, false] {
        let mut m = opened(&me, &[], &[added(&a), added(&b), added(&c)]);
        let _ = input(&mut m, PeersInput::Remove(at(&b)));
        if by_answer {
            m.address_removed(
                &at(&b),
                answer(
                    AddressOutcome::Refused(AddressRefused::Grammar),
                    &[added(&a), added(&c)],
                ),
            );
        } else {
            m.address_removed(
                &at(&b),
                Err(AddressChangeFailure::NotMade(AddressProblem::Unavailable)),
            );
            m.addresses_read(Ok(list(&[added(&a), added(&c)])));
        }
        assert_eq!(m.peers().snack().0, None, "by answer {by_answer}");
        assert_eq!(
            m.peers().snack_taken().0,
            Some(at(&b).as_str()),
            "by answer {by_answer}"
        );
        assert!(m.peers().read_back_row_gone(), "by answer {by_answer}");
    }
}

#[test]
fn a_superseded_removal_with_its_row_dropped_before_any_render_shows_no_snackbar() {
    let (me, a, b, c) = (peer(), peer(), peer(), peer());
    let rows = [added(&a), added(&b), added(&c)];
    let mut m = opened(&me, &[], &rows);
    let _ = input(&mut m, PeersInput::Remove(at(&b)));
    m.address_removed(&at(&b), superseded(None, Ok(list(&rows))));
    m.addresses_read(Ok(list(&[added(&a), added(&c)])));
    assert_eq!(m.peers().snack().0, None);
    assert!(m.peers().read_back_row_gone());
}

/// A read taking a `RemoveFailed` away leaves no room for an older
/// removal left unknown to be decided aloud in: nothing takes the
/// snackbar's place (section 5.7).
#[test]
fn a_snackbar_taken_with_its_row_leaves_no_room_for_an_older_verdict() {
    let (me, a, b, c) = (peer(), peer(), peer(), peer());
    let mut m = opened(&me, &[], &[added(&a), added(&b), added(&c)]);
    removal_unknown(&mut m, &c);
    let _ = input(&mut m, PeersInput::Remove(at(&b)));
    m.address_removed(
        &at(&b),
        Err(AddressChangeFailure::NotMade(AddressProblem::Unavailable)),
    );
    assert_eq!(
        m.peers().snack().0,
        Some(&PeersSnack::RemoveFailed { address: at(&b) })
    );
    m.addresses_read(Ok(list(&[added(&a), added(&c)])));
    assert_eq!(m.peers().snack().0, None);
}

/// The same, where nothing since the unknown mark counts as a later act:
/// an add left unknown on the add page marks again after the
/// `RemoveFailed`. A read dropping B then takes its snackbar away after
/// deciding nothing aloud for C, whose line is not on show: taken first,
/// the empty snackbar would read as one closed by itself, and C's verdict
/// would be said in its place (section 5.7).
#[test]
fn a_snackbar_taken_with_its_row_is_taken_after_the_older_verdict_is_weighed() {
    let (me, a, b, c) = (peer(), peer(), peer(), peer());
    let new_peer = peer();
    let mut m = opened(&me, &[], &[added(&a), added(&b), added(&c)]);
    removal_unknown(&mut m, &c);
    let _ = input(&mut m, PeersInput::Remove(at(&b)));
    m.address_removed(
        &at(&b),
        Err(AddressChangeFailure::NotMade(AddressProblem::Unavailable)),
    );
    let _ = input(&mut m, PeersInput::OpenAdd);
    let _ = input(&mut m, PeersInput::FieldChanged(at(&new_peer)));
    let _ = input(&mut m, PeersInput::Add);
    m.addresses_added(
        &[at(&new_peer)],
        Err(AddressChangeFailure::Unconfirmed(
            AddressProblem::Unavailable,
        )),
    );
    let _ = m.peers_turn();
    m.addresses_read(Err(AddressProblem::Unavailable));
    assert_eq!(
        m.peers().add_page_note(),
        Some(&AddNote::Unknown { lines: 1 }),
        "control: the add left unknown"
    );
    assert_eq!(
        m.peers().snack().0,
        Some(&PeersSnack::RemoveFailed { address: at(&b) }),
        "control: B's snackbar kept"
    );
    // C still listed, B not: C's verdict would be RemoveFailed.
    m.addresses_read(Ok(list(&[added(&a), added(&c)])));
    assert_eq!(m.peers().snack().0, None, "nothing in its place");
}

/// Remove done aims at the next row, which the person did not act on: a
/// read dropping that row is no row gone after an act (section 8's
/// third row-gone row), the target moving on to its own neighbour.
#[test]
fn a_removal_dones_next_row_a_read_drops_is_not_gone_after_act() {
    let (me, a, b, c) = (peer(), peer(), peer(), peer());
    // Added rows show newest first: C, B, A.
    let mut m = opened(&me, &[], &[added(&a), added(&b), added(&c)]);
    let _ = input(&mut m, PeersInput::Remove(at(&c)));
    m.address_removed(
        &at(&c),
        answer(AddressOutcome::Removed, &[added(&a), added(&b)]),
    );
    assert_eq!(landed(&m), Some(PeersFocus::Row(at(&b))), "the next row");
    m.addresses_read(Ok(list(&[added(&a)])));
    assert_eq!(landed(&m), Some(PeersFocus::Row(at(&a))));
    assert!(!m.peers().read_back_row_gone());
}

/// The read back after `RemoveUnknown`'s snackbar leaves, listing the
/// row, is `RemoveFailed` on the row's menu as any read deciding it is
/// (section 5.7): a later read dropping the row before focus reached
/// the menu is section 8's first row-gone row, `PeerRowGoneAfterAct`,
/// and takes the snackbar away with the row.
#[test]
fn a_removal_unknown_read_again_with_its_row_then_dropped_is_gone_after_act() {
    let (me, a, b, c) = (peer(), peer(), peer(), peer());
    let mut m = opened(&me, &[], &[added(&a), added(&b), added(&c)]);
    removal_unknown(&mut m, &b);
    let _ = input(&mut m, PeersInput::SnackClosed { from_action: false });
    assert_eq!(m.peers_turn(), Some(Intent::ReadAddresses));
    m.addresses_read(Ok(list(&[added(&a), added(&b), added(&c)])));
    assert_eq!(
        m.peers().snack().0,
        Some(&PeersSnack::RemoveFailed { address: at(&b) })
    );
    assert_eq!(landed(&m), Some(PeersFocus::RowMenu(at(&b))));
    assert!(!m.peers().read_back_row_gone(), "listed");
    m.addresses_read(Ok(list(&[added(&a), added(&c)])));
    assert_eq!(landed(&m), Some(PeersFocus::Row(at(&a))));
    assert!(m.peers().read_back_row_gone(), "then dropped");
    assert_eq!(m.peers().snack().0, None, "taken with its row");
}

/// A removal left unknown decided by a read while its `RemoveUnknown`
/// snackbar is still on show, the read listing the row: read back as not
/// made, `RemoveFailed` on the row's menu, the person's own act (section
/// 8's first row-gone row), as the read after the snackbar leaves is.
/// A later read dropping the row makes it row-gone.
#[test]
fn a_removal_unknown_decided_on_show_then_dropped_is_gone_after_act() {
    let (me, a, b, c) = (peer(), peer(), peer(), peer());
    let mut m = opened(&me, &[], &[added(&a), added(&b), added(&c)]);
    removal_unknown(&mut m, &b);
    m.addresses_read(Ok(list(&[added(&a), added(&b), added(&c)])));
    assert_eq!(
        m.peers().snack().0,
        Some(&PeersSnack::RemoveFailed { address: at(&b) })
    );
    assert_eq!(landed(&m), Some(PeersFocus::RowMenu(at(&b))));
    assert!(!m.peers().read_back_row_gone(), "listed");
    m.addresses_read(Ok(list(&[added(&a), added(&c)])));
    assert!(m.peers().read_back_row_gone(), "then dropped");
    assert_eq!(landed(&m), Some(PeersFocus::Row(at(&a))));
}

/// Focus on the snackbar's Try again as a removal unknown's snackbar
/// goes waits on that row's menu button while the read runs (section
/// 8); focus anywhere else is left where it is.
#[test]
fn a_closing_removal_snackbar_sends_focus_on_try_again_to_its_row_menu() {
    let (me, a, b) = (peer(), peer(), peer());
    for from_action in [true, false] {
        let mut m = opened(&me, &[], &[added(&a), added(&b)]);
        removal_unknown(&mut m, &b);
        let before = focus(&m);
        let _ = input(&mut m, PeersInput::SnackClosed { from_action });
        if from_action {
            assert_eq!(focus(&m), Some(PeersFocus::RowMenu(at(&b))));
        } else {
            assert_eq!(focus(&m), before);
        }
        // That focus is the removal's own: the read still decides it.
        assert_eq!(m.peers_turn(), Some(Intent::ReadAddresses));
        m.addresses_read(Ok(list(&[added(&a)])));
        assert!(
            matches!(m.peers().snack().0, Some(PeersSnack::Removed { .. })),
            "from_action {from_action}: {:?}",
            m.peers().snack().0
        );
        assert!(!m.peers().focus_row_gone(), "placed, not an act on it");
    }
}

fn removal_unknown(m: &mut UiModel, p: &TransportIdentity) {
    let _ = input(m, PeersInput::Remove(at(p)));
    m.address_removed(
        &at(p),
        Err(AddressChangeFailure::Unconfirmed(
            AddressProblem::Unavailable,
        )),
    );
    let _ = m.peers_turn();
    m.addresses_read(Err(AddressProblem::Unavailable));
    assert_eq!(
        m.peers().snack().0,
        Some(&PeersSnack::RemoveUnknown { address: at(p) })
    );
}

/// A Trust still awaited when its page closes -- Done, Back, Escape, or
/// Peers left -- counts as a Trust whose answer was lost (§5.3): its
/// peer is pending and its rows claim no trust state, the trust line
/// says why. Its late answer still lands: made ends it; unconfirmed keeps it pending; one
/// that wrote nothing has the list read again, which decides it.
#[test]
fn a_trust_awaited_when_its_page_closes_is_pending() {
    let (me, t) = (peer(), peer());
    let change = TrustChange {
        peer: t.clone(),
        allowed: true,
    };
    let closed = || {
        let mut m = opened(&me, &[], &[added(&t)]);
        let _ = input(&mut m, PeersInput::TrustRow(at(&t)));
        assert_eq!(
            input(&mut m, PeersInput::Trust(t.clone())),
            vec![Intent::SetTrust(change.clone())]
        );
        let _ = input(&mut m, PeersInput::Close);
        m
    };
    let state = |m: &UiModel| m.peers().rows(m.trust_settings())[0].state;
    let m = closed();
    assert_eq!(state(&m), RowState::TrustUnknown, "neither claimed");
    assert!(matches!(
        m.peers().trust_line(m.trust_settings()),
        Some(TrustLine::Unread { .. })
    ));
    assert!(m.trust_settings().is_pending(&t));

    let listed = |trusted: bool| TrustList {
        local_peer: Some(me.clone()),
        allowed: if trusted {
            vec![TrustRow::added_here(t.clone())]
        } else {
            Vec::new()
        },
    };
    let mut m = closed();
    m.trust_settings_mut().set(change.clone(), Ok(listed(true)));
    assert_eq!(state(&m), RowState::Trusted, "made");
    assert!(!m.trust_settings().is_pending(&t));

    let mut m = closed();
    m.trust_settings_mut().set(
        change.clone(),
        Err(TrustSetFailure::Unconfirmed(TrustProblem::Unavailable)),
    );
    assert_eq!(state(&m), RowState::TrustUnknown, "still lost");
    assert!(m.trust_settings().is_pending(&t));

    let mut m = closed();
    m.trust_settings_mut().set(
        change.clone(),
        Err(TrustSetFailure::NotMade(TrustProblem::Unavailable)),
    );
    assert_eq!(state(&m), RowState::TrustUnknown, "until read");
    assert_eq!(
        m.trust_settings_mut().take_reread(),
        Some(Intent::ReadTrust),
        "read again"
    );
    m.trust_settings_mut().read(Ok(listed(false)));
    assert_eq!(state(&m), RowState::NeedsTrust, "the read decides");
    assert!(!m.trust_settings().is_pending(&t));
}

/// A line naming this device's own `PeerId` is refused before anything
/// is sent, typed or scanned, and one such line refuses the whole add
/// (§5.3, architect-cto's DECISION 01a166c9); the runtime's `own_peer`
/// says the same. Another device's address is sent as before.
#[test]
fn this_devices_own_address_is_refused_before_sending() {
    use interweave_human_client_api::AddressRefused;
    let (me, other) = (peer(), peer());
    let own = at(&me);
    let refused = |line: &str| {
        Some(AddNote::Refused {
            line: line.to_owned(),
            why: Refusal::OwnAddress,
        })
    };

    let mut m = opened(&me, &[], &[]);
    let _ = input(&mut m, PeersInput::OpenAdd);
    let _ = input(&mut m, PeersInput::FieldChanged(own.clone()));
    assert_eq!(input(&mut m, PeersInput::Add), Vec::new(), "nothing sent");
    assert_eq!(m.peers().add_page_note().cloned(), refused(&own));
    assert_eq!(
        focus(&m),
        Some(PeersFocus::Field {
            select: Some(LineSelection::Line(own.clone()))
        })
    );
    let _ = input(&mut m, PeersInput::FieldChanged(at(&other)));
    assert_eq!(
        input(&mut m, PeersInput::Add),
        vec![Intent::AddAddresses(vec![at(&other)])],
        "the control: another device's address is sent"
    );

    let mut m = opened(&me, &[], &[]);
    let _ = input(&mut m, PeersInput::OpenAdd);
    let code = format!("{}\n{own}", at(&other));
    let _ = input(&mut m, PeersInput::ScanPressed(ScanControl::Camera));
    assert_eq!(m.scanned(&code), (ScanVerdict::Taken, None), "none of it");
    assert_eq!(m.peers().add_page_note().cloned(), refused(&own));
    assert_eq!(focus(&m), Some(PeersFocus::Note));

    // The runtime refusing it: the same words.
    let mut m = opened(&me, &[], &[]);
    let _ = input(&mut m, PeersInput::OpenAdd);
    let _ = input(&mut m, PeersInput::FieldChanged(at(&other)));
    let _ = input(&mut m, PeersInput::Add);
    m.addresses_added(
        &[at(&other)],
        answer(AddressOutcome::Refused(AddressRefused::OwnPeer), &[]),
    );
    assert_eq!(m.peers().add_page_note().cloned(), refused(&at(&other)));
}

/// A removal unknown, then another removal answered, its snackbar
/// closed, then a read: the later removal is an act since, though its
/// answer asks no focus of its own, so the earlier change ends unsaid --
/// no Removed line for it, no Undo that would add it back (§5.7).
#[test]
fn a_verdict_on_an_earlier_unknown_change_never_follows_a_later_removals_closed_snackbar() {
    let (me, a, b, c) = (peer(), peer(), peer(), peer());
    let mut m = opened(&me, &[], &[added(&a), added(&b), added(&c)]);
    let _ = input(&mut m, PeersInput::Remove(at(&a)));
    m.address_removed(
        &at(&a),
        Err(AddressChangeFailure::Unconfirmed(
            AddressProblem::Unavailable,
        )),
    );
    let _ = m.peers_turn();
    m.addresses_read(Err(AddressProblem::Unavailable));
    let _ = input(&mut m, PeersInput::Remove(at(&b)));
    m.address_removed(&at(&b), answer(AddressOutcome::Removed, &[added(&c)]));
    assert!(matches!(
        m.peers().snack().0,
        Some(PeersSnack::Removed { .. })
    ));
    let _ = input(&mut m, PeersInput::SnackClosed { from_action: false });
    assert_eq!(m.peers().snack().0, None);
    let said = m.peers().snack().1;
    m.addresses_read(Ok(list(&[added(&c)])));
    assert_eq!(m.peers().snack(), (None, said), "A ends unsaid");
}

/// A verdict on an earlier unknown change never takes a later one's
/// place (§5.7: anything else stands alone and says its own outcome): a
/// later removal's snackbar and its Undo stay, focus stays where a later
/// act or an opening put it, and an edited add keeps its own note and
/// field. The earlier change ends unsaid; the rows show what was read.
#[test]
fn a_verdict_on_an_earlier_unknown_change_never_takes_a_later_ones_place() {
    let (me, a, b, c) = (peer(), peer(), peer(), peer());
    let rows = [added(&a), added(&b), added(&c)];
    let lost = || {
        Err(AddressChangeFailure::Unconfirmed(
            AddressProblem::Unavailable,
        ))
    };
    let remove_unknown = |m: &mut UiModel, p: &TransportIdentity| {
        let _ = input(m, PeersInput::Remove(at(p)));
        m.address_removed(&at(p), lost());
        let _ = m.peers_turn();
        m.addresses_read(Err(AddressProblem::Unavailable));
        assert_eq!(
            m.peers().snack().0,
            Some(&PeersSnack::RemoveUnknown { address: at(p) })
        );
    };
    let read_back_failed = || {
        Ok(AddressAnswer {
            outcome: AddressOutcome::Removed,
            list: Err(AddressProblem::Unavailable),
        })
    };

    // A removal unknown, then another made whose list was not read back:
    // the read after it leaves the later snackbar, Undo and focus alone.
    let mut m = opened(&me, &[], &rows);
    remove_unknown(&mut m, &a);
    let _ = input(&mut m, PeersInput::Remove(at(&b)));
    m.address_removed(&at(&b), read_back_failed());
    let (later, at_b) = (m.peers().snack().0.cloned(), focus(&m));
    assert!(matches!(
        later,
        Some(PeersSnack::Removed { undo: true, .. })
    ));
    assert_eq!(m.peers_turn(), Some(Intent::ReadAddresses));
    // A still listed: its own verdict would be RemoveFailed.
    m.addresses_read(Ok(list(&[added(&a), added(&c)])));
    assert_eq!(m.peers().snack().0.cloned(), later, "B's Undo stays");
    assert_eq!(focus(&m), at_b);

    // An Undo unknown, then a removal made: its snackbar stays too.
    let mut m = opened(&me, &[], &rows);
    let _ = input(&mut m, PeersInput::Remove(at(&a)));
    m.address_removed(
        &at(&a),
        answer(AddressOutcome::Removed, &[added(&b), added(&c)]),
    );
    let _ = input(&mut m, PeersInput::Undo);
    m.addresses_added(&[at(&a)], lost());
    let _ = m.peers_turn();
    m.addresses_read(Err(AddressProblem::Unavailable));
    assert_eq!(
        m.peers().snack().0,
        Some(&PeersSnack::UndoUnknown { address: at(&a) })
    );
    let _ = input(&mut m, PeersInput::Remove(at(&b)));
    m.address_removed(&at(&b), read_back_failed());
    let later = m.peers().snack().0.cloned();
    let _ = m.peers_turn();
    m.addresses_read(Ok(list(&[added(&a), added(&c)])));
    assert_eq!(
        m.peers().snack().0.cloned(),
        later,
        "no Undo verdict over it"
    );

    // A removal unknown whose snackbar closed, then Peers opened again:
    // the opening's focus stands, and no late snackbar comes.
    let mut m = opened(&me, &[], &rows);
    remove_unknown(&mut m, &a);
    let _ = input(&mut m, PeersInput::SnackClosed { from_action: false });
    let _ = input(&mut m, PeersInput::Opened);
    let opening = focus(&m);
    let _ = m.peers_turn();
    m.addresses_read(Ok(list(&[added(&b), added(&c)])));
    assert_eq!(m.peers().snack().0, None, "nothing said late");
    assert_ne!(focus(&m), Some(PeersFocus::Row(at(&b))), "{opening:?}");

    // A removal unknown, a row's trust step opened while its snackbar is
    // up, the snackbar timing out: the read speaks for the removal only
    // where its line was, and focus stays in the trust step -- up or
    // closed.
    for closed in [false, true] {
        let mut m = opened(&me, &[], &rows);
        remove_unknown(&mut m, &a);
        let _ = input(&mut m, PeersInput::TrustRow(at(&c)));
        let step = focus(&m);
        assert_eq!(step, Some(PeersFocus::Block(c.clone())));
        if closed {
            let _ = input(&mut m, PeersInput::SnackClosed { from_action: false });
        }
        let _ = m.peers_turn();
        m.addresses_read(Ok(list(&rows)));
        assert_eq!(focus(&m), step, "closed: {closed}");
        if !closed {
            assert_eq!(
                m.peers().snack().0,
                Some(&PeersSnack::RemoveFailed { address: at(&a) }),
                "its own line takes the verdict"
            );
        }
    }

    // The controls: with no act since, a read gives each kind's verdict
    // its focus -- an Undo listed, its row; an add listed, step two.
    let mut m = opened(&me, &[], &rows);
    let _ = input(&mut m, PeersInput::Remove(at(&a)));
    m.address_removed(
        &at(&a),
        answer(AddressOutcome::Removed, &[added(&b), added(&c)]),
    );
    let _ = input(&mut m, PeersInput::Undo);
    m.addresses_added(&[at(&a)], lost());
    let _ = m.peers_turn();
    m.addresses_read(Err(AddressProblem::Unavailable));
    m.addresses_read(Ok(list(&rows)));
    assert_eq!(focus(&m), Some(PeersFocus::Row(at(&a))), "the Undo's row");
    let mut m = opened(&me, &[], &[]);
    let _ = input(&mut m, PeersInput::OpenAdd);
    let _ = input(&mut m, PeersInput::FieldChanged(at(&a)));
    let _ = input(&mut m, PeersInput::Add);
    m.addresses_added(&[at(&a)], lost());
    let _ = m.peers_turn();
    m.addresses_read(Err(AddressProblem::Unavailable));
    m.addresses_read(Ok(list(&[added(&a)])));
    assert_ne!(focus(&m), Some(PeersFocus::AddButton), "on to step two");

    // A removal unknown, Try again writing nothing: its line said again
    // is its own, so the read that decides it moves focus as after a
    // Remove (§8), off Try again.
    let mut m = opened(&me, &[], &rows);
    remove_unknown(&mut m, &b);
    let _ = input(&mut m, PeersInput::TryAgain);
    m.address_removed(
        &at(&b),
        Err(AddressChangeFailure::NotMade(AddressProblem::Unavailable)),
    );
    assert_eq!(landed(&m), Some(PeersFocus::SnackAction));
    m.addresses_read(Ok(list(&[added(&a), added(&c)])));
    assert_eq!(landed(&m), Some(PeersFocus::Row(at(&a))), "after B: A");

    // An add unknown, Add again writing nothing: the line said again is
    // its own, so the read that lists it takes focus to step two.
    let mut m = opened(&me, &[], &[]);
    let _ = input(&mut m, PeersInput::OpenAdd);
    let _ = input(&mut m, PeersInput::FieldChanged(at(&a)));
    let _ = input(&mut m, PeersInput::Add);
    m.addresses_added(&[at(&a)], lost());
    let _ = m.peers_turn();
    m.addresses_read(Err(AddressProblem::Unavailable));
    let _ = input(&mut m, PeersInput::Add);
    m.addresses_added(
        &[at(&a)],
        Err(AddressChangeFailure::NotMade(AddressProblem::Unavailable)),
    );
    m.addresses_read(Ok(list(&[added(&a)])));
    assert!(matches!(
        m.peers().add_result(),
        Some(AddResult::Checked { .. })
    ));
    assert_ne!(focus(&m), Some(PeersFocus::AddButton), "moved to step two");

    // An add unknown, then another line typed and refused: a read listing
    // the first line leaves the later note and the field as they are.
    let other = at(&peer());
    let mut m = opened(&me, &[], &[]);
    let _ = input(&mut m, PeersInput::OpenAdd);
    let _ = input(&mut m, PeersInput::FieldChanged(at(&a)));
    let _ = input(&mut m, PeersInput::Add);
    m.addresses_added(&[at(&a)], lost());
    let _ = m.peers_turn();
    m.addresses_read(Err(AddressProblem::Unavailable));
    assert!(matches!(
        m.peers().add_page_note(),
        Some(AddNote::Unknown { .. })
    ));
    let _ = input(&mut m, PeersInput::FieldChanged(other.clone()));
    let _ = input(&mut m, PeersInput::Add);
    m.addresses_added(
        std::slice::from_ref(&other),
        Err(AddressChangeFailure::NotMade(AddressProblem::Unavailable)),
    );
    assert_eq!(m.peers().add_page_note(), Some(&AddNote::Failed));
    let _ = m.peers().focus();
    m.addresses_read(Ok(list(&[added(&a)])));
    assert_eq!(m.peers().add_page_note(), Some(&AddNote::Failed), "its own");
    assert_eq!(m.peers().field(), other, "the edited field kept");
    assert!(
        m.peers().add_result().is_none(),
        "no step one from the old add"
    );
}

/// A row reads Trusted on a Trust from this page answered as made, with
/// the trust list unread, only while that answer is the last word on its
/// peer (§5.2): any later change of the peer that may have been written
/// -- a revoke on the Trust page made, read back or not, or left
/// unconfirmed; a later Trust unconfirmed or lost with its page -- and a
/// new session leave it not known. A revoke that wrote nothing leaves it
/// Trusted, and a read that confirms the list decides it, however the
/// next one fares.
#[test]
fn a_trust_made_here_is_dropped_by_any_later_change_of_its_peer() {
    use interweave_human_client_api::{ClientEvent, SessionState};
    use interweave_human_ui_model::TrustInput;
    let (me, p) = (peer(), peer());
    let allow = TrustChange {
        peer: p.clone(),
        allowed: true,
    };
    let revoke = TrustChange {
        peer: p.clone(),
        allowed: false,
    };
    let unread = || Err(TrustProblem::Unavailable);
    // P trusted as last read; then the list unread, P trusted from its
    // row, answered as made and not read back.
    let made = || {
        let mut m = opened(&me, std::slice::from_ref(&p), &[added(&p)]);
        let _ = m.trust_settings_mut().opened();
        m.trust_settings_mut().read(unread());
        // The trust step reads the unread list itself: unread again.
        assert_eq!(
            input(&mut m, PeersInput::TrustRow(at(&p))),
            vec![Intent::ReadTrust]
        );
        m.trust_settings_mut().read(unread());
        let _ = input(&mut m, PeersInput::Trust(p.clone()));
        m.trust_settings_mut().set(
            allow.clone(),
            Err(TrustSetFailure::MadeNotReadBack(TrustProblem::Unavailable)),
        );
        let _ = m.peers_turn();
        assert_eq!(
            m.trust_settings_mut().take_reread(),
            Some(Intent::ReadTrust)
        );
        m.trust_settings_mut().read(unread());
        let _ = m.peers_turn();
        m
    };
    let state = |m: &UiModel| m.peers().rows(m.trust_settings())[0].state;
    let revoked = |m: &mut UiModel, answer| {
        let settings = m.trust_settings_mut();
        settings.propose_revoke(&p);
        assert_eq!(
            settings.input(TrustInput::Confirm(revoke.clone())),
            Some(Intent::SetTrust(revoke.clone()))
        );
        settings.set(revoke.clone(), answer);
        let _ = m.peers_turn();
    };

    let m = made();
    assert_eq!(state(&m), RowState::Trusted, "the control");

    for answer in [
        Err(TrustSetFailure::MadeNotReadBack(TrustProblem::Unavailable)),
        Err(TrustSetFailure::Unconfirmed(TrustProblem::Unavailable)),
    ] {
        let mut m = made();
        revoked(&mut m, answer.clone());
        assert_eq!(state(&m), RowState::TrustUnknown, "{answer:?}");
    }
    let mut m = made();
    revoked(
        &mut m,
        Err(TrustSetFailure::NotMade(TrustProblem::Unavailable)),
    );
    assert_eq!(state(&m), RowState::Trusted, "nothing written");

    // A revoke read back, then a read that fails before the next turn.
    let mut m = made();
    let settings = m.trust_settings_mut();
    settings.propose_revoke(&p);
    let _ = settings.input(TrustInput::Confirm(revoke.clone()));
    settings.set(
        revoke.clone(),
        Ok(TrustList {
            local_peer: Some(me.clone()),
            allowed: Vec::new(),
        }),
    );
    let _ = settings.opened();
    settings.read(unread());
    let _ = m.peers_turn();
    assert_eq!(state(&m), RowState::TrustUnknown, "never Trusted again");

    // Another peer's change read back with a list that no longer has P
    // (removed elsewhere), Q's change shown made or not by it: the list
    // speaks for P too, then a read fails.
    let q = peer();
    for q_listed in [true, false] {
        let mut m = made();
        let settings = m.trust_settings_mut();
        let _ = settings.input(TrustInput::EntryChanged(q.as_str().to_owned()));
        let _ = settings.input(TrustInput::ProposeAllow);
        let other = TrustChange {
            peer: q.clone(),
            allowed: true,
        };
        let _ = settings.input(TrustInput::Confirm(other.clone()));
        settings.set(
            other,
            Ok(TrustList {
                local_peer: Some(me.clone()),
                allowed: if q_listed {
                    vec![TrustRow::added_here(q.clone())]
                } else {
                    Vec::new()
                },
            }),
        );
        let _ = settings.opened();
        settings.read(unread());
        let _ = m.peers_turn();
        assert_eq!(state(&m), RowState::TrustUnknown, "Q listed: {q_listed}");
    }

    // A later Trust of P unconfirmed, or lost with its page: through an add
    // of a second address naming P, whose step offers P's block while the
    // list is unread -- P's own row, shown trusted, offers no Trust
    // (`a_rows_trust_taken_after_its_peer_is_trusted_opens_nothing`).
    let second = format!("/ip4/192.168.1.21/tcp/4001/p2p/{}", p.as_str());
    let later_trust = |m: &mut UiModel| {
        let _ = input(m, PeersInput::OpenAdd);
        let _ = input(m, PeersInput::FieldChanged(second.clone()));
        let _ = input(m, PeersInput::Add);
        let mut both = list(&[added(&p)]);
        both.addresses.push(PeerAddress {
            address: second.clone(),
            ..added(&p)
        });
        m.addresses_added(
            std::slice::from_ref(&second),
            Ok(AddressAnswer {
                outcome: AddressOutcome::Added {
                    peer: Some(p.clone()),
                },
                list: Ok(both),
            }),
        );
        assert_eq!(
            input(m, PeersInput::Trust(p.clone())),
            vec![Intent::SetTrust(allow.clone())],
            "the step's Trust is sent"
        );
    };
    let mut m = made();
    later_trust(&mut m);
    m.trust_settings_mut().set(
        allow.clone(),
        Err(TrustSetFailure::Unconfirmed(TrustProblem::Unavailable)),
    );
    let _ = m.peers_turn();
    assert_eq!(state(&m), RowState::TrustUnknown, "unconfirmed");
    let mut m = made();
    later_trust(&mut m);
    let _ = input(&mut m, PeersInput::Close);
    assert_eq!(state(&m), RowState::TrustUnknown, "lost with its page");

    // A new session: the runtime may be another.
    let mut m = made();
    m.client_event(ClientEvent::Session(SessionState::Ready { endpoint: None }));
    assert_eq!(state(&m), RowState::TrustUnknown, "a new session");
}

/// Peers opened again with its add page still held -- the Trust page
/// opened from it while a block's Trust was on its way -- shows that
/// page: focus goes back where the page last asked, so the block's line
/// for an answer that landed off screen is said on return (§8), not
/// the list's title. With no page held, the title.
#[test]
fn peers_opened_with_its_add_page_held_returns_focus_to_it() {
    let (me, p) = (peer(), peer());
    let change = TrustChange {
        peer: p.clone(),
        allowed: true,
    };
    let mut m = opened(&me, &[], &[added(&p)]);
    let _ = input(&mut m, PeersInput::TrustRow(at(&p)));
    let _ = input(&mut m, PeersInput::Trust(p.clone()));
    // Answered while the Trust page is on show: nothing closed the page.
    m.trust_settings_mut().set(
        change,
        Err(TrustSetFailure::NotMade(TrustProblem::Unavailable)),
    );
    let _ = m.peers_turn();
    let _ = input(&mut m, PeersInput::Opened);
    assert_eq!(focus(&m), Some(PeersFocus::BlockProblem(p.clone())));

    let mut m = opened(&me, &[], &[added(&p)]);
    let _ = input(&mut m, PeersInput::Opened);
    assert_eq!(focus(&m), Some(PeersFocus::Title), "the control");
}

/// A trust step an add opens with the trust list not the daemon's word
/// reads the set itself, once, as a row's does (§5.2, §5.3): a read that
/// shows the peer already trusted settles its block, so no Trust is
/// asked for nothing. Typed, or decided by a read after a lost answer;
/// with the list read, the step asks nothing.
#[test]
fn a_trust_step_an_add_opens_reads_the_trust_set_itself() {
    let (me, a) = (peer(), peer());
    let unread = |m: &mut UiModel| {
        let _ = m.trust_settings_mut().opened();
        m.trust_settings_mut().read(Err(TrustProblem::Unavailable));
    };
    let trusted = || TrustList {
        local_peer: Some(me.clone()),
        allowed: vec![TrustRow::added_here(a.clone())],
    };
    let added_a = || {
        answer(
            AddressOutcome::Added {
                peer: Some(a.clone()),
            },
            &[added(&a)],
        )
    };

    let mut m = opened(&me, &[], &[]);
    unread(&mut m);
    let _ = input(&mut m, PeersInput::OpenAdd);
    let _ = input(&mut m, PeersInput::FieldChanged(at(&a)));
    let _ = input(&mut m, PeersInput::Add);
    m.addresses_added(&[at(&a)], added_a());
    assert_eq!(m.peers().blocks(m.trust_settings()).len(), 1);
    assert_eq!(m.peers_turn(), Some(Intent::ReadTrust), "the step reads");
    assert_eq!(m.peers_turn(), None, "once");
    m.trust_settings_mut().read(Ok(trusted()));
    let _ = m.peers_turn();
    assert!(!m.peers().add_open(), "already trusted: settled, closed");

    // An add whose answer was lost, decided by the read back.
    let mut m = opened(&me, &[], &[]);
    unread(&mut m);
    let _ = input(&mut m, PeersInput::OpenAdd);
    let _ = input(&mut m, PeersInput::FieldChanged(at(&a)));
    let _ = input(&mut m, PeersInput::Add);
    m.addresses_added(
        &[at(&a)],
        Err(AddressChangeFailure::Unconfirmed(
            AddressProblem::Unavailable,
        )),
    );
    assert_eq!(m.peers_turn(), Some(Intent::ReadAddresses));
    m.addresses_read(Ok(list(&[added(&a)])));
    assert_eq!(m.peers_turn(), Some(Intent::ReadTrust), "checked: reads");

    // The control: the list read, the step asks nothing.
    let mut m = opened(&me, &[], &[]);
    let _ = input(&mut m, PeersInput::OpenAdd);
    let _ = input(&mut m, PeersInput::FieldChanged(at(&a)));
    let _ = input(&mut m, PeersInput::Add);
    m.addresses_added(&[at(&a)], added_a());
    assert_eq!(m.peers().blocks(m.trust_settings()).len(), 1);
    assert_eq!(m.peers_turn(), None, "the list read");
}

/// A read speaks only for what was sent before it started (§5.3): one on
/// its way when a Trust is sent, answering after it, never makes the
/// list the daemon's word while that Trust is pending -- lost with its
/// page, or unconfirmed -- never replaces the Trust's own read-back,
/// and never takes back a Trust answered as made; while a change's
/// read-back, read after every earlier change was sent, ends every one
/// lost before it.
#[test]
fn a_read_speaks_only_for_what_was_sent_before_it_started() {
    let (me, p, q) = (peer(), peer(), peer());
    let allow = |peer: &TransportIdentity| TrustChange {
        peer: peer.clone(),
        allowed: true,
    };
    let listing = |peers: &[TransportIdentity]| TrustList {
        local_peer: Some(me.clone()),
        allowed: peers.iter().cloned().map(TrustRow::added_here).collect(),
    };
    let unavailable = || TrustProblem::Unavailable;
    // P's row, the trust list unread: the step reads it, and Trust is
    // pressed while that read is on its way.
    let step = || {
        let mut m = opened(&me, &[], &[added(&p)]);
        let _ = m.trust_settings_mut().opened();
        m.trust_settings_mut().read(Err(unavailable()));
        assert_eq!(
            input(&mut m, PeersInput::TrustRow(at(&p))),
            vec![Intent::ReadTrust]
        );
        assert_eq!(
            input(&mut m, PeersInput::Trust(p.clone())),
            vec![Intent::SetTrust(allow(&p))]
        );
        m
    };
    let state = |m: &UiModel| m.peers().rows(m.trust_settings())[0].state;

    // Lost with its page, then the older read answers without P.
    let mut m = step();
    let _ = input(&mut m, PeersInput::Close);
    m.trust_settings_mut().read(Ok(listing(&[])));
    assert_eq!(state(&m), RowState::TrustUnknown, "lost: still pending");
    assert!(m.trust_settings().is_pending(&p));

    // Unconfirmed, then the older read answers without P.
    let mut m = step();
    m.trust_settings_mut()
        .set(allow(&p), Err(TrustSetFailure::Unconfirmed(unavailable())));
    m.trust_settings_mut().read(Ok(listing(&[])));
    assert_eq!(state(&m), RowState::TrustUnknown, "unconfirmed: pending");

    // Answered with its read-back, then the older read answers without P.
    let mut m = step();
    m.trust_settings_mut()
        .set(allow(&p), Ok(listing(std::slice::from_ref(&p))));
    m.trust_settings_mut().read(Ok(listing(&[])));
    assert_eq!(state(&m), RowState::Trusted, "the newer list stands");

    // Answered as made, not read back, then the older read without P.
    let mut m = step();
    m.trust_settings_mut().set(
        allow(&p),
        Err(TrustSetFailure::MadeNotReadBack(unavailable())),
    );
    let _ = m.peers_turn();
    m.trust_settings_mut().read(Ok(listing(&[])));
    assert_eq!(state(&m), RowState::Trusted, "made: still trusted");

    // A lost Trust of P, its re-read failed; Q's change read back ends it.
    let mut m = step();
    m.trust_settings_mut()
        .set(allow(&p), Err(TrustSetFailure::Unconfirmed(unavailable())));
    m.trust_settings_mut().read(Err(unavailable()));
    let _ = m.trust_settings_mut().take_reread();
    m.trust_settings_mut().read(Err(unavailable()));
    let _ = input(&mut m, PeersInput::Close);
    assert!(m.trust_settings().is_pending(&p));
    let settings = m.trust_settings_mut();
    let _ = settings.input(interweave_human_ui_model::TrustInput::EntryChanged(
        q.as_str().to_owned(),
    ));
    let _ = settings.input(interweave_human_ui_model::TrustInput::ProposeAllow);
    let _ = settings.input(interweave_human_ui_model::TrustInput::Confirm(allow(&q)));
    settings.set(allow(&q), Ok(listing(std::slice::from_ref(&q))));
    assert!(
        !m.trust_settings().is_pending(&p),
        "Q's read-back speaks for P"
    );
    assert_eq!(state(&m), RowState::NeedsTrust);
}

/// The field is held while its add, or that add's check, is on its way:
/// an edit meanwhile is not taken, so the answer clears or selects in what
/// was sent and nothing typed is lost unsent (§5.3).
#[test]
fn the_field_is_held_while_its_add_is_on_its_way() {
    use interweave_human_client_api::AddressRefused;
    let (me, a, b) = (peer(), peer(), peer());
    let mut m = opened(&me, &[], &[]);
    let _ = input(&mut m, PeersInput::OpenAdd);
    let _ = input(&mut m, PeersInput::FieldChanged(at(&a)));
    let _ = input(&mut m, PeersInput::Add);
    assert!(m.peers().busy());
    let _ = input(&mut m, PeersInput::FieldChanged(at(&b)));
    assert_eq!(m.peers().field(), at(&a), "held: the edit not taken");
    m.addresses_added(
        &[at(&a)],
        answer(AddressOutcome::Refused(AddressRefused::Grammar), &[]),
    );
    assert_eq!(
        focus(&m),
        Some(PeersFocus::Field {
            select: Some(LineSelection::Line(at(&a)))
        }),
        "the refused line is the field's"
    );
    let _ = input(&mut m, PeersInput::FieldChanged(at(&b)));
    assert_eq!(m.peers().field(), at(&b), "answered: the field is free");
}

/// An add whose page Back closed lands on no page opened after it -- Add
/// an address again, or a row's trust step -- whatever its answer: no
/// note, no result, no blocks, no snackbar; the list it brings shows the
/// row. The page opened meanwhile waits as the page that sent it would --
/// its field read-only and its Add held -- until it is answered, one add
/// out at a time. A barred answer still says Peers cannot be used.
#[test]
fn a_closed_pages_add_lands_on_no_page_opened_after_it() {
    let (me, a, t) = (peer(), peer(), peer());
    let closed = |rows: &[PeerAddress]| {
        let mut m = opened(&me, &[], rows);
        let _ = input(&mut m, PeersInput::OpenAdd);
        let _ = input(&mut m, PeersInput::FieldChanged(at(&a)));
        assert_eq!(
            input(&mut m, PeersInput::Add),
            vec![Intent::AddAddresses(vec![at(&a)])]
        );
        let _ = input(&mut m, PeersInput::Close);
        assert!(!m.peers().add_open());
        m
    };
    let added_a = || {
        answer(
            AddressOutcome::Added {
                peer: Some(a.clone()),
            },
            &[added(&a)],
        )
    };

    // Reopened: held while the old add is out, and gets none of its answer.
    let mut m = closed(&[]);
    let _ = input(&mut m, PeersInput::OpenAdd);
    assert!(m.peers().add_open());
    assert!(m.peers().busy(), "held");
    let _ = input(&mut m, PeersInput::FieldChanged(at(&t)));
    assert_eq!(m.peers().field(), "", "the field held");
    assert_eq!(input(&mut m, PeersInput::Add), Vec::new(), "one at a time");
    m.addresses_added(&[at(&a)], added_a());
    assert!(m.peers().add_open());
    assert_eq!(m.peers().add_result(), None, "not this page's");
    assert_eq!(m.peers().add_page_note(), None);
    assert!(m.peers().blocks(m.trust_settings()).is_empty());
    assert_eq!(m.peers().snack().0, None);
    assert_eq!(m.peers().rows(m.trust_settings()).len(), 1, "the row");
    let _ = input(&mut m, PeersInput::FieldChanged(at(&t)));
    assert_eq!(m.peers().field(), at(&t), "answered: the field is free");
    assert_eq!(
        input(&mut m, PeersInput::Add),
        vec![Intent::AddAddresses(vec![at(&t)])],
        "answered: this page sends"
    );

    // A row's trust step opened meanwhile: none of the old answer.
    let mut m = closed(&[added(&t)]);
    let _ = input(&mut m, PeersInput::TrustRow(at(&t)));
    let blocks = m.peers().blocks(m.trust_settings());
    m.addresses_added(&[at(&a)], added_a());
    assert_eq!(m.peers().blocks(m.trust_settings()), blocks);
    assert_eq!(m.peers().add_result(), None);
    assert_eq!(m.peers().snack().0, None);

    // Answered not permitted: Peers says it cannot be used, focus sent
    // to why -- a new request, which is what the view moves on.
    let mut m = closed(&[]);
    let asked = m.peers().focus().1;
    m.addresses_added(
        &[at(&a)],
        Err(AddressChangeFailure::NotMade(AddressProblem::NotPermitted)),
    );
    assert_eq!(
        m.peers().list_problem(),
        Some(ListProblem::Barred(Barred::NotPermitted))
    );
    assert_eq!(focus(&m), Some(PeersFocus::ListProblem));
    assert_ne!(m.peers().focus().1, asked, "asked anew");

    // A scanned code of two lines answered incompatible -- a runtime with
    // the one-address add only -- leaves Peers readable.
    let mut m = opened(&me, &[], &[]);
    let _ = input(&mut m, PeersInput::OpenAdd);
    let two = vec![at(&a), at(&t)];
    let _ = input(&mut m, PeersInput::ScanPressed(ScanControl::Camera));
    let _ = input(&mut m, PeersInput::Scanned(two.join("\n")));
    let _ = input(&mut m, PeersInput::Close);
    m.addresses_added(
        &two,
        Err(AddressChangeFailure::NotMade(AddressProblem::Incompatible)),
    );
    assert_eq!(m.peers().list_problem(), None, "still readable");
}

/// An add Back left out holds every other change while it is out -- an
/// Undo of the same address, a Try again, a Remove -- since the root
/// sends no command equal to one still out, and an Undo it dropped would
/// never be answered (#384 re-review F6). Answered, they are free again.
#[test]
fn an_add_left_out_by_back_holds_every_other_change() {
    let (me, x, y) = (peer(), peer(), peer());
    let mut m = opened(&me, &[], &[added(&x), added(&y)]);
    let _ = input(&mut m, PeersInput::Remove(at(&x)));
    m.address_removed(&at(&x), answer(AddressOutcome::Removed, &[added(&y)]));
    let _ = input(&mut m, PeersInput::OpenAdd);
    let _ = input(&mut m, PeersInput::FieldChanged(at(&x)));
    assert_eq!(
        input(&mut m, PeersInput::Add),
        vec![Intent::AddAddresses(vec![at(&x)])]
    );
    let _ = input(&mut m, PeersInput::Close);
    assert!(m.peers().busy(), "the add left out counts");
    assert_eq!(input(&mut m, PeersInput::Undo), Vec::new(), "Undo held");
    assert_eq!(input(&mut m, PeersInput::TryAgain), Vec::new());
    assert_eq!(input(&mut m, PeersInput::Remove(at(&y))), Vec::new());
    m.addresses_added(
        &[at(&x)],
        Err(AddressChangeFailure::NotMade(AddressProblem::Unavailable)),
    );
    assert!(!m.peers().busy(), "answered");
    assert_eq!(
        input(&mut m, PeersInput::Undo),
        vec![Intent::AddAddresses(vec![at(&x)])],
        "free again"
    );
}

/// What holds the snackbar's action names the change its own press sent,
/// through the read back a lost answer starts, apart from every other
/// change (§5.2, `SnackActionUnderWay` and `SnackActionWaitingOther`):
/// an Undo, a removal's Try again and an Undo's Try again are the
/// snackbar's own; a row's Remove of the same address, another row's and
/// an add Back left out are not; nothing holds it once the wait ends.
/// Mutation: `snack_hold` without its `removal_from` check reads the
/// menu's Remove of A as the Try again's own.
#[test]
fn a_snackbars_hold_names_the_change_its_own_action_sent() {
    let (me, a, b) = (peer(), peer(), peer());
    let hold = |m: &UiModel| m.peers().snack_hold();
    let lost = || {
        Err(AddressChangeFailure::Unconfirmed(
            AddressProblem::Unavailable,
        ))
    };

    // Undo, its own, through its lost answer's read back; then nothing.
    let mut m = opened(&me, &[], &[added(&a), added(&b)]);
    let _ = input(&mut m, PeersInput::Remove(at(&a)));
    assert_eq!(hold(&m), None, "no snackbar yet");
    m.address_removed(&at(&a), answer(AddressOutcome::Removed, &[added(&b)]));
    assert_eq!(hold(&m), None, "free");
    let _ = input(&mut m, PeersInput::Undo);
    assert_eq!(hold(&m), Some(SnackHold::UnderWay), "its own Undo");
    m.addresses_added(&[at(&a)], lost());
    assert!(m.peers().busy(), "the read back holds it");
    assert_eq!(hold(&m), Some(SnackHold::UnderWay), "through the read back");
    assert_eq!(m.peers_turn(), Some(Intent::ReadAddresses));
    m.addresses_read(Ok(list(&[added(&b)])));
    assert!(!m.peers().busy());
    assert_eq!(hold(&m), None, "the wait ended");

    // Another row's Remove holds the Undo as another change's.
    let mut m = opened(&me, &[], &[added(&a), added(&b)]);
    let _ = input(&mut m, PeersInput::Remove(at(&a)));
    m.address_removed(&at(&a), answer(AddressOutcome::Removed, &[added(&b)]));
    let _ = input(&mut m, PeersInput::Remove(at(&b)));
    assert!(matches!(
        m.peers().snack().0,
        Some(PeersSnack::Removed { .. })
    ));
    assert_eq!(hold(&m), Some(SnackHold::WaitingOther), "B's removal");

    // A removal's Try again is its own; the row's Remove of the same
    // address, with the same snackbar on show, is not.
    let failed = |m: &mut UiModel| {
        let _ = input(m, PeersInput::Remove(at(&a)));
        m.address_removed(
            &at(&a),
            Err(AddressChangeFailure::NotMade(AddressProblem::Unavailable)),
        );
        assert_eq!(
            m.peers().snack().0,
            Some(&PeersSnack::RemoveFailed { address: at(&a) })
        );
    };
    let mut m = opened(&me, &[], &[added(&a)]);
    failed(&mut m);
    assert_eq!(hold(&m), None);
    assert_eq!(
        input(&mut m, PeersInput::TryAgain),
        vec![Intent::RemoveAddress(at(&a))]
    );
    assert_eq!(hold(&m), Some(SnackHold::UnderWay), "its Try again");
    let mut m = opened(&me, &[], &[added(&a)]);
    failed(&mut m);
    assert_eq!(
        input(&mut m, PeersInput::Remove(at(&a))),
        vec![Intent::RemoveAddress(at(&a))]
    );
    assert_eq!(
        m.peers().snack().0,
        Some(&PeersSnack::RemoveFailed { address: at(&a) }),
        "control: the same snackbar on show"
    );
    assert_eq!(hold(&m), Some(SnackHold::WaitingOther), "the menu's Remove");

    // An Undo's Try again is its own.
    let mut m = opened(&me, &[], &[added(&a)]);
    let _ = input(&mut m, PeersInput::Remove(at(&a)));
    m.address_removed(&at(&a), answer(AddressOutcome::Removed, &[]));
    let _ = input(&mut m, PeersInput::Undo);
    m.addresses_added(
        &[at(&a)],
        Err(AddressChangeFailure::NotMade(AddressProblem::Unavailable)),
    );
    assert_eq!(hold(&m), None);
    let _ = input(&mut m, PeersInput::TryAgain);
    assert_eq!(hold(&m), Some(SnackHold::UnderWay), "the Undo's Try again");

    // An add Back left out is another change.
    let mut m = opened(&me, &[], &[added(&a), added(&b)]);
    let _ = input(&mut m, PeersInput::Remove(at(&a)));
    m.address_removed(&at(&a), answer(AddressOutcome::Removed, &[added(&b)]));
    let _ = input(&mut m, PeersInput::OpenAdd);
    let _ = input(&mut m, PeersInput::FieldChanged(at(&a)));
    let _ = input(&mut m, PeersInput::Add);
    let _ = input(&mut m, PeersInput::Close);
    assert_eq!(hold(&m), Some(SnackHold::WaitingOther), "the add left out");
}

/// A barred answer to an add Back left out, a page opened since, asks no
/// focus for the line saying why, which is drawn only past the page;
/// closing the page sends focus there (§8).
#[test]
fn a_barred_add_left_out_asks_no_focus_past_an_open_page() {
    let (me, a, t) = (peer(), peer(), peer());
    let mut m = opened(&me, &[], &[added(&t)]);
    let _ = input(&mut m, PeersInput::OpenAdd);
    let _ = input(&mut m, PeersInput::FieldChanged(at(&a)));
    let _ = input(&mut m, PeersInput::Add);
    let _ = input(&mut m, PeersInput::Close);
    let _ = input(&mut m, PeersInput::TrustRow(at(&t)));
    let asked = m.peers().focus();
    m.addresses_added(
        &[at(&a)],
        Err(AddressChangeFailure::NotMade(AddressProblem::NotPermitted)),
    );
    assert_eq!(
        m.peers().list_problem(),
        Some(ListProblem::Barred(Barred::NotPermitted))
    );
    assert_eq!(m.peers().focus(), asked, "the open page keeps its focus");
    let _ = input(&mut m, PeersInput::Close);
    assert_eq!(focus(&m), Some(PeersFocus::ListProblem), "then to why");
}

/// The no-reach notice claims nothing while a change of either list is
/// on its way -- an add on its page or left out by Back, a trust change
/// from the settings -- since its answer may fill the list (ADR-0062
/// decision 8, §5.6); answered with nothing written, the claim stands.
#[test]
fn no_reach_claims_nothing_while_a_change_is_out() {
    use interweave_human_ui_model::TrustInput;
    let (me, a, q) = (peer(), peer(), peer());
    let not_written = || Err(AddressChangeFailure::NotMade(AddressProblem::Unavailable));
    let mut m = opened(&me, &[], &[]);
    assert!(m.no_reach(), "both read and empty");
    let _ = input(&mut m, PeersInput::OpenAdd);
    let _ = input(&mut m, PeersInput::FieldChanged(at(&a)));
    let _ = input(&mut m, PeersInput::Add);
    assert!(!m.no_reach(), "an add on its way");
    let _ = input(&mut m, PeersInput::Close);
    assert!(!m.no_reach(), "left out by Back");
    m.addresses_added(&[at(&a)], not_written());
    assert!(m.no_reach(), "nothing written: the claim stands");

    let settings = m.trust_settings_mut();
    let _ = settings.input(TrustInput::EntryChanged(q.as_str().to_owned()));
    let _ = settings.input(TrustInput::ProposeAllow);
    let change = TrustChange {
        peer: q.clone(),
        allowed: true,
    };
    let _ = settings.input(TrustInput::Confirm(change.clone()));
    assert!(!m.no_reach(), "a trust change on its way");
    m.trust_settings_mut().set(
        change,
        Err(TrustSetFailure::NotMade(TrustProblem::Unavailable)),
    );
    assert!(m.no_reach());
}

/// An Undo answered made whose read back failed parks its row until a
/// read shows it; a read that dropped it meanwhile -- another
/// administrator's removal -- sends focus as for any row gone: the row
/// after its place, `PeerRowGoneAfterAct` said (§8).
#[test]
fn an_undo_made_whose_row_a_later_read_lacks_is_a_row_gone() {
    let (me, a, b, c) = (peer(), peer(), peer(), peer());
    // Added rows show newest first: C, B, A.
    let mut m = opened(&me, &[], &[added(&a), added(&b), added(&c)]);
    let _ = input(&mut m, PeersInput::Remove(at(&b)));
    m.address_removed(
        &at(&b),
        answer(AddressOutcome::Removed, &[added(&a), added(&c)]),
    );
    let _ = input(&mut m, PeersInput::Undo);
    m.addresses_added(
        &[at(&b)],
        Ok(AddressAnswer {
            outcome: AddressOutcome::Added {
                peer: Some(b.clone()),
            },
            list: Err(AddressProblem::Unavailable),
        }),
    );
    assert_eq!(m.peers_turn(), Some(Intent::ReadAddresses));
    m.addresses_read(Ok(list(&[added(&a), added(&c)])));
    assert_eq!(focus(&m), Some(PeersFocus::Row(at(&a))), "after B: A");
    assert!(m.peers().focus_row_gone(), "said gone");
}

/// An address read that fails while a trust step is open asks no focus
/// for the line saying why, drawn only past the page: the step keeps its
/// focus, and closing it sends focus there (§8).
#[test]
fn a_failed_read_asks_no_focus_past_an_open_page() {
    let (me, a) = (peer(), peer());
    let mut m = opened(&me, &[], &[]);
    let _ = input(&mut m, PeersInput::OpenAdd);
    let _ = input(&mut m, PeersInput::FieldChanged(at(&a)));
    let _ = input(&mut m, PeersInput::Add);
    m.addresses_added(
        &[at(&a)],
        Ok(AddressAnswer {
            outcome: AddressOutcome::Added {
                peer: Some(a.clone()),
            },
            list: Err(AddressProblem::Unavailable),
        }),
    );
    assert_eq!(m.peers().blocks(m.trust_settings()).len(), 1, "step two");
    let asked = m.peers().focus();
    assert_eq!(m.peers_turn(), Some(Intent::ReadAddresses));
    m.addresses_read(Err(AddressProblem::Unavailable));
    assert_eq!(m.peers().focus(), asked, "the step keeps its focus");
    let _ = input(&mut m, PeersInput::NotNow(a.clone()));
    assert!(!m.peers().add_open());
    assert_eq!(focus(&m), Some(PeersFocus::ListProblem), "then to why");
}

/// A control of the list pane asked for while the add page is open is
/// not drawn there, so the page keeps its own focus -- a Remove answered
/// under the page, a barred one, an Undo pressed from the snackbar over
/// it -- and closing the page sends focus to the list (§8).
#[test]
fn a_list_control_asked_under_the_add_page_leaves_its_focus() {
    let (me, a, b) = (peer(), peer(), peer());
    let rows = [added(&a), added(&b)];

    // A Remove answered under the page.
    let mut m = opened(&me, &[], &rows);
    let _ = input(&mut m, PeersInput::Remove(at(&a)));
    let _ = input(&mut m, PeersInput::OpenAdd);
    let asked = m.peers().focus();
    m.address_removed(&at(&a), answer(AddressOutcome::Removed, &[added(&b)]));
    assert!(matches!(
        m.peers().snack().0,
        Some(PeersSnack::Removed { .. })
    ));
    assert_eq!(m.peers().focus(), asked, "the page keeps its focus");

    // An Undo pressed from that snackbar over the page, answered.
    let _ = input(&mut m, PeersInput::Undo);
    m.addresses_added(
        &[at(&a)],
        answer(
            AddressOutcome::Added {
                peer: Some(a.clone()),
            },
            &rows,
        ),
    );
    assert_eq!(m.peers().focus(), asked, "still the page's");
    let _ = input(&mut m, PeersInput::Close);
    assert_eq!(focus(&m), Some(PeersFocus::Opener), "closed: to the list");

    // A Remove answered not permitted under the page; closing it goes to
    // the line saying why.
    let mut m = opened(&me, &[], &rows);
    let _ = input(&mut m, PeersInput::Remove(at(&a)));
    let _ = input(&mut m, PeersInput::OpenAdd);
    let asked = m.peers().focus();
    m.address_removed(
        &at(&a),
        Err(AddressChangeFailure::NotMade(AddressProblem::NotPermitted)),
    );
    assert_eq!(m.peers().focus(), asked);
    let _ = input(&mut m, PeersInput::Close);
    assert_eq!(focus(&m), Some(PeersFocus::ListProblem));
}

/// Back or Escape closes a page opened while a Remove is on its way --
/// the add page, or a row's trust step, where it is Done -- since a Back
/// that does nothing breaks the platform's Back (§5.3, §8). The removal
/// goes on and its answer still lands, said by its snackbar.
#[test]
fn a_page_closes_while_a_removal_is_on_its_way() {
    let (me, a, b) = (peer(), peer(), peer());
    for trust_step in [false, true] {
        let mut m = opened(&me, &[], &[added(&a), added(&b)]);
        assert_eq!(
            input(&mut m, PeersInput::Remove(at(&b))),
            vec![Intent::RemoveAddress(at(&b))]
        );
        if trust_step {
            let _ = input(&mut m, PeersInput::TrustRow(at(&a)));
        } else {
            let _ = input(&mut m, PeersInput::OpenAdd);
        }
        assert!(m.peers().add_open(), "trust step {trust_step}: opened");
        let _ = input(&mut m, PeersInput::Close);
        assert!(!m.peers().add_open(), "trust step {trust_step}: closed");
        m.address_removed(&at(&b), answer(AddressOutcome::Removed, &[added(&a)]));
        assert!(
            matches!(m.peers().snack().0, Some(PeersSnack::Removed { .. })),
            "trust step {trust_step}: {:?}",
            m.peers().snack().0
        );
    }
}

/// The same for the other changes on their way: an Undo, and a removal's
/// read back after its answer was lost.
#[test]
fn a_page_closes_while_an_undo_or_a_read_back_is_on_its_way() {
    let (me, a, b) = (peer(), peer(), peer());
    for read_back in [false, true] {
        let mut m = opened(&me, &[], &[added(&a), added(&b)]);
        let _ = input(&mut m, PeersInput::Remove(at(&b)));
        if read_back {
            m.address_removed(
                &at(&b),
                Err(AddressChangeFailure::Unconfirmed(
                    AddressProblem::Unavailable,
                )),
            );
            assert_eq!(m.peers_turn(), Some(Intent::ReadAddresses), "its read back");
        } else {
            m.address_removed(&at(&b), answer(AddressOutcome::Removed, &[added(&a)]));
            assert_eq!(
                input(&mut m, PeersInput::Undo),
                vec![Intent::AddAddresses(vec![at(&b)])]
            );
        }
        let _ = input(&mut m, PeersInput::OpenAdd);
        assert!(m.peers().add_open(), "read back {read_back}: opened");
        let _ = input(&mut m, PeersInput::Close);
        assert!(!m.peers().add_open(), "read back {read_back}: closed");
    }
}

/// An Undo the device refuses by name -- here a row naming this device,
/// written before that rule and so removable (ADR-0062 decision 1) --
/// leaves the address removed and says that refusal, with no Try again,
/// which the same refusal would meet (§5.2).
#[test]
fn an_undo_refused_by_name_says_why_and_offers_no_retry() {
    let (me, a) = (peer(), peer());
    let mut m = opened(&me, &[], &[added(&a), added(&me)]);
    let _ = input(&mut m, PeersInput::Remove(at(&me)));
    m.address_removed(&at(&me), answer(AddressOutcome::Removed, &[added(&a)]));
    assert!(matches!(
        m.peers().snack().0,
        Some(PeersSnack::Removed { undo: true, .. })
    ));
    assert_eq!(
        input(&mut m, PeersInput::Undo),
        vec![Intent::AddAddresses(vec![at(&me)])]
    );
    m.addresses_added(
        &[at(&me)],
        answer(
            AddressOutcome::Refused(AddressRefused::OwnPeer),
            &[added(&a)],
        ),
    );
    assert_eq!(
        m.peers().snack().0,
        Some(&PeersSnack::UndoRefused(Refusal::OwnAddress))
    );
    assert_eq!(input(&mut m, PeersInput::TryAgain), vec![], "no retry");
}

/// An Undo refused sends focus where the Remove did, a target the app
/// placed: a read dropping that row before focus reaches it says no
/// `PeerRowGoneAfterAct` (section 8's first row-gone row is for a row
/// acted on).
#[test]
fn an_undo_refused_focus_is_placed_not_acted_on() {
    let (me, a, b, c) = (peer(), peer(), peer(), peer());
    // Added rows show newest first: C, B, A.
    let mut m = opened(&me, &[], &[added(&a), added(&b), added(&c)]);
    let _ = input(&mut m, PeersInput::Remove(at(&b)));
    m.address_removed(
        &at(&b),
        answer(AddressOutcome::Removed, &[added(&a), added(&c)]),
    );
    let _ = input(&mut m, PeersInput::Undo);
    m.addresses_added(
        &[at(&b)],
        answer(
            AddressOutcome::Refused(AddressRefused::Bound),
            &[added(&a), added(&c)],
        ),
    );
    assert_eq!(
        focus(&m),
        Some(PeersFocus::Row(at(&a))),
        "as after B's Remove"
    );
    m.addresses_read(Ok(list(&[added(&c)])));
    assert!(!m.peers().focus_row_gone());
}

/// An add left unknown, then the field edited to other text not yet
/// sent: a later read that shows the earlier add made decides nothing
/// over the edit -- the field, its page at step one and its focus stand --
/// since the unknown line no longer speaks for what is in the field, and
/// its note goes with the edit (ux-designer-01, REPLY 01a1694a). The
/// control: the field left as sent is decided as before.
#[test]
fn an_unknown_add_decided_after_the_field_was_edited_keeps_the_edit() {
    let (me, them, other) = (peer(), peer(), peer());
    let line = at(&them);
    let start = || {
        let mut m = opened(&me, &[], &[]);
        let _ = input(&mut m, PeersInput::OpenAdd);
        let _ = input(&mut m, PeersInput::FieldChanged(line.clone()));
        let _ = input(&mut m, PeersInput::Add);
        m.addresses_added(
            std::slice::from_ref(&line),
            Err(AddressChangeFailure::Unconfirmed(
                AddressProblem::Unavailable,
            )),
        );
        assert_eq!(m.peers_turn(), Some(Intent::ReadAddresses));
        m.addresses_read(Err(AddressProblem::Unavailable));
        assert_eq!(
            m.peers().add_page_note(),
            Some(&AddNote::Unknown { lines: 1 })
        );
        m
    };
    for edited in [true, false] {
        let mut m = start();
        if edited {
            let focused = focus(&m);
            let _ = input(&mut m, PeersInput::FieldChanged(at(&other)));
            assert_eq!(
                m.peers().add_page_note(),
                None,
                "the note goes with the edit"
            );
            assert_eq!(focus(&m), focused, "focus stays");
            // Back to the same lines: the claim has ended, the note stays gone.
            let _ = input(&mut m, PeersInput::FieldChanged(line.clone()));
            assert_eq!(m.peers().add_page_note(), None, "not restored");
            let _ = input(&mut m, PeersInput::FieldChanged(at(&other)));
        }
        m.addresses_read(Ok(list(&[added(&them)])));
        if edited {
            assert_eq!(m.peers().field(), at(&other), "the edit stands");
            assert_eq!(m.peers().add_result(), None, "no step two for the old add");
            assert!(m.peers().add_open());
            assert_eq!(focus(&m), Some(PeersFocus::AddButton), "focus not moved");
        } else {
            assert_eq!(
                m.peers().add_result(),
                Some(&AddResult::Checked { lines: 1 }),
                "decided as sent"
            );
        }
    }
}

/// An add left unknown, the field edited away and back to its lines, then
/// Add, writing nothing: still unknown, never "nothing was changed", since
/// the first write may have landed (§5.7) -- the edit ended the note's
/// claim on the page, not what is known of the lines.
#[test]
fn an_unknown_add_edited_away_and_back_is_still_unknown_on_a_retry() {
    let (me, them, other) = (peer(), peer(), peer());
    let line = at(&them);
    let mut m = opened(&me, &[], &[]);
    let _ = input(&mut m, PeersInput::OpenAdd);
    let _ = input(&mut m, PeersInput::FieldChanged(line.clone()));
    let _ = input(&mut m, PeersInput::Add);
    m.addresses_added(
        std::slice::from_ref(&line),
        Err(AddressChangeFailure::Unconfirmed(
            AddressProblem::Unavailable,
        )),
    );
    assert_eq!(m.peers_turn(), Some(Intent::ReadAddresses));
    m.addresses_read(Err(AddressProblem::Unavailable));
    // The same lines as trimmed (§5.3): no edit away, the note stays.
    let _ = input(&mut m, PeersInput::FieldChanged(format!("  {line}  \n")));
    assert_eq!(
        m.peers().add_page_note(),
        Some(&AddNote::Unknown { lines: 1 }),
        "the same lines keep the note"
    );
    let _ = input(&mut m, PeersInput::FieldChanged(at(&other)));
    let _ = input(&mut m, PeersInput::FieldChanged(line.clone()));
    assert_eq!(
        input(&mut m, PeersInput::Add),
        vec![Intent::AddAddresses(vec![line.clone()])]
    );
    m.addresses_added(
        std::slice::from_ref(&line),
        Err(AddressChangeFailure::NotMade(AddressProblem::Unavailable)),
    );
    assert_eq!(
        m.peers().add_page_note(),
        Some(&AddNote::Unknown { lines: 1 }),
        "never AddFailed: the first add may have landed"
    );
}

/// A row's Trust taken after the row stopped offering it -- a press
/// queued while the trust list was being read, and the read lists the
/// peer -- opens no trust step: the step is offered only for a peer not
/// yet trusted (§5.3), and a block already trusted would leave a page
/// with nothing to press. The control: a peer still needing trust opens
/// it.
#[test]
fn a_rows_trust_taken_after_its_peer_is_trusted_opens_nothing() {
    let (me, a, b) = (peer(), peer(), peer());
    let mut m = opened(&me, std::slice::from_ref(&a), &[added(&a), added(&b)]);
    assert_eq!(input(&mut m, PeersInput::TrustRow(at(&a))), vec![]);
    assert!(!m.peers().add_open(), "no step for a trusted peer");
    let _ = input(&mut m, PeersInput::TrustRow(at(&b)));
    assert!(m.peers().add_open(), "the control: B needs trust");
}

/// A removal sent while Peers' opening read is out, that read failing
/// before the removal answers: the answer is told against the list as it
/// stood when Remove was pressed, not the none the failed read left -- a
/// row the configuration turns off offers no Undo (§5.2), and focus goes
/// to the row after it (§8).
#[test]
fn a_removal_answered_after_a_failed_read_is_told_against_its_own_list() {
    let (me, a, b) = (peer(), peer(), peer());
    let off = |p: &TransportIdentity| PeerAddress {
        dialled: false,
        ..added(p)
    };
    // Added rows show newest first: B, A.
    let mut m = opened(&me, &[], &[off(&a), off(&b)]);
    let _ = input(&mut m, PeersInput::Opened);
    assert_eq!(
        input(&mut m, PeersInput::Remove(at(&b))),
        vec![Intent::RemoveAddress(at(&b))]
    );
    m.addresses_read(Err(AddressProblem::Unavailable));
    m.address_removed(&at(&b), answer(AddressOutcome::Removed, &[off(&a)]));
    assert!(
        matches!(
            m.peers().snack().0,
            Some(PeersSnack::Removed { undo: false, .. })
        ),
        "{:?}",
        m.peers().snack().0
    );
    assert_eq!(landed(&m), Some(PeersFocus::Row(at(&a))), "after B: A");
}

/// A block whose Trust was left unknown, the page kept open, and a later
/// read of the trust list succeeding: the read decides it (§5.7, "until a
/// read shows it") -- not listed, the block says its Trust was not made
/// and offers Trust again; listed, it is trusted. Never left unknown, and
/// the page stays open either way, focus where it was (§5.3, §8).
#[test]
fn an_unknown_trust_a_later_read_decides_is_no_longer_unknown() {
    for listed in [false, true] {
        let (me, them) = (peer(), peer());
        let mut m = opened(&me, &[], &[]);
        let _ = input(&mut m, PeersInput::OpenAdd);
        let _ = input(&mut m, PeersInput::FieldChanged(at(&them)));
        let _ = input(&mut m, PeersInput::Add);
        m.addresses_added(
            &[at(&them)],
            answer(
                AddressOutcome::Added {
                    peer: Some(them.clone()),
                },
                &[added(&them)],
            ),
        );
        let change = TrustChange {
            peer: them.clone(),
            allowed: true,
        };
        let _ = input(&mut m, PeersInput::Trust(them.clone()));
        m.trust_settings_mut().set(
            change,
            Err(TrustSetFailure::Unconfirmed(TrustProblem::Unavailable)),
        );
        let _ = m.peers_turn();
        assert_eq!(
            m.trust_settings_mut().take_reread(),
            Some(Intent::ReadTrust)
        );
        m.trust_settings_mut().read(Err(TrustProblem::Unavailable));
        let _ = m.peers_turn();
        assert_eq!(
            m.peers().blocks(m.trust_settings())[0].problem,
            Some(BlockProblem::Unknown)
        );
        // The daemon back: its read of the list succeeds.
        let before = focus(&m);
        let _ = m.trust_settings_mut().opened();
        m.trust_settings_mut().read(Ok(TrustList {
            local_peer: Some(me.clone()),
            allowed: if listed {
                vec![TrustRow::added_here(them.clone())]
            } else {
                Vec::new()
            },
        }));
        let _ = m.peers_turn();
        let block = &m.peers().blocks(m.trust_settings());
        // Decided in place either way: the page stays open, since only
        // the person's act closes it (§5.3).
        assert!(m.peers().add_open(), "the page stays open");
        if listed {
            assert_eq!(block[0].state, BlockState::Trusted, "listed: trusted");
            assert_eq!(block[0].problem, None);
            assert_eq!(focus(&m), before, "focus not moved by the read");
            // Decided, the one block's page shows Done as its exit, and
            // focus held on its Trust or Not now, now gone, goes there.
            assert!(m.peers().done_shown(m.trust_settings()), "Done shows");
            assert_eq!(
                m.peers()
                    .focus_after_block_decided(m.trust_settings(), &them, BlockHeld::Choice),
                Some(PeersFocus::Done)
            );
            // Its problem line went too: focus on it goes to the block's
            // new line, in its place.
            assert_eq!(
                m.peers()
                    .focus_after_block_decided(m.trust_settings(), &them, BlockHeld::Problem),
                Some(PeersFocus::BlockState(them.clone()))
            );
        } else {
            assert_eq!(
                block[0].problem,
                Some(BlockProblem::NotMade),
                "not listed: not made"
            );
            assert_eq!(focus(&m), before, "focus not moved by the read");
            // Undecided, Trust offered again: no Done, and its Trust and
            // Not now stay, so focus on them stays too.
            assert!(!m.peers().done_shown(m.trust_settings()), "no Done");
            assert_eq!(
                m.peers()
                    .focus_after_block_decided(m.trust_settings(), &them, BlockHeld::Choice),
                None
            );
            // The line stays, its words changed: focus on it stays.
            assert_eq!(
                m.peers()
                    .focus_after_block_decided(m.trust_settings(), &them, BlockHeld::Problem),
                None
            );
        }
    }
}

/// A block of several left not known -- `TrustStepUnknown`, or
/// `TrustStepSupersededUnread` -- that a read the person did not ask for
/// decides trusted: its Trust and Not now go, so focus held on them goes
/// to the next undecided block's title, else Done; the page stays open
/// with Done shown (§5.3, §8's row for that read).
#[test]
fn a_block_of_several_decided_by_an_unasked_read_sends_its_buttons_focus_on() {
    for superseded in [false, true] {
        for other_decided in [false, true] {
            let (me, a, b) = (peer(), peer(), peer());
            let mut m = opened(&me, &[], &[]);
            let _ = input(&mut m, PeersInput::OpenAdd);
            let _ = input(
                &mut m,
                PeersInput::FieldChanged(format!("{}\n{}", at(&a), at(&b))),
            );
            let _ = input(&mut m, PeersInput::Add);
            m.addresses_added(
                &[at(&a), at(&b)],
                answer(
                    AddressOutcome::Added { peer: None },
                    &[added(&a), added(&b)],
                ),
            );
            let _ = m.peers_turn();
            let _ = input(&mut m, PeersInput::Trust(a.clone()));
            m.trust_settings_mut().set(
                TrustChange {
                    peer: a.clone(),
                    allowed: true,
                },
                Err(if superseded {
                    TrustSetFailure::Superseded
                } else {
                    TrustSetFailure::Unconfirmed(TrustProblem::Unavailable)
                }),
            );
            let _ = m.peers_turn();
            assert_eq!(
                m.trust_settings_mut().take_reread(),
                Some(Intent::ReadTrust)
            );
            m.trust_settings_mut().read(Err(TrustProblem::Unavailable));
            let _ = m.peers_turn();
            assert_eq!(
                m.peers().blocks(m.trust_settings())[0].problem,
                Some(if superseded {
                    BlockProblem::SupersededUnread
                } else {
                    BlockProblem::Unknown
                })
            );
            if other_decided {
                let _ = input(&mut m, PeersInput::NotNow(b.clone()));
            }
            // Undecided, A still draws its Trust and Not now.
            assert_eq!(
                m.peers()
                    .focus_after_block_decided(m.trust_settings(), &a, BlockHeld::Choice),
                None
            );
            let _ = m.trust_settings_mut().opened();
            m.trust_settings_mut().read(Ok(TrustList {
                local_peer: Some(me.clone()),
                allowed: vec![TrustRow::added_here(a.clone())],
            }));
            let _ = m.peers_turn();
            assert!(m.peers().add_open(), "the page stays open");
            assert_eq!(
                m.peers().blocks(m.trust_settings())[0].state,
                BlockState::Trusted
            );
            assert!(m.peers().done_shown(m.trust_settings()));
            assert_eq!(
                m.peers()
                    .focus_after_block_decided(m.trust_settings(), &a, BlockHeld::Choice),
                Some(if other_decided {
                    PeersFocus::Done
                } else {
                    PeersFocus::Block(b.clone())
                }),
                "superseded {superseded}, B decided {other_decided}"
            );
            assert_eq!(
                m.peers()
                    .focus_after_block_decided(m.trust_settings(), &a, BlockHeld::Problem),
                Some(PeersFocus::BlockState(a.clone()))
            );
            // B, not decided by the read, has no move of its own.
            assert_eq!(
                m.peers()
                    .focus_after_block_decided(m.trust_settings(), &b, BlockHeld::Choice),
                None
            );
        }
    }
}

/// A removal left unknown, then a read that fails, then its snackbar's
/// Try again: the retry is told against the list its removal was sent
/// against, the only one known, as the first answer would have been --
/// a row the configuration turns off offers no Undo (§5.2), and focus
/// goes to the row after it (§8). A removal not made has no Try again
/// after a read that fails: its snackbar goes with the list
/// (`a_failed_read_takes_a_failed_removals_snackbar_away`).
#[test]
fn a_removal_try_again_after_a_failed_read_is_told_against_its_removals_list() {
    let (me, a, b) = (peer(), peer(), peer());
    let off = |p: &TransportIdentity| PeerAddress {
        dialled: false,
        ..added(p)
    };
    // Added rows show newest first: B, A.
    let mut m = opened(&me, &[], &[off(&a), off(&b)]);
    let _ = input(&mut m, PeersInput::Remove(at(&b)));
    m.address_removed(
        &at(&b),
        Err(AddressChangeFailure::Unconfirmed(
            AddressProblem::Unavailable,
        )),
    );
    let _ = m.peers_turn();
    m.addresses_read(Err(AddressProblem::Unavailable));
    assert_eq!(
        m.peers().snack().0,
        Some(&PeersSnack::RemoveUnknown { address: at(&b) })
    );
    assert_eq!(
        input(&mut m, PeersInput::TryAgain),
        vec![Intent::RemoveAddress(at(&b))]
    );
    m.address_removed(&at(&b), answer(AddressOutcome::Removed, &[off(&a)]));
    assert!(
        matches!(
            m.peers().snack().0,
            Some(PeersSnack::Removed { undo: false, .. })
        ),
        "{:?}",
        m.peers().snack().0
    );
    assert_eq!(landed(&m), Some(PeersFocus::Row(at(&a))), "after B: A");
}

/// Two removals left unknown in turn, then the first removed again and
/// that write answered as writing nothing: still unknown, never "still in
/// the list", since its first removal may have landed -- each change left
/// unknown stays so until a read shows it or an answer decides it, not
/// only the latest (§5.7). A read that succeeds decides them all.
#[test]
fn every_removal_left_unknown_stays_unknown_until_decided() {
    let (me, a, b, c) = (peer(), peer(), peer(), peer());
    let rows = [added(&a), added(&b), added(&c)];
    let lost = |m: &mut UiModel, p: &TransportIdentity| {
        assert_eq!(
            input(m, PeersInput::Remove(at(p))),
            vec![Intent::RemoveAddress(at(p))]
        );
        m.address_removed(
            &at(p),
            Err(AddressChangeFailure::Unconfirmed(
                AddressProblem::Unavailable,
            )),
        );
        assert_eq!(m.peers_turn(), Some(Intent::ReadAddresses));
        m.addresses_read(Err(AddressProblem::Unavailable));
        assert_eq!(
            m.peers().snack().0,
            Some(&PeersSnack::RemoveUnknown { address: at(p) })
        );
    };
    let mut m = opened(&me, &[], &rows);
    // A failed read back keeps the list as last read on show, so B's row
    // is there to remove.
    lost(&mut m, &a);
    lost(&mut m, &b);
    let _ = input(&mut m, PeersInput::Remove(at(&a)));
    m.address_removed(
        &at(&a),
        Err(AddressChangeFailure::NotMade(AddressProblem::Internal)),
    );
    assert_eq!(
        m.peers().snack().0,
        Some(&PeersSnack::RemoveUnknown { address: at(&a) }),
        "A's first removal may have landed"
    );

    // A read that succeeds decides both: a later write of A that writes
    // nothing is then not made.
    m.addresses_read(Ok(list(&rows)));
    let _ = input(&mut m, PeersInput::Remove(at(&a)));
    m.address_removed(
        &at(&a),
        Err(AddressChangeFailure::NotMade(AddressProblem::Internal)),
    );
    assert_eq!(
        m.peers().snack().0,
        Some(&PeersSnack::RemoveFailed { address: at(&a) }),
        "decided by the read"
    );
}

/// The page's own add awaiting its answer is the page's wait (§5.3):
/// while it is out, and not once it is answered, nor once Back has left
/// it out, its page closed.
#[test]
fn the_pages_add_waits_while_it_is_out() {
    let (me, them) = (peer(), peer());
    let mut m = opened(&me, &[], &[]);
    let _ = input(&mut m, PeersInput::OpenAdd);
    let _ = input(&mut m, PeersInput::FieldChanged(at(&them)));
    assert!(!m.peers().add_waiting(), "nothing sent yet");
    let _ = input(&mut m, PeersInput::Add);
    assert!(m.peers().add_waiting(), "its add out");
    m.addresses_added(
        &[at(&them)],
        answer(AddressOutcome::Refused(AddressRefused::Grammar), &[]),
    );
    assert!(!m.peers().add_waiting(), "answered");
    let _ = input(&mut m, PeersInput::Add);
    assert!(m.peers().add_waiting());
    let _ = input(&mut m, PeersInput::Close);
    assert!(!m.peers().add_waiting(), "left out by Back");
}

fn left_unknown(m: &mut UiModel, p: &TransportIdentity) {
    assert_eq!(
        input(m, PeersInput::Remove(at(p))),
        vec![Intent::RemoveAddress(at(p))]
    );
    m.address_removed(
        &at(p),
        Err(AddressChangeFailure::Unconfirmed(
            AddressProblem::Unavailable,
        )),
    );
    assert_eq!(m.peers_turn(), Some(Intent::ReadAddresses));
    m.addresses_read(Err(AddressProblem::Unavailable));
}

fn not_written() -> Result<AddressAnswer, AddressChangeFailure> {
    Err(AddressChangeFailure::NotMade(AddressProblem::Internal))
}

/// An Undo of A left unknown, then a removal of A that writes nothing:
/// a removal is no retry of an Undo, and says its own outcome -- A is
/// listed, still in the list (§5.7) -- never the Undo's unknown line,
/// whose Try again would add A back.
#[test]
fn a_removal_is_no_retry_of_an_unknown_undo() {
    let (me, a, x) = (peer(), peer(), peer());
    let mut m = opened(&me, &[], &[added(&a), added(&x)]);
    let _ = input(&mut m, PeersInput::Remove(at(&a)));
    m.address_removed(&at(&a), answer(AddressOutcome::Removed, &[added(&x)]));
    let _ = input(&mut m, PeersInput::Undo);
    m.addresses_added(
        &[at(&a)],
        Err(AddressChangeFailure::Unconfirmed(
            AddressProblem::Unavailable,
        )),
    );
    let _ = m.peers_turn();
    m.addresses_read(Err(AddressProblem::Unavailable));
    assert_eq!(
        m.peers().snack().0,
        Some(&PeersSnack::UndoUnknown { address: at(&a) })
    );
    // Another removal's answer lists A: the Undo landed, A's row is drawn.
    let _ = input(&mut m, PeersInput::Remove(at(&x)));
    m.address_removed(&at(&x), answer(AddressOutcome::Removed, &[added(&a)]));
    let _ = input(&mut m, PeersInput::Remove(at(&a)));
    m.address_removed(&at(&a), not_written());
    assert_eq!(
        m.peers().snack().0,
        Some(&PeersSnack::RemoveFailed { address: at(&a) })
    );
}

/// Two removals left unknown, B's line on show, then another removal's
/// answer bringing the list: it shows the device as it is, so it decides
/// A, whose line is not on show, as a read would -- a later removal of A
/// that writes nothing is not made, still in the list.
#[test]
fn an_answers_list_decides_the_changes_left_unknown_off_show() {
    let (me, a, b, x) = (peer(), peer(), peer(), peer());
    let rows = [added(&a), added(&b), added(&x)];
    let mut m = opened(&me, &[], &rows);
    left_unknown(&mut m, &a);
    left_unknown(&mut m, &b);
    let _ = input(&mut m, PeersInput::Remove(at(&x)));
    m.address_removed(
        &at(&x),
        answer(AddressOutcome::Removed, &[added(&a), added(&b)]),
    );
    let _ = input(&mut m, PeersInput::Remove(at(&a)));
    m.address_removed(&at(&a), not_written());
    assert_eq!(
        m.peers().snack().0,
        Some(&PeersSnack::RemoveFailed { address: at(&a) }),
        "decided by the list"
    );
}

/// Two removals left unknown, B's line on show, then an answer for A
/// itself, its list not read back: the answer decides A, though its line
/// is not on show -- a later removal of A that writes nothing is not
/// made.
#[test]
fn an_answer_decides_its_own_change_left_unknown_off_show() {
    let (me, a, b) = (peer(), peer(), peer());
    let rows = [added(&a), added(&b)];
    let mut m = opened(&me, &[], &rows);
    left_unknown(&mut m, &a);
    left_unknown(&mut m, &b);
    let _ = input(&mut m, PeersInput::Remove(at(&a)));
    m.address_removed(
        &at(&a),
        Ok(AddressAnswer {
            outcome: AddressOutcome::Refused(AddressRefused::Configured),
            list: Err(AddressProblem::Unavailable),
        }),
    );
    let _ = input(&mut m, PeersInput::Remove(at(&a)));
    m.address_removed(&at(&a), not_written());
    assert_eq!(
        m.peers().snack().0,
        Some(&PeersSnack::RemoveFailed { address: at(&a) }),
        "decided by its answer"
    );
}

/// An add of several lines answered line by line (IPC 2.9): only the
/// lines answered added are counted and their peers named, while every
/// peer of the add not trusted gets its block (§5.3).
#[test]
fn an_add_of_several_counts_the_lines_it_added_and_offers_every_peer() {
    let (me, a, b) = (peer(), peer(), peer());
    let mut m = opened(&me, &[], &[added(&b)]);
    let _ = input(&mut m, PeersInput::OpenAdd);
    let _ = input(&mut m, PeersInput::ScanPressed(ScanControl::Camera));
    let code = vec![at(&a), at(&b)];
    let _ = input(&mut m, PeersInput::ScanPressed(ScanControl::Camera));
    let (_, sent) = m.scanned(&code.join("\n"));
    assert_eq!(sent, Some(Intent::AddAddresses(code.clone())));
    m.addresses_added(
        &code,
        answer(
            AddressOutcome::AddedLines(vec![
                LineAdded {
                    added: true,
                    peer: Some(a.clone()),
                },
                LineAdded {
                    added: false,
                    peer: Some(b.clone()),
                },
            ]),
            &[added(&b), added(&a)],
        ),
    );
    assert_eq!(
        m.peers().add_result(),
        Some(&AddResult::Added {
            lines: 1,
            peers: vec![a.clone()]
        }),
        "the line already there is not counted"
    );
    let blocks: Vec<TransportIdentity> = m
        .peers()
        .blocks(m.trust_settings())
        .into_iter()
        .map(|b| b.peer)
        .collect();
    assert_eq!(blocks, vec![a, b], "every untrusted peer of the add");
}

/// The add of several names the line it refuses by its index, and that
/// line is the one the refusal shows, the field left as it was (§5.3).
#[test]
fn an_add_of_several_refused_names_the_line_at_its_index() {
    let me = peer();
    let mut m = opened(&me, &[], &[]);
    let _ = input(&mut m, PeersInput::OpenAdd);
    let _ = input(&mut m, PeersInput::ScanPressed(ScanControl::Camera));
    let code = vec![at(&peer()), at(&peer()), at(&peer())];
    let _ = input(&mut m, PeersInput::ScanPressed(ScanControl::Camera));
    let _ = m.scanned(&code.join("\n"));
    m.addresses_added(
        &code,
        answer(
            AddressOutcome::RefusedLine {
                why: AddressRefused::Bound,
                line: 2,
            },
            &[],
        ),
    );
    assert_eq!(
        m.peers().add_page_note(),
        Some(&AddNote::Refused {
            line: code[2].clone(),
            why: Refusal::Limit
        })
    );
    assert_eq!(m.peers().add_result(), None, "nothing was added");
    assert_eq!(m.peers().field(), "");
}

/// A desktop scan ends where it started: an image with no code, or with
/// a code that is no address list, says so under the scan controls with
/// focus on the control used; a dialog cancelled sends focus back to it
/// unsaid; the camera's viewfinder stays open on a code that is not an
/// address (§5.5, §8).
#[test]
fn an_image_scan_that_adds_nothing_returns_to_its_control() {
    let me = peer();
    let mut m = opened(&me, &[], &[]);
    let _ = input(&mut m, PeersInput::OpenAdd);

    let _ = input(&mut m, PeersInput::ScanPressed(ScanControl::OpenImage));
    assert!(m.peers().scan_open());
    assert!(input(&mut m, PeersInput::ImageNoCode).is_empty());
    assert!(!m.peers().scan_open());
    assert_eq!(m.peers().add_page_note(), Some(&AddNote::ImageNoCode));
    assert_eq!(focus(&m), Some(PeersFocus::Scan(ScanControl::OpenImage)));

    let _ = input(&mut m, PeersInput::ScanPressed(ScanControl::PasteImage));
    assert_eq!(
        m.scanned("https://example.org"),
        (ScanVerdict::NotAddress, None)
    );
    assert!(!m.peers().scan_open(), "an image is read once");
    assert_eq!(m.peers().add_page_note(), Some(&AddNote::NotAddress));
    assert_eq!(focus(&m), Some(PeersFocus::Scan(ScanControl::PasteImage)));

    let _ = input(&mut m, PeersInput::ScanPressed(ScanControl::OpenImage));
    let _ = input(&mut m, PeersInput::ScannerClosed);
    assert_eq!(focus(&m), Some(PeersFocus::Scan(ScanControl::OpenImage)));

    let _ = input(&mut m, PeersInput::ScanPressed(ScanControl::Camera));
    assert_eq!(
        m.scanned("https://example.org"),
        (ScanVerdict::NotAddress, None)
    );
    assert!(m.peers().scan_open(), "the viewfinder stays open");
    let _ = input(&mut m, PeersInput::ScannerClosed);
    assert_eq!(focus(&m), Some(PeersFocus::Scan(ScanControl::Camera)));
}

/// A scan press while a scan is open changes nothing: the dialog's
/// result, its line and focus stay with the control that opened it, and
/// no line of the open scan is cleared (§5.5, §8; #409 r3 F4).
#[test]
fn a_scan_press_while_a_scan_is_open_changes_nothing() {
    let me = peer();
    let mut m = opened(&me, &[], &[]);
    let _ = input(&mut m, PeersInput::OpenAdd);
    let _ = input(&mut m, PeersInput::ScanPressed(ScanControl::OpenImage));
    assert!(m.peers().scan_open());
    assert!(input(&mut m, PeersInput::ScanPressed(ScanControl::PasteImage)).is_empty());
    assert!(m.peers().scan_open(), "the open scan is still the one");
    assert!(input(&mut m, PeersInput::ImageNoCode).is_empty());
    assert_eq!(m.peers().add_page_note(), Some(&AddNote::ImageNoCode));
    assert_eq!(focus(&m), Some(PeersFocus::Scan(ScanControl::OpenImage)));
}

/// A scanned add on its way waits with focus on Add, which reads as
/// waiting (§5.3, §8).
#[test]
fn a_scanned_add_on_its_way_waits_on_add() {
    let me = peer();
    let mut m = opened(&me, &[], &[]);
    let _ = input(&mut m, PeersInput::OpenAdd);
    let _ = input(&mut m, PeersInput::ScanPressed(ScanControl::PasteImage));
    let (_, sent) = m.scanned(&at(&peer()));
    assert!(sent.is_some());
    assert!(m.peers().busy());
    assert_eq!(focus(&m), Some(PeersFocus::AddButton));
}

/// Show reads this device's addresses only when opened, once, and draws
/// at most a code's sixteen lines in the runtime's order, focus on its
/// warning; closing it sends focus back to its opener, and an answer
/// that lands after it closed shows nothing (§5.4, §8).
#[test]
fn show_reads_once_on_opening_and_draws_sixteen_lines_in_order() {
    use interweave_human_client_api::ShowAddresses;
    use interweave_human_ui_model::ShowState;
    let me = peer();
    let mut m = opened(&me, &[], &[]);
    assert_eq!(m.peers().show(), None);
    assert_eq!(
        input(&mut m, PeersInput::OpenShow),
        vec![Intent::ReadOwnAddresses]
    );
    assert!(input(&mut m, PeersInput::OpenShow).is_empty(), "one read");
    assert_eq!(m.peers().show(), Some(&ShowState::Reading));
    assert_eq!(focus(&m), Some(PeersFocus::ShowWarning));

    let lines: Vec<String> = (0..20)
        .map(|i| format!("/ip4/192.168.1.{i}/tcp/4001/p2p/{}", me.as_str()))
        .collect();
    m.own_addresses_read(Ok(ShowAddresses {
        peer: me.clone(),
        addresses: lines.clone(),
        truncated: false,
    }));
    assert_eq!(
        m.peers().show(),
        Some(&ShowState::Shown {
            peer: me.clone(),
            lines: lines[..CODE_LINES].to_vec()
        })
    );

    let _ = input(&mut m, PeersInput::CloseShow);
    assert_eq!(m.peers().show(), None);
    assert_eq!(focus(&m), Some(PeersFocus::ShowOpener));

    let answer = || {
        Ok(ShowAddresses {
            peer: me.clone(),
            addresses: lines[..1].to_vec(),
            truncated: false,
        })
    };
    let _ = input(&mut m, PeersInput::OpenShow);
    let _ = input(&mut m, PeersInput::CloseShow);
    m.own_addresses_read(answer());
    assert_eq!(m.peers().show(), None, "a closed page shows nothing");

    // Closed and opened again with the read still on its way: no second
    // read, and its answer draws the page open now.
    assert_eq!(
        input(&mut m, PeersInput::OpenShow),
        vec![Intent::ReadOwnAddresses]
    );
    let _ = input(&mut m, PeersInput::CloseShow);
    assert!(
        input(&mut m, PeersInput::OpenShow).is_empty(),
        "one in flight"
    );
    m.own_addresses_read(answer());
    assert!(matches!(m.peers().show(), Some(ShowState::Shown { .. })));
}

/// No address is not a failure, and a failure is never "no address":
/// each read's failure has its line and focus, Try again only where a
/// retry may mend it, and a Try again that succeeds sends focus to the
/// warning as on opening (§5.4, §8).
#[test]
fn show_says_no_address_and_each_failure_by_what_is_true() {
    use interweave_human_client_api::ShowAddresses;
    use interweave_human_ui_model::{ShowProblem, ShowState};
    let me = peer();
    let none = || {
        Ok(ShowAddresses {
            peer: peer(),
            addresses: Vec::new(),
            truncated: false,
        })
    };
    let mut m = opened(&me, &[], &[]);
    let _ = input(&mut m, PeersInput::OpenShow);
    m.own_addresses_read(none());
    assert_eq!(m.peers().show(), Some(&ShowState::NoAddress));
    let _ = input(&mut m, PeersInput::CloseShow);

    for (problem, shown, again) in [
        (AddressProblem::Unavailable, ShowProblem::Failed, true),
        (AddressProblem::Internal, ShowProblem::Failed, true),
        (
            AddressProblem::Incompatible,
            ShowProblem::Incompatible,
            false,
        ),
        (
            AddressProblem::NotPermitted,
            ShowProblem::NotPermitted,
            false,
        ),
    ] {
        let _ = input(&mut m, PeersInput::OpenShow);
        m.own_addresses_read(Err(problem));
        assert_eq!(m.peers().show(), Some(&ShowState::Unread(shown)));
        assert_eq!(focus(&m), Some(PeersFocus::ShowProblem));
        let retried = input(&mut m, PeersInput::ShowTryAgain);
        assert_eq!(retried.is_empty(), !again, "{problem:?}");
        if again {
            m.own_addresses_read(none());
            assert_eq!(focus(&m), Some(PeersFocus::ShowWarning));
        }
        let _ = input(&mut m, PeersInput::CloseShow);
    }
}

/// Each scan line says what went wrong with the image -- unreadable, no
/// image on the clipboard, a clipboard unreadable -- focus on the control used, and goes at the
/// next scan press or an edit of the field (§5.5, §8).
#[test]
fn a_scan_line_names_its_cause_and_goes_at_the_next_press_or_edit() {
    let me = peer();
    let mut m = opened(&me, &[], &[]);
    let _ = input(&mut m, PeersInput::OpenAdd);
    for (control, given, note) in [
        (
            ScanControl::OpenImage,
            PeersInput::ImageUnreadable,
            AddNote::ImageUnreadable,
        ),
        (
            ScanControl::PasteImage,
            PeersInput::ClipboardNoImage,
            AddNote::ClipboardNoImage,
        ),
        (
            ScanControl::PasteImage,
            PeersInput::ClipboardUnreadable,
            AddNote::ClipboardUnreadable,
        ),
    ] {
        let _ = input(&mut m, PeersInput::ScanPressed(control));
        let _ = input(&mut m, given);
        assert_eq!(m.peers().add_page_note(), Some(&note));
        assert_eq!(focus(&m), Some(PeersFocus::Scan(control)));
    }
    // The next press takes it away, whatever that scan then says.
    let _ = input(&mut m, PeersInput::ScanPressed(ScanControl::OpenImage));
    assert_eq!(m.peers().add_page_note(), None);
    let _ = input(&mut m, PeersInput::ImageNoCode);
    assert_eq!(m.peers().add_page_note(), Some(&AddNote::ImageNoCode));
    // An edit of the field takes it away too.
    let _ = input(&mut m, PeersInput::FieldChanged("/ip4".to_owned()));
    assert_eq!(m.peers().add_page_note(), None);
}

/// A press of Add removes a scan line left on the page: such a line
/// stands only while the field is empty, so Add says `AddressNeeded`
/// in its place (§5.3).
#[test]
fn a_press_of_add_removes_a_scan_line() {
    let me = peer();
    let mut m = opened(&me, &[], &[]);
    let _ = input(&mut m, PeersInput::OpenAdd);
    let _ = input(&mut m, PeersInput::ScanPressed(ScanControl::PasteImage));
    let _ = input(&mut m, PeersInput::ClipboardNoImage);
    assert_eq!(m.peers().add_page_note(), Some(&AddNote::ClipboardNoImage));
    assert!(input(&mut m, PeersInput::Add).is_empty());
    assert_eq!(m.peers().add_page_note(), Some(&AddNote::AddressNeeded));
}

/// A reader's result that outlived its scan -- the page closed and was
/// opened again while an image was read -- adds nothing: a code is taken
/// only by the scan open now (#409 C4).
#[test]
fn a_code_with_no_scan_open_adds_nothing() {
    let me = peer();
    let mut m = opened(&me, &[], &[]);
    let _ = input(&mut m, PeersInput::OpenAdd);
    let _ = input(&mut m, PeersInput::ScanPressed(ScanControl::PasteImage));
    let _ = input(&mut m, PeersInput::Close);
    let _ = input(&mut m, PeersInput::OpenAdd);
    assert!(!m.peers().scan_open());
    assert!(input(&mut m, PeersInput::Scanned(at(&peer()))).is_empty());
    assert!(!m.peers().busy(), "nothing was sent");
    assert_eq!(m.peers().add_page_note(), None);
}

/// The camera refused: back to the add page with the line saying why --
/// type or paste instead, or Open settings when refused for good -- focus
/// on the field; back from Settings, focus on Scan a code; a refusal
/// with no scan open changes nothing (§5.5, §8).
#[test]
fn a_refused_camera_returns_to_the_field_with_its_line() {
    let me = peer();
    let mut m = opened(&me, &[], &[]);
    let _ = input(&mut m, PeersInput::OpenAdd);
    for (for_good, note) in [
        (false, AddNote::CameraDenied),
        (true, AddNote::CameraDeniedSettings),
    ] {
        let _ = input(&mut m, PeersInput::ScanPressed(ScanControl::Camera));
        assert!(m.peers().scan_open());
        let _ = input(&mut m, PeersInput::CameraDenied { for_good });
        assert!(!m.peers().scan_open(), "the viewfinder closed");
        assert_eq!(m.peers().add_page_note(), Some(&note));
        assert_eq!(focus(&m), Some(PeersFocus::Field { select: None }));
    }
    let _ = input(&mut m, PeersInput::SettingsReturned);
    assert_eq!(focus(&m), Some(PeersFocus::Scan(ScanControl::Camera)));
    // No scan open: nothing to end.
    let _ = input(&mut m, PeersInput::FieldChanged(String::new()));
    let before = m.peers().add_page_note().cloned();
    let _ = input(&mut m, PeersInput::CameraDenied { for_good: false });
    assert_eq!(m.peers().add_page_note().cloned(), before);
}

/// A code's text is an address list only when every line is a multiaddr:
/// what keeps the viewfinder open on any other code (§5.5).
#[test]
fn an_address_list_is_every_line_a_multiaddr() {
    use interweave_human_ui_model::is_address_list;
    assert!(is_address_list(&format!(
        "{}\n {} \n",
        at(&peer()),
        at(&peer())
    )));
    assert!(!is_address_list("https://example.org"));
    assert!(!is_address_list(&format!("{}\nhello", at(&peer()))));
    assert!(!is_address_list(" \n"));
}

/// A view outlives the models it draws and carries a request out when its
/// mark is above the last it carried out, so a model made after another
/// asks by marks above everything the one before asked
/// (`interweave_human_ui_slint`'s `peers_under_a_fresh_model_takes_focus_on_its_title`;
/// j378). Mutation: Peers' `ask_focus` counting per model from one.
#[test]
fn a_fresh_models_marks_are_above_the_model_before_its() {
    let me = peer();
    let mut before = opened(&me, &[], &[]);
    let _ = input(&mut before, PeersInput::Close);
    let _ = input(&mut before, PeersInput::Opened);
    let last = before.peers().focus().1;
    assert_ne!(last, 0, "control: the first model asked");

    let fresh = opened(&me, &[], &[]);
    assert!(
        fresh.peers().focus().1 > last,
        "the fresh model's first ask"
    );
    let never = UiModel::new();
    assert_eq!(never.peers().focus().1, 0, "a model that never asked");
}

/// A Remove's answer moves focus only from the removal's place (section
/// 5.2, section 8): Remove done, `RemoveFailed` and `RemoveSuperseded`
/// each ask no focus outright -- the person may have moved it while the
/// answer was awaited -- and say where focus goes from that row, which
/// the view carries out only while focus is still there: the next row,
/// else the previous, else Add an address; or the row's menu button.
/// Sent from the row's menu, the snackbar's action is not its place.
#[test]
fn a_removals_answer_asks_no_focus_and_names_its_target_from_the_row() {
    let (me, a, b, c) = (peer(), peer(), peer(), peer());
    let rows = [added(&a), added(&b), added(&c)];
    let failed = || Err(AddressChangeFailure::NotMade(AddressProblem::Unavailable));
    // Shown C, B, A: B's next row is A.
    let cases: [(
        &str,
        Result<AddressAnswer, AddressChangeFailure>,
        PeersFocus,
    ); 3] = [
        (
            "done",
            answer(AddressOutcome::Removed, &[added(&a), added(&c)]),
            PeersFocus::Row(at(&a)),
        ),
        ("failed", failed(), PeersFocus::RowMenu(at(&b))),
        (
            "superseded",
            superseded(None, Ok(list(&rows))),
            PeersFocus::RowMenu(at(&b)),
        ),
    ];
    for (what, reply, target) in cases {
        let mut m = opened(&me, &[], &rows);
        let before = (focus(&m), m.peers().focus().1, m.peers().read_back().1);
        assert_eq!(
            input(&mut m, PeersInput::Remove(at(&b))),
            vec![Intent::RemoveAddress(at(&b))],
            "{what}"
        );
        m.address_removed(&at(&b), reply);
        assert_eq!(
            (focus(&m), m.peers().focus().1),
            (before.0, before.1),
            "{what}: no focus asked"
        );
        let (back, mark) = m.peers().read_back();
        assert!(mark > before.2, "{what}: a new read back");
        assert_eq!(
            back,
            Some(RowReadBack {
                row: at(&b),
                focus: target,
                snack: false,
            }),
            "{what}"
        );
        assert!(!m.peers().focus_row_gone(), "{what}");
    }
}

/// A removal sent again by the snackbar's Try again: that Try again is
/// its place too (section 5.2, "the removal's place"), so its answer
/// says so, whatever it is.
#[test]
fn a_removal_sent_by_try_again_counts_the_snackbars_action_as_its_place() {
    let (me, a, b) = (peer(), peer(), peer());
    let failed = || Err(AddressChangeFailure::NotMade(AddressProblem::Unavailable));
    for done in [false, true] {
        let mut m = opened(&me, &[], &[added(&a), added(&b)]);
        let _ = input(&mut m, PeersInput::Remove(at(&b)));
        m.address_removed(&at(&b), failed());
        assert_eq!(
            input(&mut m, PeersInput::TryAgain),
            vec![Intent::RemoveAddress(at(&b))]
        );
        let reply = if done {
            answer(AddressOutcome::Removed, &[added(&a)])
        } else {
            failed()
        };
        m.address_removed(&at(&b), reply);
        let back = m.peers().read_back().0.expect("a read back");
        assert!(back.snack, "done {done}: Try again is its place");
        assert_eq!(back.row, at(&b), "done {done}");
    }
}

/// The same place on every other path that decides a removal sent again
/// by Try again (section 5.2): refused `superseded` with its row still
/// listed, left unknown by a lost answer and a failed read back, and,
/// once left unknown, Try again answered as writing nothing
/// (`still_unknown_again`). None asks focus outright; each says where
/// focus goes from the row or that Try again.
#[test]
fn a_removal_sent_by_try_again_keeps_the_snackbars_action_as_its_place_on_every_path() {
    let (me, a, b) = (peer(), peer(), peer());
    let rows = [added(&a), added(&b)];
    let failed = || Err(AddressChangeFailure::NotMade(AddressProblem::Unavailable));
    let lost = || {
        Err(AddressChangeFailure::Unconfirmed(
            AddressProblem::Unavailable,
        ))
    };
    // A removal from the row's menu not made, sent again by Try again.
    let retried = |m: &mut UiModel| {
        let _ = input(m, PeersInput::Remove(at(&b)));
        m.address_removed(&at(&b), failed());
        assert_eq!(
            input(m, PeersInput::TryAgain),
            vec![Intent::RemoveAddress(at(&b))]
        );
    };
    let marks = |m: &UiModel| (m.peers().focus().1, m.peers().read_back().1);
    let decided = |m: &UiModel, before: (u64, u64), focus: PeersFocus, what: &str| {
        assert_eq!(m.peers().focus().1, before.0, "{what}: no focus asked");
        let (back, mark) = m.peers().read_back();
        assert!(mark > before.1, "{what}: a new read back");
        assert_eq!(
            back,
            Some(RowReadBack {
                row: at(&b),
                focus,
                snack: true,
            }),
            "{what}"
        );
    };

    let mut m = opened(&me, &[], &rows);
    retried(&mut m);
    let before = marks(&m);
    m.address_removed(&at(&b), superseded(None, Ok(list(&rows))));
    assert_eq!(
        m.peers().snack().0,
        Some(&PeersSnack::RemoveSuperseded { address: at(&b) })
    );
    decided(
        &m,
        before,
        PeersFocus::RowMenu(at(&b)),
        "superseded, listed",
    );

    let mut m = opened(&me, &[], &rows);
    retried(&mut m);
    let before = marks(&m);
    m.address_removed(&at(&b), lost());
    assert_eq!(m.peers_turn(), Some(Intent::ReadAddresses));
    m.addresses_read(Err(AddressProblem::Unavailable));
    assert_eq!(
        m.peers().snack().0,
        Some(&PeersSnack::RemoveUnknown { address: at(&b) })
    );
    decided(&m, before, PeersFocus::SnackAction, "left unknown");

    let mut m = opened(&me, &[], &rows);
    removal_unknown(&mut m, &b);
    assert_eq!(
        input(&mut m, PeersInput::TryAgain),
        vec![Intent::RemoveAddress(at(&b))]
    );
    let before = marks(&m);
    m.address_removed(&at(&b), failed());
    assert_eq!(
        m.peers().snack().0,
        Some(&PeersSnack::RemoveUnknown { address: at(&b) })
    );
    decided(&m, before, PeersFocus::SnackAction, "unknown again");
}

/// One address change at a time (section 5.2): while a removal awaits
/// its answer, a Remove of that row or of another sends nothing, and
/// the first answer decides.
#[test]
fn a_remove_while_a_removal_is_awaited_sends_nothing() {
    let (me, a, b) = (peer(), peer(), peer());
    let mut m = opened(&me, &[], &[added(&a), added(&b)]);
    let _ = input(&mut m, PeersInput::Remove(at(&b)));
    assert!(m.peers().busy());
    assert!(
        input(&mut m, PeersInput::Remove(at(&b))).is_empty(),
        "again"
    );
    assert!(
        input(&mut m, PeersInput::Remove(at(&a))).is_empty(),
        "another"
    );
    m.address_removed(&at(&b), answer(AddressOutcome::Removed, &[added(&a)]));
    assert!(!m.peers().busy());
    assert_eq!(landed(&m), Some(PeersFocus::Row(at(&a))));
}

/// A Remove left unknown -- its answer lost, the read back failed --
/// goes to its snackbar's Try again by the rule of the removal's place
/// (section 5.2, section 8): no focus asked outright, the Try again
/// named as where focus goes from that row.
#[test]
fn a_removal_left_unknown_names_try_again_from_its_place() {
    let (me, a, b) = (peer(), peer(), peer());
    let mut m = opened(&me, &[], &[added(&a), added(&b)]);
    let before = (focus(&m), m.peers().focus().1);
    removal_unknown(&mut m, &b);
    assert_eq!((focus(&m), m.peers().focus().1), before, "no focus asked");
    assert_eq!(
        m.peers().read_back().0,
        Some(RowReadBack {
            row: at(&b),
            focus: PeersFocus::SnackAction,
            snack: false,
        })
    );
}

/// Another change awaiting its answer is a wait the add page says under
/// Add (§5.2, `AddWaitingOther`): a Remove, an Undo, the read back of a
/// lost answer, an add Back left out -- in both orders, the page opened
/// into the wait and the wait begun with the page open.
#[test]
fn another_change_awaited_is_the_add_pages_waiting_other() {
    let (me, a, x, t) = (peer(), peer(), peer(), peer());
    let rows = [added(&a), added(&x)];

    // A Remove held, the page opened into the wait.
    let mut m = opened(&me, &[], &rows);
    assert!(!m.peers().add_waiting_other(), "no page");
    let _ = input(&mut m, PeersInput::Remove(at(&a)));
    assert!(!m.peers().add_waiting_other(), "no page open");
    let _ = input(&mut m, PeersInput::OpenAdd);
    assert!(m.peers().add_waiting_other(), "page opened into a Remove");
    assert_eq!(
        m.peers().add_page_note(),
        None,
        "derived: no note slot kept"
    );
    assert!(!m.peers().add_waiting());
    m.address_removed(&at(&a), answer(AddressOutcome::Removed, &[added(&x)]));
    assert!(!m.peers().add_waiting_other(), "the wait ended");

    // An Undo pressed with the page open: the wait begins under it.
    let _ = input(&mut m, PeersInput::Close);
    let _ = input(&mut m, PeersInput::OpenAdd);
    assert!(!m.peers().add_waiting_other(), "nothing awaited");
    // The snackbar stays on screen with the page open (§5.2), so its Undo
    // is sent from under the page.
    assert_eq!(
        input(&mut m, PeersInput::Undo),
        vec![Intent::AddAddresses(vec![at(&a)])],
        "the Undo sent with the page open"
    );
    assert!(m.peers().add_waiting_other(), "an Undo out");
    assert_eq!(
        m.peers().add_page_note(),
        None,
        "derived: no note slot kept"
    );
    m.addresses_added(
        &[at(&a)],
        answer(
            AddressOutcome::Added {
                peer: Some(a.clone()),
            },
            &rows,
        ),
    );
    assert!(!m.peers().add_waiting_other(), "the Undo answered");

    // A lost answer to a Remove: its read back is the wait.
    let mut m = opened(&me, &[], &rows);
    let _ = input(&mut m, PeersInput::Remove(at(&a)));
    m.address_removed(
        &at(&a),
        Err(AddressChangeFailure::Unconfirmed(
            AddressProblem::Unavailable,
        )),
    );
    let _ = input(&mut m, PeersInput::OpenAdd);
    assert!(m.peers().add_waiting_other(), "its read back is owed");
    assert_eq!(
        m.peers().add_page_note(),
        None,
        "derived: no note slot kept"
    );
    assert_eq!(m.peers_turn(), Some(Intent::ReadAddresses));
    assert!(m.peers().add_waiting_other());
    m.addresses_read(Ok(list(&[added(&x)])));
    assert!(!m.peers().add_waiting_other(), "read back");

    // An add Back left out, a new page opened over it.
    let mut m = opened(&me, &[], &[]);
    let _ = input(&mut m, PeersInput::OpenAdd);
    let _ = input(&mut m, PeersInput::FieldChanged(at(&t)));
    let _ = input(&mut m, PeersInput::Add);
    assert!(!m.peers().add_waiting_other(), "the page's own add");
    assert!(m.peers().add_waiting());
    let _ = input(&mut m, PeersInput::Close);
    let _ = input(&mut m, PeersInput::OpenAdd);
    assert!(m.peers().add_waiting_other(), "another page's add left out");
    assert_eq!(
        m.peers().add_page_note(),
        None,
        "derived: no note slot kept"
    );
    assert!(!m.peers().add_waiting());
    m.addresses_added(
        &[at(&t)],
        Err(AddressChangeFailure::NotMade(AddressProblem::Unavailable)),
    );
    assert!(!m.peers().add_waiting_other());
}

/// The page's own add, and that add's read back once its answer was lost,
/// are `add_waiting` and never `add_waiting_other`; nor is step two.
#[test]
fn the_pages_own_add_and_its_read_back_are_not_another_changes_wait() {
    let (me, t) = (peer(), peer());
    let mut m = opened(&me, &[], &[]);
    let _ = input(&mut m, PeersInput::OpenAdd);
    let _ = input(&mut m, PeersInput::FieldChanged(at(&t)));
    let _ = input(&mut m, PeersInput::Add);
    assert!(m.peers().add_waiting() && !m.peers().add_waiting_other());
    m.addresses_added(
        &[at(&t)],
        Err(AddressChangeFailure::Unconfirmed(
            AddressProblem::Unavailable,
        )),
    );
    assert!(m.peers().busy(), "its read back is owed");
    assert!(!m.peers().add_waiting_other(), "the page's own read back");
    assert!(m.peers().add_waiting(), "one wait through the read back");
    assert_eq!(m.peers_turn(), Some(Intent::ReadAddresses));
    assert!(!m.peers().add_waiting_other(), "its read going");
    assert!(m.peers().add_waiting(), "still the page's wait");

    // Step two: the add answered added, a block for the peer.
    let mut m = opened(&me, &[], &[]);
    let _ = input(&mut m, PeersInput::OpenAdd);
    let _ = input(&mut m, PeersInput::FieldChanged(at(&t)));
    let _ = input(&mut m, PeersInput::Add);
    m.addresses_added(
        &[at(&t)],
        answer(
            AddressOutcome::Added {
                peer: Some(t.clone()),
            },
            &[added(&t)],
        ),
    );
    assert!(!m.peers().step_one_shown(), "step two");
    assert!(!m.peers().add_waiting_other(), "no Add on step two");
}

/// A row's Trust opens the trust step alone, with no Add to wait.
#[test]
fn a_row_trust_page_has_no_other_change_wait() {
    let (me, a, b) = (peer(), peer(), peer());
    let mut m = opened(&me, &[], &[added(&a), added(&b)]);
    let _ = input(&mut m, PeersInput::Remove(at(&a)));
    assert!(m.peers().busy());
    let _ = input(&mut m, PeersInput::TrustRow(at(&b)));
    assert!(m.peers().add_open(), "the trust step is open");
    assert!(!m.peers().step_one_shown());
    assert!(!m.peers().add_waiting_other());
}

/// While another change awaits its answer the camera keeps looking and
/// takes no code; read after the wait ends, a code is taken as ever. An
/// image is read once, so its scan ends with no note and no add, focus
/// back on its control (§5.2).
#[test]
fn a_code_read_while_another_change_awaits_is_not_taken() {
    let (me, a, x) = (peer(), peer(), peer());
    let rows = [added(&a), added(&x)];
    let code = vec![at(&peer())];

    let mut m = opened(&me, &[], &rows);
    let _ = input(&mut m, PeersInput::OpenAdd);
    let _ = input(&mut m, PeersInput::ScanPressed(ScanControl::Camera));
    assert!(m.peers().scan_open());
    let _ = input(&mut m, PeersInput::Remove(at(&a)));
    assert!(m.peers().busy());
    assert_eq!(
        m.scanned(&code.join("\n")),
        (ScanVerdict::NotAddress, None),
        "no Intent while the wait lasts"
    );
    assert!(m.peers().scan_open(), "the viewfinder stays open");
    m.address_removed(&at(&a), answer(AddressOutcome::Removed, &[added(&x)]));
    assert!(m.peers().scan_open(), "the wait's end closes nothing");
    assert_eq!(
        m.scanned(&code.join("\n")),
        (ScanVerdict::Taken, Some(Intent::AddAddresses(code.clone()))),
        "taken after the wait"
    );

    for control in [ScanControl::OpenImage, ScanControl::PasteImage] {
        let mut m = opened(&me, &[], &rows);
        let _ = input(&mut m, PeersInput::OpenAdd);
        let _ = input(&mut m, PeersInput::ScanPressed(control));
        assert!(m.peers().scan_open());
        let _ = input(&mut m, PeersInput::Remove(at(&a)));
        assert_eq!(m.scanned(&code.join("\n")), (ScanVerdict::Taken, None));
        assert!(!m.peers().scan_open(), "an image is read once");
        assert_eq!(m.peers().add_page_note(), None, "no note");
        assert_eq!(focus(&m), Some(PeersFocus::Scan(control)));
        assert!(m.peers().add_waiting_other());
    }
}

/// Only a code holding an address list goes untaken during another
/// change's wait: an image of some other code, one with no code and an
/// unreadable one each end the scan with their usual line (§5.5), as at
/// any other time.
#[test]
fn a_non_address_image_shows_its_usual_line_during_another_changes_wait() {
    let (me, a) = (peer(), peer());
    for (control, note) in [
        (ScanControl::OpenImage, AddNote::NotAddress),
        (ScanControl::PasteImage, AddNote::NotAddress),
    ] {
        let mut m = opened(&me, &[], &[added(&a), added(&peer())]);
        let _ = input(&mut m, PeersInput::OpenAdd);
        let _ = input(&mut m, PeersInput::ScanPressed(control));
        let _ = input(&mut m, PeersInput::Remove(at(&a)));
        assert!(m.peers().add_waiting_other());
        assert_eq!(
            m.scanned("https://example.org"),
            (ScanVerdict::NotAddress, None)
        );
        assert!(!m.peers().scan_open(), "an image is read once");
        assert_eq!(m.peers().add_page_note(), Some(&note));
    }
    for (read, note) in [
        (PeersInput::ImageNoCode, AddNote::ImageNoCode),
        (PeersInput::ImageUnreadable, AddNote::ImageUnreadable),
    ] {
        let mut m = opened(&me, &[], &[added(&a), added(&peer())]);
        let _ = input(&mut m, PeersInput::OpenAdd);
        let _ = input(&mut m, PeersInput::ScanPressed(ScanControl::OpenImage));
        let _ = input(&mut m, PeersInput::Remove(at(&a)));
        let _ = input(&mut m, read);
        assert_eq!(m.peers().add_page_note(), Some(&note));
    }
}

/// The wait that ends an image's scan with no note is another change's,
/// not the page's own add: an image decoded after Add was pressed is
/// taken as before that rule, its scan closed with no focus asked for the
/// scan control (§5.2 holds under "another" only).
#[test]
fn an_image_decoded_under_the_pages_own_add_asks_no_scan_focus() {
    let (me, a) = (peer(), peer());
    let mut m = opened(&me, &[], &[added(&peer())]);
    let _ = input(&mut m, PeersInput::OpenAdd);
    let _ = input(&mut m, PeersInput::ScanPressed(ScanControl::OpenImage));
    let _ = input(&mut m, PeersInput::FieldChanged(at(&a)));
    let sent = input(&mut m, PeersInput::Add);
    assert_eq!(sent, vec![Intent::AddAddresses(vec![at(&a)])]);
    assert!(m.peers().busy());
    assert!(!m.peers().add_waiting_other(), "its own add");
    let before = focus(&m);
    assert_eq!(
        m.scanned(&at(&peer())),
        (ScanVerdict::Taken, None),
        "adds nothing under the add in flight"
    );
    assert!(!m.peers().scan_open());
    assert_ne!(focus(&m), Some(PeersFocus::Scan(ScanControl::OpenImage)));
    assert_eq!(focus(&m), before, "no focus asked");
    assert_eq!(m.peers().add_page_note(), None);
}
