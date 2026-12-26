use std::rc::Rc;

use super::moved_values::FieldPath;
use super::part_types::PartTypes;
use super::typed_part::TypedPart;
use crate::types::{Type, TypeDeclarations, TypedExpr, TypedMatch, TypedPattern, TypedPatternKind};

pub struct MatchedPlace<'a> {
    types: &'a TypeDeclarations,
    is_borrowed: bool,
    parts: Vec<MatchedPart>,
}

pub struct MatchedPart {
    pub path: FieldPath,
    pub part_type: Type,
    pub reading: PartReading,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PartReading {
    Tested,
    Taken,
}

impl<'a> MatchedPlace<'a> {
    pub fn of(matched: &TypedMatch, types: &'a TypeDeclarations) -> Self {
        let mut place = Self::of_value(&matched.value, types);
        for arm in &matched.arms {
            place.pattern(&arm.pattern, &matched.value.ty, &FieldPath::new());
        }
        place
    }

    pub fn of_pattern(
        pattern: &TypedPattern,
        value: &TypedExpr,
        types: &'a TypeDeclarations,
    ) -> Self {
        let mut place = Self::of_value(value, types);
        place.pattern(pattern, &value.ty, &FieldPath::new());
        place
    }

    fn of_value(value: &TypedExpr, types: &'a TypeDeclarations) -> Self {
        Self {
            types,
            is_borrowed: value.ty.is_reference(),
            parts: Vec::new(),
        }
    }

    pub fn into_parts(self) -> impl Iterator<Item = MatchedPart> {
        self.parts.into_iter()
    }

    pub fn taken_when_tested(self, may_copy: impl Fn(&Type) -> bool) -> Vec<TypedPart> {
        self.parts
            .into_iter()
            .filter(|part| part.reading == PartReading::Tested && !may_copy(&part.part_type))
            .map(|part| TypedPart {
                path: part.path,
                part_type: part.part_type,
            })
            .collect()
    }

    pub fn read(self) -> Vec<FieldPath> {
        self.parts.into_iter().map(|part| part.path).collect()
    }

    fn pattern(&mut self, pattern: &TypedPattern, place_type: &Type, path: &FieldPath) {
        match &pattern.kind {
            TypedPatternKind::Wildcard => {}
            TypedPatternKind::Bind(_) => self.reads(PartReading::Taken, place_type, path),
            TypedPatternKind::Literal(..) => {
                self.reads(PartReading::Tested, place_type, path);
                self.taken_parts(pattern, path);
            }
            TypedPatternKind::Variant(_, parts) | TypedPatternKind::Struct(_, parts) => {
                match PartTypes::new(self.types).in_every_value(place_type) {
                    Some(held) => self.held_parts(parts, &held, path),
                    None => self.undivided_part(pattern, place_type, path),
                }
            }
        }
    }

    fn undivided_part(&mut self, pattern: &TypedPattern, part_type: &Type, path: &FieldPath) {
        self.reads(PartReading::Tested, part_type, path);
        self.taken_parts(pattern, path);
    }

    fn taken_parts(&mut self, pattern: &TypedPattern, path: &FieldPath) {
        match &pattern.kind {
            TypedPatternKind::Bind(binder) => self.reads(PartReading::Taken, &binder.ty, path),
            TypedPatternKind::Literal(_, literal_type) if !self.is_borrowed => {
                self.reads(PartReading::Taken, literal_type, path);
            }
            TypedPatternKind::Wildcard | TypedPatternKind::Literal(..) => {}
            TypedPatternKind::Variant(_, parts) | TypedPatternKind::Struct(_, parts) => {
                for part in parts {
                    self.taken_parts(part, path);
                }
            }
        }
    }

    fn held_parts(&mut self, parts: &[TypedPattern], held: &[(Rc<str>, Type)], path: &FieldPath) {
        for ((name, part_type), part) in held.iter().zip(parts) {
            let part_path = path.iter().cloned().chain([Rc::clone(name)]).collect();
            self.pattern(part, part_type, &part_path);
        }
    }

    fn reads(&mut self, reading: PartReading, part_type: &Type, path: &FieldPath) {
        self.parts.push(MatchedPart {
            path: path.clone(),
            part_type: part_type.clone(),
            reading,
        });
    }
}
