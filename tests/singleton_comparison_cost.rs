//! Singleton structural sets reject a different first occurrence immediately.

use std::cell::Cell;
use std::rc::Rc;

use owl_structural_model::{DataRange, OperandSet};

const WIDTHS: [usize; 6] = [2, 4, 63, 64, 65, 1024];

// Deliberately no Clone, Eq, Hash, or Ord implementations. Instrumentation is
// value-owned, and None is a symmetric payload that is not equal to itself.
#[derive(Debug)]
struct Counted {
    value: Option<usize>,
    comparisons: Rc<Cell<usize>>,
}

impl Counted {
    fn new(value: Option<usize>, comparisons: &Rc<Cell<usize>>) -> Self {
        Self {
            value,
            comparisons: Rc::clone(comparisons),
        }
    }
}

impl PartialEq for Counted {
    fn eq(&self, other: &Self) -> bool {
        self.comparisons.set(self.comparisons.get() + 1);
        match (self.value, other.value) {
            (Some(left), Some(right)) => left == right,
            _ => false,
        }
    }
}

fn values(ids: impl IntoIterator<Item = usize>, comparisons: &Rc<Cell<usize>>) -> Vec<Counted> {
    // bounded: all fixture callers supply at most WIDTHS' maximum, 1024 entries.
    ids.into_iter()
        .map(|id| Counted::new(Some(id), comparisons))
        .collect()
}

fn set(ids: impl IntoIterator<Item = usize>, comparisons: &Rc<Cell<usize>>) -> OperandSet<Counted> {
    OperandSet::new(values(ids, comparisons))
}

fn range(
    ids: impl IntoIterator<Item = usize>,
    comparisons: &Rc<Cell<usize>>,
) -> DataRange<Counted> {
    DataRange::data_one_of(values(ids, comparisons)).unwrap()
}

fn compare<T: PartialEq>(singleton: &T, many: &T, singleton_on_left: bool) -> bool {
    let (left, right) = if singleton_on_left {
        (singleton, many)
    } else {
        (many, singleton)
    };
    left == right
}

#[test]
fn singleton_and_wide_sets_reject_the_different_first_member_in_one_comparison() {
    // bounded: at most two failures for each of the six fixed fixture widths.
    let mut violations = Vec::new();
    for width in WIDTHS {
        for singleton_on_left in [true, false] {
            let comparisons = Rc::new(Cell::new(0));
            let singleton = set([width - 1], &comparisons);
            let many = set(0..width, &comparisons);
            assert!(!compare(&singleton, &many, singleton_on_left));
            if comparisons.get() > 1 {
                violations.push((width, singleton_on_left, comparisons.get()));
            }
        }
    }
    assert!(
        violations.is_empty(),
        "(width, singleton_on_left, payload comparisons) exceeded the one-comparison budget: {violations:?}"
    );
}

#[test]
fn data_one_of_rejects_the_different_first_literal_in_one_comparison() {
    // bounded: at most two failures for each of the six fixed fixture widths.
    let mut violations = Vec::new();
    for width in WIDTHS {
        for singleton_on_left in [true, false] {
            let comparisons = Rc::new(Cell::new(0));
            let singleton = range([width - 1], &comparisons);
            let many = range(0..width, &comparisons);
            assert!(!compare(&singleton, &many, singleton_on_left));
            if comparisons.get() > 1 {
                violations.push((width, singleton_on_left, comparisons.get()));
            }
        }
    }
    assert!(
        violations.is_empty(),
        "DataOneOf (width, singleton_on_left, payload comparisons) exceeded the one-comparison budget: {violations:?}"
    );
}

#[test]
fn equal_duplicate_occurrences_all_have_to_match_the_singleton() {
    for width in WIDTHS {
        for singleton_on_left in [true, false] {
            let comparisons = Rc::new(Cell::new(0));
            let singleton = set([7], &comparisons);
            let many = set(std::iter::repeat_n(7, width), &comparisons);
            assert!(compare(&singleton, &many, singleton_on_left));
            assert_eq!(comparisons.get(), width);

            comparisons.set(0);
            let singleton = range([7], &comparisons);
            let many = range(std::iter::repeat_n(7, width), &comparisons);
            assert!(compare(&singleton, &many, singleton_on_left));
            assert_eq!(comparisons.get(), width);
        }
    }
}

#[test]
fn a_different_last_occurrence_cannot_be_hidden_by_equal_duplicates() {
    for width in WIDTHS {
        for singleton_on_left in [true, false] {
            let comparisons = Rc::new(Cell::new(0));
            let singleton = set([7], &comparisons);
            let many = set(std::iter::repeat_n(7, width - 1).chain([9]), &comparisons);
            assert!(!compare(&singleton, &many, singleton_on_left));
            assert_eq!(comparisons.get(), width);

            comparisons.set(0);
            let singleton = range([7], &comparisons);
            let many = range(std::iter::repeat_n(7, width - 1).chain([9]), &comparisons);
            assert!(!compare(&singleton, &many, singleton_on_left));
            assert_eq!(comparisons.get(), width);
        }
    }
}

#[test]
fn empty_sets_do_not_compare_payloads_and_empty_enumerations_remain_invalid() {
    let comparisons = Rc::new(Cell::new(0));
    let empty = set([], &comparisons);
    let another_empty = set([], &comparisons);
    let singleton = set([7], &comparisons);
    assert_eq!(empty, another_empty);
    assert_ne!(empty, singleton);
    assert_ne!(singleton, empty);
    assert_eq!(comparisons.get(), 0);
    assert!(DataRange::<Counted>::data_one_of(vec![]).is_err());
}

#[test]
fn nonreflexive_singleton_payloads_are_compared_instead_of_assumed_equal() {
    let comparisons = Rc::new(Cell::new(0));
    let singleton = OperandSet::new(vec![Counted::new(None, &comparisons)]);
    assert_ne!(singleton, singleton);
    assert_eq!(comparisons.get(), 1);

    comparisons.set(0);
    let singleton = DataRange::data_one_of(vec![Counted::new(None, &comparisons)]).unwrap();
    assert_ne!(singleton, singleton);
    assert_eq!(comparisons.get(), 1);

    let nan = OperandSet::new(vec![f64::NAN]);
    assert_ne!(nan, nan);
    let nan = DataRange::data_one_of(vec![f64::NAN]).unwrap();
    assert_ne!(nan, nan);
    let finite = DataRange::data_one_of(vec![1.0]).unwrap();
    let contains_nan = DataRange::data_one_of(vec![1.0, f64::NAN]).unwrap();
    assert_ne!(finite, contains_nan);
    assert_ne!(contains_nan, finite);
}

#[test]
fn equality_does_not_normalize_serialized_source_occurrences() {
    let source = vec![7_u8, 7, 7, 7];
    let singleton = OperandSet::new(vec![7_u8]);
    let repeated = OperandSet::new(source.clone());
    let json = serde_json::to_string(&repeated).unwrap();
    let binary = postcard::to_allocvec(&repeated).unwrap();
    assert_eq!(singleton, repeated);
    assert_eq!(repeated, singleton);
    assert_eq!(repeated.as_slice(), source.as_slice());
    assert_eq!(json, serde_json::to_string(&source).unwrap());
    assert_eq!(binary, postcard::to_allocvec(&source).unwrap());
    assert_eq!(json, serde_json::to_string(&repeated).unwrap());
    assert_eq!(binary, postcard::to_allocvec(&repeated).unwrap());

    let singleton = DataRange::data_one_of(vec![7_u8]).unwrap();
    let repeated = DataRange::data_one_of(source.clone()).unwrap();
    let json = serde_json::to_string(&repeated).unwrap();
    let binary = postcard::to_allocvec(&repeated).unwrap();
    assert_eq!(singleton, repeated);
    assert_eq!(repeated, singleton);
    assert_eq!(json, serde_json::to_string(&repeated).unwrap());
    assert_eq!(binary, postcard::to_allocvec(&repeated).unwrap());
    let from_json: DataRange<u8> = serde_json::from_str(&json).unwrap();
    let from_binary: DataRange<u8> = postcard::from_bytes(&binary).unwrap();
    for value in [&repeated, &from_json, &from_binary] {
        let DataRange::DataOneOf(occurrences) = value else {
            panic!("expected the source enumeration");
        };
        assert_eq!(occurrences.as_slice(), source.as_slice());
    }
}
