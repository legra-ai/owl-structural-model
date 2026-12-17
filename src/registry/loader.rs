//! Pluggable byte sources and syntaxes.

use futures_core::Stream;

use super::{DocumentSource, ImportIri, OpenedDocument};
use crate::Axiom;

/// Locates and decodes ontology documents: catalogs, file systems, HTTP,
/// block stores and syntax codecs plug in here.
///
/// Implementors may write plain `async fn` for both methods; each returned
/// future must be `Send`.
pub trait OntologyLoader: Send + Sync {
    /// Why locating or decoding failed.
    type Error: std::error::Error + Send + Sync + 'static;
    /// The decoded axioms of one document, pulled with back-pressure.
    type Axioms: Stream<Item = Result<Axiom, Self::Error>> + Send + Unpin;

    /// Map an import IRI to a document: catalog lookup, version-IRI matching,
    /// location rewriting. `Ok(None)` means no document exists.
    fn locate(
        &self,
        import: &ImportIri,
    ) -> impl Future<Output = Result<Option<DocumentSource>, Self::Error>> + Send;

    /// Open a document: the header first, then the axiom body as a stream.
    /// The body is never materialized.
    fn open(
        &self,
        source: &DocumentSource,
    ) -> impl Future<Output = Result<OpenedDocument<Self::Axioms>, Self::Error>> + Send;
}
