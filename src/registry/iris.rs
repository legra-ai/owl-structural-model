//! IRI newtypes for import targets and document locations.

use std::fmt;

use iri_rfc3987::Iri;

/// The IRI an `Import(...)` directive names: an ontology IRI or a version IRI.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ImportIri(Iri<String>);

impl ImportIri {
    /// Name an import target.
    #[must_use]
    pub fn new(iri: Iri<String>) -> Self {
        Self(iri)
    }

    /// The named IRI.
    #[must_use]
    pub fn iri(&self) -> &Iri<String> {
        &self.0
    }
}

impl fmt::Display for ImportIri {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.0.as_str())
    }
}

/// Where a loader fetches a document's bytes from: a file, a URL, a
/// catalog-mapped IRI or a store reference.
///
/// A location depends on the machine. It says where to read, never which
/// ontology was read, and it never takes part in an ordering.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DocumentLocation(Iri<String>);

impl DocumentLocation {
    /// Name a document location.
    #[must_use]
    pub fn new(iri: Iri<String>) -> Self {
        Self(iri)
    }

    /// The location IRI.
    #[must_use]
    pub fn iri(&self) -> &Iri<String> {
        &self.0
    }
}

impl fmt::Display for DocumentLocation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.0.as_str())
    }
}
