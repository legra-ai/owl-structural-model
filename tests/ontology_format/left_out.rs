//! What a format knows only after the last item that it left out.

use std::{
    future::{poll_fn, ready},
    pin::Pin,
};

use futures_core::Stream;
use iri_rfc3987::Iri;
use owl_structural_model::{
    DeclarationContext, DocumentBytes, DocumentEvent, DocumentItem, DocumentPosition,
    DocumentSyntax, EventItems, EventReader, FormatError, FormatErrorKind, FormatInput, LeftOut,
    NoDeclarations, OntologyFormat, OntologyId, OpenedDocument, PassedOver, Pulled,
};

use crate::formats::{OnceFormat, SHOP, TwiceFormat, held, iri, shop};

const SYNTAX: DocumentSyntax = DocumentSyntax::Obo;

/// Gives one annotation, or an error in its place, and leaves out a part
/// before and after it. `open` tells of a script.
struct Leaving {
    fails: bool,
}

struct Parts {
    step: u8,
    fails: bool,
    left_out: LeftOut,
}

impl EventReader for Parts {
    fn next_event(
        &mut self,
    ) -> impl Future<Output = Result<Option<DocumentEvent>, FormatError>> + Send {
        self.step += 1;
        ready(match self.step {
            1 => Ok(Some(DocumentEvent::Ontology(OntologyId::named(name())))),
            2 => {
                self.left_out.add("a macro", Some(DocumentPosition::START));
                Ok(Some(DocumentEvent::Item(note())))
            }
            3 if self.fails => Err(FormatError::decode("it breaks here")),
            3 => {
                self.left_out.add("an unknown frame", None);
                Ok(Some(DocumentEvent::Item(note())))
            }
            _ => Ok(None),
        })
    }

    fn passed_over(&self) -> PassedOver {
        PassedOver::NOTHING.with_parts_without_axiom(self.left_out)
    }
}

fn name() -> Iri<String> {
    iri("https://example.com/shop")
}

fn note() -> DocumentItem {
    use owl_structural_model::{Annotation, AnnotationValue};
    DocumentItem::OntologyAnnotation(Box::new(Annotation::new(
        name(),
        AnnotationValue::Iri(name()),
    )))
}

impl OntologyFormat for Leaving {
    type Items<S, D>
        = EventItems<Pulled<'static, DocumentEvent>>
    where
        S: DocumentBytes + 'static,
        D: DeclarationContext + 'static;

    fn reads(&self, syntax: DocumentSyntax) -> bool {
        syntax == SYNTAX
    }

    async fn open<S, D>(
        &self,
        _: FormatInput<'_, S>,
        _: D,
    ) -> Result<OpenedDocument<Self::Items<S, D>>, FormatError>
    where
        S: DocumentBytes + 'static,
        D: DeclarationContext + 'static,
    {
        let parts = Parts {
            step: 0,
            fails: self.fails,
            left_out: LeftOut::NONE,
        };
        let opened = OpenedDocument::from_reader(parts).await?;
        Ok(opened.with_passed_over(PassedOver::NOTHING.with_json_ld_scripts(1)))
    }

    fn passed_over<S, D>(&self, items: &Self::Items<S, D>) -> PassedOver
    where
        S: DocumentBytes + 'static,
        D: DeclarationContext + 'static,
    {
        items.passed_over()
    }
}

/// What `format` tells before the first item, after it, and at the end.
async fn told(format: impl OntologyFormat, syntax: DocumentSyntax) -> [PassedOver; 3] {
    let location = shop();
    told_of(&format, FormatInput::new(held(SHOP), &location, syntax)).await
}

async fn told_of<F: OntologyFormat, S: DocumentBytes + 'static>(
    format: &F,
    input: FormatInput<'_, S>,
) -> [PassedOver; 3] {
    let (_, mut items, before) = format.open(input, NoDeclarations).await.unwrap().split();
    let _first = next(&mut items).await;
    let halfway = format.passed_over::<S, NoDeclarations>(&items);
    while next(&mut items).await.is_some() {}
    let end = format.passed_over::<S, NoDeclarations>(&items);
    [before, halfway, end]
}

async fn next<I: Stream + Unpin>(items: &mut I) -> Option<I::Item> {
    poll_fn(|context| Pin::new(&mut *items).poll_next(context)).await
}

/// A format that forgets to ask the one inside would say nothing, and nobody
/// would notice.
#[tokio::test]
async fn every_wrapper_hands_on_what_was_left_out() {
    let whole = Leaving { fails: false };
    let expected = told(&whole, SYNTAX).await;
    let [before, halfway, end] = expected;
    assert_eq!(before, PassedOver::NOTHING.with_json_ld_scripts(1));
    assert_eq!(halfway, PassedOver::NOTHING);
    assert_eq!(end.without_axiom.count(), 2);
    assert_eq!(end.without_axiom.first().unwrap().reason(), "a macro");
    assert_eq!(end.json_ld_scripts, 0, "open told that already");

    let (a, b) = (&whole, &OnceFormat);
    assert_eq!(told(&a, SYNTAX).await, expected);
    assert_eq!(told((a, b), SYNTAX).await, expected);
    assert_eq!(told((b, a), SYNTAX).await, expected);
    assert_eq!(told((b, b, a), SYNTAX).await, expected);
    assert_eq!(told((b, a, b, b), SYNTAX).await, expected);
    assert_eq!(told((b, b, b, b, a), SYNTAX).await, expected);
    assert_eq!(told((b, b, b, b, b, a), SYNTAX).await, expected);
    assert_eq!(told((b, b, b, b, b, b, a), SYNTAX).await, expected);
    assert_eq!(told((b, b, b, b, b, b, b, a), SYNTAX).await, expected);
}

/// `TwiceFormat` is written as before there was such a function.
#[tokio::test]
async fn a_format_that_says_nothing_of_it_left_nothing_out() {
    let told = told(
        (Leaving { fails: false }, TwiceFormat),
        DocumentSyntax::Manchester,
    )
    .await;
    assert_eq!(told, [PassedOver::NOTHING; 3]);
}

#[tokio::test]
async fn the_summary_adds_both_together() {
    let location = shop();
    let input = || FormatInput::new(held(SHOP), &location, SYNTAX);
    let format = (OnceFormat, Leaving { fails: false });
    let summary = format.summarize(input()).await.unwrap();
    assert_eq!(
        summary.passed_over().to_string(),
        "1 script with JSON-LD was not read; \
         2 parts of the document have no axiom in OWL 2, the first is a macro in line 1"
    );
}

#[tokio::test]
async fn an_error_keeps_what_was_left_out_until_then() {
    let broken = Leaving { fails: true };
    let [_, _, end] = told(&broken, SYNTAX).await;
    assert_eq!(end.without_axiom.count(), 1);

    let location = shop();
    let input = FormatInput::new(held(SHOP), &location, SYNTAX);
    let error = broken.summarize(input).await.unwrap_err();
    assert_eq!(error.kind(), FormatErrorKind::Decode);
    assert_eq!(error.passed_over().without_axiom.count(), 1);
    assert_eq!(error.passed_over().json_ld_scripts, 1);
}

/// The header is read by `open`, so there are no items to ask after its error.
#[tokio::test]
async fn an_error_in_the_header_keeps_it_as_well() {
    let nothing_first = Parts {
        step: 2,
        fails: true,
        left_out: LeftOut::NONE.and({
            let mut left_out = LeftOut::NONE;
            left_out.add("a macro", None);
            left_out
        }),
    };
    let error = OpenedDocument::from_reader(nothing_first)
        .await
        .unwrap_err();
    assert_eq!(error.passed_over().without_axiom.count(), 1);
}
