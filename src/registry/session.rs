//! One session's view of the ontologies in play.

use super::{ImportIri, OntologyHandle, OntologyLoader, OntologyPool, RegistryError, Resolution};

/// The content identity of a registry's pool.
pub type ContentOf<R> = <<R as OntologyRegistry>::Pool as OntologyPool>::ContentId;
/// The error of a registry's loader.
pub type LoaderErrorOf<R> = <<R as OntologyRegistry>::Loader as OntologyLoader>::Error;
/// The error of a registry's operations.
pub type RegistryErrorOf<R> = RegistryError<LoaderErrorOf<R>, ContentOf<R>>;
/// The axiom stream a registry returns.
pub type PoolAxiomsOf<'r, R> =
    <<R as OntologyRegistry>::Pool as OntologyPool>::Axioms<'r, LoaderErrorOf<R>>;

/// One per session, editor tab or validation run; many may coexist over one
/// pool.
///
/// Owns which ontologies and versions are in play, import resolution
/// (catalogs, pinned version IRIs) and the import graph. It always pins a
/// version for each import rather than letting the loader choose.
pub trait OntologyRegistry: Send + Sync {
    /// The shared pool.
    type Pool: OntologyPool;
    /// This registry's loader.
    type Loader: OntologyLoader;

    /// The shared pool.
    fn pool(&self) -> &Self::Pool;

    /// This registry's loader.
    fn loader(&self) -> &Self::Loader;

    /// Resolve the imports closure of `root`, admitting each document to the
    /// pool, and condense it with
    /// [`ImportGraphBuilder`](super::ImportGraphBuilder). Cycles are allowed.
    fn resolve(
        &self,
        root: &ImportIri,
    ) -> impl Future<Output = Result<Resolution<ContentOf<Self>>, RegistryErrorOf<Self>>> + Send;

    /// Stream one ontology's axioms through the pool.
    fn axioms<'r>(
        &'r self,
        handle: &'r OntologyHandle<ContentOf<Self>>,
    ) -> impl Future<Output = Result<PoolAxiomsOf<'r, Self>, RegistryErrorOf<Self>>> + Send {
        self.pool().axioms(self.loader(), handle)
    }
}
