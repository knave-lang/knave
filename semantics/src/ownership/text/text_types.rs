use std::borrow::Cow;

use super::enum_payloads::EnumPayloads;
use super::fields::text_fields::TextFields;
use super::text_position::TextPositions;
use crate::core::RustTemplate;
use crate::types::{
    GenericBinding, MapType, Scheme, SyntheticScheme, SyntheticTemplate, TextViews, Type,
    TypedDefinition, TypedExprKind, TypedLeaf, TypedProgram,
};

#[derive(Clone, Copy)]
pub struct TextTypes<'p> {
    program: &'p TypedProgram,
}

impl<'p> TextTypes<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub fn fields(&self) -> TextFields<'p> {
        TextFields::new(self.program)
    }

    pub fn payloads(&self) -> EnumPayloads<'p> {
        EnumPayloads::new(self.program)
    }

    pub fn template_scheme(&self, template: &RustTemplate, used: &Type) -> Option<Cow<'p, Scheme>> {
        let scheme = if template.has_written_type() {
            let inline = self.program.templates.borrows.inline();
            Cow::Borrowed(inline.scheme(&template.template, used)?)
        } else {
            let synthetic = SyntheticTemplate::named(&template.template)?;
            Cow::Owned(SyntheticScheme::of(synthetic, used)?.asked_with(used))
        };
        let shares_one_text = scheme.params.len() == 1 && !Self::holds_several_texts(&scheme, used);
        (!shares_one_text).then_some(scheme)
    }

    fn holds_several_texts(scheme: &Scheme, used: &Type) -> bool {
        (GenericBinding::of(&scheme.body, used).into_bound().values())
            .any(|bound| TextPositions::of(bound).len() > 1)
    }

    pub fn map_key_of<'t>(&self, ty: &'t Type) -> Option<&'t Type> {
        let rust_types = self.program.declarations.types().rust_types();
        MapType::of(ty, rust_types).map(|map| map.key())
    }

    pub fn writes_a_view(&self, definition: &TypedDefinition) -> bool {
        match &definition.value.kind {
            TypedExprKind::Leaf(TypedLeaf::Rust(template)) => {
                self.text_views().view_owned_text(template)
            }
            _ => false,
        }
    }

    pub fn text_views(&self) -> &'p TextViews {
        self.program.declarations.types().text_views()
    }
}
