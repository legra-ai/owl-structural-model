//! What a pool records about a document without decoding its axioms.

use super::{OntologyHeader, PassedOver};

/// A document's header and its declarations `D`, read without the
/// declaration context and without keeping the ontology annotations or the
/// other axioms.
///
/// `D` is the loader's [`Declarations`](super::OntologyLoader::Declarations):
/// in-memory [`DeclarationFacts`](super::DeclarationFacts), or a reference
/// that answers lookups from the loader's storage. Whatever it is, it must
/// answer with exactly the entities of the `Declaration` axioms the
/// document's body yields under any context, so it can be read before the
/// imports are resolved and stays valid on every later decode.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentSummary<D> {
    header: OntologyHeader,
    declarations: D,
    passed_over: PassedOver,
}

impl<D> DocumentSummary<D> {
    /// Pair a header with the document's declarations.
    #[must_use]
    pub fn new(header: OntologyHeader, declarations: D) -> Self {
        Self {
            header,
            declarations,
            passed_over: PassedOver::NOTHING,
        }
    }

    /// The same, for a document of which `passed_over` was not read.
    #[must_use]
    pub fn with_passed_over(mut self, passed_over: PassedOver) -> Self {
        self.passed_over = passed_over;
        self
    }

    /// What was not read of the document.
    #[must_use]
    pub fn passed_over(&self) -> PassedOver {
        self.passed_over
    }

    /// The document's header.
    #[must_use]
    pub fn header(&self) -> &OntologyHeader {
        &self.header
    }

    /// The entities the document declares.
    #[must_use]
    pub fn declarations(&self) -> &D {
        &self.declarations
    }

    /// The header, the declarations, and what was not read.
    #[must_use]
    pub fn split(self) -> (OntologyHeader, D, PassedOver) {
        (self.header, self.declarations, self.passed_over)
    }

    /// The same as [`split`](Self::split) without what was not read. It goes
    /// in a later release, because a caller of it drops that without noticing.
    #[must_use]
    pub fn into_parts(self) -> (OntologyHeader, D) {
        (self.header, self.declarations)
    }
}
