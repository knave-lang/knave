use super::fragment::Code;
use super::locals::LocalNames;
use super::number_literal::NumberLiteral;
use super::pattern_place::PatternPlace;
use super::pattern_shape::PatternShape;
use super::types::RustTypes;
use crate::core::{Literal, PrimitiveType};
use crate::types::Type;

pub(super) struct LiteralPattern<'l> {
    literal: &'l Literal,
    ty: &'l Type,
    place: PatternPlace<'l>,
}

impl<'l> LiteralPattern<'l> {
    const NUMBER_GUARD_BINDING: &'static str = "number";
    const STRING_GUARD_BINDING: &'static str = "text";

    pub(super) fn new(literal: &'l Literal, ty: &'l Type, place: PatternPlace<'l>) -> Self {
        Self { literal, ty, place }
    }

    pub(super) fn shape(&self, locals: &mut LocalNames, types: &RustTypes) -> PatternShape {
        match self.literal {
            Literal::Number(number) if matches!(self.ty, Type::Generic(_)) => {
                let name = locals.temporary(Self::NUMBER_GUARD_BINDING);
                let copied = self.place.copied(&name);
                let value = NumberLiteral::new(number, self.ty).converted(types).text();
                let comparison = format!("{} == {value}", copied.value());
                PatternShape::compared(name.clone(), copied.binding(), comparison)
            }
            Literal::Number(number) => {
                PatternShape::plain(Code::atom(NumberLiteral::new(number, self.ty).digits()))
            }
            Literal::Bool(value) => PatternShape::plain(Code::atom(value.to_string())),
            Literal::String(text) if matches!(self.ty, Type::Primitive(PrimitiveType::String)) => {
                let name = locals.temporary(Self::STRING_GUARD_BINDING);
                let binding = self.place.hidden(&name).binding();
                PatternShape::compared(name.clone(), binding, format!("{name} == {text:?}"))
            }
            Literal::String(text) => PatternShape::plain(Code::atom(format!("{text:?}"))),
        }
    }
}
