//! Pluggable byte sources and syntaxes.

use futures_core::Stream;

use super::{
    DeclarationContext, DocumentItem, DocumentSource, DocumentSummary, ImportIri, OpenedDocument,
    SourceFingerprint,
};

/// Locates and decodes ontology documents: catalogs, file systems, HTTP,
/// block stores and syntax codecs plug in here.
///
/// Implementors may write plain `async fn` for every method; each returned
/// future must be `Send`.
pub trait OntologyLoader: Send + Sync {
    /// Why locating or decoding failed.
    type Error: std::error::Error + Send + Sync + 'static;
    /// The decoded body of one document, pulled with back-pressure: every
    /// ontology annotation, then the axioms. The stream owns the
    /// declaration context it decodes under.
    type Items<D: DeclarationContext + 'static>: Stream<Item = Result<DocumentItem, Self::Error>>
        + Send
        + Unpin;

    /// Map an import IRI to a document: catalog lookup, version-IRI matching,
    /// location rewriting. `Ok(None)` means no document exists.
    fn locate(
        &self,
        import: &ImportIri,
    ) -> impl Future<Output = Result<Option<DocumentSource>, Self::Error>> + Send;

    /// Fingerprint a document's bytes without decoding them: a digest of
    /// the bytes, or a validator of their location. A pool compares
    /// fingerprints to deduplicate and to verify reloads before decoding.
    fn fingerprint(
        &self,
        source: &DocumentSource,
    ) -> impl Future<Output = Result<SourceFingerprint, Self::Error>> + Send;

    /// Read a document's header and the entities it declares, without a
    /// declaration context and without materializing the ontology
    /// annotations or the other axioms.
    fn summarize(
        &self,
        source: &DocumentSource,
    ) -> impl Future<Output = Result<DocumentSummary, Self::Error>> + Send;

    /// Open a document: the header first, then the body as a stream
    /// decoded under `declarations`, the declarations of its imports
    /// closure. The body yields every ontology annotation before the first
    /// axiom and is never materialized.
    fn open<D: DeclarationContext + 'static>(
        &self,
        source: &DocumentSource,
        declarations: D,
    ) -> impl Future<Output = Result<OpenedDocument<Self::Items<D>>, Self::Error>> + Send;
}
