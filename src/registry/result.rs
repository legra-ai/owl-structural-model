//! Result shapes shared by the pool and registry contracts.

use super::{OntologyHeader, RegistryError};

/// The result of a registry or pool operation.
pub type RegistryResult<T, E, C> = Result<T, RegistryError<E, C>>;

/// A newly admitted ontology: the pin that keeps it known to the pool, and
/// the header read from its document.
#[derive(Debug)]
pub struct Admission<P> {
    pin: P,
    header: OntologyHeader,
}

impl<P> Admission<P> {
    /// Pair a pin with the admitted document's header.
    #[must_use]
    pub fn new(pin: P, header: OntologyHeader) -> Self {
        Self { pin, header }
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

    /// Separate the pin from the header.
    #[must_use]
    pub fn into_parts(self) -> (P, OntologyHeader) {
        (self.pin, self.header)
    }
}
