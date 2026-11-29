//! Deterministic comparison budgets for linearly sized recursive values.

use std::cell::Cell;
use std::rc::Rc;

use iri_rfc3987::Iri;
use owl_structural_model::{ClassExpression, OperandSet};

// Deliberately PartialEq-only: equality must not acquire Clone, Eq, or Hash
// requirements for caller-owned payloads. All instrumentation is value-owned.
#[derive(Debug)]
struct Counted {
    id: usize,
    comparisons: Rc<Cell<usize>>,
}

impl Counted {
    fn new(id: usize, comparisons: &Rc<Cell<usize>>) -> Self {
        Self {
            id,
            comparisons: Rc::clone(comparisons),
        }
    }
}

impl PartialEq for Counted {
    fn eq(&self, other: &Self) -> bool {
        self.comparisons.set(self.comparisons.get() + 1);
        self.id == other.id
    }
}

#[derive(Debug, PartialEq)]
enum RecursiveValue {
    Leaf(Counted),
    Association(OperandSet<Self>),
}

fn recursive_value(
    depth: usize,
    fanout: usize,
    reverse: bool,
    comparisons: &Rc<Cell<usize>>,
) -> RecursiveValue {
    let mut value = RecursiveValue::Leaf(Counted::new(0, comparisons));
    for level in 1..=depth {
        // bounded: fanout is 2, 4, or 5; only one child is recursive.
        let mut members = vec![value];
        members.extend((1..fanout).map(|offset| {
            RecursiveValue::Leaf(Counted::new(level * fanout + offset, comparisons))
        }));
        if reverse {
            members.reverse();
        }
        value = RecursiveValue::Association(OperandSet::new(members));
    }
    value
}

fn literal_leaf(id: usize, comparisons: &Rc<Cell<usize>>) -> ClassExpression<Counted, ()> {
    ClassExpression::data_has_value(
        Iri::parse("urn:comparison:value").unwrap().into(),
        Counted::new(id, comparisons),
    )
}

fn recursive_class(
    depth: usize,
    fanout: usize,
    reverse: bool,
    comparisons: &Rc<Cell<usize>>,
) -> ClassExpression<Counted, ()> {
    let mut value = literal_leaf(0, comparisons);
    for level in 1..=depth {
        // bounded: fanout is 2, 4, or 5; only one child is recursive.
        let mut members = vec![value];
        members
            .extend((1..fanout).map(|offset| literal_leaf(level * fanout + offset, comparisons)));
        if reverse {
            members.reverse();
        }
        value = ClassExpression::object_union_of(members).unwrap();
    }
    value
}

#[test]
fn unique_recursive_operand_sets_have_linear_payload_comparison_cost() {
    for fanout in [2, 4, 5] {
        for reverse in [false, true] {
            for depth in [0, 1, 2, 4, 8, 12] {
                let comparisons = Rc::new(Cell::new(0));
                let left = recursive_value(depth, fanout, false, &comparisons);
                let right = recursive_value(depth, fanout, reverse, &comparisons);
                assert_eq!(left, right);
                let actual = comparisons.get();
                let leaves = (fanout - 1) * depth + 1;
                let budget = 2 * fanout * leaves;
                assert!(
                    actual <= budget,
                    "fanout {fanout}, depth {depth}, reverse {reverse}: {actual} payload comparisons exceed linear budget {budget} for {leaves} leaves",
                );
            }
        }
    }
}

#[test]
fn nested_owl_unions_have_linear_literal_comparison_cost() {
    for fanout in [2, 4, 5] {
        for reverse in [false, true] {
            for depth in [0, 1, 2, 4, 8, 12] {
                let comparisons = Rc::new(Cell::new(0));
                let left = recursive_class(depth, fanout, false, &comparisons);
                let right = recursive_class(depth, fanout, reverse, &comparisons);
                assert_eq!(left, right);
                let actual = comparisons.get();
                let leaves = (fanout - 1) * depth + 1;
                let budget = 2 * fanout * leaves;
                assert!(
                    actual <= budget,
                    "OWL union fanout {fanout}, depth {depth}, reverse {reverse}: {actual} literal comparisons exceed linear budget {budget} for {leaves} leaves",
                );
            }
        }
    }
}

fn counted_set(ids: &[usize], comparisons: &Rc<Cell<usize>>) -> OperandSet<Counted> {
    OperandSet::new(
        ids.iter()
            .map(|id| Counted::new(*id, comparisons))
            .collect(),
    )
}

#[test]
fn duplicate_occurrences_do_not_hide_unmatched_members() {
    let comparisons = Rc::new(Cell::new(0));
    for (left, right) in [
        (&[1, 1, 2][..], &[2, 1][..]),
        (&[1, 2][..], &[2, 2, 1, 1][..]),
        (&[1, 1][..], &[1][..]),
    ] {
        assert_eq!(
            counted_set(left, &comparisons),
            counted_set(right, &comparisons)
        );
        assert_eq!(
            counted_set(right, &comparisons),
            counted_set(left, &comparisons)
        );
    }
    for (left, right) in [
        (&[1, 1][..], &[1, 2][..]),
        (&[1][..], &[1, 2][..]),
        (&[1, 2, 2][..], &[1, 3, 3][..]),
    ] {
        assert_ne!(
            counted_set(left, &comparisons),
            counted_set(right, &comparisons)
        );
        assert_ne!(
            counted_set(right, &comparisons),
            counted_set(left, &comparisons)
        );
    }
}

#[test]
fn empty_partial_eq_only_sets_compare_without_payload_calls() {
    let comparisons = Rc::new(Cell::new(0));
    assert_eq!(
        counted_set(&[], &comparisons),
        counted_set(&[], &comparisons)
    );
    assert_ne!(
        counted_set(&[], &comparisons),
        counted_set(&[1], &comparisons)
    );
    assert_ne!(
        counted_set(&[1], &comparisons),
        counted_set(&[], &comparisons)
    );
    assert_eq!(comparisons.get(), 0);
}

#[test]
fn nonreflexive_payloads_still_require_a_successful_match() {
    let not_equal_to_itself = OperandSet::new(vec![f64::NAN]);
    assert_ne!(not_equal_to_itself, not_equal_to_itself);
    assert_ne!(
        OperandSet::new(vec![1.0, f64::NAN]),
        OperandSet::new(vec![1.0])
    );
    assert_ne!(
        OperandSet::new(vec![1.0]),
        OperandSet::new(vec![1.0, f64::NAN])
    );
}

fn repeated_recursive_value(depth: usize, comparisons: &Rc<Cell<usize>>) -> RecursiveValue {
    if depth == 0 {
        return RecursiveValue::Leaf(Counted::new(0, comparisons));
    }
    // bounded: four children per level, depth at most four (256 leaves/input).
    RecursiveValue::Association(OperandSet::new(
        (0..4)
            .map(|_| repeated_recursive_value(depth - 1, comparisons))
            .collect(),
    ))
}

#[test]
fn duplicate_recursive_children_do_not_add_comparison_work() {
    // The original short-circuit scans made eight child comparisons per node.
    for (depth, budget) in [1, 8, 64, 512, 4096].into_iter().enumerate() {
        let comparisons = Rc::new(Cell::new(0));
        let left = repeated_recursive_value(depth, &comparisons);
        let right = repeated_recursive_value(depth, &comparisons);
        assert_eq!(left, right);
        let actual = comparisons.get();
        assert!(
            actual <= budget,
            "duplicate depth {depth}: {actual} comparisons exceed original budget {budget}"
        );
    }
}

#[test]
fn duplicate_and_missing_members_remain_correct_across_machine_word_boundaries() {
    let word_bits = usize::BITS as usize;
    for width in [word_bits - 1, word_bits, word_bits + 1, 2 * word_bits + 1] {
        let comparisons = Rc::new(Cell::new(0));
        // bounded: at most two machine words plus one generated test member.
        let right: Vec<_> = (0..width).collect();
        let mut reordered = right.iter().rev().copied().collect::<Vec<_>>();
        reordered.insert(width / 2, width - 1);
        assert_eq!(
            counted_set(&reordered, &comparisons),
            counted_set(&right, &comparisons)
        );
        assert_eq!(
            counted_set(&right, &comparisons),
            counted_set(&reordered, &comparisons)
        );

        let mut missing_final = right.clone();
        missing_final[width - 1] = 0;
        assert_ne!(
            counted_set(&missing_final, &comparisons),
            counted_set(&right, &comparisons)
        );
        assert_ne!(
            counted_set(&right, &comparisons),
            counted_set(&missing_final, &comparisons)
        );

        // Repeated matches for index zero do not witness the final occurrence.
        let repeated = vec![0; width];
        let mut final_difference = repeated.clone();
        final_difference[width - 1] = 1;
        assert_ne!(
            counted_set(&repeated, &comparisons),
            counted_set(&final_difference, &comparisons)
        );
        assert_ne!(
            counted_set(&final_difference, &comparisons),
            counted_set(&repeated, &comparisons)
        );
    }
}
