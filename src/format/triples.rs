//! The contract between an RDF codec and what makes axioms of its triples.

use rdf_structural_model::Triple;

use super::{DocumentBytes, FormatError, FormatInput};
use crate::{DocumentSyntax, PassedOver};

/// Reads the triples of RDF documents in one or more syntaxes.
///
/// An RDF codec implements it, and depends on no mapping to OWL. A mapping
/// makes an [`OntologyFormat`](super::OntologyFormat) of it.
pub trait TripleFormat: Send + Sync {
    /// Reads one document.
    type Triples<S>: TripleReader
    where
        S: DocumentBytes + 'static;

    /// Whether this format reads `syntax`. [`triples`](Self::triples) is
    /// called only for a syntax that it reads.
    fn reads(&self, syntax: DocumentSyntax) -> bool;

    /// The triples of the document, from the first.
    ///
    /// # Errors
    ///
    /// Fails when the document cannot be read up to its first triple.
    fn triples<S>(
        &self,
        input: &mut FormatInput<'_, S>,
    ) -> impl Future<Output = Result<Self::Triples<S>, FormatError>> + Send
    where
        S: DocumentBytes + 'static;
}

/// The triples of one document, pulled one at a time.
pub trait TripleReader: Send {
    /// The next triple of the default graph; `None` at the end. A caller pulls
    /// no further after an error.
    ///
    /// # Errors
    ///
    /// Fails when the document cannot be read further.
    fn next_triple(&mut self) -> impl Future<Output = Result<Option<Triple>, FormatError>> + Send;

    /// What was not read so far; complete after the last triple. A codec that
    /// reads everything answers [`PassedOver::NOTHING`].
    fn passed_over(&self) -> PassedOver;
}
