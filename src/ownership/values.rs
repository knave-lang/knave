mod function_matcher;
mod function_parameter;
mod function_receivers;
mod function_results;
mod function_uses;
mod kept_functions;
mod kept_parameters;
mod lost_change;
mod matched_function;
mod released_parameters;
mod value_place;
mod value_site;

use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};

use super::copied_reads::CopiedMutReads;
use super::function_value::FunctionParts;
use super::function_values::FunctionValues;
use super::parameter_adjustments::{Adjustment, ParameterAdjustments};
use super::problems::OwnershipProblems;
use crate::core::{BindingArena, BindingId, FieldLabel};
use crate::diagnostic::Diagnostic;
use crate::types::{
    AccessPath, CopyRules, GenericId, GenericParam, PassedCallMut, SpelledApart, Type,
    TypeDeclarations, TypeDisplay, TypedArgument, TypedBinder, TypedBlock, TypedBodyItem,
    TypedControl, TypedDefinition, TypedExpr, TypedExprKind, TypedModule, TypedProgram,
    TypedStructExpr,
};

use function_matcher::FunctionMatcher;
use function_results::FunctionResults;
use kept_functions::KeptFunctions;
use lost_change::LostChange;
use matched_function::{FunctionFit, MatchedFunction};
use released_parameters::ReleasedParameters;
use value_place::ValuePlace;
use value_site::ValueSite;

pub struct FunctionValueModes<'a> {
    types: &'a TypeDeclarations,
    generics: &'a FxHashMap<GenericId, GenericParam>,
    bindings: &'a mut BindingArena,
    copied_reads: &'a CopiedMutReads,
    kept: KeptFunctions<'a>,
    function_params: &'a FxHashMap<BindingId, Vec<Type>>,
    matcher: FunctionMatcher<'a>,
    diagnostics: Vec<Diagnostic>,
}

impl<'a> FunctionValueModes<'a> {
    pub fn apply(
        program: &mut TypedProgram,
        function_params: &FxHashMap<BindingId, Vec<Type>>,
        copied_reads: &CopiedMutReads,
    ) -> Vec<Diagnostic> {
        let released = ReleasedParameters::of(program, function_params);
        let copy = CopyRules::new(&program.declarations, &program.generics);
        let kept = KeptFunctions::of(&program.modules, &program.template_borrows);
        let types = program.declarations.types();
        let mut values = FunctionValueModes {
            types,
            generics: &program.generics,
            bindings: &mut program.bindings,
            copied_reads,
            kept,
            function_params,
            matcher: FunctionMatcher::new(
                FunctionValues::new(function_params, &program.template_borrows),
                ParameterAdjustments::new(copy, types),
                FunctionResults::new(types, released),
            ),
            diagnostics: Vec::new(),
        };
        let replaced = program.ownership.field_copies.checked().readers();
        values.modules(&mut program.modules, &replaced);
        values.diagnostics
    }

    fn modules(&mut self, modules: &mut [TypedModule], replaced: &FxHashSet<BindingId>) {
        for definition in modules
            .iter_mut()
            .flat_map(|module| module.definitions.iter_mut())
            .filter(|definition| !replaced.contains(&definition.binding))
        {
            self.definition(definition);
        }
    }

    fn definition(&mut self, definition: &mut TypedDefinition) {
        let current = self.function_params.get(&definition.binding);
        self.expr(&mut definition.value, current.map(Vec::as_slice));
    }

    fn expr(&mut self, expr: &mut TypedExpr, current: Option<&[Type]>) {
        if matches!(expr.kind, TypedExprKind::Leaf(_)) {
            self.stored(expr);
            return;
        }
        let ty = expr.ty.clone();
        let places = self.kept.argument_places(expr);
        if let Some(PassedCallMut { callee, arguments }) = PassedCallMut::of(&mut expr.kind) {
            self.lend_views_to(callee);
            let expected = self.matcher.expected_params(callee);
            self.arguments(arguments, expected.as_deref(), &places, current);
            if !matches!(callee.kind, TypedExprKind::Leaf(_)) {
                self.expr(callee, current);
            }
            return;
        }
        match &mut expr.kind {
            TypedExprKind::Control(control) => self.control(control, current),
            other => self.nested_expr(other, &ty, current),
        }
    }

    fn lend_views_to(&self, callee: &mut TypedExpr) {
        if self.kept.are_called_by(callee)
            && let Some(lent) = self.matcher.with_lent_views(&callee.ty)
        {
            callee.ty = lent;
        }
    }

    fn nested_expr(&mut self, kind: &mut TypedExprKind, ty: &Type, current: Option<&[Type]>) {
        match kind {
            TypedExprKind::Recur(arguments) => {
                let places = vec![ValuePlace::unsure(ValueSite::Argument); arguments.len()];
                self.arguments(arguments, current, &places, current)
            }
            TypedExprKind::Struct(structure) => self.structure(structure, ty, current),
            TypedExprKind::Variant(_, arguments, _) => self.expressions(arguments, current),
            TypedExprKind::Assoc(value, path, item) => self.assoc(value, path, item, current),
            TypedExprKind::TraitObject(value, _) => self.expr(value, current),
            _ => self.value_kind(kind, current),
        }
    }

    fn value_kind(&mut self, kind: &mut TypedExprKind, current: Option<&[Type]>) {
        match kind {
            TypedExprKind::Try { value, .. }
            | TypedExprKind::Borrow(_, value)
            | TypedExprKind::Deref(value) => self.expr(value, current),
            TypedExprKind::Fn(lambda) => {
                let lambda = Rc::make_mut(lambda);
                let params: Vec<Type> =
                    lambda.params.iter().map(|param| param.ty.clone()).collect();
                self.block(&mut lambda.body, Some(&params));
            }
            _ => {}
        }
    }

    fn expressions(&mut self, arguments: &mut [TypedExpr], current: Option<&[Type]>) {
        for argument in arguments {
            self.expr(argument, current);
        }
    }

    fn assoc(
        &mut self,
        value: &mut TypedExpr,
        path: &mut AccessPath<TypedExpr>,
        item: &mut TypedExpr,
        current: Option<&[Type]>,
    ) {
        self.expr(value, current);
        path.keys_mut().for_each(|key| self.expr(key, current));
        self.expr(item, current);
    }

    fn control(&mut self, control: &mut TypedControl, current: Option<&[Type]>) {
        match control {
            TypedControl::Block(block) => self.block(block, current),
            TypedControl::If(test, then, otherwise) => {
                self.expr(test, current);
                self.expr(then, current);
                self.expr(otherwise, current);
            }
            TypedControl::Match(matched) => {
                self.expr(&mut matched.value, current);
                for arm in &mut matched.arms {
                    self.block(&mut arm.body, current);
                }
            }
        }
    }

    fn structure(&mut self, structure: &mut TypedStructExpr, ty: &Type, current: Option<&[Type]>) {
        match structure {
            TypedStructExpr::Field(value, _) => self.expr(value, current),
            TypedStructExpr::New(binding, fields) => {
                self.fields(*binding, fields, ty, current);
            }
            TypedStructExpr::Update(binding, base, fields) => {
                self.expr(base, current);
                self.fields(*binding, fields, ty, current);
            }
        }
    }

    fn fields(
        &mut self,
        binding: BindingId,
        fields: &mut [(FieldLabel, TypedExpr)],
        ty: &Type,
        current: Option<&[Type]>,
    ) {
        let field_types = self.field_types(binding, ty);
        for (label, value) in fields {
            self.field(&field_types, label, value, current);
        }
    }

    fn field(
        &mut self,
        field_types: &[(std::rc::Rc<str>, Type)],
        label: &FieldLabel,
        value: &mut TypedExpr,
        current: Option<&[Type]>,
    ) {
        let (_, expected) = field_types
            .iter()
            .find(|(name, _)| name.as_ref() == label.name.as_ref())
            .expect("the type checker checked every field");
        let expected = expected.clone();
        let place = ValuePlace::keeping(ValueSite::Field(Rc::clone(&label.name)));
        if !self.compare(value, &expected, place) {
            self.expr(value, current);
        }
    }

    fn block(&mut self, block: &mut TypedBlock, current: Option<&[Type]>) {
        let mut items = block.items.as_mut_slice();
        while let Some((item, after)) = items.split_first_mut() {
            match item {
                TypedBodyItem::Let(binder, value) => {
                    if !self.let_function(binder, value, after) {
                        self.expr(value, current);
                    }
                }
                TypedBodyItem::Expr(expr) => self.expr(expr, current),
            }
            items = after;
        }
    }

    fn let_function(
        &mut self,
        binder: &TypedBinder,
        value: &mut TypedExpr,
        after: &[TypedBodyItem],
    ) -> bool {
        if value.function_value().is_none() {
            return false;
        }
        let place = self.kept.let_place(binder, after);
        if place.keeps_the_function() && self.matcher.can_write_the_type_of(value) {
            self.kept.keep_in(binder.binding);
        }
        self.compare(value, &binder.ty, place)
    }

    fn arguments(
        &mut self,
        arguments: &mut [TypedArgument],
        expected: Option<&[Type]>,
        places: &[ValuePlace],
        current: Option<&[Type]>,
    ) {
        for (position, argument) in arguments.iter_mut().enumerate() {
            let handled = expected
                .and_then(|parameters| parameters.get(position))
                .zip(places.get(position))
                .is_some_and(|(expected, place)| {
                    self.compare(&mut argument.value, expected, place.clone())
                });
            if !handled {
                self.expr(&mut argument.value, current);
            }
        }
    }

    fn field_types(&self, binding: BindingId, ty: &Type) -> Vec<(std::rc::Rc<str>, Type)> {
        let definition = self
            .types
            .structs()
            .get(binding)
            .expect("the type checker checked every struct");
        let empty: &[Type] = &[];
        let arguments = match ty {
            Type::Named(_, arguments) => arguments.as_slice(),
            _ => empty,
        };
        definition.instantiated_fields(arguments)
    }

    fn compare(&mut self, value: &mut TypedExpr, expected: &Type, place: ValuePlace) -> bool {
        let Some(matched) = self.matcher.matched_in(&place, value, expected) else {
            return false;
        };
        match matched.fit() {
            FunctionFit::Exact => {
                if matches!(value.kind, TypedExprKind::Fn(_)) {
                    *value = matched.parts().value(value.span);
                }
                false
            }
            FunctionFit::Wrapped(adjustments) => {
                match (self.copied_reads).lost_change(matched.parts().binding(), adjustments) {
                    Some(lost) => {
                        let lost = LostChange::new(&matched, lost, place.into_site());
                        self.changing_value(value, lost)
                    }
                    None => *value = matched.wrapped(adjustments, self.bindings, value.span),
                }
                true
            }
            FunctionFit::Mismatch(parameter) => {
                matched.reports_mismatch() && self.mismatch(value, &matched, *parameter)
            }
        }
    }

    fn stored(&mut self, value: &mut TypedExpr) {
        let Some(matched) = self.matcher.matched_alone(value) else {
            return;
        };
        let FunctionFit::Wrapped(adjustments) = matched.fit() else {
            return;
        };
        if self.loses_by_a_wrapper(matched.parts(), adjustments) {
            *value = matched.parts().value(value.span);
        } else {
            *value = matched.wrapped(adjustments, self.bindings, value.span);
        }
    }

    fn loses_by_a_wrapper(&self, parts: &FunctionParts, adjustments: &[Adjustment]) -> bool {
        self.matcher.may_return_its_parameter(parts)
            || self
                .copied_reads
                .lost_change(parts.binding(), adjustments)
                .is_some()
    }

    fn mismatch(
        &mut self,
        value: &mut TypedExpr,
        matched: &MatchedFunction,
        parameter: usize,
    ) -> bool {
        let actual = matched.parts();
        let (expected, found) = SpelledApart::new(TypeDisplay::new(self.bindings, self.generics))
            .pair(matched.expected(), &actual.ty());
        self.diagnostics
            .push(OwnershipProblems::function_value_mismatch(
                &expected, &found, value.span, parameter,
            ));
        *value = actual.value(value.span);
        true
    }

    fn changing_value(&mut self, value: &mut TypedExpr, lost: LostChange) {
        let display = TypeDisplay::new(self.bindings, self.generics);
        self.diagnostics
            .push(lost.diagnostic(value.span, self.bindings, display));
        *value = lost.function().value(value.span);
    }
}
