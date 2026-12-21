//! What a pool records about a document without decoding its axioms.

use super::OntologyHeader;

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
}

impl<D> DocumentSummary<D> {
    /// Pair a header with the document's declarations.
    #[must_use]
    pub fn new(header: OntologyHeader, declarations: D) -> Self {
        Self {
            header,
            declarations,
        }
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

    /// Separate the header from the declarations.
    #[must_use]
    pub fn into_parts(self) -> (OntologyHeader, D) {
        (self.header, self.declarations)
    }
}
