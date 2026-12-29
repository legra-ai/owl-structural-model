//! Formats that read ontology documents, supplied by the caller.
//!
//! A loader, a formatter or a validator takes any [`OntologyFormat`] and so
//! depends on no codec. The trait opens nothing itself: it reads the
//! [`DocumentBytes`] that the caller gives it.

mod bytes;
mod either;
mod error;
mod events;
mod input;
mod ontology_format;
mod pulled;
mod reference;
mod triples;
mod tuples;

pub use bytes::{BytesError, DocumentBytes, ReadOnce};
pub use either::EitherItems;
pub use error::{FormatError, FormatErrorKind};
pub use events::{DocumentEvent, EventItems};
pub use input::FormatInput;
pub use ontology_format::{OntologyFormat, Passes};
pub use pulled::{EventReader, Pulled};
pub use triples::{TripleFormat, TripleReader};
