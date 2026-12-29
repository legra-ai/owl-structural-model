//! How a document uses a property that it does not declare.

use super::iri_table::Flags;

/// How a document uses a property that it does not declare, for a decoder that
/// has to guess what kind of property it is.
///
/// OWL 2 wants every property declared, in the document or its imports, and
/// says nothing of one that is not. A decoder that its caller allows to guess
/// can read such a property as an annotation property, if it describes an
/// ontology, a class or a property somewhere and no document uses it in the
/// logic. The uses of all documents of an imports closure count together, so
/// each tells its own beside its declarations.
///
/// A use is evidence and no declaration, so it is no
/// [`EntityKind`](crate::EntityKind). A declaration in any of the documents
/// comes before it.
///
/// ```
/// use owl_structural_model::PropertyUse;
///
/// let here = PropertyUse::NONE.annotating();
/// let there = PropertyUse::NONE.in_logic();
/// assert!(here.annotates() && !here.is_in_logic());
/// assert_eq!(here.union(there), here.in_logic());
/// ```
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct PropertyUse {
    annotates: bool,
    in_logic: bool,
}

impl PropertyUse {
    /// The property is not used, or nothing is known of it.
    pub const NONE: Self = Self {
        annotates: false,
        in_logic: false,
    };

    /// This use, and that it describes an ontology, a class or a property.
    #[must_use]
    pub const fn annotating(self) -> Self {
        Self {
            annotates: true,
            ..self
        }
    }

    /// This use, and that it is in the logic: in a restriction, a domain, a
    /// range or another axiom about the property.
    #[must_use]
    pub const fn in_logic(self) -> Self {
        Self {
            in_logic: true,
            ..self
        }
    }

    /// Both uses together.
    #[must_use]
    pub const fn union(self, other: Self) -> Self {
        Self {
            annotates: self.annotates || other.annotates,
            in_logic: self.in_logic || other.in_logic,
        }
    }

    /// Whether the property describes an ontology, a class or a property.
    #[must_use]
    pub const fn annotates(self) -> bool {
        self.annotates
    }

    /// Whether the property is used in the logic.
    #[must_use]
    pub const fn is_in_logic(self) -> bool {
        self.in_logic
    }
}

impl Flags for PropertyUse {
    fn to_byte(self) -> u8 {
        u8::from(self.annotates) | u8::from(self.in_logic) << 1
    }

    fn from_byte(byte: u8) -> Self {
        Self {
            annotates: byte & 1 != 0,
            in_logic: byte & 2 != 0,
        }
    }
}
