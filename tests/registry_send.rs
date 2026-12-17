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
    Admission, Axiom, DocumentLocation, DocumentSource, DocumentSyntax, ImportGraphBuilder,
    ImportIri, OntologyHandle, OntologyHeader, OntologyId, OntologyLoader, OntologyPin,
    OntologyPool, OntologyRegistry, OpenedDocument, RegistryErrorOf, RegistryResult, Residency,
    Resolution,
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

struct EmptyLoader;

impl OntologyLoader for EmptyLoader {
    type Error = Infallible;
    type Axioms = NoAxioms<Infallible>;

    async fn locate(&self, _: &ImportIri) -> Result<Option<DocumentSource>, Infallible> {
        Ok(Some(source()))
    }

    async fn open(&self, _: &DocumentSource) -> Result<OpenedDocument<Self::Axioms>, Infallible> {
        let header = OntologyHeader::new(handle().id().clone(), Vec::new());
        Ok(OpenedDocument::new(header, NoAxioms(PhantomData)))
    }
}

struct CountingPin(OntologyHandle<u64>);

impl OntologyPin<u64> for CountingPin {
    type Error = Infallible;

    fn handle(&self) -> &OntologyHandle<u64> {
        &self.0
    }

    async fn release(self) -> RegistryResult<(), Infallible, u64> {
        Ok(())
    }
}

struct MemoryPool;

impl OntologyPool for MemoryPool {
    type ContentId = u64;
    type Axioms<'p, E>
        = NoAxioms<owl_structural_model::RegistryError<E, u64>>
    where
        E: 'p;
    type Pin = CountingPin;

    async fn admit<L: OntologyLoader>(
        &self,
        _: &L,
        _: DocumentSource,
    ) -> RegistryResult<Admission<CountingPin>, L::Error, u64> {
        let header = OntologyHeader::new(handle().id().clone(), Vec::new());
        Ok(Admission::new(CountingPin(handle()), header))
    }

    async fn axioms<'p, L: OntologyLoader>(
        &'p self,
        _: &'p L,
        _: &'p OntologyHandle<u64>,
    ) -> RegistryResult<Self::Axioms<'p, L::Error>, L::Error, u64> {
        Ok(NoAxioms(PhantomData))
    }

    fn residency(&self, _: &OntologyHandle<u64>) -> Residency {
        Residency::Resident
    }

    fn pin(&self, handle: &OntologyHandle<u64>) -> CountingPin {
        CountingPin(handle.clone())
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

    async fn resolve(&self, _: &ImportIri) -> Result<Resolution<u64>, RegistryErrorOf<Self>> {
        Ok(ImportGraphBuilder::new(&handle()).build())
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

#[tokio::test]
async fn a_generic_consumer_runs_and_its_future_is_send() {
    let session = Session {
        pool: MemoryPool,
        loader: EmptyLoader,
    };
    let root = ImportIri::new(
        Iri::parse("https://example.org/root")
            .expect("valid")
            .into(),
    );
    let count = assert_send(count_closure(&session, &root))
        .await
        .expect("no failure");
    assert_eq!(count, 0);
    let pin = session.pool().pin(&handle());
    assert_send(pin.release()).await.expect("released");
}
