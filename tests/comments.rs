//! Comments of a document, beside its events.

use std::num::NonZeroUsize;

use owl_structural_model::{
    Comment, CommentPlace, CommentTrack, DocumentPosition, EventComments, EventNumber, EventRole,
    Occurrences,
};

/// Reads a line-based syntax: `#` starts a comment up to the end of the line,
/// `P` is a prefix, `;` ends an event, `$` ends the document, and any other
/// byte is a token. With `ahead`, an event is known only at the next token.
fn read(text: &str, ahead: bool, limit: usize) -> (CommentTrack, Vec<(CommentPlace, Comment)>) {
    let mut track = CommentTrack::default();
    track.capture(NonZeroUsize::new(limit).unwrap());
    let mut comments = Vec::new();
    let mut pending = None;
    let mut at = 0;
    while let Some(byte) = text.as_bytes().get(at) {
        let rest = &text[at..];
        let role = match byte {
            b' ' | b'\n' | b'\r' => {
                track.space(&[*byte]);
                at += 1;
                continue;
            }
            b'#' => {
                let end = rest.find(['\r', '\n']).unwrap_or(rest.len());
                let position = DocumentPosition::START.after(&text.as_bytes()[..at]);
                track.comment(&rest[1..end], position);
                at += end;
                continue;
            }
            b'P' => Some(EventRole::Prefix),
            b';' => Some(EventRole::Content),
            b'$' => Some(EventRole::End),
            _ => None,
        };
        track.token();
        if let Some(role) = pending.take() {
            track.event(role, true);
            comments.extend(track.take());
        }
        at += 1;
        if ahead && role != Some(EventRole::End) {
            pending = role;
        } else if let Some(role) = role {
            // The comments after the end are read before it is reported.
            if role == EventRole::End {
                for line in text[at..].split('#').skip(1) {
                    track.comment(line, DocumentPosition::START);
                }
                at = text.len();
            }
            track.event(role, false);
            comments.extend(track.take());
        }
    }
    (track, comments)
}

const fn number(event: u64) -> EventNumber {
    EventNumber::new(event)
}

#[test]
fn every_comment_has_its_place() {
    use CommentPlace::{Above, Beside, End, Start, Within};
    let document = "#a\n\n#b\nP #c\n#d\nx #e\n; #f\n\n#g\n\n;#h\n#i\n$ #j";
    let expected = [
        (Start, "a", true),
        (Start, "b", false),
        (Beside(number(0)), "c", false),
        (Above(number(1)), "d", false),
        (Within(number(1)), "e", false),
        (Beside(number(1)), "f", true),
        (Above(number(2)), "g", true),
        (Beside(number(2)), "h", false),
        (Above(number(3)), "i", false),
        (End, "j", false),
    ];
    for document in [document.to_owned(), document.replace('\n', "\r\n")] {
        for ahead in [false, true] {
            let (track, comments) = read(&document, ahead, 1 << 16);
            let found: Vec<_> = comments
                .iter()
                .map(|(place, comment)| (*place, comment.text(), comment.is_detached()))
                .collect();
            assert_eq!(found, expected, "{ahead}");
            assert_eq!(track.seen().count(), 10);
            assert_eq!(track.exceeded(), None);
        }
    }
}

#[test]
fn the_first_event_keeps_the_comments_directly_above_it() {
    for (document, expected) in [
        ("#a\n#b\n;", [CommentPlace::Above(number(0)); 2]),
        ("#a\n#b\nP", [CommentPlace::Start; 2]),
        (
            "#a\n\n#b\n;",
            [CommentPlace::Start, CommentPlace::Above(number(0))],
        ),
    ] {
        let (_, comments) = read(document, false, 1 << 16);
        let places: Vec<_> = comments.into_iter().map(|(place, _)| place).collect();
        assert_eq!(places, expected, "{document:?}");
    }
}

#[test]
fn the_comments_that_are_held_are_limited() {
    let one = size_of::<Comment>() + 1;
    // Taking them makes room.
    let (track, comments) = read(&"#a\n;".repeat(100), false, one);
    assert_eq!((track.exceeded(), comments.len()), (None, 100));

    let (track, _) = read("#a\n#b\n;", false, 2 * one - 1);
    assert_eq!(track.exceeded().unwrap().get(), 2 * one - 1);
    assert_eq!(track.seen().count(), 2);

    // Nobody asked for them, so none is held.
    let mut track = CommentTrack::default();
    track.comment("a", DocumentPosition::START);
    track.event(EventRole::End, false);
    assert!(!track.is_capturing() && track.take().is_empty());
    assert_eq!(track.seen().count(), 1);
}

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

#[test]
fn a_comment_has_lines() {
    let lines = |text: &str| {
        let comment = Comment::new(text.to_owned(), DocumentPosition::START, false);
        comment.lines().map(str::to_owned).collect::<Vec<_>>()
    };
    assert_eq!(lines(""), [""]);
    assert_eq!(lines(" a "), [" a "]);
    assert_eq!(lines("a\nb\r\n\rc\n"), ["a", "b", "", "c", ""]);
}

#[test]
fn a_line_ends_with_one_comment_of_a_single_line() {
    let comment = |text: &str| Comment::new(text.to_owned(), DocumentPosition::START, false);
    let above = [comment("a"), comment("b")];
    let split = |beside: &[Comment]| {
        let comments = EventComments {
            above: &above,
            beside,
        };
        assert!(!comments.is_empty());
        let own = comments.on_own_lines().map(Comment::text);
        (
            own.collect::<Vec<_>>().join(" "),
            comments.at_line_end().map(|it| it.text().to_owned()),
        )
    };
    assert_eq!(split(&[]), ("a b".to_owned(), None));
    let one = Some("c".to_owned());
    assert_eq!(split(&[comment("c")]), ("a b".to_owned(), one.clone()));
    assert_eq!(
        split(&[comment("c"), comment("d")]),
        ("a b d".to_owned(), one)
    );
    assert_eq!(split(&[comment("c\nd")]), ("a b c\nd".to_owned(), None));
    assert!(EventComments::default().is_empty());
}
