use super::{Actor, DomainError, EventId, Scoped, SourceId, Timestamp, validate_text};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

#[derive(Clone, PartialEq, Eq, Hash)]
pub struct IdempotencyKey(String);

impl IdempotencyKey {
    pub fn new(key: &str) -> Result<Self, DomainError> {
        if key.is_empty() || key.len() > 128 || !key.bytes().all(|b| b.is_ascii_graphic()) {
            return Err(DomainError::InvalidField("idempotency_key"));
        }
        Ok(Self(key.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A caller retry and an upstream observation have distinct namespaces.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct RequestIdentity {
    pub caller: Actor,
    pub key: IdempotencyKey,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct SourceIdentity<'a> {
    source: Scoped<SourceId>,
    external_id: &'a str,
}

impl<'a> SourceIdentity<'a> {
    pub fn source(self) -> Scoped<SourceId> {
        self.source
    }
    pub fn external_id(self) -> &'a str {
        self.external_id
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SchemaVersion {
    V1 = 1,
}

impl TryFrom<u32> for SchemaVersion {
    type Error = DomainError;

    fn try_from(version: u32) -> Result<Self, DomainError> {
        match version {
            1 => Ok(Self::V1),
            _ => Err(DomainError::UnsupportedSchema),
        }
    }
}

/// The submitted fields only. Exact UTF-8 is preserved, including whitespace.
#[derive(Clone, PartialEq, Eq)]
pub struct Observation {
    schema: SchemaVersion,
    source_event_id: Option<String>,
    event_type: String,
    occurred_at: Timestamp,
    summary: String,
    attributes: BTreeMap<String, String>,
}

impl Observation {
    pub fn new(
        schema: SchemaVersion,
        source_event_id: Option<&str>,
        event_type: &str,
        occurred_at: Timestamp,
        summary: &str,
        attributes: &[(&str, &str)],
    ) -> Result<Self, DomainError> {
        if let Some(id) = source_event_id {
            validate_text("source_event_id", id, 256)?;
        }
        validate_text("event_type", event_type, 128)?;
        validate_text("summary", summary, 4096)?;
        if attributes.len() > 64 {
            return Err(DomainError::InvalidField("attributes"));
        }
        let mut fields = BTreeMap::new();
        let mut bytes = 0;
        for &(key, value) in attributes {
            validate_text("attribute_key", key, 128)?;
            if value.len() > 4096 || value.contains('\0') {
                return Err(DomainError::InvalidField("attribute_value"));
            }
            bytes += key.len() + value.len();
            if bytes > 32_768 || fields.insert(key.to_owned(), value.to_owned()).is_some() {
                return Err(DomainError::InvalidField("attributes"));
            }
        }
        Ok(Self {
            schema,
            source_event_id: source_event_id.map(str::to_owned),
            event_type: event_type.to_owned(),
            occurred_at,
            summary: summary.to_owned(),
            attributes: fields,
        })
    }

    pub fn schema(&self) -> SchemaVersion {
        self.schema
    }
    pub fn source_event_id(&self) -> Option<&str> {
        self.source_event_id.as_deref()
    }
    /// Available before allocating an event ID or receipt timestamp.
    pub fn source_identity(&self, source: Scoped<SourceId>) -> Option<SourceIdentity<'_>> {
        self.source_event_id().map(|external_id| SourceIdentity {
            source,
            external_id,
        })
    }

    pub fn event_type(&self) -> &str {
        &self.event_type
    }
    pub fn occurred_at(&self) -> Timestamp {
        self.occurred_at
    }
    pub fn summary(&self) -> &str {
        &self.summary
    }
    pub fn attributes(&self) -> &BTreeMap<String, String> {
        &self.attributes
    }

    /// Length framing distinguishes adjacent fields, even with embedded separators.
    /// A present source event ID cannot be empty.
    pub fn canonical_bytes(&self) -> Vec<u8> {
        fn field(out: &mut Vec<u8>, text: &str) {
            out.extend_from_slice(&(text.len() as u32).to_be_bytes());
            out.extend_from_slice(text.as_bytes());
        }
        let mut bytes = vec![self.schema as u8];
        field(&mut bytes, self.source_event_id().unwrap_or_default());
        field(&mut bytes, &self.event_type);
        bytes.extend_from_slice(&self.occurred_at.unix_micros().to_be_bytes());
        field(&mut bytes, &self.summary);
        for (key, value) in &self.attributes {
            field(&mut bytes, key);
            field(&mut bytes, value);
        }
        bytes
    }
}

/// An accepted original has no mutable access to its submitted fields.
///
/// ```compile_fail
/// use muninn_domain::{Event, Observation};
/// fn replace(event: &mut Event, other: Observation) {
///     *event.original() = other;
/// }
/// ```
pub struct Event {
    key: Scoped<EventId>,
    source: Scoped<SourceId>,
    actor: Actor,
    received_at: Timestamp,
    original: Observation,
    digest: [u8; 32],
}

impl Event {
    pub fn new(
        key: Scoped<EventId>,
        source: Scoped<SourceId>,
        actor: Actor,
        received_at: Timestamp,
        original: Observation,
    ) -> Result<Self, DomainError> {
        if key.operation != actor.operation || key.operation != source.operation {
            return Err(DomainError::OperationMismatch);
        }
        let digest = Sha256::digest(original.canonical_bytes()).into();
        Ok(Self {
            key,
            source,
            actor,
            received_at,
            original,
            digest,
        })
    }

    pub fn key(&self) -> Scoped<EventId> {
        self.key
    }
    pub fn source(&self) -> Scoped<SourceId> {
        self.source
    }
    pub fn actor(&self) -> Actor {
        self.actor
    }
    pub fn received_at(&self) -> Timestamp {
        self.received_at
    }
    pub fn original(&self) -> &Observation {
        &self.original
    }
    pub fn digest(&self) -> &[u8; 32] {
        &self.digest
    }

    pub fn source_identity(&self) -> Option<SourceIdentity<'_>> {
        self.original.source_identity(self.source)
    }
}
