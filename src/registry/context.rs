//! Declarations made outside the document being decoded.

use std::{error::Error, fmt, sync::Arc};

use iri_rfc3987::Iri;

use super::{ApproxBytes, EntityKinds, PropertyUse};

/// Asynchronous lookup of declarations: which entity kinds an IRI is
/// declared as, in one document or in a set of documents.
///
/// Some syntaxes cannot be decoded from one document alone: the RDF reverse
/// mapping types properties, classes and datatypes from their declarations,
/// which may sit in an imported ontology. A registry supplies the context
/// of an ontology's imports closure when the ontology is opened.
///
/// The trait is used at two levels. A loader describes **one document's**
/// declarations with it ([`OntologyLoader::Declarations`](super::OntologyLoader::Declarations)),
/// and a pool describes **a scope of documents** with it
/// ([`OntologyPool::Declarations`](super::OntologyPool::Declarations)). An
/// implementation answers from wherever the declarations live:
///
/// - [`DeclarationFacts`](super::DeclarationFacts) answers from a map in
///   memory, one entry per declared entity;
/// - an implementation over a store awaits a lookup in that store, and
///   holds no more than a reference to it.
///
/// Either way a lookup should not decode an ontology's body again where
/// the implementation can avoid it.
///
/// A scope context is owned by the body stream it serves, so it is cheap to
/// clone (typically an `Arc`) and `'static`.
pub trait DeclarationContext: Send + Sync {
    /// The kinds `entity` is declared as outside the document; empty when
    /// it is not declared there.
    fn declared_kinds(
        &self,
        entity: &Iri<String>,
    ) -> impl Future<Output = Result<EntityKinds, DeclarationLookupError>> + Send;

    /// How `property` is used outside the document, by documents that do not
    /// declare it themselves. A decoder asks only when its caller allows it to
    /// guess the kind of a property without a declaration.
    ///
    /// The provided implementation knows of no use. A context of several
    /// others gives the [`union`](PropertyUse::union) of theirs.
    fn property_use(
        &self,
        property: &Iri<String>,
    ) -> impl Future<Output = Result<PropertyUse, DeclarationLookupError>> + Send {
        let _ = property;
        std::future::ready(Ok(PropertyUse::NONE))
    }

    /// The memory that this context keeps its declarations in. A pool counts
    /// it in its budget for as long as it keeps the context.
    ///
    /// The provided implementation says that it keeps none, which fits a
    /// reference into a store. An implementation with a table in memory gives
    /// the size of that table; if it does not, a pool cannot tell its caller.
    fn approx_bytes(&self) -> ApproxBytes {
        ApproxBytes::ZERO
    }
}

impl<T: DeclarationContext + ?Sized> DeclarationContext for Arc<T> {
    fn declared_kinds(
        &self,
        entity: &Iri<String>,
    ) -> impl Future<Output = Result<EntityKinds, DeclarationLookupError>> + Send {
        (**self).declared_kinds(entity)
    }

    fn property_use(
        &self,
        property: &Iri<String>,
    ) -> impl Future<Output = Result<PropertyUse, DeclarationLookupError>> + Send {
        (**self).property_use(property)
    }

    fn approx_bytes(&self) -> ApproxBytes {
        (**self).approx_bytes()
    }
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
