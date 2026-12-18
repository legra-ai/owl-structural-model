//! Summary facts a pool keeps on a stub: what one ontology declares.

use std::collections::HashMap;

use iri_rfc3987::Iri;

use super::DocumentItem;
use super::EntityKinds;
use crate::{Axiom, Entity};

/// The entities one ontology document declares, with their kinds.
///
/// Its size is bounded by the document's `Declaration` axioms, never by its
/// other axioms. A pool keeps it on the stub, so it survives eviction and
/// answers declaration lookups without reloading the ontology.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DeclarationFacts {
    // bounded: the declarations of one document.
    kinds: HashMap<Iri<String>, EntityKinds>,
}

impl DeclarationFacts {
    /// Facts with no declaration.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Record that `entity` is declared.
    pub fn declare(&mut self, entity: &Entity) {
        let kinds = self.kinds.entry(entity.iri().clone()).or_default();
        *kinds = kinds.with(entity.kind());
    }

    /// Record the entity of a `Declaration` axiom; ignore any other axiom.
    pub fn observe(&mut self, axiom: &Axiom) {
        if let Axiom::Declaration { entity, .. } = axiom {
            self.declare(entity);
        }
    }

    /// Record the entity of a `Declaration` axiom of a document's body;
    /// ignore ontology annotations and any other axiom. A pool calls this
    /// for each item it streams during a load.
    pub fn observe_item(&mut self, item: &DocumentItem) {
        if let DocumentItem::Axiom(axiom) = item {
            self.observe(axiom);
        }
    }

    /// The kinds `iri` is declared as; empty when it is not declared.
    #[must_use]
    pub fn kinds_of(&self, iri: &Iri<String>) -> EntityKinds {
        self.kinds.get(iri).copied().unwrap_or_default()
    }

    /// The number of distinct declared IRIs.
    #[must_use]
    pub fn len(&self) -> usize {
        self.kinds.len()
    }

    /// Whether nothing is declared.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.kinds.is_empty()
    }

    /// Every declared IRI with its kinds, in no particular order.
    pub fn iter(&self) -> impl Iterator<Item = (&Iri<String>, EntityKinds)> {
        self.kinds.iter().map(|(iri, kinds)| (iri, *kinds))
    }
}

impl<'a> FromIterator<&'a Entity> for DeclarationFacts {
    fn from_iter<T: IntoIterator<Item = &'a Entity>>(iter: T) -> Self {
        let mut facts = Self::new();
        iter.into_iter().for_each(|entity| facts.declare(entity));
        facts
    }
}
