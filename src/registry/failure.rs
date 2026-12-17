//! Failures of a pool's own bookkeeping, surfaced through a registry.

use std::{error::Error, fmt};

/// Why a pool operation outside the loader failed, such as
/// [`OntologyPin::release`](super::OntologyPin::release), in the pool's own
/// error type.
///
/// A registry is generic over its pool and reports through
/// [`RegistryError`](super::RegistryError), whose loader error is the only
/// generic one; the pool's error is boxed here instead of adding a third
/// type parameter to every result.
#[derive(Debug)]
pub struct PoolFailure(Box<dyn Error + Send + Sync + 'static>);

impl PoolFailure {
    /// Wrap the pool's own error.
    #[must_use]
    pub fn new(error: impl Error + Send + Sync + 'static) -> Self {
        Self(Box::new(error))
    }

    /// The pool's own error.
    #[must_use]
    pub fn inner(&self) -> &(dyn Error + Send + Sync + 'static) {
        &*self.0
    }
}

impl fmt::Display for PoolFailure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, formatter)
    }
}

impl Error for PoolFailure {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        Some(&*self.0)
    }
}
