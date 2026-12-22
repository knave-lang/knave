mod module_level_problems;

use std::borrow::Cow;

use super::Expander;
use super::binder_introductions::BinderIntroductions;
use super::context::DefinitionContext;
use super::def_parts::DefParts;
use super::macro_call_lookup::MacroCallLookup;
use super::rest_of_body::RestOfBody;
use super::shape::Shape;
use crate::core::{
    BindingKind, Block, BodyItem, Control, ControlForm, DefinitionForm, Expr, ExprKind,
    ExpressionForm, KernelForm, Namespace,
};
use crate::diagnostic::Diagnostic;
use crate::reader::Form;
use crate::scope::ScopeKind;
use crate::source::Span;
use module_level_problems::ModuleLevelProblems;

impl Expander<'_> {
    pub(super) const DEF_FORM: KernelForm = KernelForm::Definition(DefinitionForm::Def);
    pub(super) const STRUCT_FORM: KernelForm = KernelForm::Definition(DefinitionForm::Struct);
    pub(super) const DO_FORM: KernelForm =
        KernelForm::Expression(ExpressionForm::Control(ControlForm::Do));

    pub(super) fn lower_body(&mut self, mut rest_of_body: RestOfBody) -> Result<Block, Diagnostic> {
        let mut context = DefinitionContext::default();
        let items = self.lower_body_items(&mut rest_of_body, &mut context)?;
        Ok(Block { items })
    }

    pub(super) fn lower_body_items(
        &mut self,
        rest_of_body: &mut RestOfBody,
        context: &mut DefinitionContext,
    ) -> Result<Vec<BodyItem>, Diagnostic> {
        let items = self.lower_each_body_item(rest_of_body, context);
        for binding in rest_of_body.take_failed_bindings() {
            self.tables.globals.forget_failed_definition(binding);
        }
        items
    }

    fn lower_each_body_item(
        &mut self,
        rest_of_body: &mut RestOfBody,
        context: &mut DefinitionContext,
    ) -> Result<Vec<BodyItem>, Diagnostic> {
        let mut items = Vec::new();
        while let Some(form) = rest_of_body.next() {
            let enclosing = self.rejected_definitions.open();
            let item = self.with_fresh_type_note(|expander| {
                expander.lower_body_item(form, rest_of_body, context)
            });
            let rejected = self.rejected_definitions.close(enclosing);
            items.extend(item?);
            items.extend(self.bind_rejected_definitions(rejected, rest_of_body, context));
        }
        Ok(items)
    }

    fn lower_body_item(
        &mut self,
        form: Cow<Form>,
        rest_of_body: &mut RestOfBody,
        context: &mut DefinitionContext,
    ) -> Result<Vec<BodyItem>, Diagnostic> {
        let span = form.span();
        self.declared_definitions.clear();
        match self.expand_body_head(form, context) {
            Ok(form) => Ok(vec![self.lower_body_form(&form, rest_of_body, context)?]),
            Err(diagnostic) => {
                let failure = self.recover(diagnostic, span)?;
                Ok(self.bind_failed_body_names(&failure, rest_of_body, context))
            }
        }
    }

    fn lower_body_form(
        &mut self,
        form: &Form,
        rest_of_body: &mut RestOfBody,
        context: &mut DefinitionContext,
    ) -> Result<BodyItem, Diagnostic> {
        let item = match self.kernel_head(form) {
            Some(kernel @ KernelForm::Local) => {
                self.lower_let(&Shape::new(kernel, form), rest_of_body, context)
            }
            Some(Self::DEF_FORM) => self.lower_misplaced_def(form, rest_of_body, context),
            Some(Self::STRUCT_FORM) => self.lower_misplaced_struct(form, rest_of_body, context),
            Some(Self::DO_FORM) if self.holds_definition(form) => {
                self.lower_spliced_do(form, rest_of_body, context)
            }
            _ => return Ok(BodyItem::Expr(self.lower_recovered(form)?)),
        };
        self.recover_body_item(item, form.span())
    }

    fn expand_body_head<'form>(
        &mut self,
        form: Cow<'form, Form>,
        context: &mut DefinitionContext,
    ) -> Result<Cow<'form, Form>, Diagnostic> {
        if self.macro_head(&form).is_none() {
            return Ok(form);
        }
        self.expand_head(form.into_owned(), Some(context))
            .map(Cow::Owned)
    }

    fn recover_body_item(
        &mut self,
        item: Result<BodyItem, Diagnostic>,
        span: Span,
    ) -> Result<BodyItem, Diagnostic> {
        match item {
            Ok(item) => Ok(item),
            Err(diagnostic) => Ok(BodyItem::Expr(self.recover(diagnostic, span)?)),
        }
    }

    fn lower_let(
        &mut self,
        shape: &Shape,
        rest_of_body: &mut RestOfBody,
        context: &DefinitionContext,
    ) -> Result<BodyItem, Diagnostic> {
        let items = shape.exactly(3)?;
        let value = self.lower_recovered(&items[2])?;
        let scope = self.tables.scopes.fresh(ScopeKind::Local);
        rest_of_body.add_scope(scope);
        let binder = self.lower_binder(&Self::scoped(&items[1], scope), Some(context))?;
        BinderIntroductions::new(
            self.tables.scopes.introductions(),
            &mut self.tables.bindings,
        )
        .note_function(&binder, &items[1], &value);
        Ok(BodyItem::Let(binder, value))
    }

    fn holds_definition(&self, form: &Form) -> bool {
        form.as_list().unwrap_or_default()[1..]
            .iter()
            .any(|item| matches!(self.kernel_head(item), Some(KernelForm::Definition(_))))
    }

    fn lower_spliced_do(
        &mut self,
        form: &Form,
        rest_of_body: &mut RestOfBody,
        context: &mut DefinitionContext,
    ) -> Result<BodyItem, Diagnostic> {
        let forms = &form.as_list().unwrap_or_default()[1..];
        let items = self.lower_body_items(&mut rest_of_body.splice(forms), context)?;
        let block = ExprKind::Control(Control::Block(Block { items }));
        Ok(BodyItem::Expr(Expr::new(block, form.span())))
    }

    pub(super) fn lower_misplaced_def(
        &mut self,
        form: &Form,
        rest_of_body: &mut RestOfBody,
        context: &DefinitionContext,
    ) -> Result<BodyItem, Diagnostic> {
        let misplaced = self.misplaced_definition(Self::DEF_FORM, form.span());
        let Some(DefParts { binder, value }) = DefParts::of(form) else {
            return Err(misplaced);
        };
        self.recovered.keep(misplaced, self.phase)?;
        let scope = self.tables.scopes.fresh(ScopeKind::Local);
        rest_of_body.add_scope(scope);
        let binder = self.lower_binder(&Self::scoped(binder, scope), Some(context))?;
        let value = match value {
            Some(value) => self.lower_misplaced_value(&Self::scoped(value, scope))?,
            None => Self::placeholder(form.span()),
        };
        Ok(BodyItem::Let(binder, value))
    }

    pub(super) fn misplaced_definition(&self, kernel: KernelForm, span: Span) -> Diagnostic {
        let origin = self.tables.macro_origins.calls.introducing_macro(span);
        let written_definer = origin.as_ref().map_or(kernel.name(), |origin| &origin.name);
        ModuleLevelProblems::module_level_only(written_definer, kernel, span)
    }

    fn lower_misplaced_value(&mut self, value: &Form) -> Result<Expr, Diagnostic> {
        if self.is_kernel_form(value, KernelForm::Macro) {
            return Ok(Self::placeholder(value.span()));
        }
        self.lower_recovered(value)
    }

    pub(super) fn lower_misplaced_struct(
        &mut self,
        form: &Form,
        rest_of_body: &mut RestOfBody,
        context: &DefinitionContext,
    ) -> Result<BodyItem, Diagnostic> {
        let misplaced = self.misplaced_definition(Self::STRUCT_FORM, form.span());
        let shape = Shape::new(Self::STRUCT_FORM, form);
        let Some(name) = shape
            .at_least(2)
            .ok()
            .and_then(|items| self.head_name(&shape, &items[1]).ok())
        else {
            return Err(misplaced);
        };
        self.recovered.keep(misplaced, self.phase)?;
        let scope = self.tables.scopes.fresh(ScopeKind::Local);
        rest_of_body.add_scope(scope);
        let module = self
            .current_module
            .expect("a body expands while a module expands");
        let scoped_name = Self::scoped(name, scope);
        self.define_local(
            &scoped_name,
            Namespace::Type,
            BindingKind::Struct(module),
            Some(context),
        )?;
        Ok(BodyItem::Expr(Self::placeholder(form.span())))
    }
}
