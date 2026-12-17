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
    Admission, Axiom, ByteDigest, DeclarationContext, DeclarationFacts, DeclarationsOf,
    DigestAlgorithm, DocumentLocation, DocumentSource, DocumentSummary, DocumentSyntax,
    ImportGraphBuilder, ImportIri, NoDeclarations, OntologyHandle, OntologyHeader, OntologyId,
    OntologyLoader, OntologyPin, OntologyPool, OntologyRegistry, OpenedDocument, RegistryError,
    RegistryErrorOf, RegistryResult, Residency, Resolution, SourceFingerprint,
};

struct NoAxioms<E>(PhantomData<fn() -> E>);

impl<E> Stream for NoAxioms<E> {
    type Item = Result<Axiom, E>;

    fn poll_next(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        Poll::Ready(None)
    }
}

fn source() -> DocumentSource {
    let location = Iri::parse("file:///root.ofn").expect("valid").into();
    DocumentSource::new(DocumentLocation::new(location), DocumentSyntax::Functional)
}

fn handle() -> OntologyHandle<u64> {
    let id = OntologyId::named(
        Iri::parse("https://example.org/root")
            .expect("valid")
            .into(),
    );
    OntologyHandle::new(id, 1, source())
}

fn header() -> OntologyHeader {
    OntologyHeader::new(handle().id().clone(), Vec::new())
}

struct EmptyLoader;

impl OntologyLoader for EmptyLoader {
    type Error = Infallible;
    type Axioms<D: DeclarationContext + 'static> = NoAxioms<Infallible>;

    async fn locate(&self, _: &ImportIri) -> Result<Option<DocumentSource>, Infallible> {
        Ok(Some(source()))
    }

    async fn fingerprint(&self, _: &DocumentSource) -> Result<SourceFingerprint, Infallible> {
        Ok(ByteDigest::new(DigestAlgorithm::Blake3, [7; 32]).into())
    }

    async fn summarize(&self, _: &DocumentSource) -> Result<DocumentSummary, Infallible> {
        Ok(DocumentSummary::new(header(), DeclarationFacts::new()))
    }

    async fn open<D: DeclarationContext + 'static>(
        &self,
        _: &DocumentSource,
        declarations: D,
    ) -> Result<OpenedDocument<Self::Axioms<D>>, Infallible> {
        let _ = declarations;
        Ok(OpenedDocument::new(header(), NoAxioms(PhantomData)))
    }
}

#[derive(Debug, thiserror::Error)]
#[error("budget ledger unavailable")]
struct LedgerUnavailable;

struct FailingPin(OntologyHandle<u64>);

impl OntologyPin<u64> for FailingPin {
    type Error = LedgerUnavailable;

    fn handle(&self) -> &OntologyHandle<u64> {
        &self.0
    }

    async fn release(self) -> Result<(), LedgerUnavailable> {
        Err(LedgerUnavailable)
    }
}

struct MemoryPool;

impl OntologyPool for MemoryPool {
    type ContentId = u64;
    type Axioms<'p, E>
        = NoAxioms<RegistryError<E, u64>>
    where
        E: 'p;
    type Pin = FailingPin;
    type Declarations = NoDeclarations;

    async fn admit<L: OntologyLoader>(
        &self,
        loader: &L,
        source: DocumentSource,
    ) -> RegistryResult<Admission<FailingPin>, L::Error, u64> {
        loader
            .fingerprint(&source)
            .await
            .map_err(RegistryError::Source)?;
        let (header, _) = loader
            .summarize(&source)
            .await
            .map_err(RegistryError::Source)?
            .into_parts();
        Ok(Admission::new(FailingPin(handle()), header))
    }

    fn declarations<'h>(
        &self,
        _: impl IntoIterator<Item = &'h OntologyHandle<u64>>,
    ) -> NoDeclarations {
        NoDeclarations
    }

    async fn axioms<'p, L: OntologyLoader>(
        &'p self,
        _: &'p L,
        _: &'p OntologyHandle<u64>,
        _: NoDeclarations,
    ) -> RegistryResult<Self::Axioms<'p, L::Error>, L::Error, u64> {
        Ok(NoAxioms(PhantomData))
    }

    fn residency(&self, _: &OntologyHandle<u64>) -> Residency {
        Residency::Resident
    }

    fn pin(&self, handle: &OntologyHandle<u64>) -> FailingPin {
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

    async fn resolve(&self, root: &ImportIri) -> Result<Resolution<u64>, RegistryErrorOf<Self>> {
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

    fn declarations(
        &self,
        handle: &OntologyHandle<u64>,
    ) -> Result<DeclarationsOf<Self>, RegistryErrorOf<Self>> {
        if handle == &self::handle() {
            Ok(self.pool.declarations([]))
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
            let mut axioms = registry.axioms(member).await?;
            while let Some(item) = poll_fn(|cx| Pin::new(&mut axioms).poll_next(cx)).await {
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
    let other = OntologyHandle::new(handle().id().clone(), 2, source());
    let failure = session()
        .axioms(&other)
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
