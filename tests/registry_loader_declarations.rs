//! A loader gives a document's declarations again, so a pool's stub need
//! not keep them: the provided method goes through `summarize`, and a
//! loader over a store may answer without reading the header.

#![allow(
    clippy::unused_async_trait_impl,
    reason = "the test proves implementors can write plain `async fn`"
)]

use std::{
    convert::Infallible,
    sync::atomic::{AtomicUsize, Ordering},
};

use futures_core::Stream;
use iri_rfc3987::Iri;
use owl_structural_model::{
    DeclarationContext, DeclarationFacts, DocumentItem, DocumentLocation, DocumentSource,
    DocumentSummary, DocumentSyntax, Entity, EntityKind, ImportIri, OntologyHeader, OntologyId,
    OntologyLoader, OpenedDocument, SourceFingerprint, SourceValidator,
};

fn iri(value: &str) -> Iri<String> {
    Iri::parse(value).expect("valid").into()
}

fn source() -> DocumentSource {
    DocumentSource::new(
        DocumentLocation::new(iri("https://example.org/a")),
        DocumentSyntax::StoredGraph,
    )
}

/// An empty body; this test never opens a document.
struct NoItems;

impl Stream for NoItems {
    type Item = Result<DocumentItem, Infallible>;

    fn poll_next(
        self: std::pin::Pin<&mut Self>,
        _: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Option<Self::Item>> {
        std::task::Poll::Ready(None)
    }
}

/// Counts what a pool makes it read.
#[derive(Default)]
struct Loader {
    summaries: AtomicUsize,
    lookups_built: AtomicUsize,
    answers_from_storage: bool,
}

impl Loader {
    fn facts() -> DeclarationFacts {
        let mut facts = DeclarationFacts::default();
        facts.declare(&Entity::class(iri("https://example.org/Party")));
        facts
    }
}

impl OntologyLoader for Loader {
    type Error = Infallible;
    type Fingerprint = SourceFingerprint;
    type Declarations = DeclarationFacts;
    type Items<D: DeclarationContext + 'static> = NoItems;

    async fn locate(&self, _: &ImportIri) -> Result<Option<DocumentSource>, Infallible> {
        Ok(Some(source()))
    }

    async fn fingerprint(&self, _: &DocumentSource) -> Result<SourceFingerprint, Infallible> {
        Ok(SourceValidator::new(b"v1".to_vec()).into())
    }

    async fn summarize(
        &self,
        source: &DocumentSource,
    ) -> Result<DocumentSummary<DeclarationFacts>, Infallible> {
        self.summaries.fetch_add(1, Ordering::AcqRel);
        let header = OntologyHeader::new(
            OntologyId::named(source.location().iri().clone()),
            Vec::new(),
        );
        Ok(DocumentSummary::new(header, Self::facts()))
    }

    async fn declarations(&self, source: &DocumentSource) -> Result<DeclarationFacts, Infallible> {
        if !self.answers_from_storage {
            return Ok(self.summarize(source).await?.into_parts().1);
        }
        self.lookups_built.fetch_add(1, Ordering::AcqRel);
        Ok(Self::facts())
    }

    async fn open<D: DeclarationContext + 'static>(
        &self,
        source: &DocumentSource,
        _: D,
    ) -> Result<OpenedDocument<NoItems>, Infallible> {
        let header = OntologyHeader::new(
            OntologyId::named(source.location().iri().clone()),
            Vec::new(),
        );
        Ok(OpenedDocument::new(header, NoItems))
    }
}

/// A loader that writes only the required methods.
struct Plain(Loader);

impl OntologyLoader for Plain {
    type Error = Infallible;
    type Fingerprint = SourceFingerprint;
    type Declarations = DeclarationFacts;
    type Items<D: DeclarationContext + 'static> = NoItems;

    async fn locate(&self, import: &ImportIri) -> Result<Option<DocumentSource>, Infallible> {
        self.0.locate(import).await
    }

    async fn fingerprint(&self, source: &DocumentSource) -> Result<SourceFingerprint, Infallible> {
        self.0.fingerprint(source).await
    }

    async fn summarize(
        &self,
        source: &DocumentSource,
    ) -> Result<DocumentSummary<DeclarationFacts>, Infallible> {
        self.0.summarize(source).await
    }

    async fn open<D: DeclarationContext + 'static>(
        &self,
        source: &DocumentSource,
        declarations: D,
    ) -> Result<OpenedDocument<NoItems>, Infallible> {
        self.0.open(source, declarations).await
    }
}

fn assert_send<T: Send>(value: T) -> T {
    value
}

async fn declares_party<L: OntologyLoader>(loader: &L) -> bool {
    let declarations = assert_send(loader.declarations(&source()))
        .await
        .expect("declarations");
    let kinds = declarations
        .declared_kinds(&iri("https://example.org/Party"))
        .await
        .expect("lookup");
    kinds.contains(EntityKind::Class)
}

#[tokio::test]
async fn the_provided_method_answers_from_the_summary() {
    let loader = Plain(Loader::default());
    assert!(declares_party(&loader).await);
    assert_eq!(loader.0.summaries.load(Ordering::Acquire), 1);
}

#[tokio::test]
async fn a_loader_over_a_store_answers_without_reading_the_header() {
    let loader = Loader {
        answers_from_storage: true,
        ..Loader::default()
    };
    assert!(declares_party(&loader).await);
    assert_eq!(loader.summaries.load(Ordering::Acquire), 0);
    assert_eq!(loader.lookups_built.load(Ordering::Acquire), 1);
}
