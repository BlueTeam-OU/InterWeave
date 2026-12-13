# Non-normative application-envelope guidance

Transport v2 deliberately keeps GossipSub broadcast authorship at the PeerId level. Two local EndpointIds sharing one PeerId are therefore indistinguishable as transport-level broadcast authors.

First-party human/Claude applications that want a consistent display hint may use a small **application-layer** envelope such as:

```json
{
  "schema": "interweave.app-message/1",
  "from_endpoint": "12D3KooWK26ch85cLfzj6U4MegkVaGjpTcecHrnDX1zeFV3DCycr",
  "content_type": "text/plain",
  "content": "hello"
}
```

This is guidance, **not a transport contract**.

Rules:

- `from_endpoint`, when an application writes it, is an EndpointId in the derived form of ADR-0067: the 52 characters beginning `12D3KooW` that name the sending endpoint's own key (the value above is a public test vector, `fixtures/human-chat-v2/human-chat-v2-envelope.json`). A label such as `human` or `claude` is an endpoint's local alias and is not written here. The envelope above is this guidance's own and no first-party client parses it; the first-party human envelope is a separate protocol (`architecture/clients/human/HUMAN-CHAT.md`), whose own `from_endpoint` is a derived id and in which an envelope carrying a label is malformed;
- `from_endpoint` is an unauthenticated/peer-asserted application hint for broadcast; it is not EndpointId routing proof, trust, identity, role, or authorization, and its having the form of a key's name proves nothing about who holds that key;
- receivers must not grant authority because of the id it carries, or because the id is one they know under an alias such as `human`, `admin` or `claude`;
- applications needing authenticated sub-identity/authorship must define signatures/keys above transport;
- transport does not parse, validate, rewrite, index, or route on this envelope;
- applications remain free to use plain text or another structured protocol.

The purpose of this recommendation is only to reduce divergent ad-hoc conventions between first-party clients while preserving the payload-agnostic transport boundary.
