//! Consumers exchange checked IRIs and shared RDF literals with OWL.
//!
//! ```compile_fail
//! use iri_rfc3987::Iri;
//! use owl_structural_model::Entity;
//! let _: Entity = Entity::class(Iri::<String>::default());
//! ```
//!
//! ```compile_fail
//! use iri_rfc3987::Iri;
//! use rdf_structural_model::Term;
//! let _: Term<&str> = Term::iri(Iri::<&str>::default());
//! ```

#[cfg(test)]
mod tests {
    use iri_rfc3987::{Iri, IriRef};
    use owl_structural_model::{Axiom, Entity, OwlLiteral};
    use rdf_structural_model::{Literal, Term};

    #[test]
    fn checked_iri_and_literal_types_are_shared() {
        let iri = Iri::parse_owned("urn:consumer:Class".to_owned()).unwrap();
        let term: Term = Term::iri(iri.clone());
        let axiom: Axiom = Axiom::declaration(Entity::class(iri));
        assert!(matches!(term, Term::Iri(_)));
        assert!(matches!(axiom, Axiom::Declaration { .. }));
        let literal: OwlLiteral = Literal::string(" 005 ");
        assert_eq!(literal, Literal::string(" 005 "));
    }

    #[test]
    fn checked_absolute_iri_rejects_empty_input() {
        assert!(Iri::parse("").is_err());
        assert!(Iri::parse_owned(String::new()).is_err());
    }

    #[test]
    fn relative_reference_defaults_remain_valid() {
        let reference: IriRef<&str> = Default::default();
        assert_eq!(reference.as_str(), "");
        assert!(IriRef::parse(reference.as_str()).is_ok());
    }
}
