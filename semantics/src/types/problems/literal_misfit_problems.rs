use crate::core::{BindingArena, BindingId, PrimitiveType};
use crate::diagnostic::{Diagnostic, Label};
use crate::types::display::TypeDisplay;
use crate::types::function_uses::{BroughtType, PassingPath, PassingStep, TypeCarrier};
use crate::types::ty::Type;

pub struct LiteralMisfitProblems<'p> {
    bindings: &'p BindingArena,
    display: TypeDisplay<'p>,
}

impl<'p> LiteralMisfitProblems<'p> {
    pub(in crate::types) fn new(bindings: &'p BindingArena, display: TypeDisplay<'p>) -> Self {
        Self { bindings, display }
    }

    pub(in crate::types) fn mark(&self, misfit: PrimitiveType, brought: &BroughtType) -> Label {
        Label::new(brought.carried().place, self.brought_type(misfit, brought))
    }

    pub(in crate::types) fn with_path(
        &self,
        problem: Diagnostic,
        path: &PassingPath,
    ) -> Diagnostic {
        (path.steps().into_iter()).fold(problem, |problem, step| problem.with_note(self.step(step)))
    }

    fn brought_type(&self, misfit: PrimitiveType, brought: &BroughtType) -> String {
        let types = self.types(misfit, brought);
        let function = self.name(brought.function());
        match brought.carried().carrier {
            TypeCarrier::CallResult => format!("this call of `{function}` gives {types}"),
            TypeCarrier::ValueParameter => format!("this use of `{function}` takes {types}"),
            TypeCarrier::ValueResult => format!("this use of `{function}` gives {types}"),
            TypeCarrier::Argument => format!("this argument is {types}"),
        }
    }

    fn types(&self, misfit: PrimitiveType, brought: &BroughtType) -> String {
        let carried = &brought.carried().whole;
        let whole = self.display.show(carried);
        let misfit = misfit.names().shown();
        match brought.ty() {
            generic @ Type::Generic(_) if generic == carried => {
                format!("`{whole}`, which can be `{misfit}`")
            }
            generic @ Type::Generic(_) => {
                let parameter = self.display.show(generic);
                format!("`{whole}`, where `{parameter}` can be `{misfit}`")
            }
            _ => format!("`{whole}`"),
        }
    }

    fn step(&self, step: &PassingStep) -> String {
        let (caller, callee) = (self.name(step.caller), self.name(step.callee));
        match step.local {
            Some(local) => format!("`{caller}` passes `{}` to `{callee}`", self.name(local)),
            None => format!("`{caller}` calls `{callee}`"),
        }
    }

    fn name(&self, binding: BindingId) -> &str {
        self.bindings.get(binding).name()
    }
}
