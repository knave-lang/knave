use std::cell::OnceCell;

use super::borrowed_functions::BorrowedFunctions;
use super::call_form::CallForm;
use super::local_declarations::LocalDeclarations;
use super::placement::CallScope;
use crate::core::BindingId;
use crate::ownership::call_ties::CallTies;
use crate::ownership::result_ties::ResultTies;
use crate::types::{PassedCall, TypedBinder, TypedExpr, TypedProgram};

pub struct DefinitionLocals<'p> {
    program: &'p TypedProgram,
    declarations: LocalDeclarations<'p>,
    ties: OnceCell<ResultTies<'p>>,
}

impl<'p> DefinitionLocals<'p> {
    pub fn none_in(program: &'p TypedProgram) -> Self {
        Self::declared(program, LocalDeclarations::none_in(program))
    }

    pub fn of(program: &'p TypedProgram, definition: &TypedExpr) -> Self {
        Self::declared(program, LocalDeclarations::of(program, definition))
    }

    fn declared(program: &'p TypedProgram, declarations: LocalDeclarations<'p>) -> Self {
        Self {
            program,
            declarations,
            ties: OnceCell::new(),
        }
    }

    pub fn is_mutable(&self, local: BindingId) -> bool {
        self.declarations.is_mutable(local)
    }

    pub fn changes_in_place(&self, param: &TypedBinder) -> bool {
        self.is_mutable(param.binding)
            && !param.ty.is_reference()
            && (self.borrowed_functions())
                .parameter_borrow(param.binding)
                .is_none()
    }

    pub fn borrowed_functions(&self) -> &BorrowedFunctions<'p> {
        self.declarations.borrowed_functions()
    }

    pub fn reused_by(&self, parameter: BindingId) -> Option<BindingId> {
        self.declarations.reused_by(parameter)
    }

    pub fn call_form<'e, T>(
        &self,
        call: PassedCall<'e>,
        template_of: impl FnOnce(&'e TypedExpr) -> Option<T>,
    ) -> CallForm<'e, T> {
        CallForm::of(self, call, template_of)
    }
}

impl<'p> CallScope<'p> for DefinitionLocals<'p> {
    fn program(&self) -> &'p TypedProgram {
        self.program
    }

    fn ties(&self) -> &dyn CallTies {
        self.ties.get_or_init(|| ResultTies::new(self.program))
    }

    fn is_mutable(&self, local: BindingId) -> bool {
        self.declarations.is_mutable(local)
    }
}
