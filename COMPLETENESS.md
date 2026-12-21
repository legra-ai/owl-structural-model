# OWL 2 structural coverage

The reference is the [OWL 2 Structural Specification, second edition](https://www.w3.org/TR/owl2-syntax/), particularly sections 2.1 and 13. The counts below describe representation and local construction/deserialization invariants. They do not certify an OWL parser, profile checker or reasoner.

| Structural area | Representation | Executable evidence |
|---|---|---|
| Entity categories | All six declaration categories | `serde_round_trips.rs` |
| Class expressions | All 18 grammar forms, including all object/data cardinalities | `complete_expressions.rs`, `grammar_census.rs` |
| Individuals | Named and scoped anonymous individuals; caller-selected anonymous identity | `complete_grammar.rs`, `shared_rdf.rs` |
| Object properties | Named and inverse-of-named expressions; ordered subproperty chains | `property_axioms.rs`, `complete_expressions.rs` |
| Data ranges | All 6 standard unary forms and facet/value pairs | `data_ranges.rs`, `grammar_census.rs` |
| Axiom families | All 37 standard families, including all seven assertion kinds and all four annotation-axiom kinds | `complete_grammar.rs`, `grammar_census.rs`, `golden.rs` |
| Annotations | Ontology/axiom annotation values and recursively annotated annotations | `complete_grammar.rs`, `structural_identity.rs` |
| Ontology identity and changes | Anonymous/named/versioned IDs; imports, annotations and axioms in ordered patches | `serde_round_trips.rs` |
| Ontology management contracts | `OntologyRegistry`, `OntologyPool`, `OntologyPin` and `OntologyLoader` traits; handle, document-item, import-graph and diagnostic values; deterministic import-graph condensation. Contracts only, no implementation | `import_graph.rs`, `registry_send.rs`, `registry_stored_graph.rs`, `registry_values.rs` |
| Cardinalities | Arbitrary-length nonnegative integers; checked normalization and reuse of already-normalized owned digit buffers | `complete_expressions.rs`, `cardinality_ownership.rs` |
| Local arity | Protected minimum occurrence counts for Boolean expressions, enumerations, n-ary axioms, facets and ordered property lists | `complete_arities.rs`, `serde_invariants.rs` |
| Structural identity | Unordered association equality/hash; generated permutation and duplicate-insertion laws; comparison-count budgets for singleton associations and unique recursive chains; ordered chains and assertion positions; exact literal identity | `structural_identity.rs`, `structural_identity_properties.rs`, `singleton_comparison_cost.rs`, `recursive_comparison_cost.rs`, `property_axioms.rs` |
| Generic and borrowed values | Literals/anonymous identities propagate through class expressions, ranges, annotations, assertions and patches | `shared_rdf.rs` |
| Reserved vocabulary | 7 built-in entities, 9 reserved annotation properties, 9 constraining facets and the 33 datatypes of the OWL 2 datatype map | `vocabulary.rs` |
| Serialization | JSON and non-self-describing Postcard; consistent named-struct Serde identities; checked nested input and rejected unknown semantic fields; generated exact source-occurrence round trips and independent sequence oracles; golden bytes per axiom family | All integration suites, especially `serde_struct_names.rs`, `serde_strictness.rs`, `serde_properties.rs` and `golden.rs` |

The class-expression inventory is `Class`, four Boolean/enumeration constructors, two object quantifiers, object value/self restrictions, three object cardinalities, two data quantifiers, a data value restriction and three data cardinalities. Built-in classes are named IRIs, not additional expression categories. `ClassExpressionKind`, `AxiomKind` and `DataRangeKind` expose the complete catalogs for consumers as `ALL`, each category naming its functional-syntax production.

The counts are checked, not asserted by hand. `grammar_census.rs` expands the `Axiom`, `ClassExpression` and `DataRange` productions of a vendored transcription of section 13 (`tests/fixtures/owl2-functional-grammar.txt`, W3C Recommendation of 11 December 2012) and requires each concrete production to match exactly one kind. It also requires the counts in this table to equal the `ALL` catalogs.

Arity is checked against source occurrences in the functional grammar. Repeated operands can occur in source syntax. Equality and hashing treat unordered associations as sets, while iteration and serialization retain source occurrences. These bytes are not canonical identities. Cardinalities are normalized integer values; literal lexical forms are not normalized. Omitting a cardinality qualifier constructs its explicit standard filler.

Each model value and patch is caller-budgeted. The crate does not collect an unbounded ontology or import closure. Consumers should stream axioms into their own storage and bound input size and nesting depth before materializing individual values.

## Responsibilities outside this model

- Parsing or rendering Functional-Style Syntax, OWL/XML, Manchester Syntax, RDF/XML, Turtle, TriG, N-Triples or N-Quads.
- Mapping RDF graphs to/from OWL structures, including blank-node matching and annotation reification. Representing RDF 1.2 directional literals does not make them OWL 2 DL literals or assign OWL semantics to triple terms.
- Evaluating datatype lexical/value/facet spaces, including custom datatype maps and n-ary datatype arity.
- Ontology-wide OWL 2 DL restrictions: declaration consistency, legal punning, datatype-definition dependencies, simple-property usage, property-chain regularity, anonymous-individual placement and other axiom-closure requirements.
- Complete EL/QL/RL membership checking, consistency, satisfiability, classification, realization, entailment and RDF closure execution.
- W3C end-to-end conformance certification and comparison against independent OWL implementations.
- Implementing ontology loading, import resolution and axiom storage. The model defines their traits; it performs no I/O and holds no runtime.

Consumers must implement those capabilities or report their absence explicitly. Successful model construction or Serde round trips are not evidence that those operations have run. SWRL and OWLAPI-specific application services are outside the OWL 2 structural grammar.

## Java OWLAPI capability inventory

This inventory uses a pinned Java OWLAPI revision as a feature reference. The
[OWL 2 specifications](https://www.w3.org/TR/owl2-overview/) govern conformance.

| Java capability | Rust evidence and remaining work |
| --- | --- |
| Typed ontology objects and changes. [OWLOntology](https://github.com/owlcs/owlapi/blob/dee53400f3da0fe009bd50af1285b28095fa5178/api/src/main/java/org/semanticweb/owlapi/model/OWLOntology.java) | The model provides typed axioms, ontology IDs and ordered patches. [Grammar and patch tests](tests/complete_grammar.rs) and [expression tests](tests/complete_expressions.rs) exercise representation. Applying changes to stored ontologies and publishing change events require a service layer. |
| Document loading, saving and imports closure. [OWLOntologyManager](https://github.com/owlcs/owlapi/blob/dee53400f3da0fe009bd50af1285b28095fa5178/api/src/main/java/org/semanticweb/owlapi/model/OWLOntologyManager.java) | This crate defines the [contracts](docs/ontology-registry.md). `OntologyLoader` locates and decodes documents, text or graphs already in a store, and names its own fingerprint and declaration lookup, so neither a content identity nor an ontology's declarations must fit a fixed in-memory shape. `OntologyRegistry` resolves imports (catalogs, pinned version IRIs, cycles) into an `ImportGraph`. `OntologyPool` shares and evicts each document's body (ontology annotations and axioms, as `DocumentItem`s in no promised order) by content. [Import-graph tests](tests/import_graph.rs) cover cycles, self-imports and deterministic order. `owl-ontology-pool` owns the reference implementation and the first acceptance case: resolve a versioned import through a caller-provided loader, handle a cycle and distinguish a missing import (`ImportNotFound`) from a successful load. Saving documents remains unassigned. |
| Translating axioms to RDF and reconstructing axioms from RDF. [RDFTranslator](https://github.com/owlcs/owlapi/blob/dee53400f3da0fe009bd50af1285b28095fa5178/parsers/src/main/java/org/semanticweb/owlapi/rdf/model/RDFTranslator.java), [RDFConsumer](https://github.com/owlcs/owlapi/blob/dee53400f3da0fe009bd50af1285b28095fa5178/parsers/src/main/java/org/semanticweb/owlapi/rdf/rdfxml/parser/RDFConsumer.java) | Shared OWL and RDF types provide the two representations. A mapping service needs W3C mapping fixtures in both directions. Start with a restriction and an annotated axiom, and compare RDF graphs up to blank-node isomorphism. |
| Profile checks and violation reports. [OWL2RLProfile](https://github.com/owlcs/owlapi/blob/dee53400f3da0fe009bd50af1285b28095fa5178/api/src/main/java/org/semanticweb/owlapi/profiles/OWL2RLProfile.java) | Local shape checks have [constructor and deserialization evidence](tests/serde_invariants.rs). A profile checker must inspect ontology-wide conditions across a selected imports closure and identify the violating axiom and rule. A structurally valid but profile-invalid ontology is the first acceptance case. |

See the [ecosystem map](ECOSYSTEM.md) for the reasoning and execution documentation.
