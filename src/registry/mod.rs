//! Asynchronous contracts for ontology import resolution and shared, evictable
//! ontology storage, plus the value types they exchange.
//!
//! The crate defines contracts only. It performs no I/O and holds no runtime;
//! implementations live in other crates. See `docs/ontology-registry.md`.

mod builder;
mod context;
mod diagnostic;
mod document;
mod entity_kinds;
mod error;
mod facts;
mod failure;
mod fingerprint;
mod graph;
mod handle;
mod identity;
mod iri_table;
mod iris;
mod item;
mod left_out;
mod loader;
mod memory;
mod order;
mod passed_over;
mod pool;
mod pool_loader;
mod property_use;
mod result;
mod session;
mod summary;
mod tarjan;
mod thrash;

pub use builder::ImportGraphBuilder;
pub use context::{DeclarationContext, DeclarationLookupError, NoDeclarations};
pub use diagnostic::{OntologyVariant, RegistryDiagnostic};
pub use document::{DocumentSource, DocumentSyntax, OntologyHeader, OpenedDocument};
pub use entity_kinds::EntityKinds;
pub use error::{ImportGraphError, RegistryError};
pub use facts::DeclarationFacts;
pub use failure::PoolFailure;
pub use fingerprint::{ByteDigest, DigestAlgorithm, SourceFingerprint, SourceValidator};
pub use graph::{ImportComponent, ImportGraph, Resolution};
pub use handle::{OntologyHandle, Residency};
pub use identity::FromFingerprint;
pub use iris::{DocumentLocation, ImportIri};
pub use item::DocumentItem;
pub use left_out::{FirstLeftOut, LeftOut};
pub use loader::OntologyLoader;
pub use memory::{ApproxBytes, MemoryBudget};
pub use passed_over::PassedOver;
pub use pool::{OntologyPin, OntologyPool};
pub use pool_loader::PoolLoader;
pub use property_use::PropertyUse;
pub use result::{Admission, RegistryResult};
pub use session::{
    ContentOf, DeclarationsOf, LoaderErrorOf, OntologyRegistry, PoolItemsOf, RegistryErrorOf,
};
pub use summary::DocumentSummary;
pub use thrash::{ThrashCause, ThrashReport};
