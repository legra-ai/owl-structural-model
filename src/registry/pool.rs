//! The process-wide, content-deduplicated axiom pool.

use std::{fmt::Debug, hash::Hash};

use futures_core::Stream;

use super::{
    Admission, DeclarationContext, DocumentItem, DocumentSource, OntologyHandle, OntologyLoader,
    RegistryError, RegistryResult, Residency,
};

/// Holds ontology bodies (ontology annotations and axioms) for every registry
/// in a process, at most once per content.
///
/// Passed explicitly to each registry; never global. Eviction leaves the
/// [`OntologyHandle`] stub valid, with its
/// [`DeclarationFacts`](super::DeclarationFacts), and the next read reloads
/// through the caller's loader. Eviction and other cleanup run in the pool's
/// own background work.
pub trait OntologyPool: Send + Sync {
    /// The pool's deduplication key: equal values guarantee identical ontology
    /// annotations and axioms. `Ord` makes it the final, machine-independent tie-breaker
    /// when ordering ontologies.
    type ContentId: Clone + Eq + Ord + Hash + Debug + Send + Sync + 'static;

    /// The body of one ontology, pulled with back-pressure: every ontology
    /// annotation, then the axioms.
    type Items<'p, E>: Stream<Item = Result<DocumentItem, RegistryError<E, Self::ContentId>>>
        + Send
        + Unpin
        + 'p
    where
        Self: 'p,
        E: 'p;

    /// Keeps a handle known to the pool until released.
    type Pin: OntologyPin<Self::ContentId>;

    /// The declarations of a set of stubs, answered from their summary
    /// facts. Cheap to clone; owned by the body streams it serves.
    type Declarations: DeclarationContext + Clone + 'static;

    /// Admit a document and pin it: fingerprint it, find it already present
    /// by fingerprint without decoding, or record its stub from the
    /// loader's [`summarize`](OntologyLoader::summarize). Admitting
    /// identical content twice stores it once. Whether the body is
    /// decoded now or on first read is the pool's choice.
    fn admit<L: OntologyLoader>(
        &self,
        loader: &L,
        source: DocumentSource,
    ) -> impl Future<Output = RegistryResult<Admission<Self::Pin>, L::Error, Self::ContentId>> + Send;

    /// The declaration context over `scope`: the union of the summary facts
    /// of its stubs. Never loads or reloads a body.
    fn declarations<'h>(
        &self,
        scope: impl IntoIterator<Item = &'h OntologyHandle<Self::ContentId>>,
    ) -> Self::Declarations;

    /// Stream the body behind a handle, decoded under `declarations`: its
    /// ontology annotations, then its axioms. A pool accounts for, evicts
    /// and reloads the annotations with the axioms.
    /// When they are not resident, the pool loads them through `loader` and
    /// fails with [`RegistryError::ContentChanged`] if the content differs
    /// from the stub's, or with [`RegistryError::Thrashing`] if reloads
    /// dominate.
    fn items<'p, L: OntologyLoader>(
        &'p self,
        loader: &'p L,
        handle: &'p OntologyHandle<Self::ContentId>,
        declarations: Self::Declarations,
    ) -> impl Future<Output = RegistryResult<Self::Items<'p, L::Error>, L::Error, Self::ContentId>> + Send;

    /// Whether the body is in memory right now.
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
    /// return of eviction budget) and reporting its own typed error. A
    /// registry generic over its pool surfaces it as
    /// [`RegistryError::Pool`](super::RegistryError::Pool).
    fn release(self) -> impl Future<Output = Result<(), Self::Error>> + Send
    where
        Self: Sized;
}
