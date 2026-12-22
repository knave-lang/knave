use std::rc::Rc;

use super::held_types::HeldTypes;
use super::moved_values::FieldPath;
use crate::types::{CopyRules, Type, TypeDeclarations, TypedMatch, TypedPattern, TypedPatternKind};

pub struct MatchedPlace<'a> {
    types: &'a TypeDeclarations,
    copy: &'a CopyRules<'a>,
    tested: Vec<FieldPath>,
}

impl<'a> MatchedPlace<'a> {
    pub fn new(types: &'a TypeDeclarations, copy: &'a CopyRules<'a>) -> Self {
        Self {
            types,
            copy,
            tested: Vec::new(),
        }
    }

    pub fn tested_by(mut self, matched: &TypedMatch) -> Vec<FieldPath> {
        for arm in &matched.arms {
            self.pattern(&arm.pattern, &matched.value.ty, &FieldPath::new());
        }
        self.tested
    }

    fn pattern(&mut self, pattern: &TypedPattern, place_type: &Type, path: &FieldPath) {
        if self.copy.is_copy(place_type) {
            return;
        }
        match &pattern.kind {
            TypedPatternKind::Wildcard | TypedPatternKind::Bind(_) => {}
            TypedPatternKind::Literal(..) => self.tested.push(path.clone()),
            TypedPatternKind::Variant(_, parts) => self.variant(parts, place_type, path),
            TypedPatternKind::Struct(_, parts) => self.fields(parts, place_type, path),
        }
    }

    fn variant(&mut self, parts: &[TypedPattern], place_type: &Type, path: &FieldPath) {
        if self.has_several_variants(place_type) || !parts.iter().all(Self::accepts_any_value) {
            self.tested.push(path.clone());
        }
    }

    fn has_several_variants(&self, place_type: &Type) -> bool {
        let Type::Named(owner, _) = place_type else {
            return false;
        };
        (self.types.enums().get(*owner)).is_some_and(|definition| definition.variants.len() > 1)
    }

    fn fields(&mut self, parts: &[TypedPattern], place_type: &Type, path: &FieldPath) {
        let types = self.types;
        for ((name, field_type), part) in HeldTypes::new(types.structs())
            .all(place_type)
            .iter()
            .zip(parts)
        {
            let field = path.iter().cloned().chain([Rc::clone(name)]).collect();
            self.pattern(part, field_type, &field);
        }
    }

    fn accepts_any_value(part: &TypedPattern) -> bool {
        match &part.kind {
            TypedPatternKind::Wildcard | TypedPatternKind::Bind(_) => true,
            TypedPatternKind::Struct(_, parts) => parts.iter().all(Self::accepts_any_value),
            TypedPatternKind::Variant(..) | TypedPatternKind::Literal(..) => false,
        }
    }
}
