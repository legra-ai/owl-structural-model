# Ontology registry and ontology pool (design proposal)

Status: **proposal for owner review**. Nothing here is implemented. The trait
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
| Identity | `OntologyId` (IRI + optional version IRI), `ImportIri` | `ContentId` (content hash) |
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

This crate stays dependency-light. The proposal adds exactly one dependency,
`futures-core` (for `Stream`). It adds no async runtime, no I/O, no clock and no
hashing implementation. `std::time::Duration` appears only as a value in an
error.

## Value types

All identifiers are newtypes with construction on the type. None of them is a
`String`.

```rust
/// Digest of an ontology document's axiom content. The pool decides the hash
/// function (BLAKE3-256 is recommended); the model only carries the bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ContentId([u8; 32]);
impl ContentId {
    pub const fn from_digest(digest: [u8; 32]) -> Self;
    pub const fn digest(&self) -> &[u8; 32];
}   // + Display (lowercase hex)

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
/// clone; carries everything needed to reload and verify.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct OntologyHandle { id: OntologyId, content: ContentId, source: DocumentSource }
impl OntologyHandle {
    pub fn id(&self) -> &OntologyId;
    pub fn content(&self) -> ContentId;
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
pub struct ImportComponent { members: Vec<OntologyHandle> }
impl ImportComponent {
    pub fn members(&self) -> impl ExactSizeIterator<Item = &OntologyHandle>;
    pub fn is_cycle(&self) -> bool;
}

/// The resolved import closure of one root, condensed into components.
pub struct ImportGraph { root: OntologyHandle, components: Vec<ImportComponent> }
impl ImportGraph {
    pub fn root(&self) -> &OntologyHandle;
    /// Imported components before their importers; the root's component last.
    pub fn components_in_dependency_order(&self) -> impl ExactSizeIterator<Item = &ImportComponent>;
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
pub enum RegistryError<E> {
    /// The loader failed; `E` is the loader's own typed error.
    Loader(#[source] E),
    /// No document could be located for an import.
    ImportNotFound { importer: OntologyId, import: ImportIri },
    /// A reload produced different content than the stub recorded.
    ContentChanged { source_doc: DocumentSource, expected: ContentId, found: ContentId },
    /// The pool reloaded one ontology so often that the run cannot progress.
    Thrashing { ontology: OntologyId, content: ContentId, reloads: u32,
                window: Duration, load_time: Duration },
}
```

A missing import is an error value, distinct from a successful load, which is
the acceptance case COMPLETENESS.md already names.

## Traits

All three traits are `Send + Sync` and every returned future is `Send`. This
lets the reference implementation and Legra's run work on a multi-threaded
executor (Tokio) without boxing. A single-threaded implementation pays nothing
extra in practice. Traits use return-position `impl Future` (stable since Rust
1.75), so they are not `dyn`-compatible; callers that need dynamic dispatch can
wrap a concrete type.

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
    type Axioms<'p, E>: Stream<Item = Result<Axiom, RegistryError<E>>> + Send + Unpin + 'p
    where Self: 'p, E: 'p;

    /// Load a document (or find it already present by content) and return its
    /// stub plus header. Admitting identical content twice returns equal handles
    /// and stores the axioms once.
    fn admit<L: OntologyLoader>(&self, loader: &L, source: DocumentSource)
        -> impl Future<Output = Result<(OntologyHandle, OntologyHeader), RegistryError<L::Error>>> + Send;

    /// Stream the axioms behind a handle, reloading through `loader` if they
    /// were evicted. The stream is pulled; nothing is buffered beyond what the
    /// implementation's own storage needs.
    fn axioms<'p, L: OntologyLoader>(&'p self, loader: &'p L, handle: &'p OntologyHandle)
        -> impl Future<Output = Result<Self::Axioms<'p, L::Error>, RegistryError<L::Error>>> + Send;

    /// A snapshot; it may change immediately after it is read.
    fn residency(&self, handle: &OntologyHandle) -> Residency;

    /// The caller no longer needs this handle. When no registry holds it, the
    /// pool may drop even the stub.
    fn release(&self, handle: &OntologyHandle);
}
```

The loader is passed per call rather than stored in the pool because different
registries resolve through different loaders while sharing one pool. Reload
verifies the reloaded content against `handle.content()` and fails with
`ContentChanged` rather than silently serving different axioms.

### OntologyRegistry: one session's view

```rust
pub trait OntologyRegistry: Send + Sync {
    type Pool: OntologyPool;
    type Loader: OntologyLoader;

    fn pool(&self) -> &Self::Pool;
    fn loader(&self) -> &Self::Loader;

    /// Resolve the imports closure of `root` into a condensed import graph,
    /// admitting each document to the pool. Cycles are allowed.
    fn resolve(&self, root: &ImportIri)
        -> impl Future<Output = Result<ImportGraph, RegistryError<LoaderError<Self>>>> + Send;

    /// Stream one ontology's axioms (provided method: delegates to the pool).
    fn axioms<'r>(&'r self, handle: &'r OntologyHandle)
        -> impl Future<Output = Result<PoolAxioms<'r, Self>, RegistryError<LoaderError<Self>>>> + Send
    {
        self.pool().axioms(self.loader(), handle)
    }
}
// LoaderError<R> = <R::Loader as OntologyLoader>::Error
// PoolAxioms<'r, R> = <R::Pool as OntologyPool>::Axioms<'r, LoaderError<R>>
```

(The two aliases are written out in full in the compiled signatures.)

## Lifecycle

1. **Resolve.** The registry asks its loader to `locate` the root, `admit`s it
   to the pool, reads the header's imports and repeats for each import it has
   not seen. It records edges by handle and condenses the result into an
   `ImportGraph`. Only headers are read in full; bodies are streamed into the
   pool's own storage during `admit`, so the pool can compute the `ContentId`.
2. **Load.** `admit` makes content resident. If the `ContentId` is already in
   the pool (another registry loaded the same bytes), nothing is stored twice.
3. **Stream.** Consumers call `axioms(handle)` and pull. Back-pressure is the
   stream's: the next axiom is produced only when the consumer asks.
4. **Evict.** The pool may evict any ontology that has no active stream. The
   handle stays valid; `residency` reports `Evicted`.
5. **Reload.** The next `axioms(handle)` reopens `handle.source()` through the
   caller's loader, re-derives the content hash and checks it.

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
- Canonical content hashing rules (which bytes are hashed). The pool owns them;
  the model only carries the digest.
- OWL semantics: profile checks, reasoning, RDF mapping.
- Network policy, authentication, caching headers.
- Dynamic dispatch (`dyn OntologyRegistry`).

## Open questions for the owner

1. **Content hash basis.** Is `ContentId` the hash of the document bytes, or of
   a canonical encoding of the axioms? Bytes are cheaper; axioms make two
   syntaxes of the same ontology share memory. Fixed 32-byte digest acceptable?
2. **Import graph builder in this crate?** The SCC condensation is pure. Shipping
   one `ImportGraph::builder()` here avoids every implementation rewriting it,
   at the cost of more code in a "values only" crate.
3. **Loader error generic vs boxed.** `RegistryError<E>` keeps loader errors
   typed but makes every signature carry `E`. Alternative: a closed
   `LoaderError` enum in this crate. The draft chooses the generic.
4. **Release semantics.** Explicit `release(&handle)` versus a guard type whose
   `Drop` releases. A guard is harder to misuse but makes `OntologyHandle` no
   longer a plain value.
5. **Order inside a cycle.** Should the contract mandate an order (for example
   by `OntologyId`) or only require determinism?
6. **Thrash constants.** Confirm "1000 reloads in 5 s" as the illustrative
   scale, and the rule shape: count threshold scaled by load time over a fixed
   window, or "reload time exceeds a fraction of wall time".
7. **Version resolution policy.** When an import names an ontology IRI and
   several versions are available, is "the registry's pinned version, else the
   loader's choice" right, or must the registry always pin explicitly?
8. **Anonymous roots.** Is it acceptable that anonymous ontologies can be roots
   but never import targets (matching OWL 2), with no extra key type?

## Proposed wording changes (not applied)

These edits make the documents agree with the boundary change once the owner
approves this proposal.

### README.md

In "What it provides", add after the `OntologyPatch` bullet:

> - `OntologyRegistry`, `OntologyPool` and `OntologyLoader` define the
>   asynchronous contracts for import resolution and shared, evictable axiom
>   storage. `OntologyHandle`, `ContentId`, `ImportIri` and `ImportGraph` are
>   their value types. The crate defines these contracts only; see
>   [the registry design](docs/ontology-registry.md).

Replace "It does not parse files, perform I/O, access a graph store, run a
reasoner, or choose an application-specific profile." with:

> It does not parse files, perform I/O, access a graph store, run a reasoner,
> or choose an application-specific profile. Its registry and pool traits
> describe those services without implementing them; implementations live in
> `owl-ontology-pool` and in applications.

### COMPLETENESS.md

Add a table row after "Ontology identity and changes":

> | Ontology management contracts | `OntologyRegistry`, `OntologyPool`, `OntologyLoader` traits; handle, content and import-graph values. Contracts only | Trait-conformance tests in `owl-ontology-pool` |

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
