use rustc_hash::FxHashMap;

use super::aliases::{LetAlias, LetAliases};
use super::bound_closures::BoundClosures;
use super::lent_borrow_problems::{
    AliasLabel, LentBorrowProblems, LentCall, LentLocal, LentParameter, PassedParameter,
};
use super::local_borrows::{LocalBorrows, OwnedFields};
use super::parameter_owner::ParameterOwner;
use super::promoted_constants::PromotedConstants;
use crate::core::BindingId;
use crate::diagnostic::Diagnostic;
use crate::types::{
    DefinitionTable, TypedArgument, TypedBinder, TypedDefinition, TypedExpr, TypedExprKind,
    TypedLambda, TypedLeaf, TypedProgram,
};

pub struct LentBorrows<'p> {
    program: &'p TypedProgram,
    definitions: &'p DefinitionTable<'p>,
}

struct LendingClosure<'d> {
    links: Vec<LetAlias<'d>>,
    parameters: Vec<Option<LendingParameter<'d>>>,
}

#[derive(Clone, Copy)]
struct LendingParameter<'d> {
    closure: BindingId,
    binder: &'d TypedBinder,
    is_refused: bool,
}

impl LendingParameter<'_> {
    fn refused_first(known: Option<Self>, other: Option<Self>) -> Option<Self> {
        match (known, other) {
            (Some(known), Some(other)) if other.is_refused && !known.is_refused => Some(other),
            _ => known.or(other),
        }
    }
}

type LocalCall<'e> = (BindingId, &'e [TypedArgument]);

impl<'p> LentBorrows<'p> {
    pub fn new(program: &'p TypedProgram, definitions: &'p DefinitionTable<'p>) -> Self {
        Self {
            program,
            definitions,
        }
    }

    pub fn check_definition(&self, definition: &TypedDefinition) -> Vec<Diagnostic> {
        let TypedExprKind::Fn(function) = &definition.value.kind else {
            return Vec::new();
        };
        let closures = self.lending_closures(&definition.value);
        let constants = PromotedConstants::new(self.program);
        let borrows = LocalBorrows::dropped_in(function, ParameterOwner::Function, constants)
            .and_through(OwnedFields::new(self.program));
        Self::local_calls(&definition.value)
            .into_iter()
            .filter_map(|(called, arguments)| Some((called, closures.get(&called)?, arguments)))
            .flat_map(|(called, closure, arguments)| {
                self.lent_locals(&borrows, called, closure, arguments)
            })
            .collect()
    }

    fn lending_closures<'d>(
        &self,
        value: &'d TypedExpr,
    ) -> FxHashMap<BindingId, LendingClosure<'d>> {
        let aliases = LetAliases::unannotated_in(value);
        aliases
            .entries()
            .map(|(binding, bound)| {
                let parameters = BoundClosures::new(self.definitions, &aliases).of(binding, bound);
                let closure = LendingClosure {
                    links: aliases.links(binding),
                    parameters: self.lent_by_any(&parameters),
                };
                (binding, closure)
            })
            .collect()
    }

    fn lent_by_any<'d>(
        &self,
        closures: &[(BindingId, &'d TypedLambda)],
    ) -> Vec<Option<LendingParameter<'d>>> {
        let mut lent: Vec<Option<LendingParameter<'d>>> = Vec::new();
        for (name, closure) in closures {
            let parameters = self.lent_parameters(*name, closure);
            lent.resize(lent.len().max(parameters.len()), None);
            for (known, parameter) in lent.iter_mut().zip(parameters) {
                *known = LendingParameter::refused_first(*known, parameter);
            }
        }
        lent
    }

    fn lent_parameters<'d>(
        &self,
        name: BindingId,
        closure: &'d TypedLambda,
    ) -> Vec<Option<LendingParameter<'d>>> {
        let regions = &self.program.ownership.regions;
        if !regions.tied(closure).is_empty() {
            return Vec::new();
        }
        let refused = &regions.closure_forms().refused;
        (closure.params.iter())
            .map(|binder| {
                let is_refused = refused.contains(&binder.binding);
                let is_lent = is_refused || Self::returns(closure, binder.binding);
                is_lent.then_some(LendingParameter {
                    closure: name,
                    binder,
                    is_refused,
                })
            })
            .collect()
    }

    fn returns(closure: &TypedLambda, parameter: BindingId) -> bool {
        LocalBorrows::tail_of(&closure.body).is_some_and(|tail| {
            LocalBorrows::lent_by(closure, parameter)
                .returned(tail)
                .is_some()
        })
    }

    fn local_calls(expr: &TypedExpr) -> Vec<LocalCall<'_>> {
        let mut calls = Vec::new();
        Self::collect_local_calls(expr, &mut calls);
        calls
    }

    fn collect_local_calls<'e>(expr: &'e TypedExpr, calls: &mut Vec<LocalCall<'e>>) {
        calls.extend(Self::local_call(expr));
        expr.children()
            .into_iter()
            .for_each(|child| Self::collect_local_calls(child, calls));
    }

    fn local_call(expr: &TypedExpr) -> Option<LocalCall<'_>> {
        let TypedExprKind::Call(callee, arguments) = &expr.kind else {
            return None;
        };
        let TypedExprKind::Leaf(TypedLeaf::Local(closure)) = callee.kind else {
            return None;
        };
        Some((closure, arguments))
    }

    fn lent_locals(
        &self,
        borrows: &LocalBorrows,
        called: BindingId,
        closure: &LendingClosure,
        arguments: &[TypedArgument],
    ) -> Vec<Diagnostic> {
        let call = LentCall {
            called: self.name(called),
            aliases: closure
                .links
                .iter()
                .map(|link| self.alias_label(link))
                .collect(),
        };
        arguments
            .iter()
            .zip(&closure.parameters)
            .filter_map(|(argument, parameter)| {
                let parameter = (*parameter)?;
                let lent = LentParameter {
                    span: parameter.binder.span,
                    closure: self.name(parameter.closure),
                };
                if let Some(passed) = self.elided_parameter(argument, parameter) {
                    return Some(LentBorrowProblems::parameter(passed, lent, &call));
                }
                let dropped = borrows.borrowed_by(argument)?.dropped;
                Some(LentBorrowProblems::local(
                    LentLocal {
                        borrowed: argument.value.span,
                        dropped: &dropped,
                    },
                    lent,
                    &call,
                ))
            })
            .collect()
    }

    fn elided_parameter(
        &self,
        argument: &TypedArgument,
        lending: LendingParameter,
    ) -> Option<PassedParameter> {
        let TypedExprKind::Leaf(TypedLeaf::Local(passed)) = argument.value.kind else {
            return None;
        };
        let elided = &self
            .program
            .ownership
            .regions
            .closure_forms()
            .elided_parameters;
        let is_elided =
            lending.is_refused && argument.value.ty.is_reference() && elided.contains(&passed);
        let parameter = self.program.bindings.get(passed).span()?;
        is_elided.then_some(PassedParameter {
            borrowed: argument.value.span,
            parameter,
        })
    }

    fn alias_label(&self, link: &LetAlias) -> AliasLabel<'p> {
        AliasLabel {
            span: link.bound.span,
            alias: self.name(link.alias),
            target: self.name(link.target),
        }
    }

    fn name(&self, binding: BindingId) -> &'p str {
        self.program.bindings.get(binding).name()
    }
}
