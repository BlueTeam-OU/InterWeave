// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! Provider health, derived from the routing view and the server
//! reachability evidence (§14).

use interweave_discovery_api::ProviderHealth;
use interweave_kademlia_control_api::{KademliaMode, RoutingView};
use interweave_transport_api::{ConnectivitySummary, DirectInboundState};

/// Whether this profile holds one of §14's two STRONG server-reachability
/// classes, read from the backend-neutral connectivity summary.
///
/// The one place "strong" is decided: `autonat_verified_direct` is
/// `direct_inbound == verified_public`, `active_relay_reservation` is at
/// least one active reservation. `unknown` and `not_verified` are no
/// evidence, and relayed peer paths, punches in flight or a reservation
/// target are not a reservation held (`weak_or_absent_evidence_is_not_strong`).
/// §14's weak classes (`declared_external`, `peer_observed`) are not
/// members of the summary, so they have no way in here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum ServerReachability {
    /// No strong class: `server_reachability_unverified`. What a
    /// provider holds before any summary is given.
    #[default]
    Unverified,
    /// At least one strong class holds.
    Strong,
}

impl ServerReachability {
    pub(crate) const fn from_summary(summary: &ConnectivitySummary) -> Self {
        if matches!(summary.direct_inbound, DirectInboundState::VerifiedPublic)
            || summary.active_relay_reservations >= 1
        {
            Self::Strong
        } else {
            Self::Unverified
        }
    }
}

/// The provider's health right now.
///
/// The population logic is [`RoutingView::health`] — consumed, not
/// reimplemented, with the trust-capped population arithmetic of
/// [`RoutingView::effective_target`] behind it. What this adds is the
/// lifecycle guard and §14's server-mode condition: a server-mode
/// provider is `Healthy` only while it holds a strong reachability class
/// ([`ServerReachability`]); without one it reports at most `Degraded` —
/// the `server_reachability_unverified` state — however good its routing
/// population looks (`server_mode_is_healthy_only_with_strong_evidence`).
/// The evidence removes that degradation and no other: it does not lift
/// a worse state (`strong_evidence_does_not_lift_a_worse_state`), and a
/// client's health does not read it
/// (`client_mode_ignores_reachability_evidence`).
#[expect(
    clippy::fn_params_excessive_bools,
    reason = "four independent provider facts; a struct of them would be a wrapper for one call"
)]
pub(crate) fn provider_health(
    started: bool,
    stopped: bool,
    mode: KademliaMode,
    reachability: ServerReachability,
    view: &RoutingView,
    recent_queries_succeeded: bool,
    saturation_valid: bool,
) -> ProviderHealth {
    if !started || stopped {
        return ProviderHealth::Unavailable;
    }
    if !view.can_become_healthy() {
        // No remote trusted peer means nobody to route with, whatever
        // the round count says; the clamp below cannot change that.
        return ProviderHealth::Unavailable;
    }
    // §9.3 makes saturation conditional on more than the round count:
    // the caller says whether its extra conjuncts hold. When they do
    // not, health is computed as if no rounds had accrued, so a view
    // that LOOKS saturated cannot rest while a targetable peer waits
    // outside the routing set. The backoff interval deliberately keeps
    // the real round count — pacing and health answer different
    // questions.
    let effective = if saturation_valid {
        *view
    } else {
        RoutingView {
            no_progress_rounds: 0,
            ..*view
        }
    };
    let population = effective.health(recent_queries_succeeded);
    if mode == KademliaMode::Server
        && reachability == ServerReachability::Unverified
        && population == ProviderHealth::Healthy
    {
        ProviderHealth::Degraded
    } else {
        population
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: ServerReachability = ServerReachability::Unverified;

    #[test]
    fn invalid_saturation_does_not_rest() {
        let v = RoutingView {
            routing_peers: 1,
            target_routing_peers: 64,
            max_routing_peers: 256,
            remote_trusted_population: 3,
            no_progress_rounds: 5,
        };
        assert_eq!(
            provider_health(true, false, KademliaMode::Client, NONE, &v, true, true),
            ProviderHealth::Healthy,
            "with the conjuncts held, five quiet rounds are a resting state"
        );
        assert_eq!(
            provider_health(true, false, KademliaMode::Client, NONE, &v, true, false),
            ProviderHealth::Degraded,
            "with a conjunct failed, the same view is still warming"
        );
    }

    fn satisfied_view() -> RoutingView {
        RoutingView {
            routing_peers: 2,
            target_routing_peers: 64,
            max_routing_peers: 256,
            remote_trusted_population: 2,
            no_progress_rounds: 0,
        }
    }

    #[test]
    fn lifecycle_gates_health() {
        let v = satisfied_view();
        assert_eq!(
            provider_health(false, false, KademliaMode::Client, NONE, &v, true, true),
            ProviderHealth::Unavailable,
            "not started is not operating"
        );
        assert_eq!(
            provider_health(true, true, KademliaMode::Client, NONE, &v, true, true),
            ProviderHealth::Unavailable,
            "stopped is not operating"
        );
    }

    fn summary(direct_inbound: DirectInboundState, reservations: u16) -> ConnectivitySummary {
        ConnectivitySummary {
            direct_inbound,
            relay_inbound: interweave_transport_api::PathReadiness::Unavailable,
            active_relay_reservations: reservations,
            target_relay_reservations: 2,
            // Relayed peer paths and punches in flight say nothing of
            // this profile's own reachability: set, to show they do not
            // count.
            active_relayed_peer_paths: 3,
            hole_punch_inflight: 1,
            preferred_path_policy: interweave_transport_api::PreferredPathPolicy::DirectFirst,
            updated_at: 0,
        }
    }

    fn strong_direct() -> ServerReachability {
        ServerReachability::from_summary(&summary(DirectInboundState::VerifiedPublic, 0))
    }

    fn strong_relay() -> ServerReachability {
        ServerReachability::from_summary(&summary(DirectInboundState::NotVerified, 1))
    }

    #[test]
    fn each_strong_class_alone_is_strong() {
        assert_eq!(
            strong_direct(),
            ServerReachability::Strong,
            "verified public"
        );
        assert_eq!(
            strong_relay(),
            ServerReachability::Strong,
            "one reservation"
        );
        assert_eq!(
            ServerReachability::from_summary(&summary(DirectInboundState::Unknown, 2)),
            ServerReachability::Strong,
            "reservations count while AutoNAT has not concluded"
        );
    }

    #[test]
    fn weak_or_absent_evidence_is_not_strong() {
        for direct in [DirectInboundState::Unknown, DirectInboundState::NotVerified] {
            assert_eq!(
                ServerReachability::from_summary(&summary(direct, 0)),
                ServerReachability::Unverified,
                "{direct:?} with no reservation is no strong class, \
                 relayed peer paths and a reservation target notwithstanding"
            );
        }
        assert_eq!(
            ServerReachability::default(),
            ServerReachability::Unverified,
            "before any summary there is no evidence"
        );
    }

    #[test]
    fn server_mode_is_healthy_only_with_strong_evidence() {
        let v = satisfied_view();
        assert_eq!(
            provider_health(true, false, KademliaMode::Server, NONE, &v, true, true),
            ProviderHealth::Degraded,
            "server mode without strong reachability evidence is degraded (§14)"
        );
        for (class, strong) in [("direct", strong_direct()), ("relay", strong_relay())] {
            assert_eq!(
                provider_health(true, false, KademliaMode::Server, strong, &v, true, true),
                ProviderHealth::Healthy,
                "server mode with the {class} strong class and a satisfied view is healthy"
            );
        }
        for direct in [DirectInboundState::Unknown, DirectInboundState::NotVerified] {
            let weak = ServerReachability::from_summary(&summary(direct, 0));
            assert_eq!(
                provider_health(true, false, KademliaMode::Server, weak, &v, true, true),
                ProviderHealth::Degraded,
                "a {direct:?} summary with zero reservations leaves a server degraded"
            );
        }
    }

    #[test]
    fn strong_evidence_does_not_lift_a_worse_state() {
        let unavailable = RoutingView {
            remote_trusted_population: 0,
            ..satisfied_view()
        };
        let warming = RoutingView {
            routing_peers: 1,
            ..satisfied_view()
        };
        let v = satisfied_view();
        for strong in [strong_direct(), strong_relay()] {
            assert_eq!(
                provider_health(
                    true,
                    false,
                    KademliaMode::Server,
                    strong,
                    &unavailable,
                    true,
                    true
                ),
                ProviderHealth::Unavailable,
                "a server that cannot become healthy is unavailable, evidence or not"
            );
            assert_eq!(
                provider_health(
                    true,
                    false,
                    KademliaMode::Server,
                    strong,
                    &warming,
                    true,
                    true
                ),
                ProviderHealth::Degraded,
                "a server still warming toward its target stays degraded with evidence"
            );
            assert_eq!(
                provider_health(true, false, KademliaMode::Server, strong, &v, false, true),
                ProviderHealth::Degraded,
                "a server with no recent query success stays degraded with evidence"
            );
            assert_eq!(
                provider_health(true, true, KademliaMode::Server, strong, &v, true, true),
                ProviderHealth::Unavailable,
                "a stopped server is unavailable with evidence"
            );
        }
    }

    #[test]
    fn client_mode_ignores_reachability_evidence() {
        let warming = RoutingView {
            routing_peers: 1,
            ..satisfied_view()
        };
        for view in [satisfied_view(), warming] {
            let without =
                provider_health(true, false, KademliaMode::Client, NONE, &view, true, true);
            for strong in [strong_direct(), strong_relay()] {
                assert_eq!(
                    provider_health(true, false, KademliaMode::Client, strong, &view, true, true),
                    without,
                    "a client's health is the same with or without evidence"
                );
            }
        }
        assert_eq!(
            provider_health(
                true,
                false,
                KademliaMode::Client,
                NONE,
                &satisfied_view(),
                true,
                true
            ),
            ProviderHealth::Healthy,
            "the control: a client with a satisfied view and no evidence is healthy"
        );
    }
}
