//! Typed failures of registries, pools and import-graph construction.

use super::{DocumentSource, ImportIri, PoolFailure, ThrashReport};
use crate::OntologyId;

/// Why an import graph could not be built.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum ImportGraphError {
    /// An import resolved to an anonymous ontology. Anonymous ontologies can
    /// only be roots: an import must name an ontology IRI.
    #[error("{importer:?} imports an anonymous ontology")]
    AnonymousImport {
        /// The importing ontology.
        importer: Box<OntologyId>,
    },
}

/// Why a registry or pool operation failed.
///
/// `E` is the loader's own error; `C` is the pool's content identity. The
/// pool's own failures, which a generic registry cannot name, are boxed in
/// [`RegistryError::Pool`].
/// Large fields are boxed so results stay small.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum RegistryError<E, C> {
    /// The loader failed.
    #[error("ontology source failed: {0}")]
    Source(#[source] E),
    /// The pool failed outside the loader, for example releasing a pin.
    #[error("ontology pool failed: {0}")]
    Pool(#[source] PoolFailure),
    /// No document could be located for the root of a resolution.
    #[error("no document for root {root}")]
    RootNotFound {
        /// The root that resolved to nothing.
        root: Box<ImportIri>,
    },
    /// No document could be located for an import. The message also has the
    /// [locations that the document states](ImportIri::stated_locations).
    #[error("no document for import {import} of {importer:?}{}", import.stated())]
    ImportNotFound {
        /// The ontology declaring the import.
        importer: Box<OntologyId>,
        /// The import that resolved to nothing.
        import: Box<ImportIri>,
    },
    /// The import graph could not be built.
    #[error(transparent)]
    ImportGraph(#[from] ImportGraphError),
    /// The handle was not produced by this registry's resolutions, so its
    /// imports closure, and with it its declaration context, is unknown.
    #[error("{ontology:?} was not resolved by this registry")]
    NotResolved {
        /// The unknown ontology.
        ontology: Box<OntologyId>,
    },
    /// The handle's content is unknown to the pool it was given to: it was
    /// admitted to another pool, or never admitted.
    #[error("{ontology} ({content:?}) was not admitted to this pool")]
    NotAdmitted {
        /// The unknown ontology.
        ontology: Box<OntologyId>,
        /// Its content identity.
        content: C,
    },
    /// A reload produced different content than the stub recorded.
    #[error("content of {} changed on reload: expected {expected:?}, found {found:?}", source_doc.location())]
    ContentChanged {
        /// The document that was reloaded.
        source_doc: Box<DocumentSource>,
        /// The identity recorded in the stub. Boxed, like `found`, so a
        /// large composite identity does not make every result large.
        expected: Box<C>,
        /// The identity of the reloaded content.
        found: Box<C>,
    },
    /// The pool spends its time reloading one ontology instead of serving it.
    /// Fatal to the run that observed it; never retried.
    #[error("thrashing on {ontology}: {report}")]
    Thrashing {
        /// The thrashing ontology.
        ontology: Box<OntologyId>,
        /// Its content identity.
        content: C,
        /// The reload count, the time window, the memory budget and what
        /// tells a too-small budget from a wrong visiting order.
        report: Box<ThrashReport>,
    },
}

impl<E, C> RegistryError<E, C> {
    /// Surface a pool's own error, such as a failed
    /// [`OntologyPin::release`](super::OntologyPin::release).
    #[must_use]
    pub fn pool(error: impl std::error::Error + Send + Sync + 'static) -> Self {
        Self::Pool(PoolFailure::new(error))
    }
}
