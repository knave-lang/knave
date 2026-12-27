use super::TypingSession;
use crate::types::access::FactAccess;
use crate::types::collected_facts::CollectedFacts;
use crate::types::field_copies::CopyContext;
use crate::types::literal_state::LiteralState;
use crate::types::passing::{ChangedParameters, PassingFacts, PassingTables};
use crate::types::place_types::PlaceTypes;
use crate::types::type_arities::TypeArities;
use crate::types::unifier::Unifier;

impl FactAccess for TypingSession<'_> {
    fn collected(&self) -> &CollectedFacts {
        self.collected
    }

    fn copies_mut(&mut self) -> &mut CopyContext {
        &mut self.collected.copies
    }

    fn changed_parameters_mut(&mut self) -> &mut ChangedParameters {
        &mut self.collected.checking_facts.changed_parameters
    }

    fn literals_beside_unifier(&mut self) -> (&mut LiteralState, &Unifier) {
        (&mut self.collected.literals, self.unifier)
    }

    fn arities_beside_unifier(&mut self) -> (&TypeArities, &mut Unifier) {
        (&self.collected.type_arities, self.unifier)
    }

    fn passing_tables(&self) -> PassingTables<'_> {
        PassingTables {
            declarations: self.declarations,
            bindings: self.bindings,
            generics: self.generics.params(),
            collected: self.collected,
            enclosing: self.scope.innermost_span(),
        }
    }

    fn passing_facts(&self) -> PassingFacts<'_> {
        PassingFacts::new(self.passing_tables(), self.unifier)
    }

    fn place_types(&self) -> PlaceTypes<'_> {
        PlaceTypes::new(self.unifier, self.passing_tables().declared_types())
    }
}
