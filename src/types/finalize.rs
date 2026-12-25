use rustc_hash::{FxHashMap, FxHashSet};

use super::admissible::Admissible;
use super::definition_records::DefinitionRecords;
use super::enclosing_definition::EnclosingDefinition;
use super::finalizer_sources::FinalizerSources;
use super::finalizer_state::FinalizerState;
use super::literal_fit::LiteralFit;
use super::passing::PassedCallMut;
use super::problems::TypeProblems;
use super::ty::{GenericId, Type, TypeVar};
use super::type_paster::TypePaster;
use super::type_text_writer::TypeTextWriter;
use super::type_variables::TypeVariables;
use super::typed::{LetValue, TypedDefinition, TypedExpr, TypedExprKind, TypedLeaf};
use super::unifier::LiteralKind;
use super::{type_slot::TypeSlot, type_slots::TypeSlots};
use crate::core::{BindingId, Literal, PrimitiveType};
use crate::diagnostic::Diagnostic;
use crate::reader::Number;
use crate::source::Span;

#[derive(Clone, Copy)]
enum OpenSite {
    WrittenValue(Span),
    Elsewhere(Span),
}

impl OpenSite {
    fn span(self) -> Span {
        match self {
            Self::WrittenValue(span) | Self::Elsewhere(span) => span,
        }
    }

    fn of_slot(self, slot: TypeSlot) -> Self {
        match slot {
            TypeSlot::Binder(span) | TypeSlot::LiteralPattern(span) => Self::Elsewhere(span),
            TypeSlot::Value | TypeSlot::WrappedFunction => self,
        }
    }
}

#[derive(Clone, Copy)]
enum Enclosure {
    Form(Span),
    Binder(Span),
    AnnotatedBinder(Span),
}

impl Enclosure {
    fn of_child(parent_span: Span, let_value: Option<LetValue>) -> Self {
        match let_value {
            Some(value) if value.annotated => Self::AnnotatedBinder(value.binder_span),
            Some(value) => Self::Binder(value.binder_span),
            None => Self::Form(parent_span),
        }
    }

    fn site_of(enclosure: Option<Self>, span: Span) -> OpenSite {
        match enclosure {
            Some(Self::AnnotatedBinder(binder_span)) => OpenSite::Elsewhere(binder_span),
            Some(Self::Form(form_span)) if form_span == span => OpenSite::Elsewhere(span),
            Some(Self::Binder(binder_span)) if span.contains(binder_span) => {
                OpenSite::Elsewhere(span)
            }
            _ => OpenSite::WrittenValue(span),
        }
    }
}

pub(super) struct Finalizer<'c> {
    state: FinalizerState<'c>,
    sources: FinalizerSources<'c>,
    reported: FxHashSet<TypeVar>,
    unresolved: Vec<(TypeVar, Diagnostic)>,
    recorded: DefinitionRecords,
    inside_operand: bool,
    enclosure: Option<Enclosure>,
}

impl<'c> Finalizer<'c> {
    pub(super) fn new(state: FinalizerState<'c>, sources: FinalizerSources<'c>) -> Self {
        Self {
            state,
            sources,
            reported: FxHashSet::default(),
            unresolved: Vec::new(),
            recorded: DefinitionRecords::default(),
            inside_operand: false,
            enclosure: None,
        }
    }

    pub(super) fn definitions(
        mut self,
        order: impl Iterator<Item = BindingId>,
        definitions: &mut FxHashMap<BindingId, TypedDefinition>,
    ) {
        for binding in order {
            if let Some(definition) = definitions.get_mut(&binding) {
                self.definition(definition);
                self.defer_unresolved(binding);
            }
        }
        (self.state.open_annotations).note_open_after_finalizer(self.state.unifier);
    }

    fn definition(&mut self, definition: &mut TypedDefinition) {
        self.enclosure = Some(Enclosure::Form(definition.span));
        self.expr(&mut definition.value);
        self.enclosure = None;
        self.finalize_type(
            &mut definition.scheme.body,
            OpenSite::Elsewhere(definition.span),
        );
        let closures = self.recorded.take_closure_types(definition.binding);
        self.state.records.closure_types.extend(closures);
        if self.state.records.holds_infer_forms {
            self.state.records.checking.type_text_walks += 1;
            let enclosing = EnclosingDefinition::new(definition.binding, &definition.scheme);
            self.write_type_texts(&mut definition.value, &enclosing);
            let operands = self.recorded.take_operands();
            self.state
                .records
                .type_texts
                .keep_operands(definition.binding, operands);
        }
    }

    fn defer_unresolved(&mut self, definition: BindingId) {
        for (var, problem) in std::mem::take(&mut self.unresolved) {
            (self.state.open_annotations).defer(definition, vec![var], problem);
        }
    }

    fn write_type_texts(&mut self, expr: &mut TypedExpr, enclosing: &EnclosingDefinition) {
        if let TypedExprKind::Infer(operand) = &mut expr.kind {
            let text = TypeTextWriter::new(&mut self.state, self.sources, enclosing).write(operand);
            self.finalize_operand(operand, enclosing);
            self.recorded.keep_operand(expr.span, operand);
            expr.kind = TypedExprKind::Leaf(TypedLeaf::Literal(Literal::String(text)));
            return;
        }
        for child in expr.children_mut() {
            self.write_type_texts(child, enclosing);
        }
    }

    fn finalize_operand(&mut self, operand: &mut TypedExpr, enclosing: &EnclosingDefinition) {
        self.inside_operand = true;
        self.expr(operand);
        self.inside_operand = false;
        self.write_type_texts(operand, enclosing);
        self.recorded.forget_closures();
    }

    fn expr(&mut self, expr: &mut TypedExpr) {
        let enclosure = self.enclosure;
        let site = Enclosure::site_of(enclosure, expr.span);
        self.report_index_problems(expr);
        if let Some(PassedCallMut { callee, arguments }) = PassedCallMut::of(&mut expr.kind) {
            if self.holds_open_literal(&callee.ty) {
                self.default_literals(&callee.ty, callee.span);
            }
            self.enclosure = Some(Enclosure::Form(expr.span));
            for argument in arguments.iter_mut() {
                self.child(&mut argument.value);
            }
            self.finalize_type(&mut expr.ty, site);
            self.child(callee);
            self.sources
                .view_argument_borrows(self.state.unifier)
                .write_borrows(callee, arguments);
        } else {
            self.children(expr);
            self.finalize_own_types(expr, site);
            (self.sources.impl_selector(self.state.schemes)).record(expr);
        }
        self.enclosure = enclosure;
        if let TypedExprKind::Leaf(TypedLeaf::Literal(Literal::Number(number))) = &expr.kind {
            self.check_range(number, &expr.ty.clone(), expr.span);
        }
    }

    fn holds_open_literal(&self, value: &Type) -> bool {
        match value {
            Type::Var(_) => match self.state.unifier.shallow(value) {
                Type::Var(last) => self.state.unifier.literal_kind(last).is_some(),
                bound => self.holds_open_literal(&bound),
            },
            Type::Named(_, parts) | Type::Function(_, parts, _) => {
                parts.iter().any(|part| self.holds_open_literal(part))
            }
            Type::Ref(_, inner) | Type::Mut(_, inner) => self.holds_open_literal(inner),
            _ => false,
        }
    }

    fn report_index_problems(&mut self, expr: &TypedExpr) {
        let problems = self
            .sources
            .index_checks(&self.state.records.template_borrows)
            .problems(expr);
        self.state.reports.diagnostics.extend(problems);
    }

    fn children(&mut self, expr: &mut TypedExpr) {
        let parent_span = expr.span;
        expr.visit_children_mut(&mut |let_value, child| {
            self.enclosure = Some(Enclosure::of_child(parent_span, let_value));
            self.child(child);
        });
    }

    fn finalize_own_types(&mut self, expr: &mut TypedExpr, site: OpenSite) {
        TypeSlots::of(expr).visit(&mut |slot, ty| self.finalize_type(ty, site.of_slot(slot)));
    }

    fn child(&mut self, expr: &mut TypedExpr) {
        self.expr(expr);
        self.recorded.note_closure(expr);
    }

    fn default_literals(&mut self, ty: &Type, span: Span) {
        for var in TypeVariables::new(self.state.unifier).free_in(ty) {
            if let Some(kind) = self.state.unifier.literal_kind(var) {
                self.default_literal(var, kind, span);
            }
        }
    }

    fn finalize_type(&mut self, ty: &mut Type, site: OpenSite) {
        for var in TypeVariables::new(self.state.unifier).free_in(ty) {
            self.default_var(var, site, ty);
        }
        *ty = self.state.unifier.resolve(ty);
    }

    fn default_var(&mut self, var: TypeVar, site: OpenSite, ty: &Type) {
        match self.state.unifier.literal_kind(var) {
            Some(kind) => self.default_literal(var, kind, site.span()),
            None => self.report_unresolved(var, site, ty),
        }
    }

    fn default_literal(&mut self, var: TypeVar, kind: LiteralKind, span: Span) {
        let default = match kind {
            LiteralKind::Integer => PrimitiveType::I64,
            LiteralKind::Float => PrimitiveType::F64,
        };
        let defaulted = self
            .state
            .unifier
            .unify(&Type::Var(var), &Type::Primitive(default), span);
        debug_assert!(
            defaulted.is_ok(),
            "a literal variable accepts its default type"
        );
    }

    fn report_unresolved(&mut self, var: TypeVar, site: OpenSite, ty: &Type) {
        if !self.inside_operand && self.reported.insert(var) {
            let problem = self.missing_annotation(site, ty);
            self.unresolved.push((var, problem));
        }
    }

    fn missing_annotation(&self, site: OpenSite, ty: &Type) -> Diagnostic {
        match site {
            OpenSite::WrittenValue(span) => {
                let open = self.state.unifier.resolve(ty);
                let open_type =
                    TypePaster::paste(&self.sources.display(self.state.generics), &open);
                TypeProblems::cannot_infer_value(&open_type, span)
            }
            OpenSite::Elsewhere(span) => TypeProblems::cannot_infer(span),
        }
    }

    fn check_range(&mut self, number: &Number, ty: &Type, span: Span) {
        match ty {
            _ if !LiteralFit::is_representable(number.value()) => {
                let widest = PrimitiveType::F64.names().shown();
                let diagnostic = TypeProblems::out_of_range(number.text(), widest, span);
                self.state.reports.diagnostics.push(diagnostic);
            }
            Type::Generic(generic) if self.state.generics.literal(*generic).is_none() => {
                self.check_generic_literal(number, *generic, span);
            }
            Type::Primitive(primitive) if !LiteralFit::fits(number.value(), ty) => {
                let diagnostic =
                    TypeProblems::out_of_range(number.text(), primitive.names().shown(), span);
                self.state.reports.diagnostics.push(diagnostic);
            }
            _ => {}
        }
    }

    fn check_generic_literal(&mut self, number: &Number, generic: GenericId, span: Span) {
        let display = self.sources.display(self.state.generics);
        let parameter = display.show(&Type::Generic(generic));
        let diagnostic = match self
            .sources
            .admissible_types(self.state.generics)
            .of(generic)
        {
            Admissible::Unbounded => Some(TypeProblems::literal_of_any_type(
                number.text(),
                &parameter,
                span,
            )),
            Admissible::Open(types) | Admissible::Closed(types) => types
                .iter()
                .find(|candidate| !LiteralFit::fits(number.value(), candidate))
                .map(|misfit| {
                    let names: Vec<String> = types
                        .iter()
                        .map(|candidate| display.show(candidate))
                        .collect();
                    TypeProblems::literal_misfit(
                        number.text(),
                        &parameter,
                        &display.show(misfit),
                        &names,
                        span,
                    )
                }),
        };
        if let Some(diagnostic) = diagnostic {
            self.state.reports.diagnostics.push(diagnostic);
        }
    }
}
