//! Why a format could not read a document.

use std::{error::Error, fmt, io};

use super::BytesError;
use crate::{DocumentPosition, DocumentSyntax, PassedOver};

type Cause = Box<dyn Error + Send + Sync>;

/// Why a format could not read a document, and where in it. The caller knows
/// which document.
///
/// The message is complete: it has the position and the text of the codec's own
/// error. [`source`](Error::source) therefore starts behind that error, so that
/// a program that prints the whole chain says nothing twice.
/// [`cause`](Self::cause) gives the codec's own error.
#[derive(Debug)]
pub struct FormatError(Box<Details>);

#[derive(Debug)]
struct Details {
    kind: FormatErrorKind,
    position: Option<DocumentPosition>,
    cause: Reason,
    passed_over: PassedOver,
}

#[derive(Debug)]
enum Reason {
    Text(&'static str),
    Unsupported(DocumentSyntax),
    Cause(Cause),
}

/// What went wrong, for a caller that decides by it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum FormatErrorKind {
    /// The document declares no ontology or more than one, or declares its
    /// name or an import after the first axiom.
    Header,
    /// The codec refused the document.
    Decode,
    /// A memory limit was reached; the message says which.
    Limit,
    /// A statement has no meaning in OWL 2, and refusals are fatal; or what it
    /// means depends on another document, and nobody gave the answer. The
    /// document itself is not broken.
    Refused,
    /// The format does not read this syntax.
    Unsupported(DocumentSyntax),
    /// The format reads this document twice, and its bytes can be read only
    /// once.
    NeedsSecondRead,
    /// The document changed between two reads.
    Changed,
    /// The source of the bytes could not be opened, or failed while it was
    /// read. The document may be valid.
    Source,
}

impl FormatError {
    /// The codec's own error. A cause that already is a `FormatError` stays
    /// as it is.
    pub fn decode(cause: impl Into<Cause>) -> Self {
        Self::caused(FormatErrorKind::Decode, cause.into())
    }

    /// The error of a mapping that refuses a statement.
    pub fn refused(cause: impl Into<Cause>) -> Self {
        Self::caused(FormatErrorKind::Refused, cause.into())
    }

    /// The error of a codec or a mapping that reached a memory limit.
    pub fn limit(cause: impl Into<Cause>) -> Self {
        Self::caused(FormatErrorKind::Limit, cause.into())
    }

    /// The source of the bytes failed while a codec read it. The document is
    /// not at fault, so this is no [`decode`](Self::decode).
    #[must_use]
    pub fn read_failed(error: io::Error) -> Self {
        BytesError::Io(error).into()
    }

    /// The document has no usable ontology header, for `reason`.
    #[must_use]
    pub fn header(reason: &'static str) -> Self {
        Self::new(FormatErrorKind::Header, Reason::Text(reason))
    }

    /// No format was given that reads `syntax`.
    #[must_use]
    pub fn unsupported(syntax: DocumentSyntax) -> Self {
        Self::new(
            FormatErrorKind::Unsupported(syntax),
            Reason::Unsupported(syntax),
        )
    }

    /// Says where in the document it was found. A position that is already
    /// there stays.
    #[must_use]
    pub fn at(mut self, position: Option<DocumentPosition>) -> Self {
        self.0.position = self.0.position.or(position);
        self
    }

    /// Adds what was not read of the document, when that may be the reason:
    /// an ontology in a named graph, or in the JSON-LD of a page.
    #[must_use]
    pub fn passing_over(mut self, passed_over: PassedOver) -> Self {
        self.0.passed_over = passed_over;
        self
    }

    /// Adds what was left out until this error, unless the format told of it
    /// itself.
    #[must_use]
    pub(crate) fn also_passing_over(self, passed_over: PassedOver) -> Self {
        if self.passed_over().is_nothing() {
            self.passing_over(passed_over)
        } else {
            self
        }
    }

    /// What went wrong.
    #[must_use]
    pub fn kind(&self) -> FormatErrorKind {
        self.0.kind
    }

    /// Where in the document, if the codec or the mapping told it.
    #[must_use]
    pub fn position(&self) -> Option<DocumentPosition> {
        self.0.position
    }

    /// What was not read of the document, if that may be the reason.
    #[must_use]
    pub fn passed_over(&self) -> PassedOver {
        self.0.passed_over
    }

    /// The error of the codec, the mapping or the source of the bytes, for a
    /// caller that downcasts it.
    #[must_use]
    pub fn cause(&self) -> Option<&(dyn Error + Send + Sync + 'static)> {
        match &self.0.cause {
            Reason::Cause(cause) => Some(&**cause),
            Reason::Text(_) | Reason::Unsupported(_) => None,
        }
    }

    fn new(kind: FormatErrorKind, cause: Reason) -> Self {
        Self(Box::new(Details {
            kind,
            position: None,
            cause,
            passed_over: PassedOver::NOTHING,
        }))
    }

    fn caused(kind: FormatErrorKind, cause: Cause) -> Self {
        match cause.downcast::<Self>() {
            Ok(error) => *error,
            Err(cause) => Self::new(kind, Reason::Cause(cause)),
        }
    }
}

impl From<BytesError> for FormatError {
    fn from(error: BytesError) -> Self {
        let kind = match error {
            BytesError::Io(_) => FormatErrorKind::Source,
            BytesError::ReadOnce => FormatErrorKind::NeedsSecondRead,
            BytesError::Changed => FormatErrorKind::Changed,
        };
        Self::new(kind, Reason::Cause(error.into()))
    }
}

impl fmt::Display for FormatError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(position) = self.0.position {
            write!(formatter, "line {}: ", position.line())?;
        }
        match &self.0.cause {
            Reason::Text(reason) => formatter.write_str(reason),
            Reason::Unsupported(syntax) => {
                write!(formatter, "no format was given for {syntax}")
            }
            Reason::Cause(cause) => write!(formatter, "{cause}"),
        }?;
        if self.0.passed_over.is_nothing() {
            Ok(())
        } else {
            write!(formatter, "; {}", self.0.passed_over)
        }
    }
}

impl Error for FormatError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.cause()?.source()
    }
}
