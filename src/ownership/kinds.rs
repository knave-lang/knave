use std::borrow::Cow;
use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};

use super::callback::Callback;
use super::captured_move::CapturedMove;
use super::closure_passes::ClosurePasses;
use super::closure_takers::ClosureTakers;
use super::definitions::LocalDefinitions;
use super::function_parameters::FunctionParameters;
use super::held_closures::{
    BindingClosures, CallSignatures, CaptureReport, ChangedHolders, ClosureValue, ClosureValues,
    Copying, FoundClosures, HeldClosureKinds, HeldTypes, HolderParts, KindMap, KindMaps,
    KnownKinds, ParameterKinds,
};
use super::instantiated_copies::InstantiatedCopies;
use super::kind_sources::KindSources;
use super::lambda_address::LambdaAddress;
use super::parameter_passes::ParameterPasses;
use super::parameter_uses::ParameterUses;
use super::problems::OwnershipProblems;
use super::read_usage::ReadUsage;
use super::received::Received;
use super::required_kinds::RequiredKinds;
use super::subtree::Subtree;
use super::tested_parts::TestedParts;
use super::update_bases::UpdateBases;
use super::use_counts::UseCounts;
use crate::core::{BindingArena, BindingId, FieldLabel, ReferenceKind};
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::{
    Borrow, ClosureKind, DeclaredHolders, FieldCopies, FieldPlace, JudgedDefinitions, PassedCall,
    Pipelines, TemplateBorrows, Type, TypeDeclarations, TypedArgument, TypedBlock, TypedBodyItem,
    TypedControl, TypedDefinition, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf, TypedMatch,
    TypedModule, TypedPattern, TypedStructExpr,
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
    passes: ParameterPasses,
    signatures: CallSignatures<'a>,
    written_parameter_kinds: FxHashMap<BindingId, ClosureKind>,
    results: HeldTypes,
    definitions: LocalDefinitions,
    reusable_reports: FxHashMap<LambdaAddress, CaptureReport>,
    registered_function_bindings: usize,
}

impl<'a> ClosureKinds<'a> {
    pub fn new(sources: KindSources<'a>) -> Self {
        Self {
            copy: sources.copy,
            types: sources.declarations.types(),
            bindings: sources.bindings,
            template_borrows: sources.template_borrows,
            parameters: ParameterKinds::from(sources.written_parameter_kinds.clone()),
            binding_closures: BindingClosures::default(),
            value_parameters: FxHashMap::default(),
            closure_passes: sources.closure_passes,
            pipelines: Pipelines::new(sources.declarations.types().rust_types()),
            function_parameters: sources.function_parameters,
            passes: sources.passes,
            signatures: sources.signatures,
            written_parameter_kinds: sources.written_parameter_kinds,
            results: HeldTypes::default(),
            definitions: LocalDefinitions::default(),
            reusable_reports: FxHashMap::default(),
            registered_function_bindings: 0,
        }
    }

    pub fn run(mut self, modules: &mut [TypedModule], copies: &FieldCopies) -> KindReport {
        let closure_takers = ClosureTakers::of(modules);
        self.settle_kept_limits(&closure_takers.lambdas_in(modules));
        loop {
            let known = KnownKinds::of(self.kind_maps());
            self.recompute_lambdas(modules);
            self.recompute_results(modules);
            self.recompute_parameter_kinds(modules, &closure_takers);
            if known.agrees_with(self.kind_maps()) {
                break;
            }
        }
        let diagnostics = self.check_calls(copies, modules);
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
            report.write_facts(&mut lambda.facts);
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
            parameters: self.parameters.kinds(),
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
            Some(place) if own.contains(&place.root) => CaptureReport::default(),
            Some(place) if ReadUsage::Move.may_move_field(read, &place) => {
                self.take_place(&place, read.span, self.copying_of_read(read))
            }
            _ => self.scan_nested(read, &read.kind, own),
        }
    }

    fn copying_of_read(&self, read: &TypedExpr) -> Copying {
        let held = self.values().held_type(read);
        self.copy.of_type(held.as_ref().unwrap_or(&read.ty))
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
            report.take(*binding, expr.span, self.copying(*binding, &expr.ty));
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
            report.change(root, expr.span);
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
            Some(place) if own.contains(&place.root) => CaptureReport::default(),
            Some(place) => {
                let held = self.values().held_type(base);
                let updated = held.as_ref().map_or(&update.ty, Type::referent);
                self.record_unlisted_moves(&place, base.span, updated, fields)
            }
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
        updated: &Type,
        fields: &[(FieldLabel, TypedExpr)],
    ) -> CaptureReport {
        let bases = UpdateBases::new(self.types.structs(), self.copy.rules());
        let unlisted = bases.unlisted_fields(updated, fields);
        let copying = self.copy.of_parts(unlisted.iter().map(|(_, field)| field));
        self.take_place(place, span, copying)
    }

    fn take_place(&self, place: &FieldPlace, span: Span, copying: Copying) -> CaptureReport {
        let mut report = CaptureReport::default();
        let of_root = self.copying(place.root, place.root_type);
        report.take(place.root, span, copying.min(of_root));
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
        let changed = ChangedHolders::new(self.values(), &self.signatures, self.parts());
        for (holder, held) in changed.by_call(callee, arguments) {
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
        let kinds = self.values().kinds(callee);
        if kinds.taken() == ClosureKind::FnMut {
            report.change(root, callee.span);
        }
        report.take(root, callee.span, Copying::of_called(kinds));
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
            report.change(root, argument.value.span);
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
        matched: &TypedMatch,
        own: &FxHashSet<BindingId>,
        usage: ReadUsage,
    ) -> CaptureReport {
        let held = self.values().held_type(&matched.value);
        let mut report = self.scan_matched_value(matched, held.as_ref(), own);
        for arm in &matched.arms {
            if let Some(held) = &held {
                self.register_pattern(&arm.pattern, held);
            }
            report.merge(self.scan_block(&arm.body, own, usage));
        }
        report
    }

    fn scan_matched_value(
        &mut self,
        matched: &TypedMatch,
        held: Option<&Type>,
        own: &FxHashSet<BindingId>,
    ) -> CaptureReport {
        match matched.value.field_place() {
            Some(place) if own.contains(&place.root) => CaptureReport::default(),
            Some(place) if !TestedParts::hold_the_whole_value(matched) => {
                let copying = self.copying_of_matched_parts(matched, held);
                self.take_place(&place, matched.value.span, copying)
            }
            _ => self.scan_expression(&matched.value, own, ReadUsage::Move),
        }
    }

    fn copying_of_matched_parts(&self, matched: &TypedMatch, held: Option<&Type>) -> Copying {
        if TestedParts::move_in(matched, self.copy.program()) {
            return Copying::Moves;
        }
        (self.copy).of_parts(self.parts().types_bound_in(matched, held))
    }

    fn copying(&self, binding: BindingId, ty: &Type) -> Copying {
        if !Self::is_function(ty) {
            let held = self.binding_closures.held_by(binding);
            return self.copy.of_type(held.unwrap_or(ty));
        }
        if self.is_kept_closure(binding) {
            return Copying::Moves;
        }
        Copying::of_closure(self.values().binding_kinds(binding))
    }

    fn is_kept_closure(&self, binding: BindingId) -> bool {
        self.parameters.kept_limit(binding).is_some()
            && !self.passes.carried().is_function_pointer(binding)
    }

    fn kind_of(&self, binding: BindingId) -> ClosureKind {
        self.values().binding_kinds(binding).named()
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

    fn recompute_parameter_kinds(&mut self, modules: &[TypedModule], takers: &ClosureTakers) {
        let closure_takers = takers.lambdas_in(modules);
        self.settle_widest_kinds(&closure_takers);
        let required = self.settle_kept_limits(&closure_takers);
        let kinds = required.raised_to(&self.passed_kinds(modules), self.passes.widest());
        self.parameters.replace_kinds(kinds);
    }

    fn settle_kept_limits(&mut self, closure_takers: &[&TypedLambda]) -> RequiredKinds {
        loop {
            let required = self.required_kinds(closure_takers);
            let limits = required.limits();
            let settled = self.parameters.has_kept_limits(&limits);
            self.parameters.replace_kept_limits(limits);
            if settled {
                return required;
            }
        }
    }

    fn settle_widest_kinds(&mut self, closure_takers: &[&TypedLambda]) {
        let nothing_known = ParameterKinds::default();
        self.passes.replace_widest(nothing_known.clone());
        let known = self.parameters.clone();
        let taken =
            (closure_takers.iter()).flat_map(|lambda| ClosureTakers::closures_taken_by(lambda));
        let mut widest = self.written_kinds().widest(taken, &known);
        loop {
            let kinds = widest.raised_to(known.kinds(), &nothing_known);
            self.parameters.replace_kinds(kinds);
            self.parameters.replace_kept_limits(widest.limits());
            let narrowed = self.required_kinds(closure_takers);
            if narrowed == widest {
                break;
            }
            widest = narrowed;
        }
        (self.passes).replace_widest(std::mem::replace(&mut self.parameters, known));
    }

    fn required_kinds(&self, closure_takers: &[&TypedLambda]) -> RequiredKinds {
        let mut required = self.written_kinds();
        for lambda in closure_takers {
            self.lambda_requirements(lambda, &mut required);
        }
        required.sharing_cycles(self.passes.graph())
    }

    fn written_kinds(&self) -> RequiredKinds {
        let written = self.written_parameter_kinds.clone();
        RequiredKinds::starting_from(written, self.passes.carried())
    }

    fn passed_kinds(&self, modules: &[TypedModule]) -> KindMap {
        let mut passed = KindMap::default();
        let calls = (modules.iter().flat_map(|module| &module.definitions))
            .filter(|definition| self.passes.carried().are_passed_in(definition))
            .flat_map(|definition| Subtree::of(&definition.value))
            .filter_map(PassedCall::of);
        for call in calls {
            self.raise_to_passed(&call, &mut passed);
        }
        passed
    }

    fn raise_to_passed(&self, call: &PassedCall<'_>, passed: &mut KindMap) {
        for (position, argument) in call.arguments.iter().enumerate() {
            if let Some(target) = self.target(call.callee, position) {
                passed.raise(target, self.values().kinds(&argument.value).named());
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

    fn lambda_requirements(&self, lambda: &TypedLambda, required: &mut RequiredKinds) {
        let params: Vec<BindingId> = ClosureTakers::closures_taken_by(lambda).collect();
        let mut uses = ParameterUses::under(self.passes.carried().kept_passes(&params));
        self.require_block(&lambda.body, &params, &mut uses);
        if lambda.body.repeats() {
            uses.repeat(uses.counts().clone());
        }
        for param in &params {
            if self.written_parameter_kinds.contains_key(param) {
                continue;
            }
            uses.require_in(required, *param, self.closure_passes.strongest_kind(*param));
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
            let taken = self.passes.origin(*binding);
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
        let called = self.passes.origin(*binding);
        if !params.contains(&called) {
            return false;
        }
        uses.record_call(called);
        true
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
                None => match Callback::passed(argument, self.widest_received(callee, position)) {
                    Some(callback) => self.require_callback(&callback, params, uses),
                    None => self.require_expression(&argument.value, params, uses),
                },
            }
        }
    }

    fn local_origin(&self, argument: &TypedArgument) -> Option<BindingId> {
        match &argument.value.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => Some(self.passes.origin(*binding)),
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
        if self.value_parameters.contains_key(&passed) {
            return self.widest_received(callee, position);
        }
        let received = self.received(callee, position);
        match self.function_parameters.target(callee, position) {
            Some(target) if self.passes.graph().reaches(target, passed) => {
                received.through_a_cycle()
            }
            _ => received,
        }
    }

    fn widest_received(&self, callee: &TypedExpr, position: usize) -> Received {
        let received = self.received(callee, position);
        match self.target(callee, position) {
            Some(target) => received.widened_to(self.passes.widest().limit(target)),
            None => received,
        }
    }

    fn received(&self, callee: &TypedExpr, position: usize) -> Received {
        if self.is_never_called(callee, position) {
            return Received::Stored;
        }
        let kind = self.expected_kind(callee, position);
        (self.target(callee, position))
            .and_then(|target| self.parameters.kept_limit(target))
            .map_or(Received::Called(kind), |limit| Received::Kept {
                kind,
                limit,
            })
    }

    fn is_never_called(&self, callee: &TypedExpr, position: usize) -> bool {
        let target = self.target(callee, position);
        target.is_some_and(|target| self.passes.carried().contains(target))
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
            TypedExprKind::Leaf(TypedLeaf::Global(_, _)) => {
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

    fn check_calls(&self, copies: &FieldCopies, modules: &[TypedModule]) -> Vec<Diagnostic> {
        let mut diagnostics = Vec::new();
        let judged = JudgedDefinitions::new(copies).of(modules);
        judged.for_each(|judged| self.check_expression(&judged.value, &mut diagnostics));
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
            let actual = self.values().kinds(&argument.value).named();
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
            TypedExprKind::Leaf(TypedLeaf::Global(binding, _))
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
            if self.values().kinds(callee).named() == ClosureKind::FnMut {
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
                Self::patch_parameter(param.binding, &mut param.ty, self.parameters.kinds());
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
            let kinds = self.values().kinds(expr);
            let taken = match expr.kind {
                TypedExprKind::Control(_) => kinds.taken(),
                _ => kinds.named(),
            };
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
            Self::patch_parameter(binder.binding, parameter, self.parameters.kinds());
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
    use std::rc::Rc;

    use super::{CaptureReport, ClosureKinds, Copying};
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
        const HELD_CLOSURES: &str = "
            (defn main ()
              (local hold (fn ()
                (local held (some (fn () 1)))
                (match held ((some _) 1) (none 0))))
              (local open (fn ()
                (match (some (fn () 1))
                  ((some run) (run))
                  (none 0))))
              (+ (hold) (open)))";
        const ALIASED_CLOSURE: &str = "
            (defn main ()
              (local start (fn ()
                (local twice (fn (action) (action) (action)))
                (local again twice)
                (again (fn () (println 1)))))
              (start))";

        fn new() -> Self {
            Self::of(Self::NESTED_CLOSURES)
        }

        fn of(text: &str) -> Self {
            Self {
                source: LambdaSource::new(text),
            }
        }

        fn kinds(&self) -> ClosureKinds<'_> {
            let program = self.source.program();
            ClosureKinds::new(KindSources::of(program, &program.modules))
        }

        fn analyze(&self, kinds: &mut ClosureKinds, name: &str) -> CaptureReport {
            kinds.analyze_lambda(self.source.lambda(name))
        }

        fn parameters(&self, kinds: &ClosureKinds, name: &str) -> Option<Vec<BindingId>> {
            kinds.value_parameters_of(self.source.bound(name))
        }

        fn has_reusable_report(&self, kinds: &ClosureKinds, name: &str) -> bool {
            let address = LambdaAddress::of(self.source.lambda(name));
            kinds.reusable_reports.contains_key(&address)
        }

        fn store_reusable_report_moving(&self, kinds: &mut ClosureKinds, name: &str, moved: &str) {
            let moved = self.source.binder(moved);
            let mut report = CaptureReport::default();
            report.take(moved.binding, moved.span, Copying::Moves);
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
    fn a_lambda_that_binds_a_holder_of_a_function_has_no_reusable_report() {
        let fixture = KindsFixture::of(KindsFixture::HELD_CLOSURES);
        let mut kinds = fixture.kinds();
        fixture.analyze(&mut kinds, "hold");
        assert!(!fixture.has_reusable_report(&kinds, "hold"));
    }

    #[test]
    fn a_lambda_whose_pattern_binds_a_function_has_no_reusable_report() {
        let fixture = KindsFixture::of(KindsFixture::HELD_CLOSURES);
        let mut kinds = fixture.kinds();
        fixture.analyze(&mut kinds, "open");
        assert!(!fixture.has_reusable_report(&kinds, "open"));
    }

    #[test]
    fn an_alias_of_a_closure_has_the_parameters_of_the_closure() {
        let fixture = KindsFixture::of(KindsFixture::ALIASED_CLOSURE);
        let mut kinds = fixture.kinds();
        fixture.analyze(&mut kinds, "start");
        let parameters = fixture.parameters(&kinds, "twice");
        assert!(parameters.is_some());
        assert_eq!(fixture.parameters(&kinds, "again"), parameters);
    }

    #[test]
    fn an_enclosing_lambda_reuses_the_report_of_a_lambda_inside_it() {
        let fixture = KindsFixture::new();
        let mut kinds = fixture.kinds();
        fixture.store_reusable_report_moving(&mut kinds, "shown", "make");
        let report = fixture.analyze(&mut kinds, "announce");
        assert!(report.takes(fixture.binding("make")));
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
