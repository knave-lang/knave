use super::lent_value::LentValue;
use super::reached_value::ReachedValue;
use crate::ownership::bound_locals::BoundLocals;
use crate::ownership::kept_temporary_problems::KeptValue;
use crate::ownership::result_source::ResultSource;
use crate::types::owners::BuiltParts;
use crate::types::{TypedBinder, TypedExpr};

pub struct ArgumentScope<'b, 'p, 'e> {
    argument: &'e TypedExpr,
    argument_locals: BoundLocals<'b, 'p, 'e>,
    outliving_locals: Option<BoundLocals<'b, 'p, 'e>>,
}

impl<'b, 'p, 'e> ArgumentScope<'b, 'p, 'e> {
    pub(super) fn new(
        argument: &'e TypedExpr,
        outliving: Option<&'e TypedExpr>,
        parts: &'b BuiltParts<'p>,
    ) -> Self {
        Self {
            argument,
            argument_locals: BoundLocals::in_value(argument, parts),
            outliving_locals: outliving.map(|value| BoundLocals::in_value(value, parts)),
        }
    }

    pub(super) fn argument_locals(&self) -> &BoundLocals<'b, 'p, 'e> {
        &self.argument_locals
    }

    pub(super) fn walked_locals(&self) -> &BoundLocals<'b, 'p, 'e> {
        self.outliving_locals
            .as_ref()
            .unwrap_or(&self.argument_locals)
    }

    pub(super) fn kept_by(&self, parameter: &TypedBinder) -> ResultSource<'e> {
        ResultSource::kept_by_closure(&parameter.ty, self.argument)
    }

    pub(super) fn dropped_in_function(
        &self,
        reached: ReachedValue<'e>,
        function_locals: &BoundLocals<'_, 'p, 'e>,
    ) -> LentValue<'e> {
        let value = reached.value();
        if self.argument_locals.owns(value) {
            LentValue::of(reached, KeptValue::ArgumentLocal)
        } else if function_locals.owns(value) {
            LentValue {
                labeled: self.argument,
                reached,
                kind: KeptValue::FunctionLocal,
            }
        } else {
            LentValue::of(reached, KeptValue::Temporary)
        }
    }
}
