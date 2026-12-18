//! The ontology stub that outlives eviction.

use super::DocumentSource;
use crate::OntologyId;

/// A stub for one ontology in a pool: always valid, whether or not its body
/// is resident, and cheap to clone.
///
/// `C` is the pool's content identity (`OntologyPool::ContentId`). The handle
/// carries everything needed to reload the body after eviction.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct OntologyHandle<C> {
    id: OntologyId,
    content: C,
    source: DocumentSource,
}

impl<C> OntologyHandle<C> {
    /// Describe an admitted ontology.
    #[must_use]
    pub fn new(id: OntologyId, content: C, source: DocumentSource) -> Self {
        Self {
            id,
            content,
            source,
        }
    }

    /// The declared ontology identity.
    #[must_use]
    pub fn id(&self) -> &OntologyId {
        &self.id
    }

    /// The pool's content identity: equal values mean identical ontology
    /// annotations and axioms.
    #[must_use]
    pub fn content(&self) -> &C {
        &self.content
    }

    /// Where the body is reloaded from after eviction.
    #[must_use]
    pub fn source(&self) -> &DocumentSource {
        &self.source
    }
}

/// Whether a pool currently holds an ontology's body (its ontology
/// annotations and axioms) in memory.
///
/// A snapshot: it may change immediately after it is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Residency {
    /// The body is in memory.
    Resident,
    /// Only the stub remains; the next read reloads the body.
    Evicted,
}
