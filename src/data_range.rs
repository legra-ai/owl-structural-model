//! Structural OWL 2 data ranges and datatype facets.

use iri_rfc3987::Iri;

use crate::data_range_input::DataRangeInput;
use crate::{DataArity, DataRangeKind, OperandSet, OwlLiteral, StructuralModelError};

const KIND_DATA_RANGE: &str = "data range";

/// A datatype facet IRI paired with an exact literal restriction value.
///
/// Whether a facet and value belong to a datatype's facet space is a semantic
/// validation concern, not a structural constructor invariant.
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FacetRestriction<L = OwlLiteral> {
    facet: Iri<String>,
    value: L,
}

impl<L> FacetRestriction<L> {
    /// Create a structural facet restriction without evaluating its literal.
    #[must_use]
    pub fn new(facet: Iri<String>, value: L) -> Self {
        Self { facet, value }
    }

    /// Return the constraining facet IRI.
    #[must_use]
    pub fn facet(&self) -> &Iri<String> {
        &self.facet
    }

    /// Return the exact restriction literal.
    #[must_use]
    pub fn value(&self) -> &L {
        &self.value
    }
}

/// An OWL 2 data range of any arity, independent of any datatype evaluator or
/// RDF store.
///
/// Every form except [`DataRange::NaryDatatype`] built only from unary operands
/// is unary. Constructors and deserialization enforce the arity rules of OWL 2
/// §7: `DataIntersectionOf` and `DataUnionOf` operands share one arity,
/// `DataComplementOf` keeps its operand's arity, and `DataOneOf` and
/// `DatatypeRestriction` are unary.
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
#[serde(
    try_from = "DataRangeInput<L>",
    bound(deserialize = "L: serde::Deserialize<'de>")
)]
pub enum DataRange<L = OwlLiteral> {
    /// A named unary datatype.
    Datatype(Iri<String>),
    /// Intersection of at least two data ranges.
    // bounded: operands of one caller-owned structural expression.
    DataIntersectionOf(OperandSet<Self, 2>),
    /// Union of at least two data ranges.
    // bounded: operands of one caller-owned structural expression.
    DataUnionOf(OperandSet<Self, 2>),
    /// Complement of one data range.
    DataComplementOf(Box<Self>),
    /// Enumeration of at least one literal, preserving exact lexical forms.
    // bounded: literals in one caller-owned structural enumeration.
    DataOneOf(OperandSet<L, 1>),
    /// A named datatype restricted by at least one facet/value pair.
    DatatypeRestriction {
        /// The restricted datatype.
        datatype: Iri<String>,
        /// Structural restrictions, interpreted conjunctively.
        // bounded: facets of one caller-owned structural restriction.
        restrictions: OperandSet<FacetRestriction<L>, 1>,
    },
    /// A named datatype of arity two or more, which only an extended datatype
    /// map can supply. Its arity is part of the structural value, because the
    /// IRI alone does not determine it. It is the last variant so that the
    /// variant indices of the unary forms stay stable.
    NaryDatatype {
        /// The datatype IRI.
        datatype: Iri<String>,
        /// The datatype arity, at least two.
        arity: DataArity,
    },
}

impl<L> DataRange<L> {
    /// Create a named datatype range.
    #[must_use]
    pub fn datatype(datatype: Iri<String>) -> Self {
        Self::Datatype(datatype)
    }

    /// Create a named datatype of arity two or more.
    ///
    /// # Errors
    ///
    /// Returns [`StructuralModelError::InvalidFormat`] for a unary arity; a
    /// unary datatype is [`DataRange::Datatype`].
    pub fn nary_datatype(
        datatype: Iri<String>,
        arity: DataArity,
    ) -> Result<Self, StructuralModelError> {
        Self::require_nary(arity)?;
        Ok(Self::NaryDatatype { datatype, arity })
    }

    /// Create an intersection of data ranges of one arity.
    ///
    /// # Errors
    ///
    /// Returns [`StructuralModelError::InvalidFormat`] for fewer than two
    /// operands or for operands of different arities.
    pub fn data_intersection_of(operands: Vec<Self>) -> Result<Self, StructuralModelError> {
        let operands = OperandSet::try_new(operands)?;
        Self::require_uniform_arity(&operands)?;
        Ok(Self::DataIntersectionOf(operands))
    }

    /// Create a union of data ranges of one arity.
    ///
    /// # Errors
    ///
    /// Returns [`StructuralModelError::InvalidFormat`] for fewer than two
    /// operands or for operands of different arities.
    pub fn data_union_of(operands: Vec<Self>) -> Result<Self, StructuralModelError> {
        let operands = OperandSet::try_new(operands)?;
        Self::require_uniform_arity(&operands)?;
        Ok(Self::DataUnionOf(operands))
    }

    /// Create the complement of a data range.
    #[must_use]
    pub fn data_complement_of(operand: Self) -> Self {
        Self::DataComplementOf(Box::new(operand))
    }

    /// Create a literal enumeration without normalizing datatype values.
    ///
    /// # Errors
    ///
    /// Returns [`StructuralModelError::InvalidFormat`] for zero literals.
    pub fn data_one_of(literals: Vec<L>) -> Result<Self, StructuralModelError> {
        Ok(Self::DataOneOf(OperandSet::try_new(literals)?))
    }

    /// Create a restricted datatype without evaluating its facets or values.
    ///
    /// # Errors
    ///
    /// Returns [`StructuralModelError::InvalidFormat`] for zero facet restrictions.
    pub fn datatype_restriction(
        datatype: Iri<String>,
        restrictions: Vec<FacetRestriction<L>>,
    ) -> Result<Self, StructuralModelError> {
        Ok(Self::DatatypeRestriction {
            datatype,
            restrictions: OperandSet::try_new(restrictions)?,
        })
    }
}

impl<L> DataRange<L> {
    /// Return the standard data-range family without evaluating datatype values.
    #[must_use]
    pub fn kind(&self) -> DataRangeKind {
        match self {
            Self::Datatype(_) | Self::NaryDatatype { .. } => DataRangeKind::Datatype,
            Self::DataIntersectionOf(_) => DataRangeKind::DataIntersectionOf,
            Self::DataUnionOf(_) => DataRangeKind::DataUnionOf,
            Self::DataComplementOf(_) => DataRangeKind::DataComplementOf,
            Self::DataOneOf(_) => DataRangeKind::DataOneOf,
            Self::DatatypeRestriction { .. } => DataRangeKind::DatatypeRestriction,
        }
    }

    /// Return the number of data values in each tuple of this range.
    ///
    /// Boolean operands share one arity by construction, so the first operand
    /// decides; the walk follows one path from the root.
    #[must_use]
    pub fn arity(&self) -> DataArity {
        let mut range = self;
        loop {
            match range {
                Self::NaryDatatype { arity, .. } => return *arity,
                Self::DataIntersectionOf(operands) | Self::DataUnionOf(operands) => {
                    range = &operands[0];
                }
                Self::DataComplementOf(operand) => range = operand,
                Self::Datatype(_) | Self::DataOneOf(_) | Self::DatatypeRestriction { .. } => {
                    return DataArity::UNARY;
                }
            }
        }
    }

    pub(crate) fn require_nary(arity: DataArity) -> Result<(), StructuralModelError> {
        if arity.is_unary() {
            return Err(StructuralModelError::InvalidFormat {
                kind: KIND_DATA_RANGE,
                value: format!("NaryDatatype of arity {arity}"),
                message: "an n-ary datatype has arity two or more; use Datatype",
            });
        }
        Ok(())
    }

    pub(crate) fn require_uniform_arity(operands: &[Self]) -> Result<(), StructuralModelError> {
        let Some((first, rest)) = operands.split_first() else {
            return Ok(());
        };
        let expected = first.arity();
        match rest
            .iter()
            .map(Self::arity)
            .find(|arity| *arity != expected)
        {
            Some(found) => Err(StructuralModelError::InvalidFormat {
                kind: KIND_DATA_RANGE,
                value: format!("operands of arity {expected} and {found}"),
                message: "boolean data-range operands must share one arity",
            }),
            None => Ok(()),
        }
    }
}
