//! Two formats as one.

use std::{
    pin::Pin,
    task::{Context, Poll},
};

use futures_core::Stream;
use iri_rfc3987::Iri;

use super::{DocumentBytes, FormatError, FormatInput, OntologyFormat, Passes};
use crate::{
    DeclarationContext, DeclarationFacts, DocumentItem, DocumentSummary, DocumentSyntax,
    EntityKinds, OntologyId, OpenedDocument, PassedOver,
};

/// The items of a document that one of two formats reads.
#[derive(Debug)]
pub enum EitherItems<A, B> {
    /// Read by the first.
    First(A),
    /// Read by the second.
    Second(B),
}

impl<A, B> Stream for EitherItems<A, B>
where
    A: Stream<Item = Result<DocumentItem, FormatError>> + Unpin,
    B: Stream<Item = Result<DocumentItem, FormatError>> + Unpin,
{
    type Item = Result<DocumentItem, FormatError>;

    fn poll_next(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        match self.get_mut() {
            Self::First(items) => Pin::new(items).poll_next(context),
            Self::Second(items) => Pin::new(items).poll_next(context),
        }
    }
}

impl<A: OntologyFormat, B: OntologyFormat> OntologyFormat for (A, B) {
    type Items<S, D>
        = EitherItems<A::Items<S, D>, B::Items<S, D>>
    where
        S: DocumentBytes + 'static,
        D: DeclarationContext + 'static;

    fn reads(&self, syntax: DocumentSyntax) -> bool {
        self.0.reads(syntax) || self.1.reads(syntax)
    }

    fn passes(&self, syntax: DocumentSyntax) -> Passes {
        if self.0.reads(syntax) {
            self.0.passes(syntax)
        } else {
            self.1.passes(syntax)
        }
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
        if self.0.reads(input.syntax()) {
            let opened = self.0.open(input, declarations).await?;
            Ok(opened.map_items(EitherItems::First))
        } else if self.1.reads(input.syntax()) {
            let opened = self.1.open(input, declarations).await?;
            Ok(opened.map_items(EitherItems::Second))
        } else {
            Err(FormatError::unsupported(input.syntax()))
        }
    }

    fn passed_over<S, D>(&self, items: &Self::Items<S, D>) -> PassedOver
    where
        S: DocumentBytes + 'static,
        D: DeclarationContext + 'static,
    {
        match items {
            EitherItems::First(items) => self.0.passed_over::<S, D>(items),
            EitherItems::Second(items) => self.1.passed_over::<S, D>(items),
        }
    }

    async fn summarize<S>(
        &self,
        input: FormatInput<'_, S>,
    ) -> Result<DocumentSummary<DeclarationFacts>, FormatError>
    where
        S: DocumentBytes + 'static,
    {
        if self.0.reads(input.syntax()) {
            self.0.summarize(input).await
        } else if self.1.reads(input.syntax()) {
            self.1.summarize(input).await
        } else {
            Err(FormatError::unsupported(input.syntax()))
        }
    }

    async fn name<S>(&self, input: FormatInput<'_, S>) -> Result<Option<OntologyId>, FormatError>
    where
        S: DocumentBytes + 'static,
    {
        if self.0.reads(input.syntax()) {
            self.0.name(input).await
        } else if self.1.reads(input.syntax()) {
            self.1.name(input).await
        } else {
            Err(FormatError::unsupported(input.syntax()))
        }
    }

    async fn declared_kinds<S>(
        &self,
        input: FormatInput<'_, S>,
        term: &Iri<String>,
    ) -> Result<EntityKinds, FormatError>
    where
        S: DocumentBytes + 'static,
    {
        if self.0.reads(input.syntax()) {
            self.0.declared_kinds(input, term).await
        } else if self.1.reads(input.syntax()) {
            self.1.declared_kinds(input, term).await
        } else {
            Err(FormatError::unsupported(input.syntax()))
        }
    }
}
