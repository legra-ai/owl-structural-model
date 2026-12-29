//! From a reader with an `async fn` to a stream.

use std::{
    fmt,
    pin::Pin,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    task::{Context, Poll},
};

use futures_core::Stream;

use super::{DocumentEvent, EventItems, FormatError, TripleReader};
use crate::{OpenedDocument, PassedOver};

/// The events of one document, pulled one at a time.
///
/// A codec that gives axioms implements it for its reader;
/// [`OpenedDocument::from_reader`] does the rest.
pub trait EventReader: Send {
    /// The next event; `None` at the end. A caller pulls no further after an
    /// error.
    ///
    /// # Errors
    ///
    /// Fails when the document cannot be read further.
    fn next_event(
        &mut self,
    ) -> impl Future<Output = Result<Option<DocumentEvent>, FormatError>> + Send;

    /// What was left out so far; asked once, after the last event or an error.
    ///
    /// A reader that can leave anything out must override it, or nobody hears
    /// of that. [`Pulled`] and [`EventItems`] hand it on, and
    /// [`OntologyFormat::passed_over`](super::OntologyFormat::passed_over)
    /// gives it to the caller.
    fn passed_over(&self) -> PassedOver {
        PassedOver::NOTHING
    }
}

type Reading<'a> = Pin<Box<dyn Future<Output = Result<(), FormatError>> + Send + 'a>>;

/// What a reader gives, as a stream with back-pressure: the reader does nothing
/// until the stream is polled, and never reads ahead.
///
/// It allocates once, and not for each item. It ends after the first error.
pub struct Pulled<'a, T> {
    reading: Option<Reading<'a>>,
    slot: Slot<T>,
}

impl<'a> Pulled<'a, DocumentEvent> {
    /// The events that `reader` gives.
    pub fn events(mut reader: impl EventReader + 'a) -> Self {
        let slot = Slot::empty();
        let filled = slot.clone();
        Self::new(slot, async move {
            let end = loop {
                match reader.next_event().await {
                    Ok(Some(event)) => filled.put(event).await,
                    Ok(None) => break Ok(()),
                    Err(error) => break Err(error),
                }
            };
            filled.held().passed_over = reader.passed_over();
            end
        })
    }

    /// What the reader left out. It is known when the stream has ended, also
    /// with an error; before that it is [`PassedOver::NOTHING`].
    #[must_use]
    pub fn passed_over(&self) -> PassedOver {
        self.slot.held().passed_over
    }
}

impl<'a> Pulled<'a, rdf_structural_model::Triple> {
    /// The triples that `reader` gives. It borrows the reader, which can then
    /// say what it [passed over](TripleReader::passed_over).
    pub fn triples(reader: &'a mut impl TripleReader) -> Self {
        let slot = Slot::empty();
        let filled = slot.clone();
        Self::new(slot, async move {
            while let Some(triple) = reader.next_triple().await? {
                filled.put(triple).await;
            }
            Ok(())
        })
    }
}

impl<'a, T> Pulled<'a, T> {
    fn new(
        slot: Slot<T>,
        reading: impl Future<Output = Result<(), FormatError>> + Send + 'a,
    ) -> Self {
        Self {
            reading: Some(Box::pin(reading)),
            slot,
        }
    }
}

impl<T> Stream for Pulled<'_, T> {
    type Item = Result<T, FormatError>;

    fn poll_next(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        let Some(reading) = &mut self.reading else {
            return Poll::Ready(None);
        };
        match reading.as_mut().poll(context) {
            Poll::Ready(end) => {
                self.reading = None;
                Poll::Ready(end.err().map(Err))
            }
            Poll::Pending => match self.slot.take() {
                Some(item) => Poll::Ready(Some(Ok(item))),
                None => Poll::Pending,
            },
        }
    }
}

impl<T> fmt::Debug for Pulled<'_, T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Pulled")
            .field("ended", &self.reading.is_none())
            .finish_non_exhaustive()
    }
}

/// Where the reading leaves one item for the stream. Both are polled together,
/// so nobody ever waits for the lock.
struct Slot<T>(Arc<Mutex<Held<T>>>);

struct Held<T> {
    item: Option<T>,
    /// Told once, at the end.
    passed_over: PassedOver,
}

impl<T> Slot<T> {
    fn empty() -> Self {
        Self(Arc::new(Mutex::new(Held {
            item: None,
            passed_over: PassedOver::NOTHING,
        })))
    }

    fn held(&self) -> MutexGuard<'_, Held<T>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn take(&self) -> Option<T> {
        self.held().item.take()
    }

    /// Leaves `item` and gives way once, so that the stream hands it out. No
    /// waker is needed: the stream is ready then, and its next poll goes on.
    async fn put(&self, item: T) {
        self.held().item = Some(item);
        let mut given = false;
        std::future::poll_fn(|_| {
            if std::mem::replace(&mut given, true) {
                Poll::Ready(())
            } else {
                Poll::Pending
            }
        })
        .await;
    }
}

impl<T> Clone for Slot<T> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

impl OpenedDocument<EventItems<Pulled<'static, DocumentEvent>>> {
    /// Reads the events of `reader` up to the first item, as
    /// [`from_events`](Self::from_events) does.
    ///
    /// # Errors
    ///
    /// Gives the error of `reader`, or the errors of
    /// [`from_events`](Self::from_events), with what the reader left out until
    /// then.
    pub async fn from_reader(reader: impl EventReader + 'static) -> Result<Self, FormatError> {
        let events = Pulled::events(reader);
        let slot = events.slot.clone();
        Self::from_events(events)
            .await
            .map_err(|error| error.also_passing_over(slot.held().passed_over))
    }
}
