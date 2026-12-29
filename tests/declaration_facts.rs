//! The compact table of declarations answers as a map does, in less memory.

use std::{collections::HashMap, sync::Arc};

use iri_rfc3987::Iri;
use owl_structural_model::{
    ApproxBytes, DeclarationContext, DeclarationFacts, Entity, EntityKind, EntityKinds,
    NoDeclarations, PropertyUse,
};
use proptest::prelude::*;

const KINDS: [EntityKind; 6] = [
    EntityKind::Class,
    EntityKind::ObjectProperty,
    EntityKind::DataProperty,
    EntityKind::AnnotationProperty,
    EntityKind::NamedIndividual,
    EntityKind::Datatype,
];

fn iri(text: String) -> Iri<String> {
    Iri::parse_owned(text).unwrap()
}

/// An IRI of any length up to where its length takes three bytes, with
/// letters of more than one byte. There are few of them, so that many repeat.
fn iris() -> impl Strategy<Value = Iri<String>> {
    let tail = prop_oneof![Just(0_usize), 95..110_usize, 16_350..16_390_usize];
    (0..12_u8, tail, "[a-c\u{e9}\u{4e16}]?")
        .prop_map(|(id, tail, letter)| iri(format!("urn:x:{id}{letter}{}", "y".repeat(tail))))
}

fn all_of(facts: &DeclarationFacts) -> HashMap<Iri<String>, EntityKinds> {
    facts
        .iter()
        .map(|(iri, kinds)| (iri.to_owned(), kinds))
        .collect()
}

proptest! {
    #[test]
    fn it_answers_as_a_map_does(
        declared in proptest::collection::vec((iris(), 0..6_usize), 0..80),
        asked in proptest::collection::vec(iris(), 0..20),
    ) {
        let mut facts = DeclarationFacts::new();
        let mut map = HashMap::<_, EntityKinds>::new();
        for (iri, kind) in &declared {
            facts.declare(&Entity::new(KINDS[*kind], iri.clone()));
            let kinds = map.entry(iri.clone()).or_default();
            *kinds = kinds.with(KINDS[*kind]);
            prop_assert_eq!(facts.kinds_of(iri), *kinds);
        }
        prop_assert_eq!(facts.len(), map.len());
        prop_assert_eq!(facts.is_empty(), map.is_empty());
        prop_assert_eq!(facts.iter().count(), map.len());
        prop_assert_eq!(all_of(&facts), map.clone());
        for iri in &asked {
            prop_assert_eq!(facts.kinds_of(iri), map.get(iri).copied().unwrap_or_default());
        }
    }

    #[test]
    fn the_order_of_the_declarations_does_not_matter(
        declared in proptest::collection::vec((iris(), 0..6_usize), 1..40),
    ) {
        let entity = |(iri, kind): &(Iri<String>, usize)| Entity::new(KINDS[*kind], iri.clone());
        let entities: Vec<_> = declared.iter().map(entity).collect();
        let forward: DeclarationFacts = entities.iter().collect();
        let mut backward: DeclarationFacts = entities.iter().rev().collect();
        prop_assert_eq!(&forward, &backward);
        prop_assert_eq!(&forward.clone(), &backward);
        backward.declare(&Entity::new(EntityKind::Class, iri("urn:another".to_owned())));
        prop_assert_ne!(&forward, &backward);
    }
}

#[test]
fn another_kind_or_another_iri_is_another_table() {
    let facts = |kind, name: &str| -> DeclarationFacts {
        [Entity::new(kind, iri(name.to_owned()))].iter().collect()
    };
    let class = facts(EntityKind::Class, "urn:a");
    assert_eq!(class, facts(EntityKind::Class, "urn:a"));
    assert_ne!(class, facts(EntityKind::Datatype, "urn:a"));
    assert_ne!(class, facts(EntityKind::Class, "urn:b"));
    let mut used = class.clone();
    used.note_use(&iri("urn:p".to_owned()), PropertyUse::NONE);
    assert_ne!(class, used, "a use without a purpose is still a use");
}

/// The IRIs of a large terminology, of 41 bytes each. As a map of `Iri<String>`
/// they took about 150 to 240 bytes each.
#[test]
fn a_declaration_takes_little_more_than_its_iri() {
    assert_eq!(DeclarationFacts::new().approx_bytes(), ApproxBytes::ZERO);
    let mut facts = DeclarationFacts::new();
    for id in 0..100_000_u64 {
        let name = iri(format!("http://purl.obolibrary.org/obo/GO_{id:07}"));
        facts.declare(&Entity::new(EntityKind::Class, name));
        let each = facts.approx_bytes().get() / (id + 1);
        assert!(id < 1_000 || each < 75, "{each} bytes for each of {id}");
    }
}

/// The size that a pool sees, which knows a context only by its trait.
fn counted(context: &impl DeclarationContext) -> ApproxBytes {
    context.approx_bytes()
}

#[test]
fn a_context_tells_the_memory_of_its_table() {
    let mut facts = DeclarationFacts::new();
    let name = iri("https://example.org/a".into());
    facts.declare(&Entity::new(EntityKind::Class, name));
    assert!(facts.approx_bytes() > ApproxBytes::ZERO);
    assert_eq!(counted(&NoDeclarations), ApproxBytes::ZERO);
    assert_eq!(counted(&facts), facts.approx_bytes());
    let shared = Arc::new(facts);
    assert_eq!(counted(&shared), shared.approx_bytes());
}
