use std::rc::Rc;

use crate::core::{
    BindingId, BindingKind, FieldLabel, Literal, Namespace, Pattern, PatternArguments, PatternKind,
    PatternPart, VariantInfo,
};
use crate::diagnostic::Diagnostic;
use crate::expand::Expander;
use crate::expand::expression::pattern_heads::PatternHeads;
use crate::expand::form_records::reach_record::{MatchedName, NameMeaning, Used};
use crate::expand::problems::ExpandProblems;
use crate::reader::{Form, FormKind, Symbol};
use crate::source::Span;

pub(in crate::expand) struct PatternLowering<'e, 'x> {
    expander: &'e mut Expander<'x>,
}

impl<'e, 'x> PatternLowering<'e, 'x> {
    pub(super) fn new(expander: &'e mut Expander<'x>) -> Self {
        Self { expander }
    }

    pub(super) fn lower(&mut self, form: &Form) -> Result<Pattern, Diagnostic> {
        let span = form.span();
        let kind = match form.kind() {
            FormKind::Symbol(symbol) => self.lower_symbol_pattern(form, symbol)?,
            FormKind::List(items) => self.lower_list_pattern(items, span)?,
            FormKind::Number(number) => PatternKind::Literal(Literal::Number(number.clone())),
            FormKind::String(text) => PatternKind::Literal(Literal::String(Rc::clone(text))),
        };
        Ok(Pattern::new(kind, span))
    }

    fn lower_symbol_pattern(
        &mut self,
        form: &Form,
        symbol: &Symbol,
    ) -> Result<PatternKind, Diagnostic> {
        if symbol.name() == "_" {
            return Ok(PatternKind::Wildcard);
        }
        if let Some(kind) = self.named_symbol_pattern(form, symbol)? {
            return Ok(kind);
        }
        let is_bare = |info: VariantInfo| info.arity == 0;
        let candidates = (self.expander.bindings()).resolve_variants_ending_in(symbol, is_bare);
        let outer = (!candidates.is_empty())
            .then(|| self.expander.try_resolve_use(symbol, Namespace::Value))
            .flatten();
        let binding =
            (self.expander).define_local(form, Namespace::Value, BindingKind::Local, None)?;
        self.note_name(symbol, NameMeaning::of_binder(symbol.name(), binding));
        if candidates.is_empty() {
            return Ok(PatternKind::Bind(binding));
        }
        Ok(PatternKind::BareName {
            name: symbol.shared_name(),
            binding,
            candidates,
            outer,
        })
    }

    fn named_symbol_pattern(
        &self,
        form: &Form,
        symbol: &Symbol,
    ) -> Result<Option<PatternKind>, Diagnostic> {
        let lookup = self.expander.bindings().lookup(symbol, Namespace::Value);
        if self
            .expander
            .tables
            .globals
            .failed_macro_use(&lookup)
            .is_some()
        {
            return Ok(None);
        }
        let pattern = |binding| match self.expander.kind(binding) {
            BindingKind::Boolean(value) => Ok(Some(PatternKind::Literal(Literal::Bool(value)))),
            BindingKind::Variant(_, info) if info.arity == 0 => Ok(Some(PatternKind::Variant(
                binding,
                PatternArguments::default(),
            ))),
            BindingKind::Variant(_, _) => Err(ExpandProblems::not_a_pattern(form.span())),
            _ => Ok(None),
        };
        lookup
            .bound_then(|binding| pattern(binding).transpose())
            .transpose()
    }

    fn lower_list_pattern(
        &mut self,
        items: &[Form],
        span: Span,
    ) -> Result<PatternKind, Diagnostic> {
        let Some(head) = items.first().and_then(Form::as_symbol) else {
            return Err(ExpandProblems::not_a_pattern(span));
        };
        let heads = PatternHeads::new(self.expander);
        if let Some(binding) = heads.variant(head) {
            return self.variant_pattern(binding, &items[1..]);
        }
        if let Some(binding) = heads.structure(head) {
            return self.struct_pattern(binding, &items[1..]);
        }
        self.short_variant_pattern(head, &items[1..], span)
    }

    fn variant_pattern(
        &mut self,
        binding: BindingId,
        arguments: &[Form],
    ) -> Result<PatternKind, Diagnostic> {
        Ok(PatternKind::Variant(
            binding,
            self.lower_pattern_arguments(arguments)?,
        ))
    }

    fn struct_pattern(
        &mut self,
        binding: BindingId,
        arguments: &[Form],
    ) -> Result<PatternKind, Diagnostic> {
        Ok(PatternKind::Struct(
            binding,
            self.lower_pattern_arguments(arguments)?,
        ))
    }

    fn short_variant_pattern(
        &mut self,
        head: &Symbol,
        arguments: &[Form],
        span: Span,
    ) -> Result<PatternKind, Diagnostic> {
        let candidates = (self.expander.bindings()).resolve_variants_ending_in(head, |_| true);
        if candidates.is_empty() {
            self.note_name(head, NameMeaning::Unfound);
            return Err(ExpandProblems::not_a_pattern(span));
        }
        self.note_name(head, NameMeaning::Case);
        Ok(PatternKind::ShortVariant {
            name: head.shared_name(),
            candidates,
            arguments: self.lower_pattern_arguments(arguments)?,
        })
    }

    fn note_name(&mut self, symbol: &Symbol, meaning: NameMeaning) {
        if self.is_written_in_current_module(symbol) {
            self.expander
                .records
                .reach
                .note(Used::InPattern(MatchedName {
                    name: symbol.shared_name(),
                    meaning,
                }));
        }
    }

    fn is_written_in_current_module(&self, symbol: &Symbol) -> bool {
        let module = self.expander.current_module;
        module.is_some_and(|module| {
            let record = self.expander.modules.get(module);
            record.scopes().are_on(symbol)
        })
    }

    fn lower_pattern_arguments(&mut self, forms: &[Form]) -> Result<PatternArguments, Diagnostic> {
        let mut parts = Vec::with_capacity(forms.len());
        let mut remaining = forms;
        while let Some((form, rest)) = remaining.split_first() {
            let (part, after) = match self.expander.field_labels().keyword(form) {
                Some(label) => self.lower_labeled_part(label, rest)?,
                None => (PatternPart::Positional(self.lower(form)?), rest),
            };
            parts.push(part);
            remaining = after;
        }
        Ok(PatternArguments { parts })
    }

    fn lower_labeled_part<'f>(
        &mut self,
        label: FieldLabel,
        rest: &'f [Form],
    ) -> Result<(PatternPart, &'f [Form]), Diagnostic> {
        match rest.split_first() {
            Some((pattern, after)) if Expander::written_field_keyword(pattern).is_none() => {
                let pattern = self.lower(pattern)?;
                Ok((PatternPart::Labeled(label, Some(pattern)), after))
            }
            _ => Ok((PatternPart::Labeled(label, None), rest)),
        }
    }
}
