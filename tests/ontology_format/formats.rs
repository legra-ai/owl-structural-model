//! Two small formats, and sources that give the bytes of a document.

use std::{
    collections::HashSet,
    future::{poll_fn, ready},
    io::{self, Cursor},
    num::NonZeroU64,
    pin::Pin,
    sync::Arc,
};

use futures_core::Stream;
use iri_rfc3987::Iri;
use owl_structural_model::{
    Axiom, BytesError, ClassExpression, DeclarationContext, DocumentBytes, DocumentEvent,
    DocumentItem, DocumentLocation, DocumentPosition, DocumentSyntax, Entity, EntityKind,
    EventItems, FormatError, FormatInput, ImportIri, ObjectPropertyExpression, OntologyFormat,
    OntologyId, OpenedDocument, Passes,
};
use tokio::io::{AsyncBufReadExt, AsyncRead, BufReader, Lines};

pub(super) type Events = Pin<Box<dyn Stream<Item = Result<DocumentEvent, FormatError>> + Send>>;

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
pub(super) struct NoStatement(pub(super) String);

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
pub(super) struct OnceFormat;

/// Reads the properties first and then the lines; stands in for Manchester.
#[derive(Clone, Copy)]
pub(super) struct TwiceFormat;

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
pub(super) struct Replaced(pub(super) bool);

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
pub(super) struct Absent;

impl DocumentBytes for Absent {
    type Reader = Cursor<Vec<u8>>;

    fn open(&mut self) -> impl Future<Output = Result<Self::Reader, BytesError>> + Send {
        ready(Err(io::Error::from(io::ErrorKind::NotFound).into()))
    }
}

pub(super) const SHOP: &str = "ontology https://example.com/shop
import https://example.com/orders
some https://example.com/places
property https://example.com/places
class https://example.com/Customer
";

pub(super) fn iri(value: &str) -> Iri<String> {
    Iri::parse(value).expect("an IRI").into()
}

fn item(axiom: Axiom) -> DocumentEvent {
    DocumentEvent::Item(DocumentItem::Axiom(axiom))
}

pub(super) fn shop() -> DocumentLocation {
    DocumentLocation::new(iri("file:///shop"))
}

pub(super) fn held(text: &str) -> Arc<[u8]> {
    text.as_bytes().into()
}

pub(super) async fn items<S>(document: OpenedDocument<S>) -> Vec<Result<DocumentItem, FormatError>>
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
