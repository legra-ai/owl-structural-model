//! The value types of the registry contracts.

use iri_rfc3987::Iri;
use owl_structural_model::{
    Axiom, ByteDigest, DeclarationContext, DeclarationFacts, DeclarationLookupError,
    DigestAlgorithm, DocumentSyntax, Entity, EntityKind, EntityKinds, NoDeclarations,
    SourceFingerprint, SourceValidator,
};

fn iri(value: &str) -> Iri<String> {
    Iri::parse(value).expect("valid").into()
}

#[test]
fn a_digest_fingerprint_compares_across_locations_and_a_validator_does_not_claim_to() {
    let digest = ByteDigest::new(DigestAlgorithm::Blake3, [0xab; 32]);
    let fingerprint = SourceFingerprint::from(digest);
    assert_eq!(fingerprint.digest(), Some(&digest));
    assert_ne!(
        fingerprint,
        SourceFingerprint::from(ByteDigest::new(DigestAlgorithm::Sha256, [0xab; 32]))
    );
    assert!(digest.to_string().starts_with("Blake3:abab"));
    let validator = SourceFingerprint::from(SourceValidator::new(b"mtime=1;size=2".to_vec()));
    assert_eq!(validator.digest(), None);
}

#[test]
fn entity_kinds_is_a_set() {
    let kinds = EntityKinds::empty()
        .with(EntityKind::Class)
        .with(EntityKind::NamedIndividual)
        .with(EntityKind::Class);
    assert!(kinds.contains(EntityKind::Class));
    assert!(!kinds.contains(EntityKind::Datatype));
    assert_eq!(
        kinds.iter().collect::<Vec<_>>(),
        [EntityKind::Class, EntityKind::NamedIndividual]
    );
    assert_eq!(kinds.iter().collect::<EntityKinds>(), kinds);
    assert!(EntityKinds::empty().is_empty());
    assert_eq!(
        kinds.union(EntityKinds::empty().with(EntityKind::Datatype)),
        kinds.with(EntityKind::Datatype)
    );
}

#[test]
fn declaration_facts_record_declarations_and_ignore_other_axioms() {
    let party = iri("https://example.org/Party");
    let mut facts = DeclarationFacts::new();
    facts.observe(&Axiom::declaration(Entity::class(party.clone())));
    facts.observe(&Axiom::declaration(Entity::named_individual(party.clone())));
    facts.observe(&Axiom::sub_class_of(
        owl_structural_model::ClassExpression::named(iri("https://example.org/A")),
        owl_structural_model::ClassExpression::named(party.clone()),
    ));
    assert_eq!(facts.len(), 1);
    assert_eq!(
        facts.kinds_of(&party),
        EntityKinds::empty()
            .with(EntityKind::Class)
            .with(EntityKind::NamedIndividual)
    );
    assert!(facts.kinds_of(&iri("https://example.org/A")).is_empty());
    let entity = Entity::datatype(iri("https://example.org/D"));
    let collected: DeclarationFacts = [&entity].into_iter().collect();
    assert_eq!(collected.iter().count(), 1);
}

#[tokio::test]
async fn no_declarations_declares_nothing() {
    let kinds = NoDeclarations
        .declared_kinds(&iri("https://example.org/A"))
        .await
        .expect("never fails");
    assert!(kinds.is_empty());
}

#[test]
fn a_lookup_error_keeps_its_cause() {
    let error = DeclarationLookupError::new(std::fmt::Error);
    assert!(error.inner().is::<std::fmt::Error>());
    assert!(std::error::Error::source(&error).is_some());
}

#[test]
fn json_ld_is_a_document_syntax() {
    assert_ne!(DocumentSyntax::JsonLd, DocumentSyntax::Turtle);
}
