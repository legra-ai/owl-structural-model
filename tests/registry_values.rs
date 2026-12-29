//! The value types of the registry contracts.

use iri_rfc3987::Iri;
use std::{sync::Arc, time::Duration};

use owl_structural_model::{
    Annotation, AnnotationValue, ApproxBytes, Axiom, AxiomAnnotations, ByteDigest,
    DeclarationContext, DeclarationFacts, DeclarationLookupError, DigestAlgorithm, DocumentItem,
    DocumentLocation, DocumentSource, DocumentSyntax, Entity, EntityKind, EntityKinds,
    FromFingerprint, MemoryBudget, NoDeclarations, OntologyId, RegistryError, SourceFingerprint,
    SourceValidator, ThrashCause, ThrashReport,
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

#[test]
fn a_document_item_keeps_an_ontology_annotation_with_its_nested_annotations() {
    let nested = Annotation::new(
        iri("https://example.org/source"),
        AnnotationValue::Iri(iri("https://example.org/minutes")),
    );
    let annotation = Annotation::new(
        iri("https://example.org/changeNote"),
        AnnotationValue::Iri(iri("https://example.org/note-1")),
    )
    .with_annotations(AxiomAnnotations::new(vec![nested.clone()]));
    let item = DocumentItem::from(annotation.clone());
    assert_eq!(item, DocumentItem::ontology_annotation(annotation.clone()));
    let kept = item.as_ontology_annotation().expect("an annotation");
    assert_eq!(kept.annotations().as_slice(), [nested]);
    assert_eq!(item.as_axiom(), None);
    assert_eq!(item.into_axiom(), None);

    let axiom = Axiom::declaration(Entity::class(iri("https://example.org/Party")));
    let item = DocumentItem::from(axiom.clone());
    assert_eq!(item.as_ontology_annotation(), None);
    assert_eq!(item.as_axiom(), Some(&axiom));
    assert_eq!(item.into_axiom(), Some(axiom));
}

#[test]
fn a_document_item_is_no_larger_than_an_axiom_plus_its_tag() {
    assert!(size_of::<DocumentItem>() <= size_of::<Axiom>() + size_of::<usize>());
}

#[test]
fn declaration_facts_observe_the_declarations_of_a_body_and_skip_its_annotations() {
    let party = iri("https://example.org/Party");
    let mut facts = DeclarationFacts::new();
    facts.observe_item(&DocumentItem::from(Annotation::new(
        party.clone(),
        AnnotationValue::Iri(party.clone()),
    )));
    assert!(facts.is_empty());
    facts.observe_item(&DocumentItem::from(Axiom::declaration(Entity::class(
        party.clone(),
    ))));
    assert_eq!(
        facts.kinds_of(&party),
        EntityKinds::empty().with(EntityKind::Class)
    );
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

#[test]
fn a_stored_graph_is_an_rdf_document_without_a_concrete_syntax() {
    let stored = DocumentSyntax::StoredGraph;
    assert!(stored.is_rdf());
    assert!(!stored.is_text());
    assert!(stored.decodes_under_declarations());
    for text in [
        DocumentSyntax::RdfXml,
        DocumentSyntax::Turtle,
        DocumentSyntax::NTriples,
        DocumentSyntax::JsonLd,
        DocumentSyntax::N3,
        DocumentSyntax::Rdfa,
    ] {
        assert!(text.is_rdf() && text.is_text() && text.decodes_under_declarations());
    }
    for grammar in [
        DocumentSyntax::Functional,
        DocumentSyntax::OwlXml,
        DocumentSyntax::OwlJson,
    ] {
        assert!(!grammar.is_rdf() && grammar.is_text());
        assert!(!grammar.decodes_under_declarations());
    }
}

#[test]
fn a_restriction_in_manchester_or_obo_depends_on_the_imports() {
    // `p some x` is an object or a data restriction; an import may say which.
    for syntax in [DocumentSyntax::Manchester, DocumentSyntax::Obo] {
        assert!(!syntax.is_rdf() && syntax.is_text());
        assert!(syntax.decodes_under_declarations());
    }
}

#[test]
fn every_document_syntax_is_listed_once() {
    let listed: std::collections::HashSet<_> = DocumentSyntax::ALL.iter().copied().collect();
    assert_eq!(listed.len(), DocumentSyntax::ALL.len());
    assert_eq!(listed.len(), 12);
    let names: std::collections::HashSet<_> = listed.iter().map(ToString::to_string).collect();
    assert_eq!(names.len(), 12);
    assert_eq!(DocumentSyntax::RdfXml.to_string(), "RDF/XML");
}

#[tokio::test]
async fn declaration_facts_are_one_declaration_context_and_shared_ones_are_too() {
    let party = iri("https://example.org/Party");
    let facts: DeclarationFacts = [Entity::class(party.clone())].iter().collect();
    let expected = EntityKinds::empty().with(EntityKind::Class);
    assert_eq!(
        facts.declared_kinds(&party).await.expect("answers"),
        expected
    );
    let shared = Arc::new(facts);
    assert_eq!(
        shared.declared_kinds(&party).await.expect("answers"),
        expected
    );
}

#[test]
fn every_type_is_its_own_fingerprint() {
    let source = DocumentSource::new(
        DocumentLocation::new(iri("urn:example:graph")),
        DocumentSyntax::StoredGraph,
    );
    let composite = ([1_u8; 36], [2_u8; 32]);
    assert_eq!(
        <([u8; 36], [u8; 32])>::from_fingerprint(&composite, &source),
        composite
    );
}

fn thrash(size: Option<u64>) -> ThrashReport {
    ThrashReport::new(
        6,
        Duration::from_secs(1),
        Duration::from_millis(40),
        MemoryBudget::mebibytes(4),
    )
    .with_size(size.map(ApproxBytes::new))
    .with_resident(ApproxBytes::new(3 << 20))
}

#[test]
fn a_thrash_report_tells_a_small_budget_from_a_wrong_visiting_order() {
    let too_large = thrash(Some(12 << 20));
    assert_eq!(too_large.cause(), ThrashCause::OntologyExceedsBudget);
    assert_eq!(too_large.budget(), MemoryBudget::mebibytes(4));
    assert_eq!(too_large.size(), Some(ApproxBytes::new(12 << 20)));
    assert_eq!(too_large.resident(), ApproxBytes::new(3 << 20));
    assert_eq!(too_large.reloads(), 6);
    assert_eq!(too_large.window(), Duration::from_secs(1));
    assert_eq!(too_large.load_time(), Duration::from_millis(40));
    assert_eq!(
        thrash(Some(1 << 20)).cause(),
        ThrashCause::EvictedBetweenReads
    );
    assert_eq!(thrash(None).cause(), ThrashCause::Unmeasured);
}

#[test]
fn a_thrash_error_names_the_ontology_the_reloads_the_window_and_the_budget() {
    let error: RegistryError<std::convert::Infallible, u64> = RegistryError::Thrashing {
        ontology: Box::new(OntologyId::named(iri("https://example.org/upper"))),
        content: 7,
        report: Box::new(thrash(Some(12 << 20))),
    };
    let message = error.to_string();
    for part in [
        "https://example.org/upper",
        "6 reloads in 1s",
        "budget 4.0 MiB",
        "3.0 MiB resident",
        "(12.0 MiB) is larger than the budget",
    ] {
        assert!(message.contains(part), "{part:?} missing in {message:?}");
    }
    let order = RegistryError::<std::convert::Infallible, u64>::Thrashing {
        ontology: Box::new(OntologyId::anonymous()),
        content: 7,
        report: Box::new(thrash(Some(1 << 20))),
    };
    assert!(order.to_string().contains("check the visiting order"));
}

#[test]
fn the_declarations_of_all_ontologies_leave_a_body_only_the_rest_of_the_budget() {
    let fits = thrash(Some(3 << 20));
    assert_eq!(fits.declarations(), ApproxBytes::ZERO);
    assert_eq!(fits.cause(), ThrashCause::EvictedBetweenReads);

    let two = ApproxBytes::new(2 << 20);
    let squeezed = fits.with_declarations(two);
    assert_eq!(squeezed.declarations(), two);
    assert_eq!(squeezed.cause(), ThrashCause::OntologyExceedsBudget);
    let message = squeezed.to_string();
    for part in [
        "2.0 MiB for the declarations of all ontologies",
        "(3.0 MiB) is larger than the rest of the budget",
    ] {
        assert!(message.contains(part), "{part:?} missing in {message:?}");
    }

    let small = thrash(Some(1 << 20)).with_declarations(two);
    assert_eq!(small.cause(), ThrashCause::EvictedBetweenReads);
    assert!(small.to_string().contains("fits the rest of the budget"));

    let huge = thrash(Some(12 << 20)).with_declarations(two);
    assert!(
        huge.to_string()
            .contains("(12.0 MiB) is larger than the budget"),
        "{huge}"
    );

    // Declarations above the whole budget leave a body nothing.
    let nothing = thrash(Some(1)).with_declarations(ApproxBytes::new(9 << 20));
    assert_eq!(nothing.cause(), ThrashCause::OntologyExceedsBudget);
}

#[test]
fn budgets_and_sizes_are_typed_and_saturate() {
    let budget = MemoryBudget::mebibytes(4);
    assert_eq!(budget.limit().get(), 4 << 20);
    assert_eq!(budget.to_string(), "4.0 MiB");
    assert_eq!(ApproxBytes::new(1) - ApproxBytes::new(2), ApproxBytes::ZERO);
    assert_eq!(
        (ApproxBytes::new(u64::MAX) + ApproxBytes::new(1)).get(),
        u64::MAX
    );
}
