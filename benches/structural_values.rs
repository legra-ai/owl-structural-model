//! Dependency-free, bounded structural equality and hashing measurements.

use iri_rfc3987::Iri;
use owl_structural_model::OperandSet;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::hint::black_box;
use std::time::{Duration, Instant};

type Expression = owl_structural_model::ClassExpression;

const WIDTHS: [usize; 4] = [16, 64, 256, 1024];
const DEPTHS: [usize; 4] = [0, 4, 8, 12];
const SAMPLES: usize = 7;
const MIN_BATCH: Duration = Duration::from_millis(10);
const MAX_ITERATIONS: u32 = 1 << 20;

struct Case<T> {
    name: &'static str,
    size: usize,
    left: T,
    right: T,
    equal: bool,
}

fn main() {
    let arguments: Vec<_> = std::env::args().skip(1).collect();
    assert!(
        arguments
            .iter()
            .all(|arg| arg == "--bench" || arg == "--test"),
        "expected only Cargo's --bench or --test flags"
    );
    // Cargo test --all-targets runs harness=false executables without --bench.
    // Keep that path a tiny semantic smoke check, never a timing workload.
    if !arguments.iter().any(|arg| arg == "--bench") {
        smoke();
        return;
    }
    println!("case,size,operation,iterations,min_ns,median_ns,max_ns");
    for width in WIDTHS {
        for case in set_cases(width) {
            measure_case(&case);
        }
        for case in expression_cases(width) {
            measure_case(&case);
        }
    }
    for depth in DEPTHS {
        measure_case(&Case {
            name: "nested_union_equal",
            size: depth,
            left: nested(depth, false),
            right: nested(depth, true),
            equal: true,
        });
        measure_case(&Case {
            name: "complement_chain_equal",
            size: depth * 16,
            left: complement_chain(depth * 16),
            right: complement_chain(depth * 16),
            equal: true,
        });
    }
}

fn smoke() {
    for case in set_cases(4) {
        verify(&case);
    }
    for case in expression_cases(4) {
        verify(&case);
    }
    verify(&Case {
        name: "nested_union_equal",
        size: 2,
        left: nested(2, false),
        right: nested(2, true),
        equal: true,
    });
    assert_eq!(complement_chain(4), complement_chain(4));
    println!("structural benchmark smoke checks passed");
}

fn set_cases(width: usize) -> [Case<OperandSet<usize>>; 3] {
    // bounded: benchmark fixtures contain at most WIDTHS' maximum occurrences.
    let forward: Vec<_> = (0..width).collect();
    let mut unequal = forward.clone();
    unequal[width - 1] = width;
    [
        Case {
            name: "set_equal_reversed",
            size: width,
            left: OperandSet::new(forward.clone()),
            right: OperandSet::new(forward.iter().copied().rev().collect()),
            equal: true,
        },
        Case {
            name: "set_unequal_last",
            size: width,
            left: OperandSet::new(forward),
            right: OperandSet::new(unequal),
            equal: false,
        },
        Case {
            name: "set_duplicates_eight_unique",
            size: width,
            left: OperandSet::new((0..width).map(|i| i % 8).collect()),
            right: OperandSet::new((0..width).rev().map(|i| i % 8).collect()),
            equal: true,
        },
    ]
}

fn expression_cases(width: usize) -> [Case<Expression>; 2] {
    // bounded: fixture construction is linear in width, outside timing.
    let forward: Vec<_> = (0..width).map(named).collect();
    let mut unequal = forward.clone();
    unequal[width - 1] = named(width);
    [
        Case {
            name: "class_union_equal_reversed",
            size: width,
            left: Expression::object_union_of(forward.clone()).unwrap(),
            right: Expression::object_union_of(forward.into_iter().rev().collect()).unwrap(),
            equal: true,
        },
        Case {
            name: "class_union_unequal_last",
            size: width,
            left: Expression::object_union_of((0..width).map(named).collect()).unwrap(),
            right: Expression::object_union_of(unequal).unwrap(),
            equal: false,
        },
    ]
}

fn named(index: usize) -> Expression {
    Expression::named(
        Iri::parse(&format!("urn:bench:class:{index:08}"))
            .unwrap()
            .into(),
    )
}

fn nested(depth: usize, reverse: bool) -> Expression {
    // One recursive child and one distinct leaf per level: only 2*depth+1
    // nodes, not a materialized exponential tree. Depth is capped at 12.
    let mut value = named(0);
    for level in 1..=depth {
        let mut operands = vec![value, named(level)];
        if reverse {
            operands.reverse();
        }
        value = Expression::object_union_of(operands).unwrap();
    }
    value
}

fn complement_chain(depth: usize) -> Expression {
    let mut value = named(0);
    for _ in 0..depth {
        value = Expression::ObjectComplementOf(Box::new(value));
    }
    value
}

fn digest(value: &impl Hash) -> u64 {
    let mut state = DefaultHasher::new();
    value.hash(&mut state);
    state.finish()
}

fn verify<T: Eq + Hash>(case: &Case<T>) {
    assert!(
        (case.left == case.right) == case.equal,
        "incorrect fixture {} at {}",
        case.name,
        case.size
    );
    if case.equal {
        assert_eq!(digest(&case.left), digest(&case.right));
    }
}

fn measure_case<T: Eq + Hash>(case: &Case<T>) {
    verify(case);
    measure(case.name, case.size, "eq", || {
        u64::from(black_box(&case.left) == black_box(&case.right))
    });
    measure(case.name, case.size, "hash", || {
        digest(black_box(&case.left))
    });
}

fn batch(iterations: u32, operation: &mut impl FnMut() -> u64) -> Duration {
    let start = Instant::now();
    for _ in 0..iterations {
        black_box(operation());
    }
    start.elapsed()
}

fn measure(name: &str, size: usize, operation_name: &str, mut operation: impl FnMut() -> u64) {
    let mut iterations = 1;
    while batch(iterations, &mut operation) < MIN_BATCH && iterations < MAX_ITERATIONS {
        iterations *= 2;
    }
    let mut samples = [0_u128; SAMPLES];
    for sample in &mut samples {
        *sample = batch(iterations, &mut operation).as_nanos() / u128::from(iterations);
    }
    samples.sort_unstable();
    println!(
        "{name},{size},{operation_name},{iterations},{},{},{}",
        samples[0],
        samples[SAMPLES / 2],
        samples[SAMPLES - 1]
    );
}
