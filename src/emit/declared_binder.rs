use super::fragment::Code;
use super::locals::LocalNames;
use super::pattern_place::PatternPlace;
use super::pattern_shape::PatternShape;
use super::prologue::Prologue;
use crate::core::BindingId;

pub(super) struct DeclaredBinder {
    name: String,
    matched: String,
}

impl DeclaredBinder {
    pub(super) fn of(binding: BindingId, locals: &mut LocalNames) -> Option<Self> {
        if !locals.declared().include(binding) {
            return None;
        }
        let name = locals.get(binding)?.to_string();
        let matched = locals.temporary(&name);
        Some(Self { name, matched })
    }

    pub(super) fn shape(self) -> PatternShape {
        let value = self.matched.clone();
        self.assigned(value)
    }

    pub(super) fn boxed_shape(self, place: PatternPlace<'_>) -> PatternShape {
        let value = place.hidden(&self.matched).unboxed();
        self.assigned(value)
    }

    fn assigned(self, value: String) -> PatternShape {
        PatternShape {
            prologue: vec![Prologue::Assign {
                statement: format!("{} = {value};", self.name),
                name: self.name,
                matched: self.matched.clone(),
            }],
            ..PatternShape::bound(Code::atom(self.matched))
        }
    }
}
