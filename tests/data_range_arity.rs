//! Data ranges carry an arity, and the class expressions and axioms that use
//! them enforce the arity rules of OWL 2 §7, §8.4 and §9.3.5.

mod support;

use iri_rfc3987::Iri;
use owl_structural_model::{Cardinality, DataArity, OwlDatatype, UnaryDataRange};

type Axiom = owl_structural_model::Axiom;
type ClassExpression = owl_structural_model::ClassExpression;
type DataRange = owl_structural_model::DataRange;

fn iri(value: &str) -> Iri<String> {
    Iri::parse(value).unwrap().into()
}

fn arity(value: usize) -> DataArity {
    DataArity::try_new(value).unwrap()
}

fn integer() -> DataRange {
    DataRange::datatype(OwlDatatype::Integer.into())
}

fn pair() -> DataRange {
    DataRange::nary_datatype(iri("urn:pair"), arity(2)).unwrap()
}

fn triple() -> DataRange {
    DataRange::nary_datatype(iri("urn:triple"), arity(3)).unwrap()
}

fn properties(count: usize) -> Vec<Iri<String>> {
    (0..count)
        .map(|index| iri(&format!("urn:p{index}")))
        .collect()
}

#[test]
fn data_arity_is_positive() {
    assert!(DataArity::try_new(0).is_err());
    assert_eq!(arity(1), DataArity::UNARY);
    assert!(DataArity::UNARY.is_unary());
    assert_eq!(arity(4).get(), 4);
    assert_eq!(arity(4).to_string(), "4");
    support::assert_round_trip(&arity(3));
    assert!(serde_json::from_str::<DataArity>("0").is_err());
}

#[test]
fn every_form_reports_its_arity() {
    let one_of = DataRange::data_one_of(vec![
        owl_structural_model::OwlLiteral::typed("1", OwlDatatype::Integer.into()).unwrap(),
    ]);
    // bounded: one example of each unary data-range form.
    let unary = [
        integer(),
        DataRange::data_complement_of(integer()),
        DataRange::data_union_of(vec![integer(), integer()]).unwrap(),
        one_of.unwrap(),
    ];
    for range in unary {
        assert_eq!(range.arity(), DataArity::UNARY);
    }
    assert_eq!(pair().arity(), arity(2));
    assert_eq!(DataRange::data_complement_of(pair()).arity(), arity(2));
    let nested = DataRange::data_intersection_of(vec![
        DataRange::data_union_of(vec![triple(), DataRange::data_complement_of(triple())]).unwrap(),
        triple(),
    ])
    .unwrap();
    assert_eq!(nested.arity(), arity(3));
    assert_eq!(
        nested.kind(),
        owl_structural_model::DataRangeKind::DataIntersectionOf
    );
    assert_eq!(pair().kind(), owl_structural_model::DataRangeKind::Datatype);
}

#[test]
fn an_n_ary_datatype_needs_two_or_more_positions() {
    assert!(DataRange::nary_datatype(iri("urn:single"), DataArity::UNARY).is_err());
    let json = r#"{"NaryDatatype":{"datatype":"urn:single","arity":1}}"#;
    assert!(serde_json::from_str::<DataRange>(json).is_err());
    let json = r#"{"NaryDatatype":{"datatype":"urn:pair","arity":2}}"#;
    assert_eq!(serde_json::from_str::<DataRange>(json).unwrap(), pair());
    support::assert_round_trip(&pair());
}

#[test]
fn boolean_operands_share_one_arity() {
    assert!(DataRange::data_intersection_of(vec![integer(), pair()]).is_err());
    assert!(DataRange::data_union_of(vec![pair(), triple()]).is_err());
    assert!(DataRange::data_union_of(vec![pair(), pair(), integer()]).is_err());
    let union = DataRange::data_union_of(vec![pair(), DataRange::data_complement_of(pair())]);
    support::assert_round_trip(&union.unwrap());

    let pair_json = serde_json::to_string(&pair()).unwrap();
    let integer_json = serde_json::to_string(&integer()).unwrap();
    for form in ["DataIntersectionOf", "DataUnionOf"] {
        let mixed = format!(r#"{{"{form}":[{pair_json},{integer_json}]}}"#);
        assert!(serde_json::from_str::<DataRange>(&mixed).is_err(), "{form}");
        let uniform = format!(r#"{{"{form}":[{pair_json},{pair_json}]}}"#);
        assert!(
            serde_json::from_str::<DataRange>(&uniform).is_ok(),
            "{form}"
        );
    }
}

#[test]
fn unary_ranges_keep_their_variant_indices() {
    // The n-ary datatype is appended, so binary encodings of unary forms keep
    // their variant tags.
    assert_eq!(postcard::to_allocvec(&integer()).unwrap()[0], 0);
    let complement = DataRange::data_complement_of(integer());
    assert_eq!(postcard::to_allocvec(&complement).unwrap()[0], 3);
    assert_eq!(postcard::to_allocvec(&pair()).unwrap()[0], 6);
}

#[test]
fn data_restrictions_need_a_range_of_their_property_count() {
    for count in 1..=3 {
        for (range, range_arity) in [(integer(), 1), (pair(), 2), (triple(), 3)] {
            let some = ClassExpression::data_some_values_from(properties(count), range.clone());
            let all = ClassExpression::data_all_values_from(properties(count), range);
            assert_eq!(
                some.is_ok(),
                count == range_arity,
                "{count} vs {range_arity}"
            );
            assert_eq!(
                all.is_ok(),
                count == range_arity,
                "{count} vs {range_arity}"
            );
            if let Ok(some) = some {
                support::assert_round_trip(&some);
            }
        }
    }
}

#[test]
fn decoding_rejects_a_data_restriction_of_the_wrong_arity() {
    let valid = ClassExpression::data_some_values_from(properties(2), pair()).unwrap();
    let json = serde_json::to_string(&valid).unwrap();
    assert_eq!(
        serde_json::from_str::<ClassExpression>(&json).unwrap(),
        valid
    );
    let pair_json = serde_json::to_string(&pair()).unwrap();
    for form in ["DataSomeValuesFrom", "DataAllValuesFrom"] {
        let mismatched = format!(r#"{{"{form}":{{"properties":["urn:p"],"range":{pair_json}}}}}"#);
        assert!(
            serde_json::from_str::<ClassExpression>(&mismatched).is_err(),
            "{form}"
        );
    }
}

#[test]
fn cardinality_and_property_ranges_are_unary() {
    assert!(UnaryDataRange::try_new(pair()).is_err());
    assert!(UnaryDataRange::try_from(DataRange::data_complement_of(triple())).is_err());
    let unary = UnaryDataRange::try_new(integer()).unwrap();
    assert_eq!(unary, integer());
    assert_eq!(unary.as_data_range(), &integer());
    assert_eq!(DataRange::from(unary.clone()), integer());
    assert_eq!(
        serde_json::to_string(&unary).unwrap(),
        serde_json::to_string(&integer()).unwrap()
    );
    support::assert_round_trip(&unary);
    assert!(
        serde_json::from_str::<UnaryDataRange>(&serde_json::to_string(&pair()).unwrap()).is_err()
    );

    let restriction = ClassExpression::data_min_cardinality(
        Cardinality::from(1),
        iri("urn:p"),
        Some(unary.clone()),
    );
    support::assert_round_trip(&restriction);
    let json = serde_json::to_string(&restriction).unwrap().replace(
        &serde_json::to_string(&integer()).unwrap(),
        &serde_json::to_string(&pair()).unwrap(),
    );
    assert!(serde_json::from_str::<ClassExpression>(&json).is_err());

    let axiom = Axiom::data_property_range(iri("urn:p"), unary);
    support::assert_round_trip(&axiom);
    let json = serde_json::to_string(&axiom).unwrap().replace(
        &serde_json::to_string(&integer()).unwrap(),
        &serde_json::to_string(&pair()).unwrap(),
    );
    assert!(serde_json::from_str::<Axiom>(&json).is_err());
}

#[test]
fn datatype_definitions_accept_n_ary_ranges() {
    // A datatype definition's arity follows its datatype, which only the
    // datatype map knows; the structural model keeps any arity.
    let definition = Axiom::datatype_definition(iri("urn:pairAlias"), pair());
    support::assert_round_trip(&definition);
}
