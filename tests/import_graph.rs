//! Import-graph condensation: dependency order, cycles, self-imports,
//! deterministic member order and divergence diagnostics.

use iri_rfc3987::Iri;
use owl_structural_model::{
    DocumentLocation, DocumentSource, DocumentSyntax, ImportComponent, ImportGraphBuilder,
    ImportGraphError, OntologyHandle, OntologyId, RegistryDiagnostic, Resolution,
};

fn iri(value: &str) -> Iri<String> {
    Iri::parse(value).expect("test IRI is valid").into()
}

fn source(location: &str) -> DocumentSource {
    DocumentSource::new(
        DocumentLocation::new(iri(&format!("file:///{location}"))),
        DocumentSyntax::Functional,
    )
}

fn named(name: &str, content: u32) -> OntologyHandle<u32> {
    OntologyHandle::new(
        OntologyId::named(iri(&format!("https://example.org/{name}"))),
        content,
        source(name),
    )
}

fn versioned(name: &str, version: &str, content: u32, location: &str) -> OntologyHandle<u32> {
    OntologyHandle::new(
        OntologyId::versioned(
            iri(&format!("https://example.org/{name}")),
            iri(&format!("https://example.org/{name}/{version}")),
        ),
        content,
        source(location),
    )
}

fn layout(resolution: &Resolution<u32>) -> Vec<Vec<u32>> {
    resolution
        .graph()
        .components_in_dependency_order()
        .map(|component| component.members().map(|m| *m.content()).collect())
        .collect()
}

fn build(
    root: &OntologyHandle<u32>,
    edges: &[(&OntologyHandle<u32>, &OntologyHandle<u32>)],
) -> Resolution<u32> {
    let mut builder = ImportGraphBuilder::new(root);
    for (importer, target) in edges {
        builder.add_import(importer, target).expect("named import");
    }
    builder.build()
}

#[test]
fn imports_come_before_importers() {
    let (root, mid, leaf) = (named("root", 1), named("mid", 2), named("leaf", 3));
    let resolution = build(&root, &[(&root, &mid), (&mid, &leaf), (&root, &leaf)]);
    assert_eq!(layout(&resolution), vec![vec![3], vec![2], vec![1]]);
    assert!(!resolution.graph().root_component().is_cycle());
    assert_eq!(resolution.diagnostics().len(), 0);
}

#[test]
fn a_cycle_is_one_component_in_identity_order() {
    let (root, b, a) = (named("root", 1), named("b", 2), named("a", 3));
    let resolution = build(&root, &[(&root, &b), (&b, &a), (&a, &b)]);
    assert_eq!(layout(&resolution), vec![vec![3, 2], vec![1]]);
    let cycle = resolution
        .graph()
        .components_in_dependency_order()
        .next()
        .expect("cycle");
    assert!(cycle.is_cycle());
}

#[test]
fn a_cycle_through_the_root_ends_the_order() {
    let (root, other) = (named("root", 1), named("other", 2));
    let resolution = build(&root, &[(&root, &other), (&other, &root)]);
    assert_eq!(layout(&resolution), vec![vec![2, 1]]);
}

#[test]
fn a_self_import_is_a_cycle_of_one() {
    let (root, own) = (named("root", 1), named("own", 2));
    let resolution = build(&root, &[(&root, &own), (&own, &own)]);
    let components: Vec<bool> = resolution
        .graph()
        .components_in_dependency_order()
        .map(ImportComponent::is_cycle)
        .collect();
    assert_eq!(components, vec![true, false]);
}

#[test]
fn edge_order_does_not_change_the_result() {
    let (root, a, b, c) = (
        named("root", 1),
        named("a", 2),
        named("b", 3),
        named("c", 4),
    );
    let forward = build(
        &root,
        &[(&root, &a), (&root, &b), (&a, &c), (&c, &a), (&b, &c)],
    );
    let reverse = build(
        &root,
        &[(&b, &c), (&c, &a), (&a, &c), (&root, &b), (&root, &a)],
    );
    assert_eq!(forward, reverse);
}

#[test]
fn equal_identities_are_ordered_by_content_never_by_location() {
    let root = named("root", 1);
    let near = versioned("x", "v1", 9, "z-near");
    let far = versioned("x", "v1", 5, "a-far");
    let resolution = build(&root, &[(&root, &near), (&near, &far), (&far, &near)]);
    assert_eq!(layout(&resolution), vec![vec![5, 9], vec![1]]);
}

#[test]
fn an_absent_version_sorts_first() {
    let root = named("root", 1);
    let unversioned = named("x", 7);
    let version = versioned("x", "v1", 3, "x");
    let resolution = build(
        &root,
        &[
            (&root, &version),
            (&version, &unversioned),
            (&unversioned, &version),
        ],
    );
    assert_eq!(layout(&resolution), vec![vec![7, 3], vec![1]]);
}

#[test]
fn the_same_content_from_two_locations_is_one_ontology() {
    let root = named("root", 1);
    let here = versioned("x", "v1", 4, "here");
    let there = versioned("x", "v1", 4, "there");
    let resolution = build(&root, &[(&root, &here), (&root, &there)]);
    assert_eq!(layout(&resolution), vec![vec![4], vec![1]]);
    assert_eq!(resolution.diagnostics().len(), 0);
}

#[test]
fn divergent_versions_of_one_iri_are_diagnosed() {
    let root = named("root", 1);
    let old = versioned("x", "v1", 8, "old");
    let new = versioned("x", "v2", 6, "new");
    let resolution = build(&root, &[(&root, &old), (&root, &new)]);
    let diagnostics: Vec<_> = resolution.diagnostics().collect();
    assert_eq!(diagnostics.len(), 1);
    let RegistryDiagnostic::DivergentOntology {
        ontology_iri,
        variants,
    } = diagnostics[0]
    else {
        panic!("expected a divergence");
    };
    assert_eq!(ontology_iri.as_str(), "https://example.org/x");
    let contents: Vec<u32> = variants.iter().map(|v| *v.content()).collect();
    assert_eq!(contents, vec![8, 6]);
}

#[test]
fn unreachable_imports_are_left_out() {
    let (root, kept, stray, other) = (
        named("root", 1),
        named("kept", 2),
        named("stray", 3),
        named("other", 4),
    );
    let resolution = build(&root, &[(&root, &kept), (&stray, &other)]);
    assert_eq!(layout(&resolution), vec![vec![2], vec![1]]);
}

#[test]
fn an_anonymous_root_is_allowed_but_never_an_import() {
    let anonymous = OntologyHandle::new(OntologyId::anonymous(), 1, source("anon"));
    let named_root = named("root", 2);
    let resolution = build(&anonymous, &[(&anonymous, &named_root)]);
    assert_eq!(layout(&resolution), vec![vec![2], vec![1]]);
    let error = ImportGraphBuilder::new(&named_root)
        .add_import(&named_root, &anonymous)
        .unwrap_err();
    assert!(matches!(error, ImportGraphError::AnonymousImport { .. }));
}

#[test]
fn a_deep_chain_does_not_recurse() {
    let handles: Vec<_> = (0..200_000).map(|n| named(&format!("n{n}"), n)).collect();
    let mut builder = ImportGraphBuilder::new(&handles[0]);
    for pair in handles.windows(2) {
        builder
            .add_import(&pair[0], &pair[1])
            .expect("named import");
    }
    let resolution = builder.build();
    assert_eq!(
        resolution.graph().components_in_dependency_order().len(),
        200_000
    );
    assert_eq!(
        *resolution
            .graph()
            .root_component()
            .members()
            .next()
            .expect("root")
            .content(),
        0
    );
}
