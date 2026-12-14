#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Copyright 2026 Andrea Benetton
# tools/checks/scan_semantic_collisions.sh
#
# >>> help
# Detect SEMANTIC collisions between parallel contributions that a
# textually-clean git merge cannot flag.
#
# Sessions coordinate only through `origin` (the pr-lifecycle skill's concurrent-
# session rules) and allocate sequence numbers independently, so two branches
# can each mint the same ADR number in DIFFERENT files, or write the
# byte-identical heading into the same file, and merge with zero
# conflicts — the merged tree is broken while git reports success.
#
# Checks, over the merged tree:
#   1. ADR file numbers under architecture/adr/ are unique. Two files
#      claiming `0049-` make every "ADR-0049" cross-reference ambiguous
#      and the supersession chain unreadable.
#   2. No ADR contains two identical amendment headings. Amendments are
#      cited by heading; byte-identical headings from parallel sessions
#      must be disambiguated, or every reference to one of them points
#      at both.
#
# On a hit, the fix is to RENUMBER YOUR OWN (newer) entry past the one
# that reached origin first — never to delete or renumber work that
# already landed.
#
# Run it after folding origin/main into your branch and before pushing;
# that is the moment the collision exists and the moment it is cheapest
# to fix.
#
# The scan lives in agent-fabric, the control plane checked out beside
# this working copy: tools/fabric/github/semantic_collisions.py, the same for every
# project, run with InterWeave's rules
# (projects/interweave/integration/gh/collisions.json in the operator repository,
# blueteam-fabric, beside it; tools/gh/fabric-root.sh says where else),
# which this file names. InterWeave's own copy lived here until then; its
# suite, test_scan_semantic_collisions.sh, was the port's oracle. This file prints this
# help itself, and otherwise only locates the scan, names this working
# copy as --root (an explicit --root after it wins), and hands over. It
# refuses with exit 2 when agent-fabric is not beside this working copy,
# or InterWeave's rules are in neither place — nothing falls back to a
# stale copy.
#
# Options:
#   --root <dir>   scan this repository instead of the one containing
#                  this script
#   -h, --help     this text
#
# Exit codes:
#   0  no collisions
#   1  one or more collisions found
#   2  invocation problem (expected directories missing; or no agent-fabric, or no rules)
# <<< help

set -uo pipefail
for a in "$@"; do
    case "$a" in -h|--help) sed -n '/^# >>> help$/,/^# <<< help$/p' "$0" | sed -e '1d' -e '$d' -e 's/^# \{0,1\}//'; exit 0 ;; esac
done
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=tools/gh/fabric-root.sh
. "$here/../gh/fabric-root.sh"
fabric="$(interweave_fabric_root "$here")"
target="$fabric/tools/fabric/github/semantic_collisions.py"
[[ -f "$target" ]] || {
    echo "scan_semantic_collisions: agent-fabric not found at $fabric (expected beside this working copy, as projects/agent-fabric, carrying tools/fabric/github/semantic_collisions.py); set AGENT_FABRIC_ROOT or update it. See AGENTS.md §9, agent-fabric beside the checkout." >&2
    exit 2
}
# The rules are named rather than found from the working copy's remote: a
# test's sandbox has none the fabric knows. An explicit AGENT_FABRIC_COLLISIONS_CONFIG wins.
if [[ -z "${AGENT_FABRIC_COLLISIONS_CONFIG:-}" ]]; then
    rules="$(interweave_project_rules "$fabric" collisions.json)" || {
        echo "scan_semantic_collisions: InterWeave's collisions.json not found at $rules (the operator repository, blueteam-fabric, beside agent-fabric) nor in agent-fabric at $fabric; set AGENT_FABRIC_OPERATOR or AGENT_FABRIC_COLLISIONS_CONFIG, or update the clone. See AGENTS.md §9, agent-fabric beside the checkout." >&2
        exit 2
    }
    export AGENT_FABRIC_COLLISIONS_CONFIG="$rules"
fi
py="$(interweave_fabric_python scan_semantic_collisions)" || exit 127
exec "$py" "$target" --root "$(cd -- "$here/../.." && pwd)" "$@"
