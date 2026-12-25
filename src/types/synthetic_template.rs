use super::template_ties::TemplateTies;
use crate::core::{Conversion, RustTemplate};

#[derive(PartialEq, Eq)]
pub struct SyntheticTemplate {
    text: &'static str,
    lifetime: &'static [usize],
    held: &'static [usize],
    beneath: &'static [usize],
}

impl SyntheticTemplate {
    pub const ITERATE: Self = Self::borrowing("{0}.iter()");
    pub const ITERATE_COPIED: Self = Self::borrowing("{0}.iter().copied()");
    pub const COPY_OUT_OF_OPTION: Self = Self::copying_out("{0}.copied()");
    pub const LOOK_UP: Self = Self::borrowing("{0}.get({1})");
    pub const SLICE_LOOK_UP: Self = Self::borrowing("{0}.get({index? 1})");
    pub const KEYS: Self = Self::borrowing("{0}.keys()");
    pub const VALUES: Self = Self::borrowing("{0}.values()");
    pub const PUSH: Self = Self::untied("{0}.push({1})");
    pub const PUSH_TEXT: Self = Self::untied("{0}.push_str({1})");
    pub const SET_AT_KEY: Self = Self::untied("*{0}.get_mut({1}).unwrap() = {2}");
    pub const ASSIGN: Self = Self::untied("*{0} = {1}");
    pub const MAP_UPDATE: Self = Self {
        text: "@map-update",
        lifetime: &[],
        held: &[0, 1],
        beneath: &[],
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
            beneath: &[],
        }
    }

    const fn copying_out(text: &'static str) -> Self {
        Self {
            text,
            lifetime: &[],
            held: &[0],
            beneath: &[0],
        }
    }

    const fn untied(text: &'static str) -> Self {
        Self {
            text,
            lifetime: &[],
            held: &[],
            beneath: &[],
        }
    }

    pub fn set_at(depth: usize) -> String {
        let indexes: String = (1..=depth)
            .map(|index| format!("[{}]", Conversion::Index.placeholder(index)))
            .collect();
        format!("{{0}}{indexes} = {{{}}}", depth + 1)
    }

    pub fn builds(template: &RustTemplate) -> bool {
        let text = &*template.template;
        !template.has_written_type()
            && (Self::named(text).is_some() || text == Self::set_at(text.matches('[').count()))
    }

    pub fn stores_item(template: &RustTemplate) -> bool {
        !template.has_written_type() && *template.template == *Self::PUSH.text
    }

    pub fn named(text: &str) -> Option<&'static Self> {
        Self::ALL.into_iter().find(|template| template.text == text)
    }

    pub fn that_wrote(template: &RustTemplate) -> Option<&'static Self> {
        Self::named(&template.template).filter(|_| !template.has_written_type())
    }

    pub fn text(&self) -> &'static str {
        self.text
    }

    pub fn ties(&self) -> TemplateTies {
        TemplateTies::new(self.lifetime, self.held).beneath(self.beneath)
    }
}

#[cfg(test)]
mod tests {
    use super::SyntheticTemplate;
    use crate::core::{PrimitiveType, RustTemplate, TextOrigin, TypeExpr, TypeExprKind};
    use crate::source::{SourceId, Span};

    struct TemplateFixture;

    impl TemplateFixture {
        fn template(text: &str, kind: TypeExprKind) -> RustTemplate {
            let type_expr = TypeExpr::new(kind, Span::new(SourceId::new(0), 0..0));
            RustTemplate::without_clauses(text, type_expr, TextOrigin::Written)
        }
    }

    #[test]
    fn the_compiler_wrote_a_template_of_its_text_that_has_no_written_type() {
        let copied = SyntheticTemplate::ITERATE_COPIED.text();
        let written_by = |text, kind| {
            let template = TemplateFixture::template(text, kind);
            SyntheticTemplate::that_wrote(&template).map(SyntheticTemplate::text)
        };
        let typed = TypeExprKind::Primitive(PrimitiveType::I64);
        assert_eq!(written_by(copied, TypeExprKind::Hole), Some(copied));
        assert_eq!(written_by(copied, typed), None);
        assert_eq!(written_by("{0}.other()", TypeExprKind::Hole), None);
    }
}
