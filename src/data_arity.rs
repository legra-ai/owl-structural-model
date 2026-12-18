//! The arity of an OWL 2 data range.

use std::fmt::{Display, Formatter};
use std::num::NonZeroUsize;

use crate::StructuralModelError;

const KIND_DATA_ARITY: &str = "data arity";

/// The number of data values in each tuple of a data range (OWL 2 §7).
///
/// Every datatype of the OWL 2 datatype map is unary. A datatype map may add
/// n-ary datatypes; n-ary data ranges are then built from them, and
/// `DataSomeValuesFrom`/`DataAllValuesFrom` over n data properties require an
/// n-ary range.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
#[serde(transparent)]
pub struct DataArity(NonZeroUsize);

impl DataArity {
    /// The arity of every OWL 2 datatype-map datatype and of every data range
    /// built from unary ranges.
    pub const UNARY: Self = Self(NonZeroUsize::MIN);

    /// Create an arity from a tuple length.
    ///
    /// # Errors
    ///
    /// Returns [`StructuralModelError::InvalidFormat`] for zero.
    pub fn try_new(arity: usize) -> Result<Self, StructuralModelError> {
        NonZeroUsize::new(arity)
            .map(Self)
            .ok_or_else(|| StructuralModelError::InvalidFormat {
                kind: KIND_DATA_ARITY,
                value: arity.to_string(),
                message: "requires at least one position",
            })
    }

    /// Return the tuple length.
    #[must_use]
    pub fn get(self) -> usize {
        self.0.get()
    }

    /// Whether this is the arity of a unary data range.
    #[must_use]
    pub fn is_unary(self) -> bool {
        self == Self::UNARY
    }
}

impl Display for DataArity {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(formatter)
    }
}
