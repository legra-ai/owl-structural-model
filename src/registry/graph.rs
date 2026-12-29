//! The resolved import closure, condensed into strongly connected components.

use super::{OntologyHandle, RegistryDiagnostic};

/// A strongly connected component of an import graph.
///
/// Members are in identity order (`OntologyHandle::identity_cmp`). More than
/// one member, or one member importing itself, is an import cycle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportComponent<C> {
    members: Vec<OntologyHandle<C>>,
    cyclic: bool,
}

impl<C> ImportComponent<C> {
    pub(super) fn new(members: Vec<OntologyHandle<C>>, cyclic: bool) -> Self {
        Self { members, cyclic }
    }

    /// The members, in identity order.
    pub fn members(&self) -> impl ExactSizeIterator<Item = &OntologyHandle<C>> {
        self.members.iter()
    }

    /// True when the members import one another in a cycle.
    #[must_use]
    pub fn is_cycle(&self) -> bool {
        self.cyclic
    }
}

/// The resolved import closure of one root.
///
/// Holds handles, never axioms: its size is the number of ontologies and
/// imports in the closure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportGraph<C> {
    components: Vec<ImportComponent<C>>,
}

impl<C> ImportGraph<C> {
    pub(super) fn new(components: Vec<ImportComponent<C>>) -> Self {
        Self { components }
    }

    /// The root's component: always the last one.
    ///
    /// # Panics
    ///
    /// Never: a graph always contains its root.
    #[must_use]
    pub fn root_component(&self) -> &ImportComponent<C> {
        self.components
            .last()
            .expect("an import graph contains its root")
    }

    /// Imported components before their importers; the root's component last.
    pub fn components_in_dependency_order(
        &self,
    ) -> impl ExactSizeIterator<Item = &ImportComponent<C>> {
        self.components.iter()
    }
}

/// The outcome of resolving a root: the import graph and its non-fatal
/// diagnostics.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolution<C> {
    graph: ImportGraph<C>,
    diagnostics: Vec<RegistryDiagnostic<C>>,
}

impl<C> Resolution<C> {
    /// Pair a graph with its diagnostics.
    #[must_use]
    pub fn new(graph: ImportGraph<C>, diagnostics: Vec<RegistryDiagnostic<C>>) -> Self {
        Self { graph, diagnostics }
    }

    /// The import graph.
    #[must_use]
    pub fn graph(&self) -> &ImportGraph<C> {
        &self.graph
    }

    /// The non-fatal diagnostics: first the ontologies with several variants,
    /// then the documents that were not read completely, each in identity order.
    pub fn diagnostics(&self) -> impl ExactSizeIterator<Item = &RegistryDiagnostic<C>> {
        self.diagnostics.iter()
    }

    /// Separate the graph from its diagnostics.
    #[must_use]
    pub fn into_parts(self) -> (ImportGraph<C>, Vec<RegistryDiagnostic<C>>) {
        (self.graph, self.diagnostics)
    }
}
