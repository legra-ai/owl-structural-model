//! What the body of an opened document yields.

use crate::{Annotation, Axiom};

/// One item of a document's body: an annotation of the ontology itself, or
/// an axiom.
///
/// A body stream yields every ontology annotation before its first axiom,
/// so a consumer that wants only the annotations stops pulling at the first
/// axiom and never pays for the rest. Ontology annotations are not part of
/// [`OntologyHeader`](super::OntologyHeader): a header stays on a stub
/// after eviction and must stay small, while one ontology's annotations
/// (change notes, long literals) have no bound.
///
/// An annotation carries its own nested annotations.
// An axiom is almost every item of a body, so the rare annotation is the
// boxed variant: the item stays the size of an axiom, and no axiom pays an
// allocation.
#[expect(clippy::large_enum_variant, reason = "axioms dominate the stream")]
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum DocumentItem {
    /// An annotation of the ontology, with its nested annotations.
    OntologyAnnotation(Box<Annotation>),
    /// An axiom of the ontology.
    Axiom(Axiom),
}

impl DocumentItem {
    /// An annotation of the ontology.
    #[must_use]
    pub fn ontology_annotation(annotation: Annotation) -> Self {
        Self::OntologyAnnotation(Box::new(annotation))
    }

    /// The ontology annotation, when the item is one.
    #[must_use]
    pub fn as_ontology_annotation(&self) -> Option<&Annotation> {
        match self {
            Self::OntologyAnnotation(annotation) => Some(annotation),
            Self::Axiom(_) => None,
        }
    }

    /// The axiom, when the item is one.
    #[must_use]
    pub fn as_axiom(&self) -> Option<&Axiom> {
        match self {
            Self::Axiom(axiom) => Some(axiom),
            Self::OntologyAnnotation(_) => None,
        }
    }

    /// The axiom, when the item is one; an ontology annotation is dropped.
    #[must_use]
    pub fn into_axiom(self) -> Option<Axiom> {
        match self {
            Self::Axiom(axiom) => Some(axiom),
            Self::OntologyAnnotation(_) => None,
        }
    }
}

impl From<Axiom> for DocumentItem {
    fn from(axiom: Axiom) -> Self {
        Self::Axiom(axiom)
    }
}

impl From<Annotation> for DocumentItem {
    fn from(annotation: Annotation) -> Self {
        Self::ontology_annotation(annotation)
    }
}
