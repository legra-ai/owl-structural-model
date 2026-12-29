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
    declarations: ApproxBytes,
}

/// Which of the two things that cause thrashing is wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ThrashCause {
    /// The ontology alone is larger than the budget, or than what the
    /// declarations of all ontologies leave of it, so the pool can never keep it and decodes it again on every read. No visiting order helps:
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
            declarations: ApproxBytes::ZERO,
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

    /// Add the part of the budget that the declarations of all ontologies
    /// take. A pool keeps them when it evicts a body, so a body has only the
    /// rest.
    #[must_use]
    pub const fn with_declarations(mut self, declarations: ApproxBytes) -> Self {
        self.declarations = declarations;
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

    /// The memory of the declarations of all ontologies of the pool.
    #[must_use]
    pub const fn declarations(&self) -> ApproxBytes {
        self.declarations
    }

    /// What a body of `size` is compared with, in words: the whole budget when
    /// it is larger than that already, or when no declarations take a part.
    fn space_of(&self, size: ApproxBytes) -> &'static str {
        if self.declarations == ApproxBytes::ZERO || size > self.budget.limit() {
            "the budget"
        } else {
            "the rest of the budget"
        }
    }

    /// Whether the budget or the visiting order is wrong.
    #[must_use]
    pub fn cause(&self) -> ThrashCause {
        match self.size {
            None => ThrashCause::Unmeasured,
            Some(size) if size > self.budget.limit() - self.declarations => {
                ThrashCause::OntologyExceedsBudget
            }
            Some(_) => ThrashCause::EvictedBetweenReads,
        }
    }
}

impl fmt::Display for ThrashReport {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{} reloads in {:?} (load time {:?}); budget {}, {} resident",
            self.reloads, self.window, self.load_time, self.budget, self.resident
        )?;
        if self.declarations > ApproxBytes::ZERO {
            write!(
                formatter,
                ", {} for the declarations of all ontologies",
                self.declarations
            )?;
        }
        formatter.write_str("; ")?;
        match (self.size, self.cause()) {
            (Some(size), ThrashCause::OntologyExceedsBudget) => write!(
                formatter,
                "the ontology ({size}) is larger than {}, so it is decoded on every \
                 read: raise the budget or read it once",
                self.space_of(size)
            ),
            (Some(size), _) => write!(
                formatter,
                "the ontology ({size}) fits {} but is evicted between reads: check \
                 the visiting order, or raise the budget to hold the working set",
                self.space_of(size)
            ),
            (None, _) => formatter.write_str("the ontology has not been measured yet"),
        }
    }
}
