# OWL 2 specification coverage

This report inventories the W3C OWL 2 structural specification feature by
feature and states whether this crate represents it. It is a breadth
inventory of the model, not a parser, profile checker or reasoner
conformance score. The OWLAPI capability inventory in
[COMPLETENESS.md](../COMPLETENESS.md) is a separate document.

Baselines:

- [OWL 2 Structural Specification and Functional-Style Syntax (Second Edition)](https://www.w3.org/TR/2012/REC-owl2-syntax-20121211/), W3C Recommendation, 11 December 2012.
- [OWL 2 Profiles (Second Edition)](https://www.w3.org/TR/2012/REC-owl2-profiles-20121211/), counted as boundary rows.

Section numbers refer to the Structural Specification unless prefixed.

## Status values

| Status | Meaning |
| --- | --- |
| Represented | A typed value (type, variant or field) holds the feature, with constructor and Serde checks where the model owns them. |
| Boundary | Semantics or ontology-wide checks. The model holds the inputs; a loader, profile checker, datatype evaluator or reasoner decides. |
| Not represented | No model type holds the feature. Each such row is a gap. |

Evidence names a Rust type or variant and the integration test that
exercises it. `scripts/test_specification_coverage.py` recomputes the summary
from the tables, checks that every cited identifier and test file exists, and
fails on drift. The grammar counts (37 axiom families, 18 class-expression
forms, 6 data-range forms) are separately checked against a vendored
transcription of section 13 by `tests/grammar_census.rs`.

<!-- specification-coverage:start -->
## Summary

| Area | Represented | Boundary | Not represented | Total | Represented share |
| --- | ---: | ---: | ---: | ---: | ---: |
| OWL 2 basics, entities and literals | 13 | 2 | 0 | 15 | 86.7% |
| Property expressions | 4 | 0 | 0 | 4 | 100.0% |
| Data ranges | 8 | 0 | 0 | 8 | 100.0% |
| Class expressions | 18 | 0 | 0 | 18 | 100.0% |
| Axioms | 37 | 0 | 0 | 37 | 100.0% |
| Annotations | 5 | 0 | 0 | 5 | 100.0% |
| Ontologies and imports | 3 | 3 | 0 | 6 | 50.0% |
| Datatype map | 9 | 2 | 0 | 11 | 81.8% |
| Global restrictions | 1 | 2 | 0 | 3 | 33.3% |
| Profiles | 0 | 4 | 0 | 4 | 0.0% |
| All areas | 98 | 13 | 0 | 111 | 88.3% |
<!-- specification-coverage:end -->

Rows are unweighted.

## Gaps

The structural model represents every construct of the Structural
Specification. The open work sits in the boundary rows: profile checking, the
OWL 2 DL global restrictions, datatype evaluation and the RDF mapping, which is
outside this report.

## OWL 2 basics, entities and literals

| Feature | Section | Status | Evidence | Note |
| --- | --- | --- | --- | --- |
| IRIs and abbreviated IRIs | 2.4 | Represented | `Entity`, `tests/checked_iri_cohort.rs` | Prefix expansion belongs to syntax readers. |
| Nonnegative integers | 2.3 | Represented | `Cardinality`, `tests/cardinality_ownership.rs` | Arbitrary length, normalized. |
| Structural equivalence of sets, multisets and lists | 2.1 | Represented | `OperandSet`, `tests/structural_identity.rs`, `tests/structural_identity_properties.rs` |  |
| Classes | 5.1 | Represented | `EntityKind::Class`, `tests/serde_round_trips.rs` |  |
| Datatypes | 5.2 | Represented | `EntityKind::Datatype` |  |
| Object properties | 5.3 | Represented | `EntityKind::ObjectProperty` |  |
| Data properties | 5.4 | Represented | `EntityKind::DataProperty` |  |
| Annotation properties | 5.5 | Represented | `EntityKind::AnnotationProperty` |  |
| Named individuals | 5.6.1 | Represented | `Individual::Named`, `EntityKind::NamedIndividual` |  |
| Anonymous individuals | 5.6.2 | Represented | `Individual::Anonymous`, `BlankNodeId`, `tests/shared_rdf.rs` | Scope is caller-selected. |
| Literals | 5.7 | Represented | `OwlLiteral`, `tests/shared_rdf.rs` | Lexical form kept exactly; no value mapping. |
| Built-in entities: `owl:Thing`, `owl:Nothing`, top/bottom object and data properties, `rdfs:Literal` | 5.1–5.4 | Represented | `BuiltInEntity`, `tests/vocabulary.rs` |  |
| Reserved annotation properties | 5.5 | Represented | `ReservedAnnotationProperty`, `tests/vocabulary.rs` | Nine IRIs. |
| Declaration consistency and typing constraints | 5.8.1 | Boundary | `DeclarationContext` | Ontology-wide; uses the imports closure. Checked by [owl-profile-validator](https://github.com/legra-ai/owl-profile-validator): `DeclarationDisjointness`, `EntityDeclarationCoverage`, `AnnotationPropertyDeclarationCoverage`, `ReservedDeclarations`. |
| Metamodeling (punning) restrictions | 5.9 | Boundary | `Entity` | Ontology-wide check. The OWL 2 DL limits on punning are the §5.8.1 typing constraints, checked by [owl-profile-validator](https://github.com/legra-ai/owl-profile-validator) `DeclarationDisjointness`. |

## Property expressions

| Feature | Section | Status | Evidence | Note |
| --- | --- | --- | --- | --- |
| Object property expressions: named | 6.1 | Represented | `ObjectPropertyExpression::Named`, `tests/property_axioms.rs` |  |
| Inverse object properties `ObjectInverseOf` | 6.1.1 | Represented | `ObjectPropertyExpression::InverseOf`, `tests/complete_expressions.rs` | Inverse of a named property only, as the grammar requires. |
| Data property expressions | 6.2 | Represented | `EntityKind::DataProperty`, `tests/property_axioms.rs` |  |
| Object property chains in `SubObjectPropertyOf` | 9.2.1 | Represented | `ObjectPropertyChain`, `SubObjectPropertyExpression`, `tests/property_axioms.rs` | Order significant. |

## Data ranges

| Feature | Section | Status | Evidence | Note |
| --- | --- | --- | --- | --- |
| `Datatype` | 5.2 | Represented | `DataRangeKind::Datatype`, `tests/data_ranges.rs` |  |
| `DataIntersectionOf` | 7.1 | Represented | `DataRangeKind::DataIntersectionOf`, `tests/data_ranges.rs` |  |
| `DataUnionOf` | 7.2 | Represented | `DataRangeKind::DataUnionOf`, `tests/data_ranges.rs` |  |
| `DataComplementOf` | 7.3 | Represented | `DataRangeKind::DataComplementOf`, `tests/data_ranges.rs` |  |
| `DataOneOf` | 7.4 | Represented | `DataRangeKind::DataOneOf`, `tests/data_ranges.rs` |  |
| `DatatypeRestriction` | 7.5 | Represented | `DataRangeKind::DatatypeRestriction`, `tests/data_ranges.rs` |  |
| Facet/value pairs | 7.5 | Represented | `FacetRestriction`, `ConstrainingFacet`, `tests/data_ranges.rs` |  |
| Data ranges of arity greater than one | 7, 8.4 | Represented | `DataArity`, `DataRange::NaryDatatype`, `UnaryDataRange`, `tests/data_range_arity.rs` | An n-ary datatype carries its arity, because only an extended datatype map supplies one. Boolean operands share one arity; `DataSomeValuesFrom`/`DataAllValuesFrom` need a range of their property count; cardinalities and `DataPropertyRange` take `UnaryDataRange`. Checked on construction and decoding. |

## Class expressions

| Feature | Section | Status | Evidence | Note |
| --- | --- | --- | --- | --- |
| `Class` | 5.1 | Represented | `ClassExpression::Named`, `ClassExpressionKind::Named`, `tests/complete_expressions.rs` |  |
| `ObjectIntersectionOf` | 8.1.1 | Represented | `ClassExpression::ObjectIntersectionOf`, `ClassExpressionKind::ObjectIntersectionOf`, `tests/complete_expressions.rs` |  |
| `ObjectUnionOf` | 8.1.2 | Represented | `ClassExpression::ObjectUnionOf`, `ClassExpressionKind::ObjectUnionOf`, `tests/complete_expressions.rs` |  |
| `ObjectComplementOf` | 8.1.3 | Represented | `ClassExpression::ObjectComplementOf`, `ClassExpressionKind::ObjectComplementOf`, `tests/complete_expressions.rs` |  |
| `ObjectOneOf` | 8.1.4 | Represented | `ClassExpression::ObjectOneOf`, `ClassExpressionKind::ObjectOneOf`, `tests/complete_expressions.rs` |  |
| `ObjectSomeValuesFrom` | 8.2.1 | Represented | `ClassExpression::ObjectSomeValuesFrom`, `ClassExpressionKind::ObjectSomeValuesFrom`, `tests/complete_expressions.rs` |  |
| `ObjectAllValuesFrom` | 8.2.2 | Represented | `ClassExpression::ObjectAllValuesFrom`, `ClassExpressionKind::ObjectAllValuesFrom`, `tests/complete_expressions.rs` |  |
| `ObjectHasValue` | 8.2.3 | Represented | `ClassExpression::ObjectHasValue`, `ClassExpressionKind::ObjectHasValue`, `tests/complete_expressions.rs` |  |
| `ObjectHasSelf` | 8.2.4 | Represented | `ClassExpression::ObjectHasSelf`, `ClassExpressionKind::ObjectHasSelf`, `tests/complete_expressions.rs` |  |
| `ObjectMinCardinality` | 8.3.1 | Represented | `ClassExpression::ObjectMinCardinality`, `ClassExpressionKind::ObjectMinCardinality`, `tests/complete_expressions.rs` | Omitted qualifier constructs `owl:Thing`/`rdfs:Literal` filler. |
| `ObjectMaxCardinality` | 8.3.2 | Represented | `ClassExpression::ObjectMaxCardinality`, `ClassExpressionKind::ObjectMaxCardinality`, `tests/complete_expressions.rs` | Omitted qualifier constructs `owl:Thing`/`rdfs:Literal` filler. |
| `ObjectExactCardinality` | 8.3.3 | Represented | `ClassExpression::ObjectExactCardinality`, `ClassExpressionKind::ObjectExactCardinality`, `tests/complete_expressions.rs` | Omitted qualifier constructs `owl:Thing`/`rdfs:Literal` filler. |
| `DataSomeValuesFrom` | 8.4.1 | Represented | `ClassExpression::DataSomeValuesFrom`, `ClassExpressionKind::DataSomeValuesFrom`, `tests/complete_expressions.rs` | Ordered n-ary property positions kept. |
| `DataAllValuesFrom` | 8.4.2 | Represented | `ClassExpression::DataAllValuesFrom`, `ClassExpressionKind::DataAllValuesFrom`, `tests/complete_expressions.rs` | Ordered n-ary property positions kept. |
| `DataHasValue` | 8.4.3 | Represented | `ClassExpression::DataHasValue`, `ClassExpressionKind::DataHasValue`, `tests/complete_expressions.rs` |  |
| `DataMinCardinality` | 8.5.1 | Represented | `ClassExpression::DataMinCardinality`, `ClassExpressionKind::DataMinCardinality`, `tests/complete_expressions.rs` | Omitted qualifier constructs `owl:Thing`/`rdfs:Literal` filler. |
| `DataMaxCardinality` | 8.5.2 | Represented | `ClassExpression::DataMaxCardinality`, `ClassExpressionKind::DataMaxCardinality`, `tests/complete_expressions.rs` | Omitted qualifier constructs `owl:Thing`/`rdfs:Literal` filler. |
| `DataExactCardinality` | 8.5.3 | Represented | `ClassExpression::DataExactCardinality`, `ClassExpressionKind::DataExactCardinality`, `tests/complete_expressions.rs` | Omitted qualifier constructs `owl:Thing`/`rdfs:Literal` filler. |

## Axioms

| Feature | Section | Status | Evidence | Note |
| --- | --- | --- | --- | --- |
| `Declaration` | 5.8 | Represented | `AxiomKind::Declaration`, `tests/complete_grammar.rs`, `tests/grammar_census.rs` |  |
| `SubClassOf` | 9.1.1 | Represented | `AxiomKind::SubClassOf`, `tests/complete_grammar.rs`, `tests/grammar_census.rs` |  |
| `EquivalentClasses` | 9.1.2 | Represented | `AxiomKind::EquivalentClasses`, `tests/complete_grammar.rs`, `tests/grammar_census.rs` |  |
| `DisjointClasses` | 9.1.3 | Represented | `AxiomKind::DisjointClasses`, `tests/complete_grammar.rs`, `tests/grammar_census.rs` |  |
| `DisjointUnion` | 9.1.4 | Represented | `AxiomKind::DisjointUnion`, `tests/complete_grammar.rs`, `tests/grammar_census.rs` |  |
| `SubObjectPropertyOf` | 9.2.1 | Represented | `AxiomKind::SubObjectPropertyOf`, `tests/complete_grammar.rs`, `tests/grammar_census.rs` | Ordered property chains: `ObjectPropertyChain`. |
| `EquivalentObjectProperties` | 9.2.2 | Represented | `AxiomKind::EquivalentObjectProperties`, `tests/complete_grammar.rs`, `tests/grammar_census.rs` |  |
| `DisjointObjectProperties` | 9.2.3 | Represented | `AxiomKind::DisjointObjectProperties`, `tests/complete_grammar.rs`, `tests/grammar_census.rs` |  |
| `InverseObjectProperties` | 9.2.4 | Represented | `AxiomKind::InverseObjectProperties`, `tests/complete_grammar.rs`, `tests/grammar_census.rs` |  |
| `ObjectPropertyDomain` | 9.2.5 | Represented | `AxiomKind::ObjectPropertyDomain`, `tests/complete_grammar.rs`, `tests/grammar_census.rs` |  |
| `ObjectPropertyRange` | 9.2.6 | Represented | `AxiomKind::ObjectPropertyRange`, `tests/complete_grammar.rs`, `tests/grammar_census.rs` |  |
| `FunctionalObjectProperty` | 9.2.7 | Represented | `AxiomKind::FunctionalObjectProperty`, `tests/complete_grammar.rs`, `tests/grammar_census.rs` |  |
| `InverseFunctionalObjectProperty` | 9.2.8 | Represented | `AxiomKind::InverseFunctionalObjectProperty`, `tests/complete_grammar.rs`, `tests/grammar_census.rs` |  |
| `ReflexiveObjectProperty` | 9.2.9 | Represented | `AxiomKind::ReflexiveObjectProperty`, `tests/complete_grammar.rs`, `tests/grammar_census.rs` |  |
| `IrreflexiveObjectProperty` | 9.2.10 | Represented | `AxiomKind::IrreflexiveObjectProperty`, `tests/complete_grammar.rs`, `tests/grammar_census.rs` |  |
| `SymmetricObjectProperty` | 9.2.11 | Represented | `AxiomKind::SymmetricObjectProperty`, `tests/complete_grammar.rs`, `tests/grammar_census.rs` |  |
| `AsymmetricObjectProperty` | 9.2.12 | Represented | `AxiomKind::AsymmetricObjectProperty`, `tests/complete_grammar.rs`, `tests/grammar_census.rs` |  |
| `TransitiveObjectProperty` | 9.2.13 | Represented | `AxiomKind::TransitiveObjectProperty`, `tests/complete_grammar.rs`, `tests/grammar_census.rs` |  |
| `SubDataPropertyOf` | 9.3.1 | Represented | `AxiomKind::SubDataPropertyOf`, `tests/complete_grammar.rs`, `tests/grammar_census.rs` |  |
| `EquivalentDataProperties` | 9.3.2 | Represented | `AxiomKind::EquivalentDataProperties`, `tests/complete_grammar.rs`, `tests/grammar_census.rs` |  |
| `DisjointDataProperties` | 9.3.3 | Represented | `AxiomKind::DisjointDataProperties`, `tests/complete_grammar.rs`, `tests/grammar_census.rs` |  |
| `DataPropertyDomain` | 9.3.4 | Represented | `AxiomKind::DataPropertyDomain`, `tests/complete_grammar.rs`, `tests/grammar_census.rs` |  |
| `DataPropertyRange` | 9.3.5 | Represented | `AxiomKind::DataPropertyRange`, `tests/complete_grammar.rs`, `tests/grammar_census.rs` |  |
| `FunctionalDataProperty` | 9.3.6 | Represented | `AxiomKind::FunctionalDataProperty`, `tests/complete_grammar.rs`, `tests/grammar_census.rs` |  |
| `DatatypeDefinition` | 9.4 | Represented | `AxiomKind::DatatypeDefinition`, `tests/complete_grammar.rs`, `tests/grammar_census.rs` | Definition dependencies are an ontology-wide check. |
| `HasKey` | 9.5 | Represented | `AxiomKind::HasKey`, `tests/complete_grammar.rs`, `tests/grammar_census.rs` | `KeyProperties`. |
| `SameIndividual` | 9.6.1 | Represented | `AxiomKind::SameIndividual`, `tests/complete_grammar.rs`, `tests/grammar_census.rs` |  |
| `DifferentIndividuals` | 9.6.2 | Represented | `AxiomKind::DifferentIndividuals`, `tests/complete_grammar.rs`, `tests/grammar_census.rs` |  |
| `ClassAssertion` | 9.6.3 | Represented | `AxiomKind::ClassAssertion`, `tests/complete_grammar.rs`, `tests/grammar_census.rs` |  |
| `ObjectPropertyAssertion` | 9.6.4 | Represented | `AxiomKind::ObjectPropertyAssertion`, `tests/complete_grammar.rs`, `tests/grammar_census.rs` |  |
| `NegativeObjectPropertyAssertion` | 9.6.5 | Represented | `AxiomKind::NegativeObjectPropertyAssertion`, `tests/complete_grammar.rs`, `tests/grammar_census.rs` |  |
| `DataPropertyAssertion` | 9.6.6 | Represented | `AxiomKind::DataPropertyAssertion`, `tests/complete_grammar.rs`, `tests/grammar_census.rs` |  |
| `NegativeDataPropertyAssertion` | 9.6.7 | Represented | `AxiomKind::NegativeDataPropertyAssertion`, `tests/complete_grammar.rs`, `tests/grammar_census.rs` |  |
| `AnnotationAssertion` | 10.2.1 | Represented | `AxiomKind::AnnotationAssertion`, `tests/complete_grammar.rs`, `tests/grammar_census.rs` |  |
| `SubAnnotationPropertyOf` | 10.2.2 | Represented | `AxiomKind::SubAnnotationPropertyOf`, `tests/complete_grammar.rs`, `tests/grammar_census.rs` |  |
| `AnnotationPropertyDomain` | 10.2.3 | Represented | `AxiomKind::AnnotationPropertyDomain`, `tests/complete_grammar.rs`, `tests/grammar_census.rs` |  |
| `AnnotationPropertyRange` | 10.2.4 | Represented | `AxiomKind::AnnotationPropertyRange`, `tests/complete_grammar.rs`, `tests/grammar_census.rs` |  |

## Annotations

| Feature | Section | Status | Evidence | Note |
| --- | --- | --- | --- | --- |
| Annotations with IRI, anonymous-individual and literal values | 10.1 | Represented | `Annotation`, `AnnotationValue`, `tests/complete_grammar.rs` |  |
| Annotations of annotations | 10.1 | Represented | `Annotation`, `tests/structural_identity.rs` | Recursive. |
| Axiom annotations | 10.1 | Represented | `AxiomAnnotations`, `tests/complete_grammar.rs` |  |
| Annotation subjects: IRI or anonymous individual | 10.2.1 | Represented | `AnnotationSubject` |  |
| Ontology annotations | 3.5 | Represented | `OntologyPatchOperation::AddAnnotation`, `tests/serde_round_trips.rs` |  |

## Ontologies and imports

| Feature | Section | Status | Evidence | Note |
| --- | --- | --- | --- | --- |
| Ontology IRI and version IRI | 3.1, 3.3 | Represented | `OntologyId`, `tests/serde_round_trips.rs` | Anonymous, named and versioned. |
| Ontology structure: imports, annotations and axioms | 3 | Represented | `OntologyPatch`, `OntologyPatchOperation` | Streamed as ordered patch operations; no in-memory ontology container by design. |
| Imports `owl:imports` | 3.4 | Represented | `OntologyPatchOperation::AddImport`, `tests/serde_round_trips.rs` |  |
| Imports closure and cycles | 3.4 | Boundary | `OntologyRegistry`, `ImportGraph`, `tests/import_graph.rs` | Contracts only; resolution implemented by `owl-ontology-pool`. |
| Ontology documents and locating them by IRI | 3.2 | Boundary | `OntologyLoader` | I/O. |
| Canonical parsing of ontology documents | 3.6 | Boundary | `OntologyLoader` | Syntax readers. |

## Datatype map

| Feature | Section | Status | Evidence | Note |
| --- | --- | --- | --- | --- |
| Real numbers, decimals and integers: `owl:real`, `owl:rational`, `xsd:decimal`, `xsd:integer` and its 12 derived types | 4.1 | Represented | `OwlDatatype::Real`, `OwlDatatype::Decimal`, `OwlDatatype::UnsignedByte`, `tests/vocabulary.rs` |  |
| Floating-point numbers: `xsd:double`, `xsd:float` | 4.2 | Represented | `OwlDatatype::Double`, `OwlDatatype::Float` |  |
| Strings: `rdf:PlainLiteral`, `xsd:string` and derived types | 4.3 | Represented | `OwlDatatype::PlainLiteral`, `OwlDatatype::Nmtoken` |  |
| Boolean: `xsd:boolean` | 4.4 | Represented | `OwlDatatype::Boolean` |  |
| Binary data: `xsd:hexBinary`, `xsd:base64Binary` | 4.5 | Represented | `OwlDatatype::HexBinary`, `OwlDatatype::Base64Binary` |  |
| IRIs: `xsd:anyURI` | 4.6 | Represented | `OwlDatatype::AnyUri` |  |
| Time instants: `xsd:dateTime`, `xsd:dateTimeStamp` | 4.7 | Represented | `OwlDatatype::DateTime`, `OwlDatatype::DateTimeStamp` |  |
| XML literals: `rdf:XMLLiteral` | 4.8 | Represented | `OwlDatatype::XmlLiteral` |  |
| Constraining facets of the datatype map | 4 | Represented | `ConstrainingFacet`, `tests/vocabulary.rs` | Nine facets including `rdf:langRange`. |
| Lexical spaces, value spaces and facet evaluation | 4 | Boundary | `OwlDatatype` | Datatype evaluator. |
| Datatype-map extension with additional datatypes | 4 | Boundary | `DataRange` | Any IRI may name a datatype; its semantics belong to the evaluator. An n-ary datatype carries its arity in `DataRange::NaryDatatype`. |

## Global restrictions

| Feature | Section | Status | Evidence | Note |
| --- | --- | --- | --- | --- |
| Property hierarchy and simple object properties | 11.1 | Boundary | `SubObjectPropertyExpression` | Needs the axiom closure. Checked by [owl-profile-validator](https://github.com/legra-ai/owl-profile-validator): `SimpleObjectProperties`, `PropertyHierarchyRegularity`. |
| Restrictions on the axiom closure (regular chains, anonymous-individual placement, datatype-definition cycles) | 11.2 | Boundary | `Axiom` | Checked by [owl-profile-validator](https://github.com/legra-ai/owl-profile-validator): `DatatypeAdmission`, `DatatypeDefinitions`, `DatatypeDefinitionOrder`, `AnonymousOperands`, `AnonymousIndividualForest`, `AnonymousIndividualGraph`, `check_top_data_property_usage`. |
| Local operand arity | 8, 9 | Represented | `OperandSet`, `OperandList`, `tests/complete_arities.rs` | Minimum occurrence counts enforced on construction and decoding. |

## Profiles

| Feature | Section | Status | Evidence | Note |
| --- | --- | --- | --- | --- |
| OWL 2 EL membership | Profiles §2 | Boundary | `AxiomKind`, `ClassExpressionKind` | Profile checker: [owl-profile-validator](https://github.com/legra-ai/owl-profile-validator). |
| OWL 2 QL membership | Profiles §3 | Boundary | `AxiomKind`, `ClassExpressionKind` | Profile checker: [owl-profile-validator](https://github.com/legra-ai/owl-profile-validator). |
| OWL 2 RL membership | Profiles §4 | Boundary | `AxiomKind`, `ClassExpressionKind` | Profile checker: [owl-profile-validator](https://github.com/legra-ai/owl-profile-validator). |
| OWL 2 DL / OWL 2 Full distinction and reasoning | Overview §2 | Boundary | `Axiom` | Reasoner. |
