mod changed_borrows;
mod parameter_rebinder;

use rustc_hash::FxHashSet;

pub use changed_borrows::ChangedBorrows;
pub use parameter_rebinder::ParameterRebinder;

use super::borrowed_functions::BorrowedFunctions;
use super::call_form::CallForm;
use super::mutable_bindings::MutableBindings;
use super::mutable_locals::MutableLocals;
use super::reused_locals::ReusedLocals;
use crate::core::BindingId;
use crate::types::{PassedCall, TypedBinder, TypedExpr, TypedProgram};

pub struct DefinitionLocals<'p> {
    program: &'p TypedProgram,
    mutable: FxHashSet<BindingId>,
    rebound: FxHashSet<BindingId>,
    borrowed_functions: BorrowedFunctions<'p>,
    reused: ReusedLocals,
}

impl<'p> DefinitionLocals<'p> {
    pub fn none_in(program: &'p TypedProgram) -> Self {
        Self {
            program,
            mutable: FxHashSet::default(),
            rebound: FxHashSet::default(),
            borrowed_functions: BorrowedFunctions::none_in(program),
            reused: ReusedLocals::default(),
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
            rebound: FxHashSet::default(),
            borrowed_functions,
            reused,
        }
    }

    pub fn mutable_bindings(&self) -> MutableBindings<'_> {
        MutableBindings::new(&self.mutable)
    }

    pub fn changes_in_place(&self, param: &TypedBinder) -> bool {
        self.is_changed(param) && !self.rebound.contains(&param.binding)
    }

    fn is_changed(&self, param: &TypedBinder) -> bool {
        self.mutable_bindings().hold_the_value_of(param)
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
        CallForm::of((self.program, call), template_of, |local| {
            self.mutable_bindings().contain(local)
        })
    }
}

impl From<DefinitionLocals<'_>> for FxHashSet<BindingId> {
    fn from(locals: DefinitionLocals<'_>) -> Self {
        locals.mutable
    }
}
