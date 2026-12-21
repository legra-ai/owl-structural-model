//! Pluggable byte sources and syntaxes.

use std::fmt::Debug;

use futures_core::Stream;

use super::{
    DeclarationContext, DocumentItem, DocumentSource, DocumentSummary, ImportIri, OpenedDocument,
};

/// Locates and decodes ontology documents: catalogs, file systems, HTTP,
/// graph stores and syntax codecs plug in here.
///
/// Implementors may write plain `async fn` for every method; each returned
/// future must be `Send`.
pub trait OntologyLoader: Send + Sync {
    /// Why locating or decoding failed.
    type Error: std::error::Error + Send + Sync + 'static;

    /// What the loader knows about a document's content before decoding
    /// it. A loader of byte documents uses
    /// [`SourceFingerprint`](super::SourceFingerprint); a loader over a
    /// store names the store's own reference to the content. A pool turns
    /// it into its content identity through
    /// [`FromFingerprint`](super::FromFingerprint).
    type Fingerprint: Clone + Eq + Debug + Send + Sync + 'static;

    /// The declarations of one document, as a lookup a pool keeps on the
    /// document's stub. It must stay small or be accounted for by the pool
    /// that keeps it: [`DeclarationFacts`](super::DeclarationFacts) holds
    /// one entry per declared entity in memory, which suits documents whose
    /// declarations fit there; a loader over a store returns a reference
    /// that answers each lookup from the store.
    type Declarations: DeclarationContext + 'static;

    /// The decoded body of one document, pulled with back-pressure:
    /// ontology annotations and axioms, in no promised order. The stream
    /// owns the declaration context it decodes under.
    type Items<D: DeclarationContext + 'static>: Stream<Item = Result<DocumentItem, Self::Error>>
        + Send
        + Unpin;

    /// Map an import IRI to a document: catalog lookup, version-IRI matching,
    /// location rewriting. `Ok(None)` means no document exists.
    fn locate(
        &self,
        import: &ImportIri,
    ) -> impl Future<Output = Result<Option<DocumentSource>, Self::Error>> + Send;

    /// Fingerprint a document's content without decoding it. A pool derives
    /// its content identity from the fingerprint, to deduplicate admissions
    /// and to verify reloads before decoding.
    fn fingerprint(
        &self,
        source: &DocumentSource,
    ) -> impl Future<Output = Result<Self::Fingerprint, Self::Error>> + Send;

    /// Read a document's header and give access to the entities it
    /// declares, without a declaration context and without materializing
    /// the ontology annotations or the other axioms.
    fn summarize(
        &self,
        source: &DocumentSource,
    ) -> impl Future<Output = Result<DocumentSummary<Self::Declarations>, Self::Error>> + Send;

    /// Open a document: the header first, then the body as a stream
    /// decoded under `declarations`, the declarations of its imports
    /// closure. The body is never materialized, and its ontology
    /// annotations and axioms may interleave.
    fn open<D: DeclarationContext + 'static>(
        &self,
        source: &DocumentSource,
        declarations: D,
    ) -> impl Future<Output = Result<OpenedDocument<Self::Items<D>>, Self::Error>> + Send;
}
