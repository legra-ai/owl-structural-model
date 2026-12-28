//! One document, handed to a format.

use std::num::NonZeroUsize;

use super::{DocumentBytes, FormatError};
use crate::{DocumentLocation, DocumentSyntax};

/// One document, handed to a format.
#[derive(Debug)]
pub struct FormatInput<'a, S> {
    bytes: S,
    location: &'a DocumentLocation,
    syntax: DocumentSyntax,
    held_bytes: NonZeroUsize,
}

impl<'a, S: DocumentBytes> FormatInput<'a, S> {
    /// What [`held_bytes`](Self::held_bytes) is unless set: 16 MiB.
    pub const HELD_BYTES: NonZeroUsize = NonZeroUsize::new(16 << 20).expect("16 MiB is not zero");

    /// The document at `location`, written in `syntax`.
    #[must_use]
    pub const fn new(bytes: S, location: &'a DocumentLocation, syntax: DocumentSyntax) -> Self {
        Self {
            bytes,
            location,
            syntax,
            held_bytes: Self::HELD_BYTES,
        }
    }

    /// Sets the most bytes of the document that a codec may hold at once.
    #[must_use]
    pub fn with_held_bytes(mut self, limit: NonZeroUsize) -> Self {
        self.held_bytes = limit;
        self
    }

    /// The document from its first byte.
    ///
    /// # Errors
    ///
    /// Fails when the source cannot be opened, or not again.
    pub async fn read(&mut self) -> Result<S::Reader, FormatError> {
        Ok(self.bytes.open().await?)
    }

    /// Where the document is: the base of its relative IRIs and the scope of
    /// its blank nodes.
    #[must_use]
    pub const fn location(&self) -> &'a DocumentLocation {
        self.location
    }

    /// Its syntax.
    #[must_use]
    pub const fn syntax(&self) -> DocumentSyntax {
        self.syntax
    }

    /// The most bytes of the document that a codec may hold at once, for
    /// codecs that ask for one number.
    #[must_use]
    pub const fn held_bytes(&self) -> NonZeroUsize {
        self.held_bytes
    }
}
