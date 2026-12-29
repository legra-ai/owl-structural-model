//! Construction of an import graph from resolved import edges.

use std::{cmp::Ordering, collections::HashMap, hash::Hash};

use super::{
    ImportComponent, ImportGraph, ImportGraphError, OntologyHandle, OntologyVariant, PassedOver,
    RegistryDiagnostic, Resolution, tarjan::Condensation,
};
use crate::OntologyId;

/// Builds a [`Resolution`] from a root and the import edges a registry
/// resolved.
///
/// Ontologies are identified by (ontology ID, content identity): the same
/// content admitted from two locations is one ontology. The result is the
/// same on every machine for the same edges, whatever order they were added
/// in.
#[derive(Debug, Clone)]
pub struct ImportGraphBuilder<C> {
    nodes: Vec<OntologyHandle<C>>,
    index: HashMap<(OntologyId, C), usize>,
    successors: Vec<Vec<usize>>,
    self_imports: Vec<bool>,
    passed_over: Vec<PassedOver>,
}

impl<C: Clone + Eq + Ord + Hash> ImportGraphBuilder<C> {
    /// Start a graph at its root. The root may be anonymous.
    #[must_use]
    pub fn new(root: &OntologyHandle<C>) -> Self {
        let mut builder = Self {
            nodes: Vec::new(),
            index: HashMap::new(),
            successors: Vec::new(),
            self_imports: Vec::new(),
            passed_over: Vec::new(),
        };
        builder.node(root);
        builder
    }

    /// Record that `importer` imports `target`.
    ///
    /// # Errors
    ///
    /// Returns [`ImportGraphError::AnonymousImport`] when `target` has no
    /// ontology IRI.
    pub fn add_import(
        &mut self,
        importer: &OntologyHandle<C>,
        target: &OntologyHandle<C>,
    ) -> Result<(), ImportGraphError> {
        if target.id().ontology_iri().is_none() {
            return Err(ImportGraphError::AnonymousImport {
                importer: Box::new(importer.id().clone()),
            });
        }
        let from = self.node(importer);
        let to = self.node(target);
        if from == to {
            self.self_imports[from] = true;
        }
        self.successors[from].push(to);
        Ok(())
    }

    /// Record what was not read of the document of `ontology`; the resolution
    /// reports it unless it is nothing.
    pub fn note_passed_over(&mut self, ontology: &OntologyHandle<C>, passed_over: PassedOver) {
        let node = self.node(ontology);
        self.passed_over[node] = passed_over;
    }

    /// Condense the graph reachable from the root and collect diagnostics.
    #[must_use]
    pub fn build(mut self) -> Resolution<C> {
        self.sort_successors();
        let components = Condensation::new(&self.successors).run(0);
        let mut diagnostics = self.divergent_ontologies(components.iter().flatten().copied());
        diagnostics.extend(self.incomplete_documents(components.iter().flatten().copied()));
        let components = components
            .into_iter()
            .map(|members| self.component(members))
            .collect();
        Resolution::new(ImportGraph::new(components), diagnostics)
    }

    fn node(&mut self, handle: &OntologyHandle<C>) -> usize {
        let key = (handle.id().clone(), handle.content().clone());
        *self.index.entry(key).or_insert_with(|| {
            self.nodes.push(handle.clone());
            self.successors.push(Vec::new());
            self.self_imports.push(false);
            self.passed_over.push(PassedOver::NOTHING);
            self.nodes.len() - 1
        })
    }

    fn compare(&self, left: usize, right: usize) -> Ordering {
        self.nodes[left].identity_cmp(&self.nodes[right])
    }

    fn sort_successors(&mut self) {
        let mut successors = std::mem::take(&mut self.successors);
        for list in &mut successors {
            list.sort_by(|&left, &right| self.compare(left, right));
            list.dedup();
        }
        self.successors = successors;
    }

    fn component(&self, mut members: Vec<usize>) -> ImportComponent<C> {
        members.sort_by(|&left, &right| self.compare(left, right));
        let cyclic = members.len() > 1 || self.self_imports[members[0]];
        let handles = members.into_iter().map(|m| self.nodes[m].clone()).collect();
        ImportComponent::new(handles, cyclic)
    }

    fn divergent_ontologies(
        &self,
        reachable: impl Iterator<Item = usize>,
    ) -> Vec<RegistryDiagnostic<C>> {
        let mut named: Vec<usize> = reachable
            .filter(|&node| self.nodes[node].id().ontology_iri().is_some())
            .collect();
        named.sort_by(|&left, &right| self.compare(left, right));
        named
            .chunk_by(|&left, &right| {
                self.nodes[left].id().ontology_iri() == self.nodes[right].id().ontology_iri()
            })
            .filter(|group| group.len() > 1)
            .map(|group| self.divergence(group))
            .collect()
    }

    fn incomplete_documents(
        &self,
        reachable: impl Iterator<Item = usize>,
    ) -> impl Iterator<Item = RegistryDiagnostic<C>> {
        let mut nodes: Vec<usize> = reachable
            .filter(|&node| !self.passed_over[node].is_nothing())
            .collect();
        nodes.sort_by(|&left, &right| self.compare(left, right));
        nodes
            .into_iter()
            .map(|node| RegistryDiagnostic::PassedOver {
                ontology: Box::new(self.nodes[node].clone()),
                passed_over: self.passed_over[node],
            })
    }

    fn divergence(&self, group: &[usize]) -> RegistryDiagnostic<C> {
        let first = self.nodes[group[0]].id();
        let ontology_iri = first.ontology_iri().expect("named group").clone();
        let variants = group
            .iter()
            .map(|&node| {
                let handle = &self.nodes[node];
                OntologyVariant::new(handle.id().version_iri().cloned(), handle.content().clone())
            })
            .collect();
        RegistryDiagnostic::DivergentOntology {
            ontology_iri,
            variants,
        }
    }
}
