use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::changed_operand::{ChangedOperand, OperandChange};
use super::chooser_bounds::ChooserBounds;
use super::copy::CopyRules;
use super::declarations::Declarations;
use super::display::TypeDisplay;
use super::problems::ClauseProblems;
use super::template_clauses::ClauseTarget;
use super::ty::{GenericId, GenericParam, Scheme, Type};
use crate::core::{RustClause, RustTemplate};
use crate::diagnostic::{Diagnostic, Diagnostics};

pub(super) struct ClauseCheck<'c> {
    declarations: &'c Declarations,
    chooser_bounds: ChooserBounds<'c>,
    display: TypeDisplay<'c>,
}

impl<'c> ClauseCheck<'c> {
    pub(super) fn new(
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

    pub(super) fn problems(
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
        let copies = CopyRules::new(self.declarations, &generics);
        Self::changed_operands(written)
            .filter_map(|changed| {
                let passed = self.target_argument_type(scheme, target, changed.argument)?;
                (!copies.is_copy(&passed)).then(|| {
                    (
                        changed.argument,
                        self.uncopied_problem(changed, &passed, &copies),
                    )
                })
            })
            .collect()
    }

    fn changed_operands(written: &RustClause) -> impl Iterator<Item = ChangedOperand> + '_ {
        let passing = &written.passing;
        let made = passing
            .new_operands
            .arguments()
            .map(|argument| (argument, OperandChange::Made));
        let dropped = passing
            .dropped_operands
            .arguments()
            .map(|argument| (argument, OperandChange::Dropped));
        made.chain(dropped)
            .map(|(argument, change)| ChangedOperand {
                argument,
                change,
                clause: written.target.span(),
            })
    }

    fn uncopied_problem(
        &self,
        changed: ChangedOperand,
        passed: &Type,
        copies: &CopyRules,
    ) -> Diagnostic {
        let needed = self.display.needed(copies.copy_trait(), None, passed);
        ClauseProblems::uncopied_operand(changed, &self.display.show(passed), needed.name())
    }

    fn clause_generics(
        scheme: &Scheme,
        target: &ClauseTarget,
    ) -> FxHashMap<GenericId, GenericParam> {
        let mut generics: FxHashMap<GenericId, GenericParam> = scheme
            .params
            .iter()
            .map(|param| (param.id, param.clone()))
            .collect();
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
            ClauseTarget::Trait(_) => Self::parameter_type(scheme, argument),
        }
    }

    fn parameter_type(scheme: &Scheme, argument: usize) -> Option<Type> {
        let Type::Function(_, parameters, _) = &scheme.body else {
            return None;
        };
        parameters.get(argument).cloned()
    }

    fn argument_type(&self, scheme: &Scheme, target: &Type, argument: usize) -> Option<Type> {
        let solved = self.chooser_bounds.settled_parameters(scheme, target)?;
        Some(Self::parameter_type(scheme, argument)?.substitute(&solved))
    }
}
