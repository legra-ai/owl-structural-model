# Ontology registry and ontology pool

This document is the design of the contracts in `src/registry/`. The owner
decided it on 2026-12-17 and approved its revision the same day, after
building the reference implementation (`owl-ontology-pool`) showed where the
first version was too narrow: fingerprints before decoding, typed pool
failures, a declaration context for the RDF syntaxes, JSON-LD, and a missing
root told apart from a missing import. A second revision (2026-12-18) made
ontology annotations readable: the body of a document is now a stream of
`DocumentItem`s (see "Ontology annotations"). A third revision (2026-12-21)
followed a second, independent implementation, built on a content-addressed
graph store to test whether the contracts fit before they settle. It worked,
and it showed six places where the contracts assumed the reference pool's
choices; "What the second implementation changed" lists them. A fourth
revision (2026-12-21) followed that implementation's move onto the generic
reference pool: a loader can now give a document's declarations again, so a
stub need not keep a reference into storage (see "DeclarationContext"). The traits and
value types live in this crate; implementations live elsewhere.

## In plain language

An ontology rarely stands alone. It *imports* other ontologies, which import
others, and a tool that checks or edits it usually needs the whole set: the
*imports closure*. Two questions arise for every tool:

1. **Which ontologies are in play?** Given "check this ontology", which
   documents does that mean, which versions, and where are their bytes? Imports
   can form loops (A imports B, B imports A).
2. **Where do their annotations and axioms live while we work?** Ontologies can be large. Ten
   editor tabs and three validation runs may all use the same big upper
   ontology. Loading it ten times wastes memory; keeping everything loaded
   forever does not fit on a constrained machine.

This design separates the two questions into two layers:

- An **`OntologyRegistry`** answers question 1. There is one per session,
  editor tab or validation run, and many may exist at the same time. It knows
  which ontologies and versions this session uses, how imports are resolved
  (catalogs, version IRIs), and the resulting import graph.
- An **`OntologyPool`** answers question 2. There is one per process, shared by
  all registries. It stores each ontology's body (its ontology annotations and
  axioms) at most once, identified by its content. When memory is needed, it can *evict* an ontology and
  keep only a small *stub*; the next reader reloads it on demand.

Nothing in either layer assumes an ontology is in memory. Every operation that
may touch a body is asynchronous, and the body is delivered as a stream that
the consumer pulls one item at a time: the ontology's own annotations and its
axioms, in whatever order the source gives them.

Nothing assumes that what is *known about* an ontology is in memory either. To
read some documents, a tool must know what the imported ontologies declare
("is `ex:hasPart` an object property?"). That question is asked one name at a
time and answered asynchronously, so an implementation may keep the answers in
memory for small ontologies or look them up in its own storage for large ones.

## What the second implementation changed

The reference implementation keeps ontologies as files and decodes them into
memory. The second one keeps each ontology as a graph in a store, at one
immutable commit, and reads it through lookups. Six things did not fit, and
each was fixed in the contract rather than worked around:

| What did not fit | Before | Now |
| --- | --- | --- |
| Declarations had to be an in-memory map on every stub, for the pool's lifetime | `DocumentSummary` held `DeclarationFacts`; `OntologyPool::declarations` was synchronous and saw handles only | The loader names its own `Declarations` type, an asynchronous lookup. The pool keeps it on the stub and builds the scope's context asynchronously, with the loader at hand. `DeclarationFacts` is one implementation |
| A storage identity had to be encoded as bytes inside `SourceFingerprint::Validator` | `fingerprint` returned `SourceFingerprint` only | The loader names its `Fingerprint` type; a pool's `ContentId` is `FromFingerprint` of it, checked by the compiler |
| No way to say "a graph already in a store" | Seven text syntaxes | `DocumentSyntax::StoredGraph` |
| A thrash error did not say how much memory the pool had | Reload count, window, load time | `ThrashReport`: those, plus budget, the ontology's size, resident memory and the likely cause |
| "Annotations before axioms" forced every RDF implementation to hold axioms back without bound | Ordered | Ontology annotations and axioms may interleave |
| Errors grew past Clippy's `result_large_err` limit with a composite identity | `ContentChanged` held two identities inline | Both boxed |

The reasons are given where each contract is described below. The pool
machinery itself (shared loads, eviction, budget, thrash detection) turned out
to be the same in both implementations, so `owl-ontology-pool` now offers it
generically over the content identity.

## Why two layers

| Concern | Registry (many per process) | Pool (one per process) |
| --- | --- | --- |
| Scope | One session's view | Every session's memory |
| Owns | Import resolution, version choice, import graph | Storage of ontology annotations and axioms, deduplication, eviction, reload |
| Identity | `OntologyId` (IRI + optional version IRI), `ImportIri` | `OntologyPool::ContentId` (pool-defined) |
| Varies by | Catalogs, editor state, pinned versions | Memory budget, storage backend |

Two sessions may resolve the same import IRI to *different* documents (one has
pinned an older version). They must still share memory when they happen to pick
the same bytes. Keying memory by content and resolution by session is what
makes both true at once.

The pool is passed explicitly to every registry that uses it. There is no
global pool, singleton, `OnceLock` or `lazy_static`.

## Where the code lives

| Piece | Repository |
| --- | --- |
| Traits, value types and the import-graph builder | `owl-structural-model` (this crate), behind no feature flag |
| Reference implementation: in-process pool, catalog-based registry, codec-backed loaders behind features | `owl-ontology-pool` |
| Second implementation, on a content-addressed graph store | the Legra repository |

The traits are the whole contract: a third party can write a registry, pool or
loader from this document and the rustdoc alone. The second implementation was
built alongside the reference pool, not after it, so the traits are proven
against a store-backed design before they stabilize. Its ontologies are graphs
at immutable commits, read through lookups, never files.

This crate stays dependency-light. The contracts add one dependency,
`futures-core` (for `Stream`). There is no async runtime, no I/O, no clock and
no hashing implementation in this crate. `std::time::Duration` appears only as
a value in an error.

## Value types

All identifiers are newtypes with construction on the type; none is a `String`.

| Type | Meaning |
| --- | --- |
| `ImportIri` | The IRI an `Import(...)` directive names: an ontology IRI or a version IRI. Also the locations that the document states for it, as in OWL/JSON: they are for messages, no part of this crate opens them, and they don't count in comparisons |
| `DocumentLocation` | Where a loader reads bytes (file, URL, catalog-mapped IRI, store reference). Machine-dependent; never part of an ordering |
| `DocumentSyntax` | Functional, OWL/XML, Manchester, RDF/XML, Turtle, N-Triples, JSON-LD, OWL/JSON, N3, RDFa, OBO, and `StoredGraph` for an RDF graph already held in a store, which has no concrete syntax (`#[non_exhaustive]`). `ALL` lists them; `is_rdf()`, `is_text()` and `decodes_under_declarations()` classify them |
| `DocumentSource` | A location plus its syntax: what a loader opens, and opens again after eviction |
| `OntologyHeader` | Declared `OntologyId` and direct imports; bounded by the number of imports. No ontology annotations |
| `DocumentItem` | One item of a document's body: `OntologyAnnotation(Box<Annotation>)` or `Axiom(Axiom)` |
| `OpenedDocument<S>` | A header plus the body stream `S` that follows it |
| `SourceFingerprint` | The stock fingerprint of a loader of byte documents: `Digest(ByteDigest)` or `Validator(SourceValidator)` (`#[non_exhaustive]`). A loader over a store names its own fingerprint type |
| `FromFingerprint<F>` | Implemented by a pool's content identity for each fingerprint type `F` it can be derived from. Every type is its own fingerprint |
| `PoolLoader<P>` | "A loader pool `P` can use": implemented automatically, never by hand. One bound instead of two `where` clauses |
| `ByteDigest`, `DigestAlgorithm` | A 256-bit digest of the exact bytes, and its hash function (BLAKE3, SHA-256) |
| `SourceValidator` | An opaque validator (ETag, modification time and size) in the loader's encoding; meaningful only at its location |
| `EntityKinds` | The set of entity kinds one IRI is declared as (punning allows several) |
| `DeclarationFacts` | The declarations of one ontology held in memory: each declared IRI with its `EntityKinds`. One `DeclarationContext`, not the required one |
| `DocumentSummary<D>` | A header plus the loader's declarations `D`, read without a declaration context |
| `ApproxBytes`, `MemoryBudget` | An approximate memory size, and how much of it a pool aims to keep resident |
| `ThrashReport`, `ThrashCause` | The evidence in a thrash error, and whether the budget or the visiting order is wrong |
| `DeclarationLookupError`, `PoolFailure` | Boxed errors of a declaration context and of a pool, for generic code that cannot name them |
| `OntologyHandle<C>` | The stub: `OntologyId`, the pool's content identity `C`, and the `DocumentSource` to reload from. Valid whether or not the body is resident |
| `Residency` | `Resident` or `Evicted`; a snapshot |
| `Admission<P>` | What `admit` returns: a pin and the document's header |
| `ImportComponent<C>` | A strongly connected component of the import graph; `is_cycle()` |
| `ImportGraph<C>` | Components in dependency order; `root_component()` is last |
| `Resolution<C>` | What `resolve` returns: the graph and its non-fatal diagnostics |
| `RegistryDiagnostic<C>`, `OntologyVariant<C>` | Non-fatal findings, such as `DivergentOntology` |
| `PassedOver` | What a format did not read of a document, as numbers and as a sentence |
| `LeftOut` | How many parts of one sort were left out, and why and where the first one was |
| `RegistryError<E, C>`, `ImportGraphError` | Typed failures |
| `NoDeclarations` | The empty declaration context |
| `RegistryResult<T, E, C>` | `Result<T, RegistryError<E, C>>` |

`OntologyId` is the existing type (ontology IRI plus optional version IRI).
Anonymous ontologies can be roots but never import targets, matching OWL 2;
`ImportGraphBuilder::add_import` rejects an anonymous target with
`ImportGraphError::AnonymousImport`.

### Errors and diagnostics

```rust
#[non_exhaustive]
pub enum RegistryError<E, C> {
    Source(E),                                   // the loader's own typed error
    Pool(PoolFailure),                           // the pool's own error, boxed
    RootNotFound { root: Box<ImportIri> },
    ImportNotFound { importer: Box<OntologyId>, import: Box<ImportIri> },
    ImportGraph(ImportGraphError),
    NotResolved { ontology: Box<OntologyId> },
    NotAdmitted { ontology: Box<OntologyId>, content: C },
    ContentChanged { source_doc: Box<DocumentSource>, expected: Box<C>, found: Box<C> },
    Thrashing { ontology: Box<OntologyId>, content: C, report: Box<ThrashReport> },
}

#[non_exhaustive]
pub enum RegistryDiagnostic<C> {
    DivergentOntology { ontology_iri: Iri<String>, variants: Vec<OntologyVariant<C>> },
    PassedOver { ontology: Box<OntologyHandle<C>>, passed_over: PassedOver },
}
```

The loader error stays generic, so loader failures remain typed end to end.
Nothing of a document is left out without a word. An ontology is in the default
graph of its document, so a format passes over statements in named graphs; a
reader of pages passes over scripts with JSON-LD. The format counts them in the
opened document and in the summary as `PassedOver`, the pool keeps that with the stub, every admission
carries it, and `ImportGraphBuilder::note_passed_over` makes the diagnostic. A
second session that finds the document in the pool hears of it as well.

Large fields are boxed so every `Result` stays small. A missing root
(`RootNotFound`) and a missing import (`ImportNotFound`) are distinct from
each other and from a successful load: a missing root is usually a wrong
argument, a missing import a gap in the catalog. `NotResolved` is a handle
that no resolution of this registry produced, so its declaration context is
unknown. `NotAdmitted` is a handle the *pool* does not know: a declaration
scope that silently left such an ontology out would decode the document
differently, so the pool refuses instead.

Results stay small whatever the content identity is. A composite identity (a
commit reference plus a graph reference is 68 bytes in the second
implementation) made `ContentChanged`, which held two of them inline, 144
bytes: past Clippy's 128-byte `result_large_err` limit in every function of
the implementer's code. Both are boxed now, and a test holds the error at or
under 128 bytes for such an identity.

**Pool failures are boxed, deliberately.** A pool's own operations, such as
`OntologyPin::release`, fail with the pool's own typed error (`OntologyPin::Error`).
A registry generic over its pool cannot name that type in `RegistryError<E, C>`
without a third type parameter on every result, alias and stream item in
every crate that uses the contracts. Three alternatives were weighed:

- a third generic parameter: strict, but it spreads to every signature for a
  path that is rare and always fatal;
- an `Into<RegistryError<..>>` bound on the pin's error: it cannot be written
  generically (it would have to name the loader error and the content
  identity), and a blanket `From` would collide with `From<ImportGraphError>`;
- a boxed variant: one variant, `RegistryError::Pool(PoolFailure)`, built
  with `RegistryError::pool(error)`.

The boxed variant was chosen. The pin itself still returns its own typed
error; only the generic registry boxes it. `PoolFailure::inner()` gives the
original back for `downcast_ref`, and `Error::source` chains to it.

`DivergentOntology` is reported when one closure contains more than one version
or content of the same ontology IRI. It is not fatal: the run continues, and
the caller decides whether to pin differently and resolve again. Registries
always pin a version for each import; the diagnostic makes visible what the
pins produced.

## Traits

### Every future is `Send`

All traits are `Send + Sync`, and every returned future is `Send`. The trait
declarations state this as `-> impl Future<Output = ..> + Send`. Implementors
can still write plain `async fn` in their `impl` blocks; the compiler checks
that each body's future is `Send`. Return-position `impl Future` is not
`dyn`-compatible; a caller that needs dynamic dispatch wraps a concrete type.

Why not plain `async fn` in the trait:

- A public trait with `async fn` gives callers no `Send` guarantee. Generic code
  could not spawn the future on a multi-threaded executor, and rustc warns about
  this (`async_fn_in_trait`).
- `trait_variant::make` would generate the `Send` variant, but it adds a
  proc-macro dependency to a crate that must stay dependency-light.
- Return-type notation (`R::resolve(..): Send`) would push the bound onto every
  caller's `where` clause instead of stating it once in the trait.

### OntologyLoader: bytes and syntax

```rust
pub trait OntologyLoader: Send + Sync {
    type Error: std::error::Error + Send + Sync + 'static;
    type Fingerprint: Clone + Eq + Debug + Send + Sync + 'static;
    type Declarations: DeclarationContext + 'static;
    type Items<D: DeclarationContext + 'static>:
        Stream<Item = Result<DocumentItem, Self::Error>> + Send + Unpin;

    fn locate(&self, import: &ImportIri)
        -> impl Future<Output = Result<Option<DocumentSource>, Self::Error>> + Send;
    fn fingerprint(&self, source: &DocumentSource)
        -> impl Future<Output = Result<Self::Fingerprint, Self::Error>> + Send;
    fn summarize(&self, source: &DocumentSource)
        -> impl Future<Output = Result<DocumentSummary<Self::Declarations>, Self::Error>> + Send;
    fn declarations(&self, source: &DocumentSource)        // provided: summarize, minus the header
        -> impl Future<Output = Result<Self::Declarations, Self::Error>> + Send { .. }
    fn open<D: DeclarationContext + 'static>(&self, source: &DocumentSource, declarations: D)
        -> impl Future<Output = Result<OpenedDocument<Self::Items<D>>, Self::Error>> + Send;
}
```

Catalogs, file systems, HTTP, graph stores and codecs plug in here.

- `locate` maps an import IRI to a document; `Ok(None)` means none exists.
- `fingerprint` describes the content without decoding it, in the loader's
  own `Fingerprint` type (see "Fingerprints and content identity").
- `summarize` reads the header and gives access to the declared entities, as
  the loader's own `Declarations` type, without a declaration context.
  Declarations never need one, so the summary can be read before the imports
  are resolved, and it answers with exactly the `Declaration` axioms the body
  yields under any context. It keeps no ontology annotation.
- `declarations` gives the same lookup again, without the header. It is a
  provided method (it calls `summarize`), so no loader has to write it. A
  pool whose stubs keep no declarations calls it to build a scope's context
  (see "DeclarationContext").
- `open` yields the header, then the body as a stream of `DocumentItem`s
  decoded under the declaration context `D` and never materialized. The
  stream owns `D`, so it borrows nothing from the caller.

A source that is not text is a document too. A loader over a store returns
`DocumentSyntax::StoredGraph` from `locate`: an RDF graph, already parsed,
with no concrete syntax. Before this variant existed the second
implementation had to claim `NTriples`, which is false and would have made a
pool treat the graph as text. `DocumentSyntax::is_rdf()` is true for it (its
axioms come from the RDF reverse mapping), `is_text()` is false, and
`decodes_under_declarations()` tells a pool whether a decoded body depends on
the declaration context, so that no implementation keeps its own list of
syntaxes.

A loader need not know any codec. With the feature `format`, `OntologyFormat`
is the contract for one or more syntaxes: the loader finds the document and
opens its bytes, and the format that its caller supplied reads them.

A syntax whose imports can only be known after the body may need two passes
over the bytes, never a materialized body.

### Ontology annotations

An ontology carries annotations of its own (Structural Specification §3.5):
labels, licences, change notes. Each may itself be annotated. A consumer that
validates or displays an ontology needs them, so the contracts must deliver
them. Three shapes were weighed:

| Shape | Verdict |
| --- | --- |
| A list inside `OntologyHeader` | Rejected. A header is kept on the stub after eviction, travels in every `Admission` and `DocumentSummary`, and is cloned freely. It must stay small. An ontology's annotations are not: FIBO headers carry dozens, with long literals, and change notes grow without bound. A list in the header would also be the one place where the contracts hand over unbounded data outside a stream. |
| A separate stream per handle (`ontology_annotations(handle)`) | Rejected. Reading one document would take two streams and, for a document that is not resident (evicted, or larger than the budget), two passes over its bytes. Every pool would need a second storage, accounting, eviction and reload path beside the one for axioms, and every trait a second associated stream type. |
| Part of the body stream, with the axioms | **Chosen.** (The second revision also promised them *before* the axioms; see "Why the order is not promised".) |

The body of an opened document is a stream of `DocumentItem`:

```rust
pub enum DocumentItem {
    OntologyAnnotation(Box<Annotation>),   // with its nested annotations
    Axiom(Axiom),
}
```

Rules:

- **No promised order.** Ontology annotations and axioms may interleave. A
  body yields them in the order its source gives them, and a consumer must
  not assume the annotations come first (see "Why the order is not promised").
- **One at a time, with back-pressure**, like axioms. An annotation list
  larger than memory is streamed, never collected.
- **Annotations only.** A consumer that wants only the annotations filters
  the stream (`DocumentItem::as_ontology_annotation`) and reads it to the
  end. A loader should still yield them as early as its source allows, and
  the Functional-Style and OWL/XML grammars put them first, but that is a
  property of those sources, not of the contract.
- **Axioms only.** A consumer that wants only axioms filters with
  `DocumentItem::into_axiom`.
- **Nested annotations survive.** The item holds the model's `Annotation`,
  whose `annotations()` are its annotations, recursively.
- **One accounting.** A pool counts, evicts, reloads and verifies ontology
  annotations with the axioms of the same content: they are items of one
  body under one `ContentId`. Equal `ContentId` values guarantee equal
  annotations as well as equal axioms.
- **Not summary facts.** `summarize` neither returns nor needs them, so it
  never decodes a body to find them, and a stub never holds them.

The annotation variant is boxed because annotations are rare in a body: an
item stays the size of an axiom and no axiom pays an allocation.

#### Why the order is not promised

The second revision promised every ontology annotation before the first
axiom, so that a consumer could stop at the first axiom. The promise was
withdrawn on this evidence:

- **RDF does not have that order.** In an RDF graph the ontology's
  annotations are triples of the ontology node, and so are some axioms: an
  ontology IRI that is also used as an individual has class and property
  assertions on the same node. `owl-rdf-mapping` reads the node's triples in
  scan order and yields "any other triple" of it as an axiom
  (`decode/header.rs`), between the annotations, on both of its reading
  routes.
- **Keeping the promise meant holding axioms back.** Both implementations
  buffered the axioms of the ontology node until its last annotation. Their
  number has no bound: the node can carry any number of assertions. The
  reference pool held them in an unbounded list; the second implementation
  capped the list at 4,096 and refused a valid document beyond that. One
  breaks the rule that nothing is sized by an ontology, the other rejects
  correct input.
- **Nothing needed it.** The one consumer of the contracts,
  `owl-profile-validator`'s `MembershipScan`, already accepted "its ontology
  annotations and axioms in any order" after the header: it numbers the
  annotations of a document by arrival and checks each item on its own. A
  test now feeds it an interleaved document and compares the verdicts.
- **What it bought was small.** Stopping at the first axiom saved a
  header-panel consumer the rest of one decode, for the syntaxes whose
  grammar puts annotations first. Those sources still deliver them first.

So the cost was unbounded memory or refused documents in every RDF
implementation, and the benefit an optimisation no consumer used.

### Fingerprints and content identity

`fingerprint` lets a pool recognise a document before paying for its
decoding. What a loader can know before decoding depends on where its
documents live, so the fingerprint is the loader's own type:

```rust
pub trait FromFingerprint<F>: Sized {
    fn from_fingerprint(fingerprint: &F, source: &DocumentSource) -> Self;
}
impl<T: Clone> FromFingerprint<T> for T { /* a type is its own fingerprint */ }

pub trait PoolLoader<P: OntologyPool + ?Sized>: OntologyLoader {
    fn content_id(fingerprint: &Self::Fingerprint, source: &DocumentSource) -> P::ContentId;
    fn stub_declarations(declarations: Self::Declarations) -> P::StubDeclarations;
}
// implemented for every loader L with
//   P::ContentId: FromFingerprint<L::Fingerprint>, P::StubDeclarations: From<L::Declarations>
```

- A loader of **byte documents** (files, HTTP) uses the stock
  `SourceFingerprint`. `Digest(ByteDigest)` is a cryptographic digest of the
  exact bytes: equal digests (same algorithm) mean identical bytes at any
  location. `Validator(SourceValidator)` is an ETag or a modification time
  and size: it changes when the bytes at its location change, and says
  nothing about another location.
- A loader over a **store that already identifies content** names the
  store's reference as its fingerprint. In the second implementation that is
  a commit reference plus a graph reference; the pool's `ContentId` is the
  same type, and the blanket implementation makes the derivation the
  identity function. Nothing is encoded and nothing is written.

`ContentId` stays the pool's associated type, and the pool says which
fingerprints it can be derived from by implementing `FromFingerprint<F>` for
it. A pool that serves files and stored graphs at once uses an enum and
implements the trait twice. A loader whose fingerprint the pool cannot use
does not compile with that pool.

**Why a trait, and not one fingerprint type.** Before this revision
`fingerprint` returned `SourceFingerprint`, and a pool derived its identity
from it at run time. The second implementation's identity did not fit:
`ByteDigest` is 32 bytes, a commit plus a graph reference is 68. It was
smuggled through `Validator` as a tagged byte string, decoded again by the
pool, with a run-time "foreign fingerprint" error for the case the compiler
now rules out. Two alternatives were weighed and rejected:

- *The loader returns the pool's `ContentId`* (an equality bound). Simple,
  but a loader would have to know every pool it is ever used with, and one
  pool could not serve two kinds of loader.
- *A wider `ByteDigest` or a third `SourceFingerprint` variant of opaque
  bytes.* Still an encoding to agree on, still a run-time failure.

`PoolLoader<P>` exists only to keep signatures short. A pool method, a
registry and a generic consumer write `L: PoolLoader<P>` once; the trait is
never implemented by hand.

A pool **may derive** `ContentId` from a fingerprint when the decoded body
is a function of what the fingerprint covers:

- from a `Digest`, combined with the `DocumentSyntax`, when decoding is
  deterministic: equal bytes in the same syntax decode to an equal body.
  Anonymous individuals must then be scoped per document with labels taken
  from the document (or derived deterministically from it), never fresh
  labels per load, or a reload of unchanged bytes would decode differently;
- from a `Validator`, combined with the `DocumentLocation` and the syntax,
  under the same condition. This is sound but deduplicates nothing across
  locations;
- from a store's reference to immutable content, under the same condition.

That is why `from_fingerprint` is given the `DocumentSource` too.

A pool **must fall back** to identifying decoded content (hashing the
header and the body stream in a canonical encoding, as the first reference
pool did) when:

- the loader gives only a validator and the pool needs to deduplicate
  across locations;
- decoding is not a function of the content: a loader that labels anonymous
  individuals per load, or a loader that normalises content in a way that
  depends on its configuration;
- the pool promises an identical body for content that arrives in different
  syntaxes or encodings.

Decoding also depends on the declaration context (see below). A pool that
derives `ContentId` from a fingerprint therefore keys the decoded bodies it
shares by the content *and* the context's scope, or verifies that one content
is only ever decoded under one scope. `DocumentSyntax::decodes_under_declarations()`
says for which documents that matters. Both reference behaviours are allowed;
the contract is only that equal `ContentId` values never yield different
items from one `items` call to the next for the same scope.

### DeclarationContext: declarations from the imports closure

```rust
pub trait DeclarationContext: Send + Sync {
    fn declared_kinds(&self, entity: &Iri<String>)
        -> impl Future<Output = Result<EntityKinds, DeclarationLookupError>> + Send;

    /// Provided: knows of no use.
    fn property_use(&self, property: &Iri<String>)
        -> impl Future<Output = Result<PropertyUse, DeclarationLookupError>> + Send;

    /// Provided: keeps nothing in memory.
    fn approx_bytes(&self) -> ApproxBytes;
}
```

The RDF reverse mapping types properties, classes and datatypes from their
declarations (Mapping §3.1.3 and §3.2), and those may be made in an imported
ontology. One document is therefore not always enough to decode it. The
registry supplies the missing declarations when an ontology is opened.

The lookup is one question about one IRI, answered asynchronously. That is
all a decoder needs, and it leaves open *where the answer lives*. The same
trait is used at two levels:

| Level | Type | Who defines it | What it is |
| --- | --- | --- | --- |
| One document | `OntologyLoader::Declarations` | The loader | What `summarize` returns beside the header |
| What a stub keeps | `OntologyPool::StubDeclarations` | The pool | Built `From` the loader's value; outlives eviction. May be nothing at all |
| A scope of documents | `OntologyPool::Declarations` | The pool | One lookup over the stubs of an imports closure; passed to `open` |

A property without a declaration anywhere has no kind in OWL 2. A decoder whose
caller lets it guess asks `property_use` how the other documents use it:
whether it describes an ontology, a class or a property there, and whether it is
in the logic. That is evidence and no declaration, so it is a type of its own,
`PropertyUse`; a declaration in any of the documents comes before it. The facts of
a document hold uses only if its decoder was asked for them.

A stub keeps its context when the ontology is evicted, so a pool has to count that
memory. `approx_bytes` tells it. A reference into a store keeps no table and leaves
the provided answer, zero.

How the pieces move:

1. During `admit`, the loader's `summarize` returns the document's
   declarations as its own type. The pool converts them
   (`L::stub_declarations`) and keeps the result on the stub.
2. `OntologyPool::declarations(loader, scope)` builds the context over a set
   of stubs. It is asynchronous and has the loader, so a pool may do storage
   work to build it: a pool whose stubs keep no declarations asks the loader
   for each document's lookup with `OntologyLoader::declarations(source)`. A
   handle the pool does not know is `NotAdmitted`.
3. `OntologyRegistry::declarations(handle)` picks the scope: the stubs of the
   handle's imports closure, without the handle itself. The default
   `OntologyRegistry::items` passes that context to `OntologyPool::items`,
   which passes it to `OntologyLoader::open`.

**Two implementations, one contract.**

- *In memory.* `DeclarationFacts` is a compact map from each declared IRI to
  its `EntityKinds`, and it implements `DeclarationContext`. A declaration
  takes about 11 to 28 bytes more than its IRI; `approx_bytes` tells the whole. A loader of files
  returns it from `summarize`; the reference pool keeps it on the stub and
  answers every lookup at once. Its memory grows with the document's
  declarations and is held for as long as the stub lives.
- *In storage.* A loader over a store returns a reference: the store and the
  identity of the graph. Its size does not depend on the graph. A lookup
  awaits one query of the store. The pool keeps the reference on the stub
  and the scope's context asks each graph of the scope.
- *In storage, with nothing on the stub.* The pool's `StubDeclarations` is
  an empty marker. When a scope's context is built, the pool asks the loader
  for each document's reference (`OntologyLoader::declarations`) and the
  context owns them. No reference into the store outlives the context, and
  the pool's type does not mention the store.

**Why the loader can give declarations again.** With the reference on the
stub, a stub holds a reader of the store for as long as the pool lives, and
the pool's type names the store's type. The second implementation's store is
a type parameter, so its pool became generic over the store, and every stub
kept a reader open. `OntologyPool::declarations` was always given the loader
"so a pool may do storage work", but the loader had no method a pool could
call for that: `summarize` reads the header too. `OntologyLoader::declarations`
is that method. Because the answer describes the document as it is now, a
pool that keeps a content identity fingerprints the source first and raises
`ContentChanged` when it no longer matches the stub.

**Why this changed.** Before this revision `DocumentSummary` held
`DeclarationFacts`, and `OntologyPool::declarations` was synchronous and saw
handles only. An implementation therefore had to hold every declaration of
every admitted ontology in memory for the pool's lifetime, whatever its
storage could answer. The second implementation capped the map at 1,048,576
entities per graph and refused larger ontologies. A terminology the size of
SNOMED CT, or a pool with hundreds of ontologies, makes that map the largest
thing in the process, and it is never evicted. Memory sized by an ontology
is a defect by the rule this design follows, so the contract may not require
it.

Rules for either kind:

- The declarations must equal the entities of the `Declaration` axioms the
  body yields under any context. Because `summarize` needs no context, every
  member of an import cycle has its declarations before any member is
  decoded, and the context of an ontology is the same on its first load and
  on every reload.
- What a stub keeps must be small, or be memory the pool owns up to in its
  documentation (the reference pool's `docs/limits.md` does). It may be
  nothing, when the pool asks the loader instead.
- A lookup should not decode a body again where the implementation can avoid
  it. Both kinds above avoid it completely.

A scope context is a value owned by the body stream (`Clone + 'static`,
usually an `Arc`), so a stream that is pulled long after `open` returned
borrows nothing.

`owl-rdf-mapping`'s `DeclarationLookup<E>` has the same shape, one IRI at a
time and a `Send` future, so a loader adapts a context in a few lines: its
`declared_kinds` awaits the context, maps `EntityKinds::iter()` into
`DeclaredKinds`, and converts `DeclarationLookupError` into the graph
reader's error `E`. `NoDeclarations` is the empty context.

### OntologyPool: memory, once per process

```rust
pub trait OntologyPool: Send + Sync {
    type ContentId: Clone + Eq + Ord + Hash + Debug + Send + Sync + 'static;
    type StubDeclarations: Send + Sync + 'static;
    type Declarations: DeclarationContext + Clone + 'static;
    type Items<'p, E>: Stream<Item = Result<DocumentItem, RegistryError<E, Self::ContentId>>>
        + Send + Unpin + 'p where Self: 'p, E: 'p;
    type Pin: OntologyPin<Self::ContentId>;

    fn admit<L: PoolLoader<Self>>(&self, loader: &L, source: DocumentSource)
        -> impl Future<Output = RegistryResult<Admission<Self::Pin>, L::Error, Self::ContentId>> + Send;
    fn declarations<'p, L: PoolLoader<Self>>(&'p self, loader: &'p L,
                                             scope: &'p [OntologyHandle<Self::ContentId>])
        -> impl Future<Output = RegistryResult<Self::Declarations, L::Error, Self::ContentId>> + Send;
    fn items<'p, L: PoolLoader<Self>>(&'p self, loader: &'p L, handle: &'p OntologyHandle<Self::ContentId>,
                                      declarations: Self::Declarations)
        -> impl Future<Output = RegistryResult<Self::Items<'p, L::Error>, L::Error, Self::ContentId>> + Send;
    fn residency(&self, handle: &OntologyHandle<Self::ContentId>) -> Residency;
    fn pin(&self, handle: &OntologyHandle<Self::ContentId>) -> Self::Pin;
}
```

**Content identity is an associated type.** Contract: equal `ContentId` values
guarantee identical ontology annotations and axioms, and `ContentId` is the pool's deduplication
key. Pools store content differently, so the natural identity differs:

- The reference pool derives a BLAKE3-256 newtype, `DocumentDigest`, from
  the loader's byte digest and the document syntax.
- The second implementation stores an ontology as a named graph at an
  immutable commit. Its identity is the pair (commit reference, graph
  reference), 68 bytes, used as it is.

A fixed digest type in this crate would force one of them to fake its identity.
Because the pool defines the identity, the pool also verifies every reload and
raises `ContentChanged`: it fingerprints the source again and derives the
identity the same way as at admission.

`ContentId` is `Ord` so that it can be the final tie-breaker when ontologies are
ordered (see "Order inside a cycle"). Its order has no meaning beyond being
total and the same on every machine.

The loader is passed on each call rather than stored in the pool, because
registries that resolve through different loaders share one pool.

### OntologyPin: release

```rust
pub trait OntologyPin<C>: Send + Sync {
    type Error: std::error::Error + Send + Sync + 'static;
    fn handle(&self) -> &OntologyHandle<C>;
    fn release(self) -> impl Future<Output = Result<(), Self::Error>> + Send
    where Self: Sized;
}
```

A pin keeps a handle known to the pool. Releasing means **unpin only**, which
is what lets both release paths always complete:

- **`release(self)`** is the normal path. It consumes the guard, may await pool
  work (flushing stub facts, awaiting the return of eviction budget) and reports
  its own typed error, which a generic registry surfaces as
  `RegistryError::Pool` through `RegistryError::pool(error)`.
- **`Drop`** is the safety net. It does only synchronous, infallible,
  non-blocking bookkeeping such as an atomic pin-count decrement. It never
  awaits, never blocks, never panics and is safe during unwinding.

Eviction and other asynchronous cleanup always run in the pool's own background
work, never in `Drop`. The reference pool counts pins released by `Drop`. In
test builds such a release fails an assertion, consistent with the thrash panic
in tests; production builds only count.

### OntologyRegistry: one session's view

```rust
pub type ContentOf<R> = <<R as OntologyRegistry>::Pool as OntologyPool>::ContentId;
pub type LoaderErrorOf<R> = <<R as OntologyRegistry>::Loader as OntologyLoader>::Error;
pub type RegistryErrorOf<R> = RegistryError<LoaderErrorOf<R>, ContentOf<R>>;
pub type DeclarationsOf<R> = <<R as OntologyRegistry>::Pool as OntologyPool>::Declarations;
pub type PoolItemsOf<'r, R> = <<R as OntologyRegistry>::Pool as OntologyPool>::Items<'r, LoaderErrorOf<R>>;

pub trait OntologyRegistry: Send + Sync {
    type Pool: OntologyPool;
    type Loader: PoolLoader<Self::Pool>;

    fn pool(&self) -> &Self::Pool;
    fn loader(&self) -> &Self::Loader;
    fn resolve(&self, root: &ImportIri)
        -> impl Future<Output = Result<Resolution<ContentOf<Self>>, RegistryErrorOf<Self>>> + Send;
    fn declarations(&self, handle: &OntologyHandle<ContentOf<Self>>)
        -> impl Future<Output = Result<DeclarationsOf<Self>, RegistryErrorOf<Self>>> + Send;
    fn items<'r>(&'r self, handle: &'r OntologyHandle<ContentOf<Self>>)
        -> impl Future<Output = Result<PoolItemsOf<'r, Self>, RegistryErrorOf<Self>>> + Send
    { /* self.pool().items(self.loader(), handle, self.declarations(handle).await?) */ }
}
```

`Loader: PoolLoader<Self::Pool>` states that the registry's loader fits its
pool. Generic code over `R: OntologyRegistry` gets that for free and never
repeats it.

`declarations` is asynchronous, like the pool method it calls: the registry
knows each resolved handle's imports closure, and the pool builds the context
from its stubs, in memory or in storage.

A registry always pins a version for each import; the loader never chooses
silently among several.

### ImportGraphBuilder: shared condensation

```rust
impl<C: Clone + Eq + Ord + Hash> ImportGraphBuilder<C> {
    pub fn new(root: &OntologyHandle<C>) -> Self;
    pub fn add_import(&mut self, importer: &OntologyHandle<C>, target: &OntologyHandle<C>)
        -> Result<(), ImportGraphError>;
    pub fn note_passed_over(&mut self, ontology: &OntologyHandle<C>, passed_over: PassedOver);
    pub fn build(self) -> Resolution<C>;
}
```

The strongly-connected-component condensation is pure, so it ships here once
instead of in every implementation. It is iterative (Tarjan with an explicit
work stack, no recursion), linear in the reachable ontologies and imports, and
holds handles only, never annotations or axioms. Ontologies are identified by (ontology ID,
content identity): the same content admitted from two locations is one
ontology. Ontologies not reachable from the root are left out. The result is
the same for the same edges whatever order they were added in. `build` also
computes the `DivergentOntology` and `PassedOver` diagnostics.

### Order inside a cycle

An ontology IRI alone is not unique: two versions or copies of one ontology can
come from different directories, either without a version IRI or with the same
version IRI and different content. Members of a component, and the
successors walked during condensation, are therefore ordered by:

1. ontology IRI,
2. version IRI, with an absent version first,
3. `ContentId`.

`OntologyHandle::identity_cmp` implements this order. This crate requires it;
the OWL specification does not. `DocumentSource` and its location are never a
tie-breaker, because they depend on the machine and would make the order differ
across machines and CI.

## Lifecycle

1. **Resolve.** The registry asks its loader to `locate` the root (nothing
   found is `RootNotFound`), `admit`s it to the pool, reads the header's
   imports, pins a version for each, and repeats for every import it has not
   seen (nothing found is `ImportNotFound`). It feeds the edges to an
   `ImportGraphBuilder` and returns the `Resolution`.
2. **Admit.** `admit` fingerprints the document. A fingerprint the pool
   already knows is deduplicated without decoding anything. Otherwise the
   pool records a stub from `summarize`: identity, header and the loader's
   declarations. A pool that derives `ContentId` from decoded content decodes
   here; one that derives it from the fingerprint may defer decoding to the
   first read.
3. **Stream.** Consumers call `items(handle)` and pull. The registry passes
   the handle's declaration context; the pool decodes under it if the body
   is not resident. Ontology annotations and axioms arrive in the source's
   order. Back-pressure is the stream's: the next item is produced only when
   the consumer asks.
4. **Evict.** In its own background work, the pool may evict any ontology that
   has no active stream. The handle stays valid; `residency` reports `Evicted`.
5. **Reload.** The next `items(handle)` reopens `handle.source()` through the
   caller's loader; the pool re-derives its `ContentId` and checks it. A pool
   whose `ContentId` comes from the fingerprint checks before decoding. The
   declaration context comes from what the stubs keep, or from the loader's
   `declarations`, so no other body is reloaded.
6. **Release.** The consumer releases its pins with `release(self)`; `Drop`
   covers a forgotten pin.

### Stub summaries

A stub carries the document's declarations, as the pool's
`StubDeclarations`: in-memory `DeclarationFacts`, a reference into storage,
or nothing when the pool asks the loader for them
(`OntologyLoader::declarations`). What is kept serves the declaration
context and survives eviction. Ontology annotations
are never kept on a stub; they are evicted with the axioms. Further facts
(per-`AxiomKind` counts, for example) can be added to `DocumentSummary` later
without changing the traits.

## Driving a closure scan in dependency order

`owl-profile-validator`'s `ClosureCheck::scan` already consumes any
`Stream<Item = Result<Item, E>>` with back-pressure and cooperative yields. A
consumer visits the closure one component at a time, imported ontologies
first. Each ontology is read while its importers still need it and can be
evicted once its component is done:

```rust
async fn scan_closure<R, C>(registry: &R, root: &ImportIri, mut check: C)
    -> Result<Option<C::Violation>, ScanFailure<R, C>>
where R: OntologyRegistry, C: ClosureCheck<ScopedAxiom>
{
    let resolution = registry.resolve(root).await?;
    report(resolution.diagnostics());
    for component in resolution.graph().components_in_dependency_order() {
        for handle in component.members() {
            let items = registry.items(handle).await?;
            // observe each ontology annotation and axiom, in whatever
            // order they arrive; stop as soon as `check.is_decided()`
            check = check.observe_stream(handle, items).await?;
        }
    }
    check.finish().await.map_err(Into::into)
}
```

`observe_stream` is illustrative: the validator needs a method that feeds one
stream into an existing check without finishing it. Members of a cycle are
visited consecutively in the identity order above.

A check that needs a second look at an earlier ontology calls `items(handle)`
again. That may reload, which is allowed. Doing it in a tight loop is what
thrash detection catches.

## Thrash detection contract

Thrashing means the pool spends its time reloading instead of serving. Every
pool implementation must meet this contract:

- The pool tracks, per `ContentId`, its reloads and their measured durations.
- Thrashing is reload time for one ontology exceeding a fixed share of wall
  time within a window. The window scales automatically with that ontology's
  measured load time, so a 2 ms vocabulary and a 40 s upper ontology are judged
  fairly. For scale: 1000 reloads of one ontology within 5 s is thrashing.
- There is no user-facing knob. The constants are part of the implementation,
  documented and covered by tests.
- The pool then fails the call with `RegistryError::Thrashing { .. }`, which is
  fatal to the run that observed it. Callers never retry it.
- The error names the ontology and its content identity, and carries a
  `ThrashReport`: the reload count, the time window, the measured load time,
  the pool's `MemoryBudget`, the ontology's measured size, the memory
  resident at detection and the memory of the declarations of all ontologies.
- Test builds of the reference implementation panic at the detection point,
  with the same fields in the message, so tests cannot mask a thrash.
  Production builds never panic; they return the error.

A thrash has one of two causes, and the report lets a reader tell them apart
without a debugger (`ThrashReport::cause()`, and the same words in the
message):

| `ThrashCause` | What the report shows | What to change |
| --- | --- | --- |
| `OntologyExceedsBudget` | The ontology's size is larger than the budget, or than what the declarations of all ontologies leave of it | The budget, or read the ontology once. No visiting order helps: the pool can never keep it |
| `EvictedBetweenReads` | The ontology fits, but was evicted between reads | The visiting order (dependency order, finish one ontology before the next), a pin on what is revisited, or a budget that holds the working set |
| `Unmeasured` | No read of the ontology has reached its end yet | Nothing can be concluded |

The first revision's error carried the count, the window and the load time
only. A reader could see *that* the pool thrashed but not whether 4 MiB was
simply too little for a 12 MiB ontology.

Loading in dependency order is the primary defence. Thrash detection is the
backstop that turns a pathological access pattern into a clear failure instead
of a run that never ends.

## Guidance for implementers

Learned from building the second implementation. None of it is part of the
contract; all of it saves time.

**Reading a stored RDF graph with `owl-rdf-mapping`.** The mapper offers two
routes, and only one suits a store that answers subject, predicate and
object lookups. (Checked against `owl-rdf-mapping` 0.0.25.)

- `index::QuadIndex` is **not** a thin adapter over such a store. It is a
  sealed index "sorted by (graph, `PhaseRank`, subject)". An implementation
  must number every entry densely and serve it by number (`entry_count`,
  `ordinals`, `entry_at`; each `ServedEntry` carries its `ordinal` and
  `rank`), order entries by phase (`Header`, `Typing`, `Body`) before
  subject, and materialise reification backlinks as entries of their own
  (`backlinks`, `group`). A subject-clustered store has none of the three.
  The crate's only implementations are its own `MemoryQuadIndex` and
  `SealedQuadIndex`.
- `RdfRead` with `TripleCursor`, read by `DocumentReader`, is the route that
  works. `RdfRead` has one required method, `query(pattern, max_term_bytes)`,
  returning a lazy cursor of distinct matching triples. The mapper asks only
  for the whole graph, for a subject with an optional predicate and object,
  and for `(?, owl:annotatedSource, x)`. Wrap the store in a
  `TrackedGraph` (see "Left-over triples" below); `DocumentReader::new(&graph,
  &declarations, &limits, &cancellation)` then yields one item per main
  triple, in scan order, holding the scan cursor and one item's worth of
  bounded work (`Limits`).

Costs of the `RdfRead` route to plan for: the reader does not reorder, so
the ontology header arrives when the scan reaches it, not first; and unless
`scans_ontologies_first()` is true, classifying an ontology subject streams
a second scan of the graph. A store that can serve the ontology node first
should say so.

**Left-over triples.** A document graph must be used up completely: a
triple that no axiom, annotation or header item used is reported as its own
refusal (`MappingError::Unconsumed`), never dropped. For that the reader
needs to know which triples were used, so `DocumentReader` reads a
`ConsumptionRead`, not a bare `RdfRead`. There are three:

- `index::IndexedGraph` (the index route) keeps one bit per entry over its
  dense numbering; that grows with the graph, in memory beside an in-memory
  index or in a spill file beside a disk-resident one.
- `TrackedGraph::new(store, &LeftoverSpill::new(sorter, directory), budget)`
  adds the same check to any `RdfRead`, with no extra method for the store
  to implement and no demand on its scan order. It logs each scanned triple
  to a file, sorts 32-byte triple identities through `sort-governor`, finds
  the unused triples with one merge when the scan has ended, and serves
  them in bounded windows. Nothing it holds in memory grows with the graph;
  the log on disk is about the size of the document. Plan for the time: on
  a document of 1.2 million triples the read took about 2.6 times as long as
  without the check (3.3 times with the sorts held to 16 MiB).
- `WithoutLeftoverDetection::new(store)` skips the check, by name. A triple
  no root reaches is then skipped without a report.

Both checked routes report the same refusals for the same graph. After the
stream has ended, `DocumentReader::coverage()` returns `Complete` for the
first two and `LeftoversUnchecked` for the third, so a caller that needs a
completely mapped document can require `Complete` in its types. `RdfRead`
itself no longer has consumption hooks; a store implements only `query`.

The consequence for imports: a construct whose triples are split across two
documents is refused only when the local half has a root and that root's
decoding fails (an `owl:AllDisjointClasses` node with an incomplete list, for
example). A half without a root is dropped silently. The usual case is an
axiom annotation whose reification is in the importing document while the
annotated triple is in the imported one: the axiom is read without its
annotation and the reification is skipped. An implementation that must not
lose such triples needs its own marks, sized by the graph and therefore kept
in storage, not in memory.

**Keep results small.** Box what is large in your own error type, as
`RegistryError` does, and check `size_of` of your results once with your
real content identity.

**Declarations.** If your storage can answer "what is this IRI declared as,
in this document", return a reference from `summarize` and answer there. If
it cannot, `DeclarationFacts` is the in-memory implementation; say in your
documentation that it grows with the declarations and is never evicted.

## Out of scope

- Any implementation: pool storage, eviction policy, catalogs, codecs, hashing.
- Writing ontologies back, applying `OntologyPatch` to stored ontologies, change
  events and undo. These are a later layer on top of the registry.
- What a `ContentId` is made of. Each pool defines it under the stated contract.
- OWL semantics: profile checks, reasoning and RDF mapping.
- Network policy, authentication and caching headers.
- Dynamic dispatch (`dyn OntologyRegistry`).
