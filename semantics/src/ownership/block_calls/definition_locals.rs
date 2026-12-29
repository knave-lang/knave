use std::cell::OnceCell;

use rustc_hash::FxHashSet;

use super::argument_lender::ArgumentLender;
use super::argument_lenders::ArgumentLenders;
use super::argument_placement::ArgumentPlacement;
use super::borrowed_functions::BorrowedFunctions;
use super::call_form::CallForm;
use super::certain_uses::CertainUses;
use super::conflicting_arguments::ConflictingArguments;
use super::mutable_locals::MutableLocals;
use super::reused_locals::ReusedLocals;
use super::trait_method_callee::TraitMethodCallee;
use crate::core::BindingId;
use crate::types::{PassedCall, TypedBinder, TypedExpr, TypedLambda, TypedProgram};

pub struct DefinitionLocals<'p> {
    program: &'p TypedProgram,
    mutable: FxHashSet<BindingId>,
    borrowed_functions: BorrowedFunctions<'p>,
    reused: ReusedLocals,
    lenders: OnceCell<ArgumentLenders<'p>>,
}

impl<'p> DefinitionLocals<'p> {
    pub fn none_in(program: &'p TypedProgram) -> Self {
        Self {
            program,
            mutable: FxHashSet::default(),
            borrowed_functions: BorrowedFunctions::none_in(program),
            reused: ReusedLocals::default(),
            lenders: OnceCell::new(),
        }
    }

    pub fn of(program: &'p TypedProgram, definition: &TypedExpr) -> Self {
        let borrowed_functions = BorrowedFunctions::of(program, definition);
        let reused = ReusedLocals::of(program, definition);
        let mut mutable = MutableLocals::of(definition);
        mutable.extend((program.ownership.lambdas.mutable_bindings.iter()).copied());
        mutable.extend(borrowed_functions.mutably_borrowed_arguments());
        let changed = reused.changed_locals(|parameter| mutable.contains(parameter));
        mutable.extend(changed);
        Self {
            program,
            mutable: mutable.into_set(),
            borrowed_functions,
            reused,
            lenders: OnceCell::new(),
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
        match ConflictingArguments::of(call).last(&self.mutable, CertainUses::of(self.program)) {
            Some(last) => CallForm::BlockOfArguments(self.placements(call, last)),
            None => CallForm::Plain,
        }
    }

    fn placements(&self, call: PassedCall, last: usize) -> Vec<ArgumentPlacement> {
        let conflicts = ConflictingArguments::of(call);
        (call.arguments.iter().enumerate())
            .map(|(position, argument)| {
                if position > last || conflicts.stays_in_the_call(position) {
                    ArgumentPlacement::InTheCall
                } else if conflicts.takes_mutably(position) {
                    self.placement_of_a_computed_loan(&argument.value)
                } else {
                    ArgumentPlacement::AfterItsTemporaries
                }
            })
            .collect()
    }

    fn placement_of_a_computed_loan(&self, loan: &TypedExpr) -> ArgumentPlacement {
        let lenders = (self.lenders).get_or_init(|| ArgumentLenders::new(self.program));
        match lenders.of(loan) {
            ArgumentLender::Caller => ArgumentPlacement::BeforeTheCall,
            ArgumentLender::Argument => ArgumentPlacement::AfterItsTemporaries,
            ArgumentLender::Unknown => ArgumentPlacement::InTheCall,
        }
    }
}
