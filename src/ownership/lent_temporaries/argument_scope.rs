use super::emitted_parameters::EmittedParameters;
use super::lent_value::LentValue;
use super::reached_value::ReachedValue;
use super::temporary_drops::TemporaryDrops;
use crate::ownership::bound_locals::BoundLocals;
use crate::ownership::kept_temporary_problems::KeptValue;
use crate::ownership::result_source::ResultSource;
use crate::types::owners::BuiltParts;
use crate::types::{TypedArgument, TypedBinder, TypedExpr};

pub struct ArgumentScope<'b, 'p, 'e> {
    argument: &'e TypedArgument,
    drops: TemporaryDrops,
    argument_locals: BoundLocals<'b, 'p, 'e>,
    outliving_locals: Option<BoundLocals<'b, 'p, 'e>>,
}

impl<'b, 'p, 'e> ArgumentScope<'b, 'p, 'e> {
    pub(super) fn new(
        (argument, drops): (&'e TypedArgument, TemporaryDrops),
        outliving: Option<&'e TypedExpr>,
        parts: &'b BuiltParts<'p>,
    ) -> Self {
        Self {
            argument,
            drops,
            argument_locals: BoundLocals::in_value(&argument.value, parts),
            outliving_locals: outliving.map(|value| BoundLocals::in_value(value, parts)),
        }
    }

    pub(super) fn argument_locals(&self) -> &BoundLocals<'b, 'p, 'e> {
        &self.argument_locals
    }

    pub(super) fn drops(&self) -> TemporaryDrops {
        self.drops
    }

    pub(super) fn walked_locals(&self) -> &BoundLocals<'b, 'p, 'e> {
        self.outliving_locals
            .as_ref()
            .unwrap_or(&self.argument_locals)
    }

    pub(super) fn kept_by(
        &self,
        parameter: &TypedBinder,
        emitted: &EmittedParameters,
    ) -> ResultSource<'e> {
        let copied_through = emitted.references_copied_through(self.argument, parameter);
        ResultSource::kept_by_closure(&parameter.ty, self.argument, copied_through)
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
                labeled: &self.argument.value,
                reached,
                kind: KeptValue::FunctionLocal,
            }
        } else {
            LentValue::of(reached, KeptValue::Temporary)
        }
    }
}
