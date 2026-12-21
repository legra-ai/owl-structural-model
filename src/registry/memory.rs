//! Memory sizes a pool measures and the budget it keeps to.

use std::{
    fmt,
    ops::{Add, Sub},
};

/// An approximate number of bytes held in memory.
///
/// A pool measures a body by a deterministic estimate of its own choosing:
/// close enough to compare ontologies with each other and with a
/// [`MemoryBudget`], not an allocator count. Arithmetic saturates.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ApproxBytes(u64);

impl ApproxBytes {
    /// No bytes.
    pub const ZERO: Self = Self(0);

    /// Wrap a byte count.
    #[must_use]
    pub const fn new(bytes: u64) -> Self {
        Self(bytes)
    }

    /// The byte count.
    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }

    /// The size in MiB, for reports.
    #[must_use]
    pub fn mebibytes(self) -> f64 {
        #[expect(clippy::cast_precision_loss, reason = "a printed approximation")]
        let bytes = self.0 as f64;
        bytes / (1024.0 * 1024.0)
    }
}

impl Add for ApproxBytes {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self(self.0.saturating_add(other.0))
    }
}

impl Sub for ApproxBytes {
    type Output = Self;

    fn sub(self, other: Self) -> Self {
        Self(self.0.saturating_sub(other.0))
    }
}

impl fmt::Display for ApproxBytes {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{:.1} MiB", self.mebibytes())
    }
}

/// How much memory of ontology bodies (ontology annotations and axioms) a
/// pool aims to keep resident.
///
/// A pool evicts to stay within it. What a pool cannot evict (a pinned
/// ontology, one a stream is reading) may exceed it for a while.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MemoryBudget(ApproxBytes);

impl MemoryBudget {
    /// A budget of `bytes` approximate bytes.
    #[must_use]
    pub const fn bytes(bytes: u64) -> Self {
        Self(ApproxBytes::new(bytes))
    }

    /// A budget of `mebibytes` MiB.
    #[must_use]
    pub const fn mebibytes(mebibytes: u64) -> Self {
        Self::bytes(mebibytes.saturating_mul(1024 * 1024))
    }

    /// The budget in approximate bytes.
    #[must_use]
    pub const fn limit(self) -> ApproxBytes {
        self.0
    }
}

impl fmt::Display for MemoryBudget {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}
