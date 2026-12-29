//! What a reader left out of a document, and says so.

use std::fmt;

/// What a format did not read of a document, because it cannot belong to the
/// ontology or is written in a syntax that the format doesn't read.
///
/// A reader never leaves anything out without a word: a format that reads
/// everything says [`NOTHING`](Self::NOTHING), and any other counts. Its
/// [`Display`](fmt::Display) is a sentence for a message, without a full stop.
///
/// ```
/// use owl_structural_model::PassedOver;
///
/// let left = PassedOver::NOTHING.with_named_graph_statements(3);
/// assert!(!left.is_nothing());
/// assert_eq!(left.to_string(), "3 statements in named graphs were not read");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct PassedOver {
    /// Statements in named graphs; an ontology is in the default graph.
    pub named_graph_statements: u64,
    /// Scripts with JSON-LD in a page.
    pub json_ld_scripts: u64,
}

impl PassedOver {
    /// Everything was read.
    pub const NOTHING: Self = Self {
        named_graph_statements: 0,
        json_ld_scripts: 0,
    };

    /// The same with this number of statements in named graphs.
    #[must_use]
    pub const fn with_named_graph_statements(mut self, statements: u64) -> Self {
        self.named_graph_statements = statements;
        self
    }

    /// The same with this number of scripts with JSON-LD.
    #[must_use]
    pub const fn with_json_ld_scripts(mut self, scripts: u64) -> Self {
        self.json_ld_scripts = scripts;
        self
    }

    /// Whether everything was read.
    #[must_use]
    pub const fn is_nothing(self) -> bool {
        self.named_graph_statements == 0 && self.json_ld_scripts == 0
    }
}

impl fmt::Display for PassedOver {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let statements = match self.named_graph_statements {
            0 => None,
            1 => Some("1 statement in a named graph".to_owned()),
            many => Some(format!("{many} statements in named graphs")),
        };
        let scripts = match self.json_ld_scripts {
            0 => None,
            1 => Some("1 script with JSON-LD".to_owned()),
            many => Some(format!("{many} scripts with JSON-LD")),
        };
        match (statements, scripts) {
            (None, None) => formatter.write_str("everything was read"),
            (Some(statements), Some(scripts)) => {
                write!(formatter, "{statements} and {scripts} were not read")
            }
            (Some(one), None) | (None, Some(one)) => {
                let single = self.named_graph_statements.max(self.json_ld_scripts) == 1;
                let verb = if single { "was" } else { "were" };
                write!(formatter, "{one} {verb} not read")
            }
        }
    }
}
