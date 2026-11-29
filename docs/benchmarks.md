# Structural value benchmarks

Run `cargo bench --locked --bench structural_values` from the repository root.
The harness uses only the crate and its existing dependencies. It prints CSV
with nanoseconds per operation: minimum, median, and maximum of seven batches.
Each batch is calibrated to at least 10 ms unless the iteration cap is reached.
Inputs and results pass through `std::hint::black_box`; fixture construction and
semantic assertions run outside the timed region. Hashing includes hasher
construction and the current implementation's allocation and sorting costs.
The hasher is `std::collections::hash_map::DefaultHasher`, not a serialization or
canonical digest contract.

`cargo test --locked --bench structural_values` runs tiny correctness smoke
checks instead of timing. The same bounded smoke path runs under
`cargo test --all-targets`, including from the published package. Timing only
starts when Cargo supplies `--bench`.

The suite measures integer operand sets of 16, 64, 256, and 1,024 occurrences:
equal reversed orders, unequal sets whose last member differs, and repeated
occurrences with exactly eight unique values. It also measures equal reversed
and last-member-unequal unions of named OWL classes at those widths. Sizes and
fixture loops are fixed; this harness never reads a workspace-scale relation.

For recursive values, nested binary unions have depths 0, 4, 8, and 12. Each
level adds one distinct named leaf and one union node: the input therefore has
`2 * depth + 1` nodes, **not** an exponentially sized tree. The right-hand input
reverses the two operands at each level. Complement chains have depths 0, 64,
128, and 192, with `depth + 1` nodes. These separate unordered nested comparisons
from ordinary ordered recursive comparisons. Depth limits keep fixture creation,
measurement, and recursive destruction bounded.

These are local microbenchmarks, not service budgets. Report hardware, compiler,
load, and exact source revision alongside results. Do not infer a production
latency limit or silently change generic trait bounds from these timings.
`OperandSet` equality requires only `PartialEq`; construction does not require
`Hash` or `Ord`. A different lookup algorithm must preserve that explicit API
contract or receive separate approval to change it. No algorithm changes are
part of this benchmark suite.
