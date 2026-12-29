use std::borrow::Cow;

use super::argument_roles::ArgumentRoles;
use super::deferred_argument::DeferredArgument;
use super::lent_temporaries::LentTemporaries;
use super::lifted_temporary::LiftedTemporary;
use super::plan::EmitPlan;
use super::template_call_layouts::TemplateCallLayouts;
use crate::core::{OwnableUses, ParsedTemplate, RustTemplate, SeparatedUses, TemplateOwners};
use crate::types::{TypedArgument, TypedExpr, TypedProgram};

pub struct OwnedCall {
    template: RustTemplate,
    arguments: Vec<TypedArgument>,
}

impl OwnedCall {
    pub fn parts(&self) -> (&RustTemplate, &[TypedArgument]) {
        (&self.template, &self.arguments)
    }
}

struct OwnedArgument<'e> {
    argument: Cow<'e, TypedArgument>,
    owners: Vec<String>,
}

impl<'e> OwnedArgument<'e> {
    fn written(argument: &'e TypedArgument) -> Self {
        Self {
            argument: Cow::Borrowed(argument),
            owners: Vec::new(),
        }
    }

    fn has_owners(&self) -> bool {
        !self.owners.is_empty()
    }
}

pub struct DeferredOwners<'p, 'n> {
    program: &'p TypedProgram,
    plan: &'p EmitPlan<'p>,
    names: &'n mut dyn FnMut(&str) -> String,
}

impl<'p, 'n> DeferredOwners<'p, 'n> {
    pub fn new(
        program: &'p TypedProgram,
        plan: &'p EmitPlan<'p>,
        names: &'n mut dyn FnMut(&str) -> String,
    ) -> Self {
        Self {
            program,
            plan,
            names,
        }
    }

    pub fn declare(
        mut self,
        callee: &TypedExpr,
        (template, arguments): (&RustTemplate, &[TypedArgument]),
    ) -> Option<OwnedCall> {
        let layout = TemplateCallLayouts::new(self.plan).of_callee(callee);
        if layout.runs_each_argument_once() || self.binds_arguments((template, arguments)) {
            return None;
        }
        let parsed = ParsedTemplate::parse(&template.template)
            .expect("the expansion stage checked the template");
        let ownable = OwnableUses::of(&parsed);
        let owned: Vec<Vec<OwnedArgument>> = arguments
            .iter()
            .enumerate()
            .map(|(position, argument)| {
                if layout.defers_argument(position) {
                    self.owned_uses(&parsed, argument, ownable.of_argument(position))
                } else {
                    vec![OwnedArgument::written(argument)]
                }
            })
            .collect();
        owned
            .iter()
            .flatten()
            .any(OwnedArgument::has_owners)
            .then(|| Self::owned_call(template, &parsed, owned))
    }

    fn binds_arguments(&self, (template, arguments): (&RustTemplate, &[TypedArgument])) -> bool {
        let chosen = self.plan.templates().template(&template.template);
        let roles = ArgumentRoles::of(&chosen, arguments);
        chosen.binds_arguments(&roles.places())
    }

    fn owned_uses<'e>(
        &mut self,
        template: &ParsedTemplate,
        argument: &'e TypedArgument,
        ownable: impl Iterator<Item = bool>,
    ) -> Vec<OwnedArgument<'e>> {
        let ownable: Vec<bool> = ownable.collect();
        let deferred = DeferredArgument::new(argument, ownable.len());
        let uses: Vec<OwnedArgument> = ownable
            .into_iter()
            .map(|ownable| {
                if ownable {
                    self.with_owners(template, &deferred)
                } else {
                    OwnedArgument::written(argument)
                }
            })
            .collect();
        if uses.iter().any(OwnedArgument::has_owners) {
            uses
        } else {
            vec![OwnedArgument::written(argument)]
        }
    }

    fn with_owners<'e>(
        &mut self,
        template: &ParsedTemplate,
        deferred: &DeferredArgument<'e>,
    ) -> OwnedArgument<'e> {
        let (program, plan) = (self.program, self.plan);
        let mut names = |base: &str| self.name_absent_from(template, base);
        let lifted = LentTemporaries::new(program, plan, &mut names).lift(deferred);
        let (temporaries, deferred) = lifted.into_parts();
        OwnedArgument {
            argument: deferred.into_argument(),
            owners: temporaries
                .into_iter()
                .map(LiftedTemporary::into_declared_name)
                .collect(),
        }
    }

    fn name_absent_from(&mut self, template: &ParsedTemplate, base: &str) -> String {
        loop {
            let name = (self.names)(base);
            if !template.text().contains(&name) {
                return name;
            }
        }
    }

    fn owned_call(
        template: &RustTemplate,
        parsed: &ParsedTemplate,
        owned: Vec<Vec<OwnedArgument<'_>>>,
    ) -> OwnedCall {
        let uses: Vec<usize> = owned.iter().map(Vec::len).collect();
        let separated = SeparatedUses::new(parsed.pieces(), &uses);
        let (arguments, owners): (Vec<_>, Vec<_>) = Self::later_uses_last(owned)
            .map(|owned| (owned.argument.into_owned(), owned.owners))
            .unzip();
        let template = RustTemplate {
            template: TemplateOwners::new(separated.pieces())
                .declare(&owners)
                .into(),
            ..template.clone()
        };
        OwnedCall {
            template,
            arguments,
        }
    }

    fn later_uses_last(
        owned: Vec<Vec<OwnedArgument<'_>>>,
    ) -> impl Iterator<Item = OwnedArgument<'_>> {
        let mut first_uses = Vec::new();
        let mut later_uses = Vec::new();
        for mut uses in owned {
            later_uses.extend(uses.drain(1..));
            first_uses.append(&mut uses);
        }
        first_uses.into_iter().chain(later_uses)
    }
}
