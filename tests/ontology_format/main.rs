//! Formats that a caller supplies: one that reads a document once, one that
//! reads it twice, and both together.
#![cfg(feature = "format")]

mod formats;

use std::{
    error::Error as _,
    future::{pending, poll_fn},
    io::Cursor,
    num::NonZeroU64,
    pin::Pin,
};

use formats::{
    Absent, Events, NoStatement, OnceFormat, Replaced, SHOP, TwiceFormat, held, iri, shop,
};
use futures_core::Stream;
use owl_structural_model::{
    BytesError, DeclarationContext, DeclarationFacts, DocumentBytes, DocumentItem,
    DocumentPosition, DocumentSyntax, Entity, EntityKind, EventItems, FormatError, FormatErrorKind,
    FormatInput, NoDeclarations, OntologyFormat, OntologyId, OpenedDocument, Passes, ReadOnce,
};
use tokio::io::AsyncReadExt;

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
    assert!(absent.cause().unwrap().is::<BytesError>());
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
        assert!(error.cause().unwrap().is::<NoStatement>());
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
fn a_printed_chain_of_errors_says_nothing_twice() {
    #[derive(Debug, thiserror::Error)]
    #[error("the literal has no end")]
    struct Codec(#[source] std::num::ParseIntError);
    let number = "x".parse::<u8>().unwrap_err();
    let absent = std::io::Error::from(std::io::ErrorKind::NotFound);
    for (error, expected) in [
        (
            FormatError::decode(Codec(number.clone())),
            vec!["the literal has no end".to_owned(), number.to_string()],
        ),
        (
            FormatError::from(BytesError::from(std::io::Error::from(absent.kind()))),
            vec![format!("the document could not be opened: {absent}")],
        ),
        (
            FormatError::unsupported(DocumentSyntax::RdfXml),
            vec!["no format was given for RDF/XML".to_owned()],
        ),
    ] {
        let mut chain = vec![error.to_string()];
        let mut next = error.source();
        while let Some(source) = next {
            chain.push(source.to_string());
            next = source.source();
        }
        assert_eq!(chain, expected);
    }
}

#[test]
fn an_error_keeps_its_first_position_and_kind() {
    let place = |line| NonZeroU64::new(line).map(|line| DocumentPosition::new(0, line));
    let limit = FormatError::limit(NoStatement("x".to_owned())).at(place(3));
    let again = FormatError::decode(limit).at(place(9));
    assert_eq!(again.kind(), FormatErrorKind::Limit);
    assert_eq!(again.position(), place(3));
}
