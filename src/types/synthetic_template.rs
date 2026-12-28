mod path_template;

use path_template::PathTemplate;

use super::fields::AccessPath;
use super::template_ties::TemplateTies;
use crate::core::{RustTemplate, TextOrigin};

pub struct SyntheticTemplate {
    text: &'static str,
    lifetime: &'static [usize],
    held: &'static [usize],
}

impl SyntheticTemplate {
    pub const ITERATE: Self = Self::borrowing("{&0}.iter()");
    pub const ITERATE_COPIED: Self = Self::borrowing("{&0}.iter().copied()");
    pub const COPY_OUT_OF_OPTION: Self = Self::holding("{0}.copied()");
    pub const LOOK_UP: Self = Self::borrowing("{&0}.get({1})");
    pub const SLICE_LOOK_UP: Self = Self::borrowing("{&0}.get({index? 1})");
    pub const KEYS: Self = Self::borrowing("{&0}.keys()");
    pub const VALUES: Self = Self::borrowing("{&0}.values()");
    pub const PUSH: Self = Self::untied("{0}.push({1})");
    pub const PUSH_TEXT: Self = Self::untied("{0}.push_str({1})");
    pub const ASSIGN: Self = Self::untied("*{0} = {1}");
    pub const MAP_UPDATE: Self = Self {
        text: "@map-update",
        lifetime: &[],
        held: &[0, 1],
    };

    pub const ALL: [&'static Self; 10] = [
        &Self::ITERATE,
        &Self::ITERATE_COPIED,
        &Self::COPY_OUT_OF_OPTION,
        &Self::LOOK_UP,
        &Self::SLICE_LOOK_UP,
        &Self::KEYS,
        &Self::VALUES,
        &Self::PUSH,
        &Self::PUSH_TEXT,
        &Self::MAP_UPDATE,
    ];

    const fn borrowing(text: &'static str) -> Self {
        Self {
            text,
            lifetime: &[0],
            held: &[],
        }
    }

    const fn holding(text: &'static str) -> Self {
        Self {
            text,
            lifetime: &[],
            held: &[0],
        }
    }

    const fn untied(text: &'static str) -> Self {
        Self {
            text,
            lifetime: &[],
            held: &[],
        }
    }

    pub fn set_at(path: &AccessPath<usize>) -> String {
        PathTemplate::text(path)
    }

    pub fn builds(template: &RustTemplate) -> bool {
        template.origin == TextOrigin::Embedded && !template.has_written_type()
    }

    pub fn stores_item(template: &RustTemplate) -> bool {
        !template.has_written_type() && *template.template == *Self::PUSH.text
    }

    pub fn named(text: &str) -> Option<&'static Self> {
        Self::ALL
            .into_iter()
            .find(|template| template.is_written_as(text))
    }

    pub fn is_written_as(&self, text: &str) -> bool {
        self.text == text
    }

    pub fn text(&self) -> &'static str {
        self.text
    }

    pub fn ties(&self) -> TemplateTies {
        TemplateTies::new(self.lifetime, self.held)
    }
}

#[cfg(test)]
mod tests {
    use super::SyntheticTemplate;
    use crate::core::{PrimitiveType, RustTemplate, TextOrigin, TypeExpr, TypeExprKind};
    use crate::source::{SourceId, Span};

    struct TemplateFixture;

    impl TemplateFixture {
        fn is_built(kind: TypeExprKind, origin: TextOrigin) -> bool {
            let type_expr = TypeExpr::new(kind, Span::new(SourceId::new(0), 0..1));
            let template = RustTemplate::without_clauses("{0}[{index 1}] = {2}", type_expr, origin);
            SyntheticTemplate::builds(&template)
        }
    }

    #[test]
    fn the_compiler_builds_an_embedded_template_without_a_type() {
        let written = TypeExprKind::Primitive(PrimitiveType::Bool);
        assert!(TemplateFixture::is_built(
            TypeExprKind::Hole,
            TextOrigin::Embedded
        ));
        assert!(!TemplateFixture::is_built(
            TypeExprKind::Hole,
            TextOrigin::Written
        ));
        assert!(!TemplateFixture::is_built(written, TextOrigin::Embedded));
    }
}
