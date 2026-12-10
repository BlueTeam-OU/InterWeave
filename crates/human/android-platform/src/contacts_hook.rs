// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The debug build's contacts seed (`DebugHooks.seedContacts` and
//! `forgetContacts`, apps/human-android's jni.rs): contacts holding one
//! route or several written into the store at the next start's open, and
//! contacts deleted by name at another, so a device case can reach Remove
//! from this contact and Move (identities section 10, acceptance 18 and
//! 19) on a phone whose store is under the Keystore and to which no peer
//! sends a card. The shape is the desktop suite's (desktop-e2e
//! `moving.rs`'s `seed`): the first route accepted as the contact, each
//! further route accepted under a carrier contact and moved into it with
//! the carrier deleted.
//!
//! DEBUG BUILDS ONLY: this module is compiled under `dev-stand-ins`, so
//! the release library carries neither the seed nor its lines -- the
//! release build's `verifyReleaseNative` (apps/human-android's
//! `build.gradle.kts`) fails on a library holding `contacts hook: `.

use interweave_human_store::{AcceptedCard, HumanStore, RouteMoved, StoreError};
use interweave_transport_api::{EndpointId, TransportIdentity};

/// What the next start's store open does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Armed {
    /// Write these contacts.
    Seed(Vec<SeedContact>),
    /// Delete every contact whose name is one of these, a name ending
    /// in `*` standing for every name it begins.
    Forget(Vec<String>),
}

/// What is armed, and where its line is said.
pub type ArmedSay = (Armed, fn(&str));

/// A contact to write: its name and its routes' `PeerId`s, in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeedContact {
    /// The contact's name.
    pub name: String,
    /// One `PeerId` per route, at least one.
    pub peers: Vec<TransportIdentity>,
}

/// The carrier a further route of `seed` is accepted under before its
/// Move: named after the seed, so a carrier a refused or failed Move
/// left behind begins with the seed's name, and the forget of that name's
/// start that clears the seed clears it too
/// (`a_carrier_begins_with_its_seeds_name`).
fn carrier_name(seed: &SeedContact) -> String {
    format!("{} carrier", seed.name)
}

/// `Ada=<peer>,<peer>;Cee=<peer>`: each contact's name, `=`, and its
/// routes' `PeerId`s separated by `,`; contacts separated by `;`. A name
/// that is empty, a contact with no route, or a text that is no `PeerId`
/// refuses the whole text.
///
/// # Errors
/// What is wrong with the text, naming no part of it.
pub fn parse_seed(text: &str) -> Result<Vec<SeedContact>, &'static str> {
    let mut seeds = Vec::new();
    for part in text.split(';').filter(|p| !p.trim().is_empty()) {
        let (name, peers) = part.split_once('=').ok_or("a contact with no `=`")?;
        let name = name.trim();
        if name.is_empty() {
            return Err("a contact with no name");
        }
        let peers = peers
            .split(',')
            .map(str::trim)
            .filter(|p| !p.is_empty())
            .map(|p| TransportIdentity::parse(p).map_err(|_| "a route that is no PeerId"))
            .collect::<Result<Vec<_>, _>>()?;
        if peers.is_empty() {
            return Err("a contact with no route");
        }
        seeds.push(SeedContact {
            name: name.to_owned(),
            peers,
        });
    }
    if seeds.is_empty() {
        return Err("no contact");
    }
    Ok(seeds)
}

/// `Ada;Cee`: the names to forget, separated by `;`; `0000ada*` every
/// name beginning `0000ada`, so a case clears what a failed run of it
/// left behind under names it cannot know.
///
/// # Errors
/// A text naming no contact, or a `*` with nothing before it, which
/// would forget the person's own contacts too.
pub fn parse_forget(text: &str) -> Result<Vec<String>, &'static str> {
    let names: Vec<String> = text
        .split(';')
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .map(str::to_owned)
        .collect();
    if names.is_empty() {
        return Err("no contact");
    }
    if names.iter().any(|n| n.starts_with('*')) {
        return Err("a bare *");
    }
    Ok(names)
}

/// The line said for [`apply`]'s outcome: its own line, or for a
/// storage error a fixed one -- an error's text may carry what it
/// refused, so none of it is said
/// (`a_store_that_refuses_writes_answers_the_seed_with_its_error`).
#[must_use]
pub fn said(outcome: &Result<String, StoreError>) -> String {
    match outcome {
        Ok(line) => line.clone(),
        Err(_) => "contacts hook: the store refused it".to_owned(),
    }
}

/// Whether `name` is one `names` forgets: equal to one, or beginning
/// with one's part before its closing `*`.
fn forgets(names: &[String], name: &str) -> bool {
    names.iter().any(|n| match n.strip_suffix('*') {
        Some(prefix) => name.starts_with(prefix),
        None => n == name,
    })
}

/// `armed` applied to `store`, every route's endpoint being `endpoint`:
/// the line a device case waits for, a count or a fixed text with no
/// name or `PeerId` in it -- android-platform's
/// `the_contacts_hook_seeds_routes_at_the_next_open_and_forgets_them_by_name`
/// holds the seed's and the forget's lines exactly; a Move the store
/// refused is the fixed `contacts hook: a route's move refused`.
///
/// # Errors
/// A storage error, what was written before it staying; [`said`] gives
/// its line (`a_store_that_refuses_writes_answers_the_seed_with_its_error`).
pub fn apply(
    store: &mut HumanStore,
    endpoint: &EndpointId,
    armed: &Armed,
    at_ms: u64,
) -> Result<String, StoreError> {
    match armed {
        Armed::Seed(seeds) => {
            let mut key = 0u8;
            let mut accept = |store: &mut HumanStore,
                              peer: &TransportIdentity,
                              name: &str|
             -> Result<String, StoreError> {
                key = key.wrapping_add(1);
                Ok(store
                    .accept_card(
                        &AcceptedCard {
                            peer,
                            endpoint,
                            name,
                            surname: None,
                            identity_key: [key; 32],
                            photo: None,
                        },
                        at_ms,
                    )?
                    .contact_id)
            };
            for seed in seeds {
                let Some((first, rest)) = seed.peers.split_first() else {
                    continue;
                };
                let id = accept(store, first, &seed.name)?;
                let carrier_name = carrier_name(seed);
                for peer in rest {
                    let carrier = accept(store, peer, &carrier_name)?;
                    match store.move_route(&carrier, peer, endpoint, &id, Some(true))? {
                        RouteMoved::Moved(_) => {}
                        _ => return Ok("contacts hook: a route's move refused".to_owned()),
                    }
                }
            }
            Ok(format!("contacts hook: {} contacts seeded", seeds.len()))
        }
        Armed::Forget(names) => {
            let mut forgotten = 0usize;
            for contact in store.contacts()? {
                if forgets(names, &contact.display_name)
                    && store.delete_contact(&contact.contact_id)?
                {
                    forgotten += 1;
                }
            }
            Ok(format!("contacts hook: {forgotten} contacts forgotten"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn peer() -> String {
        interweave_profile_identity::ProfileIdentity::generate()
            .transport_identity()
            .expect("a peer id")
            .as_str()
            .to_owned()
    }

    #[test]
    fn a_seed_text_names_each_contact_and_its_routes_in_order() {
        let (a, b, c) = (peer(), peer(), peer());
        let seeds = parse_seed(&format!("Ada={a},{b};Cee={c}")).expect("parsed");
        assert_eq!(seeds.len(), 2);
        assert_eq!(seeds[0].name, "Ada");
        let ada: Vec<&str> = seeds[0]
            .peers
            .iter()
            .map(TransportIdentity::as_str)
            .collect();
        assert_eq!(ada, [a.as_str(), b.as_str()]);
        assert_eq!(seeds[1].name, "Cee");
        assert_eq!(seeds[1].peers[0].as_str(), c);
    }

    #[test]
    fn a_seed_text_with_a_bad_part_arms_nothing() {
        let a = peer();
        for bad in [
            "",
            "Ada",
            &format!("={a}"),
            "Ada=",
            "Ada=not-a-peer",
            &format!("Ada={a};Cee=nope"),
        ] {
            assert!(parse_seed(bad).is_err(), "{bad:?} refused");
        }
    }

    #[test]
    fn a_forget_text_names_its_contacts() {
        assert_eq!(parse_forget("Ada; Cee;").expect("parsed"), ["Ada", "Cee"]);
        assert!(parse_forget(" ; ").is_err());
        assert!(parse_forget("Ada;*").is_err(), "a bare * forgets everyone");
        assert!(parse_forget("*ada").is_err());
    }

    #[test]
    fn a_store_that_refuses_writes_answers_the_seed_with_its_error() {
        // The store judges its path up to `/`: an owner-only directory.
        let dir = tempfile::Builder::new()
            .permissions(std::os::unix::fs::PermissionsExt::from_mode(0o700))
            .tempdir()
            .expect("tempdir");
        let endpoint = interweave_test_support::endpoint_keys::endpoint_id("human");
        let mut store = HumanStore::open(
            &dir.path().join("store.sqlite"),
            &endpoint,
            interweave_human_store::StoreOptions::default(),
        )
        .expect("a store");
        store.refuse_writes().expect("writes refused");
        let seeds = parse_seed(&format!("Ada={}", peer())).expect("parsed");
        let outcome = apply(&mut store, &endpoint, &Armed::Seed(seeds), 1);
        assert!(outcome.is_err());
        assert_eq!(said(&outcome), "contacts hook: the store refused it");
        assert!(
            store.contacts().expect("read").is_empty(),
            "nothing written"
        );
    }

    #[test]
    fn a_carrier_begins_with_its_seeds_name() {
        let seeds = parse_seed(&format!("0000ada7={},{}", peer(), peer())).expect("parsed");
        let forget = parse_forget("0000ada*").expect("parsed");
        assert!(forgets(&forget, &carrier_name(&seeds[0])));
    }

    #[test]
    fn a_name_ending_in_a_star_forgets_every_name_it_begins() {
        let names = parse_forget("0000ada*;Cee").expect("parsed");
        assert!(forgets(&names, "0000ada12"));
        assert!(forgets(&names, "0000ada"));
        assert!(forgets(&names, "Cee"));
        assert!(!forgets(&names, "Ceed"), "no star, the whole name");
        assert!(!forgets(&names, "000ada1"));
        assert!(!forgets(&names, "Ada"));
    }
}
