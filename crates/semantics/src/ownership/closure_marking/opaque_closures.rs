use crate::core::{BindingId, TakenArgument};
use crate::types::{
    Borrow, OpaqueTypes, PassedCall, Pipelines, ReturnedFrom, ReturnedValues, Type, TypedExpr,
    TypedExprKind, TypedLambda, TypedProgram,
};

pub struct OpaqueClosure<'p> {
    pub closure: &'p TypedLambda,
    pub taken: TakenArgument,
}

pub struct OpaqueClosures<'p> {
    program: &'p TypedProgram,
    opaque: OpaqueTypes<'p>,
    pipelines: Pipelines<'p>,
}

impl<'p> OpaqueClosures<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        let rust_types = program.declarations.types().rust_types();
        Self {
            program,
            opaque: OpaqueTypes::new(rust_types),
            pipelines: Pipelines::new(rust_types),
        }
    }

    pub fn returned_by(&self, function: &'p TypedLambda) -> Vec<OpaqueClosure<'p>> {
        let returns_opaque =
            (function.body.tail()).is_some_and(|result| self.opaque.occur_in(&result.ty));
        if !returns_opaque {
            return Vec::new();
        }
        ReturnedValues::new(self.program)
            .through_locals_and_parts(ReturnedFrom::Body(&function.body), |value| {
                self.optional_part(value)
            })
            .into_iter()
            .flat_map(|value| self.taken_by_call(value))
            .collect()
    }

    fn optional_part(&self, value: &'p TypedExpr) -> Vec<&'p TypedExpr> {
        match (&value.kind, &value.ty) {
            (TypedExprKind::Variant(_, payload, _), Type::Named(owner, _))
                if self.is_option(*owner) =>
            {
                payload.iter().collect()
            }
            _ => Vec::new(),
        }
    }

    fn is_option(&self, owner: BindingId) -> bool {
        let enums = self.program.declarations.types().enums();
        (enums.get(owner)).is_some_and(|definition| definition.is_option_shaped())
    }

    fn taken_by_call(&self, value: &'p TypedExpr) -> Vec<OpaqueClosure<'p>> {
        let holds_unmarked =
            self.opaque.is_opaque(&value.ty) && !self.pipelines.is_pipeline(&value.ty);
        match PassedCall::of(value) {
            Some(call) if holds_unmarked => self.taken_from(call),
            _ => Vec::new(),
        }
    }

    fn taken_from(&self, call: PassedCall<'p>) -> Vec<OpaqueClosure<'p>> {
        (call.arguments.iter().enumerate())
            .filter(|(_, argument)| argument.borrow == Borrow::None)
            .filter_map(|(position, argument)| match &argument.value.kind {
                TypedExprKind::Fn(closure) => Some(OpaqueClosure {
                    closure,
                    taken: self.taken_at(call.callee, position)?,
                }),
                _ => None,
            })
            .collect()
    }

    fn taken_at(&self, template: &TypedExpr, position: usize) -> Option<TakenArgument> {
        let templates = &self.program.templates.borrows;
        templates.read_template(template, None, |parsed, _| {
            TakenArgument::of(parsed, position)
        })
    }
}
