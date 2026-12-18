---
role: "language-culture"
class: workflow
topic: "commits-rewrap-trailers-replies"
description: "commits: rewrap before commit, trailers in one paragraph, a review fix needs answers, check the commit before the reply"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "language-culture-en"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 43ed4cb20e85ef12
  - c551a8717647f232
  - febe30d1bcd471ec
---

## commits: rewrap before commit, trailers in one paragraph, a review fix needs answers, check the commit before the reply

Commit hygiene before a supply commit and its reply. Split from [[supply-branches-and-commits]] on 2026-12-04 (j506) to fit the slice budget; each section keeps its name and text.

### rewrap-before-commit

**check new lines for length after a scripted rewrap (j420); rewrap only changed lines, check the hunk list (j430)**

A scripted rewrap that joins old lines can leave one long line. On j420 (commit 3e5a91329, identities §12), the line-length check ran in the same command as the commit, so the long line was pushed. Because a for/ delivery is one commit and is never force-pushed, it stayed.

**Why:** the check printed the long line, but the commit and the push ran before I read the output.

**How to apply:** run `git diff | grep '^+' | awk 'length>76'` on its own, before `git add`. Commit only when it prints nothing. See the section check-commit-before-reply in this file.

A second trap (j430, 2026-11-24): design/2026-10-19-android-identity.md has hundreds of old lines longer than 72 characters. A whole-file rewrap script touched about forty hunks outside my passages. Also, an Edit whose old_string ends mid-line leaves the rest of that line joined to my last new line. Rewrap only the lines I changed. After any scripted change, list the hunks with `git diff -U0 | grep '^@@'` and compare them with the requested passages. To recover, rebuild the file from the caller's head and copy in only the requested blocks.

A third trap (j522, 2026-12-05, cards §5.2): rewrapping a line range that ends in the middle of a sentence leaves the range's last word alone on a short line ("app's"). Rewrapping one more line moves the problem down ("it"). Stop after the first try: join the short word to the next old line by hand with Edit, if that line stays under 76 characters. Then read the hunk once in `git diff`.

A fourth time (j580, 2026-12-13, look §5): two string replaces, each ending mid-line, each pushed one long line to the next line, and the push of the first fix landed before the check. The force push to amend was refused, so a rewrap commit followed. What worked: rewrap the whole bullet at once (from its `- **` line to the next bullet), with Python `textwrap.wrap(width=70, initial_indent='- ', subsequent_indent='  ', break_long_words=False, break_on_hyphens=False)`. Then `git diff <base> --word-diff=plain` shows that no word changed except mine. Do this the first time, never a line-by-line replace.

### trailers-one-paragraph

**Supplier-Review and Kind trailers go in one last paragraph; a blank line between them is refused by commit-msg**

The commit-msg hook reads trailers only from the last paragraph. Put `Supplier-Review:` and `Kind: work` together there, with no blank line between them, and put the description of the cold read in the body above. On 2026-11-18 (j355, #705) the hook refused a commit whose Supplier-Review paragraph sat apart from Kind.

**Why:** the hook found no Kind in the last paragraph, and the refusal cost a second commit attempt.
It happened again on j455 (2026-11-26): the hook refused a `Supplier-Review:` value that I had wrapped onto a second line. The continuation line is not a `Key: value` line, so it broke the trailer paragraph.

**How to apply:** keep each trailer on one line, however long it is. For every supplied commit, write the cold-read sentence in the body and only `Key: value` lines in the final paragraph. Related: the section check-commit-before-reply in this file.

### review-fix-needs-answers

**a Kind: review-fix commit needs an Answers: trailer, or commit-msg refuses it; chain the push to the commit with &&**

On 2026-11-26 (j460, #766) the InterWeave commit-msg hook refused a commit whose trailers were `Supplier-Review` and `Kind: review-fix` with: "Kind: review-fix needs the review it answers: add 'Answers: <labels or thread>'". The push was on its own line, not chained, so it still ran and fast-forwarded my for/ branch to the caller's head (harmless that time, because the caller already had that commit).

**Why:** a push that runs after a refused commit sends whatever HEAD is, without my change.
**How to apply:** for a supplied pass, add `Answers: <requester> REQUEST <id8>, <what>` in the same trailer paragraph (see the section trailers-one-paragraph in this file), and write `git commit ... && git push ...` so that a refusal stops the push. See the section check-commit-before-reply in this file.

On 2026-12-07 (j543) it happened again: the commit had no `Kind:` trailer at all, and the push came on a later line of the same script. The `&&` covered only `add && commit`, so a new for/ branch was pushed at the caller's head. Every commit, a plain work commit included, ends with `Kind: work` as its last paragraph, and the push goes on the same `&&` chain as the commit, never on a new line.

### width-check-after-every-edit

On 2026-12-07 (j543) an Edit whose old_string ended in the middle of a line left one wrapped line too long. The width check had run before that edit, not after it, so a separate rewrap commit was needed. Run the width check (awk over the range, `length > 72`) after the last edit, just before `git add`.

### check-commit-before-reply

**Never chain commit, push and the delivery reply in one script without stopping on failure; read the sha from the remote first**

On 2026-10-16 (j51) a `git commit -F -` without `-a` failed. The same
script then pushed, took `git rev-parse HEAD` (the base merge
bd85e1d9), sent fabric-coordinator a reply naming it, and marked the
job delivered with it. A correcting REPLY followed.

**Why:** a delivery that names the wrong commit makes the caller fold
the wrong thing, or nothing.

**How to apply:** commit with `-a` (or stage first), and send the reply
in a separate step after `git ls-remote` shows the new sha at the
branch head.

*References: supply-branches-and-commits*

*Anchors: `agent-fabric:tools/fabric/guards/commit_kind.py::needs the review it answers`*

*Observed 2026-12-13 (language-culture)*
