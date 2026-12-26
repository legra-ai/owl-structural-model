//! Comments of an ontology document, and the events they belong to.

use rdf_structural_model::DocumentPosition;

/// One comment of an ontology document.
///
/// A comment is not part of the ontology. A codec hands it over beside the
/// events of the document, with a [`CommentPlace`], so that a program can
/// write the document again without losing it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Comment {
    text: String,
    position: DocumentPosition,
    is_detached: bool,
}

impl Comment {
    /// A comment that starts at `position`. Its text is all that stands
    /// between the comment marks of the syntax, white space included. It
    /// `is_detached` if there is an empty line between the comment and what
    /// comes after it.
    #[must_use]
    pub const fn new(text: String, position: DocumentPosition, is_detached: bool) -> Self {
        Self {
            text,
            position,
            is_detached,
        }
    }

    /// The text without the comment marks.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The lines of the text, without their breaks. A syntax whose comments
    /// end with their line writes each as a comment.
    pub fn lines(&self) -> impl Iterator<Item = &str> {
        let lines = self.text.split('\n');
        // `\r\n` is one line break.
        lines.flat_map(|line| line.strip_suffix('\r').unwrap_or(line).split('\r'))
    }

    /// Where the comment starts in the document.
    #[must_use]
    pub const fn position(&self) -> DocumentPosition {
        self.position
    }

    /// Whether an empty line follows.
    #[must_use]
    pub const fn is_detached(&self) -> bool {
        self.is_detached
    }

    /// An empty line follows: a reader knows this only after the comment.
    pub const fn detach(&mut self) {
        self.is_detached = true;
    }

    /// The memory that the comment takes, inline and on the heap.
    #[must_use]
    pub const fn bytes(&self) -> usize {
        size_of::<Self>() + self.text.capacity()
    }
}

/// Which event of a document. The first that a reader returns has the number
/// 0, whatever its kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EventNumber(u64);

impl EventNumber {
    /// The event that has `number` others before it.
    #[must_use]
    pub const fn new(number: u64) -> Self {
        Self(number)
    }

    /// The number of events before it.
    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }
}

/// What a comment belongs to. A program that changes the order of the axioms
/// can move the comment with its event.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CommentPlace {
    /// At the top: it belongs to the document.
    Start,
    /// Above an event, on a line of its own. The comments after the last
    /// axiom that are still in the ontology are above the event after that
    /// axiom, also if the reader returns no such event.
    Above(EventNumber),
    /// Between the start and the end of an event.
    Within(EventNumber),
    /// After an event, on the line where it ends.
    Beside(EventNumber),
    /// After the end of the ontology.
    End,
}

/// How often a document has something that no event tells about, such as a
/// comment, and where it has the first one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Occurrences {
    count: u64,
    first: Option<DocumentPosition>,
}

impl Occurrences {
    /// Count one more, which starts at `position`.
    pub fn add(&mut self, position: DocumentPosition) {
        self.count += 1;
        self.first.get_or_insert(position);
    }

    /// How many there are.
    #[must_use]
    pub const fn count(self) -> u64 {
        self.count
    }

    /// Where the first one starts.
    #[must_use]
    pub const fn first(self) -> Option<DocumentPosition> {
        self.first
    }
}
