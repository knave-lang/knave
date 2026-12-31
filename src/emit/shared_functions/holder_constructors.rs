use crate::core::TextOrigin;
use crate::emit::called_templates::CalledTemplates;
use crate::emit::constructed_types::ConstructedTypes;
use crate::emit::constructor_template::ConstructorTemplate;
use crate::emit::plan::EmitPlan;
use crate::emit::written_values::HolderTemplate;
use crate::types::{AccessStep, PassedCall, Type, TypedExpr, TypedProgram};

pub(super) struct HolderConstructors<'a> {
    templates: CalledTemplates<'a>,
    constructed: ConstructedTypes<'a>,
}

impl<'a> HolderConstructors<'a> {
    pub(super) fn new(program: &'a TypedProgram, plan: &'a EmitPlan<'a>) -> Self {
        Self {
            templates: CalledTemplates::new(program, plan),
            constructed: ConstructedTypes::new(program),
        }
    }

    pub(super) fn is_prelude_template(&self, value: &TypedExpr) -> bool {
        (self.templates.of(value))
            .is_some_and(|template| template.source.origin == TextOrigin::Embedded)
    }

    pub(super) fn parts<'e>(
        &self,
        call: PassedCall<'e>,
        holder: &Type,
    ) -> Option<Vec<(usize, &'e TypedExpr)>> {
        let template = self.templates.of(call.callee)?;
        match HolderTemplate::of(&template.template)? {
            HolderTemplate::Vector => Self::elements(call),
            HolderTemplate::Tuple(constructor) => self.sides(call, holder, &constructor),
        }
    }

    fn elements(call: PassedCall<'_>) -> Option<Vec<(usize, &TypedExpr)>> {
        let element = AccessStep::Index(()).type_part()?;
        let items = call.arguments.iter().map(|argument| &argument.value);
        Some(items.map(|item| (element, item)).collect())
    }

    fn sides<'e>(
        &self,
        call: PassedCall<'e>,
        holder: &Type,
        constructor: &ConstructorTemplate,
    ) -> Option<Vec<(usize, &'e TypedExpr)>> {
        let items = call.arguments.iter().map(|argument| &argument.value);
        (items.enumerate())
            .map(|(position, item)| {
                (self.constructed)
                    .holds_argument(holder, constructor, (position, &item.ty))
                    .then_some((position, item))
            })
            .collect()
    }
}
