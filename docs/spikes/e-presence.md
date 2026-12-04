# Spike E: relay presence directory and DM sync

Date: 2 Dec 2026. Code: [spikes/e-presence](../../spikes/e-presence). Raw output: [data/e-presence-run.txt](data/e-presence-run.txt).
Plan: collab question 30 (relay presence design), question 21 (DMs node to node), Spike E.

## Verdict

- **The design works. PASS** on `weirdnet-net` 0.8.3 plus `weirdnet-service` 0.1.0, run over real TCP on one machine.
- **`weirdnet-relay` as published cannot serve a presence directory. Needs a decision.** Its only directory-like service is the names
  server (`/weirdnet/names/2`), which stores signed peer *address* records in its database and answers `Discover { user_id }` for one user.
  It has no list or page call, no 60-second records (it accepts up to 24 hours) and keeps records in SQLCipher, not memory only. It also
  carries wake and update announcements, which show the pattern for a new carrier. Source read: `relay.rs`, `weirdnet-net` `names.rs`.
- The prototype directory is about 200 lines on `weirdnet-service`. Two ways to run it, for m3talsmith to choose
  (see [the proposal](../proposals/weirdnet-relay-presence.md)): add a `[presence]` module to `weirdnet-relay`, or run the same service as
  a small separate directory node. The wire format and rules are identical, so the choice can change later.

## What was tested (all on one machine, 127.0.0.1)

| Check | Result |
| --- | --- |
| Publish a signed record, page the list, reader verifies signatures | PASS |
| Forged identity and tampered record dropped (`bad-signature`) | PASS |
| Banned identity refused and its record removed (`banned`) | PASS |
| Rate limit per identity (6 per minute, starting value): 10 rapid publishes gave 6 accepted, 4 refused | PASS |
| Withdrawal tombstone with a higher `seq` removes the record at once (Invisible); replay of the older record refused (`stale-seq`) | PASS |
| Future issue time, 1 hour expiry, 500-byte name refused | PASS |
| Paging, 10 per page, no duplicates | PASS |
| Quiet node expires with a 60 s expiry and no goodbye: listed at 55 s, gone at 61 s | PASS |
| 1,000 and 10,000 identities through one session (64 calls in flight): 54k to 72k publishes/s, per call p50 about 1 ms, p99 under 2 ms, no failures | PASS |
| Refresh round of 10,000 identities: about 68k/s, against 333/s needed at a 30 s refresh (about 200x headroom) | PASS |
| Full list of 11,000 records: 22 pages, about 18 ms on loopback; client checking all 11,000 signatures: about 340 ms | PASS |
| Memory: average record about 490 bytes as JSON; process RSS 22 to 44 MB with 11,000 records, client and server in one process | PASS (rough) |
| 40 real nodes (a `weirdnet-net` node each, real TCP) publish to 2 directories in 0.08 s; both list all 40 | PASS |
| Failover: directory 1 stopped, its session fails in 0.10 s ("connection refused"), a new session to directory 2 and a full list take 2 ms | PASS |
| Detail presence over a `weirdnet-service` feed: a trusted node gets a snapshot and live deltas (0.1 ms), an untrusted node is refused (`not-trusted`) | PASS |
| Two-person DM: keyed by a `weirdnet-net` key exchange (offer, answer, derived key, matching short code), sealed with `Profile::seal_msg` | PASS |
| DM offline gap: 3 messages waited on the sender's node, the other node restarted and pulled them (1 ms after it connected), opened all, replied; sender's delivery cursor reached 4 after the receiver's next sync | PASS |
| A third node refused on the DM protocol (`not-a-participant`); a message opened in the wrong direction fails | PASS |

## Findings and decisions needed

1. **Decision: where the directory runs** (relay module or separate node). Recommendation: prototype it as a `[presence]` module in
   `weirdnet-relay` (same node, same operator, same Kademlia and circuits), written up as a proposal and not pushed upstream by this repo.
2. **Two-person DMs need no new crypto.** `weirdnet-net`'s key exchange already gives a pairwise key and `seal_msg`/`open_msg` bind the
   exchange id and direction. `weirdnet-sync` (one user's linked devices) is not needed for this. The contact invite and the exchange
   are therefore the same step.
3. **DM sync trigger is not designed.** The spike pulls on demand. Real use needs "partner came online" events (`Node::events`,
   `Handler::seen`) to start a pull, and a push for the other direction. Delivery receipts come for free from the pull cursor but lag one sync.
4. **Blocked readers.** The list is public and reads were anonymous in the prototype. A blocked identity can still read your base presence
   (already a risk on the collab Page). Hiding from one reader would need authenticated reads plus a per-publisher block list held by the
   directory, which tells the operator who you block. Not built. m3talsmith to decide whether the limit is acceptable (client-side filtering only).
5. **Signature domain and encoding.** The spike signs `songnotes-presence/1\0 + JSON`. A real version needs canonical CBOR and a record
   version field. Verify before the rate limit (done here), so a forger cannot spend someone else's quota.
6. **Cost of a node.** Each `weirdnet-net` node was about 4 threads (194 threads for 40 nodes plus two directories). Fine for one app
   node, relevant only for the load tests.
7. **Version skew.** `weirdnet-relay` 0.6.1 pins `weirdnet-net` `=0.8.2`; the apps would use 0.8.3 or newer. Pins are exact in the relay.

## Not tested (be careful what is claimed)

- Anything over a real network: WAN latency, NAT, hole punching, relay circuits, mobile networks. Every number above is loopback.
- The real `weirdnet-relay` binary or the public relay (nothing was published or sent to it).
- Gossip between directories, many readers at once, a hostile publisher flooding from many identities, memory under a day of churn.
- Android and the Flutter bridge side of the presence client.
- Real DM text beyond a few messages; ordering with two writers (each side writes only its own sequence here).
