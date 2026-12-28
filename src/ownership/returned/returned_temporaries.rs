use rustc_hash::FxHashMap;

use super::computed_values::ComputedValues;
use crate::core::BindingId;
use crate::diagnostic::Diagnostics;
use crate::ownership::call_ties::CallTies;
use crate::ownership::dropped_value::DroppedValue;
use crate::ownership::problems::OwnershipProblems;
use crate::ownership::result_ties::ResultTies;
use crate::types::{
    Borrow, PassedCall, ProgramDefinitions, Type, TypedArgument, TypedDefinition, TypedExpr,
    TypedExprKind, TypedLeaf, TypedProgram, TypedStructExpr,
};

pub struct ReturnedTemporaries<'p> {
    program: &'p TypedProgram,
    ties: ResultTies<'p>,
    computed: ComputedValues<'p>,
    bound: FxHashMap<BindingId, &'p TypedExpr>,
}

impl<'p> ReturnedTemporaries<'p> {
    pub fn check(mut program: TypedProgram) -> Result<TypedProgram, Diagnostics> {
        let mut problems = ReturnedTemporaries::of(&program).problems();
        if problems.is_empty() {
            return Ok(program);
        }
        problems.extend(std::mem::take(&mut program.warnings));
        Err(problems)
    }

    fn of(program: &'p TypedProgram) -> Self {
        Self {
            program,
            ties: ResultTies::new(program),
            computed: ComputedValues::new(program),
            bound: ProgramDefinitions::new(program)
                .judged_of_user()
                .flat_map(|definition| definition.value.let_bindings())
                .map(|(binder, bound)| (binder.binding, bound))
                .collect(),
        }
    }

    fn problems(&self) -> Diagnostics {
        ProgramDefinitions::new(self.program)
            .judged_of_user()
            .filter(|definition| self.is_emitted_at_one_type(definition))
            .filter_map(TypedDefinition::with_lambda)
            .filter_map(|(_, lambda)| lambda.body.tail())
            .flat_map(|result| self.returned_by(result))
            .map(|temporary| DroppedValue::Temporary(temporary.span))
            .map(|dropped| OwnershipProblems::local_borrow(dropped.span(), &dropped))
            .collect()
    }

    fn is_emitted_at_one_type(&self, definition: &TypedDefinition) -> bool {
        definition.scheme.params.is_empty()
            && !(self.program.ownership.reach.unreached).include(definition.binding)
    }

    fn returned_by(&self, value: &'p TypedExpr) -> Vec<&'p TypedExpr> {
        if self.program.type_holds_borrow(&value.ty) {
            self.returned_by_a_borrower(value)
        } else {
            Vec::new()
        }
    }

    fn returned_by_a_borrower(&self, value: &'p TypedExpr) -> Vec<&'p TypedExpr> {
        match &value.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => {
                self.returned_by_each(self.bound.get(binding).copied())
            }
            TypedExprKind::Borrow(_, lent) => self.dropped(lent).into_iter().collect(),
            TypedExprKind::Call(callee, arguments) => {
                self.returned_by_a_call(PassedCall { callee, arguments })
            }
            TypedExprKind::Struct(TypedStructExpr::New(_, fields)) => {
                self.returned_by_each(fields.iter().map(|(_, field)| field))
            }
            TypedExprKind::Variant(_, payloads, _) => self.returned_by_each(payloads),
            TypedExprKind::Control(control) => self.returned_by_each(control.results()),
            _ => Vec::new(),
        }
    }

    fn returned_by_each(
        &self,
        values: impl IntoIterator<Item = &'p TypedExpr>,
    ) -> Vec<&'p TypedExpr> {
        (values.into_iter())
            .flat_map(|value| self.returned_by(value))
            .collect()
    }

    fn returned_by_a_call(&self, call: PassedCall<'p>) -> Vec<&'p TypedExpr> {
        if !Self::is_top_level(call.callee) {
            return Vec::new();
        }
        let Some(ties) = self.ties.of(call) else {
            return Vec::new();
        };
        (call.arguments.iter().enumerate())
            .filter(|(position, _)| ties.tie_at(*position).is_some())
            .flat_map(|(_, argument)| self.lent_by(argument))
            .collect()
    }

    fn is_top_level(callee: &TypedExpr) -> bool {
        matches!(
            callee.kind,
            TypedExprKind::Leaf(TypedLeaf::Global(..) | TypedLeaf::Rust(_))
        )
    }

    fn lent_by(&self, argument: &'p TypedArgument) -> Vec<&'p TypedExpr> {
        match argument.borrow {
            Borrow::Shared | Borrow::Mutable => self.dropped(&argument.value).into_iter().collect(),
            Borrow::None | Borrow::Passthrough if argument.value.ty.is_reference() => {
                self.returned_by(&argument.value)
            }
            _ => Vec::new(),
        }
    }

    fn dropped(&self, lent: &'p TypedExpr) -> Option<&'p TypedExpr> {
        Some(lent).filter(|value| {
            !self.program.type_holds_borrow(&value.ty)
                && !Self::is_or_stores_a_text_view(&value.ty)
                && self.computed.include(value)
        })
    }

    fn is_or_stores_a_text_view(ty: &Type) -> bool {
        ty.is_held_as_view() || ty.parts().into_iter().any(Self::is_or_stores_a_text_view)
    }
}
