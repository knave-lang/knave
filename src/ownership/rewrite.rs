mod changed_match;
mod changed_tails;
mod copied_binders;

use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};

use changed_match::ChangedMatch;
use changed_tails::ChangedTails;
use copied_binders::CopiedBinders;

use super::functions::{FunctionTable, ParamMode};
use super::mutable_reference_passing::MutableReferencePassing;
use super::reference_param_at_value::ReferenceParamAtValue;
use super::uncoerced_parameters::UncoercedMethodParameters;
use super::view_passing::ViewPassing;
use crate::core::{BindingId, ReferenceKind};
use crate::types::{
    Borrow, CopyRules, Lifetime, Type, TypedArgument, TypedControl, TypedDefinition, TypedExpr,
    TypedExprKind, TypedLeaf, TypedProgram,
};

pub struct ModeRewrite<'a> {
    param_types: FxHashMap<BindingId, Type>,
    binding_types: FxHashMap<BindingId, Type>,
    added_references: FxHashSet<BindingId>,
    copy_binders: FxHashSet<BindingId>,
    function_params: FxHashMap<BindingId, Vec<Type>>,
    uncoerced_method_parameters: UncoercedMethodParameters,
    modes: &'a FxHashMap<BindingId, ParamMode>,
    views: ViewPassing,
}

impl<'a> ModeRewrite<'a> {
    pub fn new(
        functions: &FunctionTable,
        modes: &'a FxHashMap<BindingId, ParamMode>,
        slices: &'a FxHashMap<BindingId, Type>,
        copy: &CopyRules,
        uncoerced_method_parameters: UncoercedMethodParameters,
    ) -> Self {
        let mut param_types = FxHashMap::default();
        let mut function_params = FxHashMap::default();
        for (function, info) in functions.iter() {
            let mut types = Vec::new();
            for slot in &info.params {
                let rewritten = slices.get(&slot.binding).cloned().unwrap_or_else(|| {
                    match (
                        slot.inferable || slot.ty.is_held_as_view(),
                        modes.get(&slot.binding),
                    ) {
                        (true, Some(ParamMode::Ref)) => Type::shared(slot.ty.clone()),
                        (true, Some(ParamMode::Mut)) => Type::mutable(slot.ty.clone()),
                        _ => slot.ty.clone(),
                    }
                });
                if rewritten != slot.ty {
                    param_types.insert(slot.binding, rewritten.clone());
                }
                types.push(rewritten);
            }
            function_params.insert(*function, types);
        }
        Self {
            param_types,
            binding_types: FxHashMap::default(),
            added_references: FxHashSet::default(),
            copy_binders: Self::copy_binders(functions, modes, copy),
            function_params,
            uncoerced_method_parameters,
            modes,
            views: ViewPassing::default(),
        }
    }

    pub(super) fn views(&self) -> &ViewPassing {
        &self.views
    }

    fn copy_binders(
        functions: &FunctionTable,
        modes: &FxHashMap<BindingId, ParamMode>,
        copy: &CopyRules,
    ) -> FxHashSet<BindingId> {
        let mut binders = FxHashSet::default();
        for function in functions.definitions() {
            let changed = (function.params.iter())
                .filter(|slot| modes.get(&slot.binding) == Some(&ParamMode::Mut));
            let copied = changed.filter(|slot| copy.is_copy(&slot.ty));
            binders.extend(copied.map(|slot| slot.binding));
            for expr in function.lambda.body.expressions() {
                Self::collect_copy_binders(expr, copy, &mut binders);
            }
        }
        binders
    }

    fn collect_copy_binders(
        expr: &TypedExpr,
        copy: &CopyRules,
        binders: &mut FxHashSet<BindingId>,
    ) {
        if let TypedExprKind::Control(TypedControl::Match(matched)) = &expr.kind {
            for arm in &matched.arms {
                for binder in arm.pattern.binders() {
                    if copy.is_copy(&binder.ty) {
                        binders.insert(binder.binding);
                    }
                }
            }
        }
        for child in expr.children() {
            Self::collect_copy_binders(child, copy, binders);
        }
    }

    pub fn function_params(&self) -> &FxHashMap<BindingId, Vec<Type>> {
        &self.function_params
    }

    pub fn apply(&mut self, program: &mut TypedProgram) {
        for definition in program
            .modules
            .iter_mut()
            .flat_map(|module| module.definitions.iter_mut())
        {
            self.definition(definition);
        }
    }

    fn definition(&mut self, definition: &mut TypedDefinition) {
        let params = self.function_params.get(&definition.binding).cloned();
        if let Some(params) = &params {
            Self::replace_parameters(&mut definition.value.ty, params);
            Self::replace_parameters(&mut definition.scheme.body, params);
        }
        self.rewrite_value(definition, params.as_deref());
        Self::carry_definition_lifetimes(definition);
    }

    fn rewrite_value(&mut self, definition: &mut TypedDefinition, params: Option<&[Type]>) {
        match &mut definition.value.kind {
            TypedExprKind::Fn(_) => {
                self.rewrite_params(&mut definition.value);
                for child in definition.value.children_mut() {
                    self.expr(child, params);
                }
            }
            _ => self.expr(&mut definition.value, None),
        }
    }

    fn carry_definition_lifetimes(definition: &mut TypedDefinition) {
        Self::carry_function_lifetimes(&definition.scheme.body, &mut definition.value.ty);
        let TypedExprKind::Fn(lambda) = &mut definition.value.kind else {
            return;
        };
        let Type::Function(_, parameters, _) = &definition.scheme.body else {
            return;
        };
        let lambda = Rc::make_mut(lambda);
        for (param, written) in lambda.params.iter_mut().zip(parameters) {
            Self::carry_type_lifetimes(written, &mut param.ty);
        }
    }

    fn replace_parameters(function: &mut Type, params: &[Type]) {
        if let Type::Function(_, parameters, _) = function {
            let mut carried = params.to_vec();
            for (written, replacement) in parameters.iter().zip(&mut carried) {
                Self::carry_type_lifetimes(written, replacement);
            }
            *parameters = carried;
        }
    }

    fn carry_function_lifetimes(written: &Type, value: &mut Type) {
        if let (
            Type::Function(_, written_parameters, written_result),
            Type::Function(_, parameters, result),
        ) = (written, value)
        {
            for (written, value) in written_parameters.iter().zip(parameters.iter_mut()) {
                Self::carry_type_lifetimes(written, value);
            }
            Self::carry_type_lifetimes(written_result, result);
        }
    }

    fn carry_type_lifetimes(written: &Type, value: &mut Type) {
        match (written, value) {
            (Type::Ref(written_lifetime, written), Type::Ref(lifetime, value))
            | (Type::Mut(written_lifetime, written), Type::Mut(lifetime, value)) => {
                if matches!(written_lifetime, Lifetime::Written(_)) {
                    *lifetime = *written_lifetime;
                }
                Self::carry_type_lifetimes(written, value);
            }
            (
                Type::Function(_, written_parameters, written_result),
                Type::Function(_, parameters, result),
            ) => {
                for (written, value) in written_parameters.iter().zip(parameters.iter_mut()) {
                    Self::carry_type_lifetimes(written, value);
                }
                Self::carry_type_lifetimes(written_result, result);
            }
            (Type::Named(written_binding, written), Type::Named(binding, value))
                if written_binding == binding =>
            {
                for (written, value) in written.iter().zip(value.iter_mut()) {
                    Self::carry_type_lifetimes(written, value);
                }
            }
            _ => {}
        }
    }

    fn expr(&mut self, expr: &mut TypedExpr, current: Option<&[Type]>) {
        self.rewrite_local(expr);
        self.rewrite_params(expr);
        self.prepare_match(expr);
        let child_current = match expr.kind {
            TypedExprKind::Fn(_) => None,
            _ => current,
        };
        for child in expr.children_mut() {
            self.expr(child, child_current);
        }
        self.rewrite_written(expr);
        match &mut expr.kind {
            TypedExprKind::Call(callee, arguments) => {
                self.borrow_arguments(callee, arguments);
                self.changed_tails().lend_in(arguments);
            }
            TypedExprKind::Recur(arguments) => self.borrow_recur(arguments, current),
            _ => {}
        }
    }

    fn prepare_match(&mut self, expr: &mut TypedExpr) {
        let TypedExprKind::Control(TypedControl::Match(matched)) = &mut expr.kind else {
            return;
        };
        let original = matched.value.ty.clone();
        self.rewrite_local(&mut matched.value);
        let changed = ChangedMatch::of(matched, &self.param_types);
        if let Some(changed) = changed.filter(|changed| changed.reads_a_copy(&self.copy_binders)) {
            return changed.copy_out();
        }
        let is_lent = matched.value.ty.is_reference() || self.changed_tails().can_lend(matched);
        if original.is_reference() || !is_lent {
            return;
        }
        let copies = self.wrap_copy_binders(matched);
        copies.read_in(matched);
        let takes_a_place_apart = ChangedMatch::of(matched, &self.param_types)
            .is_some_and(|changed| changed.takes_the_place_apart());
        if !takes_a_place_apart {
            self.changed_tails().lend_to(matched);
        }
    }

    fn changed_tails(&self) -> ChangedTails<'_> {
        ChangedTails::new(&self.param_types, &self.copy_binders)
    }

    fn wrap_copy_binders(&mut self, matched: &mut crate::types::TypedMatch) -> CopiedBinders {
        let mut copies = CopiedBinders::default();
        for arm in &mut matched.arms {
            for binder in arm.pattern.binders_mut() {
                if self.copy_binders.contains(&binder.binding) {
                    copies.insert(binder);
                }
                binder.ty = Type::shared(binder.ty.clone());
                self.binding_types.insert(binder.binding, binder.ty.clone());
                self.added_references.insert(binder.binding);
            }
        }
        copies
    }

    fn rewrite_written(&self, expr: &mut TypedExpr) {
        let rewritten = match &expr.kind {
            TypedExprKind::Borrow(kind, value) => {
                let TypedExprKind::Leaf(TypedLeaf::Local(binding)) = &value.kind else {
                    return;
                };
                let matching = matches!(
                    (kind, self.modes.get(binding), &value.ty),
                    (ReferenceKind::Shared, Some(ParamMode::Ref), Type::Ref(_, _))
                        | (
                            ReferenceKind::Mutable,
                            Some(ParamMode::Mut),
                            Type::Mut(_, _)
                        )
                );
                matching.then(|| value.ty.clone())
            }
            _ => None,
        };
        if let Some(ty) = rewritten {
            expr.ty = ty;
        }
    }

    fn rewrite_local(&self, expr: &mut TypedExpr) {
        if let TypedExprKind::Leaf(TypedLeaf::Local(binding)) = &expr.kind
            && let Some(rewritten) = self
                .param_types
                .get(binding)
                .or_else(|| self.binding_types.get(binding))
        {
            expr.ty = rewritten.clone();
        }
    }

    fn rewrite_params(&self, expr: &mut TypedExpr) {
        let TypedExprKind::Fn(lambda) = &mut expr.kind else {
            return;
        };
        for param in &mut Rc::make_mut(lambda).params {
            if let Some(rewritten) = self.param_types.get(&param.binding) {
                param.ty = rewritten.clone();
            }
        }
    }

    fn borrow_arguments(&mut self, callee: &TypedExpr, arguments: &mut [TypedArgument]) {
        let TypedExprKind::Leaf(TypedLeaf::Global(function, _)) = callee.kind else {
            return;
        };
        let instantiated = Self::instantiated_params(callee);
        let params = self
            .function_params
            .get(&function)
            .cloned()
            .unwrap_or_else(|| instantiated.to_vec());
        for (position, (argument, param)) in arguments.iter_mut().zip(&params).enumerate() {
            if self.stops_coercion(function, position, param) {
                Self::dereference_collapsed_borrow(argument);
            }
            let at_value = ReferenceParamAtValue::new(param, instantiated.get(position));
            at_value.keep_one_reference(argument);
            self.borrow_for(argument, at_value.instantiated_at_shared_reference());
            self.views.note(param, argument);
        }
    }

    fn stops_coercion(&self, function: BindingId, position: usize, param: &Type) -> bool {
        matches!(param.innermost_referent(), Type::Generic(_))
            || matches!(
                param,
                Type::Mut(_, referent) if matches!(referent.innermost_referent(), Type::Generic(_))
            )
            || self
                .uncoerced_method_parameters
                .contains(function, position)
    }

    fn dereference_collapsed_borrow(argument: &mut TypedArgument) {
        if let Borrow::Collapse(levels) = argument.borrow {
            argument.borrow = Borrow::Deref(levels);
        }
    }

    fn instantiated_params(callee: &TypedExpr) -> &[Type] {
        match &callee.ty {
            Type::Function(_, parameters, _) => parameters,
            _ => &[],
        }
    }

    fn borrow_recur(&mut self, arguments: &mut [TypedArgument], params: Option<&[Type]>) {
        let Some(params) = params else {
            return;
        };
        for (argument, param) in arguments.iter_mut().zip(params) {
            self.borrow_for(argument, param);
        }
    }

    fn borrow_for(&mut self, argument: &mut TypedArgument, param: &Type) {
        if self.borrow_added_reference(argument, param) {
            return;
        }
        if let Some(borrow) = MutableReferencePassing::new(param).borrow(argument) {
            argument.borrow = borrow;
            return;
        }
        if argument.lends_field_place_to(ParamMode::of_reference(param)) {
            argument.lend_place_mutably();
            return;
        }
        if Self::already_borrowed(argument) {
            return;
        }
        argument.borrow = Self::borrow_mode(param);
    }

    fn borrow_added_reference(&self, argument: &mut TypedArgument, param: &Type) -> bool {
        let TypedExprKind::Leaf(TypedLeaf::Local(binding)) = argument.value.kind else {
            return false;
        };
        if !self.added_references.contains(&binding) {
            return false;
        }
        if !param.is_reference() && argument.borrow == Borrow::None {
            argument.borrow = Borrow::Deref(1);
        }
        true
    }

    fn already_borrowed(argument: &TypedArgument) -> bool {
        matches!(argument.borrow, Borrow::Passthrough | Borrow::Deref(_))
            || argument.value.ty.is_reference()
    }

    fn borrow_mode(param: &Type) -> Borrow {
        match param {
            Type::Ref(_, _) => Borrow::Shared,
            Type::Mut(_, _) => Borrow::Mutable,
            _ => Borrow::None,
        }
    }
}
