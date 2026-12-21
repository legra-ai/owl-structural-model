//! How a pool's content identity is derived from what a loader knows.

use super::DocumentSource;

/// A content identity that can be derived from a loader's fingerprint `F`.
///
/// A pool states which loaders it serves by implementing this for its
/// [`ContentId`](super::OntologyPool::ContentId), once per fingerprint type
/// it understands. The derivation is typed end to end: a loader whose
/// fingerprint a pool cannot turn into its identity does not compile with
/// that pool, so there is no encoding to agree on and no runtime "foreign
/// fingerprint" failure.
///
/// Every type is its own fingerprint: a loader that already produces the
/// pool's identity (a storage reference such as a commit and a graph, for
/// example) names that type as its
/// [`Fingerprint`](super::OntologyLoader::Fingerprint) and nothing else is
/// written.
///
/// # Contract
///
/// Equal results must guarantee identical bodies under equal declaration
/// scopes (see [`OntologyPool::ContentId`](super::OntologyPool::ContentId)).
/// `source` is given because some fingerprints only mean something together
/// with their source: a byte digest decodes differently per syntax, and a
/// validator says nothing about another location.
pub trait FromFingerprint<F>: Sized {
    /// The identity of the document `fingerprint` describes, read from
    /// `source`.
    fn from_fingerprint(fingerprint: &F, source: &DocumentSource) -> Self;
}

impl<T: Clone> FromFingerprint<T> for T {
    fn from_fingerprint(fingerprint: &T, _: &DocumentSource) -> Self {
        fingerprint.clone()
    }
}
