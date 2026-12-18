//! Checked deserialization of class expressions.

use iri_rfc3987::Iri;

use crate::{
    Cardinality, ClassExpression, DataRange, Individual, ObjectPropertyExpression, OperandList,
    OperandSet, StructuralModelError, UnaryDataRange,
};

/// The decoded shape of a [`ClassExpression`], before the data-range arity of
/// `DataSomeValuesFrom` and `DataAllValuesFrom` is checked.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
#[serde(rename = "ClassExpression")]
pub(crate) enum ClassExpressionInput<L, B> {
    Named(Iri<String>),
    // bounded: operands of one decoded structural expression.
    ObjectIntersectionOf(OperandSet<ClassExpression<L, B>, 2>),
    // bounded: operands of one decoded structural expression.
    ObjectUnionOf(OperandSet<ClassExpression<L, B>, 2>),
    ObjectComplementOf(Box<ClassExpression<L, B>>),
    // bounded: members of one decoded structural enumeration.
    ObjectOneOf(OperandSet<Individual<B>, 1>),
    ObjectSomeValuesFrom {
        property: ObjectPropertyExpression,
        filler: Box<ClassExpression<L, B>>,
    },
    ObjectAllValuesFrom {
        property: ObjectPropertyExpression,
        filler: Box<ClassExpression<L, B>>,
    },
    ObjectHasValue {
        property: ObjectPropertyExpression,
        individual: Individual<B>,
    },
    ObjectHasSelf {
        property: ObjectPropertyExpression,
    },
    ObjectMinCardinality {
        cardinality: Cardinality,
        property: ObjectPropertyExpression,
        filler: Box<ClassExpression<L, B>>,
    },
    ObjectMaxCardinality {
        cardinality: Cardinality,
        property: ObjectPropertyExpression,
        filler: Box<ClassExpression<L, B>>,
    },
    ObjectExactCardinality {
        cardinality: Cardinality,
        property: ObjectPropertyExpression,
        filler: Box<ClassExpression<L, B>>,
    },
    DataSomeValuesFrom {
        properties: OperandList<Iri<String>, 1>,
        range: DataRange<L>,
    },
    DataAllValuesFrom {
        properties: OperandList<Iri<String>, 1>,
        range: DataRange<L>,
    },
    DataHasValue {
        property: Iri<String>,
        value: L,
    },
    DataMinCardinality {
        cardinality: Cardinality,
        property: Iri<String>,
        range: UnaryDataRange<L>,
    },
    DataMaxCardinality {
        cardinality: Cardinality,
        property: Iri<String>,
        range: UnaryDataRange<L>,
    },
    DataExactCardinality {
        cardinality: Cardinality,
        property: Iri<String>,
        range: UnaryDataRange<L>,
    },
}

impl<L, B> TryFrom<ClassExpressionInput<L, B>> for ClassExpression<L, B> {
    type Error = StructuralModelError;

    fn try_from(input: ClassExpressionInput<L, B>) -> Result<Self, Self::Error> {
        Ok(match input {
            ClassExpressionInput::Named(operand) => Self::Named(operand),
            ClassExpressionInput::ObjectIntersectionOf(operand) => {
                Self::ObjectIntersectionOf(operand)
            }
            ClassExpressionInput::ObjectUnionOf(operand) => Self::ObjectUnionOf(operand),
            ClassExpressionInput::ObjectComplementOf(operand) => Self::ObjectComplementOf(operand),
            ClassExpressionInput::ObjectOneOf(operand) => Self::ObjectOneOf(operand),
            ClassExpressionInput::ObjectSomeValuesFrom { property, filler } => {
                Self::ObjectSomeValuesFrom { property, filler }
            }
            ClassExpressionInput::ObjectAllValuesFrom { property, filler } => {
                Self::ObjectAllValuesFrom { property, filler }
            }
            ClassExpressionInput::ObjectHasValue {
                property,
                individual,
            } => Self::ObjectHasValue {
                property,
                individual,
            },
            ClassExpressionInput::ObjectHasSelf { property } => Self::ObjectHasSelf { property },
            ClassExpressionInput::ObjectMinCardinality {
                cardinality,
                property,
                filler,
            } => Self::ObjectMinCardinality {
                cardinality,
                property,
                filler,
            },
            ClassExpressionInput::ObjectMaxCardinality {
                cardinality,
                property,
                filler,
            } => Self::ObjectMaxCardinality {
                cardinality,
                property,
                filler,
            },
            ClassExpressionInput::ObjectExactCardinality {
                cardinality,
                property,
                filler,
            } => Self::ObjectExactCardinality {
                cardinality,
                property,
                filler,
            },
            ClassExpressionInput::DataHasValue { property, value } => {
                Self::DataHasValue { property, value }
            }
            ClassExpressionInput::DataMinCardinality {
                cardinality,
                property,
                range,
            } => Self::DataMinCardinality {
                cardinality,
                property,
                range,
            },
            ClassExpressionInput::DataMaxCardinality {
                cardinality,
                property,
                range,
            } => Self::DataMaxCardinality {
                cardinality,
                property,
                range,
            },
            ClassExpressionInput::DataExactCardinality {
                cardinality,
                property,
                range,
            } => Self::DataExactCardinality {
                cardinality,
                property,
                range,
            },
            ClassExpressionInput::DataSomeValuesFrom { properties, range } => {
                Self::require_range_arity(&properties, &range)?;
                Self::DataSomeValuesFrom { properties, range }
            }
            ClassExpressionInput::DataAllValuesFrom { properties, range } => {
                Self::require_range_arity(&properties, &range)?;
                Self::DataAllValuesFrom { properties, range }
            }
        })
    }
}
