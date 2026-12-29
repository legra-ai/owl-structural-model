//! A compact set of entity kinds.

use super::iri_table::Flags;
use crate::EntityKind;

/// The entity kinds one IRI is declared as: a set of at most six kinds.
///
/// OWL 2 punning lets one IRI be declared as several kinds at once.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct EntityKinds(u8);

impl EntityKinds {
    const ALL: [EntityKind; 6] = [
        EntityKind::Class,
        EntityKind::ObjectProperty,
        EntityKind::DataProperty,
        EntityKind::AnnotationProperty,
        EntityKind::NamedIndividual,
        EntityKind::Datatype,
    ];

    /// No kind.
    #[must_use]
    pub const fn empty() -> Self {
        Self(0)
    }

    /// This set plus `kind`.
    #[must_use]
    pub const fn with(self, kind: EntityKind) -> Self {
        Self(self.0 | Self::bit(kind))
    }

    /// Both sets together.
    #[must_use]
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// Whether `kind` is in the set.
    #[must_use]
    pub const fn contains(self, kind: EntityKind) -> bool {
        self.0 & Self::bit(kind) != 0
    }

    /// Whether the set has no kind.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// The kinds in the set, in declaration order of [`EntityKind`].
    pub fn iter(self) -> impl Iterator<Item = EntityKind> {
        Self::ALL
            .into_iter()
            .filter(move |kind| self.contains(*kind))
    }

    const fn bit(kind: EntityKind) -> u8 {
        match kind {
            EntityKind::Class => 1,
            EntityKind::ObjectProperty => 2,
            EntityKind::DataProperty => 4,
            EntityKind::AnnotationProperty => 8,
            EntityKind::NamedIndividual => 16,
            EntityKind::Datatype => 32,
        }
    }
}

impl Flags for EntityKinds {
    fn to_byte(self) -> u8 {
        self.0
    }

    fn from_byte(byte: u8) -> Self {
        Self(byte)
    }
}

impl FromIterator<EntityKind> for EntityKinds {
    fn from_iter<T: IntoIterator<Item = EntityKind>>(iter: T) -> Self {
        iter.into_iter().fold(Self::empty(), Self::with)
    }
}
