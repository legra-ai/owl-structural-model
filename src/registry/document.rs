//! Located documents and what a loader reads from them.

use super::{DocumentLocation, ImportIri};
use crate::OntologyId;

/// The concrete syntax of an ontology document.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum DocumentSyntax {
    /// OWL 2 Functional-Style Syntax.
    Functional,
    /// OWL 2 XML Serialization.
    OwlXml,
    /// OWL 2 Manchester Syntax.
    Manchester,
    /// RDF/XML.
    RdfXml,
    /// Turtle.
    Turtle,
    /// N-Triples.
    NTriples,
    /// JSON-LD.
    JsonLd,
}

/// A located document that a loader can open, and open again after eviction.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DocumentSource {
    location: DocumentLocation,
    syntax: DocumentSyntax,
}

impl DocumentSource {
    /// Pair a location with the syntax of the document found there.
    #[must_use]
    pub fn new(location: DocumentLocation, syntax: DocumentSyntax) -> Self {
        Self { location, syntax }
    }

    /// Where the document is read from.
    #[must_use]
    pub fn location(&self) -> &DocumentLocation {
        &self.location
    }

    /// The document's syntax.
    #[must_use]
    pub fn syntax(&self) -> DocumentSyntax {
        self.syntax
    }
}

/// What a loader reads before the body: the declared identity and the
/// direct imports.
///
/// Its size is bounded by the number of imports the document declares, never
/// by its ontology annotations or axioms; those are the body, streamed as
/// [`DocumentItem`](super::DocumentItem)s. A pool keeps the header on the
/// stub, so it survives eviction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OntologyHeader {
    id: OntologyId,
    imports: Vec<ImportIri>,
}

impl OntologyHeader {
    /// Describe a document's identity and direct imports.
    #[must_use]
    pub fn new(id: OntologyId, imports: Vec<ImportIri>) -> Self {
        Self { id, imports }
    }

    /// The declared ontology identity.
    #[must_use]
    pub fn id(&self) -> &OntologyId {
        &self.id
    }

    /// The direct imports, in document order.
    pub fn imports(&self) -> impl ExactSizeIterator<Item = &ImportIri> {
        self.imports.iter()
    }
}

/// An opened document: its header and the stream of its body, the ontology
/// annotations followed by the axioms.
#[derive(Debug)]
pub struct OpenedDocument<S> {
    header: OntologyHeader,
    items: S,
}

impl<S> OpenedDocument<S> {
    /// Pair a header with the body stream that follows it.
    #[must_use]
    pub fn new(header: OntologyHeader, items: S) -> Self {
        Self { header, items }
    }

    /// The document's header.
    #[must_use]
    pub fn header(&self) -> &OntologyHeader {
        &self.header
    }

    /// Separate the header from the body stream.
    #[must_use]
    pub fn into_parts(self) -> (OntologyHeader, S) {
        (self.header, self.items)
    }
}
