//! Where a document says that a copy of an imported ontology is.

use std::{collections::HashSet, convert::Infallible};

use iri_rfc3987::{Iri, IriRef};
use owl_structural_model::{ImportIri, OntologyId, RegistryError};

fn iri(text: &str) -> Iri<String> {
    Iri::parse(text).expect("an IRI").into()
}

fn stated(locations: &[&str]) -> ImportIri {
    ImportIri::new(iri("http://example.org/base")).with_stated_locations(
        locations
            .iter()
            .map(|text| IriRef::parse(text).expect("a reference").into()),
    )
}

fn not_found(import: ImportIri) -> String {
    RegistryError::<Infallible, u8>::ImportNotFound {
        importer: Box::new(OntologyId::named(iri("http://example.org/shop"))),
        import: Box::new(import),
    }
    .to_string()
}

#[test]
fn the_locations_are_kept_as_written_and_in_order() {
    let import = stated(&["copies/base.ofn", "https://example.com/base.ofn"]);
    let kept: Vec<_> = import.stated_locations().map(IriRef::as_str).collect();
    assert_eq!(kept, ["copies/base.ofn", "https://example.com/base.ofn"]);
    assert_eq!(import.to_string(), "http://example.org/base");
}

#[test]
fn two_imports_of_one_ontology_are_equal_wherever_its_copies_are() {
    let plain = ImportIri::new(iri("http://example.org/base"));
    let elsewhere = stated(&["copies/base.ofn"]);
    assert_eq!(plain, elsewhere);
    assert_eq!(HashSet::from([plain, elsewhere]).len(), 1);
}

#[test]
fn an_import_that_is_not_found_is_named_with_its_stated_locations() {
    let plain = not_found(ImportIri::new(iri("http://example.org/base")));
    assert!(plain.starts_with("no document for import http://example.org/base of "));
    assert!(!plain.contains("copy"), "{plain}");
    let message = not_found(stated(&["copies/base.ofn", "https://example.com/base.ofn"]));
    assert_eq!(
        message,
        format!(
            "{plain}; the document says that a copy is at copies/base.ofn or \
             https://example.com/base.ofn"
        )
    );
}

#[test]
fn a_message_names_three_locations_and_counts_the_others() {
    let named = "a copy is at a.ofn or b.ofn or c.ofn";
    let three = not_found(stated(&["a.ofn", "b.ofn", "c.ofn"]));
    assert!(three.ends_with(named), "{three}");
    let many = not_found(stated(&["a.ofn", "b.ofn", "c.ofn", "d.ofn", "e.ofn"]));
    assert!(many.ends_with(&format!("{named} and 2 more")), "{many}");
}
