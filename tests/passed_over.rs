//! What was not read of a document reaches the user.

use iri_rfc3987::Iri;
use owl_structural_model::{
    Admission, DeclarationFacts, DocumentLocation, DocumentPosition, DocumentSource,
    DocumentSummary, DocumentSyntax, ImportGraphBuilder, LeftOut, OntologyHandle, OntologyHeader,
    OntologyId, OpenedDocument, PassedOver, RegistryDiagnostic,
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

/// This many, the first of them at the start of the document.
fn invalid(count: u64) -> LeftOut {
    let mut left_out = LeftOut::NONE;
    for _ in 0..count {
        left_out.add("an invalid IRI", Some(DocumentPosition::START));
    }
    left_out
}

/// This many of which nothing else is known.
fn unknown(count: u64) -> LeftOut {
    let mut left_out = LeftOut::NONE;
    left_out.add_unknown(count);
    left_out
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
        (
            left.with_json_ld_losses(invalid(1)),
            "1 value of the JSON-LD was lost or changed: an invalid IRI in line 1",
        ),
        (
            left.with_json_ld_losses(invalid(2)),
            "2 values of the JSON-LD were lost or changed, the first is an invalid IRI in line 1",
        ),
        (
            left.with_json_ld_unmapped_members(invalid(1)),
            "1 member of the JSON-LD is not mapped by its context, in line 1",
        ),
        (
            left.with_rdf_xml_losses(invalid(1)),
            "1 part of the RDF/XML was left out: an invalid IRI in line 1",
        ),
        (
            left.with_rdf_xml_losses(invalid(2)),
            "2 parts of the RDF/XML were left out, the first is an invalid IRI in line 1",
        ),
        (
            left.with_named_graph_statements(2)
                .with_json_ld_losses(unknown(3))
                .with_json_ld_unmapped_members(unknown(4)),
            "2 statements in named graphs were not read; 3 values of the JSON-LD were lost or \
             changed; 4 members of the JSON-LD are not mapped by their context",
        ),
    ] {
        assert_eq!(left.to_string(), sentence);
        assert_eq!(left.is_nothing(), left == PassedOver::NOTHING);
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

#[test]
fn a_part_without_an_axiom_makes_a_sentence() {
    let mut parts = LeftOut::NONE;
    parts.add("a macro", Some(DocumentPosition::START));
    let left = PassedOver::NOTHING.with_parts_without_axiom(parts);
    assert!(!left.is_nothing());
    assert_eq!(
        left.to_string(),
        "1 part of the document has no axiom in OWL 2: a macro in line 1"
    );
}

#[test]
fn two_are_added_and_the_first_stays_the_first() {
    let mut later = LeftOut::NONE;
    later.add("a relative IRI", None);
    let all = |left_out: LeftOut| {
        PassedOver::NOTHING
            .with_named_graph_statements(left_out.count())
            .with_json_ld_scripts(left_out.count())
            .with_json_ld_losses(left_out)
            .with_json_ld_unmapped_members(left_out)
            .with_parts_without_axiom(left_out)
            .with_rdf_xml_losses(left_out)
    };
    let sum = all(invalid(2)).and(all(later));
    assert_eq!(sum, all(invalid(3)));
    assert_eq!(
        all(unknown(2)).and(all(later)).json_ld_losses.first(),
        later.first()
    );
    assert_eq!(all(later).and(PassedOver::NOTHING), all(later));
    assert_eq!(PassedOver::NOTHING.and(all(later)), all(later));
}
