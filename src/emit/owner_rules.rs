use std::cell::{OnceCell, RefCell};
use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};

use super::bound_names::BoundNames;
use super::pattern_reach::PatternReach;
use super::plan::EmitPlan;
use crate::core::BindingId;
use crate::ownership::UntiedArguments;
use crate::types::owners::{HeldBorrows, LocalUses, PlainDrop};
use crate::types::{Type, TypedBinder, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram};

pub struct OwnerRules<'p> {
    program: &'p TypedProgram,
    plan: &'p EmitPlan<'p>,
    definition: &'p TypedExpr,
    plain_drop: OnceCell<PlainDrop<'p>>,
    held_borrows: OnceCell<HeldBorrows<'p>>,
    uses: OnceCell<LocalUses>,
    untied_by_callee: RefCell<FxHashMap<BindingId, Rc<FxHashSet<usize>>>>,
}

impl<'p> OwnerRules<'p> {
    pub fn new(
        program: &'p TypedProgram,
        plan: &'p EmitPlan<'p>,
        definition: &'p TypedExpr,
    ) -> Self {
        Self {
            program,
            plan,
            definition,
            plain_drop: OnceCell::new(),
            held_borrows: OnceCell::new(),
            uses: OnceCell::new(),
            untied_by_callee: RefCell::default(),
        }
    }

    pub fn program(&self) -> &'p TypedProgram {
        self.program
    }

    pub fn plan(&self) -> &'p EmitPlan<'p> {
        self.plan
    }

    pub fn drops_plainly(&self, ty: &Type) -> bool {
        self.plain_drop
            .get_or_init(|| PlainDrop::new(self.program))
            .is_plain(ty)
    }

    pub fn end_their_borrows(&self, names: BoundNames<'_>, path: &[&TypedExpr]) -> bool {
        match names {
            BoundNames::Unbound => true,
            BoundNames::AlwaysUsed => false,
            BoundNames::Local(binder) | BoundNames::Parameter(binder) => {
                self.ends_its_borrow(binder)
            }
            BoundNames::Pattern(pattern) => PatternReach::new(self.program, self.plan)
                .binders(pattern, path)
                .into_iter()
                .all(|binder| self.ends_its_borrow(binder)),
        }
    }

    pub fn held_borrows(&self) -> &HeldBorrows<'p> {
        self.held_borrows
            .get_or_init(|| HeldBorrows::new(self.program))
    }

    fn ends_its_borrow(&self, binder: &TypedBinder) -> bool {
        let held = self.held_borrows();
        let uses = || (self.uses).get_or_init(|| LocalUses::of(self.definition));
        !held.may_hold(&binder.ty)
            || !uses().uses(binder.binding) && !held.drop_may_read(&binder.ty)
    }

    pub fn is_untied(&self, callee: &TypedExpr, position: usize) -> bool {
        match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(binding)) => {
                self.untied_arguments_of(*binding).contains(&position)
            }
            TypedExprKind::Leaf(TypedLeaf::Rust(template)) => self
                .program
                .template_borrows
                .inline_scheme(&template.template)
                .is_some_and(|scheme| {
                    UntiedArguments::new(self.program)
                        .of_written_type(scheme)
                        .contains(&position)
                }),
            _ => false,
        }
    }

    fn untied_arguments_of(&self, callee: BindingId) -> Rc<FxHashSet<usize>> {
        let mut known = self.untied_by_callee.borrow_mut();
        let untied = known.entry(callee).or_insert_with(|| {
            let definition = self.plan.definition(callee);
            let untied = definition
                .map(|definition| UntiedArguments::new(self.program).of_call_to(definition));
            Rc::new(untied.unwrap_or_default())
        });
        Rc::clone(untied)
    }
}
