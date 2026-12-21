//! The loaders one pool can be used with.

use super::{DocumentSource, FromFingerprint, OntologyLoader, OntologyPool};

/// A loader that pool `P` can admit from and reload through.
///
/// Never implemented by hand: every [`OntologyLoader`] is a `PoolLoader<P>`
/// when `P`'s content identity is [`FromFingerprint`] of the loader's
/// fingerprint and `P`'s stub declarations are `From` the loader's
/// declarations. The trait exists so that a pool method, a registry and any
/// generic consumer state that relation as one bound, `L: PoolLoader<P>`.
pub trait PoolLoader<P: OntologyPool + ?Sized>: OntologyLoader {
    /// The pool's identity of the document `fingerprint` describes.
    fn content_id(fingerprint: &Self::Fingerprint, source: &DocumentSource) -> P::ContentId;

    /// What the pool keeps on a stub of one document's declarations.
    fn stub_declarations(declarations: Self::Declarations) -> P::StubDeclarations;
}

impl<P, L> PoolLoader<P> for L
where
    P: OntologyPool + ?Sized,
    L: OntologyLoader,
    P::ContentId: FromFingerprint<L::Fingerprint>,
    P::StubDeclarations: From<L::Declarations>,
{
    fn content_id(fingerprint: &Self::Fingerprint, source: &DocumentSource) -> P::ContentId {
        P::ContentId::from_fingerprint(fingerprint, source)
    }

    fn stub_declarations(declarations: Self::Declarations) -> P::StubDeclarations {
        declarations.into()
    }
}
