#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Copyright 2026 Andrea Benetton
# tools/checks/check_stage_status.sh
#
# >>> help
# Prove every human-facing statement of the open stage agrees with the
# one machine-readable value.
#
#   tools/checks/check_stage_status.sh
#   tools/checks/check_stage_status.sh --root <dir>
#
# `workspace.metadata.interweave.status` in the root Cargo.toml is the
# single source of truth, in the form `stage-<N>-<slug>`. Three prose
# copies of that fact live in README.md, IMPLEMENTATION.md, and
# AGENTS.md (CLAUDE.md before 2026-11-19), and all three drifted: after
# Stage 2 merged, every one of them still said "Stage 0 complete, Stage
# 1 open", and the Cargo.toml comment sitting directly above the status
# field contradicted the field it annotated.
#
# That matters more here than in most repositories, because AGENTS.md
# section 3 makes the open stage an authorization boundary: an agent or a
# contributor reads the status, concludes which packages may be created,
# and builds the wrong thing. A stale status is not a documentation nit,
# it is a wrong instruction.
#
# Three checks:
#
#   OPEN     — each file states the CURRENT stage as open. A file that
#              names a different stage as open fails, whichever direction
#              it drifted, and so does one that says no stage is open.
#              With the reserved slug `none-open` (`stage-<N>-none-open`,
#              N the number the next stage would take; plan §26) the
#              check turns over: each file must carry the sentence
#              "No stage is open." (any case), and naming ANY stage as
#              open fails. Quoting the value in backticks does not stand
#              in for the sentence.
#              In either form, a status value quoted in backticks
#              (`stage-<N>-<slug>`) must be the manifest's own: quoting
#              any other, a closed stage's or the next one's, fails.
#   ROSTER   — no file restates the workspace member list in prose. The
#              manifest is the roster; a sentence enumerating it goes
#              stale the moment a stage opens, which is exactly how the
#              last drift happened.
#   STUB     — CLAUDE.md, while it exists, is the one-line `@AGENTS.md`
#              import and nothing else. It is the file Claude Code loads,
#              so a CLAUDE.md that grows text of its own is a second
#              instruction file this guard would not read.
#
# Options:
#   --root <dir>   check this repository instead of the one containing
#                  this script
#   -h, --help     this text
#
# Exit codes:
#   0  every statement agrees with the manifest
#   1  a statement disagrees, or a roster was restated in prose
#   2  invocation problem, or the status value is missing/malformed
# <<< help

set -uo pipefail

die() { printf '%s\n' "$*" >&2; exit 2; }

show_help() {
  sed -n '/^# >>> help$/,/^# <<< help$/p' "${BASH_SOURCE[0]}" \
    | sed '1d;$d' | sed 's/^# \{0,1\}//'
}

ROOT=""
while [ $# -gt 0 ]; do
  case "$1" in
    -h|--help) show_help; exit 0 ;;
    --root) shift; [ $# -gt 0 ] || die "--root needs a value"; ROOT="$1" ;;
    *) die "check_stage_status: unexpected argument: $1" ;;
  esac
  shift
done

if [ -z "$ROOT" ]; then
  ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
fi
[ -d "$ROOT" ] || die "check_stage_status: not a directory: $ROOT"

MANIFEST="$ROOT/Cargo.toml"
[ -f "$MANIFEST" ] || die "check_stage_status: no Cargo.toml at $ROOT"

STATUS="$(sed -n 's/^status = "\(stage-[0-9][0-9]*-[a-z0-9-]*\)"$/\1/p' "$MANIFEST" | head -1)"
[ -n "$STATUS" ] || die "check_stage_status: no 'status = \"stage-N-slug\"' in Cargo.toml"

STAGE="$(printf '%s' "$STATUS" | sed 's/^stage-\([0-9][0-9]*\)-.*$/\1/')"
[ -n "$STAGE" ] || die "check_stage_status: cannot read a stage number from '$STATUS'"

# The reserved slug for "every stage up to N-1 closed, none opened yet".
# It keeps the stage-<N>-<slug> shape because the other readers of the
# value (error_contract_matrix.rs StageStatus::parse,
# check_domain_fns_are_called.sh) read the slug only to word their
# message and compare a deferral's stage against the number alone, and
# for them a deferral naming a stage below N expiring is right once
# those stages are all closed. Exact
# match: `none-open-x` is an ordinary slug and wants "Stage N is open".
NONE_OPEN=0
case "$STATUS" in
  "stage-$STAGE-none-open") NONE_OPEN=1 ;;
esac
# The one sentence that states the none-open form. Fixed-string match:
# the period is part of it, so "no stage is opened" or a sentence that
# runs on ("no stage is open until …") does not satisfy it.
NONE_SENTENCE='No stage is open.'

problems=0
report() { printf '%s\n' "$*"; problems=$((problems + 1)); }

# Files that state the open stage in prose.
FILES="README.md IMPLEMENTATION.md AGENTS.md"

for rel in $FILES; do
  f="$ROOT/$rel"
  [ -f "$f" ] || { report "$rel: missing, but it states the repository status"; continue; }

  if [ "$NONE_OPEN" = 1 ]; then
    # OPEN, none-open form — the sentence, and no stage named as open.
    # The backtick form the open check accepts is NOT accepted here: a
    # file quoting `stage-23-none-open` says nothing about whether a
    # stage is open, so only the sentence satisfies it.
    if ! grep -Fqi -- "$NONE_SENTENCE" "$f"; then
      report "$rel: does not say \"$NONE_SENTENCE\" (manifest says $STATUS)"
    fi
    named="$(grep -Eoi "stage [0-9]+ (is )?open\b" "$f" | sort -u || true)"
    if [ -n "$named" ]; then
      while IFS= read -r line; do
        [ -n "$line" ] && report "$rel: says \"$line\" but the manifest says no stage is open"
      done <<< "$named"
    fi
  else
    # OPEN — the file must name THIS stage as open.
    if ! grep -Eqi "stage $STAGE is open|stage $STAGE open|\`stage-$STAGE-" "$f"; then
      report "$rel: does not state that Stage $STAGE is open (manifest says $STATUS)"
    fi

    # And must not say that no stage is open: the sentence the none-open
    # form requires, left behind when the next stage opens, contradicts the
    # "Stage N is open" beside it and passed before this line.
    if grep -Fqi -- "$NONE_SENTENCE" "$f"; then
      report "$rel: says \"$NONE_SENTENCE\" but the manifest says Stage $STAGE is open"
    fi

    # And must not name any OTHER stage as open.
    #
    # BOTH PHRASINGS, matching what the positive check above accepts. The
    # exclusion scan used to recognise only "stage N is open", so a file
    # saying "Stage 4 open. Stage 1 open." passed while stating two
    # different open stages — and the no-`is` form is the one the README
    # actually uses, so the gap was over the common case.
    #
    # `\b` stops "stage 3 opened" being read as a claim that Stage 3 is
    # open.
    others="$(grep -Eoi "stage [0-9]+ (is )?open\b" "$f" \
              | grep -Evi "stage $STAGE (is )?open\b" | sort -u || true)"
    if [ -n "$others" ]; then
      while IFS= read -r line; do
        [ -n "$line" ] && report "$rel: says \"$line\" but the manifest says Stage $STAGE"
      done <<< "$others"
    fi
  fi

  # QUOTED — a status value in backticks is the manifest's, or nothing.
  # Both checks above read prose: a quoted `stage-22-...` beside
  # "No stage is open." or "Stage 23 is open." passed while the file
  # stated another value as the status. The positive check accepts a
  # quote by its `stage-N-` prefix alone, so the quote is held to the
  # whole value here. Only a closed quote: "`stage-N-…`" in prose
  # describing the form is no value.
  quoted="$(grep -Eo '`stage-[0-9]+-[a-z0-9-]*`' "$f" | tr -d '`' \
            | grep -Fvx -- "$STATUS" | sort -u || true)"
  if [ -n "$quoted" ]; then
    while IFS= read -r line; do
      [ -n "$line" ] && report "$rel: quotes \`$line\` but the manifest says $STATUS"
    done <<< "$quoted"
  fi

  # ROSTER — prose must not enumerate the workspace members.
  if grep -Eq 'members are .*(xtask|tests/support)|active members.*are .*(xtask|`crates/)' "$f"; then
    report "$rel: restates the workspace member list in prose; [workspace].members is the roster"
  fi
done

# EMPTY — no file may say the repository holds no production code once
# it does.
#
# This is the same drift `check_component_status.sh` catches one level
# down, and it went unnoticed for longer because nothing here looks at
# it: IMPLEMENTATION.md still opened with "there are no production Rust
# crates" across five completed stages, README.md called the repository
# a skeleton, and the Cargo.toml's first line said the same. A reader
# arriving at any of the three was told not to look.
#
# The trigger is the manifest itself. `xtask` and `tests/support` are
# scaffolding and do not make the claim false; anything else does.
#
# Read with awk rather than a sed range: `members = [...]` may be one
# line or many, and a range whose end pattern never matches runs to end
# of file -- which swept up `status = "stage-N-..."` and made the
# scaffolding-only tree look populated. `planned_members` further down
# is an inventory, not a roster, so the scan stops at the first `]`.
members="$(awk '
    /^members[[:space:]]*=[[:space:]]*\[/ { inside = 1 }
    inside { print }
    inside && /\]/ { exit }
  ' "$MANIFEST" \
           | grep -Eo '"[^"]+"' | tr -d '"' \
           | grep -Ev '^(xtask|tests/support)$' || true)"
if [ -n "$members" ]; then
  count="$(printf '%s\n' "$members" | wc -l | tr -d ' ')"
  EMPTY_CLAIM='no production Rust (crates|implementation)|workspace skeleton only|remains an architecture/skeleton repository'
  for rel in README.md IMPLEMENTATION.md AGENTS.md Cargo.toml; do
    f="$ROOT/$rel"
    [ -f "$f" ] || continue
    hit="$(grep -Eoi "$EMPTY_CLAIM" "$f" | head -1 || true)"
    if [ -n "$hit" ]; then
      report "$rel: says \"$hit\" while [workspace].members holds $count production package(s)"
    fi
  done
fi

# STUB — CLAUDE.md stays an import of AGENTS.md for as long as AGENTS.md
# §1 says it does (the removal condition lives there, not here); once it
# is removed, an absent CLAUDE.md passes. Blank lines and trailing spaces aside,
# its whole content must be the import line: any other line is prose the
# checks above never read.
STUB="$ROOT/CLAUDE.md"
if [ -f "$STUB" ]; then
  extra="$(sed 's/[[:space:]]*$//' "$STUB" | grep -v '^$' | grep -vx '@AGENTS\.md' || true)"
  imports="$(sed 's/[[:space:]]*$//' "$STUB" | grep -cx '@AGENTS\.md' || true)"
  if [ -n "$extra" ] || [ "$imports" != 1 ]; then
    report "CLAUDE.md: must be the one line @AGENTS.md while it exists; AGENTS.md is the instruction file"
  fi
fi

# The comment above the status field must not contradict it either. This
# is the one that went wrong last time: the value was updated and the
# comment three lines above it was not.
before="$(grep -B8 '^status = "' "$MANIFEST" || true)"
if grep -Eqi "stage [0-9]+ of the canonical plan" <<<"$before"; then
  named="$(printf '%s' "$before" | grep -Eoi "stage [0-9]+ of the canonical plan" | head -1)"
  report "Cargo.toml: the comment above 'status' says \"$named\" while the field says $STATUS"
fi

if [ "$problems" -gt 0 ]; then
  printf '\ncheck_stage_status: %d problem(s).\n' "$problems" >&2
  exit 1
fi

printf 'check_stage_status: OK — %s, and all %d prose statement(s) agree.\n' \
  "$STATUS" "$(printf '%s' "$FILES" | wc -w)"
