//! Data ranges that the structural grammar requires to be unary.

use std::ops::Deref;

use iri_rfc3987::Iri;

use crate::{DataRange, OwlLiteral, StructuralModelError};

const KIND_UNARY_DATA_RANGE: &str = "unary data range";

/// A [`DataRange`] of arity one.
///
/// OWL 2 requires a unary range in `DataMinCardinality`, `DataMaxCardinality`,
/// `DataExactCardinality` (§8.4.5) and `DataPropertyRange` (§9.3.5). Serde
/// encodes it exactly as the wrapped range and rejects an n-ary range on
/// decoding.
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Deserialize)]
#[serde(
    try_from = "DataRange<L>",
    bound(deserialize = "L: serde::Deserialize<'de>")
)]
pub struct UnaryDataRange<L = OwlLiteral>(DataRange<L>);

impl<L> UnaryDataRange<L> {
    /// Create a named unary datatype range.
    #[must_use]
    pub fn datatype(datatype: Iri<String>) -> Self {
        Self(DataRange::datatype(datatype))
    }

    /// Accept a data range of arity one.
    ///
    /// # Errors
    ///
    /// Returns [`StructuralModelError::InvalidFormat`] for an n-ary range.
    pub fn try_new(range: DataRange<L>) -> Result<Self, StructuralModelError> {
        let arity = range.arity();
        if !arity.is_unary() {
            return Err(StructuralModelError::InvalidFormat {
                kind: KIND_UNARY_DATA_RANGE,
                value: format!("data range of arity {arity}"),
                message: "requires a unary data range",
            });
        }
        Ok(Self(range))
    }

    /// Return the wrapped data range.
    #[must_use]
    pub fn as_data_range(&self) -> &DataRange<L> {
        &self.0
    }

    /// Return the wrapped data range by value.
    #[must_use]
    pub fn into_data_range(self) -> DataRange<L> {
        self.0
    }
}

impl<L> TryFrom<DataRange<L>> for UnaryDataRange<L> {
    type Error = StructuralModelError;

    fn try_from(range: DataRange<L>) -> Result<Self, Self::Error> {
        Self::try_new(range)
    }
}

impl<L> From<UnaryDataRange<L>> for DataRange<L> {
    fn from(range: UnaryDataRange<L>) -> Self {
        range.0
    }
}

impl<L> Deref for UnaryDataRange<L> {
    type Target = DataRange<L>;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl<L: serde::Serialize> serde::Serialize for UnaryDataRange<L> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.0.serialize(serializer)
    }
}

impl<L: PartialEq> PartialEq<DataRange<L>> for UnaryDataRange<L> {
    fn eq(&self, other: &DataRange<L>) -> bool {
        self.0 == *other
    }
}
