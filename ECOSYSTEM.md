# OWL ecosystem navigation

The goal is a Rust alternative to the Java OWLAPI ecosystem, with shared
foundations for ontology tools and reasoning engines. Eventually these APIs
should also support an alternative to Protégé. This is a direction, not a claim
that an OWLAPI-compatible API or ontology editor is already available.

Each repository owns its detailed designs, roadmap, limitations and executable
compliance evidence. Follow the links below for current capabilities; this map
does not maintain a second task list or release-status table.

| Capability | Authoritative documentation |
| --- | --- |
| OWL entities, expressions, axioms, ontology identity and structural changes | [owl-structural-model](README.md) and its [coverage and boundaries](COMPLETENESS.md) |
| RDF terms, literals, scoped blank nodes, triples, quads and dataset items | [rdf-structural-model](https://github.com/legra-ai/rdf-structural-model#readme) |
| IRI validation and resolution | [iri-rfc3987](https://github.com/legra-ai/iri-rfc3987#readme) |
| Namespaces, prefixes and CURIEs | [iri-namespace](https://github.com/legra-ai/iri-namespace#readme) |
| RDF lexical parsing | [rdf-winnow](https://github.com/legra-ai/rdf-winnow#readme) |
| Reusable XSD datatype values and lexical interpretation | [xsd-datatypes](https://github.com/legra-ai/xsd-datatypes#readme) |
| RDF reasoning semantics, rule catalogs, datatype recognition and shared fixtures | [rdf-reasoning](https://github.com/legra-ai/rdf-reasoning#readme) |
| Datalog program representation and validation contracts | [datalog-structural-model](https://github.com/legra-ai/datalog-structural-model#readme) |
| SHACL structural values | [shacl-structural-model](https://github.com/legra-ai/shacl-structural-model#readme) |
| Execution, storage boundaries and reasoning acceptance | [inference-engine](https://github.com/legra-ai/inference-engine#readme), its [architecture contract](https://github.com/legra-ai/inference-engine/blob/main/docs/adr/0001-datalog-kernel-storage-and-graph-scope.md) and [conformance guide](https://github.com/legra-ai/inference-engine/blob/main/docs/conformance.md) |

## Building ontology tools

Use the shared structural models for values and changes, and consult the
execution repository for supported reasoning operations. Structural
representability, syntax support, profile validation and semantic execution
are separate capabilities; each needs its own acceptance evidence.

The broader OWLAPI replacement also needs document loading and serialization,
OWL-to-RDF mapping, import resolution, ontology management, ontology-wide
validation, explanations and editor-facing operations. This map does not assign
unimplemented services to the structural model. As those services gain an owning
repository and a design, link their authoritative documentation here. A future
editor should compose those APIs rather than introduce another ontology model.

Execution designs must support Tokio and on-demand access to persisted asserted
and inferred facts, including evicted data. Storage access, named graph scope,
resource limits and errors belong in explicit execution contracts; an ontology
need not fit in memory. Public tools and private consumers can share these
models and compliance tests while retaining their own storage and application
implementations.
