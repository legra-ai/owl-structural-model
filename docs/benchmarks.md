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

## Baseline measurement

Measured on 2026-11-29 from source `aef70df` (model source based on `b8ebbc7`,
version 2.3.8), using the command above. Host: Apple M3 Max, 16 logical CPUs,
128 GiB RAM, macOS 27.0.1 (26A434), `aarch64-apple-darwin`.
Compiler: `rustc 1.99.1 (58cf8f9c3 2026-10-13)`, LLVM 23.1.1.
The benchmark-lane commit is integrated without changing its harness. For
reproduction independent of that local commit ID, the SHA-256 fingerprints are:

```text
dce450ef57748aedff57973a6ac9817f5150aa987b66dd1ee7b72dbdf1c8eef6  benches/structural_values.rs
230c54f92da041fe01870224dcf4223529794ad9fd063a191ac19d9ad61aed5d  Cargo.lock
```

Default Cargo bench profile, without custom `RUSTFLAGS`, CPU affinity, or a
frequency governor. Other development work was active on this host; seven
batches within one run do not establish cross-host or isolated-run statistics.

Selected medians (nanoseconds per operation):

| Case | Width/depth | Input nodes/occurrences | Equality | Hash |
| --- | ---: | ---: | ---: | ---: |
| Integer set, reversed | 64 | 64 | 391 | 680 |
| Integer set, reversed | 256 | 256 | 5,806 | 2,777 |
| Integer set, reversed | 1,024 | 1,024 | 101,800 | 12,288 |
| Integer set, eight unique | 1,024 | 1,024 | 1,530 | 7,509 |
| Class union, reversed | 64 | 65 | 15,935 | 1,066 |
| Class union, reversed | 256 | 257 | 266,813 | 4,412 |
| Class union, reversed | 1,024 | 1,025 | 4,116,333 | 19,177 |
| Class union, unequal last | 1,024 | 1,025 | 2,001,463 | 18,464 |
| Nested union, reversed | 4 | 9 | 494 | 161 |
| Nested union, reversed | 8 | 17 | 8,242 | 346 |
| Nested union, reversed | 12 | 25 | 132,999 | 514 |
| Complement chain | 64 | 65 | 80 | 236 |
| Complement chain | 128 | 129 | 167 | 472 |
| Complement chain | 192 | 193 | 429 | 716 |

For flat equal class unions, 4x width increased equality time about 16x in
both larger steps, consistent with the two-direction membership scans in
`OperandSet::eq`. Duplicate-heavy integer sets behave differently: each
membership search finds a match among the first eight occurrences, so their
comparison scales much more gently. This is why distinct and duplicate-heavy
workloads are recorded separately.

Nested-union equality increased about 16x for each additional four levels,
although each step adds only eight input nodes. At every equal union node,
the symmetric membership scans compare the recursive child in both directions;
that repeats work down the chain. This demonstrates a separate depth-sensitive
cost beyond the flat-width case. Complement-chain hashing and comparison do not
perform unordered scans and grow much more gently. No stack-limit or
unbounded-input claim is made: the measured depth stops at 12 unions or 192
complements, and there is no extrapolated production latency budget.

The findings justify a separately scoped investigation into repeated recursive
comparisons if real consumers approach these shapes. They do not justify a
silent `Hash` bound, canonicalization, lost duplicate/source occurrences, or a
replacement of structural equality with byte equality. This change supplies
measurements and reproducibility only; production algorithms are unchanged.

Complete CSV from this run:

```csv
case,size,operation,iterations,min_ns,median_ns,max_ns
set_equal_reversed,16,eq,262144,38,38,38
set_equal_reversed,16,hash,65536,158,162,187
set_unequal_last,16,eq,1048576,17,17,18
set_unequal_last,16,hash,65536,165,167,172
set_duplicates_eight_unique,16,eq,524288,23,24,24
set_duplicates_eight_unique,16,hash,131072,143,157,159
class_union_equal_reversed,16,eq,8192,1230,1232,1263
class_union_equal_reversed,16,hash,65536,245,249,254
class_union_unequal_last,16,eq,16384,573,577,585
class_union_unequal_last,16,hash,65536,239,242,246
set_equal_reversed,64,eq,32768,390,391,407
set_equal_reversed,64,hash,16384,632,680,692
set_unequal_last,64,eq,65536,179,180,185
set_unequal_last,64,hash,16384,632,636,662
set_duplicates_eight_unique,64,eq,131072,95,96,97
set_duplicates_eight_unique,64,hash,32768,515,525,568
class_union_equal_reversed,64,eq,1024,15610,15935,16180
class_union_equal_reversed,64,hash,16384,1000,1066,1078
class_union_unequal_last,64,eq,2048,8224,8737,9032
class_union_unequal_last,64,hash,16384,986,1003,1014
set_equal_reversed,256,eq,2048,5789,5806,6067
set_equal_reversed,256,hash,4096,2733,2777,2911
set_unequal_last,256,eq,4096,2816,2862,2956
set_unequal_last,256,hash,4096,2731,2775,2782
set_duplicates_eight_unique,256,eq,32768,378,393,394
set_duplicates_eight_unique,256,hash,8192,2134,2231,2327
class_union_equal_reversed,256,eq,64,254074,266813,268036
class_union_equal_reversed,256,hash,4096,4244,4412,4463
class_union_unequal_last,256,eq,128,126337,128344,138631
class_union_unequal_last,256,hash,4096,4125,4183,4304
set_equal_reversed,1024,eq,128,101253,101800,102576
set_equal_reversed,1024,hash,1024,11333,12288,12555
set_unequal_last,1024,eq,256,46202,47279,48323
set_unequal_last,1024,hash,1024,11584,12042,12108
set_duplicates_eight_unique,1024,eq,8192,1454,1530,1560
set_duplicates_eight_unique,1024,hash,2048,7424,7509,7994
class_union_equal_reversed,1024,eq,4,4029802,4116333,4148323
class_union_equal_reversed,1024,hash,1024,18805,19177,19448
class_union_unequal_last,1024,eq,8,1958448,2001463,2113208
class_union_unequal_last,1024,hash,1024,18217,18464,19866
nested_union_equal,0,eq,1048576,3,3,3
nested_union_equal,0,hash,1048576,12,12,12
complement_chain_equal,0,eq,1048576,3,3,3
complement_chain_equal,0,hash,1048576,11,11,11
nested_union_equal,4,eq,32768,472,494,501
nested_union_equal,4,hash,65536,158,161,165
complement_chain_equal,64,eq,131072,78,80,97
complement_chain_equal,64,hash,65536,232,236,273
nested_union_equal,8,eq,2048,7894,8242,8832
nested_union_equal,8,hash,32768,337,346,359
complement_chain_equal,128,eq,65536,167,167,169
complement_chain_equal,128,hash,32768,467,472,474
nested_union_equal,12,eq,128,123906,132999,142282
nested_union_equal,12,hash,32768,508,514,520
complement_chain_equal,192,eq,32768,407,429,438
complement_chain_equal,192,hash,16384,715,716,718
```
