//! Non-fatal findings reported alongside a resolved import graph.

use iri_rfc3987::Iri;

use super::{OntologyHandle, PassedOver};

/// One distinct version or content of an ontology IRI within a closure.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct OntologyVariant<C> {
    version_iri: Option<Iri<String>>,
    content: C,
}

impl<C> OntologyVariant<C> {
    /// Name a variant by its version IRI and content identity.
    #[must_use]
    pub fn new(version_iri: Option<Iri<String>>, content: C) -> Self {
        Self {
            version_iri,
            content,
        }
    }

    /// The declared version IRI, when present.
    #[must_use]
    pub fn version_iri(&self) -> Option<&Iri<String>> {
        self.version_iri.as_ref()
    }

    /// The pool's content identity of this variant.
    #[must_use]
    pub fn content(&self) -> &C {
        &self.content
    }
}

/// A non-fatal finding about a resolved closure. The run continues; the
/// caller decides whether to pin differently and resolve again.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum RegistryDiagnostic<C> {
    /// One closure contains more than one version or content of the same
    /// ontology IRI. Variants are listed in identity order.
    DivergentOntology {
        /// The shared ontology IRI.
        ontology_iri: Iri<String>,
        /// Every distinct variant, at least two.
        variants: Vec<OntologyVariant<C>>,
    },
    /// A document of the closure was not read completely.
    PassedOver {
        /// The ontology, and where its document is.
        ontology: Box<OntologyHandle<C>>,
        /// What was not read.
        passed_over: PassedOver,
    },
}
