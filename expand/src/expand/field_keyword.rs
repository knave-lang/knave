mod field_labels;

use std::rc::Rc;

use super::Expander;
use super::form_records::reach_record::Used;
use super::problems::ExpandProblems;
use crate::core::{
    Binder, BindingInfo, BindingKind, Block, BodyItem, Expr, ExprKind, FieldLabel, Keyword, Lambda,
    LambdaOrigin, Leaf, StructExpr,
};
use crate::diagnostic::Diagnostic;
use crate::reader::Form;
use crate::source::Span;
use field_labels::FieldLabels;

impl Expander<'_> {
    const FIELD_READER_PARAMETER: &'static str = "value";

    pub(super) fn lower_field_keyword_call(
        &mut self,
        form: &Form,
        label: FieldLabel,
    ) -> Result<Expr, Diagnostic> {
        let items = form.as_list().unwrap_or_default();
        let [_, value] = items else {
            return Err(Self::field_keyword_arity(form, items));
        };
        let value = self.lower_recovered(value)?;
        Ok(self.field_read(value, label, form.span()))
    }

    pub(super) fn lower_field_reader(&mut self, label: FieldLabel) -> ExprKind {
        let span = label.span;
        let parameter = self.tables.bindings.add(BindingInfo::new(
            Self::FIELD_READER_PARAMETER.into(),
            BindingKind::Local,
            Some(span),
        ));
        let value = Expr::new(ExprKind::Leaf(Leaf::Var(parameter)), span);
        let read = self.field_read(value, label.clone(), span);
        let parameters = vec![Binder {
            binding: parameter,
            annotation: None,
            span,
        }];
        let body = Block {
            items: vec![BodyItem::Expr(read)],
        };
        ExprKind::Fn(Rc::new(Lambda {
            origin: LambdaOrigin::FieldKeyword(label),
            ..Lambda::new(parameters, body)
        }))
    }

    pub(super) fn reject_keyword_binder(name: &str, span: Span) -> Result<(), Diagnostic> {
        match Keyword::field_name(name) {
            Some(_) => Err(ExpandProblems::keyword_binder(span)),
            None => Ok(()),
        }
    }

    pub(super) fn written_field_keyword(form: &Form) -> Option<&str> {
        Keyword::field_name(form.as_symbol()?.name())
    }

    fn field_keyword_arity(form: &Form, items: &[Form]) -> Diagnostic {
        let keyword = items[0].to_string();
        match items.get(2) {
            Some(extra) => ExpandProblems::extra_field_keyword_value(&keyword, extra.span()),
            None => ExpandProblems::missing_field_keyword_value(&keyword, form.span()),
        }
    }

    pub(super) fn field_labels(&self) -> FieldLabels<'_> {
        FieldLabels::new(&self.modules, self.current_module)
    }

    fn field_read(&mut self, value: Expr, label: FieldLabel, span: Span) -> Expr {
        self.records.reach.note(Used::Field(&label.name));
        Expr::new(
            ExprKind::Struct(StructExpr::Field(Box::new(value), label)),
            span,
        )
    }
}
