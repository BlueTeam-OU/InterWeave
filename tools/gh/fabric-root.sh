#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Copyright 2026 Andrea Benetton
# tools/gh/fabric-root.sh
#
# Where agent-fabric, the control plane, is checked out for a script in
# this working copy, and where InterWeave's rules for its tools are.
# Sourced by the tools/ scripts that hand over to it; defines
# interweave_fabric_root, interweave_project_rules and
# interweave_fabric_python.
#
#   . "$here/fabric-root.sh"; fabric="$(interweave_fabric_root "$here")"
#
# AGENT_FABRIC_ROOT wins (every fabric launch exports it). Otherwise it is
# ../agent-fabric beside the CLONE, not beside the working tree: a git
# worktree (a subagent's under .claude/worktrees/, or one added by hand)
# shares the clone's .git, and agent-fabric sits beside the clone. Read
# from the worktree's own top level, every hand-over looked for
# .claude/worktrees/agent-fabric and exited 2. Outside a repository, the
# directory two above the script stands for the top level, as before.

interweave_fabric_root() {  # interweave_fabric_root <a directory inside the working copy>
    if [[ -n "${AGENT_FABRIC_ROOT:-}" ]]; then printf '%s' "$AGENT_FABRIC_ROOT"; return; fi
    local common main
    common="$(git -C "$1" rev-parse --path-format=absolute --git-common-dir 2>/dev/null || true)"
    if [[ "$common" == */.git ]]; then
        main="${common%/.git}"
    else
        main="$(git -C "$1" rev-parse --show-toplevel 2>/dev/null || { cd "$1/../.." && pwd; })"
    fi
    printf '%s' "$main/../agent-fabric"
}

interweave_project_rules() {  # interweave_project_rules <fabric root> <file in projects/interweave/integration/gh/>
    # InterWeave's rules for a fabric tool (guards.json, collisions.json)
    # are the operator's data, in blueteam-fabric beside the fabric
    # (agent-fabric ADR-045; roots.operator_beside there), or where
    # AGENT_FABRIC_OPERATOR points. A fabric checkout from before that move
    # carries them itself, behind a projects/ symlink into its operator/
    # tree: the commit CI pinned in .agent-fabric/fabric-ref was one, and
    # it had no blueteam-fabric beside it. Looking only in the fabric, every
    # local run exited 2 "agent-fabric not found" with the fabric right
    # there. CI no longer reaches this lookup: it reads both files from the
    # operator at .agent-fabric/operator-ref and names them in
    # AGENT_FABRIC_GUARDS_CONFIG and AGENT_FABRIC_COLLISIONS_CONFIG, which
    # the forwarders take before calling it (ci.yml, agent-fabric ADR-011
    # §5 rule 9).
    #
    # The fabric's own copy is read only in the pre-move layout: no
    # AGENT_FABRIC_OPERATOR and no blueteam-fabric directory beside the
    # fabric. Nothing in CI reaches it any more; what still does is a
    # local fabric checkout older than the move with no operator beside
    # it. An operator that is there, named or found, is the authority:
    # a file it lacks is a failure, never a fallback to the pre-move copy
    # (as agent-fabric's roots.py: a missing root is not a fallback to
    # another tree). Prints the path found; else, returning 1, where it
    # looked, for the caller's message.
    local rel="projects/interweave/integration/gh/$2"
    if [[ -n "${AGENT_FABRIC_OPERATOR:-}" ]]; then
        if [[ -f "$AGENT_FABRIC_OPERATOR/$rel" ]]; then printf '%s' "$AGENT_FABRIC_OPERATOR/$rel"; return 0; fi
        printf '%s (AGENT_FABRIC_OPERATOR)' "$AGENT_FABRIC_OPERATOR/$rel"; return 1
    fi
    local op; op="$(dirname -- "$1")/blueteam-fabric"
    if [[ -d "$op" ]]; then
        if [[ -f "$op/$rel" ]]; then printf '%s' "$op/$rel"; return 0; fi
        printf '%s (blueteam-fabric beside agent-fabric)' "$op/$rel"; return 1
    fi
    if [[ -f "$1/$rel" ]]; then printf '%s' "$1/$rel"; return 0; fi
    printf '%s (agent-fabric'"'"'s own; no blueteam-fabric at %s)' "$1/$rel" "$op"; return 1
}

interweave_fabric_python() {  # interweave_fabric_python <caller's name, for the message>
    # The fleet's pinned Python (agent-fabric runtime/python.json, one per
    # host), which the fabric's tools/fabric/github modules run on; the
    # hand-overs call agent-fabric's commands (bin/fabric-pr <verb>, or a
    # module here), never its runtime/github/*.sh shims, which are being
    # removed. AGENT_FABRIC_PYTHON points elsewhere for a test or a host
    # without it. Missing: the install message and exit 127.
    local py="${AGENT_FABRIC_PYTHON:-/usr/local/bin/fabric-python}"
    if [[ ! -x "$py" ]]; then
        echo "$1: the fleet's pinned Python is not installed at $py; as root: /usr/bin/python3 <agent-fabric>/tools/fabric/python_pin.py install" >&2
        return 127
    fi
    printf '%s' "$py"
}
