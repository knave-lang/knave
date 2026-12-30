use super::function_locals::FunctionLocals;
use super::function_type_ties::FunctionTypeTies;
use super::kept_part::KeptPart;
use super::method_ties::MethodTies;
use super::reached_variables::ReachedVariables;
use crate::types::{Type, TypedDefinition, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram};

pub struct EmittedTies<'p> {
    program: &'p TypedProgram,
    locals: &'p FunctionLocals,
}

impl<'p> EmittedTies<'p> {
    pub fn new(program: &'p TypedProgram, locals: &'p FunctionLocals) -> Self {
        Self { program, locals }
    }

    pub fn kept<'e>(
        &self,
        definition: Option<&TypedDefinition>,
        callee: &'e TypedExpr,
        position: usize,
    ) -> Option<KeptPart<'e>> {
        match definition {
            Some(definition) => self.kept_by_a_name(definition, callee, position),
            None => self.kept_by_a_value(callee, position),
        }
    }

    fn kept_by_a_name<'e>(
        &self,
        definition: &TypedDefinition,
        callee: &'e TypedExpr,
        position: usize,
    ) -> Option<KeptPart<'e>> {
        let declared = &definition.scheme.body;
        if self.is_a_method(definition) {
            return (MethodTies::new(self.program, definition.binding, declared).tie(position))
                .then_some(KeptPart::Whole)
                .or_else(|| Self::kept_by_a_variable(declared, callee, position));
        }
        match &definition.value.kind {
            TypedExprKind::Fn(_) => Self::kept_by_a_variable(declared, callee, position),
            TypedExprKind::Leaf(TypedLeaf::Rust(_)) => None,
            _ => self.kept_by_a_value(callee, position),
        }
    }

    fn is_a_method(&self, definition: &TypedDefinition) -> bool {
        let methods = self.program.declarations.traits().methods();
        methods.get(&definition.binding).is_some()
    }

    fn kept_by_a_variable<'e>(
        declared: &Type,
        callee: &'e TypedExpr,
        position: usize,
    ) -> Option<KeptPart<'e>> {
        ReachedVariables::by_the_result_of(declared)
            .include_some_of(position)
            .then_some(KeptPart::NamedBy(callee))
    }

    fn kept_by_a_value<'e>(&self, callee: &TypedExpr, position: usize) -> Option<KeptPart<'e>> {
        (self.value_ties(callee, position)).then_some(KeptPart::Whole)
    }

    fn value_ties(&self, callee: &TypedExpr, position: usize) -> bool {
        (self.locals.closure_returns(callee, position)).unwrap_or_else(|| {
            !matches!(callee.kind, TypedExprKind::Leaf(TypedLeaf::Rust(_)))
                && FunctionTypeTies::new(self.program, &callee.ty).tie(position)
        })
    }
}
