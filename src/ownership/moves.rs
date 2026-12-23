use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};

use super::bound_closure_kinds::BoundClosureKinds;
use super::bound_field_moves::BoundFieldMoves;
use super::captured_use::CapturedUse;
use super::closure_results::ClosureResults;
use super::deferred_closure_locals::DeferredClosureLocals;
use super::lambda_parameters::LambdaParameters;
use super::move_report::MoveReport;
use super::moved_captures::MovedCaptures;
use super::moved_definition_problems::MovedDefinitionProblems;
use super::moved_place::MovedPlace;
use super::moved_use::MovedUse;
use super::moved_value_problems::{CopyBound, MovedValueProblems};
use super::moved_values::{FieldPath, MoveSite, MovedValues};
use super::moving_read::MovingRead;
use super::mutation::ChangedValues;
use super::owned_bindings::OwnedBindings;
use super::owned_closures::OwnedClosures;
use super::pending_diagnostic::PendingDiagnostic;
use super::problems::OwnershipProblems;
use super::read_usage::ReadUsage;
use super::repeats::{NextPass, RepeatingBody};
use super::stored_definitions::StoredDefinitions;
use super::update_bases::UpdateBases;
use super::update_order::StructUpdateOrder;
use crate::core::{BindingArena, BindingId, FieldLabel};
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::{
    ClosureKind, CopyRules, FieldPlace, GenericId, GenericParam, InferredCopies, PassedCall,
    Pipelines, TemplateBorrows, Type, TypeDeclarations, TypedArgument, TypedAssignment, TypedBlock,
    TypedBodyItem, TypedControl, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf, TypedProgram,
    TypedStructExpr,
};

pub struct MoveChecker<'a> {
    copy: CopyRules<'a>,
    types: &'a TypeDeclarations,
    bindings: &'a BindingArena,
    template_borrows: &'a TemplateBorrows,
    generics: &'a FxHashMap<GenericId, GenericParam>,
    pipelines: Pipelines<'a>,
    stored_definitions: &'a StoredDefinitions,
    changed: ChangedValues,
    moved: MovedValues,
    repeating: Option<RepeatingBody>,
    moved_by_earlier_pass: MovedValues,
    closure_kinds: BoundClosureKinds<'a>,
    deferred_locals: DeferredClosureLocals,
    reported: FxHashSet<BindingId>,
    parameters: LambdaParameters,
    bound_field_moves: BoundFieldMoves,
    inferred_copies: InferredCopies,
    diagnostics: Vec<PendingDiagnostic>,
}

impl<'a> MoveChecker<'a> {
    pub fn new(
        program: &'a TypedProgram,
        stored_definitions: &'a StoredDefinitions,
        results: ClosureResults<'a>,
    ) -> Self {
        let types = program.declarations.types();
        Self {
            copy: CopyRules::new(&program.declarations, &program.generics),
            types,
            bindings: &program.bindings,
            template_borrows: &program.template_borrows,
            generics: &program.generics,
            pipelines: Pipelines::new(types.rust_types()),
            stored_definitions,
            changed: ChangedValues::default(),
            moved: MovedValues::default(),
            repeating: None,
            moved_by_earlier_pass: MovedValues::default(),
            closure_kinds: BoundClosureKinds::new(OwnedBindings::new(results)),
            deferred_locals: DeferredClosureLocals::default(),
            reported: FxHashSet::default(),
            parameters: LambdaParameters::default(),
            bound_field_moves: BoundFieldMoves::default(),
            inferred_copies: InferredCopies::default(),
            diagnostics: Vec::new(),
        }
    }

    pub fn owning_functions(mut self, owned: impl Iterator<Item = BindingId>) -> Self {
        owned.for_each(|binding| self.closure_kinds.owned_mut().record_owned(binding));
        self
    }

    pub fn check(mut self, enclosing: BindingId, lambda: &TypedLambda) -> MoveReport {
        self.parameters = LambdaParameters::of(lambda);
        self.changed = ChangedValues::of(lambda, enclosing);
        self.block(&lambda.body, ReadUsage::Move);
        self.report()
    }

    pub fn check_value(mut self, value: &TypedExpr) -> MoveReport {
        self.expr(value, ReadUsage::Move);
        self.report()
    }

    fn report(self) -> MoveReport {
        MoveReport {
            problems: self.bound_field_moves.settle(self.diagnostics),
            inferred_copies: self.inferred_copies,
        }
    }

    fn expr(&mut self, expr: &TypedExpr, usage: ReadUsage) {
        match &expr.kind {
            TypedExprKind::Leaf(leaf) => self.leaf(leaf, expr, usage),
            TypedExprKind::Assign(assignment)
                if let Some(local) = self.deferred_locals.refilled_local(assignment) =>
            {
                self.refill(local, assignment)
            }
            _ if let Some(call) = PassedCall::of(expr) => self.call(call.callee, call.arguments),
            TypedExprKind::Control(control) => self.control(control, usage),
            TypedExprKind::Struct(structure) => self.structure(expr, structure, usage),
            other => self.nested_expr(expr, other),
        }
    }

    fn refill(&mut self, local: BindingId, assignment: &TypedAssignment) {
        let (position, value) = (assignment.value_position(), assignment.value());
        let usage = self.argument_usage(&assignment.template, position, value);
        self.expr(&value.value, usage);
        self.moved.retain(|moved| moved != local);
    }

    fn nested_expr(&mut self, expr: &TypedExpr, kind: &TypedExprKind) {
        match kind {
            TypedExprKind::Recur(arguments) => self.recur(arguments),
            TypedExprKind::Variant(_, arguments, _) => self.expressions(arguments),
            TypedExprKind::Assoc(value, keys, item) => self.assoc(value, keys, item),
            TypedExprKind::TraitObject(value, _) => self.expr(value, ReadUsage::Move),
            _ => self.value_kind(expr, kind),
        }
    }

    fn value_kind(&mut self, expr: &TypedExpr, kind: &TypedExprKind) {
        match kind {
            TypedExprKind::Try { .. } | TypedExprKind::Borrow(..) | TypedExprKind::Deref(..) => {
                self.written(expr)
            }
            TypedExprKind::Fn(lambda) => self.deferred_closure(lambda),
            _ => unreachable!("the caller matches a nested expression"),
        }
    }

    fn expressions(&mut self, arguments: &[TypedExpr]) {
        arguments
            .iter()
            .for_each(|argument| self.expr(argument, ReadUsage::Move));
    }

    fn assoc(&mut self, value: &TypedExpr, keys: &[TypedExpr], item: &TypedExpr) {
        self.expr(value, ReadUsage::Move);
        self.expressions(keys);
        self.expr(item, ReadUsage::Move);
    }

    fn leaf(&mut self, leaf: &TypedLeaf, expr: &TypedExpr, usage: ReadUsage) {
        match leaf {
            TypedLeaf::Local(binding) => self.local(*binding, expr, usage),
            TypedLeaf::Global(binding) if usage == ReadUsage::Move => {
                self.stored_definition(*binding, expr)
            }
            _ => {}
        }
    }

    fn stored_definition(&mut self, binding: BindingId, expr: &TypedExpr) {
        let moves_stored_value = self.stored_definitions.contains(binding)
            && !self.copy.is_copy(&expr.ty)
            && !matches!(expr.ty, Type::Function(..));
        if !moves_stored_value {
            return;
        }
        let problems = MovedDefinitionProblems::new(self.pipelines, self.bindings);
        self.diagnostics.push(problems.moved(binding, expr).into());
    }

    fn written(&mut self, expr: &TypedExpr) {
        match &expr.kind {
            TypedExprKind::Borrow(_, value) | TypedExprKind::Deref(value) => {
                self.expr(value, ReadUsage::Borrow)
            }
            TypedExprKind::Try { value, .. } => self.expr(value, ReadUsage::Move),
            _ => unreachable!("the caller matches a written form"),
        }
    }

    fn structure(&mut self, expr: &TypedExpr, structure: &TypedStructExpr, usage: ReadUsage) {
        match structure {
            TypedStructExpr::Field(owner, _) => self.field_read(expr, owner, usage),
            TypedStructExpr::New(_, fields) => self.field_values(fields),
            TypedStructExpr::Update(_, base, fields) => self.update(expr, base, fields),
        }
    }

    fn update(&mut self, update: &TypedExpr, base: &TypedExpr, fields: &[(FieldLabel, TypedExpr)]) {
        match StructUpdateOrder::of(base) {
            StructUpdateOrder::FieldsBeforePlace(place) => {
                self.field_values(fields);
                let bases = UpdateBases::new(self.types.structs(), &self.copy);
                let unlisted = bases.unlisted_fields(update, fields);
                let moved = bases.moved_fields(&unlisted);
                self.unlisted_read(&place, Self::root_span(base), &unlisted);
                self.move_fields(&place, MovingRead::of(base), moved);
            }
            StructUpdateOrder::BaseFirst => {
                self.expr(base, ReadUsage::Move);
                self.field_values(fields);
            }
        }
    }

    fn field_values(&mut self, fields: &[(FieldLabel, TypedExpr)]) {
        fields
            .iter()
            .for_each(|(_, value)| self.expr(value, ReadUsage::Move));
    }

    fn field_read(&mut self, read: &TypedExpr, owner: &TypedExpr, usage: ReadUsage) {
        let Some(place) = read.field_place() else {
            return self.expr(owner, ReadUsage::Borrow);
        };
        self.place_read(&place, Self::root_span(read));
        if usage.moves_field(read, &place, &self.copy) {
            self.move_field(&place, MovingRead::of(read));
        }
    }

    fn place_read(&mut self, place: &FieldPlace, span: Span) {
        if let Some(site) = self.moved.site_overlapping(place.root, place.names()) {
            self.use_after_move(place, span, &site);
        }
    }

    fn unlisted_read(&mut self, place: &FieldPlace, span: Span, unlisted: &[(Rc<str>, Type)]) {
        let site = unlisted.iter().find_map(|(field, _)| {
            let field_path = place.names().chain(std::iter::once(&**field));
            self.moved.site_overlapping(place.root, field_path)
        });
        if let Some(site) = site {
            self.use_after_move(place, span, &site);
        }
    }

    fn root_span(read: &TypedExpr) -> Span {
        match &read.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(owner, _)) => Self::root_span(owner),
            _ => read.span,
        }
    }

    fn move_fields(&mut self, place: &FieldPlace, read: MovingRead, moving: Vec<Rc<str>>) {
        let moved = MovedPlace::of(place, self.bindings).owned();
        let site = MoveSite::Field { read, place: moved };
        for field in moving {
            let mut path = Self::field_path(place);
            path.push(field);
            self.moved.move_field(place.root, path, site.clone());
        }
    }

    fn move_field(&mut self, place: &FieldPlace, read: MovingRead) {
        if self.copy.is_copy(place.root_type) {
            return;
        }
        let path = place.names();
        let earlier = self.moved.site_overlapping(place.root, path);
        self.bound_field_moves.record_moved_again(earlier);
        let moved = MovedPlace::of(place, self.bindings);
        let site = self.bound_field_moves.field_site(read, moved);
        self.moved
            .move_field(place.root, Self::field_path(place), site);
    }

    fn field_path(place: &FieldPlace) -> FieldPath {
        place.path.iter().map(|label| label.name.clone()).collect()
    }

    fn control(&mut self, control: &TypedControl, usage: ReadUsage) {
        match control {
            TypedControl::Block(block) => self.block(block, usage),
            TypedControl::If(test, then, otherwise) => self.branches(test, then, otherwise, usage),
            TypedControl::Match(matched) => {
                self.expr(&matched.value, ReadUsage::of_scrutinee(matched, &self.copy));
                let before = self.moved.clone();
                let mut arm_moves = Vec::new();
                for arm in &matched.arms {
                    self.moved.clone_from(&before);
                    self.block(&arm.body, usage);
                    arm_moves.push(self.moved.clone());
                }
                self.moved = before;
                for moved in arm_moves {
                    self.moved.merge(moved);
                }
            }
        }
    }

    fn closure(&mut self, lambda: &TypedLambda) {
        if let Some(next) = self.pass(lambda).next_pass(lambda) {
            self.repeat(lambda, next);
        }
    }

    fn pass(&mut self, lambda: &TypedLambda) -> RepeatingBody {
        let enclosing = self.repeating.replace(RepeatingBody::enter(&self.moved));
        self.block(&lambda.body, ReadUsage::Move);
        std::mem::replace(&mut self.repeating, enclosing).expect("the pass entered a body")
    }

    fn repeat(&mut self, lambda: &TypedLambda, next: NextPass) {
        self.moved_by_earlier_pass.merge(next.carried().clone());
        let after_first_pass = std::mem::replace(&mut self.moved, next.moved_at_start());
        self.pass(lambda);
        self.moved.merge(after_first_pass);
    }

    fn bind(&mut self, binding: BindingId, value: &TypedExpr) {
        self.bound_field_moves.bind(value.span, binding);
        let kind = self.bound_function_kind(value);
        self.closure_kinds.record(binding, kind);
        let captures = MovedCaptures::new(&self.copy, self.types);
        OwnedClosures::new(captures, self.closure_kinds.owned_mut()).record(binding, value);
    }

    fn bound_function_kind(&mut self, value: &TypedExpr) -> Option<ClosureKind> {
        match &value.kind {
            TypedExprKind::Fn(lambda) => {
                self.deferred_closure(lambda);
                Some(lambda.kind)
            }
            TypedExprKind::Leaf(TypedLeaf::Global(_)) | TypedExprKind::Leaf(TypedLeaf::Rust(_)) => {
                matches!(value.ty, Type::Function(..)).then_some(ClosureKind::Fn)
            }
            TypedExprKind::Leaf(TypedLeaf::Local(other)) => {
                let kind = self.closure_kinds.kind_of(*other);
                self.expr(value, ReadUsage::Move);
                kind
            }
            TypedExprKind::Call(..) => {
                self.expr(value, ReadUsage::Move);
                BoundClosureKinds::of_call_result(&value.ty)
            }
            _ => {
                self.expr(value, ReadUsage::Move);
                None
            }
        }
    }

    fn deferred_closure(&mut self, lambda: &TypedLambda) {
        let enclosing = self.deferred_locals.enter(lambda);
        self.closure(lambda);
        self.deferred_locals.leave(enclosing);
        for captured in
            MovedCaptures::new(&self.copy, self.types).when_made(lambda, self.closure_kinds.owned())
        {
            let site = captured.site(self.bindings);
            self.moved
                .move_field(captured.place.root, captured.path, site);
        }
    }

    fn call(&mut self, callee: &TypedExpr, arguments: &[TypedArgument]) {
        match &callee.kind {
            TypedExprKind::Fn(lambda) => self.closure(lambda),
            TypedExprKind::Leaf(TypedLeaf::Global(_)) | TypedExprKind::Leaf(TypedLeaf::Rust(_)) => {
            }
            _ => {
                let usage = self.callee_usage(callee);
                self.expr(callee, usage);
            }
        }
        for (position, argument) in arguments.iter().enumerate() {
            let usage = self.argument_usage(callee, position, argument);
            self.expr(&argument.value, usage);
        }
    }

    fn callee_usage(&self, callee: &TypedExpr) -> ReadUsage {
        match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding))
                if self.closure_kinds.kind_of(*binding) == Some(ClosureKind::FnOnce) =>
            {
                ReadUsage::Move
            }
            _ => ReadUsage::Borrow,
        }
    }

    fn argument_usage(
        &self,
        callee: &TypedExpr,
        position: usize,
        argument: &TypedArgument,
    ) -> ReadUsage {
        if self.template_borrows.borrows(callee, position) {
            ReadUsage::Borrow
        } else {
            ReadUsage::of_argument(argument)
        }
    }

    fn recur(&mut self, arguments: &[TypedArgument]) {
        for argument in arguments {
            self.expr(&argument.value, ReadUsage::of_argument(argument));
        }
        if let Some(body) = &mut self.repeating {
            body.carry(&self.moved);
        }
    }

    fn branches(
        &mut self,
        test: &TypedExpr,
        then: &TypedExpr,
        otherwise: &TypedExpr,
        usage: ReadUsage,
    ) {
        self.expr(test, ReadUsage::Borrow);
        let before = self.moved.clone();
        self.expr(then, usage);
        let after_then = std::mem::replace(&mut self.moved, before);
        self.expr(otherwise, usage);
        self.moved.merge(after_then);
    }

    fn block(&mut self, block: &TypedBlock, usage: ReadUsage) {
        let last = block.items.len().checked_sub(1);
        for (position, item) in block.items.iter().enumerate() {
            match item {
                TypedBodyItem::Let(binder, value) => self.bind(binder.binding, value),
                TypedBodyItem::Expr(expr) if Some(position) == last => self.expr(expr, usage),
                TypedBodyItem::Expr(expr) => self.expr(expr, ReadUsage::Move),
            }
        }
    }

    fn local(&mut self, binding: BindingId, read: &TypedExpr, usage: ReadUsage) {
        match self.moved.site(binding) {
            Some(site) => {
                self.use_after_move(&FieldPlace::whole(binding, &read.ty), read.span, &site)
            }
            None => self.record_use(binding, read, usage),
        }
    }

    fn use_after_move(&mut self, place: &FieldPlace, span: Span, site: &MoveSite) {
        let binding = place.root;
        if self.records_inferred_copy(place, span) || !self.reported.insert(binding) {
            return;
        }
        let moved_use = MovedUse { place, span, site };
        let offered = self.use_after_move_diagnostic(&moved_use);
        let pending = self.bound_field_moves.offer(site, offered, |site| {
            self.use_after_move_diagnostic(&MovedUse { site, ..moved_use })
        });
        self.diagnostics.push(pending);
    }

    fn use_after_move_diagnostic(&self, moved_use: &MovedUse) -> Diagnostic {
        let moved = self.moved_value(moved_use);
        if let Some(captured) = CapturedUse::of(moved_use, &self.changed) {
            return captured.explained(moved);
        }
        if let Some(diagnostic) = self.bound_help(moved_use, &moved) {
            return diagnostic;
        }
        let place = moved_use.place;
        self.ownership_help(place.root, place.root_type, &moved)
            .unwrap_or_else(|| self.reuse_help(moved, moved_use))
    }

    fn reuse_help(&self, moved: Diagnostic, moved_use: &MovedUse) -> Diagnostic {
        let name = self.bindings.get(moved_use.place.root).name();
        if self.pipelines.is_pipeline(moved_use.place.root_type) {
            return OwnershipProblems::pipeline_help(moved, name);
        }
        let site = moved_use.site;
        MovedValueProblems::reuse_suggestions(moved, site, name)
    }

    fn moved_value(&self, moved_use: &MovedUse) -> Diagnostic {
        let site = moved_use.site;
        let moved_place = site.moved_place(self.bindings.get(moved_use.place.root).name());
        if moved_use.moved_by(&self.moved_by_earlier_pass) {
            MovedValueProblems::use_after_earlier_pass_move(moved_place, moved_use.spans())
        } else {
            MovedValueProblems::use_after_move(moved_place, moved_use.spans())
        }
    }

    fn bound_help(&self, moved_use: &MovedUse, moved: &Diagnostic) -> Option<Diagnostic> {
        let place = moved_use.place;
        if matches!(place.root_type, Type::Function(..)) {
            return Some(OwnershipProblems::closure_move_help(moved.clone()));
        }
        let Some(Type::Generic(generic)) = place.pair_part_type() else {
            return None;
        };
        if !self.parameters.contains(place.root) {
            return None;
        }
        let parameter = self.generics.get(generic)?;
        let bound = CopyBound {
            parameter: &parameter.name,
            copy_trait: self.copy.copy_trait_name(self.bindings),
        };
        let name = self.bindings.get(place.root).name();
        Some(MovedValueProblems::missing_copy_bound(
            moved_use.site.moved_place(name),
            &bound,
            moved_use.spans(),
        ))
    }

    fn ownership_help(
        &self,
        binding: BindingId,
        ty: &Type,
        moved: &Diagnostic,
    ) -> Option<Diagnostic> {
        if matches!(ty, Type::Mut(_, _)) {
            return Some(OwnershipProblems::mut_parameter_move_help(moved.clone()));
        }
        if self.changed.is_changed(binding) {
            return Some(OwnershipProblems::changed_value_help(moved.clone()));
        }
        if self.parameters.contains(binding) && self.changed.is_recursive_argument(binding) {
            return Some(OwnershipProblems::recursive_parameter_help(moved.clone()));
        }
        None
    }

    fn record_use(&mut self, binding: BindingId, read: &TypedExpr, usage: ReadUsage) {
        let is_copy = self.copy.is_copy(&read.ty)
            || self.closure_kinds.kind_of(binding) == Some(ClosureKind::Fn);
        if usage == ReadUsage::Move && !is_copy {
            self.moved.move_whole(binding, MovingRead::of(read));
            self.bound_field_moves.record_move(binding);
        }
    }

    fn records_inferred_copy(&mut self, place: &FieldPlace, copied_again: Span) -> bool {
        let copies_parameter = self.parameters.is_unwritten_here_or_nested(place.root)
            && matches!(place.root_type, Type::Generic(_));
        if copies_parameter {
            self.inferred_copies.insert(place.root, copied_again);
        }
        copies_parameter
    }
}
