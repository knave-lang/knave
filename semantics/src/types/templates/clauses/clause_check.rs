mod clause_operands;
mod form_scheme;
mod lent_check;

use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::clause_problems::ClauseProblems;
use super::template_clauses::ClauseTarget;
use crate::core::{RustClause, RustTemplate};
use crate::diagnostic::{Diagnostic, Diagnostics};
use crate::types::chooser_bounds::ChooserBounds;
use crate::types::declarations::Declarations;
use crate::types::ty::{GenericId, GenericParam, Scheme, Type, TypeDisplay};
use clause_operands::ClauseOperands;
use form_scheme::FormScheme;
pub(in crate::types) use lent_check::LentCheck;

pub(in crate::types) struct ClauseCheck<'c> {
    declarations: &'c Declarations,
    chooser_bounds: ChooserBounds<'c>,
    display: TypeDisplay<'c>,
}

impl<'c> ClauseCheck<'c> {
    pub(in crate::types) fn new(
        declarations: &'c Declarations,
        chooser_bounds: ChooserBounds<'c>,
        display: TypeDisplay<'c>,
    ) -> Self {
        Self {
            declarations,
            chooser_bounds,
            display,
        }
    }

    pub(in crate::types) fn problems(
        &self,
        scheme: &Scheme,
        template: &RustTemplate,
        clauses: &[(ClauseTarget, Rc<str>)],
    ) -> Diagnostics {
        let mut problems = Diagnostics::default();
        for (index, (written, (target, _))) in template.clauses.iter().zip(clauses).enumerate() {
            if let Some(unmet) = self.unmet_bound(scheme, written, target) {
                problems.push(unmet);
                continue;
            }
            let covered = self.covered_clause(template, clauses, index);
            let passing = self.passing_problems(scheme, written, target);
            for problem in covered.into_iter().chain(passing) {
                problems.push(problem);
            }
        }
        problems
    }

    fn unmet_bound(
        &self,
        scheme: &Scheme,
        written: &RustClause,
        target: &ClauseTarget,
    ) -> Option<Diagnostic> {
        let ClauseTarget::Type(target) = target else {
            return None;
        };
        let clause = written.target.span();
        let bound = self.chooser_bounds.unmet(scheme, target, clause)?;
        let needed = self
            .display
            .needed(bound.binding, bound.argument.clone(), target);
        let chooser = scheme.clause_chooser()?;
        Some(ClauseProblems::unmet_bound(clause, &chooser.name, &needed))
    }

    fn passing_problems(
        &self,
        scheme: &Scheme,
        written: &RustClause,
        target: &ClauseTarget,
    ) -> Vec<Diagnostic> {
        let refused_borrows = self.refused_borrows(scheme, written, target);
        let refused: Vec<usize> = refused_borrows
            .iter()
            .map(|(argument, _)| *argument)
            .collect();
        let uncopied = self
            .uncopied_operands(scheme, written, target)
            .into_iter()
            .filter(|(argument, _)| !refused.contains(argument));
        refused_borrows
            .into_iter()
            .chain(uncopied)
            .map(|(_, problem)| problem)
            .collect()
    }

    fn covered_clause(
        &self,
        template: &RustTemplate,
        clauses: &[(ClauseTarget, Rc<str>)],
        index: usize,
    ) -> Option<Diagnostic> {
        let target = &clauses[index].0;
        let traits = &self.declarations.traits().table;
        let covering = clauses[..index]
            .iter()
            .position(|(earlier, _)| earlier.covers(target, traits))?;
        let clause = template.clauses[index].target.span();
        let earlier = template.clauses[covering].target.span();
        Some(if clauses[covering].0 == *target {
            ClauseProblems::repeated_clause(clause, earlier)
        } else {
            ClauseProblems::covered_clause(clause, earlier)
        })
    }

    fn refused_borrows(
        &self,
        scheme: &Scheme,
        written: &RustClause,
        target: &ClauseTarget,
    ) -> Vec<(usize, Diagnostic)> {
        let clause = written.target.span();
        written
            .passing
            .dropped_borrows
            .arguments()
            .filter_map(|argument| {
                let ClauseTarget::Type(target) = target else {
                    let problem = ClauseProblems::trait_clause_drops_a_borrow(argument, clause);
                    return Some((argument, problem));
                };
                let problem = match self.argument_type(scheme, target, argument)? {
                    Type::Ref(..) => None,
                    Type::Var(_) | Type::Generic(_) => {
                        Some(ClauseProblems::clause_type_unsettled(argument, clause))
                    }
                    passed => Some(ClauseProblems::clause_drops_a_borrow(
                        argument,
                        &self.display.show(&passed),
                        clause,
                    )),
                };
                problem.map(|problem| (argument, problem))
            })
            .collect()
    }

    fn uncopied_operands(
        &self,
        scheme: &Scheme,
        written: &RustClause,
        target: &ClauseTarget,
    ) -> Vec<(usize, Diagnostic)> {
        let generics = Self::clause_generics(scheme, target);
        ClauseOperands::new(self.declarations, &generics, self.display)
            .uncopied(written, |argument| {
                self.target_argument_type(scheme, target, argument)
            })
    }

    fn clause_generics(
        scheme: &Scheme,
        target: &ClauseTarget,
    ) -> FxHashMap<GenericId, GenericParam> {
        let mut generics = FormScheme::new(scheme).generics();
        if let (ClauseTarget::Trait(bound), Some(chooser)) = (target, scheme.clause_chooser())
            && let Some(param) = generics.get_mut(&chooser.id)
        {
            param.bounds.push(bound.clone());
        }
        generics
    }

    fn target_argument_type(
        &self,
        scheme: &Scheme,
        target: &ClauseTarget,
        argument: usize,
    ) -> Option<Type> {
        match target {
            ClauseTarget::Type(target) => self.argument_type(scheme, target, argument),
            ClauseTarget::Trait(_) => FormScheme::new(scheme).parameter(argument).cloned(),
        }
    }

    fn argument_type(&self, scheme: &Scheme, target: &Type, argument: usize) -> Option<Type> {
        let solved = self.chooser_bounds.settled_parameters(scheme, target)?;
        Some(
            FormScheme::new(scheme)
                .parameter(argument)?
                .substitute(&solved),
        )
    }
}
