//! Asynchronous contracts for ontology import resolution and shared, evictable
//! axiom storage, plus the value types they exchange.
//!
//! The crate defines contracts only. It performs no I/O and holds no runtime;
//! implementations live in other crates. See `docs/ontology-registry.md`.

mod builder;
mod diagnostic;
mod document;
mod error;
mod graph;
mod handle;
mod iris;
mod loader;
mod order;
mod pool;
mod result;
mod session;
mod tarjan;

pub use builder::ImportGraphBuilder;
pub use diagnostic::{OntologyVariant, RegistryDiagnostic};
pub use document::{DocumentSource, DocumentSyntax, OntologyHeader, OpenedDocument};
pub use error::{ImportGraphError, RegistryError};
pub use graph::{ImportComponent, ImportGraph, Resolution};
pub use handle::{OntologyHandle, Residency};
pub use iris::{DocumentLocation, ImportIri};
pub use loader::OntologyLoader;
pub use pool::{OntologyPin, OntologyPool};
pub use result::{Admission, RegistryResult};
pub use session::{ContentOf, LoaderErrorOf, OntologyRegistry, PoolAxiomsOf, RegistryErrorOf};
