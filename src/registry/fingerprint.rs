//! What a loader can tell about a document's bytes without decoding them.

use std::fmt;

/// The hash function behind a [`ByteDigest`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum DigestAlgorithm {
    /// BLAKE3 with a 256-bit output.
    Blake3,
    /// SHA-256.
    Sha256,
}

/// A 256-bit cryptographic digest of a document's exact bytes.
///
/// Equal digests under the same algorithm mean identical bytes, wherever the
/// documents were read from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ByteDigest {
    algorithm: DigestAlgorithm,
    bytes: [u8; 32],
}

impl ByteDigest {
    /// Name the digest `bytes` computed with `algorithm`.
    #[must_use]
    pub const fn new(algorithm: DigestAlgorithm, bytes: [u8; 32]) -> Self {
        Self { algorithm, bytes }
    }

    /// The hash function.
    #[must_use]
    pub const fn algorithm(&self) -> DigestAlgorithm {
        self.algorithm
    }

    /// The digest value.
    #[must_use]
    pub const fn bytes(&self) -> &[u8; 32] {
        &self.bytes
    }
}

impl fmt::Display for ByteDigest {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{:?}:", self.algorithm)?;
        self.bytes
            .iter()
            .try_for_each(|byte| write!(formatter, "{byte:02x}"))
    }
}

/// An opaque cache validator, such as an HTTP `ETag` or a file's modification
/// time and size, encoded by the loader that produced it.
///
/// It changes whenever the bytes at its location change, but says nothing
/// about bytes at another location.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SourceValidator(Box<[u8]>);

impl SourceValidator {
    /// Wrap a validator in the loader's own encoding.
    #[must_use]
    pub fn new(encoded: impl Into<Box<[u8]>>) -> Self {
        Self(encoded.into())
    }

    /// The loader's encoding of the validator.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }
}

/// What a loader of byte documents knows about a document's bytes before
/// decoding them: the stock [`OntologyLoader::Fingerprint`](super::OntologyLoader::Fingerprint)
/// for files and HTTP. A loader over a store that already identifies
/// content names its own fingerprint type instead.
///
/// A pool derives its content identity from a fingerprint
/// ([`FromFingerprint`](super::FromFingerprint)) to deduplicate admissions
/// and to verify reloads without decoding. See `docs/ontology-registry.md`
/// for when that derivation is sound.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum SourceFingerprint {
    /// A digest of the exact bytes: comparable across locations.
    Digest(ByteDigest),
    /// A validator: comparable only with earlier validators of the same
    /// location.
    Validator(SourceValidator),
}

impl SourceFingerprint {
    /// The byte digest, when the loader computed one.
    #[must_use]
    pub fn digest(&self) -> Option<&ByteDigest> {
        match self {
            Self::Digest(digest) => Some(digest),
            Self::Validator(_) => None,
        }
    }
}

impl From<ByteDigest> for SourceFingerprint {
    fn from(digest: ByteDigest) -> Self {
        Self::Digest(digest)
    }
}

impl From<SourceValidator> for SourceFingerprint {
    fn from(validator: SourceValidator) -> Self {
        Self::Validator(validator)
    }
}
