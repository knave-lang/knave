use std::borrow::Cow;
use std::collections::BTreeMap;
use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};

use super::binding_closures::BindingClosures;
use super::call_signatures::CallSignatures;
use super::callback::Callback;
use super::captured_move::CapturedMove;
use super::carried_closures::CarriedClosures;
use super::closure_passes::ClosurePasses;
use super::closure_value::ClosureValue;
use super::closure_values::{ClosureValues, FoundClosures};
use super::definitions::LocalDefinitions;
use super::function_parameters::FunctionParameters;
use super::held_closure_kinds::HeldClosureKinds;
use super::held_types::HeldTypes;
use super::holder_parts::HolderParts;
use super::instantiated_copies::InstantiatedCopies;
use super::kind_map::KindMap;
use super::kind_maps::KindMaps;
use super::kind_sources::KindSources;
use super::known_kinds::KnownKinds;
use super::lambda_address::LambdaAddress;
use super::parameter_kinds::ParameterKinds;
use super::parameter_uses::ParameterUses;
use super::pass_graph::PassGraph;
use super::problems::OwnershipProblems;
use super::read_usage::ReadUsage;
use super::received::Received;
use super::required_kinds::RequiredKinds;
use super::subtree::Subtree;
use super::update_bases::UpdateBases;
use super::use_counts::UseCounts;
use crate::core::{BindingArena, BindingId, FieldLabel, ReferenceKind};
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::{
    Borrow, ClosureKind, DeclaredHolders, FieldPlace, PassedCall, Pipelines, TemplateBorrows, Type,
    TypeDeclarations, TypedArgument, TypedBlock, TypedBodyItem, TypedControl, TypedDefinition,
    TypedExpr, TypedExprKind, TypedLambda, TypedLeaf, TypedModule, TypedPattern, TypedStructExpr,
};

struct LocalClosure {
    binding: BindingId,
    body_uses: UseCounts,
}

impl LocalClosure {
    fn bound_by(item: &TypedBodyItem) -> Option<BindingId> {
        match item {
            TypedBodyItem::Let(binder, value) if matches!(value.kind, TypedExprKind::Fn(_)) => {
                Some(binder.binding)
            }
            _ => None,
        }
    }
}

#[derive(Clone, Default)]
struct CaptureReport {
    moved: BTreeMap<BindingId, Span>,
    changed: BTreeMap<BindingId, Span>,
}

impl CaptureReport {
    fn merge(&mut self, other: Self) {
        for (binding, span) in other.moved {
            self.moved.entry(binding).or_insert(span);
        }
        for (binding, span) in other.changed {
            self.changed.entry(binding).or_insert(span);
        }
    }

    fn outside(&self, own: &FxHashSet<BindingId>) -> Self {
        Self {
            moved: self.moved_outside(own),
            changed: self.changed_outside(own),
        }
    }

    fn moved_outside(&self, own: &FxHashSet<BindingId>) -> BTreeMap<BindingId, Span> {
        self.moved
            .iter()
            .filter(|(binding, _)| !own.contains(binding))
            .map(|(binding, span)| (*binding, *span))
            .collect()
    }

    fn changed_outside(&self, own: &FxHashSet<BindingId>) -> BTreeMap<BindingId, Span> {
        self.changed
            .iter()
            .filter(|(binding, _)| !own.contains(binding))
            .map(|(binding, span)| (*binding, *span))
            .collect()
    }

    fn kind(&self) -> ClosureKind {
        if !self.moved.is_empty() {
            ClosureKind::FnOnce
        } else if !self.changed.is_empty() {
            ClosureKind::FnMut
        } else {
            ClosureKind::Fn
        }
    }
}

pub struct KindReport {
    pub mutable_bindings: FxHashSet<BindingId>,
    pub diagnostics: Vec<Diagnostic>,
}

pub struct ClosureKinds<'a> {
    copy: InstantiatedCopies<'a>,
    types: &'a TypeDeclarations,
    bindings: &'a BindingArena,
    template_borrows: &'a TemplateBorrows,
    parameters: ParameterKinds,
    binding_closures: BindingClosures,
    value_parameters: FxHashMap<BindingId, Vec<BindingId>>,
    closure_passes: ClosurePasses<'a>,
    pipelines: Pipelines<'a>,
    function_parameters: FunctionParameters,
    passes: PassGraph,
    carried: CarriedClosures,
    signatures: CallSignatures<'a>,
    written_parameter_kinds: FxHashMap<BindingId, ClosureKind>,
    results: HeldTypes,
    alias_origins: FxHashMap<BindingId, BindingId>,
    definitions: LocalDefinitions,
    reusable_reports: FxHashMap<LambdaAddress, CaptureReport>,
    registered_function_bindings: usize,
}

impl<'a> ClosureKinds<'a> {
    const STRONGEST_CALLABLE_BORROW: ClosureKind = ClosureKind::FnMut;

    pub fn new(sources: KindSources<'a>) -> Self {
        Self {
            copy: sources.copy,
            types: sources.declarations.types(),
            bindings: sources.bindings,
            template_borrows: sources.template_borrows,
            parameters: ParameterKinds {
                kinds: KindMap::from(sources.written_parameter_kinds.clone()),
                kept_limits: KindMap::default(),
            },
            binding_closures: BindingClosures::default(),
            value_parameters: FxHashMap::default(),
            closure_passes: sources.closure_passes,
            pipelines: Pipelines::new(sources.declarations.types().rust_types()),
            function_parameters: sources.function_parameters,
            passes: sources.passes.graph,
            carried: sources.passes.carried,
            signatures: sources.signatures,
            written_parameter_kinds: sources.written_parameter_kinds,
            results: HeldTypes::default(),
            alias_origins: sources.passes.alias_origins,
            definitions: LocalDefinitions::default(),
            reusable_reports: FxHashMap::default(),
            registered_function_bindings: 0,
        }
    }

    pub fn run(mut self, modules: &mut [TypedModule]) -> KindReport {
        self.settle_kept_limits(modules);
        loop {
            let known = KnownKinds::of(self.kind_maps());
            self.recompute_lambdas(modules);
            self.recompute_results(modules);
            self.recompute_parameter_kinds(modules);
            if known.agrees_with(self.kind_maps()) {
                break;
            }
        }
        let diagnostics = self.check_calls(modules);
        let mutable_bindings = self.called_mutable_bindings(modules);
        self.patch_types(modules);
        KindReport {
            mutable_bindings,
            diagnostics,
        }
    }

    fn kind_maps(&self) -> KindMaps<'_> {
        KindMaps {
            parameters: &self.parameters,
            bindings: self.binding_closures.kinds(),
            held: self.binding_closures.held(),
            results: &self.results,
        }
    }

    fn recompute_lambdas(&mut self, modules: &mut [TypedModule]) {
        self.value_parameters.clear();
        for definition in modules
            .iter_mut()
            .flat_map(|module| module.definitions.iter_mut())
        {
            self.patch_expression(&mut definition.value);
            self.forget_lambda_analyses();
        }
    }

    fn forget_lambda_analyses(&mut self) {
        self.definitions.forget();
        self.reusable_reports.clear();
    }

    fn patch_expression(&mut self, expr: &mut TypedExpr) {
        if let TypedExprKind::Fn(lambda) = &mut expr.kind {
            let lambda = Rc::make_mut(lambda);
            for child in lambda.body.expressions_mut() {
                self.patch_expression(child);
            }
            let report = self.analyze_lambda(lambda);
            lambda.kind = report.kind();
            lambda.facts.moved_captures = report.moved.into_iter().collect();
            lambda.facts.changed_capture = report
                .changed
                .first_key_value()
                .map(|(binding, span)| (*binding, *span));
            if let Type::Function(kind, _, _) = &mut expr.ty {
                *kind = lambda.kind;
            }
            return;
        }
        for child in expr.children_mut() {
            self.patch_expression(child);
        }
    }

    fn analyze_lambda(&mut self, lambda: &TypedLambda) -> CaptureReport {
        let registered_before = self.registered_function_bindings;
        let report = self.scan_lambda_body(lambda);
        if self.registered_function_bindings == registered_before {
            self.reusable_reports
                .insert(LambdaAddress::of(lambda), report.clone());
        }
        report
    }

    fn scan_lambda_body(&mut self, lambda: &TypedLambda) -> CaptureReport {
        let own = self.definitions.of(lambda);
        self.scan_block(&lambda.body, &own, ReadUsage::Move)
    }

    fn scan_block(
        &mut self,
        block: &TypedBlock,
        own: &FxHashSet<BindingId>,
        usage: ReadUsage,
    ) -> CaptureReport {
        let last = block.items.len().checked_sub(1);
        let mut total = CaptureReport::default();
        for (position, item) in block.items.iter().enumerate() {
            match item {
                TypedBodyItem::Let(binder, value) => {
                    total.merge(self.scan_expression(value, own, ReadUsage::Move));
                    self.register_binding(binder.binding, value);
                }
                TypedBodyItem::Expr(expr) if Some(position) == last => {
                    total.merge(self.scan_expression(expr, own, usage));
                }
                TypedBodyItem::Expr(expr) => {
                    total.merge(self.scan_expression(expr, own, ReadUsage::Move));
                }
            }
        }
        total
    }

    fn register_binding(&mut self, binding: BindingId, value: &TypedExpr) {
        let Some(closure) = self.values().closure(value) else {
            if let Some(held) = self.values().held_type(value) {
                self.register_held(binding, held);
            }
            return;
        };
        self.registered_function_bindings += 1;
        self.binding_closures.record(binding, closure);
        if let Some(parameters) = self.value_parameters_of(value) {
            self.value_parameters.insert(binding, parameters);
        }
    }

    fn register_held(&mut self, binding: BindingId, held: Type) {
        if held.holds_function() {
            self.registered_function_bindings += 1;
            self.binding_closures.record_held(binding, held);
        }
    }

    fn register_pattern(&mut self, pattern: &TypedPattern, matched: &Type) {
        for (binder, held) in self.parts().bound_by(pattern, matched) {
            if Self::is_function(&binder.ty) {
                self.registered_function_bindings += 1;
                let kind = HeldClosureKinds::outermost(&held);
                (self.binding_closures).record(binder.binding, Rc::new(ClosureValue::of(kind)));
            } else {
                self.register_held(binder.binding, held);
            }
        }
    }

    fn is_function(ty: &Type) -> bool {
        matches!(ty, Type::Function(..))
    }

    fn values(&self) -> ClosureValues<'_> {
        let found = FoundClosures {
            parameters: &self.parameters.kinds,
            bindings: &self.binding_closures,
            results: &self.results,
        };
        ClosureValues::new(found, &self.signatures, self.parts())
    }

    fn parts(&self) -> HolderParts<'a> {
        HolderParts::new(DeclaredHolders::new(self.types, self.bindings))
    }

    fn scan_expression(
        &mut self,
        expr: &TypedExpr,
        own: &FxHashSet<BindingId>,
        usage: ReadUsage,
    ) -> CaptureReport {
        match &expr.kind {
            TypedExprKind::Leaf(leaf) => self.scan_leaf(leaf, expr, own, usage),
            TypedExprKind::Fn(lambda) => self.scan_lambda(lambda, own),
            _ if let Some(PassedCall { callee, arguments }) = PassedCall::of(expr) => {
                let mut report = CaptureReport::default();
                self.scan_call(callee, arguments, own, &mut report);
                report
            }
            TypedExprKind::Control(control) => self.scan_control(control, own, usage),
            TypedExprKind::Struct(TypedStructExpr::Field(..)) if usage == ReadUsage::Move => {
                self.scan_moved_field(expr, own)
            }
            other => self.scan_nested(expr, other, own),
        }
    }

    fn scan_moved_field(&mut self, read: &TypedExpr, own: &FxHashSet<BindingId>) -> CaptureReport {
        match read.field_place() {
            Some(place) if self.moves_part(read, &place) => {
                self.record_field_move(&place, read.span, own)
            }
            _ => self.scan_nested(read, &read.kind, own),
        }
    }

    fn moves_part(&self, read: &TypedExpr, place: &FieldPlace) -> bool {
        ReadUsage::Move.may_move_field(read, place) && !self.copy.is_copy(&read.ty)
    }

    fn scan_leaf(
        &mut self,
        leaf: &TypedLeaf,
        expr: &TypedExpr,
        own: &FxHashSet<BindingId>,
        usage: ReadUsage,
    ) -> CaptureReport {
        let mut report = CaptureReport::default();
        if let TypedLeaf::Local(binding) = leaf
            && !own.contains(binding)
            && usage == ReadUsage::Move
        {
            self.record_move(&mut report, *binding, &expr.ty, expr.span);
        }
        report
    }

    fn scan_lambda(&mut self, lambda: &TypedLambda, own: &FxHashSet<BindingId>) -> CaptureReport {
        match self.reusable_reports.get(&LambdaAddress::of(lambda)) {
            Some(report) => report.outside(own),
            None => self.scan_lambda_body(lambda).outside(own),
        }
    }

    fn scan_nested(
        &mut self,
        expr: &TypedExpr,
        kind: &TypedExprKind,
        own: &FxHashSet<BindingId>,
    ) -> CaptureReport {
        match kind {
            TypedExprKind::Recur(arguments) => {
                let mut report = CaptureReport::default();
                self.scan_arguments(None, arguments, own, &mut report);
                report
            }
            TypedExprKind::Try { .. } | TypedExprKind::Borrow(..) | TypedExprKind::Deref(_) => {
                self.scan_written(expr, kind, own)
            }
            TypedExprKind::TraitObject(value, _) => {
                self.scan_expression(value, own, ReadUsage::Move)
            }
            _ => self.scan_value(expr, kind, own),
        }
    }

    fn scan_written(
        &mut self,
        expr: &TypedExpr,
        kind: &TypedExprKind,
        own: &FxHashSet<BindingId>,
    ) -> CaptureReport {
        match kind {
            TypedExprKind::Try { value, .. } => self.scan_expression(value, own, ReadUsage::Move),
            TypedExprKind::Borrow(reference, value) => {
                self.scan_borrow(expr, *reference, value, own)
            }
            TypedExprKind::Deref(value) => self.scan_expression(value, own, ReadUsage::Borrow),
            _ => unreachable!("the caller matches a written form"),
        }
    }

    fn scan_value(
        &mut self,
        expr: &TypedExpr,
        kind: &TypedExprKind,
        own: &FxHashSet<BindingId>,
    ) -> CaptureReport {
        match kind {
            TypedExprKind::Struct(structure) => self.scan_structure(expr, structure, own),
            TypedExprKind::Variant(_, arguments, _) => {
                let values: Vec<&TypedExpr> = arguments.iter().collect();
                self.scan_values(&values, own)
            }
            TypedExprKind::Assoc(value, keys, item) => {
                let mut values: Vec<&TypedExpr> = vec![value];
                values.extend(keys.iter().chain([&**item]));
                self.scan_values(&values, own)
            }
            _ => unreachable!("the caller matches a value form"),
        }
    }

    fn scan_borrow(
        &mut self,
        expr: &TypedExpr,
        reference: ReferenceKind,
        value: &TypedExpr,
        own: &FxHashSet<BindingId>,
    ) -> CaptureReport {
        let mut report = CaptureReport::default();
        if matches!(reference, ReferenceKind::Mutable)
            && let Some(root) = value.place_root()
            && !own.contains(&root)
        {
            report.changed.entry(root).or_insert(expr.span);
        }
        report.merge(self.scan_expression(value, own, ReadUsage::Borrow));
        report
    }

    fn scan_structure(
        &mut self,
        expr: &TypedExpr,
        structure: &TypedStructExpr,
        own: &FxHashSet<BindingId>,
    ) -> CaptureReport {
        match structure {
            TypedStructExpr::New(_, fields) => {
                let values: Vec<&TypedExpr> = fields.iter().map(|(_, value)| value).collect();
                self.scan_values(&values, own)
            }
            TypedStructExpr::Update(_, base, fields) => {
                self.scan_struct_update(expr, base, fields, own)
            }
            TypedStructExpr::Field(value, _) => self.scan_expression(value, own, ReadUsage::Borrow),
        }
    }

    fn scan_struct_update(
        &mut self,
        update: &TypedExpr,
        base: &TypedExpr,
        fields: &[(FieldLabel, TypedExpr)],
        own: &FxHashSet<BindingId>,
    ) -> CaptureReport {
        let mut report = match base.field_place() {
            Some(place) => self.record_unlisted_moves(&place, base.span, update, fields, own),
            None => self.scan_expression(base, own, ReadUsage::Move),
        };
        let values: Vec<&TypedExpr> = fields.iter().map(|(_, value)| value).collect();
        report.merge(self.scan_values(&values, own));
        report
    }

    fn record_unlisted_moves(
        &self,
        place: &FieldPlace,
        span: Span,
        update: &TypedExpr,
        fields: &[(FieldLabel, TypedExpr)],
        own: &FxHashSet<BindingId>,
    ) -> CaptureReport {
        let bases = UpdateBases::new(self.types.structs(), self.copy.rules());
        let unlisted = bases.unlisted_fields(update, fields);
        if (unlisted.iter()).all(|(_, field_type)| self.copy.is_copy(field_type)) {
            return CaptureReport::default();
        }
        self.record_field_move(place, span, own)
    }

    fn record_field_move(
        &self,
        place: &FieldPlace,
        span: Span,
        own: &FxHashSet<BindingId>,
    ) -> CaptureReport {
        let mut report = CaptureReport::default();
        if !own.contains(&place.root) {
            self.record_move(&mut report, place.root, place.root_type, span);
        }
        report
    }

    fn scan_values(&mut self, values: &[&TypedExpr], own: &FxHashSet<BindingId>) -> CaptureReport {
        let mut report = CaptureReport::default();
        for value in values {
            report.merge(self.scan_expression(value, own, ReadUsage::Move));
        }
        report
    }

    fn scan_call(
        &mut self,
        callee: &TypedExpr,
        arguments: &[TypedArgument],
        own: &FxHashSet<BindingId>,
        report: &mut CaptureReport,
    ) {
        self.scan_callee(callee, own, report);
        self.scan_arguments(Some(callee), arguments, own, report);
        for (holder, held) in self.values().changed_holders(callee, arguments) {
            self.register_held(holder, held);
        }
    }

    fn scan_callee(
        &mut self,
        callee: &TypedExpr,
        own: &FxHashSet<BindingId>,
        report: &mut CaptureReport,
    ) {
        match callee.place_root() {
            Some(root) if own.contains(&root) => {}
            Some(root) => self.record_call(report, root, callee),
            None => report.merge(self.scan_expression(callee, own, ReadUsage::Borrow)),
        }
    }

    fn record_call(&self, report: &mut CaptureReport, root: BindingId, callee: &TypedExpr) {
        match self.values().kind(callee) {
            ClosureKind::Fn => {}
            ClosureKind::FnMut => {
                report.changed.entry(root).or_insert(callee.span);
            }
            ClosureKind::FnOnce => {
                report.moved.entry(root).or_insert(callee.span);
            }
        }
    }

    fn scan_arguments(
        &mut self,
        callee: Option<&TypedExpr>,
        arguments: &[TypedArgument],
        own: &FxHashSet<BindingId>,
        report: &mut CaptureReport,
    ) {
        for (position, argument) in arguments.iter().enumerate() {
            self.scan_argument(callee, position, argument, own, report);
        }
    }

    fn scan_argument(
        &mut self,
        callee: Option<&TypedExpr>,
        position: usize,
        argument: &TypedArgument,
        own: &FxHashSet<BindingId>,
        report: &mut CaptureReport,
    ) {
        let reference = self.argument_reference(callee, position, argument);
        if reference == Some(ReferenceKind::Mutable)
            && let Some(root) = argument.value.place_root()
            && !own.contains(&root)
        {
            report.changed.entry(root).or_insert(argument.value.span);
        }
        let usage = if reference.is_none() && !argument.value.ty.is_reference() {
            ReadUsage::Move
        } else {
            ReadUsage::Borrow
        };
        report.merge(self.scan_expression(&argument.value, own, usage));
    }

    fn argument_reference(
        &self,
        callee: Option<&TypedExpr>,
        position: usize,
        argument: &TypedArgument,
    ) -> Option<ReferenceKind> {
        match argument.borrow {
            Borrow::Mutable | Borrow::Reborrow => Some(ReferenceKind::Mutable),
            Borrow::None => {
                callee.and_then(|callee| self.lent_reference(callee, position, &argument.value))
            }
            _ => Some(ReferenceKind::Shared),
        }
    }

    fn lent_reference(
        &self,
        callee: &TypedExpr,
        position: usize,
        value: &TypedExpr,
    ) -> Option<ReferenceKind> {
        if self.template_borrows.borrows(callee, position) {
            return Some(ReferenceKind::Shared);
        }
        let parameter = self.closure_passes.borrowing_parameter(callee, position);
        parameter
            .filter(|_| Self::is_local(value))
            .map(|parameter| self.callable_reference(parameter))
    }

    fn callable_reference(&self, parameter: BindingId) -> ReferenceKind {
        match self.kind_of(parameter) {
            ClosureKind::Fn => ReferenceKind::Shared,
            ClosureKind::FnMut | ClosureKind::FnOnce => ReferenceKind::Mutable,
        }
    }

    fn scan_control(
        &mut self,
        control: &TypedControl,
        own: &FxHashSet<BindingId>,
        usage: ReadUsage,
    ) -> CaptureReport {
        match control {
            TypedControl::Block(block) => self.scan_block(block, own, usage),
            TypedControl::If(test, then, otherwise) => {
                self.scan_branches(test, then, otherwise, own, usage)
            }
            TypedControl::Match(matched) => self.scan_match(matched, own, usage),
        }
    }

    fn scan_branches(
        &mut self,
        test: &TypedExpr,
        then: &TypedExpr,
        otherwise: &TypedExpr,
        own: &FxHashSet<BindingId>,
        usage: ReadUsage,
    ) -> CaptureReport {
        let mut report = self.scan_expression(test, own, ReadUsage::Borrow);
        report.merge(self.scan_expression(then, own, usage));
        report.merge(self.scan_expression(otherwise, own, usage));
        report
    }

    fn scan_match(
        &mut self,
        matched: &crate::types::TypedMatch,
        own: &FxHashSet<BindingId>,
        usage: ReadUsage,
    ) -> CaptureReport {
        let mut report = self.scan_expression(&matched.value, own, ReadUsage::Move);
        let held = self.values().held_type(&matched.value);
        for arm in &matched.arms {
            if let Some(held) = &held {
                self.register_pattern(&arm.pattern, held);
            }
            report.merge(self.scan_block(&arm.body, own, usage));
        }
        report
    }

    fn record_move(&self, report: &mut CaptureReport, binding: BindingId, ty: &Type, span: Span) {
        if !self.is_copy_binding(binding, ty) {
            report.moved.entry(binding).or_insert(span);
        }
    }

    fn is_copy_binding(&self, binding: BindingId, ty: &Type) -> bool {
        if matches!(ty, Type::Function(..)) {
            return self.kind_of(binding) == ClosureKind::Fn && !self.is_kept_closure(binding);
        }
        self.copy.is_copy(ty)
    }

    fn is_kept_closure(&self, binding: BindingId) -> bool {
        self.parameters.kept_limits.get(binding).is_some()
            && !self.carried.is_function_pointer(binding)
    }

    fn kind_of(&self, binding: BindingId) -> ClosureKind {
        self.values().binding_kind(binding)
    }

    fn value_parameters_of(&self, value: &TypedExpr) -> Option<Vec<BindingId>> {
        match &value.kind {
            TypedExprKind::Fn(lambda) => {
                Some(lambda.params.iter().map(|param| param.binding).collect())
            }
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => {
                self.value_parameters.get(binding).cloned()
            }
            _ => (self.function_parameters.called_by(value)).map(<[BindingId]>::to_vec),
        }
    }

    fn recompute_results(&mut self, modules: &[TypedModule]) {
        self.results.clear();
        for definition in modules.iter().flat_map(|module| &module.definitions) {
            if let Some(result) = self.held_result(definition) {
                self.results.record(definition.binding, result);
            }
        }
    }

    fn held_result(&self, definition: &TypedDefinition) -> Option<Type> {
        let TypedExprKind::Fn(lambda) = &definition.value.kind else {
            return None;
        };
        let Type::Function(_, _, result) = &definition.value.ty else {
            return None;
        };
        let mut held = result.holds_function().then(|| result.as_ref().clone())?;
        if !definition.written_result {
            self.give_returned_kinds(&mut held, &lambda.body);
        }
        Some(held)
    }

    fn give_returned_kinds(&self, result: &mut Type, body: &TypedBlock) {
        let returned = body.tail().and_then(|tail| self.values().held_type(tail));
        if let Type::Function(kind, _, _) = result {
            *kind = returned
                .as_ref()
                .map_or(ClosureKind::Fn, HeldClosureKinds::outermost);
        } else if let Some(returned) = returned {
            HeldClosureKinds::of(&returned).raise_in(result);
        }
    }

    fn recompute_parameter_kinds(&mut self, modules: &[TypedModule]) {
        let required = self.settle_kept_limits(modules);
        let mut kinds = required.raised_to(&self.passed_kinds(modules));
        self.cap_borrowed_function_parameters(&mut kinds);
        self.parameters.kinds = KindMap::from(kinds);
    }

    fn settle_kept_limits(&mut self, modules: &[TypedModule]) -> RequiredKinds {
        let closure_takers = Self::closure_takers(modules);
        loop {
            let required = self.required_kinds(&closure_takers);
            let limits = required.limits();
            let settled = limits == self.parameters.kept_limits;
            self.parameters.kept_limits = limits;
            if settled {
                return required;
            }
        }
    }

    fn closure_takers(modules: &[TypedModule]) -> Vec<&TypedLambda> {
        let mut takers = Vec::new();
        for definition in modules.iter().flat_map(|module| &module.definitions) {
            Self::collect_closure_takers(&definition.value, &mut takers);
        }
        takers
    }

    fn collect_closure_takers<'e>(expr: &'e TypedExpr, takers: &mut Vec<&'e TypedLambda>) {
        let TypedExprKind::Fn(lambda) = &expr.kind else {
            for child in expr.children() {
                Self::collect_closure_takers(child, takers);
            }
            return;
        };
        if (lambda.params.iter()).any(|param| param.ty.holds_function()) {
            takers.push(lambda);
        }
        for child in lambda.body.expressions() {
            Self::collect_closure_takers(child, takers);
        }
    }

    fn required_kinds(&self, closure_takers: &[&TypedLambda]) -> RequiredKinds {
        let written = self.written_parameter_kinds.clone();
        let mut required = RequiredKinds::starting_from(written, &self.carried);
        for lambda in closure_takers {
            self.lambda_requirements(lambda, &mut required);
        }
        required.sharing_cycles(&self.passes)
    }

    fn passed_kinds(&self, modules: &[TypedModule]) -> KindMap {
        let mut passed = KindMap::default();
        let calls = (modules.iter().flat_map(|module| &module.definitions))
            .filter(|definition| self.carried.are_passed_in(definition))
            .flat_map(|definition| Subtree::of(&definition.value))
            .filter_map(PassedCall::of);
        for call in calls {
            self.raise_to_passed(&call, &mut passed);
        }
        passed
    }

    fn raise_to_passed(&self, call: &PassedCall<'_>, passed: &mut KindMap) {
        for (position, argument) in call.arguments.iter().enumerate() {
            if let Some(target) = self.target(call.callee, position)
                && self.parameters.kept_limits.get(target).is_some()
            {
                passed.raise(target, self.values().kind(&argument.value));
            }
        }
    }

    fn target(&self, callee: &TypedExpr, position: usize) -> Option<BindingId> {
        match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => {
                self.value_parameters.get(binding)?.get(position).copied()
            }
            _ => self.function_parameters.target(callee, position),
        }
    }

    fn cap_borrowed_function_parameters(&self, kinds: &mut FxHashMap<BindingId, ClosureKind>) {
        for parameter in self.closure_passes.borrowed_parameters() {
            if let Some(kind) = kinds.get_mut(&parameter) {
                *kind = (*kind).min(Self::STRONGEST_CALLABLE_BORROW);
            }
        }
    }

    fn lambda_requirements(&self, lambda: &TypedLambda, required: &mut RequiredKinds) {
        let params: Vec<BindingId> = (lambda.params.iter())
            .filter(|param| param.ty.holds_function())
            .map(|param| param.binding)
            .collect();
        let mut uses = ParameterUses::under(self.carried.kept_passes(&params));
        self.require_block(&lambda.body, &params, &mut uses);
        if lambda.body.repeats() {
            uses.repeat(uses.counts().clone());
        }
        for param in &params {
            if self.written_parameter_kinds.contains_key(param) {
                continue;
            }
            uses.require_in(required, *param);
        }
    }

    fn require_block(
        &self,
        block: &TypedBlock,
        params: &[BindingId],
        uses: &mut ParameterUses<'_>,
    ) {
        let mut in_scope = Cow::Borrowed(params);
        let mut local_closures = Vec::new();
        for item in &block.items {
            let Some(binding) = LocalClosure::bound_by(item) else {
                self.require_item(item, &in_scope, uses);
                continue;
            };
            let before = uses.counts().clone();
            self.require_item(item, &in_scope, uses);
            local_closures.push(LocalClosure {
                binding,
                body_uses: uses.counts().since(&before),
            });
            in_scope.to_mut().push(binding);
        }
        for closure in local_closures.into_iter().rev() {
            uses.repeat_local_closure(closure.binding, closure.body_uses);
        }
    }

    fn require_item(
        &self,
        item: &TypedBodyItem,
        params: &[BindingId],
        uses: &mut ParameterUses<'_>,
    ) {
        match item {
            TypedBodyItem::Let(_, value) if Self::is_local(value) => {}
            TypedBodyItem::Let(_, value) | TypedBodyItem::Expr(value) => {
                self.require_expression(value, params, uses)
            }
        }
    }

    fn require_expression(
        &self,
        expr: &TypedExpr,
        params: &[BindingId],
        uses: &mut ParameterUses<'_>,
    ) {
        match &expr.kind {
            TypedExprKind::Fn(lambda) => self.require_lambda(lambda, params, uses),
            TypedExprKind::Control(control) => self.require_control(control, params, uses),
            TypedExprKind::Leaf(leaf) => self.require_leaf(leaf, params, uses),
            other => match PassedCall::of(expr) {
                Some(call) => self.require_call(call.callee, call.arguments, params, uses),
                None => self.require_nested(other, params, uses),
            },
        }
    }

    fn is_local(value: &TypedExpr) -> bool {
        matches!(value.kind, TypedExprKind::Leaf(TypedLeaf::Local(_)))
    }

    fn require_leaf(&self, leaf: &TypedLeaf, params: &[BindingId], uses: &mut ParameterUses<'_>) {
        if let TypedLeaf::Local(binding) = leaf {
            let taken = self.origin(*binding);
            if params.contains(&taken) {
                uses.record_kept_use(taken);
            }
        }
    }

    fn require_lambda(
        &self,
        lambda: &TypedLambda,
        params: &[BindingId],
        uses: &mut ParameterUses<'_>,
    ) {
        let before = uses.counts().clone();
        self.require_block(&lambda.body, params, uses);
        if lambda.body.repeats() {
            uses.repeat(uses.counts().since(&before));
        }
    }

    fn require_call(
        &self,
        callee: &TypedExpr,
        arguments: &[TypedArgument],
        params: &[BindingId],
        uses: &mut ParameterUses<'_>,
    ) {
        let calls_a_parameter = self.require_callee(callee, params, uses);
        self.require_arguments(arguments, callee, params, uses);
        if !calls_a_parameter {
            self.require_expression(callee, params, uses);
        }
    }

    fn require_callee(
        &self,
        callee: &TypedExpr,
        params: &[BindingId],
        uses: &mut ParameterUses<'_>,
    ) -> bool {
        let TypedExprKind::Leaf(TypedLeaf::Local(binding)) = &callee.kind else {
            return false;
        };
        let called = self.origin(*binding);
        if !params.contains(&called) {
            return false;
        }
        uses.record_call(called);
        true
    }

    fn origin(&self, binding: BindingId) -> BindingId {
        self.alias_origins.get(&binding).copied().unwrap_or(binding)
    }

    fn require_arguments(
        &self,
        arguments: &[TypedArgument],
        callee: &TypedExpr,
        params: &[BindingId],
        uses: &mut ParameterUses<'_>,
    ) {
        for (position, argument) in arguments.iter().enumerate() {
            let passed = self.local_origin(argument);
            match passed.filter(|passed| params.contains(passed)) {
                Some(passed) => uses.record_pass(passed, self.pass(callee, position, passed)),
                None => match Callback::passed(argument, self.received(callee, position)) {
                    Some(callback) => self.require_callback(&callback, params, uses),
                    None => self.require_expression(&argument.value, params, uses),
                },
            }
        }
    }

    fn local_origin(&self, argument: &TypedArgument) -> Option<BindingId> {
        match &argument.value.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => Some(self.origin(*binding)),
            _ => None,
        }
    }

    fn require_callback(
        &self,
        callback: &Callback<'_>,
        params: &[BindingId],
        uses: &mut ParameterUses<'_>,
    ) {
        let before = uses.counts().clone();
        self.require_lambda(callback.lambda(), params, uses);
        uses.record_callback(uses.counts().since(&before), callback.received());
    }

    fn pass(&self, callee: &TypedExpr, position: usize, passed: BindingId) -> Received {
        let received = self.received(callee, position);
        match self.function_parameters.target(callee, position) {
            Some(target) if self.passes.reaches(target, passed) => received.through_a_cycle(),
            _ => received,
        }
    }

    fn received(&self, callee: &TypedExpr, position: usize) -> Received {
        if self.is_never_called(callee, position) {
            return Received::Stored;
        }
        let kind = self.expected_kind(callee, position);
        (self.target(callee, position))
            .and_then(|target| self.parameters.kept_limits.get(target))
            .map_or(Received::Called(kind), |limit| Received::Kept {
                kind,
                limit,
            })
    }

    fn is_never_called(&self, callee: &TypedExpr, position: usize) -> bool {
        let target = self.target(callee, position);
        target.is_some_and(|target| self.carried.contains(target))
            || self.signatures.is_generic(callee, position)
    }

    fn require_control(
        &self,
        control: &TypedControl,
        params: &[BindingId],
        uses: &mut ParameterUses<'_>,
    ) {
        match control {
            TypedControl::Block(block) => self.require_block(block, params, uses),
            TypedControl::If(test, then, otherwise) => {
                self.require_expression(test, params, uses);
                uses.add_branches([then, otherwise].map(|branch| {
                    |uses: &mut ParameterUses<'_>| self.require_expression(branch, params, uses)
                }));
            }
            TypedControl::Match(matched) => {
                self.require_expression(&matched.value, params, uses);
                uses.add_branches(matched.arms.iter().map(|arm| {
                    |uses: &mut ParameterUses<'_>| self.require_block(&arm.body, params, uses)
                }));
            }
        }
    }

    fn require_nested(
        &self,
        kind: &TypedExprKind,
        params: &[BindingId],
        uses: &mut ParameterUses<'_>,
    ) {
        match kind {
            TypedExprKind::Recur(arguments) => self.require_recur(arguments, params, uses),
            TypedExprKind::Borrow(_, lent) if Self::is_local(lent) => {}
            TypedExprKind::Try { value, .. }
            | TypedExprKind::Borrow(_, value)
            | TypedExprKind::Deref(value)
            | TypedExprKind::TraitObject(value, _) => self.require_expression(value, params, uses),
            TypedExprKind::Struct(_) | TypedExprKind::Variant(..) | TypedExprKind::Assoc(..) => {
                self.require_value(kind, params, uses)
            }
            _ => unreachable!("the caller matches a nested expression"),
        }
    }

    fn require_recur(
        &self,
        arguments: &[TypedArgument],
        params: &[BindingId],
        uses: &mut ParameterUses<'_>,
    ) {
        for argument in arguments {
            let passes_parameter = matches!(
                &argument.value.kind,
                TypedExprKind::Leaf(TypedLeaf::Local(binding)) if params.contains(binding)
            );
            if !passes_parameter {
                self.require_expression(&argument.value, params, uses);
            }
        }
    }

    fn require_value(
        &self,
        kind: &TypedExprKind,
        params: &[BindingId],
        uses: &mut ParameterUses<'_>,
    ) {
        match kind {
            TypedExprKind::Struct(structure) => self.require_structure(structure, params, uses),
            TypedExprKind::Variant(_, arguments, _) => {
                for argument in arguments {
                    self.require_expression(argument, params, uses);
                }
            }
            TypedExprKind::Assoc(value, keys, item) => {
                self.require_expression(value, params, uses);
                for key in keys {
                    self.require_expression(key, params, uses);
                }
                self.require_expression(item, params, uses);
            }
            _ => unreachable!("the caller matches a value form"),
        }
    }

    fn require_structure(
        &self,
        structure: &TypedStructExpr,
        params: &[BindingId],
        uses: &mut ParameterUses<'_>,
    ) {
        for value in structure.children() {
            self.require_expression(value, params, uses);
        }
    }

    fn expected_kind(&self, callee: &TypedExpr, position: usize) -> ClosureKind {
        match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => self
                .value_parameters
                .get(binding)
                .and_then(|params| params.get(position))
                .map(|param| self.kind_of(*param))
                .unwrap_or(ClosureKind::Fn),
            TypedExprKind::Leaf(TypedLeaf::Global(_)) => {
                match self.function_parameters.target(callee, position) {
                    Some(target) => self.kind_of(target),
                    None => self.signatures.parameter_kind(callee, position),
                }
            }
            TypedExprKind::Fn(lambda) => lambda
                .params
                .get(position)
                .map(|param| self.kind_of(param.binding))
                .unwrap_or(ClosureKind::Fn),
            _ => ClosureKind::Fn,
        }
    }

    fn check_calls(&self, modules: &[TypedModule]) -> Vec<Diagnostic> {
        let mut diagnostics = Vec::new();
        for definition in modules.iter().flat_map(|module| &module.definitions) {
            self.check_expression(&definition.value, &mut diagnostics);
        }
        diagnostics
    }

    fn check_expression(&self, expr: &TypedExpr, diagnostics: &mut Vec<Diagnostic>) {
        match &expr.kind {
            _ if let Some(PassedCall { callee, arguments }) = PassedCall::of(expr) => {
                self.check_call(callee, arguments, diagnostics);
                self.check_expression(callee, diagnostics);
                for argument in arguments {
                    self.check_expression(&argument.value, diagnostics);
                }
            }
            TypedExprKind::Fn(lambda) => {
                for child in lambda.body.expressions() {
                    self.check_expression(child, diagnostics);
                }
            }
            _ => {
                for child in expr.children() {
                    self.check_expression(child, diagnostics);
                }
            }
        }
    }

    fn check_call(
        &self,
        callee: &TypedExpr,
        arguments: &[TypedArgument],
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        for (position, argument) in arguments.iter().enumerate() {
            if !Self::is_function(&argument.value.ty)
                || self.signatures.is_generic(callee, position)
            {
                continue;
            }
            let required = self.expected_kind(callee, position);
            let actual = self.values().kind(&argument.value);
            if !actual.meets(required) {
                self.report_mismatch(callee, argument, actual, required, diagnostics);
            }
        }
    }

    fn report_mismatch(
        &self,
        callee: &TypedExpr,
        argument: &TypedArgument,
        actual: ClosureKind,
        required: ClosureKind,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        let capture = self.values().capture(&argument.value);
        let callee_name = self.callee_name(callee);
        let called = capture
            .filter(|binding| self.kind_of(*binding) == actual)
            .and_then(|binding| Some((binding, self.called_capture(&argument.value, binding)?)));
        let diagnostic = match called {
            Some((binding, span)) => OwnershipProblems::closure_kind_mismatch_call(
                actual,
                required,
                self.bindings.get(binding).name(),
                callee_name.as_deref(),
                argument.value.span,
                span,
            ),
            None => self.capture_mismatch(argument, capture, actual, required, callee_name),
        };
        diagnostics.push(diagnostic);
    }

    fn capture_mismatch(
        &self,
        argument: &TypedArgument,
        capture: Option<BindingId>,
        actual: ClosureKind,
        required: ClosureKind,
        callee_name: Option<String>,
    ) -> Diagnostic {
        let capture_span = capture.and_then(|binding| self.capture_span(&argument.value, binding));
        if let Some(pipeline) =
            capture.filter(|binding| self.captures_pipeline(&argument.value, *binding))
        {
            return OwnershipProblems::pipeline_capture_mismatch(
                actual,
                required,
                self.bindings.get(pipeline).name(),
                argument.value.span,
                capture_span,
            );
        }
        OwnershipProblems::closure_kind_mismatch(
            actual,
            required,
            CapturedMove::of(&argument.value, self.bindings)
                .place(capture)
                .as_ref(),
            callee_name.as_deref(),
            argument.value.span,
            capture_span,
        )
    }

    fn captures_pipeline(&self, value: &TypedExpr, binding: BindingId) -> bool {
        let TypedExprKind::Fn(lambda) = &value.kind else {
            return false;
        };
        lambda
            .body
            .expressions()
            .find_map(|expr| Self::local_type(expr, binding))
            .is_some_and(|ty| self.pipelines.is_pipeline(ty))
    }

    fn local_type(expr: &TypedExpr, binding: BindingId) -> Option<&Type> {
        if let TypedExprKind::Leaf(TypedLeaf::Local(local)) = &expr.kind
            && *local == binding
        {
            return Some(&expr.ty);
        }
        expr.children()
            .into_iter()
            .find_map(|child| Self::local_type(child, binding))
    }

    fn called_capture(&self, value: &TypedExpr, binding: BindingId) -> Option<Span> {
        let TypedExprKind::Fn(lambda) = &value.kind else {
            return None;
        };
        Self::called_span(&lambda.body, binding)
    }

    fn called_span(block: &TypedBlock, binding: BindingId) -> Option<Span> {
        block
            .expressions()
            .find_map(|expr| Self::expression_called_span(expr, binding))
    }

    fn expression_called_span(expr: &TypedExpr, binding: BindingId) -> Option<Span> {
        if let TypedExprKind::Call(callee, _) = &expr.kind
            && let TypedExprKind::Leaf(TypedLeaf::Local(called)) = &callee.kind
            && *called == binding
        {
            return Some(callee.span);
        }
        expr.children()
            .into_iter()
            .find_map(|child| Self::expression_called_span(child, binding))
    }

    fn callee_name(&self, callee: &TypedExpr) -> Option<String> {
        match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(binding))
            | TypedExprKind::Leaf(TypedLeaf::Local(binding)) => {
                Some(self.bindings.get(*binding).name().to_string())
            }
            _ => None,
        }
    }

    fn capture_span(&self, value: &TypedExpr, _binding: BindingId) -> Option<Span> {
        let TypedExprKind::Fn(lambda) = &value.kind else {
            return None;
        };
        if lambda.kind == ClosureKind::FnMut {
            return lambda.facts.changed_capture.map(|(_, span)| span);
        }
        lambda.facts.first_moved_capture().map(|(_, span)| span)
    }

    fn called_mutable_bindings(&self, modules: &[TypedModule]) -> FxHashSet<BindingId> {
        let mut bindings = FxHashSet::default();
        for definition in modules.iter().flat_map(|module| &module.definitions) {
            self.collect_called(&definition.value, &mut bindings);
        }
        bindings
    }

    fn collect_called(&self, expr: &TypedExpr, bindings: &mut FxHashSet<BindingId>) {
        if let TypedExprKind::Call(callee, arguments) = &expr.kind {
            if self.values().kind(callee) == ClosureKind::FnMut {
                bindings.extend(callee.place_root());
            }
            self.collect_called(callee, bindings);
            for argument in arguments {
                self.collect_called(&argument.value, bindings);
            }
            return;
        }
        if let TypedExprKind::Fn(lambda) = &expr.kind {
            for child in lambda.body.expressions() {
                self.collect_called(child, bindings);
            }
            return;
        }
        for child in expr.children() {
            self.collect_called(child, bindings);
        }
    }

    fn patch_types(&self, modules: &mut [TypedModule]) {
        for definition in modules
            .iter_mut()
            .flat_map(|module| module.definitions.iter_mut())
        {
            let lambda = match &definition.value.kind {
                TypedExprKind::Fn(lambda) => Rc::clone(lambda),
                _ => continue,
            };
            self.patch_expression_types(&mut definition.value, !definition.written_result);
            if let Type::Function(_, parameters, result) = &mut definition.scheme.body {
                self.patch_function(parameters, result, &lambda, !definition.written_result);
            }
        }
    }

    fn patch_expression_types(&self, expr: &mut TypedExpr, patch_result: bool) {
        if let TypedExprKind::Fn(lambda) = &mut expr.kind {
            let lambda = Rc::make_mut(lambda);
            for param in &mut lambda.params {
                Self::patch_parameter(param.binding, &mut param.ty, &self.parameters.kinds);
            }
            if let Type::Function(_, parameters, result) = &mut expr.ty {
                self.patch_function(parameters, result, lambda, patch_result);
            }
            for child in lambda.body.expressions_mut() {
                self.patch_expression_types(child, true);
            }
            return;
        }
        self.patch_taken_type(expr);
        self.patch_pattern_types(expr);
        for child in expr.children_mut() {
            self.patch_expression_types(child, true);
        }
    }

    fn patch_taken_type(&self, expr: &mut TypedExpr) {
        if matches!(
            expr.kind,
            TypedExprKind::Call(..)
                | TypedExprKind::Control(_)
                | TypedExprKind::Try { .. }
                | TypedExprKind::Struct(TypedStructExpr::Field(..))
        ) {
            let taken = self.values().kind(expr);
            if let Type::Function(kind, _, _) = &mut expr.ty {
                *kind = taken;
            }
        }
    }

    fn patch_pattern_types(&self, expr: &mut TypedExpr) {
        if let TypedExprKind::Control(TypedControl::Match(matched)) = &mut expr.kind {
            for binder in (matched.arms.iter_mut()).flat_map(|arm| arm.pattern.binders_mut()) {
                if let Type::Function(kind, _, _) = &mut binder.ty {
                    *kind = self.kind_of(binder.binding);
                }
            }
        }
    }

    fn patch_function(
        &self,
        parameters: &mut [Type],
        result: &mut Type,
        lambda: &TypedLambda,
        patch_result: bool,
    ) {
        for (parameter, binder) in parameters.iter_mut().zip(&lambda.params) {
            Self::patch_parameter(binder.binding, parameter, &self.parameters.kinds);
        }
        if patch_result {
            self.give_returned_kinds(result, &lambda.body);
        }
    }

    fn patch_parameter(binding: BindingId, ty: &mut Type, parameter_kinds: &KindMap) {
        if let Type::Function(kind, _, _) = ty {
            *kind = parameter_kinds.kind(binding);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::rc::Rc;

    use super::{CaptureReport, ClosureKinds};
    use crate::core::BindingId;
    use crate::ownership::kind_sources::KindSources;
    use crate::ownership::lambda_address::LambdaAddress;
    use crate::ownership::lambda_source::LambdaSource;

    struct KindsFixture {
        source: LambdaSource,
    }

    impl KindsFixture {
        const NESTED_CLOSURES: &str = "
            (defn keep (model) model)
            (defn main ()
              (local model (str \"Leaf\"))
              (local make (str \"Nissan\"))
              (local announce (fn ()
                (local shown (fn () (keep model)))
                (shown)))
              (local repeat (fn ()
                (local again announce)
                (again)))
              (repeat))";

        fn new() -> Self {
            Self {
                source: LambdaSource::new(Self::NESTED_CLOSURES),
            }
        }

        fn kinds(&self) -> ClosureKinds<'_> {
            let program = self.source.program();
            ClosureKinds::new(KindSources::of(program, &program.modules))
        }

        fn analyze(&self, kinds: &mut ClosureKinds, name: &str) -> CaptureReport {
            kinds.analyze_lambda(self.source.lambda(name))
        }

        fn has_reusable_report(&self, kinds: &ClosureKinds, name: &str) -> bool {
            let address = LambdaAddress::of(self.source.lambda(name));
            kinds.reusable_reports.contains_key(&address)
        }

        fn store_reusable_report_moving(&self, kinds: &mut ClosureKinds, name: &str, moved: &str) {
            let moved = self.source.binder(moved);
            let report = CaptureReport {
                moved: BTreeMap::from([(moved.binding, moved.span)]),
                changed: BTreeMap::new(),
            };
            let address = LambdaAddress::of(self.source.lambda(name));
            kinds.reusable_reports.insert(address, report);
        }

        fn binding(&self, name: &str) -> BindingId {
            self.source.binder(name).binding
        }
    }

    #[test]
    fn a_lambda_that_binds_no_function_has_a_reusable_report() {
        let fixture = KindsFixture::new();
        let mut kinds = fixture.kinds();
        fixture.analyze(&mut kinds, "shown");
        assert!(fixture.has_reusable_report(&kinds, "shown"));
    }

    #[test]
    fn a_lambda_that_binds_a_function_has_no_reusable_report() {
        let fixture = KindsFixture::new();
        let mut kinds = fixture.kinds();
        fixture.analyze(&mut kinds, "announce");
        assert!(!fixture.has_reusable_report(&kinds, "announce"));
    }

    #[test]
    fn a_lambda_that_rebinds_an_outer_closure_has_no_reusable_report() {
        let fixture = KindsFixture::new();
        let mut kinds = fixture.kinds();
        fixture.analyze(&mut kinds, "repeat");
        assert!(!fixture.has_reusable_report(&kinds, "repeat"));
    }

    #[test]
    fn an_enclosing_lambda_reuses_the_report_of_a_lambda_inside_it() {
        let fixture = KindsFixture::new();
        let mut kinds = fixture.kinds();
        fixture.store_reusable_report_moving(&mut kinds, "shown", "make");
        let report = fixture.analyze(&mut kinds, "announce");
        let moved: Vec<BindingId> = report.moved.into_keys().collect();
        assert_eq!(moved, [fixture.binding("make")]);
    }

    #[test]
    fn forgetting_lambda_analyses_drops_every_reusable_report() {
        let fixture = KindsFixture::new();
        let mut kinds = fixture.kinds();
        fixture.analyze(&mut kinds, "shown");
        kinds.forget_lambda_analyses();
        assert!(!fixture.has_reusable_report(&kinds, "shown"));
    }

    #[test]
    fn forgetting_lambda_analyses_drops_every_collected_definition_set() {
        let fixture = KindsFixture::new();
        let mut kinds = fixture.kinds();
        let shown = fixture.source.lambda("shown");
        let first = kinds.definitions.of(shown);
        kinds.forget_lambda_analyses();
        assert!(!Rc::ptr_eq(&first, &kinds.definitions.of(shown)));
    }

    #[test]
    fn recomputing_lambdas_forgets_the_analyses_of_each_definition() {
        let fixture = KindsFixture::new();
        let mut kinds = fixture.kinds();
        let mut patched = LambdaSource::new(KindsFixture::NESTED_CLOSURES);
        kinds.recompute_lambdas(patched.modules_mut());
        assert!(kinds.reusable_reports.is_empty());
    }
}
