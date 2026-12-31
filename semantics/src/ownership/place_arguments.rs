mod refused_calls;
mod shared_borrow_places;

use rustc_hash::FxHashMap;

pub use refused_calls::RefusedCalls;
use shared_borrow_places::SharedBorrowPlaces;

use super::functions::{FunctionInfo, FunctionTable};
use super::problems::{ChangeSite, OwnershipProblems};
use super::whole_value_changes::WholeValueChanges;
use crate::core::BindingId;
use crate::diagnostic::{Diagnostic, Diagnostics};
use crate::types::{
    CopyRules, PassedCall, ProgramDefinitions, TailCalls, Type, TypedArgument, TypedExpr,
    TypedExprKind, TypedLeaf, TypedProgram,
};

pub struct PlaceArguments<'a> {
    program: &'a TypedProgram,
    functions: &'a FunctionTable,
    function_params: &'a FxHashMap<BindingId, Vec<Type>>,
    copy: &'a CopyRules<'a>,
}

impl<'a> PlaceArguments<'a> {
    pub fn new(
        program: &'a TypedProgram,
        functions: &'a FunctionTable,
        function_params: &'a FxHashMap<BindingId, Vec<Type>>,
        copy: &'a CopyRules<'a>,
    ) -> Self {
        Self {
            program,
            functions,
            function_params,
            copy,
        }
    }

    pub fn report_into(&self, diagnostics: &mut Diagnostics) -> RefusedCalls {
        let mut report = (diagnostics, RefusedCalls::default());
        for definition in ProgramDefinitions::new(self.program).judged() {
            let tail_calls = match &definition.value.kind {
                TypedExprKind::Fn(lambda) => TailCalls::of(Some(definition.binding), lambda)
                    .arguments()
                    .to_vec(),
                _ => Vec::new(),
            };
            self.visit(&definition.value, &tail_calls, &mut report);
        }
        report.1
    }

    fn visit(
        &self,
        expr: &TypedExpr,
        tail_calls: &[&[TypedArgument]],
        report: &mut (&mut Diagnostics, RefusedCalls),
    ) {
        if let Some(PassedCall { callee, arguments }) = PassedCall::of(expr)
            && !Self::is_tail_call(arguments, tail_calls)
        {
            self.call(callee, arguments, report);
        }
        for child in expr.children() {
            self.visit(child, tail_calls, report);
        }
    }

    fn is_tail_call(arguments: &[TypedArgument], tail_calls: &[&[TypedArgument]]) -> bool {
        tail_calls
            .iter()
            .any(|tail_call| std::ptr::eq(tail_call.as_ptr(), arguments.as_ptr()))
    }

    fn call(
        &self,
        callee: &TypedExpr,
        arguments: &[TypedArgument],
        (diagnostics, refused): &mut (&mut Diagnostics, RefusedCalls),
    ) {
        let TypedExprKind::Leaf(TypedLeaf::Global(function, _)) = callee.kind else {
            return;
        };
        let (Some(info), Some(params)) = (
            self.functions.definition(function),
            self.function_params.get(&function),
        ) else {
            return;
        };
        for ((slot, param), argument) in info.params.iter().zip(params).zip(arguments) {
            if let Type::Mut(_, changed) = param
                && slot.inferable
            {
                let change = || self.change_site(function, info, slot.binding);
                if let Some(diagnostic) = self.unchangeable(changed, &argument.value, change) {
                    diagnostics.push(diagnostic);
                    refused.add(argument, arguments);
                }
            }
        }
    }

    fn unchangeable(
        &self,
        changed: &Type,
        value: &TypedExpr,
        change: impl FnOnce() -> Option<ChangeSite>,
    ) -> Option<Diagnostic> {
        if self.is_behind_a_shared_borrow(changed, value) {
            Some(OwnershipProblems::inferred_mut_of_shared_borrow(
                value.span,
                change(),
            ))
        } else if value.is_place() || matches!(value.kind, TypedExprKind::Borrow(..)) {
            None
        } else {
            Some(self.copy_argument(value, change()))
        }
    }

    fn is_behind_a_shared_borrow(&self, changed: &Type, value: &TypedExpr) -> bool {
        let borrowed = SharedBorrowPlaces::new(self.program);
        borrowed.own(value) || (matches!(changed, Type::Generic(_)) && borrowed.hold(value))
    }

    fn change_site(
        &self,
        function: BindingId,
        info: &FunctionInfo,
        param: BindingId,
    ) -> Option<ChangeSite> {
        WholeValueChanges::site(&info.lambda, param).map(|span| ChangeSite {
            function: self.program.bindings.get(function).name().into(),
            span,
        })
    }

    fn copy_argument(&self, value: &TypedExpr, change: Option<ChangeSite>) -> Diagnostic {
        let is_literal = matches!(value.kind, TypedExprKind::Leaf(TypedLeaf::Literal(_)));
        if matches!(value.ty, Type::Ref(..)) && !is_literal {
            return OwnershipProblems::inferred_mut_of_shared_borrow(value.span, change);
        }
        let TypedExprKind::Leaf(TypedLeaf::Global(definition, _)) = value.kind else {
            return OwnershipProblems::inferred_mut_of_copy(value.span, change);
        };
        let name = self.program.bindings.get(definition).name();
        if self.copy.is_copy(&value.ty) {
            OwnershipProblems::inferred_mut_of_copy_definition(value.span, change, name)
        } else {
            OwnershipProblems::inferred_mut_of_cloned_definition(value.span, change, name)
        }
    }
}
