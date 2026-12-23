use std::rc::Rc;

use super::moved_values::FieldPath;
use super::part_types::PartTypes;
use crate::types::{Type, TypeDeclarations, TypedMatch, TypedPattern, TypedPatternKind};

pub struct MatchedPlace<'a> {
    types: &'a TypeDeclarations,
    parts: Vec<MatchedPart>,
}

pub struct TakenPart {
    pub path: FieldPath,
    pub part_type: Type,
}

struct MatchedPart {
    path: FieldPath,
    part_type: Type,
    reading: PartReading,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PartReading {
    Tested,
    Bound,
}

impl<'a> MatchedPlace<'a> {
    pub fn of(matched: &TypedMatch, types: &'a TypeDeclarations) -> Self {
        let mut place = Self {
            types,
            parts: Vec::new(),
        };
        for arm in &matched.arms {
            place.pattern(&arm.pattern, &matched.value.ty, &FieldPath::new());
        }
        place
    }

    pub fn taken_when_tested(self, may_copy: impl Fn(&Type) -> bool) -> Vec<TakenPart> {
        self.parts
            .into_iter()
            .filter(|part| part.reading == PartReading::Tested && !may_copy(&part.part_type))
            .map(|part| TakenPart {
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
            TypedPatternKind::Bind(_) => self.reads(PartReading::Bound, place_type, path),
            TypedPatternKind::Literal(..) => self.reads(PartReading::Tested, place_type, path),
            TypedPatternKind::Variant(_, parts) | TypedPatternKind::Struct(_, parts) => {
                match PartTypes::new(self.types).in_every_value(place_type) {
                    Some(held) => self.held_parts(parts, &held, path),
                    None => self.reads(PartReading::Tested, place_type, path),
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
