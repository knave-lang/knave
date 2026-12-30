use std::cell::OnceCell;

use self::runtime_values::RuntimeValues;
use self::statement_drops::StatementDrops;
use crate::emit::plan::EmitPlan;
use crate::emit::template_call_layouts::TemplateCallLayouts;
use crate::types::{PassedCall, TypedExpr, TypedProgram};

mod runtime_values;
mod statement_drops;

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
        let temporary = path[path.len() - 1];
        !self.program.type_holds_borrow(&temporary.ty)
            && !self.drops().may_have_an_effect_within(temporary)
            && self.values().include_temporary(temporary)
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
