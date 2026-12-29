//! Three to eight formats as one: nested pairs.

use iri_rfc3987::Iri;

use super::{DocumentBytes, EitherItems, FormatError, FormatInput, OntologyFormat, Passes};
use crate::{
    DeclarationContext, DeclarationFacts, DocumentSummary, DocumentSyntax, EntityKinds, OntologyId,
    OpenedDocument, PassedOver,
};

macro_rules! nested {
    ($last:expr) => { &$last };
    ($first:expr, $($rest:expr),+) => { (&$first, nested!($($rest),+)) };
}

macro_rules! nested_items {
    ($last:ident) => { $last::Items<S, D> };
    ($first:ident, $($rest:ident),+) => { EitherItems<$first::Items<S, D>, nested_items!($($rest),+)> };
}

macro_rules! tuple_format {
    ($($format:ident $index:tt),+) => {
        impl<$($format: OntologyFormat),+> OntologyFormat for ($($format,)+) {
            type Items<S, D>
                = nested_items!($($format),+)
            where
                S: DocumentBytes + 'static,
                D: DeclarationContext + 'static;

            fn reads(&self, syntax: DocumentSyntax) -> bool {
                nested!($(self.$index),+).reads(syntax)
            }

            fn passes(&self, syntax: DocumentSyntax) -> Passes {
                nested!($(self.$index),+).passes(syntax)
            }

            async fn open<S, D>(
                &self,
                input: FormatInput<'_, S>,
                declarations: D,
            ) -> Result<OpenedDocument<Self::Items<S, D>>, FormatError>
            where
                S: DocumentBytes + 'static,
                D: DeclarationContext + 'static,
            {
                nested!($(self.$index),+).open(input, declarations).await
            }

            fn passed_over<S, D>(&self, items: &Self::Items<S, D>) -> PassedOver
            where
                S: DocumentBytes + 'static,
                D: DeclarationContext + 'static,
            {
                nested!($(self.$index),+).passed_over::<S, D>(items)
            }

            async fn summarize<S>(
                &self,
                input: FormatInput<'_, S>,
            ) -> Result<DocumentSummary<DeclarationFacts>, FormatError>
            where
                S: DocumentBytes + 'static,
            {
                nested!($(self.$index),+).summarize(input).await
            }

            async fn name<S>(&self, input: FormatInput<'_, S>) -> Result<Option<OntologyId>, FormatError>
            where
                S: DocumentBytes + 'static,
            {
                nested!($(self.$index),+).name(input).await
            }

            async fn declared_kinds<S>(
                &self,
                input: FormatInput<'_, S>,
                term: &Iri<String>,
            ) -> Result<EntityKinds, FormatError>
            where
                S: DocumentBytes + 'static,
            {
                nested!($(self.$index),+).declared_kinds(input, term).await
            }
        }
    };
}

tuple_format!(A 0, B 1, C 2);
tuple_format!(A 0, B 1, C 2, E 3);
tuple_format!(A 0, B 1, C 2, E 3, F 4);
tuple_format!(A 0, B 1, C 2, E 3, F 4, G 5);
tuple_format!(A 0, B 1, C 2, E 3, F 4, G 5, H 6);
tuple_format!(A 0, B 1, C 2, E 3, F 4, G 5, H 6, I 7);
