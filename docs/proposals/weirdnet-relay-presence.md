# Proposal: a `[presence]` module in weirdnet-relay

Status: **decided option, proposal only.** m3talsmith decided on 2 Dec 2026 that presence lives in `weirdnet-relay` ("Presence can live with relay").
This document is the change request for the weirdnet owner. Nothing was changed or pushed in any `WeirdBrains` repo, and it stays here as a
local proposal until m3talsmith says otherwise. Evidence: [Spike E](../spikes/e-presence.md) (prototype on `weirdnet-net` and `weirdnet-service`).
Read-only look at the relay for this text: `weirdnet-relay` v0.6.1 (7933474), `weirdnet-net =0.8.2`, `src/relay.rs` wires the names server
(`node_cfg.names_server = Some(weirdnet_net::names::Names(store.clone()))`) and `src/config.rs` holds the config sections.

## Decision

| Question | Decided |
| --- | --- |
| Where does the presence directory live? | In `weirdnet-relay`, as a `[presence]` module, not a separate directory node. |
| On by default? | No. Off unless `[presence] enabled = true`. |
| Which relay? | Any relay that turns it on. Clients ask the relays they know (the same discovery as the names server). More than one directory relay is allowed later; the record format does not change. |

The earlier alternative (a small separate directory node running the same service) stays valid as a fallback if the weirdnet owner rejects the module. It would need no change to the record format or the client.

## Why

SongNotes shows everyone online (collab question 18) through a directory relay (question 29, design in question 30). `weirdnet-relay` today
carries circuits, Kademlia, a names server (`/weirdnet/names/2`, lookup of one user's address record, up to 24 hours, stored in its database),
wake streams and update announcements. It has no presence list.

## What to add

A presence service (protocol id `/weirdnet/presence/1`, app-neutral; a free `app` tag in the record keeps one directory usable by several
apps), built on `weirdnet-service` as in the spike, started by `relay.rs` next to the names server when `[presence] enabled = true`.

### Config (new `Presence` struct in `config.rs`, off by default)

```toml
[presence]
enabled = false
max_ttl_secs = 120          # longest accepted expires_ms - issued_ms
max_records = 20000         # memory cap; oldest expired first, then publish refused with Busy
publish_per_min = 6         # per identity
page_limit = 500            # cap on Page { limit }
sweep_secs = 5
ban_list = []               # identity keys, also settable with the `ban-identity` command
```

### Wire

- `Publish(Signed)`: signed record `{v, app, key, name, status (Online, Away, Busy), seq, issued_ms, expires_ms, withdrawn}`. Checks, in order:
  size, time window (expiry at most `max_ttl_secs`, issued not in the future), signature, ban list, per-identity rate limit, `seq` greater than
  the stored one. `withdrawn = true` with a higher `seq` is the tombstone (Invisible).
- `Page { app, after, limit }` and `Count { app }`: the online list in key order, expired and withdrawn records skipped, limit capped.
- Records live in memory only, swept every `sweep_secs`. No history, no messages, nothing on disk. Readers verify every signature themselves,
  so a relay can drop or hide records but cannot forge one.
- Encoding: canonical CBOR with the record version field `v` (the spike used JSON; open point below).

### Operator controls

A ban list (config and a `ban-identity` command like `revoke-site`), the existing `contact`, and a `presence` section in the relay's
info output (enabled, record count, publishes refused). No new network ports.

### Dependencies and size

No new crate beyond `weirdnet-service` (feature set as in the spike) and the `weirdnet-net` pin the relay already has (`=0.8.2`).
The spike's `directory.rs` (209 lines) is the starting point. The relay's unit tests would cover publish, expiry, tombstone, ban, rate limit,
paging and signature rejection (the spike exercises these in its scenario run, `src/main.rs`, not as unit tests).

## Not in this proposal

Later, without a record change: more directory relays, a client-held list, optional gossip between relays. Direct messages do not go through
the directory (spike E syncs them peer to peer).

## Open points for the weirdnet owner

- Canonical encoding (CBOR) and the record version field, instead of the spike's JSON.
- App-neutral (identity plus a free `app` tag, as written here) or SongNotes-specific.
- Whether the directory reuses the relay's existing abuse contact and rate-limit settings, or the `[presence]` limits above.
- The `weirdnet-net` pin (`=0.8.2` in the relay) and the `weirdnet-service` version it would add.
- Whether `weirdnet-service` (0.1.0) is stable enough to ship inside the relay, or the module waits for a service release.
