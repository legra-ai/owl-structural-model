# owl-structural-model

[![crates.io](https://img.shields.io/crates/v/owl-structural-model.svg)](https://crates.io/crates/owl-structural-model)
[![Documentation](https://docs.rs/owl-structural-model/badge.svg)](https://docs.rs/owl-structural-model)
[![CI](https://github.com/legra-ai/owl-structural-model/actions/workflows/ci.yml/badge.svg)](https://github.com/legra-ai/owl-structural-model/actions/workflows/ci.yml)
[![License](https://img.shields.io/crates/l/owl-structural-model.svg)](https://github.com/legra-ai/owl-structural-model#license)

Typed OWL 2 structural values for Rust.

For the related crates and the repositories that own each capability, see the [OWL ecosystem navigation map](ECOSYSTEM.md).

`owl-structural-model` is a small, dependency-light model for representing
the structural values of OWL 2: entities, class expressions, literals,
annotations, axioms, ontology identity, and structural patches. It is intended
for parsers, editors, validators, serializers, and storage adapters that need
typed OWL values without taking a dependency on an RDF store or a reasoner.

The model represents all 37 OWL 2 axiom families, all 18 class-expression forms,
all six data-range forms at any arity, individuals and recursively nested annotations.
Its target is the W3C OWL 2 structural grammar. Structural representation is
separate from concrete-syntax parsing, RDF mapping, datatype evaluation,
ontology-wide OWL 2 DL validation and reasoning. Those execution layers are not
implemented by this crate. See [coverage and boundaries](COMPLETENESS.md) and the
[OWL 2 specification coverage report](docs/specification-coverage.md).

## W3C specifications

- [OWL 2 Web Ontology Language Document Overview](https://www.w3.org/TR/owl-overview/)
- [OWL 2 Structural Specification and Functional-Style Syntax](https://www.w3.org/TR/owl2-syntax/)
- [OWL 2 Mapping to RDF Graphs](https://www.w3.org/TR/owl2-mapping-to-rdf/)

## What it provides

The crate keeps the structural layer explicit:

- `Entity` and `EntityKind` represent OWL declarations.
- `ClassExpression` and `ObjectPropertyExpression` represent nested OWL
  expressions.
- `OwlLiteral`, `Annotation`, and `AxiomAnnotations` preserve typed values.
- `DataRange` represents named datatypes, intersections, unions, complements,
  literal enumerations and facet restrictions. A datatype that an extended
  datatype map makes n-ary is a `NaryDatatype` carrying its `DataArity`.
  Constructors and deserialization check structural arity, including the OWL 2
  data-range arity rules: boolean operands share one arity,
  `DataSomeValuesFrom`/`DataAllValuesFrom` need a range of their property count,
  and cardinality restrictions and `DataPropertyRange` take a `UnaryDataRange`.
  Datatype value evaluation stays outside the model.
- `Axiom` represents every standard axiom family, including individual assertions,
  negative assertions, disjoint unions and annotation-property axioms.
- `Individual<B>` distinguishes named and caller-owned anonymous individuals.
- `ClassExpression<L, B>` covers Boolean expressions, individual enumerations,
  object/data restrictions and all cardinality restrictions.
- `Cardinality` preserves arbitrary-size nonnegative integer values without a
  machine-word limit. Omitted qualifiers become explicit `owl:Thing` or
  `rdfs:Literal` fillers; RDF literal lexical forms remain untouched.
- `AxiomKind`, `ClassExpressionKind` and `DataRangeKind` provide reusable typed
  visitor/diagnostic categories. Each exposes its complete `ALL` catalog and the
  functional-syntax production every category represents.
- `BuiltInEntity`, `ReservedAnnotationProperty`, `ConstrainingFacet` and
  `OwlDatatype` are closed, documented catalogs of the reserved OWL 2 vocabulary:
  the built-in entities, the reserved annotation properties, every normative
  constraining facet and every datatype of the OWL 2 datatype map. The
  `VocabularyTerm` trait converts each term to and from its IRI.
- Property axioms include all seven object-property characteristics, functional
  data properties, and object subproperty inclusions with either a single
  property expression or an ordered `ObjectPropertyChain`. Chains preserve
  repeated members and require at least two members, including on deserialization.
- Object and data property axioms include equivalence, disjointness, domains,
  ranges, and subproperty inclusions; object properties also support inverse
  relationships. Datatype definitions retain their structural `DataRange`.
- `KeyProperties` keeps object and data key properties separate and rejects a
  key with neither, including during deserialization. `Axiom::has_key` associates
  those properties with a class expression; it does not execute key reasoning.
- `OntologyId` represents anonymous, named, and versioned ontology identity.
- `OntologyPatch` represents a non-empty ordered sequence of changes to one ontology.
- `OntologyRegistry`, `OntologyPool`, `OntologyPin` and `OntologyLoader` define
  the asynchronous contracts for import resolution and shared, evictable
  ontology storage. Ontology annotations and axioms flow as streams with
  back-pressure; no contract requires an
  ontology in memory. `ImportGraphBuilder` condenses an imports closure, cycles
  included, into components in dependency order. Each pool defines its own
  content identity, derived from its loaders' fingerprints by a typed
  conversion, and declarations of imported ontologies are looked up
  asynchronously, from memory or from the implementation's own storage. The crate defines these contracts only; see
  [the registry design](docs/ontology-registry.md).

It does not parse files, perform I/O, access a graph store, run a reasoner,
or choose an application-specific profile. Its registry and pool traits
describe loading and storage without implementing them; implementations live
in `owl-ontology-pool` and in applications. A caller can stream a document as
individual axioms and retain only the bounded structural values it needs.

The structural layer is shared vocabulary for editors and reasoner adapters.
Its constructors enforce local shape invariants; ontology-wide OWL 2 DL
restrictions, profile membership, RDF mapping, and RDF closure execution are
separate responsibilities. An RDF reasoner need not convert every input triple
to a structural axiom before applying OWL-RL/RDF rules.

Property chains follow [OWL 2 object subproperty axioms](https://www.w3.org/TR/owl2-syntax/#Object_Subproperties).
All axioms expose `annotations()` and `with_annotations()` to inspect or replace
axiom annotations without changing the structural operands.

## Example

```rust
use iri_rfc3987::Iri;
use owl_structural_model::{Axiom, ClassExpression, Entity};

fn iri(value: &str) -> Iri<String> {
    Iri::parse(value).expect("example IRI is valid").into()
}

let customer = Entity::class(iri("https://example.org/Customer"));
let declaration: Axiom = Axiom::declaration(customer);
let subclass: Axiom = Axiom::sub_class_of(
    ClassExpression::named(iri("https://example.org/Customer")),
    ClassExpression::named(iri("https://example.org/Party")),
);

assert!(matches!(declaration, Axiom::Declaration { .. }));
assert!(matches!(subclass, Axiom::SubClassOf { .. }));
```

## Validation

Constructors reject invalid structural shapes immediately. For example,
equivalent classes require at least two operands. Structural errors use
`StructuralModelError`; shared RDF constructors return `rdf_structural_model::ModelError`.

## Serialization

All semantic types implement Serde serialization and deserialization directly,
without a JSON-specific representation. The integration suites exercise JSON
and Postcard, including every supported axiom and expression variant, ontology
identities, annotations and all patch operations. Nested literals retain their
exact lexical form and language metadata.

Deserialization enforces the same local checks as constructors: operand counts,
well-formed language tags, coherent literal datatype/facets, scoped non-empty
anonymous identities, valid ontology identity combinations, and non-empty patches.
This does not evaluate datatype lexical spaces or validate OWL profiles.
Arity-bearing enum fields use checked `OperandSet`/`OperandList` types, so direct
enum assembly cannot bypass their minimum occurrence counts. Unknown fields
in semantic objects and unknown enum variants fail during deserialization.
Caller-selected payload types enforce their own invariants.

Serde output mirrors the Rust types. It is not Turtle, RDF/XML or OWL
functional syntax (dedicated codec crates handle those), not a canonical byte
form for hashing or signing, and not a stable storage format. Postcard is used
only in tests. [What Serde support is, and what it is not](docs/serialization.md)
explains why.

## Shared RDF values and caller representations

`OwlLiteral` is a re-export of `rdf_structural_model::Literal`, and `BlankNodeId`
is the shared scoped anonymous identity. Literal lexical forms remain exact;
language-tag identity ignores ASCII case while serialization preserves spelling.
Anonymous identities include an application-assigned scope IRI; identical local
labels from different scopes are distinct. No global identifier allocation occurs.

`Annotation<L, B>`, `AnnotationValue<L, B>`, `AxiomAnnotations<L, B>`,
`Axiom<L, B>`, `OntologyPatch<L, B>` and `OntologyPatchOperation<L, B>` accept
caller-owned literal and anonymous representations. `ClassExpression<L, B>`, `Individual<B>`, `AnnotationSubject<B>` and
`DataRange<L>`/`FacetRestriction<L>` propagate the corresponding representation.
Defaults are the shared RDF literal and scoped blank node. Named OWL entities
and property IRIs remain validated `Iri<String>` values. Construction imposes
no serialization or cloning requirements on caller-supplied payloads; Serde and
other derived traits are conditional on their corresponding traits.

The shared literal default also represents RDF 1.2 directional language strings.
Representability does not imply OWL 2 profile membership or inference support.
Callers supplying custom values own their validation and semantic contracts;
serialized payloads retain their selected type without JSON intermediates.

Use `LanguageTag::try_new` before `OwlLiteral::language_tagged`, handle the result
of `OwlLiteral::typed`, and supply `BlankNodeId::try_new(scope, label)` for anonymous
individuals. Give generic constructors a result type when inputs do not determine
the literal and anonymous types, such as `let axiom: Axiom = Axiom::declaration(entity)`.

## Structural identity

Unordered OWL associations use `OperandSet`; equality and hashing ignore source
order and repeated equal members, including nested annotations, keys and data
ranges. `UnorderedPair` gives inverse-property axioms unordered identity with
exactly two source occurrences. Property chains, patch operations and the property
positions of n-ary data restrictions retain order and repetition.

Source occurrence order remains available for iteration and Serde. `MIN` checks
functional-syntax occurrence arity; source syntax may repeat a member. Serde is
not a canonical encoding. Equality relies on the caller's payload equality,
which must represent its intended structural identity. Hashing relies on the
corresponding `Hash` contract. This is structural equality, not entailment or
datatype value equality.

Generated tests check permutation/duplication equality and hash laws separately
from exact JSON/Postcard source-occurrence preservation. The
[structural value benchmarks](docs/benchmarks.md) measure width and nesting costs
with a reproducible, dependency-free harness; timings are observations, not
correctness thresholds or consumer resource limits.

`owl:Thing` and `owl:Nothing` each have one representation as named class IRIs.
Use `ClassExpression::thing()`/`nothing()` and `is_thing()`/`is_nothing()` for their
standard construction and classification. Inverses contain a named property IRI,
rather than recursively nesting inverse expressions.

## Comments

A comment is not part of an ontology, and no value of this crate holds one. The
codecs for the OWL syntaxes hand comments over beside their events, and share the
types for that: a `Comment` has its text and its position, and its `CommentPlace`
tells which event it belongs to, so that it can go along when a program changes
the order of the axioms. `Occurrences` counts what a reader has passed without an
event, such as comments that nobody asked for.

`Comment::indent` and `Comment::follows_empty_line` tell what white space was
before a comment. In a syntax without an end mark, a program can use them to
decide whether a comment belongs to what is above it or to what is below it.

A reader finds those places with a `CommentTrack`. It knows no syntax: the reader
tells it about white space, tokens, comments and events in the order of the
document. A writer takes the comments of an event with it, as `EventComments`.

## Formats supplied by the caller

A loader or a tool that reads ontology documents need not depend on a codec.
With the feature `format` it takes any `OntologyFormat`, and the application
decides which codecs, in which versions, stand behind it:

- `reads` says which syntaxes a format reads. A tuple of two to eight formats is
  a format.
- `open` gives the header, then the axioms as a stream with back-pressure.
  `OpenedDocument::from_reader` makes that from a codec with an async function
  for the next event, and `from_events` from a codec with a stream of events.
- `DocumentBytes` is where the bytes come from. The format may open them twice if
  `passes` says so; `ReadOnce` is for a source such as standard input.
- `TripleFormat` is for an RDF codec: it gives triples, and a mapping to OWL makes
  an `OntologyFormat` of it.
- `PassedOver` says what a format did not read, such as statements in named
  graphs. Every reader of triples has to answer it. Part of it can be known only
  after the last item: `OntologyFormat::passed_over` gives that, and
  `PassedOver::and` adds it to what `open` told.
- `FormatError` says what went wrong and in which line; `cause` gives the codec's
  own error.

The trait opens no files. `tests/ontology_format/formats.rs` has two small
formats.

## Scope and memory

The crate models individual structural values and explicit, caller-owned
patches. It does not promise that an entire ontology fits in memory. A parser
or application handling an unbounded source should stream axioms and apply
its own explicit limits or persistence strategy.

## Related crates

- [`rdf-structural-model`](https://crates.io/crates/rdf-structural-model) —
  shared RDF literals, scoped blank nodes, triples/quads and borrowed values.
- [`iri-rfc3987`](https://crates.io/crates/iri-rfc3987) — typed IRI parsing,
  validation, and resolution.
- [`iri-namespace`](https://crates.io/crates/iri-namespace) — validated RDF
  namespaces, prefixes, and CURIEs.
- [`rdf-winnow`](https://crates.io/crates/rdf-winnow) — reusable RDF lexical
  parsers built on `winnow`.
- [`shacl-structural-model`](https://crates.io/crates/shacl-structural-model)
  — typed structural values for SHACL shapes.
- [`sparql-results`](https://crates.io/crates/sparql-results) — async streaming
  SPARQL Results XML and JSON serialization.

## License

Licensed under either of:

- Apache License, Version 2.0
- MIT License

at your option.
