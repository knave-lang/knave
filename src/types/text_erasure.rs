use super::text_meet::TextMeet;
use super::ty::Type;
use crate::core::PrimitiveType;

#[derive(Default)]
pub struct TextErasure {
    meet: Option<TextMeet>,
}

impl TextErasure {
    pub(super) fn begin(&mut self) {
        self.meet = Some(TextMeet::Agreed);
    }

    pub(super) fn finish(&mut self) -> TextMeet {
        self.meet.take().unwrap_or(TextMeet::Agreed)
    }

    pub(super) fn erased_layers(&self, expected: &Type, found: &Type) -> Option<(usize, usize)> {
        self.meet?;
        Some((Self::layers(expected)?, Self::layers(found)?))
    }

    pub(super) fn meet(&mut self, (expected, found): (usize, usize)) {
        if expected != found {
            self.meet = Some(TextMeet::LayersDiffer);
        }
    }

    fn layers(candidate: &Type) -> Option<usize> {
        match candidate {
            Type::Primitive(PrimitiveType::Str) => Some(0),
            Type::Ref(_, referent) => Self::layers(referent).map(|layers| layers + 1),
            _ => None,
        }
    }
}
