use rustc_hash::FxHashSet;

use super::borrowed_functions::BorrowedFunctions;
use super::call_form::CallForm;
use super::held_loans::HeldLoans;
use super::mutable_locals::MutableLocals;
use super::plain_call_arguments::PlainCallArguments;
use super::reused_locals::ReusedLocals;
use super::trait_method_callee::TraitMethodCallee;
use crate::core::BindingId;
use crate::types::{PassedCall, TypedBinder, TypedExpr, TypedLambda, TypedProgram};

pub struct DefinitionLocals<'p> {
    program: &'p TypedProgram,
    mutable: FxHashSet<BindingId>,
    borrowed_functions: BorrowedFunctions<'p>,
    reused: ReusedLocals,
    held_loans: HeldLoans<'p>,
}

impl<'p> DefinitionLocals<'p> {
    pub fn none_in(program: &'p TypedProgram) -> Self {
        Self {
            program,
            mutable: FxHashSet::default(),
            borrowed_functions: BorrowedFunctions::none_in(program),
            reused: ReusedLocals::default(),
            held_loans: HeldLoans::new(program),
        }
    }

    pub fn of(program: &'p TypedProgram, definition: &TypedExpr) -> Self {
        let borrowed_functions = BorrowedFunctions::of(program, definition);
        let reused = ReusedLocals::of(program, definition);
        let mut mutable = MutableLocals::of(definition);
        mutable.extend((program.ownership.mutable_function_bindings.iter()).copied());
        mutable.extend(borrowed_functions.mutably_borrowed_arguments());
        let changed = reused.changed_locals(|parameter| mutable.contains(parameter));
        mutable.extend(changed);
        Self {
            program,
            mutable: mutable.into_set(),
            borrowed_functions,
            reused,
            held_loans: HeldLoans::new(program),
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

    pub fn call_form<'e, T>(
        &self,
        call: PassedCall<'e>,
        template_of: impl FnOnce(&'e TypedExpr) -> Option<T>,
    ) -> CallForm<'e, T> {
        if let Some(lambda) = TypedLambda::inlinable_literal(call.callee) {
            return CallForm::InlinedLiteral(lambda);
        }
        if let Some(method) = TraitMethodCallee::method(self.program, call.callee) {
            return CallForm::TraitMethod(method);
        }
        if let Some(template) = template_of(call.callee) {
            return CallForm::Template(template);
        }
        let early = PlainCallArguments::of(call, &self.mutable).bound_early(&self.held_loans);
        if early.is_empty() {
            CallForm::Plain
        } else {
            CallForm::BlockOfArguments(early)
        }
    }
}
