mod generic_text_views;
mod lent_text;
mod text_view_problems;
mod text_view_row;

use std::rc::Rc;

use crate::core::{RustTemplate, TextOrigin};
use crate::diagnostic::Diagnostic;
use crate::types::ty::Type;
pub use generic_text_views::GenericTextViews;
use lent_text::LentText;
use text_view_problems::TextViewProblems;
pub use text_view_row::TextViewRow;

#[derive(Default)]
pub struct TextViews {
    rows: Vec<TextViewRow>,
}

impl TextViews {
    pub fn templates(&self) -> impl Iterator<Item = &RustTemplate> {
        self.rows.iter().map(|row| row.template.as_ref())
    }

    pub(in crate::types) fn add(&mut self, mut row: TextViewRow) -> Result<(), Diagnostic> {
        row.lent = row.lent.without_written_lifetimes();
        if !LentText::new(&row.lent).has_a_view() {
            return Err(TextViewProblems::no_lent_text(row.lent_span));
        }
        if let Some(first) = self.rows.iter().find(|first| first.lent == row.lent) {
            return Err(TextViewProblems::second_row(row.span, first.span));
        }
        self.rows.push(row);
        Ok(())
    }

    pub(in crate::types) fn template_viewing(&self, lent: &Type) -> Option<&Rc<RustTemplate>> {
        self.viewing(lent).map(TextViewRow::template)
    }

    pub fn viewing(&self, lent: &Type) -> Option<&TextViewRow> {
        let lent = lent.without_written_lifetimes();
        self.rows.iter().find(|row| row.lent == lent)
    }

    pub fn view_owned_text(&self, template: &RustTemplate) -> bool {
        self.rows_of(template).any(TextViewRow::lends_owned_text)
    }

    pub fn rows_of<'v>(
        &'v self,
        template: &'v RustTemplate,
    ) -> impl Iterator<Item = &'v TextViewRow> {
        (self.rows.iter()).filter(|row| row.template.template == template.template)
    }

    pub fn over_generic_text(&self) -> GenericTextViews<'_> {
        GenericTextViews::new(&self.rows)
    }

    pub fn embeds_view(&self, lent: &Type, template: &Rc<RustTemplate>) -> bool {
        template.origin == TextOrigin::Embedded
            && (self.template_viewing(lent)).is_some_and(|view| Rc::ptr_eq(view, template))
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::{TextViewRow, TextViews};
    use crate::core::{
        BindingId, ClosureKind, PrimitiveType, RustTemplate, TextOrigin, TypeExpr, TypeExprKind,
    };
    use crate::source::{SourceId, Span};
    use crate::types::ty::{Lifetime, Scheme, Type};

    struct TextViewFixture;

    impl TextViewFixture {
        fn lent_text_with_a_written_lifetime() -> Type {
            let lifetime = Lifetime::written(BindingId::from_index(0));
            Type::Ref(lifetime, Box::new(Self::text()))
        }

        fn lent_text() -> Type {
            Type::shared(Self::text())
        }

        fn text() -> Type {
            Type::Primitive(PrimitiveType::String)
        }

        fn row(lent: Type) -> TextViewRow {
            Self::row_of(lent, TextOrigin::Written)
        }

        fn row_of(lent: Type, origin: TextOrigin) -> TextViewRow {
            let span = Span::new(SourceId::new(0), 0..0);
            let view = Type::str_ref();
            let scheme = Scheme {
                lifetimes: Vec::new(),
                params: Vec::new(),
                body: Type::Function(ClosureKind::Fn, vec![lent], Box::new(view)),
            };
            let template = Rc::new(RustTemplate {
                template: Rc::from("{0}.as_str()"),
                type_expr: TypeExpr::new(TypeExprKind::Hole, span),
                clauses: Vec::new(),
                lent: None,
                native: None,
                origin,
            });
            TextViewRow::new(scheme, template, (span, span))
        }
    }

    #[test]
    fn a_row_with_a_written_lifetime_views_lent_text() {
        let mut views = TextViews::default();
        let row = TextViewFixture::row(TextViewFixture::lent_text_with_a_written_lifetime());
        views.add(row).expect("the row views lent text");
        assert!(
            views
                .template_viewing(&TextViewFixture::lent_text())
                .is_some()
        );
    }

    #[test]
    fn a_row_views_lent_text_as_the_one_type_argument_of_a_type() {
        let mut views = TextViews::default();
        let wrapper = BindingId::from_index(1);
        let option = Type::Named(wrapper, vec![TextViewFixture::lent_text()]);
        let pair = Type::Named(wrapper, vec![TextViewFixture::lent_text(); 2]);
        let nested = Type::Named(wrapper, vec![option.clone()]);
        assert!(views.add(TextViewFixture::row(pair)).is_err());
        assert!(views.add(TextViewFixture::row(nested)).is_err());
        views
            .add(TextViewFixture::row(option.clone()))
            .expect("the row views an option");
        assert!(views.viewing(&option).is_some());
    }

    #[test]
    fn only_the_template_of_an_embedded_row_is_an_embedded_view() {
        let embeds = |origin| {
            let lent = TextViewFixture::lent_text();
            let mut views = TextViews::default();
            let row = TextViewFixture::row_of(lent.clone(), origin);
            let template = Rc::clone(row.template());
            views.add(row).expect("the row views lent text");
            let copy = Rc::new((*template).clone());
            [&template, &copy].map(|template| views.embeds_view(&lent, template))
        };
        assert_eq!(embeds(TextOrigin::Embedded), [true, false]);
        assert_eq!(embeds(TextOrigin::Written), [false, false]);
    }

    #[test]
    fn a_row_with_a_written_lifetime_repeats_a_row_without_one() {
        let mut views = TextViews::default();
        let first = TextViewFixture::row(TextViewFixture::lent_text());
        views.add(first).expect("the first row views lent text");
        let second = TextViewFixture::row(TextViewFixture::lent_text_with_a_written_lifetime());
        assert!(views.add(second).is_err());
    }
}
