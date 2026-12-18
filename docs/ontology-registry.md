# Ontology registry and ontology pool

This document is the design of the contracts in `src/registry/`. The owner
decided it on 2026-12-17 and approved its revision the same day, after
building the reference implementation (`owl-ontology-pool`) showed where the
first version was too narrow: fingerprints before decoding, typed pool
failures, a declaration context for the RDF syntaxes, JSON-LD, and a missing
root told apart from a missing import. A second revision (2026-12-18) made
ontology annotations readable: the body of a document is now a stream of
`DocumentItem`s, ontology annotations before axioms (see "Ontology
annotations"). The traits and value types live in this crate;
implementations live elsewhere.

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
the consumer pulls one item at a time: the ontology's own annotations first,
then its axioms.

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
| Legra implementation on content-addressed blocks | the Legra repository |

The traits are the whole contract: a third party can write a registry, pool or
loader from this document and the rustdoc alone. The Legra pool is built
alongside the reference pool, not after it, so the traits are proven against
Legra's content-addressed blocks before they stabilize.

This crate stays dependency-light. The contracts add one dependency,
`futures-core` (for `Stream`). There is no async runtime, no I/O, no clock and
no hashing implementation in this crate. `std::time::Duration` appears only as
a value in an error.

## Value types

All identifiers are newtypes with construction on the type; none is a `String`.

| Type | Meaning |
| --- | --- |
| `ImportIri` | The IRI an `Import(...)` directive names: an ontology IRI or a version IRI |
| `DocumentLocation` | Where a loader reads bytes (file, URL, catalog-mapped IRI, store reference). Machine-dependent; never part of an ordering |
| `DocumentSyntax` | Functional, OWL/XML, Manchester, RDF/XML, Turtle, N-Triples, JSON-LD (`#[non_exhaustive]`) |
| `DocumentSource` | A location plus its syntax: what a loader opens, and opens again after eviction |
| `OntologyHeader` | Declared `OntologyId` and direct imports; bounded by the number of imports. No ontology annotations |
| `DocumentItem` | One item of a document's body: `OntologyAnnotation(Box<Annotation>)` or `Axiom(Axiom)` |
| `OpenedDocument<S>` | A header plus the body stream `S` that follows it |
| `SourceFingerprint` | What a loader knows about the bytes before decoding: `Digest(ByteDigest)` or `Validator(SourceValidator)` (`#[non_exhaustive]`) |
| `ByteDigest`, `DigestAlgorithm` | A 256-bit digest of the exact bytes, and its hash function (BLAKE3, SHA-256) |
| `SourceValidator` | An opaque validator (ETag, modification time and size) in the loader's encoding; meaningful only at its location |
| `EntityKinds` | The set of entity kinds one IRI is declared as (punning allows several) |
| `DeclarationFacts` | The summary facts of one ontology: each declared IRI with its `EntityKinds` |
| `DocumentSummary` | A header plus `DeclarationFacts`, read without a declaration context |
| `DeclarationLookupError`, `PoolFailure` | Boxed errors of a declaration context and of a pool, for generic code that cannot name them |
| `OntologyHandle<C>` | The stub: `OntologyId`, the pool's content identity `C`, and the `DocumentSource` to reload from. Valid whether or not the body is resident |
| `Residency` | `Resident` or `Evicted`; a snapshot |
| `Admission<P>` | What `admit` returns: a pin and the document's header |
| `ImportComponent<C>` | A strongly connected component of the import graph; `is_cycle()` |
| `ImportGraph<C>` | Components in dependency order; `root_component()` is last |
| `Resolution<C>` | What `resolve` returns: the graph and its non-fatal diagnostics |
| `RegistryDiagnostic<C>`, `OntologyVariant<C>` | Non-fatal findings, such as `DivergentOntology` |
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
    ContentChanged { source_doc: Box<DocumentSource>, expected: C, found: C },
    Thrashing { ontology: Box<OntologyId>, content: C, reloads: u32,
                window: Duration, load_time: Duration },
}

#[non_exhaustive]
pub enum RegistryDiagnostic<C> {
    DivergentOntology { ontology_iri: Iri<String>, variants: Vec<OntologyVariant<C>> },
}
```

The loader error stays generic, so loader failures remain typed end to end.
Large fields are boxed so every `Result` stays small. A missing root
(`RootNotFound`) and a missing import (`ImportNotFound`) are distinct from
each other and from a successful load: a missing root is usually a wrong
argument, a missing import a gap in the catalog. `NotResolved` is a handle
that no resolution of this registry produced, so its declaration context is
unknown.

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
    type Items<D: DeclarationContext + 'static>:
        Stream<Item = Result<DocumentItem, Self::Error>> + Send + Unpin;

    fn locate(&self, import: &ImportIri)
        -> impl Future<Output = Result<Option<DocumentSource>, Self::Error>> + Send;
    fn fingerprint(&self, source: &DocumentSource)
        -> impl Future<Output = Result<SourceFingerprint, Self::Error>> + Send;
    fn summarize(&self, source: &DocumentSource)
        -> impl Future<Output = Result<DocumentSummary, Self::Error>> + Send;
    fn open<D: DeclarationContext + 'static>(&self, source: &DocumentSource, declarations: D)
        -> impl Future<Output = Result<OpenedDocument<Self::Items<D>>, Self::Error>> + Send;
}
```

Catalogs, file systems, HTTP, block stores and codecs plug in here.

- `locate` maps an import IRI to a document; `Ok(None)` means none exists.
- `fingerprint` describes the bytes without decoding them (see "Fingerprints
  and content identity").
- `summarize` reads the header and the declared entities without a
  declaration context. Declarations never need one, so the summary can be
  read before the imports are resolved, and it equals the `Declaration`
  axioms the body yields under any context. It keeps no ontology
  annotation.
- `open` yields the header, then the body as a stream of `DocumentItem`s
  decoded under the declaration context `D` and never materialized: every
  ontology annotation first, then the axioms. The stream owns `D`, so it
  borrows nothing from the caller.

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
| Part of the body stream, before the axioms | **Chosen.** |

The body of an opened document is a stream of `DocumentItem`:

```rust
pub enum DocumentItem {
    OntologyAnnotation(Box<Annotation>),   // with its nested annotations
    Axiom(Axiom),
}
```

Rules:

- **Annotations before axioms.** A body yields every ontology annotation
  before its first axiom. The Functional-Style and OWL/XML grammars put
  them there. In the RDF syntaxes they are triples of the ontology node,
  which a loader reads before the rest of the graph; it holds back the few
  axioms that node itself yields until the node's last annotation.
- **One at a time, with back-pressure**, like axioms. An annotation list
  larger than memory is streamed, never collected.
- **Annotations only, for free.** Because of the order, a consumer that wants
  only the annotations (an editor's header panel) stops pulling at the first
  axiom; nothing after it is decoded. This is what a separate stream would
  have offered, without its cost.
- **Axioms only.** A consumer that wants only axioms skips the leading
  annotation items; `DocumentItem::into_axiom` does it per item.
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

### Fingerprints and content identity

`fingerprint` lets a pool recognise a document before paying for its
decoding:

- `SourceFingerprint::Digest(ByteDigest)` is a cryptographic digest of the
  exact bytes. Equal digests (same algorithm) mean identical bytes at any
  location, so a pool can deduplicate admissions from different locations
  and verify a reload by fingerprinting it again, both without decoding.
- `SourceFingerprint::Validator(SourceValidator)` is an ETag or a
  modification time and size. It changes when the bytes at its location
  change, and says nothing about another location.

`ContentId` stays the pool's associated type; the fingerprint is an input to
it, not a replacement for it. A pool **may derive** `ContentId` from a
fingerprint when the decoded body is a function of what the fingerprint
covers:

- from a `Digest`, combined with the `DocumentSyntax`, when decoding is
  deterministic: equal bytes in the same syntax decode to an equal body.
  Anonymous individuals must then be scoped per document with labels taken
  from the document (or derived deterministically from it), never fresh
  labels per load, or a reload of unchanged bytes would decode differently;
- from a `Validator`, combined with the `DocumentLocation` and the syntax,
  under the same condition. This is sound but deduplicates nothing across
  locations.

A pool **must fall back** to identifying decoded content (hashing the
header and the body stream in a canonical encoding, as the first reference
pool did) when:

- the loader gives only a validator and the pool needs to deduplicate
  across locations;
- decoding is not a function of the bytes: a loader that labels anonymous
  individuals per load, or a loader that normalises content in a way that
  depends on its configuration;
- the pool promises an identical body for content that arrives in different
  syntaxes or encodings.

Decoding also depends on the declaration context (see below). A pool that
derives `ContentId` from bytes therefore keys the decoded bodies it shares by
the content *and* the context's scope, or verifies that one content is only
ever decoded under one scope. Both reference behaviours are allowed; the
contract is only that equal `ContentId` values never yield different items
from one `items` call to the next for the same scope.

### DeclarationContext: declarations from the imports closure

```rust
pub trait DeclarationContext: Send + Sync {
    fn declared_kinds(&self, entity: &Iri<String>)
        -> impl Future<Output = Result<EntityKinds, DeclarationLookupError>> + Send;
}
```

The RDF reverse mapping types properties, classes and datatypes from their
declarations (Mapping §3.1.3 and §3.2), and those may be made in an imported
ontology. One document is therefore not always enough to decode it. The
registry supplies the missing declarations when an ontology is opened:

1. During `admit`, the pool records the document's `DeclarationFacts` on its
   stub, from `OntologyLoader::summarize`. A pool may also record them while
   it streams a load, with `DeclarationFacts::observe_item(&item)` on each item;
   both produce the same facts.
2. The facts are summary facts: they survive eviction with the stub. Their
   size is bounded by one document's declarations, never by its other
   axioms.
3. `OntologyPool::declarations(scope)` builds a context over a set of stubs:
   the union of their facts. It never loads or reloads a body.
4. `OntologyRegistry::declarations(handle)` picks the scope: the stubs of the
   handle's imports closure, without the handle itself. The default
   `OntologyRegistry::items` passes that context to `OntologyPool::items`,
   which passes it to `OntologyLoader::open`.

Because the facts come from `summarize`, which needs no context, every
member of an import cycle has its facts before any member is decoded, and
the context of an ontology is the same on its first load and on every
reload.

The context is a value owned by the body stream (`Clone + 'static`, usually
an `Arc` over the scope's facts), so a stream that is pulled long after
`open` returned borrows nothing.

`owl-rdf-mapping`'s `DeclarationLookup<E>` has the same shape, one IRI at a
time and a `Send` future, so a loader adapts a context in a few lines: its
`declared_kinds` awaits the context, maps `EntityKinds::iter()` into
`DeclaredKinds`, and converts `DeclarationLookupError` into the graph
reader's error `E`. `NoDeclarations` is the empty context.

### OntologyPool: memory, once per process

```rust
pub trait OntologyPool: Send + Sync {
    type ContentId: Clone + Eq + Ord + Hash + Debug + Send + Sync + 'static;
    type Items<'p, E>: Stream<Item = Result<DocumentItem, RegistryError<E, Self::ContentId>>>
        + Send + Unpin + 'p where Self: 'p, E: 'p;
    type Pin: OntologyPin<Self::ContentId>;
    type Declarations: DeclarationContext + Clone + 'static;

    fn admit<L: OntologyLoader>(&self, loader: &L, source: DocumentSource)
        -> impl Future<Output = RegistryResult<Admission<Self::Pin>, L::Error, Self::ContentId>> + Send;
    fn declarations<'h>(&self, scope: impl IntoIterator<Item = &'h OntologyHandle<Self::ContentId>>)
        -> Self::Declarations;
    fn items<'p, L: OntologyLoader>(&'p self, loader: &'p L, handle: &'p OntologyHandle<Self::ContentId>,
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
- Legra stores an ontology as a graph spread over many content-addressed
  blocks. Its natural identity is a commit or graph-root reference. Block CIDs
  deduplicate only within one workspace, so a fixed hash of document bytes
  cannot be Legra's key.

A fixed digest type in this crate would force one of them to fake its identity.
Because the pool defines the identity, the pool also verifies every reload and
raises `ContentChanged`.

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
    type Loader: OntologyLoader;

    fn pool(&self) -> &Self::Pool;
    fn loader(&self) -> &Self::Loader;
    fn resolve(&self, root: &ImportIri)
        -> impl Future<Output = Result<Resolution<ContentOf<Self>>, RegistryErrorOf<Self>>> + Send;
    fn declarations(&self, handle: &OntologyHandle<ContentOf<Self>>)
        -> Result<DeclarationsOf<Self>, RegistryErrorOf<Self>>;
    fn items<'r>(&'r self, handle: &'r OntologyHandle<ContentOf<Self>>)
        -> impl Future<Output = Result<PoolItemsOf<'r, Self>, RegistryErrorOf<Self>>> + Send
    { /* self.pool().items(self.loader(), handle, self.declarations(handle)?) */ }
}
```

`declarations` is synchronous: the registry knows each resolved handle's
imports closure, and the pool answers from stub facts already in memory.

A registry always pins a version for each import; the loader never chooses
silently among several.

### ImportGraphBuilder: shared condensation

```rust
impl<C: Clone + Eq + Ord + Hash> ImportGraphBuilder<C> {
    pub fn new(root: &OntologyHandle<C>) -> Self;
    pub fn add_import(&mut self, importer: &OntologyHandle<C>, target: &OntologyHandle<C>)
        -> Result<(), ImportGraphError>;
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
computes the `DivergentOntology` diagnostics.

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
   pool records a stub from `summarize`: identity, header and declaration
   facts. A pool that derives `ContentId` from decoded content decodes here;
   one that derives it from the fingerprint may defer decoding to the first
   read.
3. **Stream.** Consumers call `items(handle)` and pull. The registry passes
   the handle's declaration context; the pool decodes under it if the body
   is not resident. The ontology annotations come first, then the axioms.
   Back-pressure is the stream's: the next item is produced only when the
   consumer asks.
4. **Evict.** In its own background work, the pool may evict any ontology that
   has no active stream. The handle stays valid; `residency` reports `Evicted`.
5. **Reload.** The next `items(handle)` reopens `handle.source()` through the
   caller's loader; the pool re-derives its `ContentId` and checks it. A pool
   whose `ContentId` comes from the fingerprint checks before decoding. The
   declaration context comes from stub facts, so nothing else is reloaded.
6. **Release.** The consumer releases its pins with `release(self)`; `Drop`
   covers a forgotten pin.

### Stub summaries

A stub carries `DeclarationFacts`: each declared IRI with its
`EntityKinds`. They serve the declaration context and survive eviction.
Ontology annotations are never stub facts; they are evicted with the axioms.
Further facts (per-`AxiomKind` counts, for example) can be added to
`DocumentSummary` later without changing the traits.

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
            // observe each ontology annotation and axiom; stop as soon as
            // `check.is_decided()`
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
- Test builds of the reference implementation panic at the detection point,
  with the same fields in the message, so tests cannot mask a thrash.
  Production builds never panic; they return the error.

Loading in dependency order is the primary defence. Thrash detection is the
backstop that turns a pathological access pattern into a clear failure instead
of a run that never ends.

## Out of scope

- Any implementation: pool storage, eviction policy, catalogs, codecs, hashing.
- Writing ontologies back, applying `OntologyPatch` to stored ontologies, change
  events and undo. These are a later layer on top of the registry.
- What a `ContentId` is made of. Each pool defines it under the stated contract.
- OWL semantics: profile checks, reasoning and RDF mapping.
- Network policy, authentication and caching headers.
- Dynamic dispatch (`dyn OntologyRegistry`).
