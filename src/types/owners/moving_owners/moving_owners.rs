use std::rc::Rc;

use super::binder_types::BinderTypes;
use super::group_path::GroupPath;
use super::moved_bindings::MovedBindings;
use super::moving_owner::{MovingOwner, PassingCaller};
use super::owner_parameters::OwnerParameters;
use super::owner_pass::{CallerStep, OwnerPass};
use super::owner_passes::OwnerPasses;
use crate::core::BindingId;
use crate::types::copy::CopyRules;
use crate::types::pinning::InstantiationReport;
use crate::types::program_definitions::ProgramDefinitions;
use crate::types::ty::{GenericId, Type};
use crate::types::typed::{TypedDefinition, TypedProgram};

pub struct MovingOwners<'r> {
    report: &'r InstantiationReport,
    program: &'r TypedProgram,
    copy: CopyRules<'r>,
}

impl<'r> MovingOwners<'r> {
    pub fn new(report: &'r InstantiationReport, program: &'r TypedProgram) -> Self {
        Self {
            report,
            program,
            copy: CopyRules::new(&program.declarations, &program.generics),
        }
    }

    pub fn include(&self, owner: GenericId) -> bool {
        self.reads_a_field(owner)
            && (self.passes(owner).iter()).any(|pass| !self.copies(&pass.passed))
    }

    pub fn are_held_by(&self, function: &TypedDefinition, moved: &[BindingId]) -> bool {
        let types = BinderTypes::in_function(function);
        let bindings = MovedBindings::in_function(function);
        (moved.iter())
            .flat_map(|moved| bindings.behind_aliases(*moved))
            .filter_map(|moved| types.of(moved))
            .any(|held| self.are_held_in(held, function))
    }

    fn are_held_in(&self, held: &Type, function: &TypedDefinition) -> bool {
        let is_function = matches!(held, Type::Function(..));
        !is_function
            && (function.scheme.params.iter()).any(|param| {
                held.holds_outside_references(&Type::Generic(param.id)) && self.include(param.id)
            })
    }

    pub fn cause(&self, function: &TypedDefinition, moved: &[BindingId]) -> Option<MovingOwner> {
        let bindings = MovedBindings::in_function(function);
        let causes: Option<Vec<MovingOwner>> = (moved.iter())
            .flat_map(|moved| bindings.behind_closures(*moved))
            .map(|moved| self.cause_of(function, moved))
            .collect();
        causes?.into_iter().next()
    }

    fn cause_of(&self, function: &TypedDefinition, moved: BindingId) -> Option<MovingOwner> {
        let copies = self.program.ownership.field_copies.placed();
        let reader = (self.definitions()).find(copies.reader_or_itself(function.binding))?;
        let (parameter, owner) =
            OwnerParameters::of(self.program, reader).owner_written_as(moved)?;
        let pass = self.moving_beside_a_copied(owner)?;
        Some(MovingOwner {
            parameter,
            function: self.name(reader.binding),
            moving_struct: self.name(pass.passed_struct()?),
            open_parameters: self.open_parameters(&pass.passed),
            passed_at: pass.span,
            passed_by: pass.kind,
            callers: self.callers(&pass, reader.binding, owner),
        })
    }

    fn moving_beside_a_copied(&self, owner: GenericId) -> Option<OwnerPass> {
        if !self.include(owner) {
            return None;
        }
        let (copied, moving): (Vec<OwnerPass>, Vec<OwnerPass>) =
            (self.passes(owner).into_iter()).partition(|pass| self.copies(&pass.passed));
        (moving.into_iter())
            .min_by_key(OwnerPass::source_order)
            .filter(|_| !copied.is_empty())
    }

    fn reads_a_field(&self, owner: GenericId) -> bool {
        let traits = self.program.declarations.traits().rust_paths();
        let fields = traits.field_traits().bindings();
        (self.program.generics.get(&owner)).is_some_and(|param| {
            param
                .bounds
                .iter()
                .any(|bound| fields.is_field_bound(bound))
        })
    }

    fn passes(&self, owner: GenericId) -> Vec<OwnerPass> {
        OwnerPasses::of(self.report, self.program, owner)
    }

    fn copies(&self, passed: &Type) -> bool {
        let is_open_struct = matches!(passed, Type::Named(_, arguments) if !arguments.is_empty());
        !is_open_struct && self.copy.is_copy(passed)
    }

    fn callers(&self, pass: &OwnerPass, reader: BindingId, owner: GenericId) -> Vec<PassingCaller> {
        let mut entered = pass.callee;
        let mut steps = Vec::new();
        for step in &pass.steps {
            steps.extend(self.steps_in_group(step.generic, [entered, step.caller]));
            steps.push(step.clone());
            entered = step.callee;
        }
        steps.extend(self.steps_in_group(owner, [entered, reader]));
        steps.iter().map(|step| self.caller(step)).collect()
    }

    fn steps_in_group(
        &self,
        owner: GenericId,
        [entered, reached]: [BindingId; 2],
    ) -> Vec<CallerStep> {
        GroupPath::through(self.program, owner).steps(entered, reached)
    }

    fn open_parameters(&self, passed: &Type) -> Vec<Rc<str>> {
        let structs = self.program.declarations.types().structs();
        match structs.behind(passed) {
            Some(generic) if self.copy.is_copy(passed) => {
                let params = &generic.definition.params;
                params.iter().map(|param| Rc::clone(&param.name)).collect()
            }
            _ => Vec::new(),
        }
    }

    fn caller(&self, step: &CallerStep) -> PassingCaller {
        PassingCaller {
            caller: self.name(step.caller),
            parameter: self.parameter_of(step.caller, step.generic),
            callee: self.name(step.callee),
        }
    }

    fn parameter_of(&self, function: BindingId, owner: GenericId) -> Option<Rc<str>> {
        let lambda = self.definitions().find(function)?.value.lambda_value()?;
        OwnerParameters::only_parameter_of(self.program, lambda, owner)
    }

    fn definitions(&self) -> ProgramDefinitions<'r> {
        ProgramDefinitions::new(self.program)
    }

    fn name(&self, binding: BindingId) -> Rc<str> {
        self.program.bindings.get(binding).shared_name()
    }
}
