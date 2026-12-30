use rustc_hash::FxHashSet;

use super::borrowed_functions::BorrowedFunctions;
use super::mutable_locals::MutableLocals;
use super::reused_locals::ReusedLocals;
use crate::core::BindingId;
use crate::types::{TypedExpr, TypedProgram};

pub(super) struct LocalDeclarations<'p> {
    mutable: FxHashSet<BindingId>,
    borrowed_functions: BorrowedFunctions<'p>,
    reused: ReusedLocals,
}

impl<'p> LocalDeclarations<'p> {
    pub(super) fn none_in(program: &'p TypedProgram) -> Self {
        Self {
            mutable: FxHashSet::default(),
            borrowed_functions: BorrowedFunctions::none_in(program),
            reused: ReusedLocals::default(),
        }
    }

    pub(super) fn of(program: &'p TypedProgram, definition: &TypedExpr) -> Self {
        let borrowed_functions = BorrowedFunctions::of(program, definition);
        let reused = ReusedLocals::of(program, definition);
        let mut mutable = MutableLocals::of(definition);
        mutable.extend((program.ownership.lambdas.mutable_bindings.iter()).copied());
        mutable.extend(borrowed_functions.mutably_borrowed_arguments());
        let changed = reused.changed_locals(|parameter| mutable.contains(parameter));
        mutable.extend(changed);
        Self {
            mutable: mutable.into_set(),
            borrowed_functions,
            reused,
        }
    }

    pub(super) fn is_mutable(&self, local: BindingId) -> bool {
        self.mutable.contains(&local)
    }

    pub(super) fn into_mutable(self) -> FxHashSet<BindingId> {
        self.mutable
    }

    pub(super) fn borrowed_functions(&self) -> &BorrowedFunctions<'p> {
        &self.borrowed_functions
    }

    pub(super) fn reused_by(&self, parameter: BindingId) -> Option<BindingId> {
        self.reused.local_of(parameter)
    }
}
