//! Codecs that give events or triples with an `async fn`.

use std::{future::poll_fn, io, pin::Pin};

use futures_core::Stream;
use owl_structural_model::{
    Axiom, BytesError, DeclarationContext, DocumentBytes, DocumentEvent, DocumentItem,
    DocumentSyntax, Entity, EventReader, FormatError, FormatErrorKind, FormatInput, NoDeclarations,
    OntologyFormat, OntologyId, OpenedDocument, PassedOver, Pulled, TripleFormat, TripleReader,
};
use rdf_structural_model::{Subject, Term, Triple};
use tokio::io::{AsyncBufReadExt, AsyncRead, BufReader, Lines};

use crate::formats::{OnceFormat, TwiceFormat, held, iri, items, shop};

/// Gives the events that it holds, and gives way to the runtime before each.
struct Held(std::vec::IntoIter<Result<DocumentEvent, FormatError>>);

impl EventReader for Held {
    async fn next_event(&mut self) -> Result<Option<DocumentEvent>, FormatError> {
        tokio::task::yield_now().await;
        self.0.next().transpose()
    }
}

fn class(name: &str) -> DocumentEvent {
    let entity = Entity::class(iri(&format!("https://example.com/{name}")));
    DocumentEvent::Item(DocumentItem::Axiom(Axiom::declaration(entity)))
}

#[tokio::test]
async fn a_reader_opens_a_document_and_ends_after_its_first_error() {
    let ontology = OntologyId::named(iri("https://example.com/shop"));
    let events = vec![
        Ok(DocumentEvent::Ontology(ontology.clone())),
        Ok(class("Customer")),
        Ok(class("Order")),
        Err(FormatError::header("broken here")),
        Ok(class("Place")),
    ];
    let opened = OpenedDocument::from_reader(Held(events.into_iter()))
        .await
        .unwrap();
    assert_eq!(opened.header().id(), &ontology);
    let items = items(opened).await;
    assert_eq!(items.len(), 3);
    assert!(items[0].is_ok() && items[1].is_ok() && items[2].is_err());
}

/// One triple per line; a line that starts with `graph` is in a named graph.
struct Statements;

struct StatementReader<R> {
    lines: Lines<BufReader<R>>,
    named: u64,
}

impl TripleFormat for Statements {
    type Triples<S>
        = StatementReader<S::Reader>
    where
        S: DocumentBytes + 'static;

    fn reads(&self, syntax: DocumentSyntax) -> bool {
        syntax == DocumentSyntax::JsonLd
    }

    async fn triples<S: DocumentBytes + 'static>(
        &self,
        input: &mut FormatInput<'_, S>,
    ) -> Result<Self::Triples<S>, FormatError> {
        Ok(StatementReader {
            lines: BufReader::new(input.read().await?).lines(),
            named: 0,
        })
    }
}

impl<R: AsyncRead + Send + Unpin> TripleReader for StatementReader<R> {
    async fn next_triple(&mut self) -> Result<Option<Triple>, FormatError> {
        while let Some(line) = self.lines.next_line().await.map_err(FormatError::decode)? {
            if line.starts_with("graph") {
                self.named += 1;
                continue;
            }
            let name = iri(&line);
            return Ok(Some(Triple::new(
                Subject::Iri(name.clone()),
                name.clone(),
                Term::Iri(name),
            )));
        }
        Ok(None)
    }

    fn passed_over(&self) -> PassedOver {
        PassedOver::NOTHING.with_named_graph_statements(self.named)
    }
}

#[tokio::test]
async fn the_triples_are_a_stream_and_the_reader_says_what_it_left_out() {
    let location = shop();
    let text = "graph a\nhttps://example.com/a\ngraph b\nhttps://example.com/b\ngraph c\n";
    let mut input = FormatInput::new(held(text), &location, DocumentSyntax::JsonLd);
    assert!(Statements.reads(input.syntax()));
    let mut reader = Statements.triples(&mut input).await.unwrap();

    let mut triples = Pulled::triples(&mut reader);
    let mut count = 0;
    while let Some(triple) = poll_fn(|context| Pin::new(&mut triples).poll_next(context)).await {
        triple.unwrap();
        count += 1;
    }
    drop(triples);
    assert_eq!(count, 2);
    assert_eq!(reader.passed_over().named_graph_statements, 3);
}

/// Reads a document with a line format and says that a script was left out.
#[derive(Clone, Copy)]
struct Partly;

impl OntologyFormat for Partly {
    type Items<S, D>
        = <OnceFormat as OntologyFormat>::Items<S, D>
    where
        S: DocumentBytes + 'static,
        D: DeclarationContext + 'static;

    fn reads(&self, syntax: DocumentSyntax) -> bool {
        OnceFormat.reads(syntax)
    }

    async fn open<S, D>(
        &self,
        input: FormatInput<'_, S>,
        imports: D,
    ) -> Result<OpenedDocument<Self::Items<S, D>>, FormatError>
    where
        S: DocumentBytes + 'static,
        D: DeclarationContext + 'static,
    {
        let opened = OnceFormat.open(input, imports).await?;
        Ok(opened.with_passed_over(PassedOver::NOTHING.with_json_ld_scripts(1)))
    }
}

#[tokio::test]
async fn several_formats_together_keep_what_one_left_out() {
    let location = shop();
    let text = "ontology https://example.com/shop\nclass https://example.com/Customer\n";
    let input = || FormatInput::new(held(text), &location, DocumentSyntax::Functional);
    let formats = (TwiceFormat, TwiceFormat, Partly);
    let opened = formats.open(input(), NoDeclarations).await.unwrap();
    assert_eq!(opened.passed_over().json_ld_scripts, 1);
    let summary = formats.summarize(input()).await.unwrap();
    assert_eq!(summary.passed_over().json_ld_scripts, 1);
}

#[test]
fn an_error_says_what_was_not_read() {
    let error = FormatError::header("the document declares no ontology")
        .passing_over(PassedOver::NOTHING.with_named_graph_statements(2));
    assert_eq!(error.kind(), FormatErrorKind::Header);
    assert_eq!(
        error.to_string(),
        "the document declares no ontology; 2 statements in named graphs were not read"
    );
    let complete = FormatError::header("no ontology").passing_over(PassedOver::NOTHING);
    assert_eq!(complete.to_string(), "no ontology");
}

/// A connection that breaks is not the fault of the document.
#[test]
fn a_source_that_fails_while_it_is_read_is_not_a_broken_document() {
    let reset = io::Error::from(io::ErrorKind::ConnectionReset);
    let text = format!("the document could not be opened or read: {reset}");
    let error = FormatError::read_failed(reset);
    assert_eq!(error.kind(), FormatErrorKind::Source);
    assert_eq!(error.to_string(), text);
    assert!(matches!(
        error.cause().unwrap().downcast_ref(),
        Some(BytesError::Io(_))
    ));
}
