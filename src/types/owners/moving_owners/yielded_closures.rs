use std::rc::Rc;

use super::call_scope::{CallScope, ScopedClosure, ScopedValue};
use super::value_part::ValuePart;
use crate::core::{BindingId, FieldLabel};
use crate::types::passing::PassedCall;
use crate::types::program_definitions::ProgramDefinitions;
use crate::types::returned_values::ReturnedValues;
use crate::types::typed::{TypedExpr, TypedExprKind, TypedLeaf, TypedProgram, TypedStructExpr};

pub(super) struct YieldedClosures<'p> {
    program: &'p TypedProgram,
}

impl<'p> YieldedClosures<'p> {
    pub(super) fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub(super) fn by(&self, yielding: &ScopedValue<'p>) -> Vec<ScopedClosure<'p>> {
        let ScopedValue { value, part, scope } = yielding;
        let chosen = ReturnedValues::new(self.program).of_value(value);
        (chosen.into_iter())
            .flat_map(|chosen| {
                self.by_chosen(&ScopedValue {
                    value: chosen,
                    part: part.clone(),
                    scope: Rc::clone(scope),
                })
            })
            .collect()
    }

    fn by_chosen(&self, chosen: &ScopedValue<'p>) -> Vec<ScopedClosure<'p>> {
        let ScopedValue { value, part, scope } = chosen;
        match &value.kind {
            TypedExprKind::Fn(lambda) => vec![ScopedClosure {
                lambda,
                scope: Rc::clone(scope),
            }],
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => self.by_binding(*binding, chosen),
            TypedExprKind::Variant(variant, payloads, order) => {
                let payloads = order.in_field_order(payloads);
                self.by_parts(*variant, &payloads, chosen)
            }
            TypedExprKind::Struct(TypedStructExpr::New(structure, written)) => {
                let fields = self.in_declared_order(*structure, written);
                self.by_parts(*structure, &fields, chosen)
            }
            TypedExprKind::Call(callee, arguments) => {
                let call = PassedCall { callee, arguments };
                (self.called_by(callee, scope).iter())
                    .filter_map(|called| called.result_of(&call, scope))
                    .flat_map(|result| {
                        self.by(&ScopedValue {
                            part: part.clone(),
                            ..result
                        })
                    })
                    .collect()
            }
            _ => Vec::new(),
        }
    }

    fn by_binding(&self, binding: BindingId, read: &ScopedValue<'p>) -> Vec<ScopedClosure<'p>> {
        (read.scope.value_of(binding).into_iter())
            .flat_map(|bound| {
                let part = bound.part.of_part(&read.part);
                self.by(&ScopedValue { part, ..bound })
            })
            .collect()
    }

    fn by_parts(
        &self,
        holder: BindingId,
        parts: &[&'p TypedExpr],
        built: &ScopedValue<'p>,
    ) -> Vec<ScopedClosure<'p>> {
        let (read, inner) = match built.part.split_outermost() {
            Some((step, inner)) if step.holder == holder => {
                (parts.get(step.position..=step.position), inner)
            }
            Some(_) => (None, ValuePart::default()),
            None => (Some(parts), ValuePart::default()),
        };
        (read.into_iter().flatten())
            .flat_map(|value| {
                self.by(&ScopedValue {
                    value,
                    part: inner.clone(),
                    scope: Rc::clone(&built.scope),
                })
            })
            .collect()
    }

    fn in_declared_order(
        &self,
        structure: BindingId,
        written: &'p [(FieldLabel, TypedExpr)],
    ) -> Vec<&'p TypedExpr> {
        let structs = self.program.declarations.types().structs();
        (structs.get(structure).into_iter())
            .flat_map(|definition| &definition.fields)
            .filter_map(|(name, _)| written.iter().find(|(label, _)| label.name == *name))
            .map(|(_, value)| value)
            .collect()
    }

    fn called_by(
        &self,
        callee: &'p TypedExpr,
        scope: &Rc<CallScope<'p>>,
    ) -> Vec<ScopedClosure<'p>> {
        match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(function)) => {
                (self.definition_called(*function, callee, scope).into_iter()).collect()
            }
            _ => self.by(&ScopedValue::whole(callee, scope)),
        }
    }

    fn definition_called(
        &self,
        function: BindingId,
        callee: &TypedExpr,
        scope: &Rc<CallScope<'p>>,
    ) -> Option<ScopedClosure<'p>> {
        let definition = ProgramDefinitions::new(self.program).find(function)?;
        Some(ScopedClosure {
            lambda: definition.value.lambda_value()?,
            scope: scope.of_called(definition, &callee.ty),
        })
    }
}
