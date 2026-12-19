# OWL ecosystem navigation

These Rust crates provide shared foundations for OWL and RDF tools: ontology
models, syntax codecs, validation and reasoning engines.

Each repository owns its detailed designs, roadmap, limitations and executable
compliance evidence. Follow the links below for current capabilities; this map
does not maintain a second task list or release-status table.

| Capability | Authoritative documentation |
| --- | --- |
| OWL entities, expressions, axioms, ontology identity and structural changes | [owl-structural-model](README.md) and its [coverage and boundaries](COMPLETENESS.md) |
| RDF terms, literals, scoped blank nodes, triples, quads and dataset items | [rdf-structural-model](https://legra-ai.github.io/rdf-structural-model/) |
| IRI validation and resolution | [iri-rfc3987](https://legra-ai.github.io/iri-rfc3987/) |
| Namespaces, prefixes and CURIEs | [iri-namespace](https://legra-ai.github.io/iri-namespace/) |
| RDF lexical parsing | [rdf-winnow](https://legra-ai.github.io/rdf-winnow/) |
| Reusable XSD datatype values and lexical interpretation | [xsd-datatypes](https://legra-ai.github.io/xsd-datatypes/) |
| RDF reasoning semantics, rule catalogs, datatype recognition and shared fixtures | [rdf-reasoning](https://legra-ai.github.io/rdf-reasoning/) |
| Datalog program representation and validation contracts | [datalog-structural-model](https://legra-ai.github.io/datalog-structural-model/) |
| Ontology loading, import resolution and shared axiom storage | Contracts in [owl-structural-model](docs/ontology-registry.md); reference implementation in owl-ontology-pool |
| Results of the OWL and RDF crates on the approved W3C OWL 2 test cases, with test-case errata | [owl2-conformance](https://legra-ai.github.io/owl2-conformance/) |
| SHACL structural values | [shacl-structural-model](https://legra-ai.github.io/shacl-structural-model/) |
| Execution, storage boundaries and reasoning acceptance | [inference-engine](https://legra-ai.github.io/inference-engine/), its [architecture contract](https://github.com/legra-ai/inference-engine/blob/main/docs/adr/0001-datalog-kernel-storage-and-graph-scope.md) and [conformance guide](https://github.com/legra-ai/inference-engine/blob/main/docs/conformance.md) |

## Building ontology tools

Use the shared structural models for values and changes, and consult the
execution repository for supported reasoning operations. Structural
representability, syntax support, profile validation and semantic execution
are separate capabilities; each needs its own acceptance evidence.

A complete ontology toolkit also needs document loading and serialization,
OWL-to-RDF mapping, import resolution, ontology management, ontology-wide
validation, explanations and editor-facing operations. Import resolution and
ontology management are specified as traits in the structural model and
implemented elsewhere; the other services are not assigned to it. As those services gain an owning
repository and a design, link their authoritative documentation here. A future
editor should compose those APIs rather than introduce another ontology model.

Execution designs must support Tokio and on-demand access to persisted asserted
and inferred facts, including evicted data. Storage access, named graph scope,
resource limits and errors belong in explicit execution contracts; an ontology
need not fit in memory. Public tools and private consumers can share these
models and compliance tests while retaining their own storage and application
implementations.
