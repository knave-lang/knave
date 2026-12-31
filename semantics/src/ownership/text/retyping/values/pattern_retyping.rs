use crate::core::BindingId;
use crate::ownership::text::fields::part_types::PartTypes;
use crate::ownership::text::retyping::layers::reference_layers::ReferenceLayers;
use crate::ownership::text::text_position::TextPositions;
use crate::ownership::text::text_types::TextTypes;
use crate::types::{Type, TypedBinder, TypedPattern, TypedPatternKind};

pub struct PatternRetyping<'p> {
    types: TextTypes<'p>,
    given: Vec<(BindingId, Type)>,
}

#[derive(Clone, Copy)]
enum Binding {
    Moving,
    Referring,
}

impl Binding {
    fn under(self, matched: &Type) -> Self {
        if matched.is_reference() {
            Self::Referring
        } else {
            self
        }
    }

    fn of(self, part: &Type) -> Type {
        match self {
            Self::Moving => part.clone(),
            Self::Referring => Type::shared(part.clone()),
        }
    }
}

impl<'p> PatternRetyping<'p> {
    pub fn new(types: TextTypes<'p>) -> Self {
        Self {
            types,
            given: Vec::new(),
        }
    }

    pub fn retype(mut self, pattern: &mut TypedPattern, matched: &Type) -> Vec<(BindingId, Type)> {
        self.part(pattern, (matched, Binding::Moving));
        self.given
    }

    fn part(&mut self, pattern: &mut TypedPattern, (ty, binding): (&Type, Binding)) {
        let inner = binding.under(ty);
        match &mut pattern.kind {
            TypedPatternKind::Bind(binder) => self.binder(binder, &binding.of(ty)),
            TypedPatternKind::Variant(variant, parts) => {
                let part_types = PartTypes::new(self.types, ty);
                for (field, part) in parts.iter_mut().enumerate() {
                    self.part(part, (&part_types.payload(*variant, field), inner));
                }
            }
            TypedPatternKind::Struct(structure, parts) => {
                let fields = PartTypes::new(self.types, ty).fields(*structure);
                for (part, field) in parts.iter_mut().zip(&fields) {
                    self.part(part, (field, inner));
                }
            }
            TypedPatternKind::Wildcard | TypedPatternKind::Literal(..) => {}
        }
    }

    fn binder(&mut self, binder: &mut TypedBinder, bound: &Type) {
        if TextPositions::holds_text(bound) {
            binder.ty = ReferenceLayers::restored(&binder.ty, bound);
            (self.given).push((binder.binding, bound.without_written_lifetimes()));
        }
    }
}
