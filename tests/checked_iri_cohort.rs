//! Checked shared IRI values compose with existing OWL constructors and transport.

use iri_rfc3987::{Iri, IriRef};
use owl_structural_model::{ObjectPropertyExpression, OwlLiteral};

#[test]
fn checked_absolute_iris_and_resolved_empty_references_enter_owl_values() {
    let base = Iri::parse("https://example.org/ontology").unwrap();
    let resolved = IriRef::<String>::default().resolve_against(&base).unwrap();
    let property = ObjectPropertyExpression::named(resolved);
    let json = serde_json::to_string(&property).unwrap();
    let bytes = postcard::to_allocvec(&property).unwrap();
    assert_eq!(
        serde_json::from_str::<ObjectPropertyExpression>(&json).unwrap(),
        property
    );
    assert_eq!(
        postcard::from_bytes::<ObjectPropertyExpression>(&bytes).unwrap(),
        property
    );
    let literal = OwlLiteral::typed(
        "payload",
        Iri::parse("https://example.org/datatype").unwrap().into(),
    )
    .unwrap();
    assert_eq!(literal.lexical(), "payload");
}
