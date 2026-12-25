//! Operation-scoped persistence ports. Adapters must enforce authorization and
//! reject any key or attribution outside the transaction's operation.
use muninn_domain::{
    Actor, AnnotationId, AnnotationRevision, CorrectionId, CorrectionRevision, DomainError, Event,
    EventId, Operation, OperationId, Scoped, SourceIdentity,
};
use std::future::Future;

#[derive(Debug, PartialEq, Eq)]
pub enum RepositoryError {
    Domain(DomainError),
    Denied,
    AlreadyExists,
    Unavailable,
}

/// Reads return only the requested snapshot. Versions start at one.
pub trait Repository: Send {
    fn operation(
        &mut self,
        id: OperationId,
    ) -> impl Future<Output = Result<Option<Operation>, RepositoryError>> + Send;

    fn event(
        &mut self,
        key: Scoped<EventId>,
    ) -> impl Future<Output = Result<Option<Event>, RepositoryError>> + Send;

    fn by_source(
        &mut self,
        identity: SourceIdentity<'_>,
    ) -> impl Future<Output = Result<Option<Event>, RepositoryError>> + Send;

    fn annotation(
        &mut self,
        key: Scoped<AnnotationId>,
    ) -> impl Future<Output = Result<Option<AnnotationRevision>, RepositoryError>> + Send;

    fn correction(
        &mut self,
        key: Scoped<CorrectionId>,
    ) -> impl Future<Output = Result<Option<CorrectionRevision>, RepositoryError>> + Send;
}

/// Only a transaction can stage writes. Originals have no update method.
/// Appending version n must atomically require current version n-1 (zero
/// denotes absence), with an unchanged event link and the transaction actor.
/// A stale write returns DomainError::VersionConflict. Drop must abort.
pub trait Transaction: Repository + Sized {
    fn insert_operation(
        &mut self,
        operation: &Operation,
    ) -> impl Future<Output = Result<(), RepositoryError>> + Send;

    fn insert_event(
        &mut self,
        event: &Event,
    ) -> impl Future<Output = Result<(), RepositoryError>> + Send;

    fn append_annotation(
        &mut self,
        revision: &AnnotationRevision,
    ) -> impl Future<Output = Result<(), RepositoryError>> + Send;

    fn append_correction(
        &mut self,
        revision: &CorrectionRevision,
    ) -> impl Future<Output = Result<(), RepositoryError>> + Send;

    fn commit(self) -> impl Future<Output = Result<(), RepositoryError>> + Send;
    fn rollback(self) -> impl Future<Output = Result<(), RepositoryError>> + Send;
}

/// Bind one authenticated actor and operation for the transaction lifetime.
/// Adapters must not acknowledge staged work until commit succeeds.
pub trait TransactionManager {
    type Tx: Transaction;
    fn begin(&self, actor: Actor)
    -> impl Future<Output = Result<Self::Tx, RepositoryError>> + Send;
}

pub mod auth;
pub mod revisions;
