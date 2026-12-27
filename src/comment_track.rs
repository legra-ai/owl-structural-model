//! [`CommentTrack`]: finds what each comment of a document belongs to.

use std::{collections::VecDeque, num::NonZeroUsize};

use rdf_structural_model::DocumentPosition;

use crate::{Comment, CommentPlace, EventNumber, Occurrences};

/// The kind of an event, as far as it decides the place of comments.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventRole {
    /// The declaration of a prefix.
    Prefix,
    /// A header, an import, an annotation or an axiom.
    Content,
    /// The end of the document. No event follows.
    End,
}

/// Counts the comments of one document, and on request keeps them and finds
/// what each belongs to.
///
/// This is for the reader of a syntax. It tells in the order of the document
/// what it passes: [`space`](Self::space), [`token`](Self::token) and
/// [`comment`](Self::comment). After each event it calls
/// [`event`](Self::event), which gives the comments up to there their place.
///
/// The tokens between two events belong to the later one. A comment before
/// all of them is above that event, or beside the event before it when it
/// stands on the line where that one ends. A comment after one of them is
/// within the event. The comments before the first prefix belong to the
/// document, as do those before a header without prefixes if an empty line
/// follows them.
#[derive(Clone, Debug, Default)]
pub struct CommentTrack {
    seen: Occurrences,
    capture: Option<Box<Capture>>,
}

impl CommentTrack {
    /// Keep the comments from here on, at most `limit` bytes of them at a
    /// time. Those that were not taken yet count too.
    pub fn capture(&mut self, limit: NonZeroUsize) {
        self.capture = Some(Box::new(Capture::new(limit)));
    }

    /// Whether comments are kept. If not, spaces and tokens need not be told.
    #[must_use]
    pub const fn is_capturing(&self) -> bool {
        self.capture.is_some()
    }

    /// The comments so far, kept or not.
    #[must_use]
    pub const fn seen(&self) -> Occurrences {
        self.seen
    }

    /// The limit, if more comments than that had to be kept. The reader then
    /// has to stop: comments are missing.
    #[must_use]
    pub fn exceeded(&self) -> Option<NonZeroUsize> {
        self.capture
            .as_ref()
            .filter(|capture| capture.is_full)
            .map(|capture| capture.limit)
    }

    /// These bytes come, all of them white space.
    #[inline]
    pub fn space(&mut self, bytes: &[u8]) {
        if let Some(capture) = &mut self.capture {
            capture.space(bytes);
        }
    }

    /// A token comes, or several without a comment between them.
    #[inline]
    pub fn token(&mut self) {
        if let Some(capture) = &mut self.capture {
            capture.token();
        }
    }

    /// A comment comes. `text` has no comment marks.
    pub fn comment(&mut self, text: &str, position: DocumentPosition) {
        self.seen.add(position);
        if let Some(capture) = &mut self.capture {
            capture.comment(text, position);
        }
    }

    /// An event ended with the last token, or with the one before it if that
    /// `is_ahead`: the reader took it only to find the end of the event.
    #[inline]
    pub fn event(&mut self, role: EventRole, is_ahead: bool) {
        if let Some(capture) = &mut self.capture {
            capture.event(role, is_ahead);
        }
    }

    /// Hand over the comments whose place is known, in the order of the
    /// document. After the event with [`EventRole::End`] none is left.
    #[must_use]
    pub fn take(&mut self) -> Vec<(CommentPlace, Comment)> {
        self.capture
            .as_mut()
            .map(|capture| capture.take())
            .unwrap_or_default()
    }
}

/// A comment and the tokens around it.
#[derive(Clone, Debug)]
struct Scanned {
    comment: Comment,
    /// The number of tokens before it.
    before: u64,
    /// Nothing but white space comes before it on its line.
    is_alone: bool,
}

#[derive(Clone, Debug)]
struct Capture {
    /// The comments after the last event.
    // bounded: with `placed`, by `limit` bytes.
    scanned: VecDeque<Scanned>,
    // bounded: see `scanned`.
    placed: Vec<(CommentPlace, Comment)>,
    /// The bytes of `scanned` and `placed`.
    held: usize,
    limit: NonZeroUsize,
    /// A comment did not fit.
    is_full: bool,
    /// The tokens so far.
    tokens: u64,
    /// The tokens up to the end of the last event.
    ended: u64,
    /// The line breaks since the last token or comment.
    breaks: usize,
    /// The last byte was a carriage return.
    is_after_return: bool,
    /// The events so far.
    events: u64,
}

impl Capture {
    const fn new(limit: NonZeroUsize) -> Self {
        Self {
            scanned: VecDeque::new(),
            placed: Vec::new(),
            held: 0,
            limit,
            is_full: false,
            tokens: 0,
            ended: 0,
            // The first line has nothing before it.
            breaks: 1,
            is_after_return: false,
            events: 0,
        }
    }

    fn space(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            // `\r\n` is one line break.
            let is_return = byte == b'\r';
            self.breaks += usize::from(is_return || byte == b'\n' && !self.is_after_return);
            self.is_after_return = is_return;
        }
    }

    /// The comment before this place has an empty line after it, if there is
    /// one: the first line break ends the comment itself.
    fn detach(&mut self) {
        if self.breaks > 1
            && let Some(last) = self.scanned.back_mut()
            // A token since the comment has cleared the line breaks.
            && last.before == self.tokens
        {
            last.comment.detach();
        }
        self.breaks = 0;
        self.is_after_return = false;
    }

    fn token(&mut self) {
        self.detach();
        self.tokens += 1;
    }

    fn comment(&mut self, text: &str, position: DocumentPosition) {
        let is_alone = self.breaks > 0;
        self.detach();
        if size_of::<Comment>() + text.len() > self.limit.get() - self.held {
            self.is_full = true;
            return;
        }
        // The copy has no spare capacity, so this is what was checked.
        let comment = Comment::new(text.to_owned(), position, false);
        self.held += comment.bytes();
        self.scanned.push_back(Scanned {
            comment,
            before: self.tokens,
            is_alone,
        });
    }

    fn event(&mut self, role: EventRole, is_ahead: bool) {
        let first = self.ended;
        self.ended = self.tokens - u64::from(is_ahead);
        let number = EventNumber::new(self.events);
        let previous = self.events.checked_sub(1).map(EventNumber::new);
        self.events += 1;
        let start = self.placed.len();
        while let Some(next) = self.scanned.front()
            && (next.before <= first || next.before < self.ended)
            && let Some(next) = self.scanned.pop_front()
        {
            let place = match previous {
                _ if next.before > first => CommentPlace::Within(number),
                Some(previous) if !next.is_alone => CommentPlace::Beside(previous),
                _ => CommentPlace::Above(number),
            };
            self.placed.push((place, next.comment));
        }
        if previous.is_none() {
            self.settle_start(start, role);
        }
        if role == EventRole::End {
            let rest = self.scanned.drain(..);
            self.placed
                .extend(rest.map(|last| (CommentPlace::End, last.comment)));
        }
    }

    /// The comments before the first prefix are those of the document. So
    /// are those before a header without prefixes, but for the ones directly
    /// above it.
    fn settle_start(&mut self, start: usize, first: EventRole) {
        let above = self.placed[start..]
            .iter_mut()
            .take_while(|(place, _)| matches!(place, CommentPlace::Above(_)));
        let above = above.collect::<Vec<_>>();
        let of_document = match first {
            EventRole::Prefix => above.len(),
            _ => above
                .iter()
                .rposition(|(_, comment)| comment.is_detached())
                .map_or(0, |last| last + 1),
        };
        for (place, _) in above.into_iter().take(of_document) {
            *place = CommentPlace::Start;
        }
    }

    fn take(&mut self) -> Vec<(CommentPlace, Comment)> {
        let taken = std::mem::take(&mut self.placed);
        self.held -= taken
            .iter()
            .map(|(_, comment)| comment.bytes())
            .sum::<usize>();
        taken
    }
}
