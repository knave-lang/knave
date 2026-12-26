mod call_runs;
mod held_past_call;
mod read_search;

use std::cell::{OnceCell, RefCell};

use rustc_hash::FxHashMap;

use self::call_runs::CallRuns;
pub use self::read_search::HeldFrom;
use self::read_search::ReadSearch;
use super::called_templates::CalledTemplates;
use super::held_locals::HeldReads;
use super::plan::EmitPlan;
use super::template_call_layouts::TemplateCallLayouts;
use crate::core::BindingId;
use crate::types::owners::LocalUses;
use crate::types::{TypedExpr, TypedProgram};

type KnownReads = FxHashMap<(BindingId, Option<*const TypedExpr>), HeldReads>;

pub struct LocalReads<'p> {
    program: &'p TypedProgram,
    plan: &'p EmitPlan<'p>,
    definition: &'p TypedExpr,
    uses: OnceCell<LocalUses>,
    known: RefCell<KnownReads>,
}

impl<'p> LocalReads<'p> {
    pub fn new(
        program: &'p TypedProgram,
        plan: &'p EmitPlan<'p>,
        definition: &'p TypedExpr,
    ) -> Self {
        Self {
            program,
            plan,
            definition,
            uses: OnceCell::new(),
            known: RefCell::default(),
        }
    }

    pub fn exist_for(&self, local: BindingId) -> bool {
        self.uses().uses(local)
    }

    pub fn held_from(&self, local: BindingId, from: HeldFrom<'_>) -> HeldReads {
        if self.uses().replace(local) {
            self.found_from(local, from)
        } else {
            HeldReads::Everywhere
        }
    }

    pub fn found_from(&self, local: BindingId, from: HeldFrom<'_>) -> HeldReads {
        let mut known = self.known.borrow_mut();
        let reads = known.entry((local, from.code())).or_insert_with(|| {
            let layouts = TemplateCallLayouts::new(self.plan);
            let templates = CalledTemplates::new(self.program, self.plan);
            ReadSearch::new(CallRuns::new(layouts, templates), local, from).within(self.definition)
        });
        reads.clone()
    }

    fn uses(&self) -> &LocalUses {
        self.uses.get_or_init(|| LocalUses::of(self.definition))
    }
}
