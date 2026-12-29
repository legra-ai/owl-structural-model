//! IRI newtypes for import targets and document locations.

use std::{
    fmt,
    hash::{Hash, Hasher},
};

use iri_rfc3987::{Iri, IriRef};

/// The IRI an `Import(...)` directive names: an ontology IRI or a version IRI.
///
/// Some syntaxes let a document state where a copy of the imported ontology
/// is. Those references are kept with the IRI, for messages. They don't say
/// which ontology is imported, so they don't count when two imports are
/// compared.
#[derive(Debug, Clone)]
pub struct ImportIri {
    iri: Iri<String>,
    // bounded: what one import directive states.
    stated_locations: Box<[IriRef<String>]>,
}

impl ImportIri {
    /// Name an import target.
    #[must_use]
    pub fn new(iri: Iri<String>) -> Self {
        Self {
            iri,
            stated_locations: Box::default(),
        }
    }

    /// The same import, of a document that states where copies of the ontology
    /// are, the preferred one first.
    #[must_use]
    pub fn with_stated_locations(
        mut self,
        locations: impl IntoIterator<Item = IriRef<String>>,
    ) -> Self {
        self.stated_locations = locations.into_iter().collect();
        self
    }

    /// The named IRI.
    #[must_use]
    pub fn iri(&self) -> &Iri<String> {
        &self.iri
    }

    /// Where the document says that copies of the ontology are, as written: a
    /// reference may be relative.
    ///
    /// Nothing in this crate opens them. A loader that does trusts whoever
    /// wrote the document.
    pub fn stated_locations(&self) -> impl ExactSizeIterator<Item = &IriRef<String>> {
        self.stated_locations.iter()
    }

    /// The first stated locations as the end of a message, and how many more
    /// there are; empty without any.
    pub(super) const fn stated(&self) -> Stated<'_> {
        Stated(self)
    }
}

impl PartialEq for ImportIri {
    fn eq(&self, other: &Self) -> bool {
        self.iri == other.iri
    }
}

impl Eq for ImportIri {}

impl Hash for ImportIri {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.iri.hash(state);
    }
}

impl fmt::Display for ImportIri {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.iri.as_str())
    }
}

/// See [`ImportIri::stated`].
pub(super) struct Stated<'a>(&'a ImportIri);

impl Stated<'_> {
    /// How many locations one message names. The document decides how many it
    /// states.
    const NAMED: usize = 3;
}

impl fmt::Display for Stated<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut locations = self.0.stated_locations();
        for (index, location) in locations.by_ref().take(Self::NAMED).enumerate() {
            let before = if index == 0 {
                "; the document says that a copy is at "
            } else {
                " or "
            };
            write!(formatter, "{before}{}", location.as_str())?;
        }
        match locations.len() {
            0 => Ok(()),
            more => write!(formatter, " and {more} more"),
        }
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
