//! What a pool records about a document without decoding its axioms.

use super::{DeclarationFacts, OntologyHeader};

/// A document's header and the entities it declares, read without the
/// declaration context and without keeping the ontology annotations or the
/// other axioms.
///
/// The declarations must equal the entities of the `Declaration` axioms the
/// document's body yields under any context, so they can be read before
/// the imports are resolved and stay valid on every later decode.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentSummary {
    header: OntologyHeader,
    declarations: DeclarationFacts,
}

impl DocumentSummary {
    /// Pair a header with the document's declarations.
    #[must_use]
    pub fn new(header: OntologyHeader, declarations: DeclarationFacts) -> Self {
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
    pub fn declarations(&self) -> &DeclarationFacts {
        &self.declarations
    }

    /// Separate the header from the declarations.
    #[must_use]
    pub fn into_parts(self) -> (OntologyHeader, DeclarationFacts) {
        (self.header, self.declarations)
    }
}
