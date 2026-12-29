//! From the events of a codec to an opened document.

use std::{
    future::poll_fn,
    pin::Pin,
    task::{Context, Poll, ready},
};

use futures_core::Stream;

use super::{FormatError, Pulled};
use crate::{DocumentItem, ImportIri, OntologyHeader, OntologyId, OpenedDocument, PassedOver};

/// What a codec reports while it reads a document.
#[derive(Debug, Clone, PartialEq)]
#[expect(
    clippy::large_enum_variant,
    reason = "nearly every event is an item, and a box would cost an allocation for each axiom"
)]
pub enum DocumentEvent {
    /// The name of the ontology.
    Ontology(OntologyId),
    /// An import.
    Import(ImportIri),
    /// An ontology annotation or an axiom.
    Item(DocumentItem),
}

/// The items of a document that [`OpenedDocument::from_events`] opened.
///
/// It ends after the first error.
#[derive(Debug)]
pub struct EventItems<E> {
    first: Option<DocumentItem>,
    events: E,
    ended: bool,
}

impl<E> OpenedDocument<EventItems<E>>
where
    E: Stream<Item = Result<DocumentEvent, FormatError>> + Unpin,
{
    /// Reads `events` up to the first item: the header is complete then, and
    /// the items follow as they are pulled.
    ///
    /// # Errors
    ///
    /// Gives the error of `events`, or one of the kind
    /// [`Header`](super::FormatErrorKind::Header) when they name no ontology
    /// or two before the first item. A name or an import after the first item
    /// is such an error in the stream of items.
    pub async fn from_events(mut events: E) -> Result<Self, FormatError> {
        let mut id = None;
        // bounded: the imports that the document declares, as in the header.
        let mut imports = Vec::new();
        let first = loop {
            match poll_fn(|context| Pin::new(&mut events).poll_next(context)).await {
                Some(Ok(DocumentEvent::Ontology(name))) => {
                    if id.replace(name).is_some() {
                        return Err(FormatError::header(
                            "the document declares more than one ontology",
                        ));
                    }
                }
                Some(Ok(DocumentEvent::Import(import))) => imports.push(import),
                Some(Ok(DocumentEvent::Item(item))) => break Some(item),
                Some(Err(error)) => return Err(error),
                None => break None,
            }
        };
        let id = id.ok_or_else(|| FormatError::header("the document declares no ontology"))?;
        let ended = first.is_none();
        Ok(Self::new(
            OntologyHeader::new(id, imports),
            EventItems {
                first,
                events,
                ended,
            },
        ))
    }
}

impl EventItems<Pulled<'_, DocumentEvent>> {
    /// What the reader left out of the document. It is known when the items
    /// have ended, also with an error; before that it is
    /// [`PassedOver::NOTHING`].
    #[must_use]
    pub fn passed_over(&self) -> PassedOver {
        self.events.passed_over()
    }
}

impl<E> Stream for EventItems<E>
where
    E: Stream<Item = Result<DocumentEvent, FormatError>> + Unpin,
{
    type Item = Result<DocumentItem, FormatError>;

    fn poll_next(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        if let Some(item) = self.first.take() {
            return Poll::Ready(Some(Ok(item)));
        }
        if self.ended {
            return Poll::Ready(None);
        }
        let item = match ready!(Pin::new(&mut self.events).poll_next(context)) {
            Some(Ok(DocumentEvent::Item(item))) => return Poll::Ready(Some(Ok(item))),
            Some(Ok(DocumentEvent::Ontology(_))) => Some(Err(FormatError::header(
                "the document declares an ontology after the first axiom or annotation",
            ))),
            Some(Ok(DocumentEvent::Import(_))) => Some(Err(FormatError::header(
                "the document declares an import after the first axiom or annotation",
            ))),
            Some(Err(error)) => Some(Err(error)),
            None => None,
        };
        self.ended = true;
        Poll::Ready(item)
    }
}
