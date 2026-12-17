//! The machine-independent order of ontologies inside an import cycle.

use std::cmp::Ordering;

use iri_rfc3987::Iri;

use super::OntologyHandle;

impl<C: Ord> OntologyHandle<C> {
    /// Compare by ontology IRI, then version IRI (absent first), then content
    /// identity.
    ///
    /// The document source never takes part: a location differs between
    /// machines, so it would make the order differ too.
    #[must_use]
    pub fn identity_cmp(&self, other: &Self) -> Ordering {
        fn text(iri: Option<&Iri<String>>) -> Option<&str> {
            iri.map(Iri::as_str)
        }
        text(self.id().ontology_iri())
            .cmp(&text(other.id().ontology_iri()))
            .then_with(|| text(self.id().version_iri()).cmp(&text(other.id().version_iri())))
            .then_with(|| self.content().cmp(other.content()))
    }
}
