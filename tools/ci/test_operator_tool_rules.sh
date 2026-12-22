#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Copyright 2026 Andrea Benetton
# tools/ci/test_operator_tool_rules.sh
#
# Self-test for the steps that read InterWeave's own tool rules from the
# operator repository (agent-fabric ADR-011 §5 rule 9, A 2026-12-21),
# offline. The four steps are ci.yml's own, read from the workflow: their
# place and shape in every job that runs scan_semantic_collisions.sh,
# check_guards_are_wired.sh or run_suite.sh, and the text of the three run
# blocks run as the runner runs a step (bash -e, a sandbox checkout as the
# working directory, GITHUB_OUTPUT, GITHUB_ENV and RUNNER_TEMP in the
# sandbox). The checkout itself is GitHub's and is not run here: what is
# asserted of it is what its `with:` asks for.
#
# Exit codes:
#   0  all assertions passed
#   1  one or more failed

set -uo pipefail

SCRIPT_DIR="$( cd -- "$( dirname -- "${BASH_SOURCE[0]}" )" && pwd )"
ROOT="$(cd -- "$SCRIPT_DIR/../.." && pwd)"
CI_YML="${OPERATOR_TOOL_RULES_CI_YML:-$ROOT/.github/workflows/ci.yml}"
[[ -f "$CI_YML" ]] || { echo "test: $CI_YML not found" >&2; exit 1; }

failures=0
SANDBOX="$(realpath -- "$(mktemp -d)")"
[[ -n "$SANDBOX" && -d "$SANDBOX" ]] || { echo "test_operator_tool_rules: no sandbox (mktemp failed)" >&2; exit 1; }
trap 'rm -rf "$SANDBOX"' EXIT
pass() { echo "  ✓ $1"; }
fail() { echo "  ✗ $1" >&2; printf '%s\n' "${2:-}" | sed 's/^/      /' >&2
         failures=$((failures + 1)); }

# The workflow's shape, judged in Python; each finding is one line of
# $SANDBOX/shape, and the three run blocks are written out for the runs below.
python3 -I - "$CI_YML" "$SANDBOX" <<'PYEOF' || { echo "test: cannot read the jobs from $CI_YML" >&2; exit 1; }
import re, sys, yaml
wf = yaml.safe_load(open(sys.argv[1]))
text = open(sys.argv[1]).read()
out = sys.argv[2]
READ, COPY, CLEAN = (
    "the operator's tool rules — the commit .agent-fabric/operator-ref pins, and its deploy key",
    "the operator's tool rules — copied out, the checkout removed",
    "no copy of the operator's checkout outlives the step that read it",
)
CHECKOUT = "actions/checkout@"
findings, ok = [], []

def runs_guard(job):
    return any(re.search(r"scan_semantic_collisions\.sh|check_guards_are_wired\.sh|run_suite\.sh", s.get("run", ""))
               for s in job.get("steps", []))

guard_jobs = sorted(k for k, j in wf["jobs"].items() if runs_guard(j))
if set(guard_jobs) != {"tree-checks", "tool-suites"}:
    findings.append(f"the jobs that run either guard or run_suite.sh are {guard_jobs}, not tree-checks and tool-suites:"
                    " a new one needs these steps and this test's list")
first = None
for name in guard_jobs:
    steps = wf["jobs"][name]["steps"]
    four = steps[1:5]
    if not steps[0].get("uses", "").startswith(CHECKOUT) or "repository" in (steps[0].get("with") or {}):
        findings.append(f"{name}: the first step is not this repository's checkout")
    got = [s.get("name") or s.get("uses", "").split("@")[0] for s in four]
    want = [READ, "actions/checkout", COPY, CLEAN]
    if got != want:
        findings.append(f"{name}: steps 2-5 are {got}, not the four operator steps right after the checkout")
        continue
    ok.append(f"{name}: the four operator steps come right after the checkout, before any step of the branch's code")
    if first is None:
        first = four
    elif four != first:
        findings.append(f"{name}: the four operator steps differ from {guard_jobs[0]}'s")
    read, co, copy, clean = four
    if set(read) != {"name", "id", "env", "run"} or read["id"] != "operator-ref" \
            or read["env"] != {"OPERATOR_DEPLOY_KEY": "${{ secrets.OPERATOR_DEPLOY_KEY }}"}:
        findings.append(f"{name}: the read step is not id operator-ref with the key alone in its env: {sorted(read)}")
    want_with = {"repository": "BlueTeam-OU/blueteam-fabric", "ref": "${{ steps.operator-ref.outputs.ref }}",
                 "ssh-key": "${{ secrets.OPERATOR_DEPLOY_KEY }}", "persist-credentials": False, "fetch-depth": 1,
                 "sparse-checkout": "/projects/interweave/integration/gh/", "sparse-checkout-cone-mode": False,
                 "path": ".operator-rules"}
    if set(co) != {"uses", "with"} or co["with"] != want_with:
        findings.append(f"{name}: the operator checkout asks for {co.get('with')}, not {want_with}")
    if set(copy) != {"name", "run"}:
        findings.append(f"{name}: the copy step carries {sorted(set(copy) - {'name', 'run'})}")
    if set(clean) != {"name", "if", "run"} or clean["if"] != "always()":
        findings.append(f"{name}: the removal step is not if: always() alone")
# The fabric's guards are never pointed at an operator checkout: neither
# setting appears anywhere in the workflow, comments included.
for v in ("AGENT_FABRIC_OPERATOR", "AGENT_FABRIC_OPERATOR_GIT"):
    if re.search(rf"\b{v}\b", text):
        findings.append(f"the workflow names {v}")
    else:
        ok.append(f"the workflow never names {v}")
if first:
    open(out + "/read.sh", "w").write(first[0]["run"])
    open(out + "/copy.sh", "w").write(first[2]["run"])
    open(out + "/clean.sh", "w").write(first[3]["run"])
open(out + "/shape", "w").write("".join(f + "\n" for f in findings))
open(out + "/ok", "w").write("".join(f + "\n" for f in ok))
PYEOF

echo "the operator steps' place and shape:"
while IFS= read -r l; do pass "$l"; done < "$SANDBOX/ok"
while IFS= read -r l; do fail "$l"; done < "$SANDBOX/shape"
for f in read copy clean; do
    [[ -f "$SANDBOX/$f.sh" ]] || { echo "test: no $f step's run block to run" >&2; exit 1; }
done

REF=0123456789abcdef0123456789abcdef01234567
# A fresh checkout of the branch, and the runner's files beside it.
fresh() {
    W="$SANDBOX/ws"; T="$SANDBOX/runner-temp"
    rm -rf "$W" "$T" "$SANDBOX/out" "$SANDBOX/env"
    mkdir -p "$W/.agent-fabric" "$T"; : > "$SANDBOX/out"; : > "$SANDBOX/env"
    printf '%s\n' "$REF" > "$W/.agent-fabric/operator-ref"
}
# step <file> [VAR=value…]: the step's text as the runner runs it.
step() {
    local s="$1"; shift
    out="$(cd "$W" && env -i PATH="$PATH" HOME="$SANDBOX" GITHUB_WORKSPACE="$W" RUNNER_TEMP="$T" \
        GITHUB_OUTPUT="$SANDBOX/out" GITHUB_ENV="$SANDBOX/env" "$@" bash -e "$SANDBOX/$s" 2>&1)"
    rc=$?
}

echo "reading the pin and the key:"
fresh; step read.sh OPERATOR_DEPLOY_KEY=k
if [[ $rc -eq 0 && "$(cat "$SANDBOX/out")" == "ref=$REF" ]]; then
    pass "a 40-hex pin and a key: green, the pin the checkout's ref"
else fail "a 40-hex pin and a key are not green with ref=<pin>" "rc=$rc $out $(cat "$SANDBOX/out")"; fi
fresh; step read.sh OPERATOR_DEPLOY_KEY=
if [[ $rc -ne 0 && "$out" == *"OPERATOR_DEPLOY_KEY"*"empty"*"fork's pull request"*"Dependabot secret"* && ! -s "$SANDBOX/out" ]]; then
    pass "an empty key: red, saying why (a fork's pull request, Dependabot's secret), and no ref for the checkout"
else fail "an empty key is not red with its reason" "rc=$rc $out"; fi
fresh; step read.sh
if [[ $rc -ne 0 && "$out" == *"OPERATOR_DEPLOY_KEY"*"empty"* ]]; then
    pass "an unset key: red, as an empty one"
else fail "an unset key is not red" "rc=$rc $out"; fi
fresh; rm "$W/.agent-fabric/operator-ref"; step read.sh OPERATOR_DEPLOY_KEY=k
if [[ $rc -ne 0 && "$out" == *"operator-ref is missing"* && ! -s "$SANDBOX/out" ]]; then
    pass "no pin: red, naming it"
else fail "no pin is not red" "rc=$rc $out"; fi
for bad in "${REF:1}" "${REF}0" "${REF^^}" "${REF:0:20}"$'\n'"${REF:20}" "$REF"$'\n'"$REF" "$REF"$'\n' "$REF"$'\n\n' "$REF"$'\r' " $REF" ""; do
    fresh; printf '%s\n' "$bad" > "$W/.agent-fabric/operator-ref"; step read.sh OPERATOR_DEPLOY_KEY=k
    if [[ $rc -ne 0 && "$out" == *"must hold one line, one 40-hex"* && ! -s "$SANDBOX/out" ]]; then
        pass "a malformed pin is red: $(printf '%q' "$bad")"
    else fail "a malformed pin is not red: $(printf '%q' "$bad")" "rc=$rc $out"; fi
done
for kind in file dir link dangling; do
    fresh
    case "$kind" in
        file) : > "$W/.operator-rules" ;;
        dir) mkdir -p "$W/.operator-rules/projects/interweave/integration/gh" ;;
        link) ln -s . "$W/.operator-rules" ;;
        dangling) ln -s nowhere "$W/.operator-rules" ;;
    esac
    step read.sh OPERATOR_DEPLOY_KEY=k
    if [[ $rc -ne 0 && "$out" == *"the branch commits .operator-rules"* && ! -s "$SANDBOX/out" ]]; then
        pass "a branch committing .operator-rules ($kind) is red, key and pin good"
    else fail "a branch committing .operator-rules ($kind) is not red" "rc=$rc $out"; fi
done

echo "copying the rules out:"
# What the sparse checkout leaves: the two files, and a third that is not read.
checkout() {
    local d="$W/.operator-rules/projects/interweave/integration/gh"
    mkdir -p "$d" "$W/.operator-rules/.git"
    printf '{"c":1}\n' > "$d/collisions.json"; printf '{"g":1}\n' > "$d/guards.json"; printf 'x\n' > "$d/other.json"
}
fresh; checkout; step copy.sh
R="$T/interweave-tool-rules"
want_env="AGENT_FABRIC_COLLISIONS_CONFIG=$R/collisions.json"$'\n'"AGENT_FABRIC_GUARDS_CONFIG=$R/guards.json"
if [[ $rc -eq 0 && "$(cat "$SANDBOX/env")" == "$want_env" ]]; then
    pass "green, and GITHUB_ENV carries the two settings and nothing else"
else fail "the copy is not green with the two settings alone" "rc=$rc $out"$'\n'"$(cat "$SANDBOX/env")"; fi
if [[ "$(cat "$R/collisions.json" 2>&1)" == '{"c":1}' && "$(cat "$R/guards.json" 2>&1)" == '{"g":1}' \
        && "$(ls "$R" 2>&1 | paste -sd' ')" == "collisions.json guards.json" ]]; then
    pass "the two files are copied to RUNNER_TEMP, and nothing else of the checkout"
else fail "RUNNER_TEMP does not hold exactly the two files" "$(ls -la "$R" 2>&1)"; fi
if [[ ! -e "$W/.operator-rules" ]]; then pass "the checkout is removed on success"
else fail "the checkout outlives a green copy step"; fi
for missing in collisions.json guards.json; do
    fresh; checkout; rm "$W/.operator-rules/projects/interweave/integration/gh/$missing"; step copy.sh
    if [[ $rc -ne 0 && "$out" == *"has no projects/interweave/integration/gh/$missing"* && ! -e "$W/.operator-rules" ]]; then
        pass "no $missing at the pin: red, naming it, and the checkout removed all the same"
    else fail "no $missing is not red with the checkout removed" "rc=$rc $out $(ls -a "$W")"; fi
    if ! grep -c . "$SANDBOX/env" >/dev/null; then pass "  and GITHUB_ENV names no rules file"
    else fail "  GITHUB_ENV names a rules file after a red copy" "$(cat "$SANDBOX/env")"; fi
done

echo "the removal that always runs:"
fresh; checkout; step clean.sh
if [[ $rc -eq 0 && ! -e "$W/.operator-rules" ]]; then pass "it removes a checkout the copy step never reached"
else fail "the always() step leaves the checkout" "rc=$rc $out"; fi
fresh; step clean.sh
if [[ $rc -eq 0 ]]; then pass "and is green where there is none"
else fail "the always() step is red with no checkout" "rc=$rc $out"; fi

if [[ $failures -eq 0 ]]; then echo "test_operator_tool_rules: all passed"; exit 0; fi
echo "test_operator_tool_rules: $failures failed" >&2
exit 1
