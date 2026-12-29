#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Copyright 2026 Andrea Benetton
# tools/checks/test_verify_fixture_vectors.sh
#
# Self-test for verify_fixture_vectors.py. Builds throwaway fixture trees
# under $TMPDIR so no assertion depends on the real vectors — except the
# one that deliberately checks them, and the contact-card cases, which
# mutate a copy of the real card file: a signed card is too long to
# restate here.

set -uo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
CHECK="$SCRIPT_DIR/verify_fixture_vectors.py"

pass=0
fail=0
ok()  { printf '  ✓ %s\n' "$1"; pass=$((pass + 1)); }
bad() { printf '  ✗ %s\n' "$1" >&2; fail=$((fail + 1)); }

TMP="$(mktemp -d)"
[ -n "$TMP" ] && [ -d "$TMP" ] || { echo "test_verify_fixture_vectors: no sandbox (mktemp failed)" >&2; exit 1; }
trap 'rm -rf "$TMP"' EXIT

# Captured, never piped into `grep -q` — pipefail plus an early-exiting
# grep turns correct output into a failed pipeline.
run()      { python3 "$CHECK" --root "$1" 2>&1; }
run_code() { python3 "$CHECK" --root "$1" >/dev/null 2>&1; printf '%s' "$?"; }

# The golden from ADR-0047, independently restated here.
GOLDEN="d73342f033f00fca9c4ffcced6f9e6debaeb53e3743049ee9aaf227a55f9bf15"

make_fixture() {
    local r="$1" sha="$2"
    mkdir -p "$r/fixtures/direct-v3"
    # The anchor ADR must exist: a fixture citing a decision that is not
    # there is one of the things the checker reports.
    mkdir -p "$r/architecture/adr"
    : > "$r/architecture/adr/0047-namespace.md"
    cat > "$r/fixtures/direct-v3/f.json" <<EOF
{
  "algorithm": { "id": "direct-content-fingerprint-v1" },
  "vectors": [
    {
      "name": "golden-text-plain-hello",
      "frozen_by": "0047",
      "media_type": "text/plain",
      "payload_hex": "68656c6c6f",
      "sha256": "$sha"
    }
  ]
}
EOF
}

printf 'test_verify_fixture_vectors\n'

# ── a correct vector passes ──────────────────────────────────────────────
R="$TMP/clean"; make_fixture "$R" "$GOLDEN"
[ "$(run_code "$R")" = "0" ] && ok "a correct vector recomputes and passes" || bad "should pass: $(run "$R")"

# ── a drifted hash is caught ─────────────────────────────────────────────
R="$TMP/drift"; make_fixture "$R" "0000000000000000000000000000000000000000000000000000000000000000"
out="$(run "$R")"
[ "$(run_code "$R")" = "1" ] && ok "a drifted hash exits 1" || bad "drift should exit 1"
[[ "$out" == *"DRIFT"* && "$out" == *"$GOLDEN"* ]] && ok "  and prints stored vs computed" || bad "should show both values"

# ── this is the check that would catch a namespace change ────────────────
# The domain prefix participates in the hash, so a fixture frozen under a
# different project namespace cannot silently survive.
R="$TMP/namespace"; make_fixture "$R" "$GOLDEN"
python3 - "$R/fixtures/direct-v3/f.json" <<'PY'
import json,sys,hashlib
p=sys.argv[1]; d=json.load(open(p))
old = b"someotherproject/direct-content-fingerprint/v1\x00"
buf = old + b"\x01" + (10).to_bytes(2,'big') + b"text/plain" + (5).to_bytes(4,'big') + b"hello"
d['vectors'][0]['sha256'] = hashlib.sha256(buf).hexdigest()
json.dump(d, open(p,'w'))
PY
[ "$(run_code "$R")" = "1" ] && ok "a vector frozen under another namespace is caught" || bad "namespace drift should fail"

# ── an unknown algorithm is a failure, not a skip ────────────────────────
R="$TMP/unknown"; make_fixture "$R" "$GOLDEN"
python3 -c "
import json,sys
p=sys.argv[1]; d=json.load(open(p)); d['algorithm']['id']='some-future-thing'
json.dump(d, open(p,'w'))" "$R/fixtures/direct-v3/f.json"
out="$(run "$R")"
[[ "$out" == *"cannot compute"* ]] && ok "an unverifiable algorithm is reported, not skipped" || bad "unknown algorithm should fail"

# ── two vectors hashing identically is a collision ───────────────────────
R="$TMP/collide"; make_fixture "$R" "$GOLDEN"
python3 -c "
import json,sys,copy
p=sys.argv[1]; d=json.load(open(p))
dup=copy.deepcopy(d['vectors'][0]); dup['name']='twin'; dup.pop('frozen_by')
d['vectors'].append(dup)
json.dump(d, open(p,'w'))" "$R/fixtures/direct-v3/f.json"
out="$(run "$R")"
[[ "$out" == *"collides with"* ]] && ok "a duplicate fingerprint is reported as a collision" || bad "should report the collision"

# ── but a VALIDATION verdict set is allowed to repeat its result ─────────
# A grammar file exists to map many inputs onto `true` and many onto
# `false`. Applying the derivation collision rule there would make a
# correct verdict set unrepresentable, so distinctness is per-algorithm.
R="$TMP/verdicts"; mkdir -p "$R/fixtures/endpoints" "$R/architecture/adr"
touch "$R/architecture/adr/0067-x.md"
cat > "$R/fixtures/endpoints/g.json" <<'EOF'
{
  "algorithm": { "id": "endpoint-id-derivation-v2" },
  "adr": ["0067"],
  "vectors": [
    { "name": "derived", "text": "12D3KooWK99VoVxNE7XzyBwXEzW7xhK7Gpv85r9F3V3fyKSUKPH5", "valid": true },
    { "name": "zero-key", "text": "12D3KooW9pNAk8aiBuGVQtWRdbkLmo5qVL3e2h5UxbN2Nz9ttwiw", "valid": true },
    { "name": "label", "text": "human", "valid": false },
    { "name": "empty", "text": "", "valid": false }
  ]
}
EOF
out="$(run "$R")"
[ "$(run_code "$R")" = "0" ] && ok "repeated verdicts are not treated as collisions" \
    || bad "a verdict set should pass: $out"

# ── the endpoint-directory frame: 33 entries cannot be encoded ───────────
# The frame carries at most 32; the verifier refuses to compute a 33rd
# rather than truncating, so a fixture cannot freeze an illegal frame.
R="$TMP/directory"; mkdir -p "$R/fixtures/endpoints" "$R/architecture/adr"
touch "$R/architecture/adr/0031-x.md"
python3 -c "
import json,sys
p=sys.argv[1]
ok={'name':'one','kind':'directory','generated_at_ms':1786600000000,'ttl_ms':60000,
    'endpoints_test_keys':['claude'],'endpoints':['12D3KooWExMTwXBTNsZKwpvXtAXdeQCJu1Y9WmCgr6esSSffY6fd'],
    'frame_hex':'010000019ff9a88a000000ea600134313244334b6f6f5745784d54775842544e735a4b77707658744158646551434a75315939576d4367723665735353666659366664','frame_len':67}
too={'name':'too-many','kind':'directory','generated_at_ms':0,'ttl_ms':0,
     'endpoints':['e%02d'%i for i in range(33)],'frame_hex':'00'}
json.dump({'algorithm':{'id':'endpoint-directory-v1-frame'},'adr':['0031'],'vectors':[ok,too]}, open(p,'w'))
" "$R/fixtures/endpoints/d.json"
out="$(run "$R")"
[[ "$out" == *"at most 32"* ]] && ok "a 33-entry directory frame is refused, not truncated" || bad "should refuse 33 entries: $out"
python3 -c "
import json,sys
p=sys.argv[1]; d=json.load(open(p)); d['vectors'].pop(); json.dump(d, open(p,'w'))" "$R/fixtures/endpoints/d.json"
[ "$(run_code "$R")" = "0" ] && ok "a legal directory frame recomputes" || bad "the one-entry frame should recompute: $(run "$R")"

# ── a file with no ADR anchor ────────────────────────────────────────────
R="$TMP/unanchored"; make_fixture "$R" "$GOLDEN"
python3 -c "
import json,sys
p=sys.argv[1]; d=json.load(open(p)); d['vectors'][0].pop('frozen_by')
json.dump(d, open(p,'w'))" "$R/fixtures/direct-v3/f.json"
out="$(run "$R")"
[[ "$out" == *"nothing anchors this file"* ]] && ok "a fixture with no anchor at all is reported" || bad "should require an anchor"

# ── an out-of-range media type cannot be computed ────────────────────────
R="$TMP/badmedia"; make_fixture "$R" "$GOLDEN"
python3 -c "
import json,sys
p=sys.argv[1]; d=json.load(open(p)); d['vectors'][0]['media_type']=''
json.dump(d, open(p,'w'))" "$R/fixtures/direct-v3/f.json"
out="$(run "$R")"
[[ "$out" == *"empty is invalid rather than absent"* ]] && ok "an empty media type is rejected, not treated as absent" || bad "should reject empty media"

# ── non-vector JSON under fixtures/ is ignored ───────────────────────────
R="$TMP/other"; make_fixture "$R" "$GOLDEN"
printf '{"note":"not a vector file"}\n' > "$R/fixtures/direct-v3/notes.json"
[ "$(run_code "$R")" = "0" ] && ok "JSON without a vectors array is ignored" || bad "non-vector JSON should be ignored"

# ── anchoring: a file-level `adr` is a valid anchor on its own ───────────
# A layout with no ADR-published golden derives every vector from the
# decided algorithm. Demanding `frozen_by` there would force inventing a
# golden or going unanchored — the second being what this guards against.
R="$TMP/anchor-file"; make_fixture "$R" "$GOLDEN"
mkdir -p "$R/architecture/adr"; : > "$R/architecture/adr/0019-dedup.md"
python3 -c "
import json,sys
p=sys.argv[1]; d=json.load(open(p))
d['adr']=['0019']; d['vectors'][0].pop('frozen_by')
json.dump(d, open(p,'w'))" "$R/fixtures/direct-v3/f.json"
[ "$(run_code "$R")" = "0" ] && ok "a file-level adr anchors a derived-vector file" || bad "file-level adr should anchor: $(run "$R")"

# ── ...but a cited ADR that does not exist is caught ─────────────────────
R="$TMP/anchor-ghost"; make_fixture "$R" "$GOLDEN"
mkdir -p "$R/architecture/adr"
python3 -c "
import json,sys
p=sys.argv[1]; d=json.load(open(p))
d['adr']=['9999']; d['vectors'][0].pop('frozen_by')
json.dump(d, open(p,'w'))" "$R/fixtures/direct-v3/f.json"
out="$(run "$R")"
[[ "$out" == *"ADR-9999"* ]] && ok "a nonexistent anchor ADR is reported" || bad "should report the missing ADR"

# ── neither anchor at all is still a failure ─────────────────────────────
R="$TMP/anchor-none"; make_fixture "$R" "$GOLDEN"
python3 -c "
import json,sys
p=sys.argv[1]; d=json.load(open(p)); d['vectors'][0].pop('frozen_by')
json.dump(d, open(p,'w'))" "$R/fixtures/direct-v3/f.json"
out="$(run "$R")"
[[ "$out" == *"nothing anchors this file"* ]] && ok "an unanchored file is still reported" || bad "should require an anchor"

# ── an algorithm freezing two fields has BOTH verified ───────────────────
# The Kademlia fixture publishes `network_hash` and `protocol` on the
# same authority. Only the hash used to be recomputed, so replacing a
# golden protocol with anything at all still passed and consumers read an
# unchecked value as frozen.
make_kad() {
    local r="$1" proto="$2"
    mkdir -p "$r/fixtures/kademlia" "$r/architecture/adr"
    : > "$r/architecture/adr/0047-namespace.md"
    cat > "$r/fixtures/kademlia/k.json" <<EOF
{
  "algorithm": { "id": "kad-network-namespace-v1" },
  "adr": ["0047"],
  "vectors": [
    {
      "name": "single-character",
      "network_id": "a",
      "network_hash": "ygneka5pm3tlc4zypofzfj4vsq",
      "protocol": "$proto"
    }
  ]
}
EOF
}

R="$TMP/kad-ok"; make_kad "$R" "/interweave/kad/1.0.0/ygneka5pm3tlc4zypofzfj4vsq"
[ "$(run_code "$R")" = "0" ] && ok "both frozen fields recompute" || bad "should pass: $(run "$R")"

R="$TMP/kad-bad"; make_kad "$R" "/definitely/wrong"
out="$(run "$R")"
[ "$(run_code "$R")" = "1" ] && ok "a wrong protocol string exits 1" || bad "an unchecked golden should fail"
[[ "$out" == *"DRIFT in protocol"* ]] && ok "  and names which field drifted" || bad "should name the field: $out"

# ── a golden with no usable marker is reported, not skipped ──────────────
# The prose scan can only attribute a quoted hash to a vector through the
# vector's own inputs. When none of the declared marker fields are
# present it matches nothing — and used to count that as a scanned file,
# so a stale hash read as covered.
R="$TMP/nomarker"
mkdir -p "$R/fixtures/gossipsub" "$R/architecture/adr"
: > "$R/architecture/adr/0047-namespace.md"
cat > "$R/fixtures/gossipsub/g.json" <<'EOF'
{
  "algorithm": { "id": "gossipsub-topic-key-v1" },
  "adr": ["0047"],
  "vectors": [
    {
      "name": "general",
      "frozen_by": "0047",
      "channel_id": "general",
      "sha256": "82695daad230a8a8ddb6e43aae1063e4f611ded53d710f48b2ed3d206211c3bc",
      "wire_topic": "82695daad230a8a8ddb6e43aae1063e4f611ded53d710f48b2ed3d206211c3bc"
    }
  ]
}
EOF
printf 'ChannelId  = general\nSHA-256    = 82695daad230a8a8ddb6e43aae1063e4f611ded53d710f48b2ed3d206211c3bc\n' > "$R/PUBSUB.md"
[ "$(run_code "$R")" = "0" ] && ok "a correct prose copy of a non-payload golden passes" || bad "should pass: $(run "$R")"

printf 'ChannelId  = general\nSHA-256    = 0000000000000000000000000000000000000000000000000000000000000000\n' > "$R/PUBSUB.md"
out="$(run "$R")"
[ "$(run_code "$R")" = "1" ] && ok "a stale copy of a non-payload golden is caught" || bad "the prose scan must see channel_id-keyed goldens: $out"

# ── a prose copy that drifted is caught ──────────────────────────────────
# Only the vector file is recomputed, so a re-freeze would otherwise
# leave every quoted copy confidently wrong — in the ADRs and contracts a
# reader trusts most. ADR-0047 re-froze these values once already.
R="$TMP/prose"; make_fixture "$R" "$GOLDEN"
mkdir -p "$R/architecture/contracts"
printf 'media_type = "text/plain"\npayload    = UTF8("hello")\nSHA-256    = %s\n' \
    "0000000000000000000000000000000000000000000000000000000000000000" \
    > "$R/architecture/contracts/SPEC.md"
out="$(run "$R")"
[ "$(run_code "$R")" = "1" ] && ok "a stale prose copy exits 1" || bad "stale prose copy should fail"
[[ "$out" == *"SPEC.md:3"* ]] && ok "  and names the file and line" || bad "should name SPEC.md:3"

# ── a prose copy quoting the CORRECT value passes ────────────────────────
R="$TMP/prose-ok"; make_fixture "$R" "$GOLDEN"
mkdir -p "$R/architecture/contracts"
printf 'media_type = "text/plain"\npayload    = UTF8("hello")\nSHA-256    = %s\n' "$GOLDEN" \
    > "$R/architecture/contracts/SPEC.md"
[ "$(run_code "$R")" = "0" ] && ok "a correct prose copy passes" || bad "correct prose copy should pass: $(run "$R")"

# ── quoting ANOTHER vector's hash beside these inputs is still wrong ─────
# Hashes are input-specific, so "is this value somewhere in the fixture"
# is not the question — a membership test passes a prose copy that quoted
# the absent-media edge vector beside the golden's own inputs.
R="$TMP/prose-wrong-vector"; make_fixture "$R" "$GOLDEN"
python3 - "$R/fixtures/direct-v3/f.json" <<'PY'
import json,sys
p=sys.argv[1]; d=json.load(open(p))
d['vectors'].append({"name":"absent-media","media_type":None,
                     "payload_hex":"68656c6c6f",
                     "sha256":"d75d8054e7c0af3c45744e92a0794fa4b18335adf0267965931064c0636bdb86"})
json.dump(d, open(p,'w'))
PY
mkdir -p "$R/architecture/contracts"
printf 'media_type = "text/plain"\npayload    = UTF8("hello")\nSHA-256    = %s\n' \
    "d75d8054e7c0af3c45744e92a0794fa4b18335adf0267965931064c0636bdb86" \
    > "$R/architecture/contracts/SPEC.md"
[ "$(run_code "$R")" = "1" ] && ok "a neighbouring vector's hash quoted for this golden is caught" \
    || bad "membership in the file must not be sufficient"

# ── an unrelated hash near OTHER inputs is not attributed ────────────────
# One document can list several frozen goldens — ADR-0047 lists four — so
# attribution is by proximity to a vector's own inputs, not by "this file
# mentions them somewhere and also contains a hash".
R="$TMP/prose-neighbour"; make_fixture "$R" "$GOLDEN"
mkdir -p "$R/architecture/adr"
printf 'DirectContentFingerprint\n  media_type = "text/plain"\n  payload = UTF8("hello")\n  SHA-256 = %s\n\nTopic key\n  ChannelId = "general"\n  SHA-256 = %s\n' \
    "$GOLDEN" "1111111111111111111111111111111111111111111111111111111111111111" \
    > "$R/architecture/adr/0047-names.md"
[ "$(run_code "$R")" = "0" ] && ok "a neighbouring golden is not misattributed" || bad "neighbour should not be flagged: $(run "$R")"

# ── ipc-v3-length-prefix-v1 ──────────────────────────────────────────────
# Frames written out by hand from LOCAL-IPC.md §Framing: a 4-byte
# big-endian length, then the compact UTF-8 JSON body. Not produced by
# the verifier's own code, so a wrong encoder cannot agree with itself.
make_ipc() {
    local r="$1" vectors="$2"
    mkdir -p "$r/fixtures/ipc-v3" "$r/architecture/adr"
    : > "$r/architecture/adr/0017-local-ipc.md"
    printf '{ "algorithm": { "id": "ipc-v3-length-prefix-v1" }, "adr": ["0017"], "vectors": [%s] }\n' \
        "$vectors" > "$r/fixtures/ipc-v3/frame.json"
}
# {"a":1} is 7 bytes; {"s":"é"} is 10 (é is two UTF-8 bytes, written raw
# as serde_json writes it); {"b":1,"a":2} keeps the order it is listed in.
IPC_OK='{ "name": "small", "body": {"a": 1}, "frame_hex": "000000077b2261223a317d" },
        { "name": "utf8", "body": {"s": "é"}, "frame_hex": "0000000a7b2273223a22c3a9227d" },
        { "name": "order", "body": {"b": 1, "a": 2}, "frame_hex": "0000000d7b2262223a312c2261223a327d" }'
R="$TMP/ipc-ok"; make_ipc "$R" "$IPC_OK"
[ "$(run_code "$R")" = "0" ] && ok "ipc-v3 frames recompute: prefix, raw UTF-8, source key order" || bad "ipc-v3 frames should pass: $(run "$R")"

R="$TMP/ipc-len"; make_ipc "$R" '{ "name": "small", "body": {"a": 1}, "frame_hex": "000000087b2261223a317d" }'
out="$(run "$R")"
[ "$(run_code "$R")" = "1" ] && [[ "$out" == *"DRIFT"* ]] && ok "a tampered length prefix is DRIFT, exit 1" || bad "tampered prefix should drift: $out"

R="$TMP/ipc-sorted"; make_ipc "$R" '{ "name": "order", "body": {"b": 1, "a": 2}, "frame_hex": "0000000d7b2261223a322c2262223a317d" }'
[ "$(run_code "$R")" = "1" ] && ok "a frame with the keys re-sorted is DRIFT: source order is the form" || bad "sorted keys should drift: $(run "$R")"

# ── major 3: derived ids recomputed from their names, server frames at 3 ──
# The test-only ids are tests/support `endpoint_keys::endpoint_id`'s,
# written out here, not produced by the verifier's own code.
R="$TMP/ipc-derived"; make_ipc "$R" '{ "name": "derived", "body": {"type": "hello", "ipc_version": {"major": 3, "minor": 0}, "client": {"kind": "k"}, "endpoint": {"id": "12D3KooWK26ch85cLfzj6U4MegkVaGjpTcecHrnDX1zeFV3DCycr"}}, "test_only_endpoints": {"/endpoint/id": "human"}, "frame_hex": "000000937b2274797065223a2268656c6c6f222c226970635f76657273696f6e223a7b226d616a6f72223a332c226d696e6f72223a307d2c22636c69656e74223a7b226b696e64223a226b227d2c22656e64706f696e74223a7b226964223a22313244334b6f6f574b323663683835634c667a6a3655344d65676b5661476a705463656348726e4458317a654656334443796372227d7d" }'
[ "$(run_code "$R")" = "0" ] && ok "a derived id named by its test-only seed recomputes" || bad "the derived id should pass: $(run "$R")"
R="$TMP/ipc-label"; make_ipc "$R" '{ "name": "label", "body": {"type": "hello", "ipc_version": {"major": 3, "minor": 0}, "client": {"kind": "k"}, "endpoint": {"id": "human"}}, "frame_hex": "000000647b2274797065223a2268656c6c6f222c226970635f76657273696f6e223a7b226d616a6f72223a332c226d696e6f72223a307d2c22636c69656e74223a7b226b696e64223a226b227d2c22656e64706f696e74223a7b226964223a2268756d616e227d7d" }'
out="$(run "$R")"
[ "$(run_code "$R")" = "1" ] && [[ "$out" == *"derived ids only"* ]] && ok "a label endpoint in a golden is refused" || bad "a label should be refused: $out"
R="$TMP/ipc-wrong-name"; make_ipc "$R" '{ "name": "wrong", "body": {"type": "hello", "ipc_version": {"major": 3, "minor": 0}, "client": {"kind": "k"}, "endpoint": {"id": "12D3KooWK26ch85cLfzj6U4MegkVaGjpTcecHrnDX1zeFV3DCycr"}}, "test_only_endpoints": {"/endpoint/id": "claude"}, "frame_hex": "000000937b2274797065223a2268656c6c6f222c226970635f76657273696f6e223a7b226d616a6f72223a332c226d696e6f72223a307d2c22636c69656e74223a7b226b696e64223a226b227d2c22656e64706f696e74223a7b226964223a22313244334b6f6f574b323663683835634c667a6a3655344d65676b5661476a705463656348726e4458317a654656334443796372227d7d" }'
out="$(run "$R")"
[ "$(run_code "$R")" = "1" ] && [[ "$out" == *"test-only id of 'claude' is 12D3KooWExMTwXBTNsZKwpvXtAXdeQCJu1Y9WmCgr6esSSffY6fd"* ]] && ok "an id its named seed does not derive is refused" || bad "a mis-named id should be refused: $out"
R="$TMP/ipc-stray-name"; make_ipc "$R" '{ "name": "stray", "body": {"a": 1}, "test_only_endpoints": {"/a": "human"}, "frame_hex": "000000077b2261223a317d" }'
out="$(run "$R")"
[ "$(run_code "$R")" = "1" ] && [[ "$out" == *"holds no EndpointId"* ]] && ok "a name for a pointer that holds no endpoint is refused" || bad "a stray name should be refused: $out"
# An endpoint-list row carries its EndpointId as `id`: a label there is refused,
# and the derived id named by its seed passes (the control).
R="$TMP/ipc-list-label"; make_ipc "$R" '{ "name": "list-label", "body": {"result": {"endpoints": [{"id": "human", "enabled": true}]}}, "frame_hex": "000000387b22726573756c74223a7b22656e64706f696e7473223a5b7b226964223a2268756d616e222c22656e61626c6564223a747275657d5d7d7d" }'
out="$(run "$R")"
[ "$(run_code "$R")" = "1" ] && [[ "$out" == *"derived ids only"* ]] && ok "a label id inside an endpoint-list row is refused" || bad "a label row id should be refused: $out"
R="$TMP/ipc-list-derived"; make_ipc "$R" '{ "name": "list-derived", "body": {"result": {"endpoints": [{"id": "12D3KooWK26ch85cLfzj6U4MegkVaGjpTcecHrnDX1zeFV3DCycr", "enabled": true}]}}, "test_only_endpoints": {"/result/endpoints/0/id": "human"}, "frame_hex": "000000677b22726573756c74223a7b22656e64706f696e7473223a5b7b226964223a22313244334b6f6f574b323663683835634c667a6a3655344d65676b5661476a705463656348726e4458317a654656334443796372222c22656e61626c6564223a747275657d5d7d7d" }'
[ "$(run_code "$R")" = "0" ] && ok "a derived id in an endpoint-list row, named by its seed, recomputes" || bad "a derived endpoint-list row id should pass: $(run "$R")"
R="$TMP/ipc-major-2"; make_ipc "$R" '{ "name": "major-2", "body": {"type": "hello_response", "ipc_version": {"major": 2, "minor": 0}, "transport_contract_version": "3.0", "peer": "p", "granted_capabilities": []}, "frame_hex": "000000857b2274797065223a2268656c6c6f5f726573706f6e7365222c226970635f76657273696f6e223a7b226d616a6f72223a322c226d696e6f72223a307d2c227472616e73706f72745f636f6e74726163745f76657273696f6e223a22332e30222c2270656572223a2270222c226772616e7465645f6361706162696c6974696573223a5b5d7d" }'
out="$(run "$R")"
[ "$(run_code "$R")" = "1" ] && [[ "$out" == *"speaks major 3"* ]] && ok "a hello_response at major 2 is refused" || bad "major 2 should be refused: $out"
R="$TMP/ipc-contract-2"; make_ipc "$R" '{ "name": "contract-2", "body": {"type": "hello_response", "ipc_version": {"major": 3, "minor": 0}, "transport_contract_version": "2.0", "peer": "p", "granted_capabilities": []}, "frame_hex": "000000857b2274797065223a2268656c6c6f5f726573706f6e7365222c226970635f76657273696f6e223a7b226d616a6f72223a332c226d696e6f72223a307d2c227472616e73706f72745f636f6e74726163745f76657273696f6e223a22322e30222c2270656572223a2270222c226772616e7465645f6361706162696c6974696573223a5b5d7d" }'
out="$(run "$R")"
[ "$(run_code "$R")" = "1" ] && [[ "$out" == *"transport_contract_version"* ]] && ok "a transport contract of 2.0 is refused" || bad "contract 2.0 should be refused: $out"
R="$TMP/ipc-close-2"; make_ipc "$R" '{ "name": "close-2", "body": {"type": "close", "code": "VersionIncompatible", "supported": [{"major": 2, "minor": 13}]}, "frame_hex": "000000527b2274797065223a22636c6f7365222c22636f6465223a2256657273696f6e496e636f6d70617469626c65222c22737570706f72746564223a5b7b226d616a6f72223a322c226d696e6f72223a31337d5d7d" }'
out="$(run "$R")"
[ "$(run_code "$R")" = "1" ] && [[ "$out" == *"names major 3 alone"* ]] && ok "a close supporting major 2 is refused" || bad "a major-2 close should be refused: $out"

# The ceiling: {"x":"<n A>"} is n + 8 bytes, so n = 131064 is exactly
# 131,072 and n = 131065 is one over.
big_hex() { python3 -c 'import sys; n=int(sys.argv[1]); b=b"{\"x\":\""+b"A"*n+b"\"}"; print((len(b).to_bytes(4,"big")+b).hex())' "$1"; }
big_a() { python3 -c 'import sys; print("A"*int(sys.argv[1]))' "$1"; }
R="$TMP/ipc-ceiling"; make_ipc "$R" "{ \"name\": \"ceiling\", \"body\": {\"x\": \"$(big_a 131064)\"}, \"frame_hex\": \"$(big_hex 131064)\" }"
[ "$(run_code "$R")" = "0" ] && ok "a body of exactly 131,072 bytes is legal" || bad "the ceiling itself should pass: $(run "$R" | head -3)"
R="$TMP/ipc-over"; make_ipc "$R" "{ \"name\": \"over\", \"body\": {\"x\": \"$(big_a 131065)\"}, \"frame_hex\": \"$(big_hex 131065)\" }"
out="$(run "$R")"
[ "$(run_code "$R")" = "1" ] && [[ "$out" == *"ceiling"* ]] && ok "a body one byte over the ceiling is refused" || bad "oversize should be refused: $(printf '%s' "$out" | head -3)"

# Zero length cannot come from an object ({} is two bytes), so the
# refusal is of a body that is not one -- the empty string included.
R="$TMP/ipc-zero"; make_ipc "$R" '{ "name": "empty", "body": "", "frame_hex": "00000000" }'
out="$(run "$R")"
[ "$(run_code "$R")" = "1" ] && [[ "$out" == *"not a JSON object"* ]] && ok "an empty (non-object) body is refused" || bad "empty body should be refused: $out"

R="$TMP/ipc-float"; make_ipc "$R" '{ "name": "float", "body": {"f": 1.5}, "frame_hex": "000000097b2266223a312e357d" }'
out="$(run "$R")"
[ "$(run_code "$R")" = "1" ] && [[ "$out" == *"float"* ]] && ok "a float in the body is refused: serde_json and Python format them differently" || bad "float should be refused: $out"

# 2^64 has no serde_json integer to be written as.
R="$TMP/ipc-bigint"; make_ipc "$R" '{ "name": "bigint", "body": {"n": 18446744073709551616}, "frame_hex": "0000001a7b226e223a31383434363734343037333730393535313631367d" }'
out="$(run "$R")"
[ "$(run_code "$R")" = "1" ] && [[ "$out" == *"i64/u64"* ]] && ok "an integer outside i64/u64 is refused" || bad "2^64 should be refused: $out"

# Both i64/u64 bounds, from both sides: the extremes serde_json writes as
# integers pass, and one past the lower bound is refused like 2^64.
R="$TMP/ipc-bounds"; make_ipc "$R" '{ "name": "u64-max", "body": {"n": 18446744073709551615}, "frame_hex": "0000001a7b226e223a31383434363734343037333730393535313631357d" },
        { "name": "i64-min", "body": {"n": -9223372036854775808}, "frame_hex": "0000001a7b226e223a2d393232333337323033363835343737353830387d" }'
[ "$(run_code "$R")" = "0" ] && ok "u64::MAX and i64::MIN are legal integers" || bad "the bounds themselves should pass: $(run "$R")"
R="$TMP/ipc-below"; make_ipc "$R" '{ "name": "below-i64", "body": {"n": -9223372036854775809}, "frame_hex": "0000001a7b226e223a2d393232333337323033363835343737353830397d" }'
out="$(run "$R")"
[ "$(run_code "$R")" = "1" ] && [[ "$out" == *"i64/u64"* ]] && ok "an integer below i64::MIN is refused" || bad "below i64::MIN should be refused: $out"

# -0 is a float to serde_json (written back as -0.0), and Python's int
# cannot tell it from 0 once parsed.
R="$TMP/ipc-negzero"; make_ipc "$R" '{ "name": "negzero", "body": {"n": -0}, "frame_hex": "000000077b226e223a307d" }'
out="$(run "$R")"
[ "$(run_code "$R")" = "1" ] && [[ "$out" == *"-0"* ]] && ok "-0 in a body is refused" || bad "-0 should be refused: $out"

# ── direct 3.0.0: every endpoint field is a derived id of 52 bytes ───────
# A copy of the real request-frame file, so the control is the frozen file
# itself and each mutation is one field of one vector.
make_direct() {
    local r="$1"
    mkdir -p "$r/fixtures/direct-v3" "$r/architecture/adr"
    for a in 0005 0030 0067; do : > "$r/architecture/adr/$a-x.md"; done
    cp "$SCRIPT_DIR/../../fixtures/direct-v3/direct-message-v2-frame.json" "$r/fixtures/direct-v3/f.json"
}
mutate_direct() {
    python3 -c "
import json,sys
p=sys.argv[1]; d=json.load(open(p)); v=d['vectors'][0]
exec(sys.argv[2])
json.dump(d, open(p,'w'))" "$1/fixtures/direct-v3/f.json" "$2"
}
R="$TMP/direct-ok"; make_direct "$R"
[ "$(run_code "$R")" = "0" ] && ok "the direct request vectors recompute in a sandbox" || bad "direct copy should pass: $(run "$R")"

R="$TMP/direct-key"; make_direct "$R"; mutate_direct "$R" "v['source_endpoint_test_key']='someone-else'"
out="$(run "$R")"
[ "$(run_code "$R")" = "1" ] && [[ "$out" == *"disagrees with its test key"* ]] \
    && ok "an endpoint id its test key does not derive is caught" || bad "a wrong test key should fail: $out"

R="$TMP/direct-51"; make_direct "$R"; mutate_direct "$R" "v['source_endpoint']=v['source_endpoint'][:51]; v.pop('source_endpoint_test_key')"
out="$(run "$R")"
[ "$(run_code "$R")" = "1" ] && [[ "$out" == *"exactly 52"* ]] \
    && ok "a 51-byte endpoint field is refused" || bad "51 bytes should be refused: $out"

R="$TMP/direct-label"; make_direct "$R"; mutate_direct "$R" "v['destination_endpoint']='a'*52; v.pop('destination_endpoint_test_key')"
out="$(run "$R")"
[ "$(run_code "$R")" = "1" ] && [[ "$out" == *"not a derived EndpointId"* ]] \
    && ok "a 52-byte label is refused as not derived" || bad "a label should be refused: $out"

# ── the endpoint directory: every entry a derived id its test key derives ─
# A copy of the real frame file, so the control is the frozen file itself
# and each mutation is one entry of the 32-entry vector.
make_directory() {
    local r="$1"
    mkdir -p "$r/fixtures/endpoints" "$r/architecture/adr"
    for a in 0031 0067; do : > "$r/architecture/adr/$a-x.md"; done
    cp "$SCRIPT_DIR/../../fixtures/endpoints/endpoint-directory-v1-frame.json" "$r/fixtures/endpoints/f.json"
}
mutate_directory() {
    python3 -c "
import json,sys
p=sys.argv[1]; d=json.load(open(p)); v=[x for x in d['vectors'] if x['name']=='largest-32-entries'][0]
exec(sys.argv[2])
json.dump(d, open(p,'w'))" "$1/fixtures/endpoints/f.json" "$2"
}
R="$TMP/dir-ok"; make_directory "$R"
[ "$(run_code "$R")" = "0" ] && ok "the directory vectors recompute in a sandbox" || bad "directory copy should pass: $(run "$R")"

R="$TMP/dir-key"; make_directory "$R"; mutate_directory "$R" "v['endpoints_test_keys'][3]='someone-else'"
out="$(run "$R")"
[ "$(run_code "$R")" = "1" ] && [[ "$out" == *"endpoints[3] disagrees with its test key"* ]] \
    && ok "a directory entry its test key does not derive is caught" || bad "a wrong entry key should fail: $out"

R="$TMP/dir-nokeys"; make_directory "$R"; mutate_directory "$R" "v['endpoints_test_keys'].pop()"
out="$(run "$R")"
[ "$(run_code "$R")" = "1" ] && [[ "$out" == *"one TEST-ONLY key per entry"* ]] \
    && ok "a directory vector naming fewer keys than entries is caught" || bad "a short key list should fail: $out"

R="$TMP/dir-label"; make_directory "$R"; mutate_directory "$R" "v['endpoints'][-1]='z'*52"
out="$(run "$R")"
[ "$(run_code "$R")" = "1" ] && [[ "$out" == *"not a derived EndpointId"* ]] \
    && ok "a 52-byte label entry is refused as not derived" || bad "a label entry should be refused: $out"

R="$TMP/dir-64"; make_directory "$R"; mutate_directory "$R" "v['endpoints'][-1]='z'*64"
out="$(run "$R")"
[ "$(run_code "$R")" = "1" ] && [[ "$out" == *"exactly 52"* ]] \
    && ok "a 64-byte entry, legal under the label grammar, is refused" || bad "64 bytes should be refused: $out"

R="$TMP/dir-dup"; make_directory "$R"; mutate_directory "$R" "v['endpoints'][1]=v['endpoints'][0]; v['endpoints_test_keys'][1]=v['endpoints_test_keys'][0]"
out="$(run "$R")"
[ "$(run_code "$R")" = "1" ] && [[ "$out" == *"duplicate entry"* ]] \
    && ok "a duplicate directory entry is refused" || bad "a duplicate should be refused: $out"

R="$TMP/dir-unsorted"; make_directory "$R"; mutate_directory "$R" "v['endpoints'].reverse(); v['endpoints_test_keys'].reverse()"
out="$(run "$R")"
[ "$(run_code "$R")" = "1" ] && [[ "$out" == *"not sorted"* ]] \
    && ok "an unsorted directory vector is refused" || bad "an unsorted list should be refused: $out"

# ── the real fixtures verify ─────────────────────────────────────────────
REAL="$(git -C "$SCRIPT_DIR" rev-parse --show-toplevel 2>/dev/null)"
if [ -n "$REAL" ]; then
    [ "$(run_code "$REAL")" = "0" ] && ok "the real frozen vectors recompute" || bad "real fixtures fail: $(run "$REAL")"
fi

# ── an unreadable file is a report line, and the run goes on ─────────────
R="$TMP/unreadable"; mkdir -p "$R/fixtures"
python3 -c "import sys; open(sys.argv[1], 'w').write('{\"vectors\": [], \"n\": ' + '9' * 5000 + '}')" "$R/fixtures/a-big-int.json"
printf '\xff\xfe{' > "$R/fixtures/b-not-utf8.json"
ln -s nowhere.json "$R/fixtures/c-dangling.json"
python3 -c "import sys; open(sys.argv[1], 'w').write('[' * 200000)" "$R/fixtures/d-deep.json"
out="$(run "$R")"
[ "$(run_code "$R")" = "1" ] && ok "unreadable files exit 1" || bad "unreadable files should exit 1: $out"
[[ "$out" != *Traceback* ]] && ok "  with no traceback" || bad "  a traceback escaped: $out"
[[ "$out" == *"a-big-int.json: unreadable"* && "$out" == *"b-not-utf8.json: unreadable"* ]] \
    && ok "  an over-long integer and a non-UTF-8 file each reported, the run going on" || bad "  not both reported: $out"
[[ "$out" == *"c-dangling.json: unreadable"* && "$out" == *"d-deep.json: unreadable"* ]] \
    && ok "  a dangling symlink and a too-deep nesting each reported too" || bad "  not reported: $out"

# ── gossipsub topic key: the wire topic is the contract ─────────────────
TOPIC_KEY="82695daad230a8a8ddb6e43aae1063e4f611ded53d710f48b2ed3d206211c3bc"
make_topic() {
    local r="$1" extra="$2"
    mkdir -p "$r/fixtures/gossipsub" "$r/architecture/adr"
    : > "$r/architecture/adr/0025-channel-id-topic-mapping.md"
    printf '{ "algorithm": { "id": "gossipsub-topic-key-v1" }, "adr": ["0025"], "vectors": [ { "name": "general", "channel_id": "general", "sha256": "%s"%s } ] }\n' \
        "$TOPIC_KEY" "$extra" > "$r/fixtures/gossipsub/topic.json"
}
R="$TMP/topic-ok"; make_topic "$R" ", \"wire_topic\": \"$TOPIC_KEY\""
[ "$(run_code "$R")" = "0" ] && ok "a topic key with its wire_topic recomputes and passes" || bad "the wire topic should pass: $(run "$R")"
R="$TMP/topic-upper"; make_topic "$R" ", \"wire_topic\": \"$(printf '%s' "$TOPIC_KEY" | tr 'a-f' 'A-F')\""
out="$(run "$R")"
[ "$(run_code "$R")" = "1" ] && [[ "$out" == *"wire_topic disagrees"* ]] && ok "an upper-case wire_topic is refused: the spelling is the contract" || bad "upper-case wire_topic should fail: $out"
R="$TMP/topic-missing"; make_topic "$R" ""
out="$(run "$R")"
[ "$(run_code "$R")" = "1" ] && [[ "$out" == *"wire_topic is missing"* ]] && ok "a topic key without wire_topic is refused" || bad "a missing wire_topic should fail: $out"

# ── the contact card: a vector is what it says it is ─────────────────────
# Each test-key signature is recomputed from the seed over the bytes
# `signed_over` names, so a malformed vector cannot fail on a signature
# nobody made; the small-order vector's R is of prime order and OpenSSL's
# cofactorless verify accepts it, which is what makes the strict rule on
# the key the one refusing it; and every other field a vector states
# (its canonical bytes, its public key, its fingerprint, its photo's size)
# is recomputed, each case below changing one and expecting its report.
CARD="$SCRIPT_DIR/../../fixtures/human-chat-v2/human-chat-v2-contact-card.json"
make_card() {
    local r="$1"
    mkdir -p "$r/fixtures/human-chat-v2" "$r/architecture/adr"
    for n in 0059 0061 0063; do : > "$r/architecture/adr/$n-card.md"; done
    cp "$CARD" "$r/fixtures/human-chat-v2/card.json"
}
R="$TMP/card-ok"; make_card "$R"
[ "$(run_code "$R")" = "0" ] && ok "the frozen card vectors recompute" || bad "the card vectors should pass: $(run "$R")"
R="$TMP/card-resigned"; make_card "$R"
python3 -c "
import json,sys
p=sys.argv[1]; d=json.load(open(p)); v={x['name']:x for x in d['vectors']}
v['valid-minimal']['envelope']['card']['signature']=v['signed-for-another-peer-id']['envelope']['card']['signature']
json.dump(d, open(p,'w'))" "$R/fixtures/human-chat-v2/card.json"
out="$(run "$R")"
[ "$(run_code "$R")" = "1" ] && [[ "$out" == *"not the test-only key's over the bytes signed_over names"* ]] && ok "a card signature over other bytes than signed_over names is refused" || bad "a re-signed card should fail: $out"
R="$TMP/card-lax"; make_card "$R"
python3 -c "
import json,sys
p=sys.argv[1]; d=json.load(open(p)); v={x['name']:x for x in d['vectors']}
v['small-order-identity-key']['signer']['lax_verifies']=False
json.dump(d, open(p,'w'))" "$R/fixtures/human-chat-v2/card.json"
out="$(run "$R")"
[ "$(run_code "$R")" = "1" ] && [[ "$out" == *"OpenSSL's verify says True"* ]] && ok "the small-order card's lax verification is recomputed" || bad "a wrong lax_verifies should fail: $out"
R="$TMP/card-verdict"; make_card "$R"
python3 -c "
import json,sys
p=sys.argv[1]; d=json.load(open(p)); v={x['name']:x for x in d['vectors']}
v['small-order-identity-key']['valid']=True; v['small-order-identity-key']['rule']=None
json.dump(d, open(p,'w'))" "$R/fixtures/human-chat-v2/card.json"
out="$(run "$R")"
[ "$(run_code "$R")" = "1" ] && [[ "$out" == *"small-order-identity-key]: DRIFT in valid"* ]] && ok "a small-order key is refused by strict verification" || bad "the small-order card should be malformed: $out"

R="$TMP/card-bytes"; make_card "$R"
python3 -c "
import json,sys
p=sys.argv[1]; d=json.load(open(p)); v={x['name']:x for x in d['vectors']}
v['valid-minimal']['canonical_bytes_hex']=v['valid-minimal']['canonical_bytes_hex'][:-1]+'0'
json.dump(d, open(p,'w'))" "$R/fixtures/human-chat-v2/card.json"
out="$(run "$R")"
[ "$(run_code "$R")" = "1" ] && [[ "$out" == *"canonical_bytes_hex is not the receiver's canonical bytes"* ]] && ok "a changed canonical_bytes_hex is refused" || bad "a changed canonical_bytes_hex is refused: $out"
R="$TMP/card-pub"; make_card "$R"
python3 -c "
import json,sys
p=sys.argv[1]; d=json.load(open(p)); v={x['name']:x for x in d['vectors']}
v['valid-minimal']['signer']['public_key_base64']=v['small-order-identity-key']['envelope']['card']['identity_key']
json.dump(d, open(p,'w'))" "$R/fixtures/human-chat-v2/card.json"
out="$(run "$R")"
[ "$(run_code "$R")" = "1" ] && [[ "$out" == *"the signer's public key is not its test-only seed's"* ]] && ok "a public key that is not the seed's is refused" || bad "a public key that is not the seed's is refused: $out"
R="$TMP/card-fp"; make_card "$R"
python3 -c "
import json,sys
p=sys.argv[1]; d=json.load(open(p)); v={x['name']:x for x in d['vectors']}
v['valid-at-the-bounds']['signer']['fingerprint_hex']='0'*16
json.dump(d, open(p,'w'))" "$R/fixtures/human-chat-v2/card.json"
out="$(run "$R")"
[ "$(run_code "$R")" = "1" ] && [[ "$out" == *"fingerprint_hex is not the first 8 bytes"* ]] && ok "a wrong fingerprint is refused" || bad "a wrong fingerprint is refused: $out"
R="$TMP/card-pixels"; make_card "$R"
python3 -c "
import json,sys
p=sys.argv[1]; d=json.load(open(p)); v={x['name']:x for x in d['vectors']}
v['valid-at-the-bounds']['photo_pixels']=[255,256]
json.dump(d, open(p,'w'))" "$R/fixtures/human-chat-v2/card.json"
out="$(run "$R")"
[ "$(run_code "$R")" = "1" ] && [[ "$out" == *"photo_pixels is not the PNG's IHDR size"* ]] && ok "a wrong photo size is refused" || bad "a wrong photo size is refused: $out"
R="$TMP/card-so-point"; make_card "$R"
python3 -c "
import json,sys
p=sys.argv[1]; d=json.load(open(p)); v={x['name']:x for x in d['vectors']}
v['small-order-identity-key']['signer']['small_order_public_key_hex']=v['valid-minimal']['signer']['test_only_seed_hex']
json.dump(d, open(p,'w'))" "$R/fixtures/human-chat-v2/card.json"
out="$(run "$R")"
[ "$(run_code "$R")" = "1" ] && [[ "$out" == *"is not a small-order point"* ]] && ok "a small-order signer whose key is not small order is refused" || bad "a small-order signer whose key is not small order is refused: $out"
R="$TMP/card-so-key"; make_card "$R"
python3 -c "
import json,sys
p=sys.argv[1]; d=json.load(open(p)); v={x['name']:x for x in d['vectors']}
v['small-order-identity-key']['signer']['small_order_public_key_hex']='0100000000000000000000000000000000000000000000000000000000000000'
json.dump(d, open(p,'w'))" "$R/fixtures/human-chat-v2/card.json"
out="$(run "$R")"
[ "$(run_code "$R")" = "1" ] && [[ "$out" == *"the card's identity_key is not the small-order key"* ]] && ok "a small-order signer naming another key than the card's is refused" || bad "a small-order signer naming another key than the card's is refused: $out"
R="$TMP/card-so-r"; make_card "$R"
python3 -c "
import json,sys
p=sys.argv[1]; d=json.load(open(p)); v={x['name']:x for x in d['vectors']}
c=v['small-order-identity-key']['envelope']['card']; c['signature']='AQAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=='
json.dump(d, open(p,'w'))" "$R/fixtures/human-chat-v2/card.json"
out="$(run "$R")"
[ "$(run_code "$R")" = "1" ] && [[ "$out" == *"R is small order too"* ]] && ok "a small-order card whose R is small order too is refused" || bad "a small-order card whose R is small order too is refused: $out"
R="$TMP/card-signer"; make_card "$R"
python3 -c "
import json,sys
p=sys.argv[1]; d=json.load(open(p)); v={x['name']:x for x in d['vectors']}
v['valid-minimal']['signer']={}
json.dump(d, open(p,'w'))" "$R/fixtures/human-chat-v2/card.json"
out="$(run "$R")"
[ "$(run_code "$R")" = "1" ] && [[ "$out" == *"signer names neither"* ]] && ok "a vector with no signer is refused" || bad "a vector with no signer is refused: $out"

R="$TMP/card-construct"; make_card "$R"
python3 -c "
import json,sys
p=sys.argv[1]; d=json.load(open(p)); v={x['name']:x for x in d['vectors']}
v['signature-small-order-r']['signer']['constructed']='something-else'
json.dump(d, open(p,'w'))" "$R/fixtures/human-chat-v2/card.json"
out="$(run "$R")"
[ "$(run_code "$R")" = "1" ] && [[ "$out" == *"is not a construction this verifier knows"* ]] && ok "an unknown signature construction is refused" || bad "an unknown signature construction is refused: $out"
R="$TMP/card-construct-lax"; make_card "$R"
python3 -c "
import json,sys
p=sys.argv[1]; d=json.load(open(p)); v={x['name']:x for x in d['vectors']}
v['signature-small-order-r']['signer']['lax_verifies']=False
json.dump(d, open(p,'w'))" "$R/fixtures/human-chat-v2/card.json"
out="$(run "$R")"
[ "$(run_code "$R")" = "1" ] && [[ "$out" == *"OpenSSL's verify says True"* ]] && ok "a constructed card's lax verification is recomputed" || bad "a constructed card's lax verification is recomputed: $out"
R="$TMP/card-construct-swap"; make_card "$R"
python3 -c "
import json,sys
p=sys.argv[1]; d=json.load(open(p)); v={x['name']:x for x in d['vectors']}
v['signature-non-canonical-s']['signer']['constructed']='small-order-r'
json.dump(d, open(p,'w'))" "$R/fixtures/human-chat-v2/card.json"
out="$(run "$R")"
[ "$(run_code "$R")" = "1" ] && [[ "$out" == *"not the small-order-r construction from the test-only key's"* ]] && ok "a constructed signature that is not its construction is refused" || bad "a constructed signature that is not its construction is refused: $out"

# The S-plus-order bound cannot be reached through any fixture (an honest
# S lands there with probability about 2^-126), so it is handed an S.
bound_out="$(python3 - "$CHECK" <<'PY' 2>&1
import importlib.util, sys
spec = importlib.util.spec_from_file_location("v", sys.argv[1])
v = importlib.util.module_from_spec(spec)
spec.loader.exec_module(v)
assert v._s_plus_order(0) == v._ED_L
try:
    v._s_plus_order(2**253 - v._ED_L)
except ValueError as e:
    print(e)
PY
)"
[[ "$bound_out" == *"S plus the group order reaches 2^253"* ]] && ok "S plus the group order at 2^253 is refused" || bad "the 2^253 bound: $bound_out"

# ── a real file copied, with its ADR anchors, to mutate one rule at a time ─
FIX="$SCRIPT_DIR/../../fixtures"
copy_fixture() {
    local r="$1" rel="$2"
    mkdir -p "$r/fixtures/$(dirname "$rel")" "$r/architecture/adr"
    cp "$FIX/$rel" "$r/fixtures/$rel"
    python3 -c "
import json,sys
for n in json.load(open(sys.argv[1])).get('adr', []):
    open(sys.argv[2] + '/' + n + '-anchor.md', 'w').close()" "$FIX/$rel" "$r/architecture/adr"
}
# Edit vector NAME of the copied file with a python statement over `v`.
mutate() {
    python3 -c "
import json,sys,hashlib
p=sys.argv[1]; d=json.load(open(p)); v={x['name']:x for x in d['vectors']}[sys.argv[2]]
exec(sys.argv[3])
json.dump(d, open(p,'w'))" "$@"
}

# ── an EndpointId vector's stated seed is its key's ──────────────────────
EID="endpoints/endpoint-id-derivation-v2.json"
R="$TMP/eid-ok"; copy_fixture "$R" "$EID"
[ "$(run_code "$R")" = "0" ] && ok "the EndpointId vectors recompute, seeds included" || bad "the copy should pass: $(run "$R")"
R="$TMP/eid-seed"; copy_fixture "$R" "$EID"
mutate "$R/fixtures/$EID" derive-seed-0x01-repeated "v['seed_hex']='02'*32"
out="$(run "$R")"
[ "$(run_code "$R")" = "1" ] && [[ "$out" == *"not the stated TEST-ONLY seed's"* ]] && ok "a seed that does not give the stated key is refused" || bad "a drifted seed should fail: $out"
R="$TMP/eid-preimage"; copy_fixture "$R" "$EID"
# Seed, key and id all agree with each other; only the preimage differs.
mutate "$R/fixtures/$EID" derive-seed-sha256-of-interweave-endpoint-id-vector-1 "
import importlib.util
s=importlib.util.spec_from_file_location('c','$CHECK'); c=importlib.util.module_from_spec(s); s.loader.exec_module(c)
seed=hashlib.sha256(b'another preimage').digest(); key=c._ed25519_public_key(seed)
v['seed_hex']=seed.hex(); v['public_key_hex']=key.hex(); v['expected_endpoint_id']=c._base58btc(c.ENDPOINT_ID_DERIVED_PREFIX+key)"
out="$(run "$R")"
[ "$(run_code "$R")" = "1" ] && [[ "$out" == *"seed is not SHA-256 of"* ]] && ok "a hashed seed whose preimage is not the stated one is refused" || bad "a wrong preimage should fail: $out"

# ── config cross-field: each entry rule refuses on its own ───────────────
# The real file's `minimal-valid`, broken one rule at a time: each must
# drift from its stored `valid: true`, so deleting a rule fails its case.
CFG="config/config-v2-cross-field.json"
R="$TMP/cfg-ok"; copy_fixture "$R" "$CFG"
[ "$(run_code "$R")" = "0" ] && ok "the config vectors recompute" || bad "the copy should pass: $(run "$R")"
cfg_refuses() {
    local label="$1" edit="$2"
    R="$TMP/cfg-$label"; copy_fixture "$R" "$CFG"
    mutate "$R/fixtures/$CFG" minimal-valid "e=v['config']['endpoints']['entries']; $edit"
    out="$(run "$R")"
    [ "$(run_code "$R")" = "1" ] && [[ "$out" == *"minimal-valid"* ]] && ok "an entry with $label is refused" || bad "an entry with $label should be refused: $out"
}
cfg_refuses "the retired id member" "e[0]['id']='human'"
# A derived id with another suffix: its stem would pass, only the name's
# shape refuses it.
cfg_refuses "a key that is no EndpointId file name" "e[0]['key']=e[0]['key'][:-4]+'.pem'"
cfg_refuses "a key whose stem is no derived id" "e[0]['key']='12D3KooW'+'z'*44+'.key'"
cfg_refuses "an alias outside the grammar" "e[0]['alias']='Human'"
cfg_refuses "an alias taken" "e[1]['alias']='human'"
# No vector holds a policy of another shape, so only these cases keep the
# shape rule: one direction each, as the rule is checked per direction.
cfg_refuses "an inbound policy of an unknown shape" "e[0]['inbound']={'allow':[]}"
cfg_refuses "an outbound policy of an unknown shape" "e[0]['outbound']='deny_all'"

# ── usage ────────────────────────────────────────────────────────────────
[ "$(run_code "$TMP/nothing-here")" = "2" ] && ok "a missing fixtures/ exits 2" || bad "missing tree should exit 2"
help_out="$(python3 "$CHECK" --help 2>/dev/null)"
[[ "$help_out" == *"frozen conformance vector"* ]] && ok "--help prints the help block" || bad "--help should print help"

printf '\n'
if [ "$fail" -gt 0 ]; then
    printf 'test_verify_fixture_vectors: %d passed, %d FAILED.\n' "$pass" "$fail" >&2
    exit 1
fi
printf 'test_verify_fixture_vectors: OK — all %d assertions passed.\n' "$pass"
