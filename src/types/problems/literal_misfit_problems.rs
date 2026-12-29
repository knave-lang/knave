use crate::core::{BindingArena, BindingId, PrimitiveType};
use crate::diagnostic::{Diagnostic, Label};
use crate::types::display::TypeDisplay;
use crate::types::function_uses::{PassingPath, PassingStep, TypeCarrier, TypeOrigin};
use crate::types::ty::Type;

pub struct LiteralMisfitProblems<'p> {
    bindings: &'p BindingArena,
    display: TypeDisplay<'p>,
}

impl<'p> LiteralMisfitProblems<'p> {
    pub(in crate::types) fn new(bindings: &'p BindingArena, display: TypeDisplay<'p>) -> Self {
        Self { bindings, display }
    }

    pub(in crate::types) fn mark(&self, misfit: PrimitiveType, origin: &TypeOrigin) -> Label {
        Label::new(origin.carried.place, self.brought_type(misfit, origin))
    }

    pub(in crate::types) fn with_path(
        &self,
        problem: Diagnostic,
        path: &PassingPath,
    ) -> Diagnostic {
        (path.steps().into_iter()).fold(problem, |problem, step| problem.with_note(self.step(step)))
    }

    fn brought_type(&self, misfit: PrimitiveType, origin: &TypeOrigin) -> String {
        let types = self.types(misfit, origin);
        let function = self.name(origin.function);
        match origin.carried.carrier {
            TypeCarrier::CallResult => format!("this call of `{function}` gives {types}"),
            TypeCarrier::ValueParameter => format!("this use of `{function}` takes {types}"),
            TypeCarrier::ValueResult => format!("this use of `{function}` gives {types}"),
            TypeCarrier::Argument | TypeCarrier::Default => format!("this argument is {types}"),
        }
    }

    fn types(&self, misfit: PrimitiveType, origin: &TypeOrigin) -> String {
        let whole = self.display.show(&origin.carried.whole);
        let misfit = misfit.names().shown();
        match &origin.ty {
            brought @ Type::Generic(_) if *brought == origin.carried.whole => {
                format!("`{whole}`, which can be `{misfit}`")
            }
            brought @ Type::Generic(_) => {
                let parameter = self.display.show(brought);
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
