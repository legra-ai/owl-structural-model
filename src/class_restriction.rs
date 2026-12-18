//! Cardinality and data-property restriction constructors.
use crate::ObjectPropertyExpression;
use crate::{
    BuiltInEntity, Cardinality, ClassExpression, DataRange, OperandList, StructuralModelError,
    UnaryDataRange, VocabularyTerm,
};

const KIND_DATA_RESTRICTION: &str = "data restriction";
use iri_rfc3987::Iri;
impl<L, B> ClassExpression<L, B> {
    /// Create an object minimum cardinality restriction; no filler means owl:Thing.
    #[must_use]
    pub fn object_min_cardinality(
        cardinality: Cardinality,
        property: ObjectPropertyExpression,
        filler: Option<Self>,
    ) -> Self {
        Self::ObjectMinCardinality {
            cardinality,
            property,
            filler: Box::new(filler.unwrap_or_else(Self::thing)),
        }
    }
    /// Create an object maximum cardinality restriction; no filler means owl:Thing.
    #[must_use]
    pub fn object_max_cardinality(
        cardinality: Cardinality,
        property: ObjectPropertyExpression,
        filler: Option<Self>,
    ) -> Self {
        Self::ObjectMaxCardinality {
            cardinality,
            property,
            filler: Box::new(filler.unwrap_or_else(Self::thing)),
        }
    }
    /// Create an object exact cardinality restriction; no filler means owl:Thing.
    #[must_use]
    pub fn object_exact_cardinality(
        cardinality: Cardinality,
        property: ObjectPropertyExpression,
        filler: Option<Self>,
    ) -> Self {
        Self::ObjectExactCardinality {
            cardinality,
            property,
            filler: Box::new(filler.unwrap_or_else(Self::thing)),
        }
    }
    /// Create a data some-values restriction with ordered property positions.
    /// # Errors
    /// Rejects an empty property list, and a range whose arity differs from
    /// the number of properties (OWL 2 §8.4).
    pub fn data_some_values_from(
        properties: Vec<Iri<String>>,
        range: DataRange<L>,
    ) -> Result<Self, StructuralModelError> {
        let properties = OperandList::try_new(properties)?;
        Self::require_range_arity(&properties, &range)?;
        Ok(Self::DataSomeValuesFrom { properties, range })
    }
    /// Create a data all-values restriction with ordered property positions.
    /// # Errors
    /// Rejects an empty property list, and a range whose arity differs from
    /// the number of properties (OWL 2 §8.4).
    pub fn data_all_values_from(
        properties: Vec<Iri<String>>,
        range: DataRange<L>,
    ) -> Result<Self, StructuralModelError> {
        let properties = OperandList::try_new(properties)?;
        Self::require_range_arity(&properties, &range)?;
        Ok(Self::DataAllValuesFrom { properties, range })
    }
    /// Create a data-value restriction without evaluating the literal.
    #[must_use]
    pub fn data_has_value(property: Iri<String>, value: L) -> Self {
        Self::DataHasValue { property, value }
    }
    /// Create a data minimum cardinality restriction; no range means rdfs:Literal.
    #[must_use]
    pub fn data_min_cardinality(
        cardinality: Cardinality,
        property: Iri<String>,
        range: Option<UnaryDataRange<L>>,
    ) -> Self {
        Self::DataMinCardinality {
            cardinality,
            property,
            range: range.unwrap_or_else(|| UnaryDataRange::datatype(BuiltInEntity::Literal.iri())),
        }
    }
    /// Create a data maximum cardinality restriction; no range means rdfs:Literal.
    #[must_use]
    pub fn data_max_cardinality(
        cardinality: Cardinality,
        property: Iri<String>,
        range: Option<UnaryDataRange<L>>,
    ) -> Self {
        Self::DataMaxCardinality {
            cardinality,
            property,
            range: range.unwrap_or_else(|| UnaryDataRange::datatype(BuiltInEntity::Literal.iri())),
        }
    }
    /// Create a data exact cardinality restriction; no range means rdfs:Literal.
    #[must_use]
    pub fn data_exact_cardinality(
        cardinality: Cardinality,
        property: Iri<String>,
        range: Option<UnaryDataRange<L>>,
    ) -> Self {
        Self::DataExactCardinality {
            cardinality,
            property,
            range: range.unwrap_or_else(|| UnaryDataRange::datatype(BuiltInEntity::Literal.iri())),
        }
    }

    pub(crate) fn require_range_arity(
        properties: &OperandList<Iri<String>, 1>,
        range: &DataRange<L>,
    ) -> Result<(), StructuralModelError> {
        let arity = range.arity();
        if arity.get() != properties.len() {
            return Err(StructuralModelError::InvalidFormat {
                kind: KIND_DATA_RESTRICTION,
                value: format!(
                    "{} properties and a range of arity {arity}",
                    properties.len()
                ),
                message: "the data range arity must equal the number of data properties",
            });
        }
        Ok(())
    }
}
