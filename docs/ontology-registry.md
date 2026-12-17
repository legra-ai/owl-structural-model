# Ontology registry and ontology pool

This document is the design of the contracts in `src/registry/`. The owner
decided it on 2026-12-17. The traits and value types live in this crate;
implementations live elsewhere.

## In plain language

An ontology rarely stands alone. It *imports* other ontologies, which import
others, and a tool that checks or edits it usually needs the whole set: the
*imports closure*. Two questions arise for every tool:

1. **Which ontologies are in play?** Given "check this ontology", which
   documents does that mean, which versions, and where are their bytes? Imports
   can form loops (A imports B, B imports A).
2. **Where do their axioms live while we work?** Ontologies can be large. Ten
   editor tabs and three validation runs may all use the same big upper
   ontology. Loading it ten times wastes memory; keeping everything loaded
   forever does not fit on a constrained machine.

This design separates the two questions into two layers:

- An **`OntologyRegistry`** answers question 1. There is one per session,
  editor tab or validation run, and many may exist at the same time. It knows
  which ontologies and versions this session uses, how imports are resolved
  (catalogs, version IRIs), and the resulting import graph.
- An **`OntologyPool`** answers question 2. There is one per process, shared by
  all registries. It stores each ontology's axioms at most once, identified by its
  content. When memory is needed, it can *evict* an ontology and
  keep only a small *stub*; the next reader reloads it on demand.

Nothing in either layer assumes an ontology is in memory. Every operation that
may touch axioms is asynchronous, and axioms are delivered as a stream that the
consumer pulls one at a time.

## Why two layers

| Concern | Registry (many per process) | Pool (one per process) |
| --- | --- | --- |
| Scope | One session's view | Every session's memory |
| Owns | Import resolution, version choice, import graph | Axiom storage, deduplication, eviction, reload |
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
| `DocumentSyntax` | Functional, OWL/XML, Manchester, RDF/XML, Turtle, N-Triples (`#[non_exhaustive]`) |
| `DocumentSource` | A location plus its syntax: what a loader opens, and opens again after eviction |
| `OntologyHeader` | Declared `OntologyId` and direct imports; bounded by the number of imports |
| `OpenedDocument<S>` | A header plus the axiom stream `S` that follows it |
| `OntologyHandle<C>` | The stub: `OntologyId`, the pool's content identity `C`, and the `DocumentSource` to reload from. Valid whether or not the axioms are resident |
| `Residency` | `Resident` or `Evicted`; a snapshot |
| `Admission<P>` | What `admit` returns: a pin and the document's header |
| `ImportComponent<C>` | A strongly connected component of the import graph; `is_cycle()` |
| `ImportGraph<C>` | Components in dependency order; `root_component()` is last |
| `Resolution<C>` | What `resolve` returns: the graph and its non-fatal diagnostics |
| `RegistryDiagnostic<C>`, `OntologyVariant<C>` | Non-fatal findings, such as `DivergentOntology` |
| `RegistryError<E, C>`, `ImportGraphError` | Typed failures |
| `RegistryResult<T, E, C>` | `Result<T, RegistryError<E, C>>` |

`OntologyId` is the existing type (ontology IRI plus optional version IRI).
Anonymous ontologies can be roots but never import targets, matching OWL 2;
`ImportGraphBuilder::add_import` rejects an anonymous target with
`ImportGraphError::AnonymousImport`.

### Errors and diagnostics

```rust
#[non_exhaustive]
pub enum RegistryError<E, C> {
    Source(E),                                   // the loader's or pin's own typed error
    ImportNotFound { importer: Box<OntologyId>, import: Box<ImportIri> },
    ImportGraph(ImportGraphError),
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
Large fields are boxed so every `Result` stays small. A missing import
(`ImportNotFound`) is distinct from a successful load.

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
    type Axioms: Stream<Item = Result<Axiom, Self::Error>> + Send + Unpin;

    fn locate(&self, import: &ImportIri)
        -> impl Future<Output = Result<Option<DocumentSource>, Self::Error>> + Send;
    fn open(&self, source: &DocumentSource)
        -> impl Future<Output = Result<OpenedDocument<Self::Axioms>, Self::Error>> + Send;
}
```

Catalogs, file systems, HTTP, block stores and codecs plug in here. `locate`
maps an import IRI to a document; `Ok(None)` means none exists. `open` yields
the header, then the body as a stream that is never materialized. A syntax
whose imports can only be known after the body may need two passes over the
bytes, never a materialized body.

### OntologyPool: memory, once per process

```rust
pub trait OntologyPool: Send + Sync {
    type ContentId: Clone + Eq + Ord + Hash + Debug + Send + Sync + 'static;
    type Axioms<'p, E>: Stream<Item = Result<Axiom, RegistryError<E, Self::ContentId>>>
        + Send + Unpin + 'p where Self: 'p, E: 'p;
    type Pin: OntologyPin<Self::ContentId>;

    fn admit<L: OntologyLoader>(&self, loader: &L, source: DocumentSource)
        -> impl Future<Output = RegistryResult<Admission<Self::Pin>, L::Error, Self::ContentId>> + Send;
    fn axioms<'p, L: OntologyLoader>(&'p self, loader: &'p L, handle: &'p OntologyHandle<Self::ContentId>)
        -> impl Future<Output = RegistryResult<Self::Axioms<'p, L::Error>, L::Error, Self::ContentId>> + Send;
    fn residency(&self, handle: &OntologyHandle<Self::ContentId>) -> Residency;
    fn pin(&self, handle: &OntologyHandle<Self::ContentId>) -> Self::Pin;
}
```

**Content identity is an associated type.** Contract: equal `ContentId` values
guarantee identical axiom content, and `ContentId` is the pool's deduplication
key. Pools store content differently, so the natural identity differs:

- The reference pool hashes document bytes into a BLAKE3-256 newtype,
  `DocumentDigest`.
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
    fn release(self) -> impl Future<Output = RegistryResult<(), Self::Error, C>> + Send
    where Self: Sized;
}
```

A pin keeps a handle known to the pool. Releasing means **unpin only**, which
is what lets both release paths always complete:

- **`release(self)`** is the normal path. It consumes the guard, may await pool
  work (flushing stub facts, awaiting the return of eviction budget) and reports
  errors.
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
pub type PoolAxiomsOf<'r, R> = <<R as OntologyRegistry>::Pool as OntologyPool>::Axioms<'r, LoaderErrorOf<R>>;

pub trait OntologyRegistry: Send + Sync {
    type Pool: OntologyPool;
    type Loader: OntologyLoader;

    fn pool(&self) -> &Self::Pool;
    fn loader(&self) -> &Self::Loader;
    fn resolve(&self, root: &ImportIri)
        -> impl Future<Output = Result<Resolution<ContentOf<Self>>, RegistryErrorOf<Self>>> + Send;
    fn axioms<'r>(&'r self, handle: &'r OntologyHandle<ContentOf<Self>>)
        -> impl Future<Output = Result<PoolAxiomsOf<'r, Self>, RegistryErrorOf<Self>>> + Send
    { self.pool().axioms(self.loader(), handle) }
}
```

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
holds handles only, never axioms. Ontologies are identified by (ontology ID,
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

1. **Resolve.** The registry asks its loader to `locate` the root, `admit`s it
   to the pool, reads the header's imports, pins a version for each, and
   repeats for every import it has not seen. It feeds the edges to an
   `ImportGraphBuilder` and returns the `Resolution`. Only headers are read in
   full; bodies are streamed into the pool's storage during `admit`, so the pool
   can derive its `ContentId`.
2. **Load.** `admit` makes content resident. If the pool already holds that
   `ContentId` (another registry loaded the same content), nothing is stored
   twice.
3. **Stream.** Consumers call `axioms(handle)` and pull. Back-pressure is the
   stream's: the next axiom is produced only when the consumer asks.
4. **Evict.** In its own background work, the pool may evict any ontology that
   has no active stream. The handle stays valid; `residency` reports `Evicted`.
5. **Reload.** The next `axioms(handle)` reopens `handle.source()` through the
   caller's loader; the pool re-derives its `ContentId` and checks it.
6. **Release.** The consumer releases its pins with `release(self)`; `Drop`
   covers a forgotten pin.

### Stub summaries (extension point only)

A later version may let a pool attach small summary facts to a stub (for
example the declared entities and their kinds, or per-`AxiomKind` counts), so
that some checks can answer without reloading. No API exists for this yet.
Adding it would be an associated type on `OntologyPool` plus one method, and
would not change anything above.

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
            let axioms = registry.axioms(handle).await?;
            // observe each axiom; stop as soon as `check.is_decided()`
            check = check.observe_stream(handle, axioms).await?;
        }
    }
    check.finish().await.map_err(Into::into)
}
```

`observe_stream` is illustrative: the validator needs a method that feeds one
stream into an existing check without finishing it. Members of a cycle are
visited consecutively in the identity order above.

A check that needs a second look at an earlier ontology calls `axioms(handle)`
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
