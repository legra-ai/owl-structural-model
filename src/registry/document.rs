//! Located documents and what a loader reads from them.

use std::fmt;

use super::{DocumentLocation, ImportIri, PassedOver};
use crate::OntologyId;

/// How an ontology document is written down: a concrete syntax, or none
/// when the document is a graph already held in a store.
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
    /// OWL 2 in JSON.
    OwlJson,
    /// Notation3.
    N3,
    /// `RDFa` in HTML or XML.
    Rdfa,
    /// OBO Flat File Format.
    Obo,
    /// An RDF graph held in a store, already parsed: there is no text and
    /// no concrete syntax. The [`DocumentLocation`] names the graph in the
    /// store.
    StoredGraph,
}

impl DocumentSyntax {
    /// Every syntax that this version knows, for lists and help texts.
    pub const ALL: &'static [Self] = &[
        Self::Functional,
        Self::OwlXml,
        Self::Manchester,
        Self::RdfXml,
        Self::Turtle,
        Self::NTriples,
        Self::JsonLd,
        Self::OwlJson,
        Self::N3,
        Self::Rdfa,
        Self::Obo,
        Self::StoredGraph,
    ];

    /// Whether the document is an RDF graph, in a concrete RDF syntax or
    /// stored: its axioms are read by the RDF reverse mapping.
    #[must_use]
    pub const fn is_rdf(self) -> bool {
        matches!(
            self,
            Self::RdfXml
                | Self::Turtle
                | Self::NTriples
                | Self::JsonLd
                | Self::N3
                | Self::Rdfa
                | Self::StoredGraph
        )
    }

    /// Whether the document is text in a concrete syntax, which a parser
    /// reads; `false` for a stored graph.
    #[must_use]
    pub const fn is_text(self) -> bool {
        !matches!(self, Self::StoredGraph)
    }

    /// Whether decoding depends on the declaration context: the RDF
    /// reverse mapping types entities from declarations that may sit in an
    /// imported ontology. So does Manchester Syntax for a property in a
    /// restriction (`p some x` is an object or a data restriction), and OBO
    /// for a relation. The Functional-Style, OWL/XML and OWL/JSON grammars
    /// say what each entity is. A pool that shares one decoded body between
    /// readers keys it by the context when this is `true`.
    #[must_use]
    pub const fn decodes_under_declarations(self) -> bool {
        self.is_rdf() || matches!(self, Self::Manchester | Self::Obo)
    }
}

/// The name of the syntax as its specification writes it, for messages.
impl fmt::Display for DocumentSyntax {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.pad(match self {
            Self::Functional => "OWL 2 Functional-Style Syntax",
            Self::OwlXml => "OWL/XML",
            Self::Manchester => "OWL 2 Manchester Syntax",
            Self::RdfXml => "RDF/XML",
            Self::Turtle => "Turtle",
            Self::NTriples => "N-Triples",
            Self::JsonLd => "JSON-LD",
            Self::OwlJson => "OWL/JSON",
            Self::N3 => "Notation3",
            Self::Rdfa => "RDFa",
            Self::Obo => "OBO Flat File Format",
            Self::StoredGraph => "a stored RDF graph",
        })
    }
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
/// annotations and the axioms.
#[derive(Debug)]
pub struct OpenedDocument<S> {
    header: OntologyHeader,
    items: S,
    passed_over: PassedOver,
}

impl<S> OpenedDocument<S> {
    /// Pair a header with the body stream that follows it.
    #[must_use]
    pub fn new(header: OntologyHeader, items: S) -> Self {
        Self {
            header,
            items,
            passed_over: PassedOver::NOTHING,
        }
    }

    /// The same, for a document of which `passed_over` was not read.
    #[must_use]
    pub fn with_passed_over(mut self, passed_over: PassedOver) -> Self {
        self.passed_over = passed_over;
        self
    }

    /// What was not read of the document, as far as it is known before the
    /// items. A program that reads a document only once hears of it here.
    #[must_use]
    pub fn passed_over(&self) -> PassedOver {
        self.passed_over
    }

    /// The same document with another stream of the same items.
    #[must_use]
    pub fn map_items<T>(self, map: impl FnOnce(S) -> T) -> OpenedDocument<T> {
        OpenedDocument {
            header: self.header,
            items: map(self.items),
            passed_over: self.passed_over,
        }
    }

    /// The document's header.
    #[must_use]
    pub fn header(&self) -> &OntologyHeader {
        &self.header
    }

    /// The header, the body stream, and what was not read as far as it is
    /// known before the items. The rest is known after the last item:
    /// [`OntologyFormat::passed_over`](crate::OntologyFormat::passed_over).
    #[must_use]
    pub fn split(self) -> (OntologyHeader, S, PassedOver) {
        (self.header, self.items, self.passed_over)
    }

    /// The same as [`split`](Self::split) without what was not read. It goes
    /// in a later release, because a caller of it drops that without noticing.
    #[must_use]
    pub fn into_parts(self) -> (OntologyHeader, S) {
        (self.header, self.items)
    }
}
