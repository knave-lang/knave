use std::cell::{OnceCell, RefCell};
use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::plan::EmitPlan;
use crate::core::{BindingId, RustTemplate};
use crate::ownership::{CalledSignature, TraitMethodSignatures};
use crate::types::{TypedExpr, TypedExprKind, TypedLeaf, TypedProgram};

pub struct CalleeSignatures<'p> {
    program: &'p TypedProgram,
    plan: &'p EmitPlan<'p>,
    trait_methods: OnceCell<TraitMethodSignatures<'p>>,
    by_definition: RefCell<FxHashMap<BindingId, Option<Rc<CalledSignature<'p>>>>>,
    by_template: RefCell<FxHashMap<*const RustTemplate, Option<Rc<CalledSignature<'p>>>>>,
}

impl<'p> CalleeSignatures<'p> {
    pub fn new(program: &'p TypedProgram, plan: &'p EmitPlan<'p>) -> Self {
        Self {
            program,
            plan,
            trait_methods: OnceCell::new(),
            by_definition: RefCell::default(),
            by_template: RefCell::default(),
        }
    }

    pub fn of(&self, callee: &TypedExpr) -> Option<Rc<CalledSignature<'p>>> {
        match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(binding, _)) => self.of_definition(*binding),
            TypedExprKind::Leaf(TypedLeaf::Rust(template)) => self.of_template(callee, template),
            _ => None,
        }
    }

    fn of_definition(&self, binding: BindingId) -> Option<Rc<CalledSignature<'p>>> {
        let mut known = self.by_definition.borrow_mut();
        let signature = known
            .entry(binding)
            .or_insert_with(|| self.written_signature(binding).map(Rc::new));
        signature.clone()
    }

    fn of_template(
        &self,
        callee: &TypedExpr,
        template: &Rc<RustTemplate>,
    ) -> Option<Rc<CalledSignature<'p>>> {
        let mut known = self.by_template.borrow_mut();
        let signature = (known.entry(Rc::as_ptr(template))).or_insert_with(|| {
            let inline = self.program.template_borrows.inline();
            let signature = match inline.written_scheme(template) {
                Some(scheme) => {
                    CalledSignature::of_template(self.program, scheme, template.native.as_ref())
                }
                None => CalledSignature::of_compiler_template(self.program, callee),
            };
            signature.map(Rc::new)
        });
        signature.clone()
    }

    fn written_signature(&self, binding: BindingId) -> Option<CalledSignature<'p>> {
        let methods = self.program.declarations.traits().methods();
        if methods.get(&binding).is_some() {
            return (self.trait_methods)
                .get_or_init(|| TraitMethodSignatures::new(self.program, self.plan))
                .of(binding);
        }
        CalledSignature::of_definition(self.program, self.plan.definition(binding)?)
    }
}
