//! Checked constructors remain enforced through binary and nested patch decoding.

use std::fmt::Debug;

use iri_rfc3987::Iri;
use owl_structural_model::{
    AxiomKind, ClassExpression, FacetRestriction, KeyProperties, ObjectPropertyChain,
    ObjectPropertyExpression, OntologyId, SubObjectPropertyExpression,
};
use serde::{Deserialize, Serialize, Serializer, de::DeserializeOwned};

type Axiom = owl_structural_model::Axiom<String>;
type AxiomAnnotations = owl_structural_model::AxiomAnnotations<String>;
type DataRange = owl_structural_model::DataRange<String>;
type OntologyPatch = owl_structural_model::OntologyPatch<String>;
type Operation = owl_structural_model::OntologyPatchOperation<String>;

fn iri(value: &str) -> Iri<String> {
    Iri::parse(value).unwrap().into()
}

fn property(value: &str) -> ObjectPropertyExpression {
    ObjectPropertyExpression::named(iri(value))
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Keys {
    // bounded: at most three fixture occurrences in each category.
    object_properties: Vec<ObjectPropertyExpression>,
    data_properties: Vec<Iri<String>>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Facets {
    datatype: Iri<String>,
    // bounded: at most three fixture facets.
    restrictions: Vec<FacetRestriction<String>>,
}

#[derive(Serialize)]
struct ChainAxiom<T> {
    sub_property: T,
    super_property: ObjectPropertyExpression,
    annotations: AxiomAnnotations,
}

#[derive(Serialize)]
struct KeyAxiom<T> {
    class: ClassExpression<String>,
    properties: T,
    annotations: AxiomAnnotations,
}

#[derive(Serialize)]
struct RangeAxiom<T> {
    property: Iri<String>,
    range: T,
    annotations: AxiomAnnotations,
}

#[derive(Serialize)]
struct Patch<T> {
    target: OntologyId,
    // bounded: exactly one fixture operation.
    operations: Vec<T>,
}

#[derive(Serialize)]
struct AxiomOperation<T> {
    axiom: T,
}

struct Variant<T> {
    index: u32,
    name: &'static str,
    payload: T,
}

impl<T: Serialize> Serialize for Variant<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_newtype_variant(
            "TransportFixture",
            self.index,
            self.name,
            &self.payload,
        )
    }
}

fn variant<T>(index: u32, name: &'static str, payload: T) -> Variant<T> {
    Variant {
        index,
        name,
        payload,
    }
}

fn axiom<T>(kind: AxiomKind, payload: T) -> Variant<T> {
    let index = AxiomKind::ALL
        .iter()
        .position(|candidate| *candidate == kind)
        .unwrap();
    variant(
        u32::try_from(index).unwrap(),
        kind.functional_syntax_production(),
        payload,
    )
}

fn rejected<T: DeserializeOwned + Debug>(input: &impl Serialize, message: &str) {
    let bytes = postcard::to_allocvec(input).unwrap();
    assert_eq!(
        postcard::take_from_bytes::<T>(&bytes).expect_err("accepted invalid binary invariant"),
        postcard::Error::SerdeDeCustom,
        "accepted invalid binary invariant or failed for another reason"
    );
    let json = serde_json::to_string(input).unwrap();
    let error = serde_json::from_str::<T>(&json).expect_err("accepted invalid JSON invariant");
    assert!(error.to_string().contains(message), "{error}");
}

fn accepted<T: Serialize + DeserializeOwned + Debug>(input: &impl Serialize, expected: &T) -> T {
    let json = serde_json::to_string(input).unwrap();
    assert_eq!(json, serde_json::to_string(expected).unwrap());
    let from_json: T = serde_json::from_str(&json).unwrap();
    assert_eq!(serde_json::to_string(&from_json).unwrap(), json);
    let bytes = postcard::to_allocvec(input).unwrap();
    assert_eq!(bytes, postcard::to_allocvec(expected).unwrap());
    let (decoded, rest) = postcard::take_from_bytes::<T>(&bytes).unwrap();
    assert!(
        rest.is_empty(),
        "binary decoder left trailing fixture bytes"
    );
    assert_eq!(postcard::to_allocvec(&decoded).unwrap(), bytes);
    decoded
}

fn raw_round_trip<T: Serialize + DeserializeOwned + Debug + PartialEq>(raw: &T) {
    let bytes = postcard::to_allocvec(raw).unwrap();
    let (decoded, rest) = postcard::take_from_bytes::<T>(&bytes).unwrap();
    assert_eq!(rest, &[] as &[u8]);
    assert_eq!(&decoded, raw);
    assert_eq!(postcard::to_allocvec(&decoded).unwrap(), bytes);
}

fn in_patch<T>(input: T, remove: bool) -> Patch<Variant<AxiomOperation<T>>> {
    Patch {
        target: OntologyId::anonymous(),
        operations: vec![variant(
            if remove { 5 } else { 4 },
            if remove { "RemoveAxiom" } else { "AddAxiom" },
            AxiomOperation { axiom: input },
        )],
    }
}

fn valid_axiom(input: &impl Serialize, expected: &Axiom) {
    accepted(input, expected);
    for remove in [false, true] {
        let operation = if remove {
            Operation::RemoveAxiom {
                axiom: expected.clone(),
            }
        } else {
            Operation::AddAxiom {
                axiom: expected.clone(),
            }
        };
        let patch = OntologyPatch::try_new(OntologyId::anonymous(), vec![operation]).unwrap();
        accepted(&in_patch(input, remove), &patch);
    }
}

fn invalid_axiom(input: &impl Serialize, message: &str) {
    rejected::<Axiom>(input, message);
    for remove in [false, true] {
        rejected::<OntologyPatch>(&in_patch(input, remove), message);
    }
}

fn chain_axiom(members: &[ObjectPropertyExpression]) -> impl Serialize + '_ {
    axiom(
        AxiomKind::SubObjectPropertyOf,
        ChainAxiom {
            sub_property: variant(1, "Chain", members),
            super_property: property("urn:super"),
            annotations: AxiomAnnotations::empty(),
        },
    )
}

#[test]
fn short_chains_reject_in_both_formats_and_patch_operations() {
    // bounded: three occurrences include an inverse and a repeated member and preserve order.
    let members = [
        property("urn:z"),
        ObjectPropertyExpression::inverse_of(iri("urn:a")),
        property("urn:z"),
    ];
    for length in [2, 3] {
        let valid = &members[..length];
        let chain = ObjectPropertyChain::try_new(valid.to_vec()).unwrap();
        assert_eq!(accepted(&valid, &chain).as_slice(), valid);
        valid_axiom(
            &chain_axiom(valid),
            &Axiom::sub_object_property_of(
                SubObjectPropertyExpression::Chain(chain),
                property("urn:super"),
            ),
        );
    }
    for length in [0, 1] {
        let invalid = members[..length].to_vec();
        raw_round_trip(&invalid);
        rejected::<ObjectPropertyChain>(&invalid, "requires at least two");
        invalid_axiom(&chain_axiom(&invalid), "requires at least two");
    }
}

fn key_axiom(keys: &Keys) -> impl Serialize + '_ {
    axiom(
        AxiomKind::HasKey,
        KeyAxiom {
            class: ClassExpression::thing(),
            properties: keys,
            annotations: AxiomAnnotations::empty(),
        },
    )
}

#[test]
fn empty_keys_reject_in_both_formats_and_patch_operations() {
    // bounded: object-only, data-only and mixed controls, each preserving duplicates/order.
    for (object_properties, data_properties) in [
        (vec![property("urn:only")], vec![]),
        (vec![], vec![iri("urn:only")]),
        (
            vec![property("urn:z"), property("urn:a"), property("urn:z")],
            vec![],
        ),
        (vec![], vec![iri("urn:z"), iri("urn:a"), iri("urn:z")]),
        (vec![property("urn:shared")], vec![iri("urn:shared")]),
    ] {
        let raw = Keys {
            object_properties,
            data_properties,
        };
        let keys =
            KeyProperties::try_new(raw.object_properties.clone(), raw.data_properties.clone())
                .unwrap();
        let decoded = accepted(&raw, &keys);
        assert_eq!(decoded.object_properties(), raw.object_properties);
        assert_eq!(decoded.data_properties(), raw.data_properties);
        valid_axiom(
            &key_axiom(&raw),
            &Axiom::has_key(ClassExpression::thing(), keys),
        );
    }
    let raw = Keys {
        object_properties: vec![],
        data_properties: vec![],
    };
    raw_round_trip(&raw);
    rejected::<KeyProperties>(&raw, "requires at least one key property");
    invalid_axiom(&key_axiom(&raw), "requires at least one key property");
}

fn restriction(raw: &Facets) -> impl Serialize + '_ {
    variant(5, "DatatypeRestriction", raw)
}

fn range_axiom(raw: &Facets) -> impl Serialize + '_ {
    axiom(
        AxiomKind::DataPropertyRange,
        RangeAxiom {
            property: iri("urn:property"),
            range: restriction(raw),
            annotations: AxiomAnnotations::empty(),
        },
    )
}

#[test]
fn empty_facets_reject_in_both_formats_and_patch_operations() {
    let first = FacetRestriction::new(iri("urn:z"), "first".to_owned());
    let second = FacetRestriction::new(iri("urn:a"), "second".to_owned());
    // bounded: three source occurrences include a repeated facet.
    let raw = Facets {
        datatype: iri("urn:datatype"),
        restrictions: vec![first.clone(), second, first],
    };
    for length in [1, 3] {
        let valid = Facets {
            datatype: raw.datatype.clone(),
            restrictions: raw.restrictions[..length].to_vec(),
        };
        let range =
            DataRange::datatype_restriction(valid.datatype.clone(), valid.restrictions.clone())
                .unwrap();
        let DataRange::DatatypeRestriction { restrictions, .. } =
            accepted(&restriction(&valid), &range)
        else {
            panic!("wrong range variant")
        };
        assert_eq!(restrictions.as_slice(), valid.restrictions);
        valid_axiom(
            &range_axiom(&valid),
            &Axiom::data_property_range(iri("urn:property"), range.try_into().unwrap()),
        );
    }
    let invalid = Facets {
        datatype: raw.datatype,
        restrictions: vec![],
    };
    raw_round_trip(&invalid);
    rejected::<DataRange>(&restriction(&invalid), "requires at least one");
    invalid_axiom(&range_axiom(&invalid), "requires at least one");
}
