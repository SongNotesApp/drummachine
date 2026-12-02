# Proposal: a presence directory in weirdnet-relay

Status: proposal only. Nothing was changed in any `weirdnet-*` repo. Evidence: [Spike E](../spikes/e-presence.md).

## Why

SongNotes shows everyone online (collab question 18) through a directory relay (question 29, design in question 30). `weirdnet-relay`
today carries circuits, Kademlia, a names server (`/weirdnet/names/2`, lookup of one user's address record, up to 24 hours, stored in
its database), wake streams and update announcements. It has no presence list.

## What to add

A `/songnotes/presence/1`-style service (name to be set by the weirdnet owner; it could be app-neutral, `/weirdnet/presence/1`), built
on `weirdnet-service` as in the spike, enabled by a `[presence]` config section, off by default:

- `Publish(Signed)`: signed record `{key, name, status (Online, Away, Busy), seq, issued_ms, expires_ms, withdrawn}`. Checks, in order:
  size, time window (expiry at most 120 s, issued not in the future), signature, ban list, per-identity rate limit (6 a minute to start),
  `seq` greater than the stored one. `withdrawn = true` with a higher `seq` is the tombstone (Invisible).
- `Page { after, limit }` and `Count`: the online list in key order, expired and withdrawn records skipped, limit capped at 500.
- Records in memory only, swept every few seconds. No history, no messages, nothing on disk. Readers verify every signature themselves.
- Operator controls: a ban list (config and a `ban-identity` command like `revoke-site`), and the existing `contact`.
- Later: more directory relays, a client-held list, optional gossip. The record format stays the same.

## Open points for the weirdnet owner

- Canonical encoding (CBOR) and a record version field, instead of the spike's JSON.
- Whether the service is app-neutral (identity plus a free `app` tag) or SongNotes-specific.
- Whether the directory reuses the relay's existing abuse contact and rate-limit settings.
- The `weirdnet-net` pin (`=0.8.2` in the relay).

If the owner prefers not to add it to the relay, the same service runs as a small separate directory node with no other change.
