//! Checked deserialization of data ranges.

use iri_rfc3987::Iri;

use crate::{DataArity, DataRange, FacetRestriction, OperandSet, StructuralModelError};

/// The decoded shape of a [`DataRange`], before its arity rules are checked.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
#[serde(rename = "DataRange")]
pub(crate) enum DataRangeInput<L> {
    Datatype(Iri<String>),
    // bounded: operands of one decoded structural expression.
    DataIntersectionOf(OperandSet<DataRange<L>, 2>),
    // bounded: operands of one decoded structural expression.
    DataUnionOf(OperandSet<DataRange<L>, 2>),
    DataComplementOf(Box<DataRange<L>>),
    // bounded: literals of one decoded structural enumeration.
    DataOneOf(OperandSet<L, 1>),
    DatatypeRestriction {
        datatype: Iri<String>,
        // bounded: facets of one decoded structural restriction.
        restrictions: OperandSet<FacetRestriction<L>, 1>,
    },
    NaryDatatype {
        datatype: Iri<String>,
        arity: DataArity,
    },
}

impl<L> TryFrom<DataRangeInput<L>> for DataRange<L> {
    type Error = StructuralModelError;

    fn try_from(input: DataRangeInput<L>) -> Result<Self, Self::Error> {
        Ok(match input {
            DataRangeInput::Datatype(datatype) => Self::Datatype(datatype),
            DataRangeInput::NaryDatatype { datatype, arity } => {
                Self::require_nary(arity)?;
                Self::NaryDatatype { datatype, arity }
            }
            DataRangeInput::DataIntersectionOf(operands) => {
                Self::require_uniform_arity(&operands)?;
                Self::DataIntersectionOf(operands)
            }
            DataRangeInput::DataUnionOf(operands) => {
                Self::require_uniform_arity(&operands)?;
                Self::DataUnionOf(operands)
            }
            DataRangeInput::DataComplementOf(operand) => Self::DataComplementOf(operand),
            DataRangeInput::DataOneOf(literals) => Self::DataOneOf(literals),
            DataRangeInput::DatatypeRestriction {
                datatype,
                restrictions,
            } => Self::DatatypeRestriction {
                datatype,
                restrictions,
            },
        })
    }
}
