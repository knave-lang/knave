use rustc_hash::FxHashMap;

use super::borrowed_field_problems::BorrowedFieldProblems;
use super::borrowed_fields::BorrowedFields;
use super::change_site::ChangeSite;
use super::functions::{FunctionInfo, FunctionTable};
use super::problems::OwnershipProblems;
use super::whole_value_changes::WholeValueChanges;
use crate::core::BindingId;
use crate::diagnostic::{Diagnostic, Diagnostics};
use crate::types::{
    Borrow, CopyRules, PassedCall, TailCalls, Type, TypedArgument, TypedExpr, TypedExprKind,
    TypedLeaf, TypedProgram,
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

    pub fn check(&self) -> Diagnostics {
        let mut diagnostics = Diagnostics::default();
        for definition in self
            .program
            .modules
            .iter()
            .flat_map(|module| &module.definitions)
        {
            let tail_calls = match &definition.value.kind {
                TypedExprKind::Fn(lambda) => TailCalls::of(Some(definition.binding), lambda)
                    .arguments()
                    .to_vec(),
                _ => Vec::new(),
            };
            self.visit(&definition.value, &tail_calls, &mut diagnostics);
        }
        diagnostics
    }

    fn visit(
        &self,
        expr: &TypedExpr,
        tail_calls: &[&[TypedArgument]],
        diagnostics: &mut Diagnostics,
    ) {
        if let Some(PassedCall { callee, arguments }) = PassedCall::of(expr)
            && !Self::is_tail_call(arguments, tail_calls)
        {
            self.call(callee, arguments, diagnostics);
        }
        for child in expr.children() {
            self.visit(child, tail_calls, diagnostics);
        }
    }

    fn is_tail_call(arguments: &[TypedArgument], tail_calls: &[&[TypedArgument]]) -> bool {
        tail_calls
            .iter()
            .any(|tail_call| std::ptr::eq(tail_call.as_ptr(), arguments.as_ptr()))
    }

    fn call(&self, callee: &TypedExpr, arguments: &[TypedArgument], diagnostics: &mut Diagnostics) {
        let TypedExprKind::Leaf(TypedLeaf::Global(function)) = callee.kind else {
            return;
        };
        let (Some(info), Some(params)) = (
            self.functions.definition(function),
            self.function_params.get(&function),
        ) else {
            return;
        };
        for ((slot, param), argument) in info.params.iter().zip(params).zip(arguments) {
            if slot.inferable
                && matches!(param, Type::Mut(..))
                && !self.can_change(argument)
                && !Self::is_written_as_a_function_value(callee, argument)
            {
                let change = self.change_site(function, info, slot.binding);
                diagnostics.push(self.copy_argument(&argument.value, change));
            }
        }
    }

    fn can_change(&self, argument: &TypedArgument) -> bool {
        let value = &argument.value;
        !self.is_behind_a_shared_borrow(argument)
            && (value.is_place() || matches!(value.kind, TypedExprKind::Borrow(..)))
    }

    fn is_behind_a_shared_borrow(&self, argument: &TypedArgument) -> bool {
        let value = &argument.value;
        let is_borrowed = matches!(value.ty, Type::Ref(..)) && argument.borrow != Borrow::Mutable;
        is_borrowed || BorrowedFields::new(self.program.declarations.types()).include(value)
    }

    fn is_written_as_a_function_value(callee: &TypedExpr, argument: &TypedArgument) -> bool {
        argument.value.is_place() && argument.value.span == callee.span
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
        let borrowed = BorrowedFields::new(self.program.declarations.types());
        if borrowed.include(value) && !matches!(value.ty, Type::Ref(..)) {
            return BorrowedFieldProblems::changed_by_a_call(value.span, change);
        }
        if matches!(value.ty, Type::Ref(..))
            && !matches!(value.kind, TypedExprKind::Leaf(TypedLeaf::Literal(_)))
        {
            return OwnershipProblems::inferred_mut_of_shared_borrow(value.span, change);
        }
        let TypedExprKind::Leaf(TypedLeaf::Global(definition)) = value.kind else {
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
