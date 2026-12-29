//! Result shapes shared by the pool and registry contracts.

use super::{OntologyHeader, PassedOver, RegistryError};

/// The result of a registry or pool operation.
pub type RegistryResult<T, E, C> = Result<T, RegistryError<E, C>>;

/// A newly admitted ontology: the pin that keeps it known to the pool, and
/// the header read from its document.
#[derive(Debug)]
pub struct Admission<P> {
    pin: P,
    header: OntologyHeader,
    passed_over: PassedOver,
}

impl<P> Admission<P> {
    /// Pair a pin with the admitted document's header.
    #[must_use]
    pub fn new(pin: P, header: OntologyHeader) -> Self {
        Self {
            pin,
            header,
            passed_over: PassedOver::NOTHING,
        }
    }

    /// The same, for a document of which `passed_over` was not read. A pool
    /// keeps it with the stub, so that every session hears of it, and not only
    /// the first that admits the document.
    #[must_use]
    pub fn with_passed_over(mut self, passed_over: PassedOver) -> Self {
        self.passed_over = passed_over;
        self
    }

    /// What was not read of the admitted document. A registry reports it with
    /// [`ImportGraphBuilder::note_passed_over`](super::ImportGraphBuilder::note_passed_over).
    #[must_use]
    pub fn passed_over(&self) -> PassedOver {
        self.passed_over
    }

    /// The pin on the admitted ontology.
    #[must_use]
    pub fn pin(&self) -> &P {
        &self.pin
    }

    /// The admitted document's header.
    #[must_use]
    pub fn header(&self) -> &OntologyHeader {
        &self.header
    }

    /// The pin, the header, and what was not read.
    #[must_use]
    pub fn split(self) -> (P, OntologyHeader, PassedOver) {
        (self.pin, self.header, self.passed_over)
    }

    /// The same as [`split`](Self::split) without what was not read. It goes
    /// in a later release, because a caller of it drops that without noticing.
    #[must_use]
    pub fn into_parts(self) -> (P, OntologyHeader) {
        (self.pin, self.header)
    }
}
