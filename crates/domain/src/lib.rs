//! Domain values are validated before construction and independent of storage.
mod observation;
mod revision;

pub use observation::*;
pub use revision::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DomainError {
    InvalidId,
    InvalidTimestamp,
    InvalidField(&'static str),
    UnsupportedSchema,
    OperationMismatch,
    VersionConflict { expected: u32, actual: u32 },
    VersionExhausted,
}

impl std::fmt::Display for DomainError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for DomainError {}

// Validate the UUID version and RFC variant on the decoded 16-byte value.
// Generation and textual parsing belong to adapters.
macro_rules! ids {
    ($($name:ident),+) => {$(
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub struct $name(u128);

        impl TryFrom<u128> for $name {
            type Error = DomainError;

            fn try_from(bits: u128) -> Result<Self, DomainError> {
                if (bits >> 76) & 0xf != 7 || (bits >> 62) & 3 != 2 {
                    return Err(DomainError::InvalidId);
                }
                Ok(Self(bits))
            }
        }

        impl $name {
            pub fn bits(self) -> u128 { self.0 }
        }
    )+};
}

ids!(
    OperationId,
    UserId,
    ServiceId,
    SourceId,
    EventId,
    AnnotationId,
    CorrectionId
);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Scoped<T> {
    pub operation: OperationId,
    pub id: T,
}

/// A stable identity survives session and credential rotation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Principal {
    User(UserId),
    Service(ServiceId),
}

pub type Actor = Scoped<Principal>;

/// UTC Unix microseconds, restricted to four-digit calendar years 0001–9999.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Timestamp(i64);

impl Timestamp {
    /// Seconds are rounded down, including for timestamps before the epoch.
    pub fn new(seconds: i64, nanos: u32) -> Result<Self, DomainError> {
        if !(-62_135_596_800..=253_402_300_799).contains(&seconds)
            || nanos >= 1_000_000_000
            || !nanos.is_multiple_of(1_000)
        {
            return Err(DomainError::InvalidTimestamp);
        }
        Ok(Self(seconds * 1_000_000 + i64::from(nanos / 1_000)))
    }

    pub fn unix_micros(self) -> i64 {
        self.0
    }
}

fn validate_text(field: &'static str, text: &str, max: usize) -> Result<(), DomainError> {
    if text.len() > max || text.trim().is_empty() || text.contains('\0') {
        return Err(DomainError::InvalidField(field));
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OperationStatus {
    Active,
    Archived,
}

pub struct Operation {
    id: OperationId,
    name: String,
    creator: UserId,
    created_at: Timestamp,
    status: OperationStatus,
}

impl Operation {
    pub fn new(
        id: OperationId,
        name: &str,
        creator: UserId,
        created_at: Timestamp,
    ) -> Result<Self, DomainError> {
        Self::restore(id, name, creator, created_at, OperationStatus::Active)
    }

    pub fn restore(
        id: OperationId,
        name: &str,
        creator: UserId,
        created_at: Timestamp,
        status: OperationStatus,
    ) -> Result<Self, DomainError> {
        validate_text("name", name, 128)?;
        Ok(Self {
            id,
            name: name.to_owned(),
            creator,
            created_at,
            status,
        })
    }

    pub fn id(&self) -> OperationId {
        self.id
    }
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn creator(&self) -> UserId {
        self.creator
    }
    pub fn created_at(&self) -> Timestamp {
        self.created_at
    }
    pub fn status(&self) -> OperationStatus {
        self.status
    }
}
