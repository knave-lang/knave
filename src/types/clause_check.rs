use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::clause_placeholder::ClausePlaceholder;
use super::clause_problems::ClauseProblems;
use super::copy::CopyRules;
use super::declarations::Declarations;
use super::display::TypeDisplay;
use super::obligations::Selection;
use super::template_clauses::ClauseTarget;
use super::traits::TraitTable;
use super::ty::{Bound, GenericId, GenericParam, Scheme, Type};
use crate::core::{CopyTrait, RustClause, RustTemplate};
use crate::diagnostic::Diagnostic;

pub(super) struct ClauseCheck<'c> {
    declarations: &'c Declarations,
    traits: &'c TraitTable,
    display: TypeDisplay<'c>,
    open: Type,
}

impl<'c> ClauseCheck<'c> {
    pub(super) fn new(
        declarations: &'c Declarations,
        display: TypeDisplay<'c>,
        open: Type,
    ) -> Self {
        Self {
            declarations,
            traits: &declarations.traits().table,
            display,
            open,
        }
    }

    pub(super) fn problems(
        &self,
        scheme: &Scheme,
        template: &RustTemplate,
        clauses: &[(ClauseTarget, Rc<str>)],
    ) -> Vec<Diagnostic> {
        let mut problems = self.covered_clauses(template, clauses);
        for (written, (target, _)) in template.clauses.iter().zip(clauses) {
            problems.extend(self.dropped_borrows(scheme, written, target));
            problems.extend(self.uncopied_operand(scheme, written, target));
        }
        problems
    }

    fn covered_clauses(
        &self,
        template: &RustTemplate,
        clauses: &[(ClauseTarget, Rc<str>)],
    ) -> Vec<Diagnostic> {
        clauses
            .iter()
            .enumerate()
            .filter_map(|(index, (target, _))| {
                let covering = clauses[..index]
                    .iter()
                    .position(|(earlier, _)| earlier.covers(target, self.traits))?;
                let clause = template.clauses[index].target.span();
                let earlier = template.clauses[covering].target.span();
                Some(if clauses[covering].0 == *target {
                    ClauseProblems::repeated_clause(clause, earlier)
                } else {
                    ClauseProblems::covered_clause(clause, earlier)
                })
            })
            .collect()
    }

    fn dropped_borrows(
        &self,
        scheme: &Scheme,
        written: &RustClause,
        target: &ClauseTarget,
    ) -> Vec<Diagnostic> {
        let clause = written.target.span();
        written
            .passing
            .dropped_borrows
            .arguments()
            .filter_map(|argument| {
                let ClauseTarget::Type(target) = target else {
                    return Some(ClauseProblems::trait_clause_drops_a_borrow(
                        argument, clause,
                    ));
                };
                match self.argument_type(scheme, target, argument)? {
                    Type::Ref(..) => None,
                    Type::Var(_) | Type::Generic(_) => {
                        Some(ClauseProblems::clause_type_unsettled(argument, clause))
                    }
                    passed => Some(ClauseProblems::clause_drops_a_borrow(
                        argument,
                        &self.display.show(&passed),
                        clause,
                    )),
                }
            })
            .collect()
    }

    fn uncopied_operand(
        &self,
        scheme: &Scheme,
        written: &RustClause,
        target: &ClauseTarget,
    ) -> Option<Diagnostic> {
        let generics = Self::clause_generics(scheme, target);
        let copies = CopyRules::new(self.declarations, &generics);
        written
            .passing
            .copied_operands
            .arguments()
            .find_map(|argument| {
                let passed = self.target_argument_type(scheme, target, argument)?;
                let placeholder = ClausePlaceholder {
                    argument,
                    clause: written.target.span(),
                };
                (!copies.is_copy(&passed)).then(|| self.uncopied_problem(placeholder, &passed))
            })
    }

    fn uncopied_problem(&self, placeholder: ClausePlaceholder, passed: &Type) -> Diagnostic {
        let copy = *self
            .traits
            .with_paths(&[CopyTrait::PATH])
            .first()
            .expect("the prelude defines a copy trait");
        let needed = self.display.needed(copy, None, passed);
        ClauseProblems::uncopied_operand(placeholder, &self.display.show(passed), needed.name())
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
        let solved = self.solved_parameters(scheme, target)?;
        Some(Self::parameter_type(scheme, argument)?.substitute(&solved))
    }

    fn solved_parameters(
        &self,
        scheme: &Scheme,
        target: &Type,
    ) -> Option<FxHashMap<GenericId, Type>> {
        let chooser = scheme.clause_chooser()?;
        let mut solved = FxHashMap::default();
        solved.insert(chooser.id, target.clone());
        for bound in &chooser.bounds {
            if let Some(Type::Generic(other)) = bound.argument
                && let Some(argument) = self.settled_argument(bound, target)
            {
                solved.insert(other, argument);
            }
        }
        Some(solved)
    }

    fn settled_argument(&self, bound: &Bound, target: &Type) -> Option<Type> {
        let open = Bound {
            argument: Some(self.open.clone()),
            ..bound.clone()
        };
        match self
            .traits
            .rows(bound.binding)
            .settle_lone_row(&open, target)?
        {
            Selection::Implemented { argument, .. } => argument,
            Selection::Undecided | Selection::Missing => None,
        }
    }
}
