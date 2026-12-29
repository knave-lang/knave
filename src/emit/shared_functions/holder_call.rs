use crate::core::{ParsedTemplate, TextOrigin, TupleTemplate, VectorTemplate};
use crate::emit::called_templates::CalledTemplates;
use crate::emit::constructed_types::ConstructedTypes;
use crate::emit::constructor_template::ConstructorTemplate;
use crate::emit::plan::EmitPlan;
use crate::types::{PassedCall, Type, TypedExpr, TypedProgram};

pub(super) struct HolderCall<'a> {
    templates: CalledTemplates<'a>,
    constructed: ConstructedTypes<'a>,
}

impl<'a> HolderCall<'a> {
    pub(super) fn new(program: &'a TypedProgram, plan: &'a EmitPlan<'a>) -> Self {
        Self {
            templates: CalledTemplates::new(program, plan),
            constructed: ConstructedTypes::new(program),
        }
    }

    pub(super) fn is_empty(&self, holder: &TypedExpr) -> bool {
        (self.templates.of(holder)).is_some_and(|template| template.origin == TextOrigin::Embedded)
    }

    pub(super) fn parts<'e>(
        &self,
        call: PassedCall<'e>,
        holder: &Type,
    ) -> Option<Vec<(usize, &'e TypedExpr)>> {
        let template = self.templates.of(call.callee)?;
        let parsed = ParsedTemplate::parse(&template.template).ok()?;
        let operation = parsed.operation();
        let expression = operation.expression().ok()?;
        let arguments = call.arguments.iter().map(|argument| &argument.value);
        if VectorTemplate::lists_only_arguments(expression) {
            return Some(arguments.map(|item| (0, item)).collect());
        }
        let constructor = ConstructorTemplate::of(&template.template)
            .filter(|_| TupleTemplate::places_only_arguments(expression))?;
        (arguments.enumerate())
            .map(|(position, item)| {
                (self.constructed)
                    .holds_argument(holder, &constructor, (position, &item.ty))
                    .then_some((position, item))
            })
            .collect()
    }
}
