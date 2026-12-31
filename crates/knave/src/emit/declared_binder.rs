use super::fragment::{Code, Fragment, Precedence};
use super::locals::LocalNames;
use super::pattern_emission::Prologue;
use super::pattern_place::PatternPlace;
use super::pattern_shape::PatternShape;
use crate::core::BindingId;
use crate::types::TypedMatch;

pub(super) struct DeclaredBinder {
    name: String,
}

impl DeclaredBinder {
    pub(super) fn of_sole_name(matched: &TypedMatch, locals: &mut LocalNames) -> Option<Self> {
        Self::of(matched.sole_name()?.binding, locals)
    }

    pub(super) fn of(binding: BindingId, locals: &mut LocalNames) -> Option<Self> {
        if !locals.declared().include(binding) {
            return None;
        }
        let name = locals.get(binding)?.to_string();
        Some(Self { name })
    }

    pub(super) fn assigned(self, value: Code) -> Vec<Fragment> {
        let target = Code::atom(format!("{} = ", self.name));
        Code::joined(vec![target, value, Code::atom(";")], Precedence::Operator).fragments
    }

    pub(super) fn shape(self, locals: &mut LocalNames) -> PatternShape {
        let matched = locals.temporary(&self.name);
        let value = matched.clone();
        self.shape_of(matched, value)
    }

    pub(super) fn boxed_shape(
        self,
        place: PatternPlace<'_>,
        locals: &mut LocalNames,
    ) -> PatternShape {
        let matched = locals.temporary(&self.name);
        let value = place.hidden(&matched).unboxed();
        self.shape_of(matched, value)
    }

    fn shape_of(self, matched: String, value: String) -> PatternShape {
        PatternShape {
            prologue: vec![Prologue::Assign {
                statement: format!("{} = {value};", self.name),
            }],
            ..PatternShape::bound(Code::atom(matched))
        }
    }
}
