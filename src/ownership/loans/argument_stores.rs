use super::value_write::WriteExtent;
use crate::core::BindingId;
use crate::ownership::regions::{StoredArguments, StoredPosition};
use crate::types::{
    ArgumentChange, DefinitionTable, GenericId, ParameterRole, PassedCall, Type, TypedAssignment,
    TypedDefinition, TypedExpr, TypedLambda, TypedProgram, WholeWrite,
};

#[derive(Clone, Copy)]
pub struct ArgumentStore {
    pub target: BindingId,
    pub value: usize,
    pub extent: WriteExtent,
}

pub struct ArgumentStores<'p> {
    program: &'p TypedProgram,
    definitions: &'p DefinitionTable<'p>,
}

impl<'p> ArgumentStores<'p> {
    pub fn new(program: &'p TypedProgram, definitions: &'p DefinitionTable<'p>) -> Self {
        Self {
            program,
            definitions,
        }
    }

    pub fn of_assignment(assignment: &TypedAssignment) -> Option<ArgumentStore> {
        let place = assignment.place();
        let value = (assignment.arguments.iter())
            .position(|argument| std::ptr::eq(argument, assignment.value()))?;
        let replaced = WholeWrite::of(assignment)
            .and_then(|write| write.local())
            .filter(|_| !matches!(place.value.ty, Type::Mut(..)));
        Some(ArgumentStore {
            target: place.value.place_root()?,
            value,
            extent: replaced.map_or(WriteExtent::Part, |_| WriteExtent::Replaced {
                target: place.value.span,
            }),
        })
    }

    pub fn of_call(&self, call: PassedCall<'_>) -> Vec<ArgumentStore> {
        let changes =
            (call.arguments.iter()).any(|argument| ArgumentChange::of(argument).is_some());
        if !changes {
            return Vec::new();
        }
        (self.positions(call.callee).into_iter())
            .filter_map(|StoredPosition { target, value }| {
                Some(ArgumentStore {
                    target: ArgumentChange::of(call.arguments.get(target)?)?.root()?,
                    value,
                    extent: WriteExtent::Part,
                })
            })
            .collect()
    }

    fn positions(&self, callee: &TypedExpr) -> Vec<StoredPosition> {
        if self.definitions.called_template(callee).is_some() {
            return StoredArguments::of(&callee.ty)
                .positions(self.program)
                .collect();
        }
        match self.definitions.called_definition(callee) {
            Some(definition) => self.written(definition),
            None => Vec::new(),
        }
    }

    fn written(&self, definition: &TypedDefinition) -> Vec<StoredPosition> {
        let mut positions = Self::declared(&definition.scheme.body);
        if let Some((_, lambda)) = definition.with_lambda() {
            positions.extend(self.recorded(lambda));
        }
        positions
    }

    fn declared(function: &Type) -> Vec<StoredPosition> {
        let parameters = function.parameters().unwrap_or_default();
        Self::pairs(
            |target| matches!(&parameters[target], Type::Mut(..)),
            |target, value| {
                Self::generic(&parameters[value])
                    .is_some_and(|stored| parameters[target].mentions(stored))
            },
            parameters.len(),
        )
    }

    fn generic(parameter: &Type) -> Option<GenericId> {
        match parameter {
            Type::Generic(generic) => Some(*generic),
            _ => None,
        }
    }

    fn recorded(&self, lambda: &TypedLambda) -> Vec<StoredPosition> {
        let regions = &self.program.ownership.regions;
        let stored = regions.of(ParameterRole::StoredValue, lambda);
        if stored.is_empty() {
            return Vec::new();
        }
        let targets = regions.crossed_references_by_target(lambda);
        let binding = |position: usize| lambda.params[position].binding;
        Self::pairs(
            |target| targets.contains_key(&binding(target)),
            |_, value| {
                let value = binding(value);
                stored.contains(&value) && !targets.contains_key(&value)
            },
            lambda.params.len(),
        )
    }

    fn pairs(
        is_target: impl Fn(usize) -> bool,
        is_stored: impl Fn(usize, usize) -> bool,
        parameters: usize,
    ) -> Vec<StoredPosition> {
        (0..parameters)
            .filter(|target| is_target(*target))
            .flat_map(|target| (0..parameters).map(move |value| StoredPosition { target, value }))
            .filter(|pair| is_stored(pair.target, pair.value))
            .collect()
    }
}
