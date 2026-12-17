# Ontology registry and ontology pool (design proposal)

Status: **proposal for owner review**. Nothing here is implemented.

Decided by the owner (2026-12-17):

- **Send futures.** Every trait future is `Send` (see "Why not plain `async fn`
  in the trait").
- **Content identity is an associated type of the pool**, with a stated
  contract (see `OntologyPool::ContentId`).

Everything else is a proposal; the open questions at the end are pending. The trait
and type signatures below were compile-checked as Rust 2024 in a scratch crate
outside this repository.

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

This proposal separates the two questions into two layers:

- An **`OntologyRegistry`** answers question 1. There is one per session,
  editor tab or validation run, and many may exist at the same time. It knows
  which ontologies and versions this session uses, how imports are resolved
  (catalogs, version IRIs), and the resulting import graph.
- An **`OntologyPool`** answers question 2. There is one per process, shared by
  all registries. It stores each ontology's axioms at most once, identified by a
  hash of its content. When memory is needed, it can *evict* an ontology and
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
| Traits and value types below | `owl-structural-model` (this crate), behind no feature flag |
| Reference implementation: in-process pool, catalog-based registry, codec-backed loaders behind features | new repository `owl-ontology-pool` |
| Legra implementation on content-addressed blocks | the Legra repository |

The traits are the whole contract: a third party must be able to write a
registry, pool or loader from this document and the rustdoc alone.

The Legra pool is implemented **alongside** the reference pool, not after it, so
that the traits are proven against Legra's content-addressed blocks before they
stabilize.

This crate stays dependency-light. The proposal adds exactly one dependency,
`futures-core` (for `Stream`). It adds no async runtime, no I/O, no clock and no
hashing implementation. `std::time::Duration` appears only as a value in an
error.

## Value types

All identifiers are newtypes with construction on the type. None of them is a
`String`.

```rust
/// The IRI an `Import(...)` directive names: an ontology IRI or a version IRI.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ImportIri(Iri<String>);
impl ImportIri {
    pub fn new(iri: Iri<String>) -> Self;
    pub fn iri(&self) -> &Iri<String>;
}

/// Where a loader fetches bytes from (file:, https:, a catalog-mapped IRI, a
/// block-store IRI). Distinct from the ontology IRI it may contain.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DocumentLocation(Iri<String>);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum DocumentSyntax { Functional, OwlXml, Manchester, RdfXml, Turtle, NTriples, Other }

/// A located document that a loader can open, and open again after eviction.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DocumentSource { location: DocumentLocation, syntax: DocumentSyntax }

/// What a loader reads before the axiom body: the declared identity and the
/// direct imports. Bounded by the number of declared imports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OntologyHeader { id: OntologyId, imports: Vec<ImportIri> }
impl OntologyHeader {
    pub fn id(&self) -> &OntologyId;
    pub fn imports(&self) -> impl ExactSizeIterator<Item = &ImportIri>;
}

/// The stub. Always valid, whether or not the axioms are resident. Cheap to
/// clone; carries everything needed to reload. `C` is the pool's `ContentId`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct OntologyHandle<C> { id: OntologyId, content: C, source: DocumentSource }
impl<C> OntologyHandle<C> {
    pub fn new(id: OntologyId, content: C, source: DocumentSource) -> Self;
    pub fn id(&self) -> &OntologyId;
    pub fn content(&self) -> &C;
    pub fn source(&self) -> &DocumentSource;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Residency { Resident, Evicted }
```

`OntologyId` is the existing type (ontology IRI plus optional version IRI). An
anonymous ontology can be a root but can never be the target of an import.

### Import graph

```rust
/// A strongly connected component of the import graph. A single member with no
/// self-import is an ordinary acyclic node; more than one member is a cycle.
pub struct ImportComponent<C> { members: Vec<OntologyHandle<C>> }
impl<C> ImportComponent<C> {
    pub fn members(&self) -> impl ExactSizeIterator<Item = &OntologyHandle<C>>;
    pub fn is_cycle(&self) -> bool;
}

/// The resolved import closure of one root, condensed into components.
pub struct ImportGraph<C> { root: OntologyHandle<C>, components: Vec<ImportComponent<C>> }
impl<C> ImportGraph<C> {
    pub fn root(&self) -> &OntologyHandle<C>;
    /// Imported components before their importers; the root's component last.
    pub fn components_in_dependency_order(&self) -> impl ExactSizeIterator<Item = &ImportComponent<C>>;
}
```

The graph holds handles, never axioms. Its size is the number of ontologies in
the closure, not the number of axioms; that is the one collection this design
materializes and it carries that bound in its documentation. The condensation
(Tarjan or equivalent) is pure and runtime-free, so a builder for `ImportGraph`
can live in this crate if the owner wants one shared implementation (see open
questions).

### Errors

```rust
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum RegistryError<E, C> {
    /// The loader failed; `E` is the loader's own typed error.
    Loader(#[source] E),
    /// No document could be located for an import.
    ImportNotFound { importer: OntologyId, import: ImportIri },
    /// A reload produced different content than the stub recorded. Raised by
    /// the pool, which owns reload verification.
    ContentChanged { source_doc: DocumentSource, expected: C, found: C },
    /// The pool reloaded one ontology so often that the run cannot progress.
    Thrashing { ontology: OntologyId, content: C, reloads: u32,
                window: Duration, load_time: Duration },
}
```

A missing import is an error value, distinct from a successful load, which is
the acceptance case COMPLETENESS.md already names.

## Traits

All three traits are `Send + Sync` and every returned future is `Send`
(**decided**). The trait declarations spell this out as
`-> impl Future<Output = ..> + Send`. Implementors may still write plain
`async fn` in their `impl` blocks; the compiler checks that each body's future
is `Send`. Return-position `impl Future` is not `dyn`-compatible; callers that
need dynamic dispatch can wrap a concrete type.

### Why not plain `async fn` in the trait

- A public trait with `async fn` gives callers no `Send` guarantee: generic code
  cannot spawn the future on a multi-threaded executor (rustc warns about this
  with `async_fn_in_trait`).
- `trait_variant::make` would generate the `Send` variant, but adds a
  proc-macro dependency to a crate that must stay dependency-light.
- Return-type notation (`R::resolve(..): Send`) would push the bound onto every
  caller's `where` clause instead of stating it once in the trait.

### OntologyLoader: bytes and syntax

```rust
pub trait OntologyLoader: Send + Sync {
    type Error: std::error::Error + Send + Sync + 'static;
    type Axioms: Stream<Item = Result<Axiom, Self::Error>> + Send + Unpin;

    /// Map an import IRI to a document: catalog lookup, version-IRI matching,
    /// location rewriting. `Ok(None)` means "no such document".
    fn locate(&self, import: &ImportIri)
        -> impl Future<Output = Result<Option<DocumentSource>, Self::Error>> + Send;

    /// Open a document: header first, then the axiom body as a stream.
    fn open(&self, source: &DocumentSource)
        -> impl Future<Output = Result<OpenedDocument<Self::Axioms>, Self::Error>> + Send;
}

pub struct OpenedDocument<S> { header: OntologyHeader, axioms: S }
impl<S> OpenedDocument<S> {
    pub fn new(header: OntologyHeader, axioms: S) -> Self;
    pub fn header(&self) -> &OntologyHeader;
    pub fn into_parts(self) -> (OntologyHeader, S);
}
```

A loader is where catalogs, file systems, HTTP, block stores and codecs plug
in. Syntaxes whose header can only be known after the body (for example RDF
documents that declare `owl:imports` late) are the loader's problem; it may
need two passes over the bytes, never a materialized body.

### OntologyPool: memory, once per process

```rust
pub trait OntologyPool: Send + Sync {
    /// DECIDED (owner, 2026-12-17). Contract: equal values guarantee identical
    /// axiom content; this is the pool's deduplication key.
    type ContentId: Clone + Eq + Ord + Hash + Debug + Send + Sync + 'static;

    type Axioms<'p, E>: Stream<Item = Result<Axiom, RegistryError<E, Self::ContentId>>> + Send + Unpin + 'p
    where Self: 'p, E: 'p;

    /// Load a document (or find it already present by content) and return a
    /// pin on its stub plus the header. Admitting identical content twice
    /// yields pins on equal handles and stores the axioms once.
    fn admit<L: OntologyLoader>(&self, loader: &L, source: DocumentSource)
        -> impl Future<Output = Result<(Self::Pin, OntologyHeader),
                                       RegistryError<L::Error, Self::ContentId>>> + Send;

    /// Stream the axioms behind a handle, reloading through `loader` and
    /// verifying the content if they were evicted.
    fn axioms<'p, L: OntologyLoader>(&'p self, loader: &'p L, handle: &'p OntologyHandle<Self::ContentId>)
        -> impl Future<Output = Result<Self::Axioms<'p, L::Error>,
                                       RegistryError<L::Error, Self::ContentId>>> + Send;

    /// A snapshot; it may change immediately after it is read.
    fn residency(&self, handle: &OntologyHandle<Self::ContentId>) -> Residency;

    /// Proposed (open question 3): the pin guard type.
    type Pin: OntologyPin<Self::ContentId>;

    /// Pin a handle the caller already holds. Synchronous bookkeeping only.
    fn pin(&self, handle: &OntologyHandle<Self::ContentId>) -> Self::Pin;
}

/// Proposed (open question 3): a pin keeps a handle known to the pool.
/// Releasing means **unpin only**, so `Drop` can always complete it.
pub trait OntologyPin<C>: Send + Sync {
    type Error: std::error::Error + Send + Sync + 'static;

    fn handle(&self) -> &OntologyHandle<C>;

    /// Explicit release: may do async work (flush stub summary facts, await
    /// the return of eviction budget) and surfaces its errors.
    fn release(self) -> impl Future<Output = Result<(), RegistryError<Self::Error, C>>> + Send
    where Self: Sized;
}
```

**Pin release (proposed, open question 3).** A pin has two ways to end:

- **`release(self)`** is the normal path. It consumes the guard, may await
  pool work and reports errors.
- **`Drop`** is the safety net. It does only synchronous, infallible,
  non-blocking bookkeeping, such as an atomic pin-count decrement. It never
  awaits, never blocks, never panics and is safe during unwinding.

This works because release semantics are *unpin only*. Eviction and other
async cleanup always run in the pool's own background work, never in `Drop`.
The reference pool counts pins released by `Drop`. In test builds such a pin
fails an assertion, consistent with the thrash panic in tests. In production
the pool only counts them.

**Why the identity belongs to the pool (decided).** Pools store content in
different ways, and the natural identity differs with them:

- The reference pool (`owl-ontology-pool`) hashes document bytes and uses a
  BLAKE3-256 newtype, `DocumentDigest`.
- Legra stores an ontology as a graph spread over many content-addressed
  blocks. Its natural identity is a commit or graph-root reference. Block CIDs
  deduplicate only within one workspace, so a fixed hash of document bytes
  cannot be Legra's key.

A fixed `[u8; 32]` in this crate would force one of the two to fake its
identity. Only the contract is fixed: equal `ContentId`s mean identical axiom
content. `Ord` is required so that `ContentId` can serve as the final
tie-breaker when members of an import cycle are ordered (open question 4). The
order of a `ContentId` has no meaning beyond being total and the same on every
machine. Because the pool defines the identity, it also verifies reloads and
raises `ContentChanged`.

The loader is passed per call rather than stored in the pool because different
registries resolve through different loaders while sharing one pool. Reload
verification is the pool's job: it compares the reloaded content against
`handle.content()` and fails with `ContentChanged` rather than silently serving
different axioms.

### OntologyRegistry: one session's view

```rust
pub type ContentOf<R> = <<R as OntologyRegistry>::Pool as OntologyPool>::ContentId;
pub type LoaderError<R> = <<R as OntologyRegistry>::Loader as OntologyLoader>::Error;
pub type RegistryErrorOf<R> = RegistryError<LoaderError<R>, ContentOf<R>>;
pub type PoolAxioms<'r, R> = <<R as OntologyRegistry>::Pool as OntologyPool>::Axioms<'r, LoaderError<R>>;

pub trait OntologyRegistry: Send + Sync {
    type Pool: OntologyPool;
    type Loader: OntologyLoader;

    fn pool(&self) -> &Self::Pool;
    fn loader(&self) -> &Self::Loader;

    /// Resolve the imports closure of `root` into a condensed import graph,
    /// admitting each document to the pool. Cycles are allowed.
    fn resolve(&self, root: &ImportIri)
        -> impl Future<Output = Result<ImportGraph<ContentOf<Self>>, RegistryErrorOf<Self>>> + Send;

    /// Stream one ontology's axioms (provided method: delegates to the pool).
    fn axioms<'r>(&'r self, handle: &'r OntologyHandle<ContentOf<Self>>)
        -> impl Future<Output = Result<PoolAxioms<'r, Self>, RegistryErrorOf<Self>>> + Send
    {
        self.pool().axioms(self.loader(), handle)
    }
}
```

## Lifecycle

1. **Resolve.** The registry asks its loader to `locate` the root, `admit`s it
   to the pool, reads the header's imports and repeats for each import it has
   not seen. It records edges by handle and condenses the result into an
   `ImportGraph`. Only headers are read in full; bodies are streamed into the
   pool's own storage during `admit`, so the pool can derive its `ContentId`.
2. **Load.** `admit` makes content resident. If the pool's `ContentId` is already in
   the pool (another registry loaded the same bytes), nothing is stored twice.
3. **Stream.** Consumers call `axioms(handle)` and pull. Back-pressure is the
   stream's: the next axiom is produced only when the consumer asks.
4. **Evict.** The pool may evict, in its own background work, any ontology
   that has no active stream. The
   handle stays valid; `residency` reports `Evicted`.
5. **Reload.** The next `axioms(handle)` reopens `handle.source()` through the
   caller's loader; the pool re-derives its `ContentId` and checks it.

### Stub summaries (extension point only)

A later version may let a pool attach small summary facts to a stub (for
example the declared entities and their kinds, or per-`AxiomKind` counts) so
that some checks can answer without reloading. This proposal reserves the idea
and adds no API for it; adding it would be an associated type on
`OntologyPool` plus one method, and would not change anything above.

## Driving a closure scan in dependency order

`owl-profile-validator`'s `ClosureCheck::scan` already consumes any
`Stream<Item = Result<Item, E>>` with back-pressure and cooperative yields.
A consumer visits the closure one component at a time, imported ontologies
first, so an ontology is read while its dependents still need it and is free to
be evicted once its component is done:

```rust
async fn scan_closure<R, C>(registry: &R, root: &ImportIri, mut check: C)
    -> Result<Option<C::Violation>, ScanFailure<R, C>>
where R: OntologyRegistry, C: ClosureCheck<ScopedAxiom>
{
    let graph = registry.resolve(root).await?;
    for component in graph.components_in_dependency_order() {
        for handle in component.members() {
            let axioms = registry.axioms(handle).await?;
            // observe each axiom; stop as soon as `check.is_decided()`
            check = check.observe_stream(handle, axioms).await?;
        }
        // nothing from this component is retained by the consumer
    }
    check.finish().await.map_err(Into::into)
}
```

`observe_stream` is illustrative: the validator would grow a method that feeds
one stream into an existing check without finishing it, or chain the streams
itself. Members of one cycle are visited consecutively; their internal order
is the registry's choice and must be deterministic for a given graph.

A check that needs a second look at an earlier ontology simply calls
`axioms(handle)` again. That may reload, which is allowed; doing it in a tight
loop is what thrash detection is for.

## Thrash detection contract

Thrashing means the pool spends its time reloading instead of serving. The
contract every pool implementation must meet:

- A pool tracks, per `ContentId`, its reloads and the measured duration of the
  most recent load.
- When the reloads of one ontology within a sliding window exceed a threshold
  that is defined **relative to that ontology's load time** (so a 2 ms
  vocabulary and a 40 s upper ontology are judged fairly), the pool fails the
  call with `RegistryError::Thrashing { .. }`. The illustrative scale is 1000
  reloads of one ontology within 5 s.
- There is no user-facing knob. The constants are part of the implementation,
  documented, and covered by tests.
- `Thrashing` is fatal to the run that observed it. Callers must not retry it;
  the run ends with this typed error.
- Test builds of the reference implementation panic at the detection point
  (with the same fields in the message) so that tests cannot mask a thrash.
  Production builds never panic; they return the error.

Loading in dependency order is the primary defence; thrash detection is the
backstop that turns a pathological access pattern into a clear failure instead
of a run that never ends.

## Deliberately out of scope

- Any implementation: pool storage, eviction policy, catalogs, codecs, hashing.
- Writing ontologies back, applying `OntologyPatch` to stored ontologies, change
  events and undo. These are a later layer on top of the registry.
- What a `ContentId` is made of. Each pool defines it under the stated contract.
- OWL semantics: profile checks, reasoning, RDF mapping.
- Network policy, authentication, caching headers.
- Dynamic dispatch (`dyn OntologyRegistry`).

## Open questions for the owner

Each question carries a recommended answer. All are pending owner approval.

1. **Import graph builder in this crate?** The SCC condensation is pure.
   *Recommended: yes*, ship one `ImportGraph` builder here so implementations
   do not each rewrite it.
2. **Loader error generic or closed?** *Recommended: keep the generic*
   `RegistryError<E, C>`, so loader errors stay typed end to end.
3. **Release semantics.** *Recommended: both*, as a pin guard (`OntologyPin`)
   with explicit async `release(self)` and a synchronous `Drop` safety net;
   see "Pin release" above. The handle stays a plain value inside the guard.
4. **Order inside a cycle.** An ontology IRI alone is not unique: two
   versions or copies of one ontology can come from different directories,
   either without a version IRI or with the same version IRI and different
   content. *Recommended: deterministic order by (ontology IRI, version IRI
   with `None` first, `ContentId`)*. This contract requires that order; the
   OWL specification does not. `DocumentSource` or location is never a
   tie-breaker, because it depends on the machine and would make the order
   differ across machines and CI. This is why `ContentId` must be `Ord`.
5. **Thrash rule.** *Recommended: thrashing is reload time for one ontology
   exceeding a fixed fraction of wall time within a window*, the window scaled
   automatically from that ontology's measured load time; no knob. The
   1000-reloads-in-5-s figure stays as the illustrative scale.
6. **Version resolution.** *Recommended: the registry must always pin a
   version*; the loader never chooses silently among several. *Also
   recommended*: when one closure still contains two different contents or
   versions of the same ontology IRI, `resolve` reports a typed, non-fatal
   diagnostic (for example `RegistryDiagnostic::DivergentOntology { ontology_iri,
   versions }` naming each `(version IRI, ContentId)`) alongside the
   `ImportGraph`. The run continues. The caller decides whether to pin and
   resolve again.
7. **Anonymous ontologies.** *Recommended: yes*, roots only, never import
   targets (matching OWL 2), with no extra key type.

## Proposed wording changes (not applied)

These edits make the documents agree with the boundary change once the owner
approves this proposal.

### README.md

In "What it provides", add after the `OntologyPatch` bullet:

> - `OntologyRegistry`, `OntologyPool` and `OntologyLoader` define the
>   asynchronous contracts for import resolution and shared, evictable axiom
>   storage. `OntologyHandle`, `ImportIri` and `ImportGraph` are their value
>   types; each pool defines its own content identity. The crate defines these contracts only; see
>   [the registry design](docs/ontology-registry.md).

Replace "It does not parse files, perform I/O, access a graph store, run a
reasoner, or choose an application-specific profile." with:

> It does not parse files, perform I/O, access a graph store, run a reasoner,
> or choose an application-specific profile. Its registry and pool traits
> describe those services without implementing them; implementations live in
> `owl-ontology-pool` and in applications.

### COMPLETENESS.md

Add a table row after "Ontology identity and changes":

> | Ontology management contracts | `OntologyRegistry`, `OntologyPool`, `OntologyLoader` traits; handle, content and import-graph values. Contracts only | Trait-conformance tests in `owl-ontology-pool` and the Legra pool |

In the Java OWLAPI inventory, replace the `OWLOntologyManager` row's text with:

> This crate defines the contracts: `OntologyLoader` locates and decodes
> documents, `OntologyRegistry` resolves imports (catalogs, version IRIs,
> cycles) into an `ImportGraph`, and `OntologyPool` shares and evicts axioms
> by content. `owl-ontology-pool` owns the reference implementation and the
> first acceptance case: resolve a versioned import through a caller-provided
> loader, handle a cycle and distinguish a missing import (`ImportNotFound`)
> from a successful load. Saving documents remains unassigned.

In "Responsibilities outside this model", add:

> - Implementing ontology loading, import resolution and axiom storage. The
>   model defines their traits; it performs no I/O and holds no runtime.

### ECOSYSTEM.md

Add a table row:

> | Ontology loading, import resolution and shared axiom storage | Contracts in [owl-structural-model](docs/ontology-registry.md); reference implementation in owl-ontology-pool |

In "Building ontology tools", replace "This map does not assign unimplemented
services to the structural model." with:

> Import resolution and ontology management are specified as traits in the
> structural model and implemented elsewhere; the other services are not
> assigned to it.
