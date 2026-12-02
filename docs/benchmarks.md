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

The original wide suite measures integer operand sets of 16, 64, 256, and
1,024 occurrences: equal reversed orders, unequal sets whose last member
differs, and repeated occurrences with exactly eight unique values. Equal
reversed and last-member-unequal unions of named OWL classes use those widths.
Additional flat-set cases cover widths 0, 1, 2, 4, 63, 64, and 65, including the
64-bit witness-word boundary. Singleton-versus-many cases use widths 0, 1, 2,
4, 16, 63, 64, 65, 256, and 1,024 on the many side, in both argument directions.
They include ascending/reversed distinct members, a last differing member after
repetitions, and equal duplicate occurrences. Zero/one-occurrence fixtures use
raw operand sets; no invalid singleton or empty OWL union is constructed. All
fixture loops and sizes are fixed; this harness never reads a workspace-scale
relation. Smoke checks cover the new shapes without running timing batches.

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

## Recursive comparison correction: paired measurements

Measured later on 2026-11-29, on the same host/compiler described above, with
exactly the same 56-row harness and lockfile. The baseline executable was built
from `aef70df` (model source `b8ebbc7`); production model source is unchanged in
contract-test merge `9317cfd`. The final source is root commit
`fa5d758494284c25f2c94c88156fd6f5e76514f4`, copied without source changes into
measurement-lane commit `0e7025a`. The executable fingerprints are local build
identifiers, not portable expected binary hashes:

```text
f1392f5d381fe4573dba2d8f7906a4ca2562bda2c629dc97e5962ebe4290a12a  baseline executable
a86be953c3c61d27c0f9ba075e202f50b89f793642ca8ccc06d468199cb55e36  final executable
b5e74700c9701f93e36786ecae53a7bc8fcafd44ee87baaf24aebeb5e9c70085  final src/operand_set.rs
```

Integration subsequently rebased onto automatic version commit `fdcb2e4`
(2.3.9). That commit only changes the package's own version in the manifest
and lockfile. The measured comparison source and harness fingerprints remain
unchanged; these timings and the earlier lockfile fingerprint describe the
pre-rebase 2.3.8 builds.

Build with `cargo bench --locked --bench structural_values --no-run`, then run
the resulting baseline, final, and baseline executables sequentially with
`--bench`. Both builds used the normal Cargo bench profile. Each executable
still runs the same semantic fixture assertions before measurement. No model,
harness, compiler, or lockfile edits were made during the final three runs;
no compilation was intentionally run concurrently by this benchmark agent.
Other unrelated development activity on this host was not controlled.

The implementation records witnessed right-hand positions during the first
membership pass and skips those proven comparisons during the reverse pass.
The lookup visits candidates in order and short-circuits at the first match.
It evaluates each candidate at most once per lookup. An eager four-candidate
mask was investigated and rejected: it compared later recursive candidates
even after a match, and the deterministic duplicate-child regression exposed
extra recursive work. The final four-way unrolled helper retains short
circuiting; it does not add `Hash`, `Ord`, or `Clone` bounds.

This trades some extra bookkeeping for avoiding repeated recursive comparisons.
On this 64-bit host, right-hand sets of up to 64 occurrences use an inline word;
larger sets allocate `ceil(right_occurrences / 64)` words for witness bits
(128 bytes at 1,024 occurrences, excluding allocator metadata). Recursive
binary nodes use no witness heap allocation. Active call frames still consume
stack, and repeated duplicate subtrees are not claimed to have linear cost.
Source occurrence order, duplicates, serialization, and hashing are unchanged.

Selected medians in ns/op; both bracketing baseline results are shown instead
of collapsing visibly different baselines into a misleading single ratio:

| Case | Size | Baseline before | Final | Baseline after |
| --- | ---: | ---: | ---: | ---: |
| Integer set, reversed | 16 | 36 | 49 | 37 |
| Integer set, reversed | 64 | 369 | 455 | 373 |
| Integer set, reversed | 256 | 5,800 | 6,439 | 5,841 |
| Integer set, reversed | 1,024 | 95,357 | 97,939 | 97,376 |
| Integer set, unequal last | 16 | 17 | 43 | 17 |
| Integer set, unequal last | 64 | 189 | 423 | 186 |
| Integer set, unequal last | 256 | 3,612 | 6,520 | 2,927 |
| Integer set, unequal last | 1,024 | 48,324 | 101,907 | 122,050 |
| Integer set, eight unique | 256 | 375 | 746 | 396 |
| Integer set, eight unique | 1,024 | 1,467 | 2,636 | 1,474 |
| Class union, reversed | 64 | 16,115 | 15,181 | 16,402 |
| Class union, reversed | 256 | 258,964 | 123,615 | 261,239 |
| Class union, reversed | 1,024 | 4,115,281 | 1,898,609 | 4,073,521 |
| Class union, unequal last | 1,024 | 2,035,614 | 1,933,145 | 2,057,479 |
| Nested union, reversed | 4 | 519 | 61 | 502 |
| Nested union, reversed | 8 | 7,847 | 167 | 8,260 |
| Nested union, reversed | 12 | 138,024 | 196 | 126,906 |
| Complement chain | 64 | 104 | 89 | 79 |
| Complement chain | 128 | 168 | 220 | 168 |
| Complement chain | 192 | 279 | 246 | 248 |

The intended depth-sensitive improvement is substantial: the 25-node depth-12
nested union takes 196 ns, against 126,906–138,024 ns for the baseline (about
647–704 times faster in this run). The 1,024-wide equal class union is about
2.15–2.17 times faster. These are observations of this harness and host, not
universal speedup guarantees or service budgets.

Regressions remain visible. Cheap integer comparisons pay witness/index lookup
costs: unequal sets at widths 16 and 64 are about 2.53x and 2.24–2.27x slower;
eight-unique sets at widths 256 and 1,024 are about 1.88–1.99x and 1.79–1.80x
slower. Generic first-match indexing does not preserve all of the primitive
`slice.contains` optimization opportunities of the old boolean-only lookup.
No type-size heuristic or stronger trait bound was introduced to hide this
tradeoff. The unchanged complement-chain control at depth 128 is 220 ns versus
168 ns on both sides (1.31x slower); its cause is not established by this run.

Noise also limits conclusions for individual rows: baseline unequal integer
width 1,024 moved from 48,324 to 122,050 ns, so the final 101,907 ns lies between
the bracketing medians. Do not call that row a demonstrated win. An earlier
final-source run overlapped brief local focused-test compilation and showed
large baseline drift: reversed integer width 256 was 15,518 then 5,740 ns,
and reversed class union width 1,024 was 12,814,896 then 4,188,625 ns. That
entire noisy series is retained below rather than silently discarded. The
final repeated series removes that intentional local build overlap but does
not claim an idle or isolated machine. Deterministic comparison-count tests,
not wall-clock thresholds, guard the intended recursive work reduction.

Complete final-source paired CSV (all 56 cases/operations, including hash and
complement controls; each run contributes its batch iterations and all three
sample statistics):

```csv
case,size,operation,before_iterations,before_min_ns,before_median_ns,before_max_ns,fixed_iterations,fixed_min_ns,fixed_median_ns,fixed_max_ns,after_iterations,after_min_ns,after_median_ns,after_max_ns
set_equal_reversed,16,eq,524288,35,36,36,262144,49,49,50,524288,36,37,37
set_equal_reversed,16,hash,65536,164,167,167,65536,168,168,169,65536,158,163,167
set_unequal_last,16,eq,1048576,17,17,17,262144,42,43,43,1048576,17,17,17
set_unequal_last,16,hash,65536,163,164,164,65536,166,169,170,65536,160,165,166
set_duplicates_eight_unique,16,eq,524288,23,23,24,262144,39,39,79,524288,23,24,24
set_duplicates_eight_unique,16,hash,65536,147,159,172,65536,150,151,304,65536,144,154,168
class_union_equal_reversed,16,eq,8192,1202,1219,1248,8192,589,597,1413,8192,1229,1245,1414
class_union_equal_reversed,16,hash,65536,242,243,245,65536,250,251,447,65536,245,246,248
class_union_unequal_last,16,eq,16384,602,604,647,32768,594,619,638,16384,599,612,676
class_union_unequal_last,16,hash,65536,245,247,249,65536,241,246,247,65536,245,246,251
set_equal_reversed,64,eq,32768,369,369,388,32768,451,455,460,32768,362,373,382
set_equal_reversed,64,hash,16384,647,654,659,16384,649,656,663,16384,650,661,670
set_unequal_last,64,eq,65536,187,189,192,32768,421,423,426,65536,183,186,187
set_unequal_last,64,hash,16384,627,650,658,16384,633,644,1039,16384,647,650,663
set_duplicates_eight_unique,64,eq,131072,92,92,156,65536,161,162,167,131072,91,92,92
set_duplicates_eight_unique,64,hash,32768,538,543,678,32768,534,538,616,32768,544,547,729
class_union_equal_reversed,64,eq,1024,15920,16115,16438,2048,7855,15181,38836,512,16009,16402,18404
class_union_equal_reversed,64,hash,16384,1008,1012,1025,16384,1049,1050,1888,16384,988,1006,1059
class_union_unequal_last,64,eq,2048,8119,8139,8166,1024,7823,7837,12354,2048,7994,8204,8536
class_union_unequal_last,64,hash,16384,998,1002,1035,16384,1000,1002,1097,16384,1012,1019,1032
set_equal_reversed,256,eq,2048,5785,5800,5842,2048,6397,6439,6523,2048,5767,5841,5901
set_equal_reversed,256,hash,4096,2757,2786,3328,4096,2686,2782,2807,4096,2737,2772,2797
set_unequal_last,256,eq,4096,2913,3612,4028,2048,6445,6520,6550,4096,2900,2927,2949
set_unequal_last,256,hash,4096,2686,2759,3057,4096,2684,2784,2808,4096,2777,2787,3842
set_duplicates_eight_unique,256,eq,32768,373,375,378,16384,737,746,757,32768,377,396,689
set_duplicates_eight_unique,256,hash,8192,2141,2195,2201,8192,2176,2196,2208,8192,2195,2195,2312
class_union_equal_reversed,256,eq,64,257885,258964,261209,128,117678,123615,125670,32,260971,261239,551417
class_union_equal_reversed,256,hash,4096,4166,4223,4305,4096,4105,4201,4334,2048,4241,4245,5704
class_union_unequal_last,256,eq,128,130100,130688,131441,128,119936,121226,124474,128,131612,134686,170006
class_union_unequal_last,256,hash,4096,4196,4252,4281,4096,4091,4168,4216,4096,4294,6738,14368
set_equal_reversed,1024,eq,128,93877,95357,97229,128,96783,97939,98397,128,96324,97376,98807
set_equal_reversed,1024,hash,1024,11825,11879,11902,1024,11826,12009,12074,1024,11929,11959,55965
set_unequal_last,1024,eq,256,47948,48324,48557,128,101760,101907,102144,64,48744,122050,570632
set_unequal_last,1024,hash,1024,11787,11849,11888,1024,11899,11966,12131,1024,12028,12072,14401
set_duplicates_eight_unique,1024,eq,8192,1455,1467,1478,4096,2627,2636,2654,8192,1460,1474,1481
set_duplicates_eight_unique,1024,hash,2048,7315,7416,7487,2048,7378,7400,7503,2048,7323,7456,7546
class_union_equal_reversed,1024,eq,4,4098645,4115281,4136156,8,1886895,1898609,1964687,4,4055448,4073521,4145718
class_union_equal_reversed,1024,hash,1024,18649,18689,18796,1024,18658,18805,18917,1024,18298,18619,18991
class_union_unequal_last,1024,eq,8,2006208,2035614,2411177,8,1926724,1933145,2602468,8,2052197,2057479,2079406
class_union_unequal_last,1024,hash,1024,18596,18639,18855,512,19330,19382,21640,1024,18693,18942,19208
nested_union_equal,0,eq,1048576,3,3,3,1048576,3,3,3,1048576,3,3,3
nested_union_equal,0,hash,1048576,11,11,11,1048576,11,11,12,1048576,11,11,11
complement_chain_equal,0,eq,1048576,3,3,3,1048576,3,3,3,1048576,3,3,3
complement_chain_equal,0,hash,1048576,11,11,13,1048576,11,11,11,1048576,11,11,11
nested_union_equal,4,eq,32768,490,519,622,262144,60,61,65,32768,467,502,547
nested_union_equal,4,hash,32768,165,168,203,65536,159,159,267,65536,158,160,169
complement_chain_equal,64,eq,65536,76,104,207,16384,78,89,220,131072,77,79,94
complement_chain_equal,64,hash,65536,240,241,258,65536,241,310,859,65536,236,237,243
nested_union_equal,8,eq,2048,7510,7847,8769,131072,116,167,238,2048,7840,8260,8468
nested_union_equal,8,hash,32768,326,327,332,32768,346,760,1183,32768,322,327,348
complement_chain_equal,128,eq,65536,168,168,172,65536,169,220,255,65536,166,168,170
complement_chain_equal,128,hash,32768,466,472,479,32768,471,478,3170,32768,471,471,472
nested_union_equal,12,eq,128,124981,138024,164323,32768,176,196,543,128,125492,126906,127780
nested_union_equal,12,hash,8192,530,723,1522,32768,505,535,548,32768,497,499,505
complement_chain_equal,192,eq,65536,247,279,427,65536,245,246,251,65536,246,248,249
complement_chain_equal,192,hash,16384,715,715,1440,16384,700,705,707,16384,694,698,712
```

Earlier noisy final-source paired CSV, retained in full:

```csv
case,size,operation,before_iterations,before_min_ns,before_median_ns,before_max_ns,fixed_iterations,fixed_min_ns,fixed_median_ns,fixed_max_ns,after_iterations,after_min_ns,after_median_ns,after_max_ns
set_equal_reversed,16,eq,524288,36,37,41,262144,48,49,49,262144,36,37,39
set_equal_reversed,16,hash,65536,168,173,230,65536,203,207,212,65536,159,165,184
set_unequal_last,16,eq,1048576,17,18,21,262144,42,43,44,1048576,17,17,19
set_unequal_last,16,hash,65536,164,166,167,65536,210,212,222,65536,165,170,176
set_duplicates_eight_unique,16,eq,524288,24,24,29,262144,39,40,43,524288,24,25,28
set_duplicates_eight_unique,16,hash,65536,144,159,176,131072,147,165,170,65536,147,152,157
class_union_equal_reversed,16,eq,8192,1234,1250,1287,32768,590,594,607,8192,1204,1235,1373
class_union_equal_reversed,16,hash,65536,246,248,260,65536,243,247,248,65536,238,247,249
class_union_unequal_last,16,eq,16384,605,620,630,32768,587,649,866,32768,596,604,642
class_union_unequal_last,16,hash,65536,245,320,560,65536,244,276,335,65536,244,254,269
set_equal_reversed,64,eq,32768,378,397,513,32768,459,510,3533,32768,367,373,434
set_equal_reversed,64,hash,16384,654,661,722,16384,883,978,1304,16384,637,656,664
set_unequal_last,64,eq,65536,187,188,189,16384,572,741,4802,65536,187,192,200
set_unequal_last,64,hash,16384,652,660,671,16384,922,1027,1680,16384,656,660,672
set_duplicates_eight_unique,64,eq,131072,89,90,92,65536,215,233,245,131072,91,92,93
set_duplicates_eight_unique,64,hash,32768,537,541,546,16384,549,700,900,32768,536,545,609
class_union_equal_reversed,64,eq,1024,16598,16614,16942,1024,7783,7793,20318,1024,16190,16374,16562
class_union_equal_reversed,64,hash,16384,1020,1040,1575,1024,1147,1149,10379,16384,1011,1024,1054
class_union_unequal_last,64,eq,2048,9370,10244,21219,1024,9743,11774,23265,2048,8220,8520,9866
class_union_unequal_last,64,hash,2048,1036,1038,2554,8192,1311,1361,1459,16384,991,992,999
set_equal_reversed,256,eq,2048,5792,15518,30327,2048,8090,8427,10446,2048,5718,5740,5787
set_equal_reversed,256,hash,4096,2886,2975,9025,2048,3595,3945,4235,4096,2785,2802,4218
set_unequal_last,256,eq,4096,2996,4939,7966,2048,8076,9501,13285,4096,2885,2921,3852
set_unequal_last,256,hash,4096,2875,4063,11147,4096,3412,3619,3966,4096,2864,3305,6389
set_duplicates_eight_unique,256,eq,32768,378,394,629,16384,864,903,1060,32768,369,391,451
set_duplicates_eight_unique,256,hash,8192,2236,2846,3183,8192,2334,2446,2523,8192,2201,2351,2364
class_union_equal_reversed,256,eq,64,258283,281968,304171,128,121503,122841,149360,64,256473,259206,262524
class_union_equal_reversed,256,hash,4096,4088,4240,4710,4096,4180,4255,4419,4096,4185,4206,4282
class_union_unequal_last,256,eq,128,128771,129862,130965,128,121570,126148,133179,128,126705,130356,133338
class_union_unequal_last,256,hash,2048,4163,4270,5581,4096,4194,4233,4426,4096,4178,4203,4286
set_equal_reversed,1024,eq,128,94751,96701,98085,128,96371,99548,102314,128,96132,96853,98325
set_equal_reversed,1024,hash,1024,11968,12076,12146,1024,11692,11933,12322,1024,11845,11868,12083
set_unequal_last,1024,eq,256,48744,48987,50826,128,100538,101983,114471,256,47814,48418,49235
set_unequal_last,1024,hash,1024,11936,12112,13670,1024,11479,11933,11963,1024,11658,11828,12015
set_duplicates_eight_unique,1024,eq,8192,1622,1661,2075,4096,2554,2636,2689,8192,1467,1482,1489
set_duplicates_eight_unique,1024,hash,2048,8370,9340,52881,2048,7311,7520,8714,2048,7437,7504,7700
class_union_equal_reversed,1024,eq,2,4167750,12814896,74289562,8,1860932,1917067,2102270,4,4142781,4188625,4240541
class_union_equal_reversed,1024,hash,512,19322,21488,217622,512,18600,19063,19776,1024,18604,18765,18914
class_union_unequal_last,1024,eq,1,2039292,2046709,2140416,8,1876151,1882687,1947682,8,2026849,2050208,2120916
class_union_unequal_last,1024,hash,1024,19896,22196,24398,512,19194,19261,20288,1024,18615,18642,18764
nested_union_equal,0,eq,1048576,3,3,4,1048576,3,3,3,1048576,3,3,3
nested_union_equal,0,hash,1048576,12,12,19,1048576,11,12,12,1048576,11,11,11
complement_chain_equal,0,eq,1048576,3,4,5,1048576,3,3,3,1048576,3,3,3
complement_chain_equal,0,hash,1048576,12,12,33,1048576,11,11,11,1048576,11,11,15
nested_union_equal,4,eq,32768,519,550,599,262144,60,62,63,32768,478,519,522
nested_union_equal,4,hash,65536,164,165,215,65536,167,171,251,65536,161,163,186
complement_chain_equal,64,eq,262144,75,79,97,131072,83,92,152,131072,78,81,135
complement_chain_equal,64,hash,65536,234,239,255,65536,238,242,265,65536,238,244,295
nested_union_equal,8,eq,2048,7900,8371,9912,131072,114,120,250,2048,7237,8002,8330
nested_union_equal,8,hash,32768,327,333,350,32768,368,446,736,32768,329,336,348
complement_chain_equal,128,eq,65536,164,174,232,65536,166,171,187,65536,168,168,169
complement_chain_equal,128,hash,32768,467,475,632,32768,460,472,480,32768,460,477,478
nested_union_equal,12,eq,128,122846,125734,141443,65536,168,177,481,128,125579,127842,129772
nested_union_equal,12,hash,32768,491,509,525,32768,589,805,1197,32768,487,502,507
complement_chain_equal,192,eq,65536,245,248,253,65536,250,275,282,65536,290,292,293
complement_chain_equal,192,hash,16384,692,709,714,16384,730,778,805,16384,685,716,731
```

## Singleton comparison follow-up

Measured on 2026-12-02 on the same Apple M3 Max host (16 logical CPUs, 128 GiB,
macOS 27.0.1 build 26A434), with Rust 1.99.1 / LLVM 23.1.1 and the unchanged
seven-batch harness described above. This controlled build used manifest version
2.3.11 from merged revision `1a4352f`. The candidate changed only
`src/operand_set.rs`; its shared singleton-dispatch source is identified by the
candidate fingerprint below. A later manifest-only 2.3.12 version
preparation does not change that source file. The same benchmark file, manifest,
lockfile, compiler, flags, and host were used for every compared run.

SHA-256 fingerprints identify the exact inputs independently of branch names:

```text
8a9482a21b7203701e6a543c4b016b80ad0ccbf67bc5180c65ec2f40b0e5b46a  benches/structural_values.rs
b5e74700c9701f93e36786ecae53a7bc8fcafd44ee87baaf24aebeb5e9c70085  baseline src/operand_set.rs
4e4bf52484870d0ccf2faa737fa853ce7394f404fd052b50dbf75c4cb21aa442  candidate src/operand_set.rs
ebdc2b834a0e4b87bfe8a968dfd788ebaa85812368691e38c1d84d28df15700d  Cargo.lock
0b60855694b6b15fe4766d64f3fa691f85d6fd90cc4a7f8c5c7b9fec340ffe8c  Cargo.toml (controlled 2.3.11 manifest)
```

The retained comparison has 268 matching CSV rows per run, including all original
cases. Tables below show equality medians in nanoseconds from baseline, final
candidate, and restored-baseline runs. Fixture creation and hash-law assertions
remain outside timing. Hash rows measure only the left input, so a singleton-left
hash remains constant work even when the many-side width grows.

The deterministic regression is the primary evidence: comparing a singleton
containing the last member against 1,024 distinct occurrences required 1,025
payload comparisons, although the first differing occurrence proves inequality.
The shared singleton path rejects it in one comparison and allocates no witness
bitmap. It retains the `PartialEq`-only contract and checks every occurrence when
necessary, including equal duplicates and a late differing member. Empty-side
and nonreflexive-payload behavior remain covered by semantic tests.

| Case | Width/depth | Baseline before | Shared singleton path | Baseline after |
| --- | ---: | ---: | ---: | ---: |
| `singleton_distinct_ascending` | 1024 | 199 | 1 | 202 |
| `many_singleton_distinct_ascending` | 1024 | 2 | 1 | 2 |
| `singleton_distinct_descending` | 1024 | 197 | 1 | 198 |
| `many_singleton_distinct_descending` | 1024 | 2 | 1 | 2 |
| `singleton_last_difference` | 1024 | 992 | 296 | 1,014 |
| `many_singleton_last_difference` | 1024 | 833 | 295 | 832 |
| `singleton_equal_duplicates` | 1024 | 997 | 292 | 994 |
| `many_singleton_equal_duplicates` | 1024 | 830 | 296 | 838 |

For distinct ascending/reversed cases wider than one occurrence, the singleton
matches the far end and the first many-side occurrence differs. At width one the
sets are equal; at width zero the empty side differs from the singleton. The
last-difference cases put the mismatch after otherwise equal repeated members.
These distinctions are checked before each timing measurement.

Tiny and 64-bit boundary controls expose overhead beyond the target case:

| Case | Width/depth | Baseline before | Shared singleton path | Baseline after |
| --- | ---: | ---: | ---: | ---: |
| `small_set_equal_reversed` | 0 | 1 | 1 | 1 |
| `small_set_equal_reversed` | 1 | 3 | 1 | 3 |
| `small_set_equal_reversed` | 2 | 6 | 6 | 6 |
| `small_set_equal_reversed` | 4 | 9 | 11 | 9 |
| `small_set_equal_reversed` | 63 | 428 | 452 | 434 |
| `small_set_equal_reversed` | 64 | 443 | 474 | 441 |
| `small_set_equal_reversed` | 65 | 459 | 489 | 466 |

Original wide and recursive controls remain in the same measured executable:

| Case | Width/depth | Baseline before | Shared singleton path | Baseline after |
| --- | ---: | ---: | ---: | ---: |
| `set_equal_reversed` | 1024 | 95,777 | 100,176 | 95,910 |
| `set_duplicates_eight_unique` | 1024 | 2,726 | 2,979 | 2,721 |
| `class_union_equal_reversed` | 1024 | 1,855,052 | 1,896,390 | 1,872,062 |
| `class_union_unequal_last` | 1024 | 1,829,453 | 1,918,020 | 1,861,437 |
| `nested_union_equal` | 12 | 166 | 172 | 171 |
| `complement_chain_equal` | 192 | 238 | 244 | 242 |

This is a targeted improvement, not an all-case speedup. Four-member equality
measured 11 ns versus 9 ns in both surrounding baselines; the 63/64/65-member
controls also show modest overhead. Wide class-union equality was about 1–2%
slower than the surrounding baselines, and the unequal-last case about 3–5%
slower. Wide integer-set equality was about 4.5% slower, and duplicate-heavy
integer-set equality about 9.4% slower. The recursive controls vary within a few
nanoseconds. Distinct flat n-ary equality
still has its generic quadratic worst case; the singleton path does not replace
that algorithm or introduce `Hash`/`Ord` bounds.

The timer divides batch durations by iteration counts using integer division.
Reported 1 ns medians therefore have whole-nanosecond quantization and are not
precision measurements of a 1 ns operation. Do not turn the 199/1 table entries
into a precise wall-clock speedup claim. Comparison counts establish the removed
work independently of this resolution limit.

An initial candidate run overlapped other compilation and showed larger control
slowdowns; repeating without that compilation removed most of the complement
control difference. The final candidate above uses one shared singleton dispatch,
and heavy parent compilation was paused for its run and the final baseline.
Other host activity, scheduling and code layout remain uncontrolled; no CPU
affinity or cross-host statistics were used. These data justify the narrow
short-circuit behavior, not a production service latency guarantee or a CI timing
gate. Reproduce with `cargo bench --locked --bench structural_values`; CI keeps
the bounded semantic smoke path only.
