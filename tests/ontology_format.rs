//! Formats that a caller supplies: one that reads a document once, one that
//! reads it twice, and both together.
#![cfg(feature = "format")]

use std::{
    collections::HashSet,
    error::Error,
    future::{pending, poll_fn, ready},
    io,
    io::Cursor,
    num::NonZeroU64,
    pin::Pin,
    sync::Arc,
};

use futures_core::Stream;
use iri_rfc3987::Iri;
use owl_structural_model::{
    Axiom, BytesError, ClassExpression, DeclarationContext, DeclarationFacts, DocumentBytes,
    DocumentEvent, DocumentItem, DocumentLocation, DocumentPosition, DocumentSyntax, Entity,
    EntityKind, EventItems, FormatError, FormatErrorKind, FormatInput, ImportIri, NoDeclarations,
    ObjectPropertyExpression, OntologyFormat, OntologyId, OpenedDocument, Passes, ReadOnce,
};
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, BufReader, Lines};

type Events = Pin<Box<dyn Stream<Item = Result<DocumentEvent, FormatError>> + Send>>;

/// A line per event: `ontology`, `import`, `class`, `property`, or `some`
/// with a property, which must be declared.
struct LineReader<R, D> {
    lines: Lines<BufReader<R>>,
    line: u64,
    properties: HashSet<String>,
    imports: D,
}

/// A line that the reader does not understand.
#[derive(Debug, thiserror::Error)]
#[error("{0:?} is no statement")]
struct NoStatement(String);

impl<R: AsyncRead + Send + Unpin, D: DeclarationContext> LineReader<R, D> {
    fn new(bytes: R, properties: HashSet<String>, imports: D) -> Self {
        Self {
            lines: BufReader::new(bytes).lines(),
            line: 0,
            properties,
            imports,
        }
    }

    async fn event(&mut self) -> Result<Option<DocumentEvent>, FormatError> {
        let Some(line) = self.lines.next_line().await.map_err(FormatError::decode)? else {
            return Ok(None);
        };
        self.line += 1;
        let at = NonZeroU64::new(self.line).map(|line| DocumentPosition::new(0, line));
        let refused = || FormatError::decode(NoStatement(line.clone())).at(at);
        let (word, name) = line.split_once(' ').ok_or_else(refused)?;
        let name_iri = iri(name);
        Ok(Some(match word {
            "ontology" => DocumentEvent::Ontology(OntologyId::named(name_iri)),
            "import" => DocumentEvent::Import(ImportIri::new(name_iri)),
            "class" => item(Axiom::declaration(Entity::class(name_iri))),
            "property" => item(Axiom::declaration(Entity::object_property(name_iri))),
            "some" => {
                let imported = self.imports.declared_kinds(&name_iri).await;
                let imported = imported.map_err(FormatError::decode)?;
                if !self.properties.contains(name) && !imported.contains(EntityKind::ObjectProperty)
                {
                    return Err(refused());
                }
                item(Axiom::sub_class_of(
                    ClassExpression::named(iri("https://example.com/Customer")),
                    ClassExpression::object_some_values_from(
                        ObjectPropertyExpression::named(name_iri),
                        ClassExpression::named(iri("https://example.com/Order")),
                    ),
                ))
            }
            _ => return Err(refused()),
        }))
    }
}

/// Reads the lines once; stands in for Functional-Style Syntax.
#[derive(Clone, Copy)]
struct OnceFormat;

/// Reads the properties first and then the lines; stands in for Manchester.
#[derive(Clone, Copy)]
struct TwiceFormat;

fn events<R, D>(reader: LineReader<R, D>) -> Events
where
    R: AsyncRead + Send + Unpin + 'static,
    D: DeclarationContext + 'static,
{
    Box::pin(futures_util::stream::try_unfold(
        reader,
        async |mut reader| Ok(reader.event().await?.map(|event| (event, reader))),
    ))
}

impl OntologyFormat for OnceFormat {
    type Items<S, D>
        = EventItems<Events>
    where
        S: DocumentBytes + 'static,
        D: DeclarationContext + 'static;

    fn reads(&self, syntax: DocumentSyntax) -> bool {
        syntax == DocumentSyntax::Functional
    }

    async fn open<S, D>(
        &self,
        mut input: FormatInput<'_, S>,
        imports: D,
    ) -> Result<OpenedDocument<Self::Items<S, D>>, FormatError>
    where
        S: DocumentBytes + 'static,
        D: DeclarationContext + 'static,
    {
        let reader = LineReader::new(input.read().await?, HashSet::new(), imports);
        OpenedDocument::from_events(events(reader)).await
    }
}

impl OntologyFormat for TwiceFormat {
    type Items<S, D>
        = EventItems<Events>
    where
        S: DocumentBytes + 'static,
        D: DeclarationContext + 'static;

    fn reads(&self, syntax: DocumentSyntax) -> bool {
        syntax == DocumentSyntax::Manchester
    }

    fn passes(&self, _: DocumentSyntax) -> Passes {
        Passes::Two
    }

    async fn open<S, D>(
        &self,
        mut input: FormatInput<'_, S>,
        imports: D,
    ) -> Result<OpenedDocument<Self::Items<S, D>>, FormatError>
    where
        S: DocumentBytes + 'static,
        D: DeclarationContext + 'static,
    {
        let mut lines = BufReader::new(input.read().await?).lines();
        let mut properties = HashSet::new();
        while let Some(line) = lines.next_line().await.map_err(FormatError::decode)? {
            if let Some(name) = line.strip_prefix("property ") {
                properties.insert(name.to_owned());
            }
        }
        let reader = LineReader::new(input.read().await?, properties, imports);
        OpenedDocument::from_events(events(reader)).await
    }
}

/// Another document at the second opening.
struct Replaced(bool);

impl DocumentBytes for Replaced {
    type Reader = Cursor<Vec<u8>>;

    fn open(&mut self) -> impl Future<Output = Result<Self::Reader, BytesError>> + Send {
        ready(if std::mem::replace(&mut self.0, true) {
            Err(BytesError::Changed)
        } else {
            Ok(Cursor::new(SHOP.as_bytes().to_vec()))
        })
    }
}

/// A source that is not there.
struct Absent;

impl DocumentBytes for Absent {
    type Reader = Cursor<Vec<u8>>;

    fn open(&mut self) -> impl Future<Output = Result<Self::Reader, BytesError>> + Send {
        ready(Err(io::Error::from(io::ErrorKind::NotFound).into()))
    }
}

const SHOP: &str = "ontology https://example.com/shop
import https://example.com/orders
some https://example.com/places
property https://example.com/places
class https://example.com/Customer
";

fn iri(value: &str) -> Iri<String> {
    Iri::parse(value).expect("an IRI").into()
}

fn item(axiom: Axiom) -> DocumentEvent {
    DocumentEvent::Item(DocumentItem::Axiom(axiom))
}

fn shop() -> DocumentLocation {
    DocumentLocation::new(iri("file:///shop"))
}

fn held(text: &str) -> Arc<[u8]> {
    text.as_bytes().into()
}

async fn items<S>(document: OpenedDocument<S>) -> Vec<Result<DocumentItem, FormatError>>
where
    S: Stream<Item = Result<DocumentItem, FormatError>> + Unpin,
{
    let (_, mut stream) = document.into_parts();
    let mut items = Vec::new();
    while let Some(item) = poll_fn(|context| Pin::new(&mut stream).poll_next(context)).await {
        items.push(item);
    }
    items
}

async fn read<S: DocumentBytes + 'static>(
    bytes: S,
    syntax: DocumentSyntax,
) -> Result<Vec<Result<DocumentItem, FormatError>>, FormatError> {
    let location = shop();
    let input = FormatInput::new(bytes, &location, syntax);
    let opened = (OnceFormat, TwiceFormat)
        .open(input, NoDeclarations)
        .await?;
    Ok(items(opened).await)
}

#[tokio::test]
async fn a_document_opens_with_its_header_and_streams_its_items() {
    let location = shop();
    let input = FormatInput::new(held(SHOP), &location, DocumentSyntax::Manchester);
    let opened = TwiceFormat.open(input, NoDeclarations).await.unwrap();
    assert_eq!(
        opened.header().id(),
        &OntologyId::named(iri("https://example.com/shop"))
    );
    assert_eq!(opened.header().imports().len(), 1);
    let items = items(opened).await;
    assert_eq!(items.len(), 3);
    assert!(items.iter().all(Result::is_ok));
}

#[tokio::test]
async fn the_provided_functions_answer_from_the_items() {
    let location = shop();
    let input = || FormatInput::new(held(SHOP), &location, DocumentSyntax::Manchester);
    let name = TwiceFormat.name(input()).await.unwrap();
    assert_eq!(
        name,
        Some(OntologyId::named(iri("https://example.com/shop")))
    );
    let customer = iri("https://example.com/Customer");
    let kinds = TwiceFormat
        .declared_kinds(input(), &customer)
        .await
        .unwrap();
    assert!(kinds.contains(EntityKind::Class));
    let (header, facts) = TwiceFormat.summarize(input()).await.unwrap().into_parts();
    assert_eq!(header.imports().len(), 1);
    assert_eq!(facts.len(), 2);
}

#[tokio::test]
async fn a_property_may_be_declared_by_an_import() {
    let text = "ontology https://example.com/shop\nsome https://example.com/places\n";
    let location = shop();
    let input = || FormatInput::new(held(text), &location, DocumentSyntax::Manchester);
    let opened = TwiceFormat.open(input(), NoDeclarations).await;
    let error = opened.err().expect("bytes that can be read once");
    assert_eq!(error.position().unwrap().line().get(), 2);

    let mut imports = DeclarationFacts::new();
    imports.declare(&Entity::object_property(iri("https://example.com/places")));
    let opened = TwiceFormat.open(input(), imports).await.unwrap();
    assert_eq!(items(opened).await.len(), 1);
}

#[tokio::test]
async fn a_source_that_gives_its_bytes_once_serves_a_format_that_reads_once() {
    let text = "ontology https://example.com/shop\nclass https://example.com/Customer\n";
    let once = || ReadOnce::new(Cursor::new(text));
    let read_items = read(once(), DocumentSyntax::Functional).await.unwrap();
    assert_eq!(read_items.len(), 1);

    let formats = (OnceFormat, TwiceFormat);
    assert_eq!(formats.passes(DocumentSyntax::Functional), Passes::One);
    assert_eq!(formats.passes(DocumentSyntax::Manchester), Passes::Two);
    let error = read(once(), DocumentSyntax::Manchester).await.unwrap_err();
    assert_eq!(error.kind(), FormatErrorKind::NeedsSecondRead);
}

#[tokio::test]
async fn a_changed_or_absent_document_is_named_as_such() {
    let changed = read(Replaced(false), DocumentSyntax::Manchester).await;
    assert_eq!(changed.unwrap_err().kind(), FormatErrorKind::Changed);
    let absent = read(Absent, DocumentSyntax::Functional).await.unwrap_err();
    assert_eq!(absent.kind(), FormatErrorKind::Source);
    assert!(absent.source().unwrap().is::<BytesError>());
}

#[tokio::test]
async fn bytes_that_were_already_read_do_not_move_the_position() {
    let mut text = "ontology https://example.com/shop\n".to_owned();
    while text.len() < 80 * 1024 {
        text.push_str("class https://example.com/Customer\n");
    }
    let last = text.lines().count() as u64 + 1;
    text.push_str("nonsense\n");

    let mut rest = Cursor::new(text.clone().into_bytes());
    let mut first = Vec::new();
    (&mut rest)
        .take(64 * 1024)
        .read_to_end(&mut first)
        .await
        .unwrap();
    let chained = ReadOnce::new(Cursor::new(first).chain(rest));

    let whole = read(held(&text), DocumentSyntax::Functional).await.unwrap();
    let chained = read(chained, DocumentSyntax::Functional).await.unwrap();
    assert_eq!(whole.len(), chained.len());
    for mut items in [whole, chained] {
        let error = items.pop().unwrap().unwrap_err();
        assert_eq!(error.position().unwrap().line().get(), last);
        assert_eq!(
            error.to_string(),
            format!("line {last}: \"nonsense\" is no statement")
        );
        assert!(error.source().unwrap().is::<NoStatement>());
        assert!(items.iter().all(Result::is_ok));
    }
}

#[tokio::test]
async fn a_header_that_is_absent_double_or_late_is_an_error() {
    for text in [
        "",
        "class https://example.com/Customer\n",
        "ontology https://example.com/a\nontology https://example.com/b\n",
    ] {
        let error = read(held(text), DocumentSyntax::Functional)
            .await
            .unwrap_err();
        assert_eq!(error.kind(), FormatErrorKind::Header, "{text}");
    }
    for late in ["ontology", "import"] {
        let text = format!(
            "ontology https://example.com/a\nclass https://example.com/B\n{late} https://example.com/c\nclass https://example.com/D\n"
        );
        let items = read(held(&text), DocumentSyntax::Functional).await.unwrap();
        assert_eq!(items.len(), 2);
        let error = items[1].as_ref().unwrap_err();
        assert_eq!(error.kind(), FormatErrorKind::Header);
    }
}

#[tokio::test]
async fn a_tuple_reads_what_its_formats_read_and_refuses_the_rest() {
    /// Reads nothing at all.
    #[derive(Clone, Copy)]
    struct Nothing;
    impl OntologyFormat for Nothing {
        type Items<S, D>
            = EventItems<Events>
        where
            S: DocumentBytes + 'static,
            D: DeclarationContext + 'static;
        fn reads(&self, _: DocumentSyntax) -> bool {
            false
        }
        fn open<S, D>(
            &self,
            _: FormatInput<'_, S>,
            _: D,
        ) -> impl Future<Output = Result<OpenedDocument<Self::Items<S, D>>, FormatError>> + Send
        where
            S: DocumentBytes + 'static,
            D: DeclarationContext + 'static,
        {
            pending()
        }
    }
    async fn check<F: OntologyFormat>(formats: F) {
        let location = shop();
        let input = |syntax| FormatInput::new(held(SHOP), &location, syntax);
        assert!(formats.reads(DocumentSyntax::Manchester));
        assert_eq!(formats.passes(DocumentSyntax::Manchester), Passes::Two);
        let opened = formats
            .open(input(DocumentSyntax::Manchester), NoDeclarations)
            .await
            .unwrap();
        assert_eq!(items(opened).await.len(), 3);
        assert!(!formats.reads(DocumentSyntax::Turtle));
        let error = formats
            .summarize(input(DocumentSyntax::Turtle))
            .await
            .unwrap_err();
        assert_eq!(
            error.kind(),
            FormatErrorKind::Unsupported(DocumentSyntax::Turtle)
        );
        assert!(error.to_string().contains("Turtle"));
    }
    let (n, last) = (Nothing, TwiceFormat);
    check((n, last)).await;
    check((n, n, last)).await;
    check((n, n, n, last)).await;
    check((n, n, n, n, last)).await;
    check((n, n, n, n, n, last)).await;
    check((n, n, n, n, n, n, last)).await;
    check((n, n, n, n, n, n, n, last)).await;
}

#[test]
fn an_error_keeps_its_first_position_and_kind() {
    let place = |line| NonZeroU64::new(line).map(|line| DocumentPosition::new(0, line));
    let limit = FormatError::limit(NoStatement("x".to_owned())).at(place(3));
    let again = FormatError::decode(limit).at(place(9));
    assert_eq!(again.kind(), FormatErrorKind::Limit);
    assert_eq!(again.position(), place(3));
}
