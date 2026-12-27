//! [`EventComments`]: the comments that a writer puts around one event.

use crate::Comment;

/// The comments to write with one event of a document, in their order.
///
/// A writer takes them together with the event, because only the event tells
/// where they go, and so that an event that is refused leaves no comment
/// behind. The comments of the document itself, at its start and its end, go
/// to the writer on their own.
///
/// No syntax tells at which operand a comment
/// [within](crate::CommentPlace::Within) an event has to stand, so a program
/// gives such a comment as one above.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EventComments<'a> {
    /// Above the event, each on lines of its own.
    pub above: &'a [Comment],
    /// After the event, on the line where it ends.
    pub beside: &'a [Comment],
}

impl<'a> EventComments<'a> {
    /// Whether there are none.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.above.is_empty() && self.beside.is_empty()
    }

    /// The comment beside the event in a syntax whose comments end with their
    /// line. Only one has room there, the first, and only if it is a single
    /// line.
    #[must_use]
    pub fn at_line_end(self) -> Option<&'a Comment> {
        self.beside
            .first()
            .filter(|comment| comment.lines().nth(1).is_none())
    }

    /// The comments above the event in such a syntax: with those beside it
    /// that have no room there.
    pub fn on_own_lines(self) -> impl Iterator<Item = &'a Comment> {
        let kept = usize::from(self.at_line_end().is_some());
        self.above.iter().chain(&self.beside[kept..])
    }
}
