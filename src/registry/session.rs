//! One session's view of the ontologies in play.

use super::{
    ImportIri, OntologyHandle, OntologyLoader, OntologyPool, PoolLoader, RegistryError, Resolution,
};

/// The content identity of a registry's pool.
pub type ContentOf<R> = <<R as OntologyRegistry>::Pool as OntologyPool>::ContentId;
/// The error of a registry's loader.
pub type LoaderErrorOf<R> = <<R as OntologyRegistry>::Loader as OntologyLoader>::Error;
/// The error of a registry's operations.
pub type RegistryErrorOf<R> = RegistryError<LoaderErrorOf<R>, ContentOf<R>>;
/// The declaration context of a registry's pool.
pub type DeclarationsOf<R> = <<R as OntologyRegistry>::Pool as OntologyPool>::Declarations;
/// The body stream a registry returns.
pub type PoolItemsOf<'r, R> =
    <<R as OntologyRegistry>::Pool as OntologyPool>::Items<'r, LoaderErrorOf<R>>;

/// One per session, editor tab or validation run; many may coexist over one
/// pool.
///
/// Owns which ontologies and versions are in play, import resolution
/// (catalogs, pinned version IRIs) and the import graph. It always pins a
/// version for each import rather than letting the loader choose.
pub trait OntologyRegistry: Send + Sync {
    /// The shared pool.
    type Pool: OntologyPool;
    /// This registry's loader: one its pool can admit from.
    type Loader: PoolLoader<Self::Pool>;

    /// The shared pool.
    fn pool(&self) -> &Self::Pool;

    /// This registry's loader.
    fn loader(&self) -> &Self::Loader;

    /// Resolve the imports closure of `root`, admitting each document to the
    /// pool, and condense it with
    /// [`ImportGraphBuilder`](super::ImportGraphBuilder). Cycles are allowed.
    /// A root that locates to nothing is [`RegistryError::RootNotFound`]; an
    /// import that does is [`RegistryError::ImportNotFound`].
    fn resolve(
        &self,
        root: &ImportIri,
    ) -> impl Future<Output = Result<Resolution<ContentOf<Self>>, RegistryErrorOf<Self>>> + Send;

    /// The declaration context of a resolved ontology: the pool's
    /// [`declarations`](OntologyPool::declarations) over the stubs of its
    /// imports closure, excluding itself.
    ///
    /// # Errors
    ///
    /// [`RegistryError::NotResolved`] when no resolution of this registry
    /// produced `handle`.
    fn declarations(
        &self,
        handle: &OntologyHandle<ContentOf<Self>>,
    ) -> impl Future<Output = Result<DeclarationsOf<Self>, RegistryErrorOf<Self>>> + Send;

    /// Stream one ontology's body through the pool, decoded under its
    /// declaration context: its ontology annotations and axioms, in no
    /// promised order.
    fn items<'r>(
        &'r self,
        handle: &'r OntologyHandle<ContentOf<Self>>,
    ) -> impl Future<Output = Result<PoolItemsOf<'r, Self>, RegistryErrorOf<Self>>> + Send {
        async move {
            let declarations = self.declarations(handle).await?;
            self.pool().items(self.loader(), handle, declarations).await
        }
    }
}
