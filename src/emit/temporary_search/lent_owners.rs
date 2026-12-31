use crate::emit::plan::EmitPlan;
use crate::emit::template_call_layouts::TemplateCallLayouts;
use crate::ownership::MatchedOwners;
use crate::types::{PassedCall, TypedExpr, TypedProgram};

pub enum LentOwners<'p> {
    Every,
    Plain(PlainOwners<'p>),
}

pub struct PlainOwners<'p> {
    plan: &'p EmitPlan<'p>,
    owners: MatchedOwners<'p>,
}

impl<'p> LentOwners<'p> {
    pub fn plain(program: &'p TypedProgram, plan: &'p EmitPlan<'p>) -> Self {
        Self::Plain(PlainOwners {
            plan,
            owners: MatchedOwners::new(program, plan.definition_table()),
        })
    }

    pub fn admit_borrows(&self) -> bool {
        matches!(self, Self::Every)
    }

    pub fn admit(&self, path: &[&TypedExpr]) -> bool {
        match self {
            Self::Every => true,
            Self::Plain(owners) => owners.admit(path),
        }
    }
}

impl<'p> PlainOwners<'p> {
    fn admit(&self, path: &[&TypedExpr]) -> bool {
        (self.owners).include(path[path.len() - 1])
            && !path.windows(2).any(|step| self.defers(step[0], step[1]))
    }

    fn defers(&self, parent: &TypedExpr, child: &TypedExpr) -> bool {
        let Some(PassedCall { arguments, .. }) = PassedCall::of(parent) else {
            return false;
        };
        (arguments.iter())
            .position(|argument| std::ptr::eq(&argument.value, child))
            .is_some_and(|argument| {
                TemplateCallLayouts::new(self.plan)
                    .layout_of(parent)
                    .defers_argument(argument)
            })
    }
}
