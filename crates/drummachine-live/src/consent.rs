//! May I record this stream? The capturer's role must include `stream.record` and every owner in the stream's lineage must have
//! consented (once or always), as weirdnet-songnotes decides it. Your own audio is always yours to record.

use weirdnet_songnotes::perm::STREAM_RECORD;
use weirdnet_songnotes::{Session, UserId};

/// Why a recording is refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// The capturer's role does not allow it, or an owner said no.
    Denied { owner: String, why: String },
    /// An owner has not answered yet; ask them (in the collab app).
    NeedsConsent { owner: String },
    /// A lineage entry is not an identity.
    BadLineage(String),
}

/// Check every owner in `lineage` for `me` recording `stream`.
pub fn may_record(session: &Session, me: &UserId, lineage: &[String], stream: &str, now: i64) -> Result<(), Refusal> {
    use weirdnet_songnotes::Decision;
    for owner in lineage {
        let o = UserId::parse(owner).map_err(|_| Refusal::BadLineage(owner.clone()))?;
        if &o == me {
            continue;
        }
        let e = session.can_audio(me, STREAM_RECORD, &o, Some(stream), now);
        match e.decision {
            Decision::Allowed => {}
            Decision::NeedsConsent { .. } => return Err(Refusal::NeedsConsent { owner: owner.clone() }),
            Decision::Denied => return Err(Refusal::Denied { owner: owner.clone(), why: format!("{:?}", e.chain.last()) }),
        }
    }
    Ok(())
}
