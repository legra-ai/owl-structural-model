//! Generated structural identity laws, distinct from source occurrence identity.

use std::collections::hash_map::DefaultHasher;
use std::fmt::Debug;
use std::hash::{Hash, Hasher};

use iri_rfc3987::Iri;
use owl_structural_model::{
    FacetRestriction, Individual, KeyProperties, ObjectPropertyChain, ObjectPropertyExpression,
    OperandSet, OwlDatatype, OwlLiteral, UnorderedPair,
};
use proptest::prelude::*;

type Axiom = owl_structural_model::Axiom;
type ClassExpression = owl_structural_model::ClassExpression;
type DataRange = owl_structural_model::DataRange;
type Annotation = owl_structural_model::Annotation;
type AnnotationValue = owl_structural_model::AnnotationValue;
type AxiomAnnotations = owl_structural_model::AxiomAnnotations;

fn iri(id: u16) -> Iri<String> {
    Iri::parse(format!("urn:identity:{id}").as_str())
        .unwrap()
        .into()
}

fn hash(value: &impl Hash) -> u64 {
    let mut state = DefaultHasher::new();
    value.hash(&mut state);
    state.finish()
}

fn same_identity<T: Eq + Hash + Debug>(left: &T, right: &T) {
    assert_eq!(left, right);
    assert_eq!(right, left);
    assert_eq!(hash(left), hash(right));
}

// Each generated input has 2..=8 occurrences; the 16 swaps can reach any
// permutation at those widths. Duplicates are inserted at arbitrary positions.
fn transformed<T: Clone>(items: &[T], swaps: &[usize; 16], duplicate: usize) -> Vec<T> {
    let mut result = items.to_vec();
    for (index, swap) in swaps.iter().enumerate() {
        result.swap(index % items.len(), swap % items.len());
    }
    result.insert(
        duplicate % (items.len() + 1),
        items[duplicate % items.len()].clone(),
    );
    result
}

fn classes(ids: &[u16]) -> Vec<ClassExpression> {
    ids.iter()
        .map(|id| ClassExpression::named(iri(*id)))
        .collect()
}

fn properties(ids: &[u16]) -> Vec<ObjectPropertyExpression> {
    ids.iter()
        .map(|id| ObjectPropertyExpression::named(iri(*id)))
        .collect()
}

#[test]
fn distinct_set_occurrences_can_reverse_and_repeat_without_changing_identity() {
    let left = OperandSet::new(vec![1_u16, 2]);
    let right = OperandSet::new(vec![2_u16, 1, 1]);
    assert_ne!(left.as_slice(), right.as_slice());
    same_identity(&left, &right);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn operand_sets_ignore_permutations_and_duplicate_insertions(
        items in prop::collection::vec(0_u16..256, 2..9),
        swaps in any::<[usize; 16]>(), duplicate in any::<usize>(),
    ) {
        let changed = transformed(&items, &swaps, duplicate);
        same_identity(&OperandSet::<_, 2>::try_new(items.clone()).unwrap(),
            &OperandSet::<_, 2>::try_new(changed).unwrap());
        let mut different = items.clone();
        different.push(256);
        prop_assert_ne!(OperandSet::new(items), OperandSet::new(different));
    }

    #[test]
    fn class_and_class_axiom_associations_obey_set_identity(
        ids in prop::collection::vec(0_u16..256, 2..9),
        swaps in any::<[usize; 16]>(), duplicate in any::<usize>(),
    ) {
        let left = classes(&ids);
        let right = transformed(&left, &swaps, duplicate);
        same_identity(&ClassExpression::object_intersection_of(left.clone()).unwrap(),
            &ClassExpression::object_intersection_of(right.clone()).unwrap());
        same_identity(&ClassExpression::object_union_of(left.clone()).unwrap(),
            &ClassExpression::object_union_of(right.clone()).unwrap());
        same_identity(&Axiom::equivalent_classes(left.clone()).unwrap(),
            &Axiom::equivalent_classes(right.clone()).unwrap());
        same_identity(&Axiom::disjoint_classes(left.clone()).unwrap(),
            &Axiom::disjoint_classes(right.clone()).unwrap());
        same_identity(&Axiom::disjoint_union(iri(300), left).unwrap(),
            &Axiom::disjoint_union(iri(300), right).unwrap());
    }

    #[test]
    fn data_ranges_preserve_set_identity_without_normalizing_literals(
        ids in prop::collection::vec(0_u16..256, 2..9),
        swaps in any::<[usize; 16]>(), duplicate in any::<usize>(),
    ) {
        let ranges: Vec<DataRange> = ids.iter().map(|id| DataRange::datatype(iri(*id))).collect();
        let changed_ranges = transformed(&ranges, &swaps, duplicate);
        same_identity(&DataRange::data_intersection_of(ranges.clone()).unwrap(),
            &DataRange::data_intersection_of(changed_ranges.clone()).unwrap());
        same_identity(&DataRange::data_union_of(ranges).unwrap(),
            &DataRange::data_union_of(changed_ranges).unwrap());
        let literals: Vec<_> = ids.iter().map(|id| OwlLiteral::string(id.to_string())).collect();
        same_identity(&DataRange::data_one_of(literals.clone()).unwrap(),
            &DataRange::data_one_of(transformed(&literals, &swaps, duplicate)).unwrap());
        let facets: Vec<_> = literals.into_iter()
            .map(|value| FacetRestriction::new(iri(300), value)).collect();
        same_identity(&DataRange::datatype_restriction(iri(301), facets.clone()).unwrap(),
            &DataRange::datatype_restriction(iri(301), transformed(&facets, &swaps, duplicate)).unwrap());
        let plain = OwlLiteral::typed(ids[0].to_string(), OwlDatatype::Integer.into()).unwrap();
        let padded = OwlLiteral::typed(format!("0{}", ids[0]), OwlDatatype::Integer.into()).unwrap();
        prop_assert_ne!(DataRange::data_one_of(vec![plain]).unwrap(),
            DataRange::data_one_of(vec![padded]).unwrap());
    }

    #[test]
    fn property_associations_and_keys_keep_categories_separate(
        ids in prop::collection::vec(0_u16..256, 2..9),
        swaps in any::<[usize; 16]>(), duplicate in any::<usize>(),
    ) {
        let objects = properties(&ids);
        let changed_objects = transformed(&objects, &swaps, duplicate);
        same_identity(&Axiom::equivalent_object_properties(objects.clone()).unwrap(),
            &Axiom::equivalent_object_properties(changed_objects.clone()).unwrap());
        same_identity(&Axiom::disjoint_object_properties(objects.clone()).unwrap(),
            &Axiom::disjoint_object_properties(changed_objects.clone()).unwrap());
        let data: Vec<_> = ids.iter().map(|id| iri(*id)).collect();
        let changed_data = transformed(&data, &swaps, duplicate);
        same_identity(&Axiom::equivalent_data_properties(data.clone()).unwrap(),
            &Axiom::equivalent_data_properties(changed_data.clone()).unwrap());
        same_identity(&Axiom::disjoint_data_properties(data.clone()).unwrap(),
            &Axiom::disjoint_data_properties(changed_data.clone()).unwrap());
        let left = KeyProperties::try_new(objects.clone(), data.clone()).unwrap();
        let right = KeyProperties::try_new(changed_objects, changed_data).unwrap();
        same_identity(&left, &right);
        same_identity(&Axiom::has_key(ClassExpression::thing(), left),
            &Axiom::has_key(ClassExpression::thing(), right));
        prop_assert_ne!(KeyProperties::try_new(objects, vec![]).unwrap(),
            KeyProperties::try_new(vec![], data).unwrap());
    }

    #[test]
    fn individual_associations_are_unordered_but_assertion_positions_are_ordered(
        ids in prop::collection::vec(0_u16..256, 2..9),
        swaps in any::<[usize; 16]>(), duplicate in any::<usize>(), first in 0_u16..256,
    ) {
        let individuals: Vec<_> = ids.iter().map(|id| Individual::named(iri(*id))).collect();
        let changed = transformed(&individuals, &swaps, duplicate);
        same_identity(&ClassExpression::object_one_of(individuals.clone()).unwrap(),
            &ClassExpression::object_one_of(changed.clone()).unwrap());
        same_identity(&Axiom::same_individual(individuals.clone()).unwrap(),
            &Axiom::same_individual(changed.clone()).unwrap());
        same_identity(&Axiom::different_individuals(individuals).unwrap(),
            &Axiom::different_individuals(changed).unwrap());
        let source = Individual::named(iri(first));
        let target = Individual::named(iri(first + 1));
        let property = ObjectPropertyExpression::named(iri(300));
        prop_assert_ne!(Axiom::object_property_assertion(property.clone(), source.clone(), target.clone()),
            Axiom::object_property_assertion(property, target, source));
    }

    #[test]
    fn recursive_annotation_sets_propagate_identity_through_axioms(
        ids in prop::collection::vec(0_u16..256, 2..9),
        swaps in any::<[usize; 16]>(), duplicate in any::<usize>(),
    ) {
        let leaves: Vec<_> = ids.iter().map(|id|
            Annotation::new(iri(*id), AnnotationValue::Literal(OwlLiteral::string(id.to_string())))).collect();
        let changed_leaves = transformed(&leaves, &swaps, duplicate);
        let left_inner = AxiomAnnotations::new(leaves);
        let right_inner = AxiomAnnotations::new(changed_leaves);
        same_identity(&left_inner, &right_inner);
        let left = Annotation::new(iri(300), AnnotationValue::Iri(iri(301))).with_annotations(left_inner);
        let right = Annotation::new(iri(300), AnnotationValue::Iri(iri(301))).with_annotations(right_inner);
        same_identity(&left, &right);
        let left_outer = AxiomAnnotations::new(vec![left.clone()]);
        let right_outer = AxiomAnnotations::new(vec![right, left]);
        same_identity(&left_outer, &right_outer);
        same_identity(&Axiom::sub_class_of(ClassExpression::thing(), ClassExpression::nothing()).with_annotations(left_outer),
            &Axiom::sub_class_of(ClassExpression::thing(), ClassExpression::nothing()).with_annotations(right_outer));
    }

    #[test]
    fn unordered_pairs_allow_swapping_but_chains_preserve_order_and_multiplicity(
        first in 0_u16..256,
    ) {
        let second = first + 1;
        same_identity(&UnorderedPair::new(first, second), &UnorderedPair::new(second, first));
        prop_assert_ne!(UnorderedPair::new(first, second), UnorderedPair::new(first, first));
        same_identity(&Axiom::inverse_object_properties(ObjectPropertyExpression::named(iri(first)), ObjectPropertyExpression::named(iri(second))),
            &Axiom::inverse_object_properties(ObjectPropertyExpression::named(iri(second)), ObjectPropertyExpression::named(iri(first))));
        let forward = ObjectPropertyChain::try_new(properties(&[first, second])).unwrap();
        prop_assert_ne!(&forward, &ObjectPropertyChain::try_new(properties(&[second, first])).unwrap());
        prop_assert_ne!(forward, ObjectPropertyChain::try_new(properties(&[first, second, first])).unwrap());
    }
}
