//! The contracts can be implemented with plain `async fn`, and a generic
//! consumer's futures are `Send` so they can run on a multi-threaded executor.

#![allow(
    clippy::unused_async_trait_impl,
    reason = "the test proves implementors can write plain `async fn`"
)]

use std::{
    convert::Infallible,
    future::poll_fn,
    marker::PhantomData,
    pin::Pin,
    task::{Context, Poll},
};

use futures_core::Stream;
use iri_rfc3987::Iri;
use owl_structural_model::{
    Admission, ByteDigest, DeclarationContext, DeclarationFacts, DeclarationsOf, DigestAlgorithm,
    DocumentItem, DocumentLocation, DocumentSource, DocumentSummary, DocumentSyntax,
    FromFingerprint, ImportGraphBuilder, ImportIri, NoDeclarations, OntologyHandle, OntologyHeader,
    OntologyId, OntologyLoader, OntologyPin, OntologyPool, OntologyRegistry, OpenedDocument,
    PoolLoader, RegistryError, RegistryErrorOf, RegistryResult, Residency, Resolution,
    SourceFingerprint,
};

struct NoItems<E>(PhantomData<fn() -> E>);

impl<E> Stream for NoItems<E> {
    type Item = Result<DocumentItem, E>;

    fn poll_next(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        Poll::Ready(None)
    }
}

fn source() -> DocumentSource {
    let location = Iri::parse("file:///root.ofn").expect("valid").into();
    DocumentSource::new(DocumentLocation::new(location), DocumentSyntax::Functional)
}

fn handle() -> OntologyHandle<Content> {
    let id = OntologyId::named(
        Iri::parse("https://example.org/root")
            .expect("valid")
            .into(),
    );
    OntologyHandle::new(id, Content(7), source())
}

fn header() -> OntologyHeader {
    OntologyHeader::new(handle().id().clone(), Vec::new())
}

struct EmptyLoader;

impl OntologyLoader for EmptyLoader {
    type Error = Infallible;
    type Fingerprint = SourceFingerprint;
    type Declarations = DeclarationFacts;
    type Items<D: DeclarationContext + 'static> = NoItems<Infallible>;

    async fn locate(&self, _: &ImportIri) -> Result<Option<DocumentSource>, Infallible> {
        Ok(Some(source()))
    }

    async fn fingerprint(&self, _: &DocumentSource) -> Result<SourceFingerprint, Infallible> {
        Ok(ByteDigest::new(DigestAlgorithm::Blake3, [7; 32]).into())
    }

    async fn summarize(
        &self,
        _: &DocumentSource,
    ) -> Result<DocumentSummary<DeclarationFacts>, Infallible> {
        Ok(DocumentSummary::new(header(), DeclarationFacts::new()))
    }

    async fn open<D: DeclarationContext + 'static>(
        &self,
        _: &DocumentSource,
        declarations: D,
    ) -> Result<OpenedDocument<Self::Items<D>>, Infallible> {
        let _ = declarations;
        Ok(OpenedDocument::new(header(), NoItems(PhantomData)))
    }
}

#[derive(Debug, thiserror::Error)]
#[error("budget ledger unavailable")]
struct LedgerUnavailable;

struct FailingPin(OntologyHandle<Content>);

impl OntologyPin<Content> for FailingPin {
    type Error = LedgerUnavailable;

    fn handle(&self) -> &OntologyHandle<Content> {
        &self.0
    }

    async fn release(self) -> Result<(), LedgerUnavailable> {
        Err(LedgerUnavailable)
    }
}

struct MemoryPool;

/// The pool's content identity, derived from the stock byte fingerprint.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct Content(u64);

impl FromFingerprint<SourceFingerprint> for Content {
    fn from_fingerprint(fingerprint: &SourceFingerprint, _: &DocumentSource) -> Self {
        Self(u64::from(
            fingerprint.digest().map_or(0, |digest| digest.bytes()[0]),
        ))
    }
}

impl OntologyPool for MemoryPool {
    type ContentId = Content;
    type Items<'p, E>
        = NoItems<RegistryError<E, Content>>
    where
        E: 'p;
    type Pin = FailingPin;
    type StubDeclarations = DeclarationFacts;
    type Declarations = NoDeclarations;

    async fn admit<L: PoolLoader<Self>>(
        &self,
        loader: &L,
        source: DocumentSource,
    ) -> RegistryResult<Admission<FailingPin>, L::Error, Content> {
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
        let _stub: DeclarationFacts = L::stub_declarations(declarations);
        let handle = OntologyHandle::new(header.id().clone(), content, source);
        Ok(Admission::new(FailingPin(handle), header))
    }

    async fn declarations<'p, L: PoolLoader<Self>>(
        &'p self,
        _: &'p L,
        _: &'p [OntologyHandle<Content>],
    ) -> RegistryResult<NoDeclarations, L::Error, Content> {
        Ok(NoDeclarations)
    }

    async fn items<'p, L: PoolLoader<Self>>(
        &'p self,
        _: &'p L,
        _: &'p OntologyHandle<Content>,
        _: NoDeclarations,
    ) -> RegistryResult<Self::Items<'p, L::Error>, L::Error, Content> {
        Ok(NoItems(PhantomData))
    }

    fn residency(&self, _: &OntologyHandle<Content>) -> Residency {
        Residency::Resident
    }

    fn pin(&self, handle: &OntologyHandle<Content>) -> FailingPin {
        FailingPin(handle.clone())
    }
}

struct Session {
    pool: MemoryPool,
    loader: EmptyLoader,
}

impl OntologyRegistry for Session {
    type Pool = MemoryPool;
    type Loader = EmptyLoader;

    fn pool(&self) -> &MemoryPool {
        &self.pool
    }

    fn loader(&self) -> &EmptyLoader {
        &self.loader
    }

    async fn resolve(
        &self,
        root: &ImportIri,
    ) -> Result<Resolution<Content>, RegistryErrorOf<Self>> {
        if root.iri().as_str().ends_with("missing") {
            return Err(RegistryError::RootNotFound {
                root: Box::new(root.clone()),
            });
        }
        let admission = self.pool.admit(&self.loader, source()).await?;
        let (pin, _) = admission.into_parts();
        let resolution = ImportGraphBuilder::new(pin.handle()).build();
        pin.release().await.map_err(RegistryError::pool)?;
        Ok(resolution)
    }

    async fn declarations(
        &self,
        handle: &OntologyHandle<Content>,
    ) -> Result<DeclarationsOf<Self>, RegistryErrorOf<Self>> {
        if handle == &self::handle() {
            self.pool.declarations(&self.loader, &[]).await
        } else {
            Err(RegistryError::NotResolved {
                ontology: Box::new(handle.id().clone()),
            })
        }
    }
}

async fn count_closure<R: OntologyRegistry>(
    registry: &R,
    root: &ImportIri,
) -> Result<u64, RegistryErrorOf<R>> {
    let resolution = registry.resolve(root).await?;
    let mut count = 0;
    for component in resolution.graph().components_in_dependency_order() {
        for member in component.members() {
            let mut items = registry.items(member).await?;
            while let Some(item) = poll_fn(|cx| Pin::new(&mut items).poll_next(cx)).await {
                item?;
                count += 1;
            }
        }
    }
    Ok(count)
}

fn assert_send<T: Send>(value: T) -> T {
    value
}

fn session() -> Session {
    Session {
        pool: MemoryPool,
        loader: EmptyLoader,
    }
}

fn import(iri: &str) -> ImportIri {
    ImportIri::new(Iri::parse(iri).expect("valid").into())
}

#[tokio::test]
async fn a_generic_consumer_runs_and_its_future_is_send() {
    let session = session();
    let root = import("https://example.org/root");
    let failure = assert_send(count_closure(&session, &root))
        .await
        .expect_err("the failing pin's release is surfaced");
    let RegistryError::Pool(pool) = failure else {
        panic!("expected a pool failure, got {failure:?}");
    };
    assert!(pool.inner().is::<LedgerUnavailable>());
    assert_eq!(pool.to_string(), "budget ledger unavailable");
}

#[tokio::test]
async fn a_missing_root_is_not_a_missing_import() {
    let failure = session()
        .resolve(&import("https://example.org/missing"))
        .await
        .expect_err("no root");
    assert!(matches!(failure, RegistryError::RootNotFound { .. }));
    assert!(failure.to_string().contains("no document for root"));
}

#[tokio::test]
async fn an_unresolved_handle_has_no_declaration_context() {
    let other = OntologyHandle::new(handle().id().clone(), Content(2), source());
    let failure = session()
        .items(&other)
        .await
        .err()
        .expect("the handle was never resolved");
    assert!(matches!(failure, RegistryError::NotResolved { .. }));
}

#[tokio::test]
async fn a_pin_release_reports_its_own_typed_error() {
    let pin = MemoryPool.pin(&handle());
    let LedgerUnavailable = assert_send(pin.release()).await.expect_err("fails");
}
