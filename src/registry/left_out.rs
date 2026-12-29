//! How many parts of one sort were left out of a document, and the first.

use std::fmt;

use crate::DocumentPosition;

/// Parts of a document that a reader left out for reasons of one sort: how
/// many, and why and where the first one was.
///
/// ```
/// use owl_structural_model::{DocumentPosition, LeftOut};
///
/// let mut left_out = LeftOut::NONE;
/// left_out.add("an invalid IRI", Some(DocumentPosition::START));
/// left_out.add("a relative IRI without a base", None);
/// assert_eq!(left_out.count(), 2);
/// assert_eq!(left_out.first().unwrap().reason(), "an invalid IRI");
/// ```
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct LeftOut {
    count: u64,
    first: Option<FirstLeftOut>,
}

/// The first part that a [`LeftOut`] counted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FirstLeftOut {
    reason: &'static str,
    position: Option<DocumentPosition>,
}

impl LeftOut {
    /// Nothing was left out.
    pub const NONE: Self = Self {
        count: 0,
        first: None,
    };

    /// Count one more. `reason` says what it is, such as `"an invalid IRI"`,
    /// and `position` where it is, if the reader knows.
    pub const fn add(&mut self, reason: &'static str, position: Option<DocumentPosition>) {
        if self.first.is_none() {
            self.first = Some(FirstLeftOut { reason, position });
        }
        self.add_unknown(1);
    }

    /// Count `more` of which nothing else is known.
    pub const fn add_unknown(&mut self, more: u64) {
        self.count = self.count.saturating_add(more);
    }

    /// These parts and then those of `later`: the first stays the first.
    #[must_use]
    pub const fn and(mut self, later: Self) -> Self {
        if self.first.is_none() {
            self.first = later.first;
        }
        self.add_unknown(later.count);
        self
    }

    /// How many parts were left out.
    #[must_use]
    pub const fn count(self) -> u64 {
        self.count
    }

    /// Whether nothing was left out.
    #[must_use]
    pub const fn is_none(self) -> bool {
        self.count == 0
    }

    /// The first one that was told with a reason, by [`add`](Self::add). Others
    /// that [`add_unknown`](Self::add_unknown) counted may be before it.
    #[must_use]
    pub const fn first(self) -> Option<FirstLeftOut> {
        self.first
    }
}

impl FirstLeftOut {
    /// What it is.
    #[must_use]
    pub const fn reason(self) -> &'static str {
        self.reason
    }

    /// Where it is, if the reader knows.
    #[must_use]
    pub const fn position(self) -> Option<DocumentPosition> {
        self.position
    }
}

/// `an invalid IRI in line 12`.
impl fmt::Display for FirstLeftOut {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.reason)?;
        match self.position {
            Some(position) => write!(formatter, " in line {}", position.line()),
            None => Ok(()),
        }
    }
}
