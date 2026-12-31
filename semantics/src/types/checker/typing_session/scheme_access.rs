use super::TypingSession;
use crate::types::access::{FactAccess, SchemeAccess};
use crate::types::display::NameDisplay;
use crate::types::explanation_sources::ExplanationSources;
use crate::types::generalization::ResultSettlement;
use crate::types::global_types::GlobalTypes;
use crate::types::instantiation::Instantiation;
use crate::types::obligations::{ObligationPass, ObligationSolver, SolverSources, SolverState};
use crate::types::scheme_environment::SchemeEnvironment;
use crate::types::traits::DeriveRules;

impl SchemeAccess for TypingSession<'_> {
    fn schemes(&self) -> &SchemeEnvironment {
        self.schemes
    }

    fn instantiation(&mut self) -> Instantiation<'_> {
        let implied = &self.schemes.implied_bounds;
        Instantiation::new(self.generics, implied, self.unifier)
    }

    fn global_types(&mut self) -> GlobalTypes<'_> {
        let implied = &self.schemes.implied_bounds;
        let instantiation = Instantiation::new(self.generics, implied, self.unifier);
        GlobalTypes::new(self.schemes, self.bindings, instantiation)
    }

    fn result_settlement(&mut self) -> ResultSettlement<'_> {
        ResultSettlement::new(
            self.unifier,
            &self.schemes.component,
            self.scope.locals().types(),
        )
    }

    fn obligation_solver(&mut self, pass: ObligationPass) -> ObligationSolver<'_> {
        let state = SolverState {
            unifier: self.unifier,
            implied_bounds: &mut self.schemes.implied_bounds,
        };
        let sources = SolverSources {
            declarations: self.declarations,
            generics: self.generics.params(),
        };
        ObligationSolver::new(state, sources, pass)
    }

    fn explanation_sources(&self) -> ExplanationSources<'_> {
        ExplanationSources {
            declarations: self.declarations,
            bindings: self.bindings,
            display: self.passing_tables().display(),
            names: NameDisplay::new(self.bindings),
            derive_rules: DeriveRules::of(self.declarations, &self.records.changed_structs),
        }
    }
}
