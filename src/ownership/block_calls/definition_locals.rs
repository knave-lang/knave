use std::ops::Deref;

use rustc_hash::FxHashSet;

use super::borrowed_functions::BorrowedFunctions;
use super::call_form::CallForm;
use super::conflicting_arguments::ConflictingArguments;
use super::enclosing_definition::EnclosingDefinition;
use super::mutable_locals::MutableLocals;
use super::result_borrows::ResultBorrows;
use super::reused_locals::ReusedLocals;
use super::template_call_order::TemplateCallOrder;
use super::trait_method_callee::TraitMethodCallee;
use crate::core::{BindingId, RustTemplate};
use crate::types::{PassedCall, TypedBinder, TypedExpr, TypedLambda, TypedProgram};

pub struct DefinitionLocals<'p> {
    enclosing: EnclosingDefinition<'p>,
    mutable: FxHashSet<BindingId>,
    borrowed_functions: BorrowedFunctions<'p>,
    reused: ReusedLocals,
}

impl<'p> DefinitionLocals<'p> {
    pub fn none_in(program: &'p TypedProgram) -> Self {
        Self {
            enclosing: EnclosingDefinition {
                program,
                value: None,
            },
            mutable: FxHashSet::default(),
            borrowed_functions: BorrowedFunctions::none_in(program),
            reused: ReusedLocals::default(),
        }
    }

    pub fn of(program: &'p TypedProgram, definition: &'p TypedExpr) -> Self {
        let borrowed_functions = BorrowedFunctions::of(program, definition);
        let reused = ReusedLocals::of(program, definition);
        let mut mutable = MutableLocals::of(definition);
        mutable.extend((program.ownership.lambdas.mutable_bindings.iter()).copied());
        mutable.extend(borrowed_functions.mutably_borrowed_arguments());
        let changed = reused.changed_locals(|parameter| mutable.contains(parameter));
        mutable.extend(changed);
        Self {
            enclosing: EnclosingDefinition {
                program,
                value: Some(definition),
            },
            mutable: mutable.into_set(),
            borrowed_functions,
            reused,
        }
    }

    pub fn is_mutable(&self, local: BindingId) -> bool {
        self.mutable.contains(&local)
    }

    pub fn changes_in_place(&self, param: &TypedBinder) -> bool {
        self.is_mutable(param.binding)
            && !param.ty.is_reference()
            && (self.borrowed_functions())
                .parameter_borrow(param.binding)
                .is_none()
    }

    pub fn borrowed_functions(&self) -> &BorrowedFunctions<'p> {
        &self.borrowed_functions
    }

    pub fn reused_by(&self, parameter: BindingId) -> Option<BindingId> {
        self.reused.local_of(parameter)
    }

    pub fn call_form<'e, T: Deref<Target = RustTemplate>>(
        &self,
        call: PassedCall<'e>,
        template_of: impl FnOnce(&'e TypedExpr) -> Option<T>,
    ) -> CallForm<'e, T> {
        if let Some(lambda) = TypedLambda::inlinable_literal(call.callee) {
            return CallForm::InlinedLiteral(lambda);
        }
        if let Some(method) = TraitMethodCallee::method(self.enclosing.program, call.callee) {
            return CallForm::TraitMethod(method);
        }
        if let Some(template) = template_of(call.callee) {
            return self.template_form(template, call);
        }
        match ConflictingArguments::of(call).last(&self.mutable) {
            Some(last) => CallForm::BlockOfArguments { last },
            None => CallForm::Plain,
        }
    }

    fn template_form<'e, T: Deref<Target = RustTemplate>>(
        &self,
        template: T,
        call: PassedCall<'e>,
    ) -> CallForm<'e, T> {
        let early = TemplateCallOrder::of(self.enclosing, &template, call).bound_early();
        if early.is_empty() || ResultBorrows::of(self.enclosing.program, call).may_reach(&early) {
            CallForm::Template(template)
        } else {
            CallForm::TemplateAfterArguments { template, early }
        }
    }
}
