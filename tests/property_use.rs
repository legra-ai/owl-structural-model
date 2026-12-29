//! How a document uses a property is told apart from what it declares.

use std::sync::Arc;

use iri_rfc3987::Iri;
use owl_structural_model::{
    DeclarationContext, DeclarationFacts, DeclarationLookupError, Entity, EntityKind, EntityKinds,
    NoDeclarations, PropertyUse,
};

fn iri(value: &str) -> Iri<String> {
    Iri::parse(value).expect("valid").into()
}

/// A context from before uses were known.
struct Older;

impl DeclarationContext for Older {
    fn declared_kinds(
        &self,
        _: &Iri<String>,
    ) -> impl Future<Output = Result<EntityKinds, DeclarationLookupError>> + Send {
        let kinds = EntityKinds::empty().with(EntityKind::ObjectProperty);
        std::future::ready(Ok(kinds))
    }
}

#[tokio::test]
async fn a_use_is_no_declaration() {
    let (note, part) = (
        iri("https://example.org/note"),
        iri("https://example.org/part"),
    );
    let mut facts = DeclarationFacts::new();
    let declared = facts.clone();
    facts.note_use(&note, PropertyUse::NONE.annotating());
    facts.note_use(&note, PropertyUse::NONE.in_logic());
    facts.declare(&Entity::new(EntityKind::ObjectProperty, part.clone()));

    assert_ne!(facts, declared);
    assert!(facts.kinds_of(&note).is_empty());
    assert_eq!((facts.len(), facts.iter().count()), (1, 1));
    assert_eq!(
        facts.use_of(&note),
        PropertyUse::NONE.annotating().in_logic()
    );
    assert_eq!(facts.use_of(&part), PropertyUse::NONE);

    // Behind an `Arc`, as a pool hands it on, it is the same.
    let shared = Arc::new(facts);
    let usage = shared.property_use(&note).await.unwrap();
    assert!(usage.annotates() && usage.is_in_logic());
    assert!(shared.declared_kinds(&note).await.unwrap().is_empty());
}

#[tokio::test]
async fn a_context_that_knows_no_uses_says_so() {
    let note = iri("https://example.org/note");
    assert_eq!(Older.property_use(&note).await.unwrap(), PropertyUse::NONE);
    let unknown = NoDeclarations.property_use(&note).await.unwrap();
    assert_eq!(unknown, PropertyUse::NONE);
}
