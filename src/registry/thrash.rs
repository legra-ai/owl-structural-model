//! What a pool saw when it detected thrashing.

use std::{fmt, time::Duration};

use super::{ApproxBytes, MemoryBudget};

/// The evidence behind [`RegistryError::Thrashing`](super::RegistryError::Thrashing):
/// how often one ontology was reloaded, within which window, and the memory
/// situation that made the pool evict it.
///
/// It carries what a reader needs to tell the two causes apart; see
/// [`ThrashReport::cause`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThrashReport {
    reloads: u32,
    window: Duration,
    load_time: Duration,
    budget: MemoryBudget,
    size: Option<ApproxBytes>,
    resident: ApproxBytes,
}

/// Which of the two things that cause thrashing is wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ThrashCause {
    /// The ontology alone is larger than the budget, so the pool can never
    /// keep it and decodes it again on every read. No visiting order helps:
    /// the budget is too small for this ontology, or the consumer must read
    /// it once.
    OntologyExceedsBudget,
    /// The ontology fits the budget but was evicted between reads: the
    /// consumer keeps coming back to it after reading enough other
    /// ontologies to push it out. Visit the closure in dependency order
    /// and finish each ontology before the next, pin what is revisited, or
    /// raise the budget to hold the working set.
    EvictedBetweenReads,
    /// The pool has not yet measured the ontology (no read of it has
    /// reached its end), so it cannot tell.
    Unmeasured,
}

impl ThrashReport {
    /// Describe `reloads` of one ontology within `window`, each taking
    /// about `load_time`, in a pool that keeps to `budget`.
    #[must_use]
    pub const fn new(
        reloads: u32,
        window: Duration,
        load_time: Duration,
        budget: MemoryBudget,
    ) -> Self {
        Self {
            reloads,
            window,
            load_time,
            budget,
            size: None,
            resident: ApproxBytes::ZERO,
        }
    }

    /// Add the measured size of the ontology's body, once a read of it has
    /// reached its end.
    #[must_use]
    pub const fn with_size(mut self, size: Option<ApproxBytes>) -> Self {
        self.size = size;
        self
    }

    /// Add the memory of all bodies resident in the pool at detection.
    #[must_use]
    pub const fn with_resident(mut self, resident: ApproxBytes) -> Self {
        self.resident = resident;
        self
    }

    /// Reloads observed within the window.
    #[must_use]
    pub const fn reloads(&self) -> u32 {
        self.reloads
    }

    /// The observation window.
    #[must_use]
    pub const fn window(&self) -> Duration {
        self.window
    }

    /// The ontology's most recent measured load time.
    #[must_use]
    pub const fn load_time(&self) -> Duration {
        self.load_time
    }

    /// The pool's memory budget.
    #[must_use]
    pub const fn budget(&self) -> MemoryBudget {
        self.budget
    }

    /// The measured size of the ontology's body; `None` when no read of it
    /// has reached its end.
    #[must_use]
    pub const fn size(&self) -> Option<ApproxBytes> {
        self.size
    }

    /// The memory of all bodies resident in the pool at detection.
    #[must_use]
    pub const fn resident(&self) -> ApproxBytes {
        self.resident
    }

    /// Whether the budget or the visiting order is wrong.
    #[must_use]
    pub fn cause(&self) -> ThrashCause {
        match self.size {
            None => ThrashCause::Unmeasured,
            Some(size) if size > self.budget.limit() => ThrashCause::OntologyExceedsBudget,
            Some(_) => ThrashCause::EvictedBetweenReads,
        }
    }
}

impl fmt::Display for ThrashReport {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{} reloads in {:?} (load time {:?}); budget {}, {} resident; ",
            self.reloads, self.window, self.load_time, self.budget, self.resident
        )?;
        match (self.size, self.cause()) {
            (Some(size), ThrashCause::OntologyExceedsBudget) => write!(
                formatter,
                "the ontology ({size}) is larger than the budget, so it is decoded on every \
                 read: raise the budget or read it once"
            ),
            (Some(size), _) => write!(
                formatter,
                "the ontology ({size}) fits the budget but is evicted between reads: check \
                 the visiting order, or raise the budget to hold the working set"
            ),
            (None, _) => formatter.write_str("the ontology has not been measured yet"),
        }
    }
}
