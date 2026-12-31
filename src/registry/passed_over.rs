//! What a reader left out of a document, and says so.

use std::fmt;

use super::left_out::{FirstLeftOut, LeftOut};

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
    /// Values of a JSON-LD document that are missing from the statements or
    /// changed in them, such as an invalid IRI.
    pub json_ld_losses: LeftOut,
    /// Members that the context of a JSON-LD document does not map. They are
    /// normal in ordinary JSON, but a misspelt name is one too. A member that
    /// the context maps to `null` is none: the document says that it is not
    /// RDF.
    pub json_ld_unmapped_members: LeftOut,
    /// Parts of a document that OWL 2 has no axiom for, such as an
    /// `intersection_of` of a relation in OBO. The ontology is not complete
    /// without them.
    pub without_axiom: LeftOut,
    /// Parts of an RDF/XML document that the rules of RDF/XML leave out of the
    /// statements, such as an `rdf:parseType="Triple"` without
    /// `rdf:version="1.2"`.
    pub rdf_xml_losses: LeftOut,
}

impl PassedOver {
    /// Everything was read.
    pub const NOTHING: Self = Self {
        named_graph_statements: 0,
        json_ld_scripts: 0,
        json_ld_losses: LeftOut::NONE,
        json_ld_unmapped_members: LeftOut::NONE,
        without_axiom: LeftOut::NONE,
        rdf_xml_losses: LeftOut::NONE,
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

    /// The same with these lost values of JSON-LD.
    #[must_use]
    pub const fn with_json_ld_losses(mut self, losses: LeftOut) -> Self {
        self.json_ld_losses = losses;
        self
    }

    /// The same with these members that a JSON-LD context does not map.
    #[must_use]
    pub const fn with_json_ld_unmapped_members(mut self, members: LeftOut) -> Self {
        self.json_ld_unmapped_members = members;
        self
    }

    /// The same with these parts that OWL 2 has no axiom for.
    #[must_use]
    pub const fn with_parts_without_axiom(mut self, parts: LeftOut) -> Self {
        self.without_axiom = parts;
        self
    }

    /// The same with these parts that RDF/XML leaves out of the statements.
    #[must_use]
    pub const fn with_rdf_xml_losses(mut self, losses: LeftOut) -> Self {
        self.rdf_xml_losses = losses;
        self
    }

    /// This and what was passed over `later` in the same document, such as in
    /// its body after its header.
    #[must_use]
    pub const fn and(self, later: Self) -> Self {
        // Every field by name, so that a new one cannot be forgotten.
        let Self {
            named_graph_statements,
            json_ld_scripts,
            json_ld_losses,
            json_ld_unmapped_members,
            without_axiom,
            rdf_xml_losses,
        } = later;
        Self {
            named_graph_statements: self
                .named_graph_statements
                .saturating_add(named_graph_statements),
            json_ld_scripts: self.json_ld_scripts.saturating_add(json_ld_scripts),
            json_ld_losses: self.json_ld_losses.and(json_ld_losses),
            json_ld_unmapped_members: self.json_ld_unmapped_members.and(json_ld_unmapped_members),
            without_axiom: self.without_axiom.and(without_axiom),
            rdf_xml_losses: self.rdf_xml_losses.and(rdf_xml_losses),
        }
    }

    /// Whether everything was read.
    #[must_use]
    pub const fn is_nothing(self) -> bool {
        self.named_graph_statements == 0
            && self.json_ld_scripts == 0
            && self.json_ld_losses.is_none()
            && self.json_ld_unmapped_members.is_none()
            && self.without_axiom.is_none()
            && self.rdf_xml_losses.is_none()
    }

    /// What was in a place or syntax that the format does not read.
    fn unread(self) -> Option<String> {
        let parts: Vec<_> = [
            Counted(
                self.named_graph_statements,
                "statement in a named graph",
                "statements in named graphs",
            ),
            Counted(
                self.json_ld_scripts,
                "script with JSON-LD",
                "scripts with JSON-LD",
            ),
        ]
        .into_iter()
        .filter(|part| part.0 > 0)
        .collect();
        let total: u64 = parts.iter().fold(0, |sum, part| sum.saturating_add(part.0));
        let parts: Vec<_> = parts.iter().map(Counted::to_string).collect();
        let verb = if total == 1 { "was" } else { "were" };
        (total > 0).then(|| format!("{} {verb} not read", parts.join(" and ")))
    }

    /// What is missing or wrong in the statements.
    fn lost(self) -> Option<String> {
        Self::with_first(
            self.json_ld_losses,
            "value of the JSON-LD was lost or changed",
            "values of the JSON-LD were lost or changed",
        )
    }

    /// What RDF/XML says to leave out.
    fn left_out(self) -> Option<String> {
        Self::with_first(
            self.rdf_xml_losses,
            "part of the RDF/XML was left out",
            "parts of the RDF/XML were left out",
        )
    }

    /// What the document says and OWL cannot.
    fn beyond_owl(self) -> Option<String> {
        Self::with_first(
            self.without_axiom,
            "part of the document has no axiom in OWL 2",
            "parts of the document have no axiom in OWL 2",
        )
    }

    fn with_first(parts: LeftOut, one: &'static str, many: &'static str) -> Option<String> {
        let counted = Counted(parts.count(), one, many);
        Some(match (parts.first(), parts.count()) {
            (_, 0) => return None,
            (None, _) => counted.to_string(),
            (Some(first), 1) => format!("{counted}: {first}"),
            (Some(first), _) => format!("{counted}, the first is {first}"),
        })
    }

    /// The members without a meaning in the context.
    fn unmapped(self) -> Option<String> {
        let members = self.json_ld_unmapped_members;
        let parts = Counted(
            members.count(),
            "member of the JSON-LD is not mapped by its context",
            "members of the JSON-LD are not mapped by their context",
        );
        let place = members.first().and_then(FirstLeftOut::position);
        Some(match (place, members.count()) {
            (_, 0) => return None,
            (None, _) => parts.to_string(),
            (Some(place), 1) => format!("{parts}, in line {}", place.line()),
            (Some(place), _) => format!("{parts}, the first in line {}", place.line()),
        })
    }
}

/// A number with its noun.
struct Counted(u64, &'static str, &'static str);

impl fmt::Display for Counted {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self(count, one, many) = self;
        write!(
            formatter,
            "{count} {}",
            if *count == 1 { one } else { many }
        )
    }
}

impl fmt::Display for PassedOver {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let parts = [
            self.unread(),
            self.lost(),
            self.left_out(),
            self.beyond_owl(),
            self.unmapped(),
        ];
        let parts: Vec<_> = parts.into_iter().flatten().collect();
        if parts.is_empty() {
            return formatter.write_str("everything was read");
        }
        formatter.write_str(&parts.join("; "))
    }
}
