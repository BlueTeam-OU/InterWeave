#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Copyright 2026 Andrea Benetton
# tools/checks/test_check_stage_status.sh
#
# Self-test for check_stage_status.sh. Builds throwaway trees and asserts
# the guard's verdict on each, because a guard that cannot fail is a
# guard that passes silently-green.

set -uo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
GUARD="$HERE/check_stage_status.sh"
TMP="$(mktemp -d)"
[ -n "$TMP" ] && [ -d "$TMP" ] || { echo "test_check_stage_status: no sandbox (mktemp failed)" >&2; exit 1; }
trap 'rm -rf "$TMP"' EXIT

fails=0
ok()   { printf '  \342\234\223 %s\n' "$1"; }
bad()  { printf '  \342\234\227 %s\n' "$1"; fails=$((fails + 1)); }

# Build a tree with a given status and three prose files, plus the
# CLAUDE.md import stub the real tree carries.
make_tree() {
  local dir="$1" status="$2" readme="$3" impl="$4" agents="$5" comment="${6:-}" \
        members="${7:-\"xtask\"}"
  mkdir -p "$dir"
  {
    printf '[workspace]\nmembers = [%s]\n\n' "$members"
    printf '[workspace.metadata.interweave]\n'
    [ -n "$comment" ] && printf '# %s\n' "$comment"
    printf 'status = "%s"\n' "$status"
  } > "$dir/Cargo.toml"
  printf '%s\n' "$readme" > "$dir/README.md"
  printf '%s\n' "$impl"   > "$dir/IMPLEMENTATION.md"
  printf '%s\n' "$agents" > "$dir/AGENTS.md"
  printf '@AGENTS.md\n' > "$dir/CLAUDE.md"
}

expect() {
  local name="$1" dir="$2" want="$3"
  bash "$GUARD" --root "$dir" >/dev/null 2>&1
  local got=$?
  if [ "$got" -eq "$want" ]; then ok "$name"; else bad "$name (exit $got, wanted $want)"; fi
}

echo "check_stage_status: an agreeing tree passes"
make_tree "$TMP/good" "stage-3-persistence" \
  "Stage 3 is open." "Stage 3 is open." "Stage 3 is open."
expect "all three agree" "$TMP/good" 0

echo "check_stage_status: a stale prose statement fails"
make_tree "$TMP/stale" "stage-3-persistence" \
  "Stage 1 is open." "Stage 3 is open." "Stage 3 is open."
expect "README names the wrong stage" "$TMP/stale" 1

echo "check_stage_status: a file that states no stage fails"
make_tree "$TMP/silent" "stage-3-persistence" \
  "Nothing about stages here." "Stage 3 is open." "Stage 3 is open."
expect "README states no stage at all" "$TMP/silent" 1

echo "check_stage_status: the drift that actually happened"
# The value was updated and the comment above it was not — exactly the
# state the repository was left in after Stage 3 opened.
make_tree "$TMP/comment" "stage-3-persistence" \
  "Stage 3 is open." "Stage 3 is open." "Stage 3 is open." \
  "Stage 0 of the canonical plan: xtask is its only member."
expect "the comment contradicts its own field" "$TMP/comment" 1

echo "check_stage_status: the no-\`is\` phrasing is recognised on both sides"
# The positive check accepts "Stage 3 open" as well as "Stage 3 is
# open", and the README uses that shorter form. The exclusion scan
# recognised only the longer one, so a file could name TWO different open
# stages and pass — over the phrasing the repository actually uses.
make_tree "$TMP/shortform" "stage-3-persistence" \
  "Stage 3 open." "Stage 3 is open." "Stage 3 is open."
expect "the short form alone still passes" "$TMP/shortform" 0

make_tree "$TMP/shortstale" "stage-3-persistence" \
  "Stage 3 open. Stage 1 open." "Stage 3 is open." "Stage 3 is open."
expect "two open stages in the short form fails" "$TMP/shortstale" 1

make_tree "$TMP/mixedstale" "stage-3-persistence" \
  "Stage 3 is open. Stage 1 open." "Stage 3 is open." "Stage 3 is open."
expect "mixing the phrasings does not hide it" "$TMP/mixedstale" 1

echo "check_stage_status: \"opened\" is prose, not a claim about the open stage"
make_tree "$TMP/opened" "stage-3-persistence" \
  "Stage 3 is open. Stage 1 opened long ago." "Stage 3 is open." "Stage 3 is open."
expect "a past-tense mention is not a stale claim" "$TMP/opened" 0

echo "check_stage_status: a prose roster fails"
make_tree "$TMP/roster" "stage-3-persistence" \
  "Stage 3 is open. Its members are \`xtask\` the command runner and tests/support." \
  "Stage 3 is open." "Stage 3 is open."
expect "README restates the member list" "$TMP/roster" 1

echo "check_stage_status: an empty-repository claim over real members fails"
# IMPLEMENTATION.md opened with "there are no production Rust crates"
# across five completed stages; README.md called the repository a
# skeleton and Cargo.toml's first line said the same. A reader arriving
# at any of the three was told not to look.
make_tree "$TMP/empty-claim" "stage-3-persistence" \
  "Stage 3 is open." \
  "Stage 3 is open. There are no production Rust crates yet." \
  "Stage 3 is open." "" '"xtask", "crates/api/transport-api"'
expect "IMPLEMENTATION.md denies code that exists" "$TMP/empty-claim" 1

make_tree "$TMP/empty-readme" "stage-3-persistence" \
  "Stage 3 is open. This repository remains an architecture/skeleton repository." \
  "Stage 3 is open." "Stage 3 is open." "" '"xtask", "crates/api/transport-api"'
expect "README.md calls a populated workspace a skeleton" "$TMP/empty-readme" 1

echo "check_stage_status: scaffolding members do not make the claim false"
# Before any stage opens, `xtask` and `tests/support` are the only
# members and the statement is TRUE. A check that fired here would be
# one nobody could satisfy at the start of the project.
make_tree "$TMP/scaffold" "stage-3-persistence" \
  "Stage 3 is open." \
  "Stage 3 is open. There are no production Rust crates yet." \
  "Stage 3 is open." "" '"xtask", "tests/support"'
expect "xtask and tests/support alone are not production code" "$TMP/scaffold" 0

echo "check_stage_status: the Cargo.toml's own first line is checked too"
make_tree "$TMP/manifest-claim" "stage-3-persistence" \
  "Stage 3 is open." "Stage 3 is open." "Stage 3 is open." "" \
  '"xtask", "crates/api/transport-api"'
printf '# Implementation workspace skeleton only.\n%s' \
  "$(cat "$TMP/manifest-claim/Cargo.toml")" > "$TMP/manifest-claim/Cargo.toml.new"
mv "$TMP/manifest-claim/Cargo.toml.new" "$TMP/manifest-claim/Cargo.toml"
expect "the manifest may not deny its own members" "$TMP/manifest-claim" 1

echo "check_stage_status: AGENTS.md is the file read, not CLAUDE.md"
# The instruction file was renamed on 2026-11-19 and CLAUDE.md became an
# import of it; a guard still opening CLAUDE.md read the stub and failed.
make_tree "$TMP/agents-stale" "stage-3-persistence" \
  "Stage 3 is open." "Stage 3 is open." "Stage 1 is open."
# Each case asserts the REPORT names AGENTS.md, not only the exit: a
# guard reading CLAUDE.md also exits 1 on these trees (the stub states
# no stage), so the exit alone passed under that mutation (#727 F9).
expect_names_agents() {
  local name="$1" dir="$2" out
  out="$(bash "$GUARD" --root "$dir" 2>&1)"
  local got=$?
  if [ "$got" -eq 1 ] && grep -q '^AGENTS\.md: ' <<<"$out"; then ok "$name"
  else bad "$name (exit $got, wanted 1 with a line reporting AGENTS.md)"; fi
}
expect_names_agents "a stale AGENTS.md fails, and is the file named" "$TMP/agents-stale"
make_tree "$TMP/agents-missing" "stage-3-persistence" \
  "Stage 3 is open." "Stage 3 is open." "Stage 3 is open."
rm "$TMP/agents-missing/AGENTS.md"
expect_names_agents "a missing AGENTS.md fails, and is the file named" "$TMP/agents-missing"

echo "check_stage_status: CLAUDE.md is the import or nothing"
make_tree "$TMP/no-stub" "stage-3-persistence" \
  "Stage 3 is open." "Stage 3 is open." "Stage 3 is open."
rm "$TMP/no-stub/CLAUDE.md"
expect "an absent CLAUDE.md passes" "$TMP/no-stub" 0
make_tree "$TMP/stub-blank" "stage-3-persistence" \
  "Stage 3 is open." "Stage 3 is open." "Stage 3 is open."
printf '\n@AGENTS.md  \n\n' > "$TMP/stub-blank/CLAUDE.md"
expect "blank lines and trailing spaces around the import pass" "$TMP/stub-blank" 0
make_tree "$TMP/stub-prose" "stage-3-persistence" \
  "Stage 3 is open." "Stage 3 is open." "Stage 3 is open."
printf '@AGENTS.md\n\nStage 1 is open.\n' > "$TMP/stub-prose/CLAUDE.md"
expect "a CLAUDE.md with prose beside the import fails" "$TMP/stub-prose" 1
make_tree "$TMP/stub-other" "stage-3-persistence" \
  "Stage 3 is open." "Stage 3 is open." "Stage 3 is open."
printf '@README.md\n' > "$TMP/stub-other/CLAUDE.md"
expect "a CLAUDE.md importing another file fails" "$TMP/stub-other" 1
make_tree "$TMP/stub-empty" "stage-3-persistence" \
  "Stage 3 is open." "Stage 3 is open." "Stage 3 is open."
: > "$TMP/stub-empty/CLAUDE.md"
expect "an empty CLAUDE.md fails" "$TMP/stub-empty" 1
make_tree "$TMP/stub-twice" "stage-3-persistence" \
  "Stage 3 is open." "Stage 3 is open." "Stage 3 is open."
printf '@AGENTS.md\n@AGENTS.md\n' > "$TMP/stub-twice/CLAUDE.md"
expect "a doubled import fails" "$TMP/stub-twice" 1

echo "check_stage_status: the none-open form (stage-<N>-none-open)"
# When the last open stage closes no stage is open, and the value keeps
# its shape with the reserved slug (plan §26): the three files say the
# one sentence, and none names a stage as open.
NONE="No stage is open."
make_tree "$TMP/none" "stage-23-none-open" "$NONE" "$NONE" "$NONE"
expect "the sentence in all three passes" "$TMP/none" 0
make_tree "$TMP/none-case" "stage-23-none-open" \
  "**no stage is open.** Stage 22 closed 2026-12-12." "$NONE" "$NONE"
expect "any case, inside emphasis, beside a past-tense close passes" "$TMP/none-case" 0
make_tree "$TMP/none-opened" "stage-23-none-open" \
  "$NONE Stage 22 opened in November." "$NONE" "$NONE"
expect "\"opened\" is still prose under none-open" "$TMP/none-opened" 0
make_tree "$TMP/none-quote" "stage-23-none-open" \
  "$NONE The status is \`stage-23-none-open\`." "$NONE" "$NONE"
expect "quoting the value beside the sentence passes" "$TMP/none-quote" 0

# A status value quoted beside the sentence must be the manifest's own
# (the QUOTED check): another stage's value states a different status.
make_tree "$TMP/none-quote-other" "stage-23-none-open" \
  "$NONE (\`stage-22-several-user-identities\`: the open stage.)" "$NONE" "$NONE"
expect "another stage's value quoted beside the sentence fails" "$TMP/none-quote-other" 1
make_tree "$TMP/none-quote-next" "stage-23-none-open" \
  "$NONE" "$NONE The status is \`stage-23-next\`." "$NONE"
expect "quoting the next stage's value beside the sentence fails" "$TMP/none-quote-next" 1
make_tree "$TMP/none-quote-form" "stage-23-none-open" \
  "$NONE The form is \`stage-N-slug\`, or \`stage-23-…\` in prose." "$NONE" "$NONE"
expect "a form described, not quoted whole, passes" "$TMP/none-quote-form" 0

make_tree "$TMP/none-silent" "stage-23-none-open" "$NONE" "$NONE" "Nothing here."
expect_names_agents "a file without the sentence fails, and is the file named" "$TMP/none-silent"
make_tree "$TMP/none-backtick" "stage-23-none-open" \
  "$NONE" "$NONE" "The status is \`stage-23-none-open\`."
expect "quoting the value alone is not the sentence" "$TMP/none-backtick" 1
make_tree "$TMP/none-stale" "stage-23-none-open" \
  "$NONE Stage 22 is open." "$NONE" "$NONE"
expect "the closed stage still named open fails" "$TMP/none-stale" 1
make_tree "$TMP/none-next" "stage-23-none-open" \
  "$NONE" "$NONE Stage 23 open." "$NONE"
expect "the next number named open, short form, fails" "$TMP/none-next" 1
make_tree "$TMP/none-runon" "stage-23-none-open" \
  "No stage is open until the owner says so" "$NONE" "$NONE"
expect "a sentence that runs on is not the sentence" "$TMP/none-runon" 1
make_tree "$TMP/none-opened-only" "stage-23-none-open" \
  "No stage is opened." "$NONE" "$NONE"
expect "\"no stage is opened\" is not the sentence" "$TMP/none-opened-only" 1

echo "check_stage_status: the reserved slug matches exactly, and only it"
make_tree "$TMP/none-like" "stage-23-none-open-later" \
  "Stage 23 is open." "Stage 23 is open." "Stage 23 is open."
expect "a slug that only begins none-open is an open stage" "$TMP/none-like" 0
make_tree "$TMP/none-like-sentence" "stage-23-none-open-later" "$NONE" "$NONE" "$NONE"
expect "and the sentence does not state it" "$TMP/none-like-sentence" 1

echo "check_stage_status: a quoted status value is the manifest's own"
make_tree "$TMP/open-quote" "stage-23-next" \
  "Stage 23 is open: \`stage-23-next\`." "Stage 23 is open." "Stage 23 is open."
expect "quoting the manifest's value passes" "$TMP/open-quote" 0
make_tree "$TMP/open-quote-other" "stage-23-next" \
  "Stage 23 is open. \`stage-22-several-user-identities\` is the status." \
  "Stage 23 is open." "Stage 23 is open."
expect "another stage's value beside \"Stage 23 is open.\" fails" "$TMP/open-quote-other" 1
make_tree "$TMP/open-quote-slug" "stage-23-next" \
  "\`stage-23-other\`" "Stage 23 is open." "Stage 23 is open."
expect "the right number with another slug fails" "$TMP/open-quote-slug" 1

echo "check_stage_status: the sentence left behind when a stage opens fails"
make_tree "$TMP/open-and-none" "stage-23-next" \
  "Stage 23 is open. $NONE" "Stage 23 is open." "Stage 23 is open."
expect "an open stage beside \"$NONE\" fails" "$TMP/open-and-none" 1

echo "check_stage_status: a malformed status is an invocation error"
mkdir -p "$TMP/bad"
printf '[workspace.metadata.interweave]\nstatus = "whatever"\n' > "$TMP/bad/Cargo.toml"
: > "$TMP/bad/README.md"; : > "$TMP/bad/IMPLEMENTATION.md"; : > "$TMP/bad/AGENTS.md"
expect "status is not stage-N-slug" "$TMP/bad" 2

echo "check_stage_status: a missing tree is an invocation error"
expect "no such directory" "$TMP/does-not-exist" 2

echo "check_stage_status: --help works and says nothing about failure"
help_out="$(bash "$GUARD" --help)"; help_rc=$?
if [ "$help_rc" -eq 0 ] && grep -q "single source of truth" <<<"$help_out"; then
  ok "--help prints the help block"
else
  bad "--help did not print the help block"
fi

echo "check_stage_status: the real repository passes its own guard"
expect "this repository" "$HERE/../.." 0

if [ "$fails" -gt 0 ]; then
  printf '\ntest_check_stage_status: %d assertion(s) failed.\n' "$fails" >&2
  exit 1
fi
printf '\ntest_check_stage_status: OK — all assertions passed.\n'
