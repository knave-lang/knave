use std::rc::Rc;

use super::part_types::PartTypes;
use crate::core::{FieldLabel, FieldSpelling, PairPosition, WritingModule};
use crate::source::Span;
use crate::types::{Type, TypeDeclarations};

pub struct PartLabels<'a> {
    types: &'a TypeDeclarations,
    span: Span,
}

impl<'a> PartLabels<'a> {
    pub fn new(types: &'a TypeDeclarations, span: Span) -> Self {
        Self { types, span }
    }

    pub fn along(&self, whole: &Type, names: &[Rc<str>]) -> Vec<FieldLabel> {
        let parts = PartTypes::new(self.types);
        let mut holder = Some(whole.clone());
        (names.iter())
            .map_while(|name| {
                let owner = holder.take()?;
                holder = parts.named(&owner, name);
                self.label(&owner, name)
            })
            .collect()
    }

    fn label(&self, owner: &Type, name: &Rc<str>) -> Option<FieldLabel> {
        Some(FieldLabel {
            name: Rc::clone(name),
            span: self.span,
            spelling: self.spelling(owner, name)?,
            written_in: WritingModule::default(),
        })
    }

    fn spelling(&self, owner: &Type, name: &str) -> Option<FieldSpelling> {
        let Type::Named(binding, _) = owner else {
            return None;
        };
        if self.types.structs().get(*binding).is_some() {
            return Some(FieldSpelling::Keyword);
        }
        if self.types.rust_types().pair_binding() != Some(*binding) {
            return None;
        }
        ([PairPosition::First, PairPosition::Second].into_iter())
            .find(|position| position.index().to_string() == name)
            .map(FieldSpelling::Pair)
    }
}
