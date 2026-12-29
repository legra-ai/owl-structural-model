//! The contract between a caller and a format.

use std::{future::poll_fn, pin::Pin};

use futures_core::Stream;
use iri_rfc3987::Iri;

use super::{DocumentBytes, FormatError, FormatInput};
use crate::{
    Axiom, DeclarationContext, DeclarationFacts, DocumentItem, DocumentSummary, DocumentSyntax,
    EntityKinds, NoDeclarations, OntologyId, OpenedDocument, PassedOver,
};

/// How often a format reads one document.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Passes {
    /// Once, from the first byte to the last.
    One,
    /// Twice: the second time with what the first told, such as which
    /// properties the document declares.
    Two,
}

/// Reads ontology documents of one or more syntaxes.
///
/// A tuple of two to eight formats is a format: the first that
/// [`reads`](Self::reads) the syntax opens the document. A caller therefore
/// takes one format, and an application supplies as many as it needs.
///
/// Implementors write plain `async fn`. Only [`reads`](Self::reads) and
/// [`open`](Self::open) are required.
pub trait OntologyFormat: Send + Sync {
    /// The body of one document, pulled one item at a time. It ends after an
    /// error.
    type Items<S, D>: Stream<Item = Result<DocumentItem, FormatError>> + Send + Unpin
    where
        S: DocumentBytes + 'static,
        D: DeclarationContext + 'static;

    /// Whether this format reads `syntax`. The other functions are called
    /// only for a syntax that it reads.
    fn reads(&self, syntax: DocumentSyntax) -> bool;

    /// How often the format reads a document in `syntax`. A caller with bytes
    /// that can be read only once writes them to a file first if this is
    /// [`Two`](Passes::Two).
    fn passes(&self, syntax: DocumentSyntax) -> Passes {
        let _ = syntax;
        Passes::One
    }

    /// The header, then the body as a stream decoded under `declarations`,
    /// the declarations of the document's imports.
    ///
    /// What the opened document [passed over](OpenedDocument::passed_over) is
    /// only complete with [`passed_over`](Self::passed_over), after the last
    /// item.
    ///
    /// # Errors
    ///
    /// Fails when the document cannot be read up to its first item.
    fn open<S, D>(
        &self,
        input: FormatInput<'_, S>,
        declarations: D,
    ) -> impl Future<Output = Result<OpenedDocument<Self::Items<S, D>>, FormatError>> + Send
    where
        S: DocumentBytes + 'static,
        D: DeclarationContext + 'static;

    /// What was left out of the document and is only known after the last of
    /// its `items`, or after an error in them. Before that it is not complete.
    ///
    /// It never repeats what [`open`](Self::open) told: a caller adds the two
    /// with [`PassedOver::and`].
    ///
    /// The provided implementation says that nothing was left out. A format
    /// whose reader can leave out anything must override it, with
    /// [`EventItems::passed_over`](super::EventItems::passed_over) for the
    /// items of an [`EventReader`](super::EventReader); so must a format that
    /// hands the work to another.
    fn passed_over<S, D>(&self, items: &Self::Items<S, D>) -> PassedOver
    where
        S: DocumentBytes + 'static,
        D: DeclarationContext + 'static,
    {
        let _ = items;
        PassedOver::NOTHING
    }

    /// The header and the entities that the document declares.
    ///
    /// The provided implementation opens the document without the imports'
    /// declarations and reads every item. A format overrides it when it can
    /// answer without decoding axioms, or cannot decode without the imports.
    ///
    /// # Errors
    ///
    /// Fails when the document cannot be read.
    fn summarize<S>(
        &self,
        input: FormatInput<'_, S>,
    ) -> impl Future<Output = Result<DocumentSummary<DeclarationFacts>, FormatError>> + Send
    where
        S: DocumentBytes + 'static,
    {
        async move {
            let opened = self.open(input, NoDeclarations).await?;
            let (header, mut items, passed_over) = opened.split();
            let mut facts = DeclarationFacts::new();
            while let Some(item) = next(&mut items).await {
                match item {
                    Ok(item) => facts.observe_item(&item),
                    Err(error) => {
                        let until_then =
                            passed_over.and(self.passed_over::<S, NoDeclarations>(&items));
                        return Err(error.also_passing_over(until_then));
                    }
                }
            }
            let passed_over = passed_over.and(self.passed_over::<S, NoDeclarations>(&items));
            Ok(DocumentSummary::new(header, facts).with_passed_over(passed_over))
        }
    }

    /// The name of the ontology, reading no further than needed; `None` for a
    /// document without an ontology.
    ///
    /// The provided implementation reads the header and never gives `None`:
    /// a document without an ontology is an error of
    /// [`open`](Self::open).
    ///
    /// # Errors
    ///
    /// Fails when the document cannot be read up to its name.
    fn name<S>(
        &self,
        input: FormatInput<'_, S>,
    ) -> impl Future<Output = Result<Option<OntologyId>, FormatError>> + Send
    where
        S: DocumentBytes + 'static,
    {
        async move {
            let opened = self.open(input, NoDeclarations).await?;
            Ok(Some(opened.header().id().clone()))
        }
    }

    /// What the document declares `term` as.
    ///
    /// # Errors
    ///
    /// Fails when the document cannot be read.
    fn declared_kinds<S>(
        &self,
        input: FormatInput<'_, S>,
        term: &Iri<String>,
    ) -> impl Future<Output = Result<EntityKinds, FormatError>> + Send
    where
        S: DocumentBytes + 'static,
    {
        async move {
            let (_, mut items, _) = self.open(input, NoDeclarations).await?.split();
            let mut kinds = EntityKinds::empty();
            while let Some(item) = next(&mut items).await {
                if let DocumentItem::Axiom(Axiom::Declaration { entity, .. }) = item?
                    && entity.iri() == term
                {
                    kinds = kinds.with(entity.kind());
                }
            }
            Ok(kinds)
        }
    }
}

async fn next<I: Stream + Unpin>(items: &mut I) -> Option<I::Item> {
    poll_fn(|context| Pin::new(&mut *items).poll_next(context)).await
}
