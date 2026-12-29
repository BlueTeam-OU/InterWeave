#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
# Copyright 2026 Andrea Benetton
# tools/checks/verify_fixture_vectors.py
#
# >>> help
# Recompute every frozen conformance vector under fixtures/ from its
# declared algorithm and compare it to the stored value.
#
#   tools/checks/verify_fixture_vectors.py
#   tools/checks/verify_fixture_vectors.py --root <dir>
#
# A frozen vector nobody recomputes is a number in a file. These vectors
# are what independent implementations agree on, so a silent drift — a
# domain prefix edited, a length field widened, a canonicalization
# "clarified" — is a protocol break that no test would otherwise catch.
# The check exists so that changing a vector requires deciding to change
# it (AGENTS.md §9, ADR-0049).
#
# A fixture file declares `algorithm.id`; this script implements that id
# independently, from the specification rather than from the fixture. An
# unknown id is a FAILURE, not a skip: a vector file that nothing can
# verify is exactly the case this guards against.
#
# Vectors carrying `frozen_by` are goldens re-frozen by an ADR. Their
# hashes are additionally required to be distinct from every other vector
# in the file, because collisions between the edge cases are the bug the
# edge cases exist to catch.
#
# PROSE COPIES are checked too. A golden is quoted in documents as well as
# stored here — ADR-0047 lists the re-frozen values, ENDPOINTS.md shows
# one inline, testing.md cites it in a conformance list. Only the vector
# file is recomputed, so a legitimate re-freeze would leave those copies
# confidently wrong in the documents a reader trusts most. Any file
# quoting a 64-hex value within a few lines of a golden's own inputs must
# quote a value this fixture actually holds.
#
# Options:
#   --root <dir>   verify this repository instead of the one containing
#                  this script
#   -h, --help     this text
#
# Exit codes:
#   0  every vector recomputes to its stored value
#   1  a vector drifted, or a file declares an algorithm this cannot verify
#   2  invocation problem, or fixtures/ is missing
# <<< help

import base64
import hashlib
import json
import pathlib
import re
import sys

HELP_RE = re.compile(r"^# >>> help$(.*?)^# <<< help$", re.M | re.S)

problems: list[str] = []


def report(msg: str) -> None:
    problems.append(msg)
    print(msg)


def show_help() -> None:
    src = pathlib.Path(__file__).read_text(encoding="utf-8")
    m = HELP_RE.search(src)
    for line in (m.group(1) if m else "").splitlines():
        print(line[2:] if line.startswith("# ") else line.lstrip("#"))


# --- algorithms -----------------------------------------------------------
# Implemented from architecture/contracts/ENDPOINTS.md, deliberately NOT
# from the fixture's own description: a verifier that reads its rule from
# the artifact it checks proves nothing.

DIRECT_CONTENT_FINGERPRINT_V1_DOMAIN = b"interweave/direct-content-fingerprint/v1\x00"


def direct_content_fingerprint_v1(vector: dict) -> str:
    media = vector.get("media_type")
    payload = bytes.fromhex(vector.get("payload_hex", ""))

    buf = DIRECT_CONTENT_FINGERPRINT_V1_DOMAIN
    if media is None:
        buf += b"\x00"
    else:
        m = media.encode("ascii")
        if not 1 <= len(m) <= 128:
            raise ValueError(
                f"media type is {len(m)} bytes; the contract allows 1..128, "
                "and empty is invalid rather than absent"
            )
        buf += b"\x01" + len(m).to_bytes(2, "big") + m
    buf += len(payload).to_bytes(4, "big") + payload
    return hashlib.sha256(buf).hexdigest()


# The TEST-ONLY endpoint keys the direct vectors name (tests/support's
# `endpoint_keys`): seed SHA-256(domain || name), public by construction.
# Restated here from that module's rule rather than read from a fixture,
# and the Rust suites check the same ids against `endpoint_id(name)`.
TEST_ONLY_ENDPOINT_KEY_DOMAIN = b"interweave/test-only/endpoint-key/v1\x00"

# DIRECT.md §Request on /interweave/direct/3.0.0: an endpoint field is the
# 52-byte text of a derived EndpointId, or 0 for the destination alone.
DIRECT_ENDPOINT_FIELD_BYTES = 52


# The preimage of each `derive-seed-sha256-of-…` vector's seed in
# fixtures/endpoints/endpoint-id-derivation-v2.json, which the vector's name
# only paraphrases.
ENDPOINT_ID_SEED_PREIMAGES = {
    "derive-seed-sha256-of-interweave-endpoint-id-vector-1": b"interweave endpoint-id vector 1",
}


def _ed25519_public_key(seed: bytes) -> bytes:
    """The Ed25519 public key of a 32-byte seed."""
    try:
        from cryptography.hazmat.primitives import serialization
        from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey
    except ImportError as e:  # pragma: no cover - environment problem, not drift
        raise RuntimeError(f"python3 cryptography is required to verify this vector: {e}") from e
    if len(seed) != 32:
        raise ValueError(f"seed is {len(seed)} bytes; an Ed25519 seed is exactly 32")
    return Ed25519PrivateKey.from_private_bytes(seed).public_key().public_bytes(
        serialization.Encoding.Raw, serialization.PublicFormat.Raw
    )


def _test_only_endpoint_id(name: str) -> str:
    try:
        from cryptography.hazmat.primitives import serialization
        from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey
    except ImportError as e:  # pragma: no cover - environment problem, not drift
        raise RuntimeError(f"python3 cryptography is required to verify this vector: {e}") from e
    seed = hashlib.sha256(TEST_ONLY_ENDPOINT_KEY_DOMAIN + name.encode("utf-8")).digest()
    public = Ed25519PrivateKey.from_private_bytes(seed).public_key().public_bytes(
        serialization.Encoding.Raw, serialization.PublicFormat.Raw
    )
    return _base58btc(ENDPOINT_ID_DERIVED_PREFIX + public)


def _direct_endpoint(vector: dict, field: str) -> bytes:
    """One endpoint field of a direct vector, checked, as its wire bytes.

    The directory frame's entries are judged by this too, each as a field
    `endpoints[<n>]` naming its key in `endpoints_test_keys`.

    The id must be a derived one of exactly 52 bytes, and when the vector
    names the test-only key it came from (`<field>_test_key`) it must be
    the id that key derives: so a vector's id is recomputed, never only
    copied into the frame.
    """
    text = vector[field]
    raw = text.encode("ascii")
    if len(raw) != DIRECT_ENDPOINT_FIELD_BYTES:
        raise ValueError(f"{field} is {len(raw)} bytes; an endpoint field is exactly 52")
    if not endpoint_id_derivation_v2({"text": text})["valid"]:
        raise ValueError(f"{field} {text!r} is not a derived EndpointId")
    key_name = vector.get(f"{field}_test_key")
    if key_name is not None and _test_only_endpoint_id(key_name) != text:
        raise ValueError(
            f"{field} disagrees with its test key {key_name!r}: stored {text}, "
            f"derived {_test_only_endpoint_id(key_name)}"
        )
    return raw


def direct_message_v2_frame(vector: dict) -> str:
    """Encode one DirectMessageV2 request frame, returning hex.

    From architecture/transport/libp2p/DIRECT.md §Request. Multi-byte
    integers are big-endian, which that document pins explicitly — it did
    not until these vectors forced the question, and the answer had to
    match the IPC length prefix and the content fingerprint or the three
    would disagree about the same repository's byte order. On 3.0.0 each
    endpoint field is a derived id of 52 bytes, the destination's 0 the
    default selector.
    """
    mid = bytes.fromhex(vector["message_id"])
    if len(mid) != 16:
        raise ValueError(f"message_id is {len(mid)} bytes; the frame carries exactly 16 (128 bits)")

    out = mid + int(vector["sent_at_ms"]).to_bytes(8, "big")

    src = _direct_endpoint(vector, "source_endpoint")
    out += bytes([len(src)]) + src

    dst_b = (
        _direct_endpoint(vector, "destination_endpoint")
        if vector.get("destination_endpoint") is not None
        else b""
    )
    out += bytes([len(dst_b)]) + dst_b

    media = vector.get("media_type")
    media_b = media.encode("ascii") if media is not None else b""
    if media is not None and not 1 <= len(media_b) <= 128:
        raise ValueError("a present media type is 1..128 bytes; empty is absence, not a value")
    out += bytes([len(media_b)]) + media_b

    payload = bytes.fromhex(vector.get("payload_hex", ""))
    out += len(payload).to_bytes(4, "big") + payload

    # `frame_len` is stored beside `frame_hex` as a reader convenience, so
    # it is recomputed too. A stored number nobody checks is the exact
    # thing this script exists to prevent — and a length that disagrees
    # with its own frame is the most quietly misleading kind, because the
    # frame stays correct while the documentation of it does not.
    stated_len = vector.get("frame_len")
    if stated_len is not None and stated_len != len(out):
        raise ValueError(f"frame_len disagrees: stored {stated_len}, computed {len(out)}")
    return out.hex()


def direct_response_v2_frame(vector: dict) -> str:
    """Encode one AcceptedV2 or RejectedV2 response, returning hex.

    From architecture/transport/libp2p/DIRECT.md §Response byte layout.
    The reason numbering is read from schemas/direct/reject-reason's
    enum, in order from 1, which is how that section defines it. It is
    never read from the vector file: a verifier that took the numbering
    from the artifact it checks would agree with any renumbering.
    """
    mid = bytes.fromhex(vector["message_id"])
    if len(mid) != 16:
        raise ValueError(f"message_id is {len(mid)} bytes; the response echoes exactly 16")
    kind = vector["kind"]
    if kind == "accepted":
        resolved = _direct_endpoint(vector, "resolved_destination_endpoint")
        out = b"\x01" + mid + bytes([len(resolved)]) + resolved
        # DIRECT.md §Response byte layout: every legal AcceptedV2 is 70.
        if len(out) != 70:
            raise ValueError(f"an AcceptedV2 is {len(out)} bytes; every legal one is 70")
    elif kind == "rejected":
        schema = pathlib.Path(__file__).resolve().parent.parent.parent / (
            "architecture/contracts/schemas/direct/reject-reason.schema.json"
        )
        reasons = json.loads(schema.read_text(encoding="utf-8"))["enum"]
        out = b"\x02" + mid + bytes([reasons.index(vector["reason"]) + 1])
    else:
        raise ValueError(f"unknown response kind '{kind}'")
    stated_len = vector.get("frame_len")
    if stated_len is not None and stated_len != len(out):
        raise ValueError(f"frame_len disagrees: stored {stated_len}, computed {len(out)}")
    return out.hex()


def endpoint_directory_v1_frame(vector: dict) -> str:
    """Encode one /interweave/endpoints/2.0.0 frame, returning hex.

    From architecture/transport/libp2p/ENDPOINTS.md §Endpoint directory
    protocol. One algorithm covers the request and both response shapes
    because they share a wire and a byte order, and `kind` says which.
    The layout was conceptual — field names and widths, no bytes — until
    this fixture forced the pin, exactly as the direct frame did.

    Every entry is a derived EndpointId of 52 bytes (ADR-0067), named by
    the TEST-ONLY key it came from in `endpoints_test_keys`, one name per
    entry in the entries' order, and recomputed from it as a direct
    vector's `<field>_test_key` is. The list is sorted and unique: the
    sender sorts it (ENDPOINTS.md), so a vector of what a sender writes is
    sorted, and a duplicate is a frame no receiver accepts.
    """
    kind = vector["kind"]
    if kind == "request":
        out = b"\x01"
    elif kind == "refused":
        reason = int(vector["reason"])
        if reason not in (1, 2, 3):
            raise ValueError(f"refusal reason {reason} is not one of 1 overloaded, 2 unauthorized, 3 unavailable")
        out = b"\x02" + bytes([reason])
    elif kind == "directory":
        out = b"\x01" + int(vector["generated_at_ms"]).to_bytes(8, "big")
        out += int(vector["ttl_ms"]).to_bytes(4, "big")
        endpoints = vector["endpoints"]
        if len(endpoints) > 32:
            raise ValueError(f"{len(endpoints)} entries; the frame carries at most 32")
        keys = vector.get("endpoints_test_keys")
        if endpoints and (
            not isinstance(keys, list)
            or len(keys) != len(endpoints)
            or not all(isinstance(k, str) for k in keys)
        ):
            raise ValueError(
                "endpoints_test_keys names one TEST-ONLY key per entry, in the entries' order"
            )
        if len(set(endpoints)) != len(endpoints):
            raise ValueError("a duplicate entry; no receiver accepts the frame")
        if [e.encode("ascii") for e in endpoints] != sorted(e.encode("ascii") for e in endpoints):
            raise ValueError("the entries are not sorted; the sender sorts them (ENDPOINTS.md)")
        out += bytes([len(endpoints)])
        for n, endpoint in enumerate(endpoints):
            field = f"endpoints[{n}]"
            # 52 bytes, a 2.0.0 entry's length, is the direct field's
            # rule, refused inside `_direct_endpoint`.
            b = _direct_endpoint({field: endpoint, f"{field}_test_key": keys[n]}, field)
            out += bytes([len(b)]) + b
    else:
        raise ValueError(f"unknown frame kind {kind!r}")

    stated_len = vector.get("frame_len")
    if stated_len is not None and stated_len != len(out):
        raise ValueError(f"frame_len disagrees: stored {stated_len}, computed {len(out)}")
    return out.hex()


def broadcast_message_v1_frame(vector: dict) -> str:
    """Encode one BroadcastMessageV1 envelope, returning hex.

    From architecture/transport/libp2p/PUBSUB.md §Envelope. The same
    big-endian discipline as the direct frame, and the same two absences:
    `media_type_len = 0` is ABSENCE rather than an empty string, and a
    `payload_len` of zero is still written.

    Two differences from `DirectMessageV2`, both deliberate. There are no
    endpoint fields, because ADR-0030 keeps EndpointId out of broadcast
    entirely. And there is a leading `version` byte, because direct takes
    its version from the negotiated protocol name `/interweave/direct/
    3.0.0` while a GossipSub topic negotiates nothing — the envelope is
    the only place a broadcast reader can learn what it is holding.
    """
    version = int(vector["version"])
    if version != 1:
        raise ValueError(f"version is {version}; BroadcastMessageV1 frames are version 1")
    out = bytes([version])

    mid = bytes.fromhex(vector["message_id"])
    if len(mid) != 16:
        raise ValueError(f"message_id is {len(mid)} bytes; the envelope carries exactly 16 (128 bits)")
    out += mid

    sent_at = int(vector["sent_at_ms"])
    if not 0 <= sent_at < 2**64:
        raise ValueError(f"sent_at_ms {sent_at} does not fit the u64 the wire carries")
    out += sent_at.to_bytes(8, "big")

    media = vector.get("media_type")
    media_b = media.encode("ascii") if media is not None else b""
    if media is not None and not 1 <= len(media_b) <= 128:
        raise ValueError("a present media type is 1..128 bytes; empty is absence, not a value")
    out += bytes([len(media_b)]) + media_b

    payload = bytes.fromhex(vector.get("payload_hex", ""))
    out += len(payload).to_bytes(4, "big") + payload

    # Recomputed for the same reason the direct frame recomputes it: a
    # stored length nobody checks is what this script exists to prevent.
    stated_len = vector.get("frame_len")
    if stated_len is not None and stated_len != len(out):
        raise ValueError(f"frame_len disagrees: stored {stated_len}, computed {len(out)}")
    return out.hex()


def _base58btc(data: bytes) -> str:
    alphabet = "123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz"
    n = int.from_bytes(data, "big")
    out = ""
    while n:
        n, r = divmod(n, 58)
        out = alphabet[r] + out
    # Every leading ZERO BYTE encodes as a leading '1'. The identity
    # multihash prefix is 0x00, so dropping this loses the '1' that
    # begins every Ed25519 PeerId — a mistake that produces a
    # plausible-looking value, which is the dangerous kind.
    return "1" * (len(data) - len(data.lstrip(b"\x00"))) + out


def ed25519_bip39_entropy_v1(vector: dict) -> str:
    """entropy -> Ed25519 public key -> libp2p PeerId.

    From architecture/contracts/IDENTITY-RECOVERY.md. The entropy IS the
    Ed25519 secret seed: no PBKDF2, no passphrase, no further KDF. That
    is the single most important property to keep verified, because a
    wallet-style derivation would also produce a valid-looking PeerId —
    just not the right one, and not recoverable by anyone else.
    """
    try:
        from cryptography.hazmat.primitives import serialization
        from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey
    except ImportError as e:  # pragma: no cover - environment problem, not drift
        raise RuntimeError(f"python3 cryptography is required to verify this vector: {e}") from e

    entropy = bytes.fromhex(vector["entropy_hex"])
    if len(entropy) != 32:
        raise ValueError(f"entropy is {len(entropy)} bytes; this format is exactly 32 (256 bits)")

    # Word indexes are checked here too: entropy || 8-bit checksum, split
    # into 24 eleven-bit indexes. Resolving them to words needs the
    # 2048-word list, which is not vendored for one vector.
    checksum = hashlib.sha256(entropy).digest()[0]
    bits = "".join(f"{b:08b}" for b in entropy) + f"{checksum:08b}"
    indexes = [int(bits[i * 11:(i + 1) * 11], 2) for i in range(24)]
    stated = vector.get("word_indexes")
    if stated is not None and stated != indexes:
        raise ValueError(f"word indexes disagree: stored {stated[:3]}…{stated[-1]}, computed {indexes[:3]}…{indexes[-1]}")

    public = Ed25519PrivateKey.from_private_bytes(entropy).public_key().public_bytes(
        serialization.Encoding.Raw, serialization.PublicFormat.Raw
    )
    stated_pub = vector.get("ed25519_public_key_hex")
    if stated_pub is not None and stated_pub != public.hex():
        raise ValueError(f"public key disagrees: stored {stated_pub}, computed {public.hex()}")

    protobuf = bytes([0x08, 0x01, 0x12, len(public)]) + public
    return _base58btc(bytes([0x00, len(protobuf)]) + protobuf)


def _base58btc_decode(text: str) -> bytes:
    """Inverse of _base58btc. Needed because a PeerId reaches a fixture in
    its printable form, while every derivation that consumes one hashes
    `PeerId::to_bytes()` — the raw multihash. Decoding here rather than
    storing the bytes alongside keeps one source of truth per vector: a
    stored byte copy could drift from the printable form it claims to be.
    """
    alphabet = "123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz"
    n = 0
    for ch in text:
        i = alphabet.find(ch)
        if i < 0:
            raise ValueError(f"'{ch}' is not a base58btc character")
        n = n * 58 + i
    body = n.to_bytes((n.bit_length() + 7) // 8, "big") if n else b""
    # Leading '1's are leading zero bytes; int arithmetic discards them,
    # and the identity-multihash prefix 0x00 is exactly one of them.
    return b"\x00" * (len(text) - len(text.lstrip("1"))) + body


GOSSIPSUB_MESSAGE_ID_V1_DOMAIN = b"interweave/gossipsub-message-id/v1\x00"
TOPIC_KEY_V1_DOMAIN = b"interweave/topic/v1\x00"
KAD_NETWORK_V1_DOMAIN = b"interweave/kad-network/v1\x00"


def gossipsub_message_id_v1(vector: dict) -> str:
    """From architecture/transport/libp2p/PUBSUB.md §Mesh-level message identity.

    Binds the authenticated source PeerId and the GossipSub WIRE sequence
    number, never the application envelope `message_id` — ADR-0004 makes
    keying mesh duplicate suppression on that envelope field illegal,
    because two publishers may legitimately choose the same 128 bits.
    """
    source = _base58btc_decode(vector["peer_id"])
    seq = int(vector["sequence_number"])
    if not 0 <= seq < 2**64:
        raise ValueError(f"sequence_number {seq} does not fit the u64 the wire carries")
    canonical = (
        GOSSIPSUB_MESSAGE_ID_V1_DOMAIN
        + len(source).to_bytes(2, "big")
        + source
        + seq.to_bytes(8, "big")
    )
    return hashlib.sha256(canonical).hexdigest()


def gossipsub_topic_key_v1(vector: dict) -> str:
    """From architecture/transport/libp2p/PUBSUB.md §Topic mapping.

    sha256(domain || channel_id_ascii). The hash keeps raw channel names
    off the wire; it does NOT resist dictionary guessing of a
    low-entropy name, and the specification says so rather than implying
    secrecy the construction does not provide.
    """
    channel = vector["channel_id"]
    raw = channel.encode("ascii")
    if not 1 <= len(raw) <= 128:
        raise ValueError(f"ChannelId is {len(raw)} bytes; the contract allows 1..128")
    if not re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9._:/-]{0,127}", channel):
        raise ValueError(f"ChannelId '{channel}' does not match the ADR-0025 grammar")
    key = hashlib.sha256(TOPIC_KEY_V1_DOMAIN + raw).hexdigest()
    # The wire topic is the key's lowercase hex (PUBSUB.md, ruled
    # 2026-10-09), recomputed like frame_len beside a frame: a stored
    # string nobody checks is the drift this script exists to catch.
    # REQUIRED, not optional: the wire string is the contract, and a vector
    # that dropped it would leave the spelling pinned by nothing here.
    stated = vector.get("wire_topic")
    if stated is None:
        raise ValueError("wire_topic is missing: the wire string is the contract (PUBSUB.md)")
    if stated != key:
        raise ValueError(f"wire_topic disagrees: stored {stated}, computed {key}")
    return key


def kad_network_namespace_v1(vector: dict) -> dict[str, str]:
    """From architecture/docs/architecture/kademlia-integration.md §4.

    Lowercase unpadded RFC4648 base32 of the FIRST 16 BYTES of the
    digest, not the whole thing: the truncation is what keeps the
    protocol string short, and a verifier that hashed the full digest
    would produce a plausible-looking namespace nobody else computes.
    """
    import base64

    network_id = vector["network_id"]
    if not re.fullmatch(r"[a-z0-9][a-z0-9._-]{0,63}", network_id):
        raise ValueError(f"network_id '{network_id}' is not lower-case ASCII in the allowed grammar")
    digest = hashlib.sha256(KAD_NETWORK_V1_DOMAIN + network_id.encode("ascii")).digest()
    namespace = base64.b32encode(digest[:16]).decode("ascii").rstrip("=").lower()
    # BOTH fields, because the fixture freezes both. Verifying only the
    # hash left `protocol` unchecked: replacing a golden's protocol with
    # `/definitely/wrong` passed, and consumers read that field as a
    # frozen value on the same authority as the hash beside it.
    return {
        "network_hash": namespace,
        "protocol": f"/interweave/kad/1.0.0/{namespace}",
    }


# --- validation verdicts --------------------------------------------------
# These reproduce a `valid` boolean rather than a digest. Their vectors
# deliberately repeat results (see ALGORITHMS), and each implements the
# rule from its contract so a grammar loosened in prose without loosening
# the fixture — or the reverse — is caught.

ENDPOINT_ID_DERIVED_PREFIX = bytes([0x00, 0x24, 0x08, 0x01, 0x12, 0x20])


def endpoint_id_derivation_v2(vector: dict) -> dict:
    """From architecture/contracts/ENDPOINTS.md §EndpointId (ADR-0067).

    Two kinds of vector share the file. `public_key_hex` derives the id:
    base58btc of the identity multihash over the libp2p Ed25519 public-key
    protobuf, `00 24 08 01 12 20 || key`. `text` is judged: valid only if it
    base58btc-decodes to exactly those 38 bytes AND re-encodes to the input,
    which is what one canonical form means. Both fields are returned, the
    one a vector does not carry as None, so the stored absence is compared
    too.

    A vector that states the TEST-ONLY seed its key came from (`seed_hex`)
    has that seed's key recomputed and compared, as `ed25519-bip39-entropy-v1`
    does, so neither half of the pair can drift alone; a vector whose name
    says its seed is a hash (`derive-seed-sha256-of-…`) has the seed
    recomputed from the preimage `ENDPOINT_ID_SEED_PREIMAGES` states.
    """
    out: dict = {"expected_endpoint_id": None, "valid": None}
    if "public_key_hex" in vector:
        key = bytes.fromhex(vector["public_key_hex"])
        if len(key) != 32:
            raise ValueError(f"public key is {len(key)} bytes; Ed25519 is exactly 32")
        if "seed_hex" in vector:
            seed = bytes.fromhex(vector["seed_hex"])
            name = vector.get("name", "")
            if name.startswith("derive-seed-sha256-of-"):
                preimage = ENDPOINT_ID_SEED_PREIMAGES.get(name)
                if preimage is None:
                    raise ValueError(f"{name} names a hashed seed whose preimage the verifier does not state")
                if hashlib.sha256(preimage).digest() != seed:
                    raise ValueError(f"seed is not SHA-256 of {preimage!r}")
            if _ed25519_public_key(seed) != key:
                raise ValueError("public key is not the stated TEST-ONLY seed's")
        out["expected_endpoint_id"] = _base58btc(ENDPOINT_ID_DERIVED_PREFIX + key)
    if "text" in vector:
        text = vector["text"]
        valid = False
        try:
            raw = _base58btc_decode(text) if text else b""
            valid = (
                len(raw) == 38
                and raw[:6] == ENDPOINT_ID_DERIVED_PREFIX
                and _base58btc(raw) == text
            )
        except ValueError:
            valid = False  # a glyph outside the alphabet
        out["valid"] = valid
    return out


def _is_derived_endpoint_id(value: object) -> bool:
    """ENDPOINTS.md §EndpointId's derived grammar, as `endpoints/endpoint-id` 2.0.0 states it."""
    return isinstance(value, str) and bool(endpoint_id_derivation_v2({"text": value})["valid"])


HEX32_RE = re.compile(r"^[0-9a-f]{32}$")
SENT_AT_MS_MAX = 253402300799999


def human_chat_v2_envelope(vector: dict) -> bool:
    """From architecture/clients/human/HUMAN-CHAT.md (ADR-0050).

    Shape and grammar only. The markdown SUBSET is a rendering contract,
    not an envelope-validity one — out-of-subset markdown falls back to
    plain-text display rather than rejecting the message — so it is not
    decided here, and a vector may not claim it is.
    """
    env = vector["envelope"]
    if not isinstance(env, dict):
        return False
    if env.get("v") != 2 or env.get("kind") != "text":
        return False
    mid = env.get("app_message_id")
    if not isinstance(mid, str) or not HEX32_RE.fullmatch(mid):
        return False
    # `text` is REQUIRED. The canonical envelope marks optional fields with
    # `?` and this is not one of them; a v2 object carrying only v, kind and
    # app_message_id is a text message with no text, which no client can
    # render as the envelope it claims to be.
    if not isinstance(env.get("text"), str):
        return False
    reply_to = env.get("reply_to")
    if reply_to is not None and (not isinstance(reply_to, str) or not HEX32_RE.fullmatch(reply_to)):
        return False
    sent = env.get("sent_at_ms")
    if sent is not None:
        if isinstance(sent, bool) or not isinstance(sent, int):
            return False
        if not 0 <= sent <= SENT_AT_MS_MAX:
            return False
    src = env.get("from_endpoint")
    # envelope 3.0.0 (ADR-0067 decision 7): the derived id, a label refused.
    if src is not None and not _is_derived_endpoint_id(src):
        return False
    return True


HUMAN_CHAT_DECOMPRESSED_CEILING = 196_608


def human_chat_v2_brotli_decode(vector: dict) -> str:
    """From architecture/clients/human/HUMAN-CHAT.md §Compression (ADR-0050).

    DECODE direction only: the vector's brotli stream decompresses to
    bytes whose SHA-256 is the result, or passes the 196,608-byte ceiling
    and the result is `aborts`. A vector that also carries its `raw`
    envelope must decode to exactly those bytes. The cap vectors are a
    few dozen bytes naming at most one byte past the ceiling, so decoding
    them whole here is bounded; the Rust decoder is what must abort
    mid-stream, and tests/human-chat holds it to that.
    """
    import brotli  # pinned in tools/requirements.txt; absent, the file reports

    decoded = brotli.decompress(base64.b64decode(vector["compressed_base64"], validate=True))
    if len(decoded) > HUMAN_CHAT_DECOMPRESSED_CEILING:
        return "aborts"
    raw = vector.get("raw")
    if raw is not None and raw.encode("utf-8") != decoded:
        raise ValueError("decodes to bytes other than its stated raw envelope")
    return "sha256:" + hashlib.sha256(decoded).hexdigest()


CARD_PREFIX = b"interweave-card-v1"
CARD_NAME_MAX_SCALARS = 64
CARD_PHOTO_MAX_BYTES = 24_576
CARD_MEDIA_TYPES = ("image/png", "image/jpeg")
STRICT_BASE64_RE = re.compile(r"^(?:[A-Za-z0-9+/]{4})*(?:[A-Za-z0-9+/]{2}==|[A-Za-z0-9+/]{3}=)?$")

# Edwards25519, for the strictness OpenSSL's verify does not apply: it
# accepts a small-order public key, and a small-order R, when the
# cofactorless equation holds. The small-order vector's key is small order
# and its R is not, so the equation holds and only the key check refuses it.
_ED_P = 2**255 - 19
_ED_D = (-121665 * pow(121666, _ED_P - 2, _ED_P)) % _ED_P
_ED_L = 2**252 + 27742317777372353535851937790883648493


def _ed_decode(b: bytes):
    """RFC 8032 §5.1.3 point decoding; None for a non-canonical or invalid encoding."""
    y = int.from_bytes(b, "little") & ((1 << 255) - 1)
    sign = b[31] >> 7
    if y >= _ED_P:
        return None
    x2 = (y * y - 1) * pow(_ED_D * y * y + 1, _ED_P - 2, _ED_P) % _ED_P
    x = pow(x2, (_ED_P + 3) // 8, _ED_P)
    if (x * x - x2) % _ED_P:
        x = x * pow(2, (_ED_P - 1) // 4, _ED_P) % _ED_P
    if (x * x - x2) % _ED_P:
        return None
    if x == 0 and sign:
        return None
    if x & 1 != sign:
        x = _ED_P - x
    return (x, y)


def _ed_add(a, b):
    (x1, y1), (x2, y2) = a, b
    t = _ED_D * x1 * x2 * y1 * y2 % _ED_P
    return (
        (x1 * y2 + x2 * y1) * pow(1 + t, _ED_P - 2, _ED_P) % _ED_P,
        (y1 * y2 + x1 * x2) * pow(1 - t, _ED_P - 2, _ED_P) % _ED_P,
    )


def _ed_small_order(pt) -> bool:
    for _ in range(3):  # [8]P
        pt = _ed_add(pt, pt)
    return pt == (0, 1)


def _strict_base64(text: object) -> bytes | None:
    """RFC 4648 §4, padded, no whitespace, no other alphabet; None otherwise."""
    if not isinstance(text, str) or not STRICT_BASE64_RE.fullmatch(text):
        return None
    raw = base64.b64decode(text, validate=True)
    # Non-zero bits in the last character's unused positions decode to the
    # same bytes; the canonical text is the one the bytes re-encode to.
    return raw if base64.b64encode(raw).decode("ascii") == text else None


def _card_name(value: object) -> str | None:
    """A name or surname after NFC, or None outside HUMAN-CHAT.md's bounds."""
    import unicodedata

    if not isinstance(value, str):
        return None
    nfc = unicodedata.normalize("NFC", value)
    if not 1 <= len(nfc) <= CARD_NAME_MAX_SCALARS:
        return None
    if any(unicodedata.category(ch) in ("Cc", "Cf", "Zl", "Zp") for ch in nfc):
        return None
    return nfc


def _card_field(b: bytes) -> bytes:
    return len(b).to_bytes(2, "big") + b


def _card_bytes(name: str, surname: str | None, photo: tuple[str, bytes] | None, peer_id: str, endpoint: str) -> bytes:
    """HUMAN-CHAT.md §Contact card's canonical card bytes."""
    return (
        CARD_PREFIX
        + _card_field(name.encode("utf-8"))
        + _card_field((surname or "").encode("utf-8"))
        + _card_field(photo[0].encode("ascii") if photo else b"")
        + _card_field(hashlib.sha256(photo[1]).digest() if photo else b"")
        + _card_field(_base58btc_decode(peer_id))
        + _card_field(endpoint.encode("utf-8"))
    )


def _s_plus_order(s: int) -> int:
    """S raised by the group order, refused unless it stays below 2^253.

    An honest S reaches the refusal with probability about 2^-126, so no
    seed exercises it; it is a function so the self-test can hand it one.
    """
    raised = s + _ED_L
    if raised >= 2**253:
        raise ValueError("S plus the group order reaches 2^253, so a top-bits check would refuse it too")
    return raised


def _card_verifies_strictly(key: bytes, signature: bytes, message: bytes) -> bool:
    from cryptography.exceptions import InvalidSignature
    from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PublicKey

    a = _ed_decode(key)
    r = _ed_decode(signature[:32])
    if a is None or r is None or _ed_small_order(a) or _ed_small_order(r):
        return False
    if int.from_bytes(signature[32:], "little") >= _ED_L:
        return False
    try:
        Ed25519PublicKey.from_public_bytes(key).verify(signature, message)
    except InvalidSignature:
        return False
    return True


def _contact_card_verdict(vector: dict) -> tuple[bool, str | None, bytes | None]:
    """(valid, the rule broken, the receiver's canonical bytes if reached)."""
    env = vector["envelope"]
    ctx = vector["received_on"]
    if not isinstance(env, dict) or env.get("v") != 2:
        return False, "version", None
    if env.get("kind") != "contact_card":
        return False, "kind", None
    mid = env.get("app_message_id")
    if not isinstance(mid, str) or not HEX32_RE.fullmatch(mid):
        return False, "app-message-id", None
    if "text" in env:
        return False, "text-present", None
    if "reply_to" in env:
        return False, "reply-to-present", None
    sent = env.get("sent_at_ms")
    if sent is not None and (isinstance(sent, bool) or not isinstance(sent, int) or not 0 <= sent <= SENT_AT_MS_MAX):
        return False, "sent-at-ms", None
    src = env.get("from_endpoint")
    if src is not None and not _is_derived_endpoint_id(src):
        return False, "from-endpoint", None
    card = env.get("card")
    if not isinstance(card, dict):
        return False, "card", None
    name = _card_name(card.get("name"))
    if name is None:
        return False, "name", None
    surname = None
    if "surname" in card:
        surname = _card_name(card["surname"])
        if surname is None:
            return False, "surname", None
    photo = None
    if "photo" in card:
        p = card["photo"]
        if not isinstance(p, dict) or p.get("media_type") not in CARD_MEDIA_TYPES:
            return False, "photo-media-type", None
        data = _strict_base64(p.get("data"))
        if data is None:
            return False, "photo-encoding", None
        if len(data) > CARD_PHOTO_MAX_BYTES:
            return False, "photo-size", None
        photo = (p["media_type"], data)
    key = _strict_base64(card.get("identity_key"))
    if key is None:
        return False, "identity-key-encoding", None
    if len(key) != 32:
        return False, "identity-key-length", None
    sig = _strict_base64(card.get("signature"))
    if sig is None:
        return False, "signature-encoding", None
    if len(sig) != 64:
        return False, "signature-length", None
    message = _card_bytes(name, surname, photo, ctx["peer_id"], ctx["source_endpoint"])
    if not _card_verifies_strictly(key, sig, message):
        return False, "signature-fails", message
    return True, None, message


def _card_source_is_the_keys(vector: dict, key: bytes) -> None:
    """The connection's source endpoint is the id the signing key derives.

    From the release that builds Stage 22 the receiver also checks that
    the card's key derives the `source_endpoint` it arrived on
    (HUMAN-CHAT.md §Contact card, ADR-0067), and no vector states a rule
    for that yet: so every vector arrives from its own key's endpoint, and
    none fails that check as a second rule beside the one it names.
    """
    stated = vector["received_on"]["source_endpoint"]
    if stated != _base58btc(ENDPOINT_ID_DERIVED_PREFIX + key):
        raise ValueError(
            f"received_on.source_endpoint {stated!r} is not the id the card's signing key derives"
        )


def human_chat_v2_contact_card_v1(vector: dict) -> dict:
    """From architecture/clients/human/HUMAN-CHAT.md §Contact card (ADR-0059, ADR-0063).

    The verdict on a received card, the PeerId and source endpoint taken
    from `received_on` — the connection — never from the envelope. The
    checks beside the verdict keep each vector what it says it is:
    `canonical_bytes_hex`, where stated, is the receiver's canonical
    bytes; a test-only signer's public key is its seed's, and the card's
    signature is that seed's over the bytes `signed_over` names (Ed25519
    signing is deterministic, so a malformed vector fails for its rule and
    not for a signature nobody made) -- or, where `signer.constructed`
    names one, that construction from it: `small-order-r` (R the identity
    point, S recomputed for it) and `s-plus-order` (S raised by the group
    order), each with `lax_verifies` recomputed against OpenSSL, which
    accepts the first and refuses the second; a small-order signer's key is small
    order and its signature's R is not, and `lax_verifies` says whether
    OpenSSL's cofactorless verify accepts it, which is what makes the
    strict rule on the key the one that refuses; a stated
    `fingerprint_hex` is the key's (ADR-0063 decision 1) and a stated
    `photo_pixels` the PNG's IHDR size.
    """
    from cryptography.exceptions import InvalidSignature
    from cryptography.hazmat.primitives import serialization
    from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey, Ed25519PublicKey

    valid, rule, message = _contact_card_verdict(vector)
    stated = vector.get("canonical_bytes_hex")
    if stated is not None and (message is None or stated != message.hex()):
        raise ValueError("canonical_bytes_hex is not the receiver's canonical bytes for this card")

    card = vector["envelope"].get("card", {})
    signer = vector["signer"]
    if "test_only_seed_hex" in signer:
        sk = Ed25519PrivateKey.from_private_bytes(bytes.fromhex(signer["test_only_seed_hex"]))
        pub = sk.public_key().public_bytes(serialization.Encoding.Raw, serialization.PublicFormat.Raw)
        if signer.get("public_key_base64") != base64.b64encode(pub).decode("ascii"):
            raise ValueError("the signer's public key is not its test-only seed's")
        fp = signer.get("fingerprint_hex")
        if fp is not None and fp != hashlib.sha256(pub).digest()[:8].hex():
            raise ValueError("fingerprint_hex is not the first 8 bytes of the key's SHA-256")
        _card_source_is_the_keys(vector, pub)
        over = dict(signer.get("signed_over", {}))
        ctx = vector["received_on"]
        signed_photo = None
        if isinstance(card.get("photo"), dict):
            p = card["photo"]
            # What was signed is the photo before any wire mangling: the
            # encoding vectors bend the base64, not the image.
            raw = base64.b64decode(re.sub(r"\s", "", p["data"]).replace("-", "+").replace("_", "/"))
            signed_photo = (p["media_type"], raw)
        import unicodedata

        signed = _card_bytes(
            unicodedata.normalize("NFC", over.get("name", card["name"])),
            unicodedata.normalize("NFC", card["surname"]) if "surname" in card else None,
            signed_photo,
            over.get("peer_id", ctx["peer_id"]),
            over.get("source_endpoint", ctx["source_endpoint"]),
        )
        honest = sk.sign(signed)
        constructed = signer.get("constructed")
        if constructed is None:
            expected = honest
        elif constructed == "small-order-r":
            # R the identity point, S = H(R || A || M) * a mod l with a the
            # clamped scalar: the cofactorless equation holds, so only a
            # small-order-R check refuses it. A replaced R with the honest
            # S fails every verifier and would pin nothing.
            h = bytearray(hashlib.sha512(bytes.fromhex(signer["test_only_seed_hex"])).digest()[:32])
            h[0] &= 248
            h[31] &= 127
            h[31] |= 64
            r_bytes = (1).to_bytes(32, "little")
            k = int.from_bytes(hashlib.sha512(r_bytes + pub + signed).digest(), "little") % _ED_L
            s = (k * int.from_bytes(h, "little")) % _ED_L
            expected = r_bytes + s.to_bytes(32, "little")
        elif constructed == "s-plus-order":
            # The honest signature with S raised by l: the same signature
            # modulo l, refused only by the canonical-S check. Below 2^253
            # so the top three bits stay clear and no other check sees it.
            expected = honest[:32] + _s_plus_order(int.from_bytes(honest[32:], "little")).to_bytes(32, "little")
        else:
            raise ValueError(f"signer.constructed '{constructed}' is not a construction this verifier knows")
        if card.get("signature") != base64.b64encode(expected).decode("ascii"):
            if constructed is not None:
                raise ValueError(f"the card's signature is not the {constructed} construction from the test-only key's")
            raise ValueError("the card's signature is not the test-only key's over the bytes signed_over names")
        if constructed is not None:
            try:
                Ed25519PublicKey.from_public_bytes(pub).verify(expected, message or b"")
                lax = True
            except InvalidSignature:
                lax = False
            if signer.get("lax_verifies") is not lax:
                raise ValueError(f"lax_verifies is {signer.get('lax_verifies')}, OpenSSL's verify says {lax}")
    elif "small_order_public_key_hex" in signer:
        key = bytes.fromhex(signer["small_order_public_key_hex"])
        pt = _ed_decode(key)
        if pt is None or not _ed_small_order(pt):
            raise ValueError("small_order_public_key_hex is not a small-order point")
        if card.get("identity_key") != base64.b64encode(key).decode("ascii"):
            raise ValueError("the card's identity_key is not the small-order key")
        _card_source_is_the_keys(vector, key)
        # A small-order R would be refused by the R check as well, and the
        # vector would then pin nothing about the key: an implementation
        # refusing only small-order R would pass it.
        r = _ed_decode(base64.b64decode(card["signature"])[:32])
        if r is None or _ed_small_order(r):
            raise ValueError("the small-order card's R is small order too, so the key rule is not what refuses it")
        try:
            Ed25519PublicKey.from_public_bytes(key).verify(base64.b64decode(card["signature"]), message or b"")
            lax = True
        except InvalidSignature:
            lax = False
        if signer.get("lax_verifies") is not lax:
            raise ValueError(f"lax_verifies is {signer.get('lax_verifies')}, OpenSSL's verify says {lax}")
    else:
        raise ValueError("signer names neither a test-only seed nor a small-order key")

    pixels = vector.get("photo_pixels")
    if pixels is not None:
        data = base64.b64decode(card["photo"]["data"])
        if data[12:16] != b"IHDR" or [int.from_bytes(data[16:20], "big"), int.from_bytes(data[20:24], "big")] != pixels:
            raise ValueError("photo_pixels is not the PNG's IHDR size")
    return {"valid": valid, "rule": rule}


CONFIG_KEY_RE = re.compile(r"^12D3KooW[1-9A-HJ-NP-Za-km-z]{44}\.key$")
CONFIG_ALIAS_RE = re.compile(r"^[a-z][a-z0-9._-]{0,63}$")


def config_v2_cross_field(vector: dict) -> bool:
    """From architecture/config/config.schema.yaml §endpoints cross-field.

    The rules stated there, in order: an entry naming its key file as
    `<EndpointId>.key` with a derived stem (ADR-0067); unique endpoint IDs
    and aliases; a set default, an alias or an id, naming an ENABLED
    endpoint; static-subset peers being a
    subset of profile trust; endpoint policy narrowing rather than
    widening; and advertised entries fitting the directory bound. Each is
    a relationship BETWEEN fields, which is exactly what a JSON Schema
    cannot express and why these vectors exist beside the schema.
    """
    cfg = vector["config"]
    trust = set(cfg.get("trust", {}).get("allowed_peers", []))
    endpoints = cfg.get("endpoints", {})
    entries = endpoints.get("entries", [])

    # ADR-0067: an entry names its key file, `<EndpointId>.key`, and its id
    # is that name's stem, a derived id; the retired `id` member is
    # refused (EndpointIdNotDerived), and so is any other `key` shape.
    ids = []
    for e in entries:
        key = e.get("key")
        if "id" in e or not isinstance(key, str) or not CONFIG_KEY_RE.match(key):
            return False
        stem = key[: -len(".key")]
        if not endpoint_id_derivation_v2({"text": stem})["valid"]:
            return False
        ids.append(stem)
    if len(ids) != len(set(ids)):
        return False
    # Aliases: the retired label grammar, unique within the profile
    # (AliasInvalid, AliasTaken).
    aliases = [e["alias"] for e in entries if "alias" in e]
    if not all(isinstance(a, str) and CONFIG_ALIAS_RE.match(a) for a in aliases):
        return False
    if len(aliases) != len(set(aliases)):
        return False

    # The default is an alias or an id (ENDPOINTS.md §Default direct
    # endpoint), naming an ENABLED entry either way.
    default = endpoints.get("default_direct_endpoint")
    if default is not None:
        match = [e for e, i in zip(entries, ids) if default in (i, e.get("alias"))]
        if not match or not match[0].get("enabled", True):
            return False

    for e in entries:
        for direction in ("inbound", "outbound"):
            policy = e.get(direction)
            # The shape frozen by endpoints/endpoint-config.schema.json: the
            # bare string "inherit_profile_trust", or {"static_subset": [...]}.
            if isinstance(policy, dict) and "static_subset" in policy:
                # Narrowing means a subset. A peer here that profile trust
                # does not hold would WIDEN it, which ADR-0012 forbids
                # regardless of how the endpoint is configured.
                if not set(policy["static_subset"]) <= trust:
                    return False
            elif policy is not None and policy != "inherit_profile_trust":
                # An unrecognised policy shape is a failure, not a pass. A
                # verifier that ignored it would silently approve exactly
                # the drift this file exists to catch.
                return False

    max_advertised = endpoints.get("directory", {}).get("max_advertised", 16)
    advertised = [e for e in entries if e.get("advertise") and e.get("enabled", True)]
    if len(advertised) > max_advertised:
        return False

    return True


# --- IPC payload fit ------------------------------------------------------

_B64_CHARS_PER_3_BYTES = 4


def _canonical_json_len(obj: dict) -> int:
    """Length of the compact canonical serialization this fixture pins.

    Separators without spaces, keys in the order the schema declares
    them (`sort_keys=False` preserves insertion order). The IPC contract
    does not pin a canonical JSON form — it does not need to, because the
    ceiling is a bound rather than an equality — so the fixture declares
    the form it measures instead of pretending the contract chose one.
    """
    return len(json.dumps(obj, separators=(",", ":"), ensure_ascii=False))


# An EndpointId on IPC major 3 is the derived id (ADR-0067 decision 7):
# `endpoints/endpoint-id` 2.0.0's 52 characters, exactly.
IPC_V3_ENDPOINT_ID_CHARS = 52


def ipc_v3_payload_fit(vector: dict) -> str:
    """From architecture/contracts/LOCAL-IPC.md §Framing / §Payload-fit invariant.

    Builds the maximal legal object for one direction and returns its
    4-byte big-endian frame length prefix as hex — the same encoding the
    wire uses, so the vector's stored value IS the number the framing
    layer would emit.

    The measured object is the schema-defined one (`ipc.send-params` or
    `endpoints.message-received`). The outer request/event envelope is
    not modelled by any schema, so its overhead is reported by the
    vector's own `envelope_headroom_bytes` rather than invented here.
    """
    payload_bytes = int(vector["payload_bytes"])
    for key in ("destination_endpoint_bytes", "source_endpoint_bytes"):
        if key in vector and vector[key] != IPC_V3_ENDPOINT_ID_CHARS:
            raise ValueError(
                f"{key} is {vector[key]}; a derived EndpointId is exactly "
                f"{IPC_V3_ENDPOINT_ID_CHARS} characters (endpoints/endpoint-id 2.0.0)"
            )
    if payload_bytes > 49152:
        raise ValueError(f"{payload_bytes} exceeds the 49,152-byte ADR-0026 payload ceiling")

    # Unpadded base64url: every 3 bytes become 4 characters, and a 1- or
    # 2-byte tail becomes 2 or 3. This is computed rather than encoded
    # because the length is the invariant, not the content.
    whole, tail = divmod(payload_bytes, 3)
    b64_len = whole * _B64_CHARS_PER_3_BYTES + (0 if tail == 0 else tail + 1)
    stated_b64 = vector.get("base64url_chars")
    if stated_b64 is not None and stated_b64 != b64_len:
        raise ValueError(f"base64url length disagrees: stored {stated_b64}, computed {b64_len}")

    def field(n: int, ch: str = "a") -> str:
        return ch * n

    def endpoint(n: int, ch: str) -> str:
        # The derived id's shape, `12D3KooW` and 44 base58btc characters:
        # its length is the invariant, its content is not.
        return "12D3KooW" + ch * (n - len("12D3KooW"))

    direction = vector["direction"]
    payload = {
        "media_type": field(vector["media_type_bytes"], "x"),
        "bytes": field(b64_len, "A"),
    }
    if direction == "send-params":
        obj = {
            "peer": field(vector["peer_id_bytes"], "P"),
            "endpoint": endpoint(vector["destination_endpoint_bytes"], "d"),
            "payload": payload,
            "message_id": field(32, "0"),
        }
    elif direction == "message-received":
        obj = {
            "message_id": field(32, "0"),
            "mode": "direct",
            "source_peer": field(vector["peer_id_bytes"], "P"),
            "source_endpoint": endpoint(vector["source_endpoint_bytes"], "s"),
            "destination_endpoint": endpoint(vector["destination_endpoint_bytes"], "d"),
            "payload": payload,
            "received_at": int(vector["received_at"]),
        }
    else:
        raise ValueError(f"unknown direction '{direction}'")

    body_len = _canonical_json_len(obj)
    stated_len = vector.get("body_bytes")
    if stated_len is not None and stated_len != body_len:
        raise ValueError(f"body length disagrees: stored {stated_len}, computed {body_len}")

    ceiling = 131072
    if body_len > ceiling:
        raise ValueError(
            f"{direction} maximal body is {body_len} bytes, over the {ceiling}-byte "
            "IPC frame ceiling — the payload-fit invariant is broken"
        )
    stated_headroom = vector.get("envelope_headroom_bytes")
    if stated_headroom is not None and stated_headroom != ceiling - body_len:
        raise ValueError(
            f"headroom disagrees: stored {stated_headroom}, computed {ceiling - body_len}"
        )
    return body_len.to_bytes(4, "big").hex()


# --- IPC v3 frame ---------------------------------------------------------

IPC_V3_FRAME_CEILING = 131072

# Major 3 (LOCAL-IPC.md §Version negotiation and phases): what a server
# frame names as its version, and the transport contract it states.
IPC_V3_MAJOR = 3
IPC_V3_TRANSPORT_CONTRACT = "3.0"

# The keys under which an IPC document carries an EndpointId as a string
# (hello's claim is `endpoint.id`, handled apart), and the one that
# carries a list of them (a directory result).
_IPC_ENDPOINT_KEYS = {"endpoint", "source_endpoint", "destination_endpoint", "resolved_endpoint"}
_IPC_ENDPOINT_LIST_KEYS = {"endpoints"}

# The domain of the TEST-ONLY endpoint keys (tests/support
# `endpoint_keys::DOMAIN`): seed = SHA-256(domain || name), public by
# construction, so a golden's id is recomputable from its name.
TEST_ONLY_ENDPOINT_DOMAIN = b"interweave/test-only/endpoint-key/v1\x00"


def test_only_endpoint_id(name: str) -> str:
    """tests/support `endpoint_keys::endpoint_id(name)`, independently.

    The Ed25519 public key of the seed SHA-256(DOMAIN || name), derived
    into an EndpointId as ENDPOINTS.md §EndpointId states: base58btc of
    the identity multihash over the libp2p public-key protobuf.
    """
    from cryptography.hazmat.primitives import serialization
    from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

    seed = hashlib.sha256(TEST_ONLY_ENDPOINT_DOMAIN + name.encode("utf-8")).digest()
    public = Ed25519PrivateKey.from_private_bytes(seed).public_key().public_bytes(
        serialization.Encoding.Raw, serialization.PublicFormat.Raw
    )
    return _base58btc(ENDPOINT_ID_DERIVED_PREFIX + public)


def _ipc_endpoint_pointers(value: object, pointer: str = "") -> list[str]:
    """The JSON pointers of every EndpointId string an IPC body carries."""
    found: list[str] = []
    if isinstance(value, dict):
        for k, item in value.items():
            here = f"{pointer}/{k}"
            if k in _IPC_ENDPOINT_KEYS and isinstance(item, str):
                found.append(here)
            elif k == "endpoint" and isinstance(item, dict) and isinstance(item.get("id"), str):
                found.append(f"{here}/id")
            elif k in _IPC_ENDPOINT_LIST_KEYS and isinstance(item, list):
                # An endpoint-list row is a bare EndpointId string, or an
                # object whose `id` is one; the row's other fields recurse.
                for i, row in enumerate(item):
                    row_pointer = f"{here}/{i}"
                    if isinstance(row, str):
                        found.append(row_pointer)
                        continue
                    if isinstance(row, dict) and isinstance(row.get("id"), str):
                        found.append(f"{row_pointer}/id")
                    found.extend(_ipc_endpoint_pointers(row, row_pointer))
            else:
                found.extend(_ipc_endpoint_pointers(item, here))
    elif isinstance(value, list):
        for i, item in enumerate(value):
            found.extend(_ipc_endpoint_pointers(item, f"{pointer}/{i}"))
    return found


def _at_pointer(value: object, pointer: str) -> object:
    for part in pointer.split("/")[1:]:
        if isinstance(value, list):
            value = value[int(part)]
        else:
            value = value[part]
    return value


def _ipc_v3_body_rules(vector: dict, body: dict) -> None:
    """What major 3 adds to a frame body (ADR-0067 decision 7).

    Every EndpointId the body carries is a TEST-ONLY derived id named in
    the vector's `test_only_endpoints` ({JSON pointer into the body:
    name}) and recomputed from that name here, so no label and no id
    without a recomputable key can sit in a golden; a named pointer that
    holds no endpoint is refused too. A server's frame speaks major 3:
    `hello_response` at major 3 with transport contract `3.0`, and a
    `close`'s `supported` list naming major 3 alone.
    """
    named = vector.get("test_only_endpoints", {})
    if not isinstance(named, dict):
        raise ValueError("test_only_endpoints is a {JSON pointer: name} object")
    pointers = _ipc_endpoint_pointers(body)
    for ptr in pointers:
        if ptr not in named:
            raise ValueError(
                f"body{ptr} = {_at_pointer(body, ptr)!r} is an EndpointId no "
                "test_only_endpoints name derives; major 3 carries derived ids only"
            )
    for ptr, name in named.items():
        if ptr not in pointers:
            raise ValueError(f"test_only_endpoints names {ptr}, which holds no EndpointId")
        expected = test_only_endpoint_id(name)
        stored = _at_pointer(body, ptr)
        if stored != expected:
            raise ValueError(
                f"body{ptr} = {stored!r}, but the test-only id of {name!r} is {expected}"
            )
    kind = body.get("type")
    if kind == "hello_response":
        if body.get("ipc_version", {}).get("major") != IPC_V3_MAJOR:
            raise ValueError(f"a hello_response speaks major {IPC_V3_MAJOR}")
        if body.get("transport_contract_version") != IPC_V3_TRANSPORT_CONTRACT:
            raise ValueError(f"transport_contract_version is {IPC_V3_TRANSPORT_CONTRACT!r} on major 3")
    if kind == "close" and "supported" in body:
        majors = {s.get("major") for s in body["supported"]}
        if majors != {IPC_V3_MAJOR}:
            raise ValueError(f"a close names major {IPC_V3_MAJOR} alone in supported, not {sorted(majors)}")

# serde_json writes every integer in i64/u64 exactly; outside that range
# it has no integer to write, so a vector there would freeze a frame no
# Rust implementation can produce.
_SERDE_INT_MIN = -(2**63)
_SERDE_INT_MAX = 2**64 - 1


class _NegativeZero(int):
    """The JSON literal `-0`, which Python's int cannot tell from `0`.

    serde_json parses `-0` as a float and writes it back as `-0.0`, so a
    body holding one freezes a frame no Rust implementation produces. It
    stays the integer 0 for every other algorithm; only the IPC frame
    refuses it. Marked at parse time because nothing afterwards can see
    the sign.
    """


def _parse_int(literal: str) -> int:
    return _NegativeZero(0) if literal == "-0" else int(literal)


def _ipc_v3_serializable(value: object, path: str) -> None:
    """Refuse what Python and serde_json would serialize differently.

    Floats are refused outright: the two libraries format them by
    different shortest-round-trip rules (`1e-05` against `1e-5`), so a
    golden holding one would freeze Python's spelling rather than the
    contract's. No IPC schema carries a float.
    """
    if isinstance(value, bool) or value is None or isinstance(value, str):
        return
    if isinstance(value, float):
        raise ValueError(f"{path} is a float; serde_json and Python format floats differently")
    if isinstance(value, _NegativeZero):
        raise ValueError(f"{path} is -0, which serde_json reads as a float and writes as -0.0")
    if isinstance(value, int):
        if not _SERDE_INT_MIN <= value <= _SERDE_INT_MAX:
            raise ValueError(f"{path} = {value} is outside the i64/u64 range serde_json writes")
        return
    if isinstance(value, list):
        for i, item in enumerate(value):
            _ipc_v3_serializable(item, f"{path}[{i}]")
        return
    if isinstance(value, dict):
        for k, item in value.items():
            _ipc_v3_serializable(item, f"{path}.{k}")
        return
    raise ValueError(f"{path} has a type JSON does not have: {type(value).__name__}")


def ipc_v3_length_prefix_v1(vector: dict) -> str:
    """Encode one IPC frame of major 3, returning hex.

    From architecture/contracts/LOCAL-IPC.md §Framing: a 4-byte unsigned
    big-endian length N, then N bytes of a UTF-8 JSON object; N is at
    most 131,072 and never zero, and the prefix is outside N.

    The body is serialized the way serde_json's compact writer does it:
    no whitespace, keys in the order the vector lists them (serde_json
    with `preserve_order`; `json.loads` keeps source order), non-ASCII
    written as UTF-8 rather than escaped. LOCAL-IPC.md does not pin a
    canonical JSON form -- a reader accepts any -- so this is the form a
    golden freezes, and the fixture names it.
    """
    body = vector.get("body")
    if not isinstance(body, dict):
        raise ValueError(
            f"body is {type(body).__name__}, not a JSON object; a frame carries exactly one object"
        )
    _ipc_v3_serializable(body, "body")
    _ipc_v3_body_rules(vector, body)
    data = json.dumps(body, separators=(",", ":"), ensure_ascii=False).encode("utf-8")
    # Unreachable from an object -- `{}` is two bytes -- and kept because
    # §Framing states it as its own rule, independent of the object check.
    if not data:
        raise ValueError("zero-length body; §Framing makes zero length invalid")
    if len(data) > IPC_V3_FRAME_CEILING:
        raise ValueError(
            f"body is {len(data)} bytes, over the {IPC_V3_FRAME_CEILING}-byte IPC frame ceiling"
        )
    return (len(data).to_bytes(4, "big") + data).hex()


# id -> (function, the vector field holding the value it must reproduce,
#        whether distinct inputs must produce distinct results).
# The field is declared rather than guessed from the name: these
# algorithms produce a digest, an encoding, and an identifier
# respectively, and inferring that from a suffix was a hack waiting to
# mislabel the fourth one.
#
# DISTINCTNESS IS PER-ALGORITHM, not universal. For a derivation, two
# vectors sharing a result means the edge cases stopped distinguishing
# anything — the exact bug the edge cases exist to catch. For a
# VALIDATION verdict the opposite holds: a grammar file's whole purpose
# is many inputs mapping onto `true` and many onto `false`, so an
# unconditional collision check would make a correct verdict set
# unrepresentable. Flag it per algorithm rather than letting the shape
# of the first three decide for every later one.
# The fourth element is the INPUT FIELDS a prose copy of a golden is
# recognised by, and it is declared rather than sniffed.
#
# `golden_marker` used to look only for `payload_hex`/`payload_utf8`, so
# every algorithm whose input is something else — a PeerId and a sequence
# number, a channel id, a network id — produced no marker at all. The
# prose scan then matched nothing for those files and reported the same
# cheerful count as for the ones it really checked, which is worse than
# not scanning: a stale hash in PUBSUB.md or ADR-0047 read as covered.
#
# An empty tuple means the goldens in that file are not quoted in prose.
# Saying so is a decision; leaving it to be inferred was the bug.
ALGORITHMS = {
    "direct-content-fingerprint-v1": (
        direct_content_fingerprint_v1, "sha256", True, ("payload_hex", "payload_utf8"),
    ),
    "broadcast-message-v1-frame": (
        broadcast_message_v1_frame, "frame_hex", True, ("payload_hex", "payload_utf8"),
    ),
    "direct-message-v2-frame": (
        direct_message_v2_frame, "frame_hex", True, ("payload_hex", "payload_utf8"),
    ),
    "direct-response-v2-frame": (
        direct_response_v2_frame, "frame_hex", True, (),
    ),
    "endpoint-directory-v1-frame": (
        endpoint_directory_v1_frame, "frame_hex", True, (),
    ),
    "ed25519-bip39-entropy-v1": (
        ed25519_bip39_entropy_v1, "expected_peer_id", True, ("entropy_hex",),
    ),
    "gossipsub-message-id-v1": (
        gossipsub_message_id_v1, "sha256", True, ("peer_id",),
    ),
    "gossipsub-topic-key-v1": (
        gossipsub_topic_key_v1, "sha256", True, ("channel_id",),
    ),
    "kad-network-namespace-v1": (
        kad_network_namespace_v1, ("network_hash", "protocol"), True, ("network_id",),
    ),
    "ipc-v3-payload-fit": (
        ipc_v3_payload_fit, "frame_length_prefix_hex", True, (),
    ),
    "ipc-v3-length-prefix-v1": (
        ipc_v3_length_prefix_v1, "frame_hex", True, (),
    ),
    "endpoint-id-derivation-v2": (
        endpoint_id_derivation_v2, ("expected_endpoint_id", "valid"), False, (),
    ),
    "human-chat-v2-envelope": (human_chat_v2_envelope, "valid", False, ()),
    "human-chat-v2-brotli-decode": (human_chat_v2_brotli_decode, "result", False, ()),
    "human-chat-v2-contact-card-v1": (
        human_chat_v2_contact_card_v1, ("valid", "rule"), False, (),
    ),
    "config-v2-cross-field": (config_v2_cross_field, "valid", False, ()),
}


# --- prose copies ---------------------------------------------------------
# A frozen value is quoted in prose as well as stored in a vector file:
# ADR-0047 lists the re-frozen goldens, ENDPOINTS.md shows one inline,
# testing.md cites it in a conformance list. Those copies are useful and
# should stay — but only the vector file is recomputed, so a legitimate
# re-freeze would leave the prose confidently wrong in exactly the
# documents a reader trusts most. ADR-0047 re-froze these once already.
#
# So: every input that produces a stored hash is recomputed above; here
# the stored hash is looked for in the tracked tree, and any file quoting
# a DIFFERENT 64-hex value on the same line as the vector's own inputs is
# reported. This deliberately does not try to parse prose — it asks the
# narrow question "does some file quote a stale hash for this vector",
# which is the drift that matters.

WINDOW = 4

HEX64_RE = re.compile(r"\b([0-9a-f]{64})\b")

SKIP_DIRS = {".git", "target", "node_modules", ".claude"}


def golden_marker(vector: dict, marker_fields: tuple[str, ...]) -> str | None:
    """The text a prose copy of this vector is recognised by.

    Drawn from the INPUT fields the algorithm declares, in order, because
    an input is what a document quotes next to the hash. `payload_hex` is
    decoded first where it is one of them: it is the actual hash input,
    while `payload_utf8` is a reader convenience a fixture may omit, so
    depending on the latter would stop attributing anything the moment
    one did.

    Returns None when nothing usable is present, and the caller reports
    that rather than scanning nothing and calling it coverage.
    """
    for field in marker_fields:
        raw = vector.get(field)
        if raw is None:
            continue
        if field == "payload_hex":
            try:
                decoded = bytes.fromhex(str(raw)).decode("utf-8")
            except (ValueError, UnicodeDecodeError):
                continue
            if decoded.isprintable() and decoded.strip():
                return decoded
            continue
        text = str(raw)
        if text.strip():
            return text
    return None


def check_prose_copies(
    root: pathlib.Path,
    fixture_rel: pathlib.Path,
    doc: dict,
    marker_fields: tuple[str, ...],
) -> int:
    """Report prose that quotes a stale hash for a vector. Returns files scanned."""
    known: set[str] = {v["sha256"] for v in doc.get("vectors", []) if v.get("sha256")}
    if not known:
        return 0

    # A vector is identified in prose by its distinctive inputs. Only the
    # goldens are quoted in prose, and only they carry `frozen_by`.
    goldens = [v for v in doc.get("vectors", []) if v.get("frozen_by")]
    if not goldens:
        return 0

    # A file whose goldens are declared unquoted is not scanned, and says
    # so by carrying no marker fields. A file that DOES declare them and
    # still yields no marker is a defect: it would scan nothing and be
    # counted alongside the files that scanned everything.
    if not marker_fields:
        return 0
    for g in goldens:
        if golden_marker(g, marker_fields) is None:
            report(
                f"{fixture_rel}[{g.get('name', '(unnamed)')}]: none of the declared "
                f"marker fields {list(marker_fields)} are present, so no prose copy of "
                "this golden can be attributed to it"
            )
            return 0

    scanned = 0
    for path in sorted(root.rglob("*")):
        if not path.is_file():
            continue
        if any(part in SKIP_DIRS for part in path.relative_to(root).parts):
            continue
        if path.suffix not in {".md", ".txt", ".json", ".yaml", ".yml"}:
            continue
        rel = path.relative_to(root)
        if rel == fixture_rel:
            continue
        try:
            text = path.read_text(encoding="utf-8")
        except (UnicodeDecodeError, OSError):
            continue
        if "SHA-256" not in text and "sha256" not in text:
            continue
        scanned += 1

        # PROXIMITY, not whole-file. ADR-0047 lists four different frozen
        # goldens in one document — the fingerprint, the topic key, the
        # GossipSub message ID, the Kademlia namespace — so "this file
        # mentions the inputs somewhere and also contains a hash" flags
        # every neighbour. A hash is attributed to a vector only when
        # that vector's own inputs appear in the few lines leading up to
        # it, which is how all three prose copies are actually written.
        lines = text.splitlines()
        for i, line in enumerate(lines):
            found = HEX64_RE.findall(line)
            if not found:
                continue
            window = "\n".join(lines[max(0, i - WINDOW):i + 1])
            for g in goldens:
                marker = golden_marker(g, marker_fields)
                media = g.get("media_type")
                if not marker or marker not in window:
                    continue
                if media and media not in window:
                    continue
                for h in found:
                    # Compared against THIS golden's hash, not merely
                    # membership in the file. Hashes are input-specific,
                    # so prose that quotes a neighbouring edge vector's
                    # value beside these inputs is wrong in the way that
                    # matters — and a membership test would pass it.
                    if h != g["sha256"]:
                        report(
                            f"{rel}:{i + 1}: quotes SHA-256 {h} for the "
                            f"{g['name']} inputs, which should be "
                            f"{g['sha256']} per {fixture_rel}"
                        )
    return scanned


def main(argv: list[str]) -> int:
    root = pathlib.Path(__file__).resolve().parent.parent.parent

    args = argv[1:]
    while args:
        a = args.pop(0)
        if a in ("-h", "--help"):
            show_help()
            return 0
        if a == "--root":
            if not args:
                print("--root needs a value", file=sys.stderr)
                return 2
            root = pathlib.Path(args.pop(0)).resolve()
        else:
            print(f"verify_fixture_vectors: unexpected argument: {a}", file=sys.stderr)
            return 2

    fixtures = root / "fixtures"
    if not fixtures.is_dir():
        print(f"verify_fixture_vectors: not a directory: {fixtures}", file=sys.stderr)
        return 2

    files = sorted(fixtures.rglob("*.json"))
    checked = 0
    prose_scanned = 0

    for path in files:
        rel = path.relative_to(root)
        try:
            doc = json.loads(path.read_text(encoding="utf-8"), parse_int=_parse_int)
        except json.JSONDecodeError as e:
            report(f"{rel}: invalid JSON — {e}")
            continue
        # Every other way a file fails to read stopped the whole run with
        # a traceback instead of being one report line: a file that is not
        # UTF-8 or holds an integer literal past Python's digit limit
        # (ValueError), one that cannot be opened (OSError: permissions, a
        # dangling symlink), and nesting deeper than the parser recurses.
        except (ValueError, OSError, RecursionError) as e:
            report(f"{rel}: unreadable — {e}")
            continue

        if not isinstance(doc, dict) or "vectors" not in doc:
            continue

        alg_id = doc.get("algorithm", {}).get("id")
        entry = ALGORITHMS.get(alg_id)
        if entry is None:
            report(
                f"{rel}: declares algorithm '{alg_id}', which this verifier cannot "
                "compute — an unverifiable vector file is the failure, not a skip"
            )
            continue

        fn, field, distinct_required, marker_fields = entry
        fields = (field,) if isinstance(field, str) else tuple(field)

        seen: dict[str, str] = {}
        for v in doc.get("vectors", []):
            name = v.get("name", "(unnamed)")
            try:
                result = fn(v)
            except Exception as e:  # noqa: BLE001 — the message is the report
                report(f"{rel}[{name}]: cannot compute — {e}")
                continue
            checked += 1
            # An algorithm freezing more than one field returns them all.
            # Every declared field is compared, so a value the fixture
            # publishes as frozen cannot go unchecked beside one that is.
            results = result if isinstance(result, dict) else {fields[0]: result}
            for f in fields:
                stored = v.get(f)
                computed = results.get(f)
                if computed != stored:
                    report(
                        f"{rel}[{name}]: DRIFT in {f}\n"
                        f"      stored:   {stored}\n"
                        f"      computed: {computed}"
                    )
            if not distinct_required:
                continue
            computed = results[fields[0]]
            if computed in seen:
                report(
                    f"{rel}[{name}]: collides with '{seen[computed]}' — "
                    "distinct inputs must produce distinct fingerprints"
                )
            else:
                seen[computed] = name

        # ANCHORING. Every vector file must trace to a decision, but the
        # two ways that happens are different and both are legitimate:
        #
        #   per-vector `frozen_by` — this exact value was published by an
        #     ADR and re-frozen there, so the ADR is the authority for the
        #     number itself;
        #   file-level `adr`       — the ALGORITHM was decided by these
        #     ADRs and the vectors are derived from it, which is the
        #     normal case for a layout with no published golden.
        #
        # Requiring `frozen_by` alone would push a derived-vector file
        # into either inventing a golden or going unanchored, and the
        # second is what this check exists to prevent.
        anchors = [a for a in doc.get("adr", []) if a]
        if not anchors and not any(v.get("frozen_by") for v in doc.get("vectors", [])):
            report(
                f"{rel}: nothing anchors this file to a decision — give it a "
                "file-level `adr` list, or mark an ADR-published golden with `frozen_by`"
            )
        for a in anchors + [v["frozen_by"] for v in doc.get("vectors", []) if v.get("frozen_by")]:
            if not list((root / "architecture" / "adr").glob(f"{a}-*.md")):
                report(f"{rel}: cites ADR-{a}, which does not exist")

        prose_scanned += check_prose_copies(root, rel, doc, marker_fields)

    if problems:
        print(f"\nverify_fixture_vectors: {len(problems)} problem(s).", file=sys.stderr)
        return 1

    print(
        f"verify_fixture_vectors: OK — {checked} vectors recomputed and matched, "
        f"{prose_scanned} prose file(s) checked for stale copies."
    )
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
