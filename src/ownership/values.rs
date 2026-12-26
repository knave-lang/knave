mod lost_change;
mod released_parameters;
mod value_site;

use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::constructor_fields::ConstructorFields;
use super::copied_reads::{ChangedCopy, CopiedMutReads};
use super::function_value::FunctionParts;
use super::function_values::FunctionValues;
use super::parameter_adjustments::{Adjustment, ParameterAdjustments};
use super::problems::OwnershipProblems;
use crate::core::{BindingArena, BindingId, FieldLabel};
use crate::diagnostic::Diagnostic;
use crate::types::{
    CopyRules, FunctionValueWrapper, PassedCallMut, SpelledApart, Type, TypeDisplay, TypedArgument,
    TypedBlock, TypedBodyItem, TypedControl, TypedDefinition, TypedExpr, TypedExprKind, TypedLeaf,
    TypedModule, TypedProgram, TypedStructExpr,
};

use lost_change::LostChange;
use released_parameters::ReleasedParameters;
use value_site::ValueSite;

pub struct FunctionValueModes<'a> {
    program: &'a TypedProgram,
    bindings: &'a mut BindingArena,
    copied_reads: &'a CopiedMutReads,
    constructor_fields: ConstructorFields,
    function_values: FunctionValues<'a>,
    adjustments: ParameterAdjustments<'a>,
    released: ReleasedParameters,
    diagnostics: Vec<Diagnostic>,
}

impl<'a> FunctionValueModes<'a> {
    pub fn apply(
        program: &mut TypedProgram,
        function_params: &FxHashMap<BindingId, Vec<Type>>,
        copied_reads: &CopiedMutReads,
    ) -> Vec<Diagnostic> {
        let released = ReleasedParameters::of(program, function_params);
        let mut modules = std::mem::take(&mut program.modules);
        let mut bindings = std::mem::take(&mut program.bindings);
        let constructor_fields = ConstructorFields::of(&modules);
        let mut values = FunctionValueModes {
            program,
            bindings: &mut bindings,
            copied_reads,
            constructor_fields,
            function_values: FunctionValues::new(function_params, &program.template_borrows),
            adjustments: ParameterAdjustments::new(
                CopyRules::new(&program.declarations, &program.generics),
                program.declarations.types(),
            ),
            released,
            diagnostics: Vec::new(),
        };
        values.modules(&mut modules);
        let diagnostics = values.diagnostics;
        program.modules = modules;
        program.bindings = bindings;
        diagnostics
    }

    fn modules(&mut self, modules: &mut [TypedModule]) {
        let replaced = self.program.ownership.field_copies.checked().readers();
        for definition in modules
            .iter_mut()
            .flat_map(|module| module.definitions.iter_mut())
            .filter(|definition| !replaced.contains(&definition.binding))
        {
            self.definition(definition);
        }
    }

    fn definition(&mut self, definition: &mut TypedDefinition) {
        let current = self
            .function_values
            .declared_params(definition.binding)
            .map(<[Type]>::to_vec);
        self.expr(&mut definition.value, current.as_deref());
    }

    fn expr(&mut self, expr: &mut TypedExpr, current: Option<&[Type]>) {
        if matches!(expr.kind, TypedExprKind::Leaf(_)) {
            self.stored(expr);
            return;
        }
        let ty = expr.ty.clone();
        if let Some(PassedCallMut { callee, arguments }) = PassedCallMut::of(&mut expr.kind) {
            let expected = self.expected_params(callee);
            let sites = self.argument_sites(callee, arguments.len());
            self.arguments(arguments, expected.as_deref(), &sites, current);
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

    fn nested_expr(&mut self, kind: &mut TypedExprKind, ty: &Type, current: Option<&[Type]>) {
        match kind {
            TypedExprKind::Recur(arguments) => {
                let sites = vec![ValueSite::Argument; arguments.len()];
                self.arguments(arguments, current, &sites, current)
            }
            TypedExprKind::Struct(structure) => self.structure(structure, ty, current),
            TypedExprKind::Variant(_, arguments, _) => self.expressions(arguments, current),
            TypedExprKind::Assoc(value, keys, item) => self.assoc(value, keys, item, current),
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
        keys: &mut [TypedExpr],
        item: &mut TypedExpr,
        current: Option<&[Type]>,
    ) {
        self.expr(value, current);
        self.expressions(keys, current);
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
        if !self.compare(value, &expected, ValueSite::Field(Rc::clone(&label.name))) {
            self.expr(value, current);
        }
    }

    fn block(&mut self, block: &mut TypedBlock, current: Option<&[Type]>) {
        for item in &mut block.items {
            match item {
                TypedBodyItem::Let(binder, value) => {
                    let expected = binder.ty.clone();
                    if !self.compare(value, &expected, ValueSite::Local(binder.binding)) {
                        self.expr(value, current);
                    }
                }
                TypedBodyItem::Expr(expr) => self.expr(expr, current),
            }
        }
    }

    fn argument_sites(&self, callee: &TypedExpr, count: usize) -> Vec<ValueSite> {
        (0..count)
            .map(|position| ValueSite::of_argument(&self.constructor_fields, callee, position))
            .collect()
    }

    fn arguments(
        &mut self,
        arguments: &mut [TypedArgument],
        expected: Option<&[Type]>,
        sites: &[ValueSite],
        current: Option<&[Type]>,
    ) {
        for (position, argument) in arguments.iter_mut().enumerate() {
            let handled = expected
                .and_then(|parameters| parameters.get(position))
                .is_some_and(|expected| {
                    self.compare(&mut argument.value, expected, sites[position].clone())
                });
            if !handled {
                self.expr(&mut argument.value, current);
            }
        }
    }

    fn expected_params(&self, callee: &TypedExpr) -> Option<Vec<Type>> {
        let Type::Function(_, parameters, _) = &callee.ty else {
            return None;
        };
        let used = match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(binding, _)) => {
                self.function_values.used_params(*binding, parameters)
            }
            _ => None,
        };
        Some(used.unwrap_or_else(|| parameters.clone()))
    }

    fn field_types(&self, binding: BindingId, ty: &Type) -> Vec<(std::rc::Rc<str>, Type)> {
        let definition = self
            .program
            .declarations
            .types()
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

    fn compare(&mut self, value: &mut TypedExpr, expected: &Type, site: ValueSite) -> bool {
        let Some(function) = self.function_values.recognize(value) else {
            return false;
        };
        let Some(expected) = &self.adjustments.with_lent_views(expected) else {
            return false;
        };
        let expected_parameters = expected.parameters().unwrap_or_default();
        let parts = function.parts();
        let adjustments = match self
            .adjustments
            .of_each(expected_parameters, &parts.parameters)
        {
            Ok(adjustments) => adjustments,
            Err(parameter) => {
                return function.reports_mismatch()
                    && self.mismatch(value, parts, expected, parameter);
            }
        };
        if let Some((position, changed)) = self.lost_change(parts.binding, &adjustments) {
            let lost = LostChange {
                function: parts,
                expected_parameters,
                position,
                changed,
                site,
            };
            return self.changing_value(value, lost);
        }
        if !function.needs_wrapper(expected, &adjustments) {
            if matches!(value.kind, TypedExprKind::Fn(_)) {
                *value = parts.value(value.span);
            }
            return false;
        }
        self.wrap_value(value, expected, parts, adjustments);
        true
    }

    fn stored(&mut self, value: &mut TypedExpr) {
        let Some(function) = self.function_values.recognize(value) else {
            return;
        };
        let function = function.without_written_lifetimes();
        let wanted = value.ty.without_written_lifetimes();
        let Some(expected) = &self.adjustments.with_lent_views(&wanted) else {
            return;
        };
        let parts = function.parts();
        let expected_parameters = expected.parameters().unwrap_or_default();
        let Ok(adjustments) = (self.adjustments).of_each(expected_parameters, &parts.parameters)
        else {
            return;
        };
        if !function.needs_wrapper(expected, &adjustments) {
            return;
        }
        if self.loses_by_a_wrapper(parts, &adjustments) {
            *value = parts.value(value.span);
        } else {
            self.wrap_value(value, expected, parts, adjustments);
        }
    }

    fn loses_by_a_wrapper(&self, parts: &FunctionParts, adjustments: &[Adjustment]) -> bool {
        parts.may_return_a_borrow(self.program)
            || self
                .released
                .may_leave_a_borrow_in_the_result_of(parts, self.program)
            || self.lost_change(parts.binding, adjustments).is_some()
    }

    fn wrap_value(
        &mut self,
        value: &mut TypedExpr,
        expected: &Type,
        parts: &FunctionParts,
        adjustments: Vec<Adjustment>,
    ) {
        let Type::Function(_, parameters, result) = expected else {
            unreachable!("a wrapped function has a function type")
        };
        let original = parts.value(value.span);
        let mut prepared =
            FunctionValueWrapper::new(self.bindings).prepare(parameters, original, parts.binding);
        for (argument, adjustment) in prepared.arguments.iter_mut().zip(adjustments) {
            argument.borrow = adjustment.borrow();
        }
        *value = prepared.finish(result, &parts.result);
    }

    fn mismatch(
        &mut self,
        value: &mut TypedExpr,
        actual: &FunctionParts,
        expected: &Type,
        parameter: usize,
    ) -> bool {
        let (expected, found) =
            SpelledApart::new(TypeDisplay::new(self.bindings, &self.program.generics))
                .pair(expected, &actual.ty());
        self.diagnostics
            .push(OwnershipProblems::function_value_mismatch(
                &expected, &found, value.span, parameter,
            ));
        *value = actual.value(value.span);
        true
    }

    fn lost_change(
        &self,
        binding: BindingId,
        adjustments: &[Adjustment],
    ) -> Option<(usize, ChangedCopy)> {
        adjustments
            .iter()
            .enumerate()
            .filter(|(_, adjustment)| **adjustment == Adjustment::Mutable)
            .find_map(|(position, _)| {
                self.copied_reads
                    .changed_at(binding, position)
                    .map(|changed| (position, changed))
            })
    }

    fn changing_value(&mut self, value: &mut TypedExpr, lost: LostChange) -> bool {
        let display = TypeDisplay::new(self.bindings, &self.program.generics);
        self.diagnostics
            .push(lost.diagnostic(value.span, self.bindings, display));
        *value = lost.function.value(value.span);
        true
    }
}
