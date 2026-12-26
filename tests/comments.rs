//! Comments of a document, beside its events.

use owl_structural_model::{Comment, DocumentPosition, Occurrences};

#[test]
fn a_comment_tells_its_text_place_and_size() {
    let position = DocumentPosition::START.after(b"Ontology(\n");
    let mut comment = Comment::new(" people ".to_owned(), position, false);
    assert_eq!((comment.text(), comment.position()), (" people ", position));
    assert!(comment.bytes() >= size_of::<Comment>() + 8);
    assert!(!comment.is_detached());
    comment.detach();
    assert_eq!(comment, Comment::new(" people ".to_owned(), position, true));
}

#[test]
fn occurrences_are_counted_from_the_first() {
    let mut comments = Occurrences::default();
    assert_eq!((comments.count(), comments.first()), (0, None));
    let first = DocumentPosition::START.after(b"a\n");
    comments.add(first);
    comments.add(first.after(b"b\n"));
    assert_eq!((comments.count(), comments.first()), (2, Some(first)));
}
