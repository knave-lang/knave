use super::effect_free_functions::EffectFreeFunctions;
use crate::core::{BindingId, DropTrait, Expr, ExprKind, Item, ItemKind, Leaf, MapOperation};
use crate::expand::Program;
use crate::stack::DeepRecursion;

pub struct EffectFreeValues<'p> {
    functions: EffectFreeFunctions<'p>,
    program_has_destructor: bool,
}

impl<'p> EffectFreeValues<'p> {
    pub fn new(program: &'p Program) -> Self {
        Self {
            functions: EffectFreeFunctions::new(program),
            program_has_destructor: Self::implements_drop(program),
        }
    }

    pub fn drops_without_effect(&self, value: &Expr) -> bool {
        let names_a_value = matches!(value.kind(), ExprKind::Leaf(Leaf::Var(_)));
        !(names_a_value && self.program_has_destructor) && self.only_computes(value)
    }

    fn implements_drop(program: &Program) -> bool {
        let drop_traits: Vec<BindingId> = Self::items(program)
            .filter_map(Self::declared_drop_trait)
            .collect();
        Self::items(program).any(|item| {
            matches!(&item.kind, ItemKind::Impl(implemented, ..) if drop_traits.contains(implemented))
        })
    }

    fn items(program: &Program) -> impl Iterator<Item = &Item> {
        program.modules.iter().flat_map(|module| &module.items)
    }

    fn declared_drop_trait(item: &Item) -> Option<BindingId> {
        match &item.kind {
            ItemKind::RustTrait(declaration) if declaration.resolved_path.is(DropTrait::PATH) => {
                Some(declaration.binding)
            }
            _ => None,
        }
    }

    fn only_computes(&self, value: &Expr) -> bool {
        DeepRecursion::guard(|| match value.kind() {
            ExprKind::Leaf(leaf) => !matches!(leaf, Leaf::Rust(_)),
            ExprKind::Infer(_) => true,
            ExprKind::Fn(_) => !self.program_has_destructor,
            ExprKind::Call(callee, arguments) => {
                self.is_effect_free_call(callee) && self.all_only_compute(arguments)
            }
            ExprKind::MapAt(MapOperation::Update, ..) => false,
            ExprKind::Borrow(..) | ExprKind::Deref(_) | ExprKind::MapAt(..) => {
                self.all_only_compute(value.children())
            }
            ExprKind::Struct(_)
            | ExprKind::Variant(..)
            | ExprKind::LabeledVariant(..)
            | ExprKind::Assoc(_) => {
                !self.program_has_destructor && self.all_only_compute(value.children())
            }
            ExprKind::Recur(_)
            | ExprKind::Try(_)
            | ExprKind::Control(_)
            | ExprKind::PushAt(_)
            | ExprKind::SetAt(_) => false,
        })
    }

    fn all_only_compute<'e>(&self, values: impl IntoIterator<Item = &'e Expr>) -> bool {
        values.into_iter().all(|value| self.only_computes(value))
    }

    fn is_effect_free_call(&self, callee: &Expr) -> bool {
        self.functions.is_operator(callee)
            || (!self.program_has_destructor && self.functions.is_constructor(callee))
    }
}
