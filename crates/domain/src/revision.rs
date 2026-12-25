use super::{
    Actor, AnnotationId, CorrectionId, DomainError, EventId, Scoped, Timestamp, validate_text,
};

#[derive(Clone, PartialEq, Eq)]
pub struct Annotation(String);

impl Annotation {
    pub fn new(body: &str) -> Result<Self, DomainError> {
        validate_text("annotation", body, 16_384)?;
        Ok(Self(body.to_owned()))
    }

    pub fn body(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct Correction {
    reason: String,
    content: String,
}

impl Correction {
    pub fn new(reason: &str, content: &str) -> Result<Self, DomainError> {
        validate_text("reason", reason, 1024)?;
        validate_text("correction", content, 16_384)?;
        Ok(Self {
            reason: reason.to_owned(),
            content: content.to_owned(),
        })
    }

    pub fn reason(&self) -> &str {
        &self.reason
    }
    pub fn content(&self) -> &str {
        &self.content
    }
}

pub type AnnotationRevision = Revision<AnnotationId, Annotation>;
pub type CorrectionRevision = Revision<CorrectionId, Correction>;

/// One immutable snapshot. Persist each successor with an atomic version check.
pub struct Revision<Id, Content> {
    key: Scoped<Id>,
    event: Scoped<EventId>,
    version: std::num::NonZeroU32,
    author: Actor,
    at: Timestamp,
    content: Content,
}

impl<Id: Copy, Content> Revision<Id, Content> {
    pub fn first(
        key: Scoped<Id>,
        event: Scoped<EventId>,
        author: Actor,
        at: Timestamp,
        content: Content,
    ) -> Result<Self, DomainError> {
        Self::restore(key, event, std::num::NonZeroU32::MIN, author, at, content)
    }

    /// Rehydrate a single persisted snapshot without replaying the whole history.
    pub fn restore(
        key: Scoped<Id>,
        event: Scoped<EventId>,
        version: std::num::NonZeroU32,
        author: Actor,
        at: Timestamp,
        content: Content,
    ) -> Result<Self, DomainError> {
        if key.operation != event.operation || key.operation != author.operation {
            return Err(DomainError::OperationMismatch);
        }
        Ok(Self {
            key,
            event,
            version,
            author,
            at,
            content,
        })
    }

    pub fn revise(
        &self,
        expected_version: u32,
        author: Actor,
        at: Timestamp,
        content: Content,
    ) -> Result<Self, DomainError> {
        if author.operation != self.key.operation {
            return Err(DomainError::OperationMismatch);
        }
        if expected_version != self.version() {
            return Err(DomainError::VersionConflict {
                expected: expected_version,
                actual: self.version(),
            });
        }
        let version = self
            .version
            .checked_add(1)
            .ok_or(DomainError::VersionExhausted)?;
        Ok(Self {
            key: self.key,
            event: self.event,
            version,
            author,
            at,
            content,
        })
    }

    pub fn key(&self) -> Scoped<Id> {
        self.key
    }
    pub fn event(&self) -> Scoped<EventId> {
        self.event
    }
    pub fn version(&self) -> u32 {
        self.version.get()
    }
    pub fn author(&self) -> Actor {
        self.author
    }
    pub fn at(&self) -> Timestamp {
        self.at
    }
    pub fn content(&self) -> &Content {
        &self.content
    }
}
