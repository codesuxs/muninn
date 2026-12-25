//! Validated writes use the same append-only port for both stream types.
use crate::{RepositoryError, Transaction};
use muninn_domain::{
    Actor, Annotation, AnnotationId, AnnotationRevision, Correction, CorrectionId,
    CorrectionRevision, EventId, Scoped, Timestamp,
};

pub enum RevisionChange {
    Annotation(AnnotationId, Annotation),
    Correction(CorrectionId, Correction),
}
pub struct Append {
    pub author: Actor,
    pub event: Scoped<EventId>,
    pub change: RevisionChange,
    pub at: Timestamp,
    pub expected: u32,
}

impl Append {
    /// The caller must authorize the initial author before calling this method.
    pub async fn apply(self, tx: &mut impl Transaction) -> Result<(), RepositoryError> {
        let operation = self.author.operation;
        macro_rules! append {
            ($revision:ty,$id:ident,$content:ident,$load:ident,$save:ident) => {{
                let key = Scoped { operation, id: $id };
                let next = if self.expected == 0 {
                    <$revision>::first(key, self.event, self.author, self.at, $content)
                } else {
                    let latest = tx.$load(key).await?.ok_or(RepositoryError::Denied)?;
                    if latest.event() != self.event || latest.author() != self.author {
                        return Err(RepositoryError::Denied);
                    }
                    latest.revise(self.expected, self.author, self.at, $content)
                }
                .map_err(RepositoryError::Domain)?;
                tx.$save(&next).await
            }};
        }
        match self.change {
            RevisionChange::Annotation(id, note) => {
                append!(AnnotationRevision, id, note, annotation, append_annotation)
            }
            RevisionChange::Correction(id, edit) => {
                append!(CorrectionRevision, id, edit, correction, append_correction)
            }
        }
    }
}
