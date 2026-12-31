use std::rc::Rc;

use rustc_hash::FxHashMap;

use crate::core::{BindingId, Literal};
use crate::source::Span;
use crate::types::field_copies::PlacedCopies;
use crate::types::inferred_text::InferredText;
use crate::types::typed::{TypedExpr, TypedExprKind, TypedLeaf, TypedModule};

#[derive(Clone, Debug)]
pub struct TypeTextOperand {
    pub form: Span,
    pub value: TypedExpr,
}

#[derive(Clone, Debug, Default)]
pub struct TypeTexts {
    by_definition: FxHashMap<BindingId, Vec<InferredText>>,
    operands: FxHashMap<BindingId, Vec<TypeTextOperand>>,
}

impl TypeTexts {
    pub fn keep_operands(&mut self, definition: BindingId, operands: Vec<TypeTextOperand>) {
        self.operands.insert(definition, operands);
    }

    pub fn operands_of(&self, definition: BindingId) -> &[TypeTextOperand] {
        self.operands.get(&definition).map_or(&[], Vec::as_slice)
    }

    pub(in crate::types) fn operands_mut(&mut self) -> impl Iterator<Item = &mut TypedExpr> {
        (self.operands.values_mut().flatten()).map(|operand| &mut operand.value)
    }

    pub fn is_empty(&self) -> bool {
        self.by_definition.is_empty()
    }

    pub fn adopt(
        &mut self,
        modules: &mut [TypedModule],
        replacements: TypeTexts,
        copies: &PlacedCopies,
    ) {
        for definition in modules
            .iter_mut()
            .flat_map(|module| &mut module.definitions)
        {
            let written = self.of(definition.binding);
            let replacing = replacements.of(copies.reader_or_itself(definition.binding));
            Self::rewrite_expr(&mut definition.value, &written, &replacing);
        }
        self.by_definition = replacements.by_definition;
    }

    pub(in crate::types) fn rewritten(
        &self,
        rewrite: impl Fn(&InferredText) -> InferredText,
    ) -> Self {
        let by_definition = self
            .by_definition
            .iter()
            .map(|(definition, texts)| (*definition, texts.iter().map(&rewrite).collect()))
            .collect();
        Self {
            by_definition,
            operands: FxHashMap::default(),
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

    pub(in crate::types) fn record(&mut self, definition: BindingId, text: InferredText) {
        self.by_definition.entry(definition).or_default().push(text);
    }
}
