//! A borrowed format is a format.

use iri_rfc3987::Iri;

use super::{DocumentBytes, FormatError, FormatInput, OntologyFormat, Passes};
use crate::{
    DeclarationContext, DeclarationFacts, DocumentSummary, DocumentSyntax, EntityKinds, OntologyId,
    OpenedDocument, PassedOver,
};

impl<F: OntologyFormat + ?Sized> OntologyFormat for &F {
    type Items<S, D>
        = F::Items<S, D>
    where
        S: DocumentBytes + 'static,
        D: DeclarationContext + 'static;

    fn reads(&self, syntax: DocumentSyntax) -> bool {
        F::reads(self, syntax)
    }

    fn passes(&self, syntax: DocumentSyntax) -> Passes {
        F::passes(self, syntax)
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
        F::open(self, input, declarations).await
    }

    fn passed_over<S, D>(&self, items: &Self::Items<S, D>) -> PassedOver
    where
        S: DocumentBytes + 'static,
        D: DeclarationContext + 'static,
    {
        F::passed_over::<S, D>(self, items)
    }

    async fn summarize<S>(
        &self,
        input: FormatInput<'_, S>,
    ) -> Result<DocumentSummary<DeclarationFacts>, FormatError>
    where
        S: DocumentBytes + 'static,
    {
        F::summarize(self, input).await
    }

    async fn name<S>(&self, input: FormatInput<'_, S>) -> Result<Option<OntologyId>, FormatError>
    where
        S: DocumentBytes + 'static,
    {
        F::name(self, input).await
    }

    async fn declared_kinds<S>(
        &self,
        input: FormatInput<'_, S>,
        term: &Iri<String>,
    ) -> Result<EntityKinds, FormatError>
    where
        S: DocumentBytes + 'static,
    {
        F::declared_kinds(self, input, term).await
    }
}
