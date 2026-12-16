# What Serde support is, and what it is not

Every type in this crate implements Serde, so you can save an axiom as JSON,
Postcard, CBOR or any other Serde format and load it back. That is useful, but
it is easy to expect more from it than it gives. This page explains three
deliberate limits.

## 1. Serde is not a way to read or write Turtle, RDF/XML or functional syntax

**Short answer:** Serde copies the *shape of the Rust types*. RDF and OWL file
formats have a shape defined by the W3C, which is different, and turning one
into the other needs knowledge Serde does not have.

Serde works by walking a value as a tree of structs, enums, lists and maps and
handing each piece to a format such as JSON. The result mirrors the Rust code.
For `SubClassOf(ex:Employee ex:Person)` you get something like
`{"SubClassOf": {"sub_class": …, "super_class": …}}`. That is fine for
exchanging values between Rust programs, but it is not any standard syntax.

The standard formats need things that a generic tree walk cannot provide:

- **RDF formats are graphs, not trees.** In Turtle or RDF/XML one OWL axiom
  becomes several triples linked by blank nodes. An annotated axiom also needs a
  separate `owl:Axiom` node that repeats the axiom's parts (see the
  [file formats guide](https://legra-ai.github.io/owl-profile-validator/formats/)).
  That translation is defined by the
  [OWL 2 to RDF mapping](https://www.w3.org/TR/owl2-mapping-to-rdf/).
- **Reading RDF back needs the whole ontology.** The triple
  `ex:p rdfs:range ex:C` is an object-property range or a data-property range
  depending on *declarations elsewhere in the file* (or in an import). A
  deserializer that sees one value at a time cannot decide.
- **Syntax details are not structure.** Prefixes, base IRIs, comments, list
  syntax and error positions (line/column) belong to a concrete syntax, not to
  the model.
- **Graph-sized input must stream.** A Serde deserializer builds complete values
  in memory; a parser for a large ontology has to produce axioms one at a time.
- **Refactoring must not change a standard.** If the file format were derived
  from the Rust types, renaming a field would silently change the output.

So each syntax has its own codec crate with its own grammar and W3C conformance
tests, and none of them depends on Serde:
[owl-functional-codec](https://legra-ai.github.io/owl-functional-codec/),
[owl-xml-codec](https://legra-ai.github.io/owl-xml-codec/),
[owl-manchester-codec](https://legra-ai.github.io/owl-manchester-codec/),
[owl-rdf-mapping](https://legra-ai.github.io/owl-rdf-mapping/) (axioms ↔
triples) and the RDF codecs listed in the [ecosystem map](../ECOSYSTEM.md).
OWL functional syntax is the closest to the model's shape, but even there a
hand-written codec gives the exact W3C keywords, prefixes and precise error
messages.

## 2. Serde output is not "canonical identity bytes"

**What canonical identity bytes are:** one fixed byte sequence per *logical*
value, such that two values that mean the same thing always produce exactly the
same bytes. You need that whenever bytes stand in for identity: computing a
hash or content address, signing a value, or detecting duplicates by comparing
bytes.

**Why Serde output does not qualify:**

- **It keeps the source order and duplicates.** In OWL,
  `EquivalentClasses(A B)` and `EquivalentClasses(B A A)` are the same axiom, and
  this crate's `==` and `Hash` treat them as equal. Serde deliberately keeps the
  operands exactly as written, so the round trip is faithful — and therefore
  the two produce different bytes.
- **Bytes depend on the format.** JSON whitespace, number spelling and map
  ordering, or Postcard's integer encoding, all change the bytes without
  changing the value.
- **Bytes depend on the Rust types.** Adding an enum variant or renaming a field
  changes the output.
- **Blank nodes have no canonical name.** `_:b1` and `_:x` can denote the same
  structure. Choosing canonical labels is a hard problem with its own W3C
  standard, [RDF Dataset Canonicalization](https://www.w3.org/TR/rdf-canon/).

A canonical form needs its own versioned specification: which order, which
de-duplication, which blank-node labelling, which byte layout, and a version tag
so that hashes stay comparable over time. That is a separate design for a layer
that needs content addressing. This crate keeps a faithful model and documents
that its Serde output is *not* that form, so nobody hashes it by accident.

If you only need to know whether two values are structurally equal, use `==` or
`Hash` from this crate; they already ignore order and duplicates.

## 3. Serde output is not a stable storage protocol

You can store Serde output, but the crate does not promise that bytes written
by one version will load in the next. The model follows the OWL 2 grammar
exactly and still evolves, and there is no version header or migration path in
the encoding. For long-term storage, use a standard syntax through one of the
codecs above (they are defined by W3C and do not change with Rust refactors), or
define your own versioned format.

## Why Postcard is only a test dependency

[Postcard](https://docs.rs/postcard) is a compact binary Serde format. The
tests run every value through both JSON and Postcard because the two catch
different mistakes:

- JSON is *self-describing*: a decoder can look at the input and guess what
  comes next. Postcard is not, so it catches Serde implementations that only
  work when the format describes itself.
- Postcard has **no recursion limit** of its own, so it proves that the crate's
  own nesting checks protect the stack.
- Postcard can **lend** strings and bytes straight from the input buffer, which
  exercises borrowed (zero-copy) decoding.

The crate itself never encodes anything; the caller chooses the format. Making
Postcard a normal dependency would add a dependency every user pays for and
would suggest that Postcard is the official encoding — which, per the sections
above, there is none of.
