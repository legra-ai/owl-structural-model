//! What was not read of a document reaches the user.

use iri_rfc3987::Iri;
use owl_structural_model::{
    Admission, DeclarationFacts, DocumentLocation, DocumentSource, DocumentSummary, DocumentSyntax,
    ImportGraphBuilder, OntologyHandle, OntologyHeader, OntologyId, OpenedDocument, PassedOver,
    RegistryDiagnostic,
};

fn iri(value: &str) -> Iri<String> {
    Iri::parse(value).expect("test IRI").into()
}

fn ontology(name: &str) -> OntologyHandle<String> {
    let name_iri = iri(&format!("https://example.org/{name}"));
    let source = DocumentSource::new(
        DocumentLocation::new(name_iri.clone()),
        DocumentSyntax::JsonLd,
    );
    OntologyHandle::new(OntologyId::named(name_iri), name.to_owned(), source)
}

#[test]
fn every_number_makes_a_sentence() {
    let left = PassedOver::NOTHING;
    assert!(left.is_nothing());
    for (left, sentence) in [
        (left, "everything was read"),
        (
            left.with_named_graph_statements(1),
            "1 statement in a named graph was not read",
        ),
        (
            left.with_json_ld_scripts(1),
            "1 script with JSON-LD was not read",
        ),
        (
            left.with_json_ld_scripts(2),
            "2 scripts with JSON-LD were not read",
        ),
        (
            left.with_named_graph_statements(1).with_json_ld_scripts(1),
            "1 statement in a named graph and 1 script with JSON-LD were not read",
        ),
    ] {
        assert_eq!(left.to_string(), sentence);
    }
}

#[test]
fn a_document_its_summary_and_its_admission_carry_it() {
    let left = PassedOver::NOTHING.with_json_ld_scripts(2);
    let header = OntologyHeader::new(OntologyId::named(iri("https://example.org/a")), Vec::new());
    let opened = OpenedDocument::new(header.clone(), "items");
    assert!(opened.passed_over().is_nothing());
    let opened = opened.with_passed_over(left).map_items(str::len);
    assert_eq!(opened.passed_over(), left);
    assert_eq!(opened.split(), (header.clone(), 5, left));
    let summary = DocumentSummary::new(header.clone(), DeclarationFacts::new());
    assert!(summary.passed_over().is_nothing());
    let summary = summary.with_passed_over(left);
    assert_eq!(summary.passed_over(), left);
    assert_eq!(summary.split().2, left);
    let admission = Admission::new((), header);
    assert!(admission.passed_over().is_nothing());
    let admission = admission.with_passed_over(left);
    assert_eq!(admission.passed_over(), left);
    assert_eq!(admission.split().2, left);
}

#[test]
fn a_resolution_names_the_documents_in_identity_order() {
    let (root, a, b, elsewhere) = (
        ontology("root"),
        ontology("a"),
        ontology("b"),
        ontology("elsewhere"),
    );
    let left = PassedOver::NOTHING.with_named_graph_statements(3);
    let mut builder = ImportGraphBuilder::new(&root);
    builder.note_passed_over(&root, PassedOver::NOTHING);
    builder.note_passed_over(&b, left);
    builder.note_passed_over(&a, left);
    builder.note_passed_over(&elsewhere, left);
    builder.add_import(&root, &a).unwrap();
    builder.add_import(&root, &b).unwrap();
    let resolution = builder.build();
    let named: Vec<_> = resolution
        .diagnostics()
        .map(|diagnostic| match diagnostic {
            RegistryDiagnostic::PassedOver {
                ontology,
                passed_over,
            } => (ontology.content().as_str(), *passed_over),
            other => panic!("unexpected: {other:?}"),
        })
        .collect();
    assert_eq!(named, [("a", left), ("b", left)]);
}
