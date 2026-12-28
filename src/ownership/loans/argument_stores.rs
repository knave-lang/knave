use super::item_sources::ItemSources;
use super::stored_part::StoredPart;
use super::template_stores::{MethodArgument, TemplateStores};
use super::value_write::WriteExtent;
use crate::core::{BindingId, RustTemplate};
use crate::types::{
    ArgumentChange, DefinitionTable, GenericId, ParameterRole, PassedCall, Pipelines, Type,
    TypedAssignment, TypedDefinition, TypedExpr, TypedLambda, TypedProgram, WholeWrite,
};

#[derive(Clone, Copy)]
pub struct ArgumentStore {
    pub target: BindingId,
    pub value: usize,
    pub part: StoredPart,
    pub extent: WriteExtent,
}

pub struct ArgumentStores<'p> {
    program: &'p TypedProgram,
    definitions: &'p DefinitionTable<'p>,
    templates: &'p TemplateStores,
}

struct StoredPosition {
    target: usize,
    value: usize,
}

struct StoredValue {
    position: StoredPosition,
    part: StoredPart,
}

impl<'p> ArgumentStores<'p> {
    pub fn new(
        program: &'p TypedProgram,
        definitions: &'p DefinitionTable<'p>,
        templates: &'p TemplateStores,
    ) -> Self {
        Self {
            program,
            definitions,
            templates,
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
            part: StoredPart::Whole,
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
        (self.stored_values(call).into_iter())
            .filter_map(|StoredValue { position, part }| {
                Some(ArgumentStore {
                    target: ArgumentChange::of(call.arguments.get(position.target)?)?.root()?,
                    value: position.value,
                    part,
                    extent: WriteExtent::Part,
                })
            })
            .collect()
    }

    fn stored_values(&self, call: PassedCall<'_>) -> Vec<StoredValue> {
        if let Some(template) = self.definitions.called_template(call.callee) {
            return self.templated(call, template);
        }
        match self.definitions.called_definition(call.callee) {
            Some(definition) => (self.written(definition).into_iter())
                .map(|position| StoredValue {
                    position,
                    part: StoredPart::Whole,
                })
                .collect(),
            None => Vec::new(),
        }
    }

    fn templated(&self, call: PassedCall<'_>, template: &RustTemplate) -> Vec<StoredValue> {
        let Type::Function(_, parameters, result) = &call.callee.ty else {
            return Vec::new();
        };
        if **result != Type::unit() {
            return Vec::new();
        }
        (self.templates.of(template).into_iter())
            .filter_map(|MethodArgument { receiver, argument }| {
                let item = self.vector_item(parameters.get(receiver)?)?;
                let value = &call.arguments.get(argument)?.value;
                Some(StoredValue {
                    position: StoredPosition {
                        target: receiver,
                        value: argument,
                    },
                    part: self.part_stored_as(item, parameters.get(argument)?, value)?,
                })
            })
            .collect()
    }

    fn vector_item<'t>(&self, target: &'t Type) -> Option<&'t Type> {
        let Type::Mut(_, changed) = target else {
            return None;
        };
        let Type::Named(vector, arguments) = &**changed else {
            return None;
        };
        let types = self.program.declarations.types();
        (arguments.first())
            .filter(|_| types.rust_types().is_vector(*vector))
            .filter(|item| self.program.type_holds_borrow(item))
    }

    fn part_stored_as(
        &self,
        item: &Type,
        parameter: &Type,
        value: &TypedExpr,
    ) -> Option<StoredPart> {
        let item = item.without_written_lifetimes();
        let parameter = parameter.without_written_lifetimes();
        if parameter == item {
            return Some(StoredPart::Whole);
        }
        if !Self::holds_by_value(&parameter, &item) {
            return None;
        }
        let pipelines = Pipelines::new(self.program.declarations.types().rust_types());
        if pipelines.is_pipeline(&parameter) {
            ItemSources::new(self.program, self.definitions)
                .layers_around_the_items_of(value)
                .map(StoredPart::ItemsWithin)
        } else {
            Some(StoredPart::Whole)
        }
    }

    fn holds_by_value(whole: &Type, item: &Type) -> bool {
        let Type::Named(_, arguments) = whole else {
            return false;
        };
        (arguments.iter()).any(|part| part == item || Self::holds_by_value(part, item))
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
