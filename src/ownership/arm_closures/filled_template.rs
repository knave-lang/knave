use knave_expand::mangle::NameMangler;

use crate::core::{BindingArena, ParsedTemplate, PlaceholderOrder, TemplateCode};
use crate::types::{SoughtLocals, TypedExpr};

#[derive(Clone, Copy)]
pub enum Emission {
    Certain,
    Possible,
}

pub struct FilledTemplate<'t, 'e> {
    bindings: &'t BindingArena,
    template: &'t ParsedTemplate,
    arguments: &'t [&'e TypedExpr],
}

impl<'t, 'e> FilledTemplate<'t, 'e> {
    pub fn new(
        bindings: &'t BindingArena,
        template: &'t ParsedTemplate,
        arguments: &'t [&'e TypedExpr],
    ) -> Self {
        Self {
            bindings,
            template,
            arguments,
        }
    }

    pub fn emitted_arguments(&self, emission: Emission) -> Vec<&'e TypedExpr> {
        (self.arguments.iter().enumerate())
            .filter(|(position, _)| self.emits(*position, emission))
            .map(|(_, argument)| *argument)
            .collect()
    }

    fn emits(&self, argument: usize, emission: Emission) -> bool {
        match emission {
            Emission::Certain => self.surely_emits(argument),
            Emission::Possible => self.may_emit(argument),
        }
    }

    fn surely_emits(&self, argument: usize) -> bool {
        let code = TemplateCode::of(self.template);
        code.evaluates(argument) && !self.may_rebind_a_local_of(self.arguments[argument], &code)
    }

    fn may_emit(&self, argument: usize) -> bool {
        let order = PlaceholderOrder::of(self.template);
        order.holds(argument) || order.repeats_or_reorders_arguments()
    }

    fn may_rebind_a_local_of(&self, argument: &TypedExpr, code: &TemplateCode) -> bool {
        SoughtLocals::new(|local| code.names(&NameMangler::local(self.bindings.get(local).name())))
            .appear_in(argument)
    }
}
