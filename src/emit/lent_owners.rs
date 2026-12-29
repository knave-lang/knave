use std::cell::OnceCell;

use super::plan::EmitPlan;
use super::runtime_values::RuntimeValues;
use super::statement_drops::StatementDrops;
use super::template_call_layouts::TemplateCallLayouts;
use crate::types::{PassedCall, TypedExpr, TypedProgram};

pub enum LentOwners<'p> {
    Every,
    Plain(PlainOwners<'p>),
}

pub struct PlainOwners<'p> {
    program: &'p TypedProgram,
    plan: &'p EmitPlan<'p>,
    values: OnceCell<RuntimeValues<'p>>,
    drops: OnceCell<StatementDrops<'p>>,
}

impl<'p> LentOwners<'p> {
    pub fn plain(program: &'p TypedProgram, plan: &'p EmitPlan<'p>) -> Self {
        Self::Plain(PlainOwners {
            program,
            plan,
            values: OnceCell::new(),
            drops: OnceCell::new(),
        })
    }

    pub fn admit(&self, path: &[&TypedExpr]) -> bool {
        match self {
            Self::Every => true,
            Self::Plain(owners) => owners.admit(path),
        }
    }

    pub fn end_drops_early(&self, temporary: &TypedExpr) -> bool {
        match self {
            Self::Every => false,
            Self::Plain(owners) => owners.drops().may_have_an_effect_within(temporary),
        }
    }
}

impl<'p> PlainOwners<'p> {
    fn admit(&self, path: &[&TypedExpr]) -> bool {
        let temporary = path[path.len() - 1];
        !self.program.type_holds_borrow(&temporary.ty)
            && self.drops().have_no_effect_after(temporary)
            && self.values().include(temporary)
            && !path.windows(2).any(|step| self.defers(step[0], step[1]))
    }

    fn values(&self) -> &RuntimeValues<'p> {
        (self.values).get_or_init(|| RuntimeValues::new(self.program, self.plan))
    }

    fn drops(&self) -> &StatementDrops<'p> {
        self.drops.get_or_init(|| StatementDrops::new(self.program))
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
