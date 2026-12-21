use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::inferred_text::InferredText;
use super::parameter_borrows::ParameterBorrows;
use super::typed::{TypedExpr, TypedExprKind, TypedLeaf, TypedModule};
use crate::core::{BindingId, Literal};

#[derive(Clone, Debug, Default)]
pub struct TypeTexts {
    by_definition: FxHashMap<BindingId, Vec<InferredText>>,
    operands: FxHashMap<BindingId, Vec<TypedExpr>>,
}

impl TypeTexts {
    pub fn keep_operands(&mut self, definition: BindingId, operands: Vec<TypedExpr>) {
        self.operands.insert(definition, operands);
    }

    pub fn operands_of(&self, definition: BindingId) -> &[TypedExpr] {
        self.operands.get(&definition).map_or(&[], Vec::as_slice)
    }

    pub(super) fn operands_mut(&mut self) -> impl Iterator<Item = &mut TypedExpr> {
        self.operands.values_mut().flatten()
    }

    pub fn is_empty(&self) -> bool {
        self.by_definition.is_empty()
    }

    pub fn adopt(&mut self, modules: &mut [TypedModule], replacements: TypeTexts) {
        for definition in modules
            .iter_mut()
            .flat_map(|module| &mut module.definitions)
        {
            let written = self.of(definition.binding);
            let replacing = replacements.of(definition.binding);
            Self::rewrite_expr(&mut definition.value, &written, &replacing);
        }
        self.by_definition = replacements.by_definition;
    }

    pub(super) fn show_parameter_borrows(
        &mut self,
        modules: &mut [TypedModule],
        borrows: &ParameterBorrows,
    ) {
        for definition in modules
            .iter_mut()
            .flat_map(|module| &mut module.definitions)
        {
            let Some(texts) = self.by_definition.get_mut(&definition.binding) else {
                continue;
            };
            let written = Self::texts(texts);
            texts
                .iter_mut()
                .for_each(|text| text.show_parameter_borrows(borrows));
            Self::rewrite_expr(&mut definition.value, &written, &Self::texts(texts));
        }
    }

    fn of(&self, definition: BindingId) -> Vec<Rc<str>> {
        self.by_definition
            .get(&definition)
            .map_or_else(Vec::new, |texts| Self::texts(texts))
    }

    fn texts(texts: &[InferredText]) -> Vec<Rc<str>> {
        texts.iter().map(|text| Rc::clone(text.text())).collect()
    }

    fn rewrite_expr(expr: &mut TypedExpr, written: &[Rc<str>], replacing: &[Rc<str>]) {
        if let TypedExprKind::Leaf(TypedLeaf::Literal(Literal::String(text))) = &mut expr.kind
            && let Some(position) = written.iter().position(|known| Rc::ptr_eq(known, text))
            && let Some(replacement) = replacing.get(position)
        {
            *text = Rc::clone(replacement);
        }
        for child in expr.children_mut() {
            Self::rewrite_expr(child, written, replacing);
        }
    }

    pub(super) fn record(&mut self, definition: BindingId, text: InferredText) {
        self.by_definition.entry(definition).or_default().push(text);
    }
}
