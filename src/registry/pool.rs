//! The process-wide, content-deduplicated axiom pool.

use std::{fmt::Debug, hash::Hash};

use futures_core::Stream;

use super::{
    Admission, DocumentSource, OntologyHandle, OntologyLoader, RegistryError, RegistryResult,
    Residency,
};
use crate::Axiom;

/// Holds axioms for every registry in a process, at most once per content.
///
/// Passed explicitly to each registry; never global. Eviction leaves the
/// [`OntologyHandle`] stub valid, and the next read reloads through the
/// caller's loader. Eviction and other cleanup run in the pool's own
/// background work.
pub trait OntologyPool: Send + Sync {
    /// The pool's deduplication key: equal values guarantee identical axiom
    /// content. `Ord` makes it the final, machine-independent tie-breaker
    /// when ordering ontologies.
    type ContentId: Clone + Eq + Ord + Hash + Debug + Send + Sync + 'static;

    /// The axioms of one ontology, pulled with back-pressure.
    type Axioms<'p, E>: Stream<Item = Result<Axiom, RegistryError<E, Self::ContentId>>>
        + Send
        + Unpin
        + 'p
    where
        Self: 'p,
        E: 'p;

    /// Keeps a handle known to the pool until released.
    type Pin: OntologyPin<Self::ContentId>;

    /// Load a document, or find it already present by content, and pin it.
    /// Admitting identical content twice stores the axioms once.
    fn admit<L: OntologyLoader>(
        &self,
        loader: &L,
        source: DocumentSource,
    ) -> impl Future<Output = RegistryResult<Admission<Self::Pin>, L::Error, Self::ContentId>> + Send;

    /// Stream the axioms behind a handle. When they were evicted, the pool
    /// reloads them through `loader` and fails with
    /// [`RegistryError::ContentChanged`] if the content differs, or with
    /// [`RegistryError::Thrashing`] if reloads dominate.
    fn axioms<'p, L: OntologyLoader>(
        &'p self,
        loader: &'p L,
        handle: &'p OntologyHandle<Self::ContentId>,
    ) -> impl Future<Output = RegistryResult<Self::Axioms<'p, L::Error>, L::Error, Self::ContentId>> + Send;

    /// Whether the axioms are in memory right now.
    fn residency(&self, handle: &OntologyHandle<Self::ContentId>) -> Residency;

    /// Pin a handle the caller already holds. Synchronous bookkeeping only.
    fn pin(&self, handle: &OntologyHandle<Self::ContentId>) -> Self::Pin;
}

/// A pin on one handle. Releasing means unpin only.
///
/// [`OntologyPin::release`] is the normal path. `Drop` is the safety net and
/// must do only synchronous, infallible, non-blocking bookkeeping (such as an
/// atomic decrement): never await, block or panic, and stay safe during
/// unwinding.
pub trait OntologyPin<C>: Send + Sync {
    /// Why a release failed.
    type Error: std::error::Error + Send + Sync + 'static;

    /// The pinned handle.
    fn handle(&self) -> &OntologyHandle<C>;

    /// Unpin, doing any asynchronous work (flushing stub facts, awaiting the
    /// return of eviction budget) and reporting its errors.
    fn release(self) -> impl Future<Output = RegistryResult<(), Self::Error, C>> + Send
    where
        Self: Sized;
}
