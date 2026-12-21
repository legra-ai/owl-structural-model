//! The process-wide, content-deduplicated axiom pool.

use std::{fmt::Debug, hash::Hash};

use futures_core::Stream;

use super::{
    Admission, DeclarationContext, DocumentItem, DocumentSource, OntologyHandle, PoolLoader,
    RegistryError, RegistryResult, Residency,
};

/// Holds ontology bodies (ontology annotations and axioms) for every registry
/// in a process, at most once per content.
///
/// Passed explicitly to each registry; never global. Eviction leaves the
/// [`OntologyHandle`] stub valid, with its
/// [`StubDeclarations`](Self::StubDeclarations), and the next read reloads
/// through the caller's loader. Eviction and other cleanup run in the pool's
/// own background work.
///
/// Every method that takes a loader takes a [`PoolLoader<Self>`]: a loader
/// whose fingerprint and declarations this pool can use.
pub trait OntologyPool: Send + Sync {
    /// The pool's deduplication key: equal values guarantee identical ontology
    /// annotations and axioms. `Ord` makes it the final, machine-independent tie-breaker
    /// when ordering ontologies. It is derived from a loader's fingerprint
    /// by [`FromFingerprint`](super::FromFingerprint).
    type ContentId: Clone + Eq + Ord + Hash + Debug + Send + Sync + 'static;

    /// What the pool keeps on a stub of one document's declarations, built
    /// `From` the loader's
    /// [`Declarations`](super::OntologyLoader::Declarations). It outlives
    /// eviction, so it is either small (a reference into storage) or
    /// memory the pool owns up to (in-memory
    /// [`DeclarationFacts`](super::DeclarationFacts)). It may be an empty
    /// marker: such a pool asks the loader for each document's lookup when
    /// it builds a scope's context
    /// ([`OntologyLoader::declarations`](super::OntologyLoader::declarations)).
    type StubDeclarations: Send + Sync + 'static;

    /// The declarations of a set of stubs, as one lookup. Cheap to clone;
    /// owned by the body streams it serves.
    type Declarations: DeclarationContext + Clone + 'static;

    /// The body of one ontology, pulled with back-pressure: its ontology
    /// annotations and axioms, in no promised order.
    type Items<'p, E>: Stream<Item = Result<DocumentItem, RegistryError<E, Self::ContentId>>>
        + Send
        + Unpin
        + 'p
    where
        Self: 'p,
        E: 'p;

    /// Keeps a handle known to the pool until released.
    type Pin: OntologyPin<Self::ContentId>;

    /// Admit a document and pin it: fingerprint it, find it already present
    /// by its content identity without decoding, or record its stub from
    /// the loader's [`summarize`](super::OntologyLoader::summarize).
    /// Admitting identical content twice stores it once. Whether the body
    /// is decoded now or on first read is the pool's choice.
    fn admit<L: PoolLoader<Self>>(
        &self,
        loader: &L,
        source: DocumentSource,
    ) -> impl Future<Output = RegistryResult<Admission<Self::Pin>, L::Error, Self::ContentId>> + Send;

    /// The declaration context over `scope`: one lookup that answers with
    /// the union of what the stubs of `scope` declare.
    ///
    /// Asynchronous and given the loader, so a pool may do storage work to
    /// build it; the lookups themselves are asynchronous as well
    /// ([`DeclarationContext::declared_kinds`]). A pool avoids reloading a
    /// body to answer where it can: from what its stubs keep, or from the
    /// loader's own storage
    /// ([`OntologyLoader::declarations`](super::OntologyLoader::declarations)
    /// gives one document's lookup again).
    ///
    /// # Errors
    ///
    /// [`RegistryError::NotAdmitted`] when a handle of `scope` is unknown
    /// to this pool: a context that silently left an ontology out would
    /// decode differently.
    fn declarations<'p, L: PoolLoader<Self>>(
        &'p self,
        loader: &'p L,
        scope: &'p [OntologyHandle<Self::ContentId>],
    ) -> impl Future<Output = RegistryResult<Self::Declarations, L::Error, Self::ContentId>> + Send;

    /// Stream the body behind a handle, decoded under `declarations`: its
    /// ontology annotations and axioms. A pool accounts for, evicts and
    /// reloads the annotations with the axioms.
    /// When they are not resident, the pool loads them through `loader` and
    /// fails with [`RegistryError::ContentChanged`] if the content differs
    /// from the stub's, or with [`RegistryError::Thrashing`] if reloads
    /// dominate.
    fn items<'p, L: PoolLoader<Self>>(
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
