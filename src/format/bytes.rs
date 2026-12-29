//! Where a format gets the bytes of a document.

use std::{future::ready, io, io::Cursor, sync::Arc};

use tokio::io::AsyncRead;

/// The bytes of one document, for a format to read from the start, once or
/// more.
///
/// A format whose [`passes`](super::OntologyFormat::passes) is
/// [`Two`](super::Passes::Two) opens them twice.
pub trait DocumentBytes: Send {
    /// Reads the bytes of one pass.
    type Reader: AsyncRead + Send + Unpin + 'static;

    /// The document from its first byte. Every call gives the same bytes, or
    /// fails.
    ///
    /// # Errors
    ///
    /// Fails when the source cannot be opened, can be read only once, or is no
    /// longer the document that the first call opened.
    fn open(&mut self) -> impl Future<Output = Result<Self::Reader, BytesError>> + Send;
}

/// Why the bytes of a document could not be opened or read.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum BytesError {
    /// The source could not be opened, or failed while it was read. The message
    /// has the text of the error,
    /// so that error is not a source of this one.
    #[error("the document could not be opened or read: {0}")]
    Io(io::Error),
    /// The bytes can be read only once, and they were.
    #[error("the document has to be read twice, and its source can be read only once")]
    ReadOnce,
    /// The document is no longer the one that was opened first.
    #[error("the document changed while it was being read")]
    Changed,
}

impl From<io::Error> for BytesError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

/// Bytes in memory; every pass starts again and copies nothing.
impl DocumentBytes for Arc<[u8]> {
    type Reader = Cursor<Self>;

    fn open(&mut self) -> impl Future<Output = Result<Self::Reader, BytesError>> + Send {
        ready(Ok(Cursor::new(Self::clone(self))))
    }
}

/// Bytes that can be read only once, such as standard input. A second
/// [`open`](DocumentBytes::open) gives [`BytesError::ReadOnce`].
///
/// A caller that has already read the first bytes, to recognize the syntax,
/// puts them back in front with `chain`:
///
/// ```
/// use std::io::Cursor;
/// use owl_structural_model::ReadOnce;
/// use tokio::io::AsyncReadExt;
///
/// # tokio::runtime::Builder::new_current_thread().build().unwrap().block_on(async {
/// let mut input: &[u8] = b"Ontology(<https://example.com/shop>)";
/// let mut first = Vec::new();
/// (&mut input).take(64 * 1024).read_to_end(&mut first).await?;
/// // ... recognize the syntax from `first` ...
/// let document = ReadOnce::new(Cursor::new(first).chain(input));
/// # drop(document);
/// # Ok::<(), std::io::Error>(())
/// # }).unwrap();
/// ```
#[derive(Debug)]
pub struct ReadOnce<R>(Option<R>);

impl<R> ReadOnce<R> {
    /// The document that `reader` gives from its first byte.
    #[must_use]
    pub const fn new(reader: R) -> Self {
        Self(Some(reader))
    }
}

impl<R: AsyncRead + Send + Unpin + 'static> DocumentBytes for ReadOnce<R> {
    type Reader = R;

    fn open(&mut self) -> impl Future<Output = Result<R, BytesError>> + Send {
        ready(self.0.take().ok_or(BytesError::ReadOnce))
    }
}
