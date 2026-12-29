//! Summary facts a pool keeps on a stub: what one ontology declares.

use iri_rfc3987::Iri;

use super::{
    ApproxBytes, DeclarationContext, DeclarationLookupError, DocumentItem, EntityKinds,
    PropertyUse, iri_table::IriTable,
};
use crate::{Axiom, Entity};

/// The entities one ontology document declares, with their kinds, held in
/// memory: the in-memory [`DeclarationContext`] of one document.
///
/// One entry per declared entity, so its size grows with the document's
/// `Declaration` axioms (never with its other axioms). A pool that keeps it
/// on a stub keeps that memory for as long as the stub lives; it answers
/// declaration lookups at once, without reloading the ontology. It is one
/// implementation, not the required one: a loader whose documents declare
/// more than should stay in memory names a storage-backed
/// [`OntologyLoader::Declarations`](super::OntologyLoader::Declarations)
/// instead.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DeclarationFacts {
    // bounded: the declarations of one document.
    kinds: IriTable<EntityKinds>,
    // bounded: the properties that one document uses without a declaration,
    // and none unless its decoder was asked for them. An empty table allocates
    // nothing.
    uses: IriTable<PropertyUse>,
}

impl DeclarationFacts {
    /// Facts with no declaration.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Record that `entity` is declared.
    pub fn declare(&mut self, entity: &Entity) {
        self.kinds
            .update(entity.iri().as_str(), |kinds| kinds.with(entity.kind()));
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
        self.kinds.get(iri.as_str())
    }

    /// Record that the document uses `property`, which it does not declare.
    /// That is no declaration: [`kinds_of`](Self::kinds_of) does not change.
    pub fn note_use(&mut self, property: &Iri<String>, usage: PropertyUse) {
        self.uses
            .update(property.as_str(), |known| known.union(usage));
    }

    /// How the document uses `property`. [`PropertyUse::NONE`] unless a decoder
    /// noted a use.
    #[must_use]
    pub fn use_of(&self, property: &Iri<String>) -> PropertyUse {
        self.uses.get(property.as_str())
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

    /// The memory of the facts: what they hold, and the room to grow.
    #[must_use]
    pub fn approx_bytes(&self) -> ApproxBytes {
        ApproxBytes::new((self.kinds.bytes() + self.uses.bytes()) as u64)
    }

    /// Every declared IRI with its kinds, in no particular order.
    ///
    /// # Panics
    ///
    /// Never: only IRIs are recorded.
    pub fn iter(&self) -> impl Iterator<Item = (Iri<&str>, EntityKinds)> {
        self.kinds.iter().map(|(iri, kinds)| {
            let iri = Iri::parse(iri).expect("the text of an IRI");
            (iri, kinds)
        })
    }
}

impl DeclarationContext for DeclarationFacts {
    fn declared_kinds(
        &self,
        entity: &Iri<String>,
    ) -> impl Future<Output = Result<EntityKinds, DeclarationLookupError>> + Send {
        std::future::ready(Ok(self.kinds_of(entity)))
    }

    fn property_use(
        &self,
        property: &Iri<String>,
    ) -> impl Future<Output = Result<PropertyUse, DeclarationLookupError>> + Send {
        std::future::ready(Ok(self.use_of(property)))
    }

    fn approx_bytes(&self) -> ApproxBytes {
        self.approx_bytes()
    }
}

impl<'a> FromIterator<&'a Entity> for DeclarationFacts {
    fn from_iter<T: IntoIterator<Item = &'a Entity>>(iter: T) -> Self {
        let mut facts = Self::new();
        iter.into_iter().for_each(|entity| facts.declare(entity));
        facts
    }
}
