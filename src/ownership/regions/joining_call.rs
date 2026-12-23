use super::declared_call::DeclaredCall;
use super::placement::Placement;
use super::user_rust::UserRust;
use crate::types::{DefinitionTable, OpaqueTypes, PassedCall, Type, TypedExpr, TypedProgram};

pub(super) struct JoiningCall<'a> {
    declared: DeclaredCall<'a>,
    opaque_types: OpaqueTypes<'a>,
    passed: PassedCall<'a>,
    result: &'a Type,
    is_user_rust: bool,
}

impl<'a> JoiningCall<'a> {
    pub(super) fn new(
        program: &'a TypedProgram,
        definitions: &DefinitionTable<'a>,
        call: &'a TypedExpr,
    ) -> Option<Self> {
        let passed = PassedCall::of(call)?;
        let opaque_types = OpaqueTypes::new(program.declarations.types().rust_types());
        let user_rust = UserRust::of(program);
        Some(Self {
            declared: DeclaredCall::of(definitions, program, passed),
            opaque_types,
            passed,
            result: &call.ty,
            is_user_rust: user_rust.defines_template(passed.callee)
                || user_rust.writes_called_template(passed.callee, call.span),
        })
    }

    pub(super) fn result_in(&self, placement: Placement) -> Placement {
        if self.is_distinct(self.result) {
            placement
        } else {
            Placement::Alone
        }
    }

    pub(super) fn argument(&self, position: usize) -> Placement {
        let is_joined_by_user_rust = self.is_user_rust && self.user_rust_may_join(position);
        if is_joined_by_user_rust || self.declared.joins_another_value(position) {
            Placement::Meeting
        } else {
            Placement::Alone
        }
    }

    pub(super) fn callback_results(&self, position: usize) -> Placement {
        if self.declared.joins_results_of(position) {
            Placement::Meeting
        } else {
            Placement::Alone
        }
    }

    fn user_rust_may_join(&self, position: usize) -> bool {
        let ty = &self.passed.arguments[position].value.ty;
        if matches!(ty, Type::Function(..)) {
            let functions = (self.passed.arguments.iter())
                .filter(|argument| argument.value.ty.holds_function());
            return functions.count() > 1;
        }
        self.is_distinct(ty)
    }

    fn is_distinct(&self, ty: &Type) -> bool {
        ty.holds_function() || self.opaque_types.appear_in(ty)
    }
}
