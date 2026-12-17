//! Declarations made outside the document being decoded.

use std::{error::Error, fmt};

use iri_rfc3987::Iri;

use super::EntityKinds;

/// Asynchronous lookup of the declarations made outside one document,
/// in the ontologies of its imports closure.
///
/// Some syntaxes cannot be decoded from one document alone: the RDF reverse
/// mapping types properties, classes and datatypes from their declarations,
/// which may sit in an imported ontology. A registry supplies the context
/// when an ontology is opened; it is backed by the
/// [`DeclarationFacts`](super::DeclarationFacts) a pool keeps on its stubs,
/// so a lookup never reloads an evicted ontology.
///
/// The context is owned by the axiom stream it serves, so implementations
/// are cheap to clone (typically an `Arc`) and `'static`.
pub trait DeclarationContext: Send + Sync {
    /// The kinds `entity` is declared as outside the document; empty when
    /// it is not declared there.
    fn declared_kinds(
        &self,
        entity: &Iri<String>,
    ) -> impl Future<Output = Result<EntityKinds, DeclarationLookupError>> + Send;
}

/// No declarations outside the document: the context of a root without
/// imports, and of syntaxes that never consult one.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct NoDeclarations;

impl DeclarationContext for NoDeclarations {
    fn declared_kinds(
        &self,
        _: &Iri<String>,
    ) -> impl Future<Output = Result<EntityKinds, DeclarationLookupError>> + Send {
        std::future::ready(Ok(EntityKinds::empty()))
    }
}

/// Why a declaration lookup failed, in the context implementation's own
/// error type.
///
/// Boxed because the loader that calls the lookup is generic over contexts
/// and cannot name their error types.
#[derive(Debug)]
pub struct DeclarationLookupError(Box<dyn Error + Send + Sync + 'static>);

impl DeclarationLookupError {
    /// Wrap the context's own error.
    #[must_use]
    pub fn new(error: impl Error + Send + Sync + 'static) -> Self {
        Self(Box::new(error))
    }

    /// The context's own error.
    #[must_use]
    pub fn inner(&self) -> &(dyn Error + Send + Sync + 'static) {
        &*self.0
    }
}

impl fmt::Display for DeclarationLookupError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "declaration lookup failed: {}", self.0)
    }
}

impl Error for DeclarationLookupError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        Some(&*self.0)
    }
}
