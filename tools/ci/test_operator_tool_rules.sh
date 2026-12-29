#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Copyright 2026 Andrea Benetton
# tools/ci/test_operator_tool_rules.sh
#
# Self-test for how CI reads InterWeave's own tool rules from the
# operator repository (agent-fabric ADR-011 §5 rule 9), offline. The
# steps are ci.yml's own, read from the workflow:
#   - the operator tool rules job alone references the deploy key, and
#     its steps are exactly the four that read the rules: none of the
#     branch's code, nothing installed;
#   - every job that runs scan_semantic_collisions.sh,
#     check_guards_are_wired.sh or run_suite.sh needs that job, runs
#     even when it is red (a skipped required check reads as passed),
#     and takes the files in one step, the same in each job, before any
#     of those runs;
#   - the text of the three run blocks, run as the runner runs a step
#     (bash -e, a sandbox workspace as the working directory,
#     GITHUB_OUTPUT, GITHUB_ENV and RUNNER_TEMP in the sandbox), and the
#     reader's outputs fed to the guard step end to end.
# The checkouts are GitHub's and are not run here: what is asserted of
# them is what their `with:` asks for.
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
READER_JOB = "operator-rules"
READ = "the operator's tool rules — the commit .agent-fabric/operator-ref pins, and its deploy key"
COPY = "the operator's tool rules — handed to the guard jobs, encrypted"
TAKE = "the operator's tool rules — from the operator tool rules job"
CHECKOUT = "actions/checkout@"
KEY = "${{ secrets.OPERATOR_DEPLOY_KEY }}"
RULES_KEY = "${{ secrets.OPERATOR_RULES_KEY }}"
findings, ok = [], []
jobs = wf["jobs"]

def guard_step(s):
    return re.search(r"scan_semantic_collisions\.sh|check_guards_are_wired\.sh|run_suite\.sh", s.get("run", ""))

guard_jobs = sorted(k for k, j in jobs.items() if any(guard_step(s) for s in j.get("steps", [])))
if guard_jobs != ["tool-suites", "tree-checks"]:
    findings.append(f"the jobs that run either guard or run_suite.sh are {guard_jobs}, not tree-checks and tool-suites:"
                    " a new one needs the take step, the needs and this test's list")

# The key: referenced by the reader job and by no other.
holders = sorted(k for k, j in jobs.items() if "OPERATOR_DEPLOY_KEY" in yaml.safe_dump(j))
if holders == [READER_JOB]:
    ok.append("only the operator tool rules job references OPERATOR_DEPLOY_KEY")
else:
    findings.append(f"the jobs that reference OPERATOR_DEPLOY_KEY are {holders}, not {READER_JOB} alone")

reader = jobs.get(READER_JOB) or {}
steps = reader.get("steps", [])
if reader.get("name") != "operator tool rules" or "needs" in reader or "if" in reader:
    findings.append(f"{READER_JOB}: not named 'operator tool rules', or it waits on another job or a condition")
want_outputs = {"refusal": "${{ steps.read.outputs.refusal || steps.copy.outputs.refusal }}",
                "collisions": "${{ steps.copy.outputs.collisions }}",
                "guards": "${{ steps.copy.outputs.guards }}"}
if reader.get("outputs") != want_outputs:
    findings.append(f"{READER_JOB}: its outputs are {reader.get('outputs')}, not {want_outputs}")
got = [s.get("name") or s.get("uses", "").split("@")[0] for s in steps]
want = ["actions/checkout", READ, "actions/checkout", COPY]
if got != want:
    findings.append(f"{READER_JOB}: its steps are {got}, not exactly {want}")
    steps = []
else:
    ok.append(f"{READER_JOB}: exactly the two checkouts and the two reads, none of the branch's code")
if steps:
    branch, read, operator, copy = steps
    want_branch = {"persist-credentials": False, "fetch-depth": 1,
                   "sparse-checkout": "/.agent-fabric/operator-ref", "sparse-checkout-cone-mode": False,
                   "path": "branch"}
    if set(branch) != {"uses", "with"} or branch["with"] != want_branch:
        findings.append(f"{READER_JOB}: the branch checkout asks for {branch.get('with')}, not {want_branch}")
    if set(read) != {"name", "id", "env", "run"} or read["id"] != "read" \
            or read["env"] != {"OPERATOR_DEPLOY_KEY": KEY}:
        findings.append(f"{READER_JOB}: the read step is not id read with the key alone in its env: {sorted(read)}")
    want_op = {"repository": "BlueTeam-OU/blueteam-fabric", "ref": "${{ steps.read.outputs.ref }}",
               "ssh-key": KEY, "persist-credentials": False, "fetch-depth": 1,
               "sparse-checkout": "/projects/interweave/integration/gh/", "sparse-checkout-cone-mode": False,
               "path": "operator"}
    if set(operator) != {"uses", "with"} or operator["with"] != want_op:
        findings.append(f"{READER_JOB}: the operator checkout asks for {operator.get('with')}, not {want_op}")
    if set(copy) != {"name", "id", "env", "run"} or copy["id"] != "copy" \
            or copy["env"] != {"OPERATOR_RULES_KEY": RULES_KEY}:
        findings.append(f"{READER_JOB}: the copy step is not id copy with the rules key alone in its env: {sorted(copy)}")
    if not any(f.startswith(READER_JOB) for f in findings):
        ok.append(f"{READER_JOB}: the checkouts persist no credential and are sparse to the pin and the rules directory")

# The rules key: the reader's copy step and each guard job's take step,
# nowhere else. The outputs: expanded only in a take step's env, since an
# expansion anywhere is printed in that step's log header.
places = []
for k, j in jobs.items():
    for i, st in enumerate(j.get("steps", [])):
        d = yaml.safe_dump(st)
        if "OPERATOR_RULES_KEY" in d:
            places.append((k, str(st.get("name") or st.get("uses") or f"step {i}")))
        if "needs.operator-rules.outputs" in d and st.get("name") != TAKE:
            findings.append(f"{k}: step {i} ({st.get('name')}) expands the operator tool rules job's outputs")
want_places = sorted([(READER_JOB, COPY)] + [(g, TAKE) for g in guard_jobs])
if sorted(places) == want_places:
    ok.append("OPERATOR_RULES_KEY is named by the copy step and the take steps alone")
else:
    findings.append(f"OPERATOR_RULES_KEY is named by {sorted(places)}, not {want_places}")
for k, j in jobs.items():
    if "needs.operator-rules.outputs" in yaml.safe_dump({kk: vv for kk, vv in j.items() if kk != "steps"}):
        findings.append(f"{k}: expands the operator tool rules job's outputs outside a step")
take_text = None
want_env = {"READER_RESULT": "${{ needs.operator-rules.result }}",
            "READER_REFUSAL": "${{ needs.operator-rules.outputs.refusal }}",
            "RULES_COLLISIONS": "${{ needs.operator-rules.outputs.collisions }}",
            "RULES_GUARDS": "${{ needs.operator-rules.outputs.guards }}",
            "OPERATOR_RULES_KEY": RULES_KEY}
first = None
for name in guard_jobs:
    j = jobs[name]
    if j.get("needs") != READER_JOB or j.get("if") != "${{ !cancelled() }}":
        findings.append(f"{name}: needs is {j.get('needs')!r} and if is {j.get('if')!r},"
                        f" not {READER_JOB!r} and '${{{{ !cancelled() }}}}' (a red reader would skip it)")
    else:
        ok.append(f"{name}: needs {READER_JOB}, and runs when it is red")
    st = j["steps"]
    takes = [i for i, s in enumerate(st) if s.get("name") == TAKE]
    runs = [i for i, s in enumerate(st) if guard_step(s)]
    if len(takes) != 1:
        findings.append(f"{name}: {len(takes)} take steps, not one")
        continue
    t = st[takes[0]]
    if set(t) != {"name", "env", "run"} or t["env"] != want_env:
        findings.append(f"{name}: the take step carries {sorted(t)} and env {t.get('env')}, not {want_env}")
    if runs and takes[0] > min(runs):
        findings.append(f"{name}: the take step comes after a step that runs a guard or run_suite.sh")
    else:
        ok.append(f"{name}: the take step comes before every guard and run_suite.sh")
    if first is None:
        first = t
    elif t != first:
        findings.append(f"{name}: the take step differs from {guard_jobs[0]}'s")
    take_text = first["run"]
# The fabric's guards are never pointed at an operator checkout: neither
# setting appears anywhere in the workflow, comments included.
for v in ("AGENT_FABRIC_OPERATOR", "AGENT_FABRIC_OPERATOR_GIT"):
    if re.search(rf"\b{v}\b", text):
        findings.append(f"the workflow names {v}")
    else:
        ok.append(f"the workflow never names {v}")
if steps:
    open(out + "/read.sh", "w").write(steps[1]["run"])
    open(out + "/copy.sh", "w").write(steps[3]["run"])
if take_text:
    open(out + "/take.sh", "w").write(take_text)
open(out + "/shape", "w").write("".join(f + "\n" for f in findings))
open(out + "/ok", "w").write("".join(f + "\n" for f in ok))
PYEOF

echo "the reader job's and the guard jobs' shape:"
while IFS= read -r l; do pass "$l"; done < "$SANDBOX/ok"
while IFS= read -r l; do fail "$l"; done < "$SANDBOX/shape"
for f in read copy take; do
    [[ -f "$SANDBOX/$f.sh" ]] || { echo "test: no $f step's run block to run" >&2; exit 1; }
done

REF=0123456789abcdef0123456789abcdef01234567
PIN=branch/.agent-fabric/operator-ref
GH=operator/projects/interweave/integration/gh
# A fresh workspace, and the runner's files beside it.
fresh() {
    W="$SANDBOX/ws"; T="$SANDBOX/runner-temp"
    rm -rf "$W" "$T" "$SANDBOX/out" "$SANDBOX/env"
    mkdir -p "$W/branch/.agent-fabric" "$T"; : > "$SANDBOX/out"; : > "$SANDBOX/env"
    printf '%s\n' "$REF" > "$W/$PIN"
}
# step <file> [VAR=value…]: the step's text as the runner runs it.
step() {
    local s="$1"; shift
    out="$(cd "$W" && env -i PATH="$PATH" HOME="$SANDBOX" GITHUB_WORKSPACE="$W" RUNNER_TEMP="$T" \
        GITHUB_OUTPUT="$SANDBOX/out" GITHUB_ENV="$SANDBOX/env" "$@" bash -e "$SANDBOX/$s" 2>&1)"
    rc=$?
}
refusal() { sed -n 's/^refusal=//p' "$SANDBOX/out"; }

echo "reading the pin and the key (the reader job):"
fresh; step read.sh OPERATOR_DEPLOY_KEY=k
if [[ $rc -eq 0 && "$(cat "$SANDBOX/out")" == "ref=$REF" ]]; then
    pass "a 40-hex pin and a key: green, the pin the operator checkout's ref"
else fail "a 40-hex pin and a key are not green with ref=<pin>" "rc=$rc $out $(cat "$SANDBOX/out")"; fi
fresh; step read.sh OPERATOR_DEPLOY_KEY=
r="$(refusal)"
if [[ $rc -ne 0 && "$out" == *"OPERATOR_DEPLOY_KEY"*"empty"* \
        && "$r" == *"OPERATOR_DEPLOY_KEY"*"empty"*"fork's pull request"*"Dependabot secret"* \
        && "$(grep -c '^ref=' "$SANDBOX/out")" == 0 ]]; then
    pass "an empty key: red, the refusal saying why (a fork's pull request, Dependabot's secret), and no ref"
else fail "an empty key is not red with its reason handed on" "rc=$rc $out $(cat "$SANDBOX/out")"; fi
fresh; step read.sh
if [[ $rc -ne 0 && "$(refusal)" == *"OPERATOR_DEPLOY_KEY"*"empty"* ]]; then
    pass "an unset key: red, as an empty one"
else fail "an unset key is not red" "rc=$rc $out"; fi
fresh; rm "$W/$PIN"; step read.sh OPERATOR_DEPLOY_KEY=k
if [[ $rc -ne 0 && "$(refusal)" == *"operator-ref is missing"* && "$(grep -c '^ref=' "$SANDBOX/out")" == 0 ]]; then
    pass "no pin: red, naming it"
else fail "no pin is not red" "rc=$rc $out"; fi
fresh; mv "$W/$PIN" "$W/branch/real"; ln -s ../real "$W/$PIN"; step read.sh OPERATOR_DEPLOY_KEY=k
if [[ $rc -ne 0 && "$(refusal)" == *"symbolic link"* && "$(grep -c '^ref=' "$SANDBOX/out")" == 0 ]]; then
    pass "a pin that is a link, even to a good pin: red"
else fail "a linked pin is not red" "rc=$rc $out"; fi
for bad in "${REF:1}" "${REF}0" "${REF^^}" "${REF:0:20}"$'\n'"${REF:20}" "$REF"$'\n'"$REF" \
        "$REF"$'\n' "$REF"$'\n\n' "$REF"$'\r' " $REF" ""; do
    fresh; printf '%s\n' "$bad" > "$W/$PIN"; step read.sh OPERATOR_DEPLOY_KEY=k
    if [[ $rc -ne 0 && "$(refusal)" == *"must hold one line, one 40-hex"* && "$(grep -c '^ref=' "$SANDBOX/out")" == 0 ]]; then
        pass "a malformed pin is red: $(printf '%q' "$bad")"
    else fail "a malformed pin is not red: $(printf '%q' "$bad")" "rc=$rc $out"; fi
done
# Bytes a shell string cannot hold (a NUL), and no newline at all: each
# written by its own printf format.
for fmt in '%s' '%s\0zz\n' '%s\n\0' '%s\0\n'; do
    fresh; printf "$fmt" "$REF" > "$W/$PIN"; step read.sh OPERATOR_DEPLOY_KEY=k
    if [[ $rc -ne 0 && "$(refusal)" == *"must hold one line, one 40-hex"* && "$(grep -c '^ref=' "$SANDBOX/out")" == 0 ]]; then
        pass "a malformed pin is red: printf '$fmt' <pin>"
    else fail "a malformed pin is not red: printf '$fmt' <pin>" "rc=$rc $out"; fi
done
# The pin's text is the branch's: quoted back, it must not become a
# workflow command of its own, nor a second line of GITHUB_OUTPUT.
fresh; printf '::warning::x\nref=%s\n' "$REF" > "$W/$PIN"; step read.sh OPERATOR_DEPLOY_KEY=k
if [[ $rc -ne 0 && "$out" != *"::warning"* && "$(wc -l < "$SANDBOX/out")" == 1 \
        && "$(grep -c '^ref=' "$SANDBOX/out")" == 0 ]]; then
    pass "a pin holding a workflow command and an output line is quoted back inert"
else fail "a pin's text reaches the log or GITHUB_OUTPUT as its own" "rc=$rc $out"$'\n'"$(cat "$SANDBOX/out")"; fi

echo "handing the rules on, encrypted (the reader job):"
RK=rules-key-for-the-test
# What the sparse checkout leaves: the two files, and a third that is not read.
checkout() {
    mkdir -p "$W/$GH" "$W/operator/.git"
    printf '{"c":1}\n' > "$W/$GH/collisions.json"; printf '{"g":[2]}\n' > "$W/$GH/guards.json"; printf 'x\n' > "$W/$GH/other.json"
}
dec() { printf '%s' "$1" | base64 -d | OPERATOR_RULES_KEY="$2" openssl enc -d -aes-256-cbc -pbkdf2 -pass env:OPERATOR_RULES_KEY 2>/dev/null; }
fresh; checkout; step copy.sh OPERATOR_RULES_KEY="$RK"
c="$(sed -n 's/^collisions=//p' "$SANDBOX/out")"; g="$(sed -n 's/^guards=//p' "$SANDBOX/out")"
if [[ $rc -eq 0 && "$(wc -l < "$SANDBOX/out")" == 2 && -n "$c" && -n "$g" \
        && "$(dec "$c" "$RK")" == '{"c":1}' && "$(dec "$g" "$RK")" == '{"g":[2]}' ]]; then
    pass "green, and its two outputs decrypt under the rules key to the operator's files"
else fail "the hand-on is not green with two outputs that decrypt" "rc=$rc $out"$'\n'"$(cat "$SANDBOX/out")"; fi
plain_b64="$(base64 -w0 < "$W/$GH/guards.json")"
if [[ "$(cat "$SANDBOX/out")" != *'"g"'* && "$(cat "$SANDBOX/out")" != *"$plain_b64"* \
        && "$out" != *'"g"'* && "$out" != *"$plain_b64"* && "$(dec "$g" wrong-key)" != '{"g":[2]}' ]]; then
    pass "neither the outputs nor the log carry the plaintext, as text or base64; another key does not open them"
else fail "the plaintext leaves the step" "$out"$'\n'"$(cat "$SANDBOX/out")"; fi
fresh; checkout; step copy.sh OPERATOR_RULES_KEY="$RK"
if [[ "$(sed -n 's/^guards=//p' "$SANDBOX/out")" != "$g" ]]; then pass "salted: the same file encrypts differently each run"
else fail "two runs give the same ciphertext (no salt)"; fi
for key in "" unset; do
    fresh; checkout
    if [[ $key == unset ]]; then step copy.sh; else step copy.sh OPERATOR_RULES_KEY=; fi
    if [[ $rc -ne 0 && "$(refusal)" == *"OPERATOR_RULES_KEY"*"empty"*"fork's pull request"*"Dependabot secret"* \
            && "$(grep -c '^\(collisions\|guards\)=' "$SANDBOX/out")" == 0 ]]; then
        pass "an ${key:-empty} rules key: red, the refusal saying why, and no output"
    else fail "an ${key:-empty} rules key is not red with its refusal" "rc=$rc $out"; fi
done
for missing in collisions guards; do
    fresh; checkout; rm "$W/$GH/$missing.json"; step copy.sh OPERATOR_RULES_KEY="$RK"
    if [[ $rc -ne 0 && "$(refusal)" == *"has no file projects/interweave/integration/gh/$missing.json"* ]]; then
        pass "no $missing.json at the pin: red, the refusal naming it"
    else fail "no $missing.json is not red with its refusal" "rc=$rc $out"; fi
done
# An openssl that fails, first on PATH: red with its own refusal, and no
# output, not the base64 of nothing (the step's pipefail).
mkdir -p "$SANDBOX/bad-openssl"; printf '#!/bin/sh\necho "stub openssl: refused" >&2\nexit 1\n' > "$SANDBOX/bad-openssl/openssl"
chmod +x "$SANDBOX/bad-openssl/openssl"
fresh; checkout; PATH="$SANDBOX/bad-openssl:$PATH" step copy.sh OPERATOR_RULES_KEY="$RK"
if [[ $rc -ne 0 && "$(refusal)" == *"could not be encrypted"* && "$(grep -c '^\(collisions\|guards\)=' "$SANDBOX/out")" == 0 ]]; then
    pass "a failed openssl: red, the refusal saying so, and no output"
else fail "a failed openssl is not red with no output" "rc=$rc $out"$'\n'"$(cat "$SANDBOX/out")"; fi
fresh; checkout; mv "$W/$GH/guards.json" "$W/$GH/g"; ln -s g "$W/$GH/guards.json"; step copy.sh OPERATOR_RULES_KEY="$RK"
if [[ $rc -ne 0 && "$(refusal)" == *"guards.json"* ]]; then pass "a rules file that is a link: red"
else fail "a linked rules file is not red" "rc=$rc $out"; fi

echo "taking the rules (each guard job):"
R="$T/interweave-tool-rules"
want_env="AGENT_FABRIC_COLLISIONS_CONFIG=$R/collisions.json"$'\n'"AGENT_FABRIC_GUARDS_CONFIG=$R/guards.json"
# End to end: the reader's outputs ($c, $g above), as the guard jobs' env names them.
take() { step take.sh READER_RESULT="$1" READER_REFUSAL="$2" RULES_COLLISIONS="$3" RULES_GUARDS="$4" OPERATOR_RULES_KEY="$5"; }
fresh; take success "" "$c" "$g" "$RK"
if [[ $rc -eq 0 && "$(cat "$SANDBOX/env")" == "$want_env" ]]; then
    pass "a green reader: green, and GITHUB_ENV carries the two settings and nothing else"
else fail "a green reader does not give the two settings alone" "rc=$rc $out"$'\n'"$(cat "$SANDBOX/env")"; fi
if [[ "$(cat "$R/collisions.json" 2>&1)" == '{"c":1}' && "$(cat "$R/guards.json" 2>&1)" == '{"g":[2]}' \
        && "$(ls "$R" 2>&1 | paste -sd' ')" == "collisions.json guards.json" ]]; then
    pass "the two files are decrypted to RUNNER_TEMP, byte for byte the operator's"
else fail "RUNNER_TEMP does not hold exactly the operator's two files" "$(ls -la "$R" 2>&1)"; fi
if [[ "$out" != *'"g"'* && "$out" != *'"c"'* ]]; then pass "and the step prints neither file"
else fail "the take step prints the rules" "$out"; fi
for result in failure skipped cancelled ""; do
    fresh; take "$result" "the secret is empty" "$c" "$g" "$RK"
    if [[ $rc -ne 0 && "$out" == *"guards cannot run"*"ended ${result:-unknown}: the secret is empty"* && ! -s "$SANDBOX/env" ]]; then
        pass "a reader that ended ${result:-<nothing>}: red, quoting its refusal, and no setting"
    else fail "a reader that ended ${result:-<nothing>} is not red with its refusal" "rc=$rc $out"; fi
done
fresh; take failure "" "" "" "$RK"
if [[ $rc -ne 0 && "$out" == *"ended failure: its log says why"* && ! -s "$SANDBOX/env" ]]; then
    pass "a red reader with no refusal: red, pointing at its log"
else fail "a red reader with no refusal is not red" "rc=$rc $out"; fi
fresh; take success "" "$c" "$g" ""
if [[ $rc -ne 0 && "$out" == *"OPERATOR_RULES_KEY is empty"*"fork's pull request"* && ! -s "$SANDBOX/env" && ! -e "$R/guards.json" ]]; then
    pass "an empty rules key: red, saying why, and nothing decrypted"
else fail "an empty rules key is not red" "rc=$rc $out"; fi
fresh; take success "" "$c" "$g" not-the-key
if [[ $rc -ne 0 && "$out" == *"does not decrypt"* && ! -s "$SANDBOX/env" && ! -e "$R/collisions.json" ]]; then
    pass "another key: red, and no file left behind"
else fail "another key is not red with no file left" "rc=$rc $out $(ls "$R" 2>&1)"; fi
for gone in collisions guards; do
    if [[ $gone == collisions ]]; then cc=""; gg="$g"; else cc="$c"; gg=""; fi
    fresh; take success "" "$cc" "$gg" "$RK"
    if [[ $rc -ne 0 && "$out" == *"handed on no $gone.json"* && ! -s "$SANDBOX/env" ]]; then
        pass "a green reader that handed on no $gone.json: red, naming it"
    else fail "a missing $gone output is not red" "rc=$rc $out"; fi
done
fresh; take success "" "$c" 'not*base64' "$RK"
if [[ $rc -ne 0 && "$out" == *"guards.json that does not decrypt"* && ! -s "$SANDBOX/env" ]]; then
    pass "an output that is not base64: red, and no setting"
else fail "an output that is not base64 is not red" "rc=$rc $out"; fi
# Ciphertext of something that is not JSON, under the right key: what a
# wrong key looks like the one time in 256 CBC padding lets it through.
nj="$(printf 'not json' | OPERATOR_RULES_KEY="$RK" openssl enc -aes-256-cbc -pbkdf2 -salt -pass env:OPERATOR_RULES_KEY | base64 -w0)"
fresh; take success "" "$c" "$nj" "$RK"
if [[ $rc -ne 0 && "$out" == *"guards.json that does not decrypt to JSON"* && ! -s "$SANDBOX/env" && ! -e "$R/guards.json" ]]; then
    pass "a plaintext that is not JSON: red, and no file left behind"
else fail "a plaintext that is not JSON is not red" "rc=$rc $out"; fi

if [[ $failures -eq 0 ]]; then echo "test_operator_tool_rules: all passed"; exit 0; fi
echo "test_operator_tool_rules: $failures failed" >&2
exit 1
