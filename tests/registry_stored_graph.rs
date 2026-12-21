//! A second kind of implementation fits the contracts: ontologies that are
//! graphs in a store, identified by a composite storage reference, whose
//! declarations are looked up in the store instead of held in memory.
//!
//! Everything here is written with plain `async fn`, and the test proves
//! the resulting futures are `Send`. The "store" is a small in-memory fake
//! behind an asynchronous interface; what matters is which values the
//! contracts make an implementation keep.

#![allow(
    clippy::unused_async_trait_impl,
    reason = "the test proves implementors can write plain `async fn`"
)]

use std::{
    collections::BTreeMap,
    convert::Infallible,
    future::poll_fn,
    pin::Pin,
    sync::Arc,
    task::{Context, Poll},
};

use futures_core::Stream;
use iri_rfc3987::Iri;
use owl_structural_model::{
    Admission, Axiom, DeclarationContext, DeclarationLookupError, DeclarationsOf, DocumentItem,
    DocumentLocation, DocumentSource, DocumentSummary, DocumentSyntax, Entity, EntityKind,
    EntityKinds, ImportGraphBuilder, ImportIri, OntologyHandle, OntologyHeader, OntologyId,
    OntologyLoader, OntologyPin, OntologyPool, OntologyRegistry, OpenedDocument, PoolLoader,
    RegistryError, RegistryErrorOf, RegistryResult, Residency, Resolution,
};

fn iri(value: &str) -> Iri<String> {
    Iri::parse(value).expect("valid").into()
}

/// A commit of the store.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct CommitId([u8; 36]);

/// A named graph of the store.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct GraphId([u8; 32]);

/// The composite content identity: one graph at one immutable commit. It
/// is larger than any 32-byte digest and is used as it is, both as the
/// loader's fingerprint and as the pool's content identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct GraphAtCommit {
    commit: CommitId,
    graph: GraphId,
}

/// The store: answers one lookup at a time, asynchronously.
#[derive(Debug, Default)]
struct Store {
    // bounded: test data.
    types: BTreeMap<(GraphId, Iri<String>), EntityKinds>,
}

impl Store {
    async fn declared_kinds(&self, graph: GraphId, entity: &Iri<String>) -> EntityKinds {
        // A real store suspends here; so does the fake.
        tokio::task::yield_now().await;
        self.types
            .get(&(graph, entity.clone()))
            .copied()
            .unwrap_or_default()
    }
}

/// The declarations of one stored graph: a reference to the store and the
/// graph's identity. Its size does not depend on the graph.
#[derive(Debug, Clone)]
struct StoredDeclarations {
    store: Arc<Store>,
    content: GraphAtCommit,
}

impl DeclarationContext for StoredDeclarations {
    async fn declared_kinds(
        &self,
        entity: &Iri<String>,
    ) -> Result<EntityKinds, DeclarationLookupError> {
        Ok(self.store.declared_kinds(self.content.graph, entity).await)
    }
}

/// The declarations of a scope of stored graphs: one lookup per graph.
#[derive(Debug, Clone)]
struct ScopeOfGraphs(Arc<[StoredDeclarations]>);

impl DeclarationContext for ScopeOfGraphs {
    async fn declared_kinds(
        &self,
        entity: &Iri<String>,
    ) -> Result<EntityKinds, DeclarationLookupError> {
        let mut kinds = EntityKinds::empty();
        for graph in self.0.iter() {
            kinds = kinds.union(graph.declared_kinds(entity).await?);
        }
        Ok(kinds)
    }
}

/// A body that yields one declaration when its context declares the
/// probed IRI as a class: the lookup runs when the consumer pulls.
struct Probe(Option<Pin<Box<dyn Future<Output = Option<DocumentItem>> + Send>>>);

impl Probe {
    fn new<D: DeclarationContext + 'static>(declarations: D, probe: Iri<String>) -> Self {
        Self(Some(Box::pin(async move {
            let kinds = declarations.declared_kinds(&probe).await.ok()?;
            kinds
                .contains(EntityKind::Class)
                .then(|| Axiom::declaration(Entity::class(probe)).into())
        })))
    }
}

impl Stream for Probe {
    type Item = Result<DocumentItem, Infallible>;

    fn poll_next(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        let Some(lookup) = &mut self.0 else {
            return Poll::Ready(None);
        };
        let Poll::Ready(item) = lookup.as_mut().poll(context) else {
            return Poll::Pending;
        };
        self.0 = None;
        Poll::Ready(item.map(Ok))
    }
}

struct GraphLoader {
    store: Arc<Store>,
    commit: CommitId,
}

impl GraphLoader {
    fn graph_of(source: &DocumentSource) -> GraphId {
        let mut graph = [0; 32];
        let name = source.location().iri().as_str().as_bytes();
        graph[0] = name[name.len() - 1];
        GraphId(graph)
    }

    fn header(source: &DocumentSource) -> OntologyHeader {
        OntologyHeader::new(
            OntologyId::named(source.location().iri().clone()),
            Vec::new(),
        )
    }
}

impl OntologyLoader for GraphLoader {
    type Error = Infallible;
    type Fingerprint = GraphAtCommit;
    type Declarations = StoredDeclarations;
    type Items<D: DeclarationContext + 'static> = Probe;

    async fn locate(&self, import: &ImportIri) -> Result<Option<DocumentSource>, Infallible> {
        let location = DocumentLocation::new(import.iri().clone());
        Ok(Some(DocumentSource::new(
            location,
            DocumentSyntax::StoredGraph,
        )))
    }

    async fn fingerprint(&self, source: &DocumentSource) -> Result<GraphAtCommit, Infallible> {
        Ok(GraphAtCommit {
            commit: self.commit,
            graph: Self::graph_of(source),
        })
    }

    async fn summarize(
        &self,
        source: &DocumentSource,
    ) -> Result<DocumentSummary<StoredDeclarations>, Infallible> {
        let content = self.fingerprint(source).await?;
        let declarations = StoredDeclarations {
            store: Arc::clone(&self.store),
            content,
        };
        Ok(DocumentSummary::new(Self::header(source), declarations))
    }

    async fn open<D: DeclarationContext + 'static>(
        &self,
        source: &DocumentSource,
        declarations: D,
    ) -> Result<OpenedDocument<Self::Items<D>>, Infallible> {
        let body = Probe::new(declarations, iri("https://example.org/Party"));
        Ok(OpenedDocument::new(Self::header(source), body))
    }
}

struct GraphPin(OntologyHandle<GraphAtCommit>);

impl OntologyPin<GraphAtCommit> for GraphPin {
    type Error = Infallible;

    fn handle(&self) -> &OntologyHandle<GraphAtCommit> {
        &self.0
    }

    async fn release(self) -> Result<(), Infallible> {
        Ok(())
    }
}

/// A pool whose stubs hold a storage reference per graph and nothing that
/// grows with the graph.
#[derive(Default)]
struct GraphPool {
    // bounded: one small stub per admitted graph.
    stubs: std::sync::Mutex<BTreeMap<GraphAtCommit, StoredDeclarations>>,
}

struct Body<'p, L: OntologyLoader>(L::Items<ScopeOfGraphs>, std::marker::PhantomData<&'p ()>);

impl<L: OntologyLoader> Stream for Body<'_, L> {
    type Item = Result<DocumentItem, RegistryError<L::Error, GraphAtCommit>>;

    fn poll_next(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        Pin::new(&mut self.0)
            .poll_next(context)
            .map(|item| item.map(|item| item.map_err(RegistryError::Source)))
    }
}

impl OntologyPool for GraphPool {
    type ContentId = GraphAtCommit;
    type StubDeclarations = StoredDeclarations;
    type Declarations = ScopeOfGraphs;
    type Items<'p, E>
        = Pin<
        Box<dyn Stream<Item = Result<DocumentItem, RegistryError<E, GraphAtCommit>>> + Send + 'p>,
    >
    where
        E: 'p;
    type Pin = GraphPin;

    async fn admit<L: PoolLoader<Self>>(
        &self,
        loader: &L,
        source: DocumentSource,
    ) -> RegistryResult<Admission<GraphPin>, L::Error, GraphAtCommit> {
        let fingerprint = loader
            .fingerprint(&source)
            .await
            .map_err(RegistryError::Source)?;
        let content = L::content_id(&fingerprint, &source);
        let (header, declarations) = loader
            .summarize(&source)
            .await
            .map_err(RegistryError::Source)?
            .into_parts();
        self.stubs
            .lock()
            .expect("not poisoned")
            .insert(content, L::stub_declarations(declarations));
        let handle = OntologyHandle::new(header.id().clone(), content, source);
        Ok(Admission::new(GraphPin(handle), header))
    }

    async fn declarations<'p, L: PoolLoader<Self>>(
        &'p self,
        _: &'p L,
        scope: &'p [OntologyHandle<GraphAtCommit>],
    ) -> RegistryResult<ScopeOfGraphs, L::Error, GraphAtCommit> {
        let stubs = self.stubs.lock().expect("not poisoned");
        scope
            .iter()
            .map(|handle| {
                stubs
                    .get(handle.content())
                    .cloned()
                    .ok_or_else(|| RegistryError::NotAdmitted {
                        ontology: Box::new(handle.id().clone()),
                        content: *handle.content(),
                    })
            })
            .collect::<Result<_, _>>()
            .map(ScopeOfGraphs)
    }

    async fn items<'p, L: PoolLoader<Self>>(
        &'p self,
        loader: &'p L,
        handle: &'p OntologyHandle<GraphAtCommit>,
        declarations: ScopeOfGraphs,
    ) -> RegistryResult<Self::Items<'p, L::Error>, L::Error, GraphAtCommit> {
        let (_, items) = loader
            .open(handle.source(), declarations)
            .await
            .map_err(RegistryError::Source)?
            .into_parts();
        Ok(Box::pin(Body::<L>(items, std::marker::PhantomData)))
    }

    fn residency(&self, _: &OntologyHandle<GraphAtCommit>) -> Residency {
        Residency::Evicted
    }

    fn pin(&self, handle: &OntologyHandle<GraphAtCommit>) -> GraphPin {
        GraphPin(handle.clone())
    }
}

/// A session over one root graph that imports one other graph.
struct Session {
    pool: GraphPool,
    loader: GraphLoader,
    // bounded: the imports closure of the root, without the root.
    imported: std::sync::Mutex<Vec<OntologyHandle<GraphAtCommit>>>,
}

impl OntologyRegistry for Session {
    type Pool = GraphPool;
    type Loader = GraphLoader;

    fn pool(&self) -> &GraphPool {
        &self.pool
    }

    fn loader(&self) -> &GraphLoader {
        &self.loader
    }

    async fn resolve(
        &self,
        root: &ImportIri,
    ) -> Result<Resolution<GraphAtCommit>, RegistryErrorOf<Self>> {
        let mut handles = Vec::new();
        for import in [root.clone(), import("https://example.org/b")] {
            let source = self.loader.locate(&import).await.expect("infallible");
            let admission = self
                .pool
                .admit(&self.loader, source.expect("located"))
                .await?;
            let (pin, _) = admission.into_parts();
            handles.push(pin.handle().clone());
            pin.release().await.map_err(RegistryError::pool)?;
        }
        let mut builder = ImportGraphBuilder::new(&handles[0]);
        builder.add_import(&handles[0], &handles[1])?;
        *self.imported.lock().expect("not poisoned") = handles.split_off(1);
        Ok(builder.build())
    }

    async fn declarations(
        &self,
        _: &OntologyHandle<GraphAtCommit>,
    ) -> Result<DeclarationsOf<Self>, RegistryErrorOf<Self>> {
        let scope = self.imported.lock().expect("not poisoned").clone();
        self.pool.declarations(&self.loader, &scope).await
    }
}

fn import(value: &str) -> ImportIri {
    ImportIri::new(iri(value))
}

fn assert_send<T: Send>(value: T) -> T {
    value
}

fn session() -> Session {
    let mut store = Store::default();
    let mut imported = [0; 32];
    imported[0] = b'b';
    store.types.insert(
        (GraphId(imported), iri("https://example.org/Party")),
        EntityKinds::empty().with(EntityKind::Class),
    );
    Session {
        pool: GraphPool::default(),
        loader: GraphLoader {
            store: Arc::new(store),
            commit: CommitId([9; 36]),
        },
        imported: std::sync::Mutex::default(),
    }
}

async fn axioms_of_root<R: OntologyRegistry>(
    registry: &R,
    root: &ImportIri,
) -> Result<usize, RegistryErrorOf<R>> {
    let resolution = registry.resolve(root).await?;
    let root = resolution
        .graph()
        .root_component()
        .members()
        .next()
        .expect("a root");
    let mut items = registry.items(root).await?;
    let mut count = 0;
    while let Some(item) = poll_fn(|context| Pin::new(&mut items).poll_next(context)).await {
        count += usize::from(item?.as_axiom().is_some());
    }
    Ok(count)
}

#[tokio::test]
async fn a_stored_graph_is_typed_from_declarations_looked_up_in_the_store() {
    let session = session();
    let root = import("https://example.org/a");
    let count = assert_send(axioms_of_root(&session, &root))
        .await
        .expect("resolves");
    assert_eq!(count, 1, "the imported graph declares the probed class");
}

#[tokio::test]
async fn a_stub_keeps_a_storage_reference_and_the_composite_identity_is_used_as_it_is() {
    let session = session();
    let resolution = session
        .resolve(&import("https://example.org/a"))
        .await
        .expect("resolves");
    let root = resolution
        .graph()
        .root_component()
        .members()
        .next()
        .expect("a root")
        .clone();
    assert_eq!(root.content().commit, CommitId([9; 36]));
    assert_eq!(root.source().syntax(), DocumentSyntax::StoredGraph);
    assert!(size_of::<GraphAtCommit>() > 32);
    // Errors box what is large, so results stay small with a composite
    // identity too (Clippy's `result_large_err` limit is 128 bytes).
    assert!(size_of::<RegistryError<Infallible, GraphAtCommit>>() <= 128);
    // The stub's declarations are a reference: a pointer and the identity.
    assert!(size_of::<StoredDeclarations>() <= 96);
}

#[tokio::test]
async fn a_scope_naming_a_graph_the_pool_never_admitted_is_refused() {
    let session = session();
    let stranger = OntologyHandle::new(
        OntologyId::named(iri("https://example.org/z")),
        GraphAtCommit {
            commit: CommitId([1; 36]),
            graph: GraphId([1; 32]),
        },
        DocumentSource::new(
            DocumentLocation::new(iri("https://example.org/z")),
            DocumentSyntax::StoredGraph,
        ),
    );
    let failure = session
        .pool
        .declarations(&session.loader, std::slice::from_ref(&stranger))
        .await
        .expect_err("never admitted");
    assert!(matches!(failure, RegistryError::NotAdmitted { .. }));
}
