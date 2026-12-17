//! Typed failures of registries, pools and import-graph construction.

use std::time::Duration;

use super::{DocumentSource, ImportIri};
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
/// `E` is the loader's or pin's own error; `C` is the pool's content identity.
/// Large fields are boxed so results stay small.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum RegistryError<E, C> {
    /// The loader or pin failed.
    #[error("ontology source failed: {0}")]
    Source(#[source] E),
    /// No document could be located for an import.
    #[error("no document for import {import} of {importer:?}")]
    ImportNotFound {
        /// The ontology declaring the import.
        importer: Box<OntologyId>,
        /// The import that resolved to nothing.
        import: Box<ImportIri>,
    },
    /// The import graph could not be built.
    #[error(transparent)]
    ImportGraph(#[from] ImportGraphError),
    /// A reload produced different content than the stub recorded.
    #[error("content of {} changed on reload: expected {expected:?}, found {found:?}", source_doc.location())]
    ContentChanged {
        /// The document that was reloaded.
        source_doc: Box<DocumentSource>,
        /// The identity recorded in the stub.
        expected: C,
        /// The identity of the reloaded content.
        found: C,
    },
    /// The pool spends its time reloading one ontology instead of serving it.
    /// Fatal to the run that observed it; never retried.
    #[error("thrashing on {ontology:?}: {reloads} reloads in {window:?} (load time {load_time:?})")]
    Thrashing {
        /// The thrashing ontology.
        ontology: Box<OntologyId>,
        /// Its content identity.
        content: C,
        /// Reloads observed within the window.
        reloads: u32,
        /// The observation window.
        window: Duration,
        /// The ontology's most recent measured load time.
        load_time: Duration,
    },
}
