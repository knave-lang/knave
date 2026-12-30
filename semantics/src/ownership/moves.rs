use std::rc::Rc;

use rustc_hash::FxHashSet;

use super::bound_closure_kinds::BoundClosureKinds;
use super::bound_field_moves::BoundFieldMoves;
use super::closure_passes::ClosurePasses;
use super::copied_owners::CopiedOwners;
use super::deferred_closure_locals::DeferredClosureLocals;
use super::lambda_parameters::LambdaParameters;
use super::matched_place::MatchedPlace;
use super::move_report::MoveReport;
use super::move_rules::MoveRules;
use super::moved_captures::MovedCaptures;
use super::moved_definition_problems::MovedDefinitionProblems;
use super::moved_place::MovedPlace;
use super::moved_use::MovedUse;
use super::moved_use_help::MovedUseHelp;
use super::moved_values::call_refills::CallRefills;
use super::moved_values::first_value_moves::FirstValueMoves;
use super::moved_values::refills::Refills;
use super::moved_values::{MoveSite, MovedField, MovedValues};
use super::moving_read::MovingRead;
use super::mutation::ChangedValues;
use super::owned_bindings::OwnedBindings;
use super::pending_diagnostic::PendingDiagnostic;
use super::repeats::{NextPass, RepeatingBody};
use super::undivided_values::UndividedValues;
use super::update_bases::UpdateBases;
use super::update_order::StructUpdateOrder;
use crate::core::{BindingArena, BindingId, FieldLabel};
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::{
    AccessPath, ArgumentUsage, CopyRules, FieldPlace, PassedCall, ReadUsage, TemplateBorrows, Type,
    TypedArgument, TypedAssignment, TypedBinder, TypedBlock, TypedBodyItem, TypedControl,
    TypedExpr, TypedExprKind, TypedLambda, TypedLeaf, TypedMatch, TypedProgram, TypedStructExpr,
};

pub struct MoveChecker<'a> {
    program: &'a TypedProgram,
    copy: CopyRules<'a>,
    undivided: &'a UndividedValues<'a>,
    bindings: &'a BindingArena,
    template_borrows: &'a TemplateBorrows,
    definition_problems: MovedDefinitionProblems<'a>,
    changed: ChangedValues,
    moved: MovedValues,
    repeating: Option<RepeatingBody>,
    moved_by_earlier_pass: MovedValues,
    closure_kinds: BoundClosureKinds<'a>,
    deferred_locals: DeferredClosureLocals,
    reported: FxHashSet<BindingId>,
    parameters: LambdaParameters,
    bound_field_moves: BoundFieldMoves,
    copied_owners: CopiedOwners<'a>,
    diagnostics: Vec<PendingDiagnostic>,
}

impl<'a> MoveChecker<'a> {
    pub(super) fn new(rules: &'a MoveRules<'a>, owned: OwnedBindings<'a>) -> Self {
        let program = owned.results().program();
        Self {
            program,
            copy: CopyRules::new(&program.declarations, &program.generics),
            undivided: &rules.undivided,
            bindings: &program.bindings,
            template_borrows: &program.templates.borrows,
            definition_problems: MovedDefinitionProblems::new(program, &rules.stored_definitions),
            changed: ChangedValues::default(),
            moved: MovedValues::default(),
            repeating: None,
            moved_by_earlier_pass: MovedValues::default(),
            closure_kinds: BoundClosureKinds::new(owned, ClosurePasses::new(program)),
            deferred_locals: DeferredClosureLocals::default(),
            reported: FxHashSet::default(),
            parameters: LambdaParameters::default(),
            bound_field_moves: BoundFieldMoves::default(),
            copied_owners: CopiedOwners::new(rules.moving_owners, program),
            diagnostics: Vec::new(),
        }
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
            inferred_copies: self.copied_owners.into_copies(),
        }
    }

    fn expr(&mut self, expr: &TypedExpr, usage: ReadUsage) {
        match &expr.kind {
            TypedExprKind::Leaf(leaf) => self.leaf(leaf, expr, usage),
            TypedExprKind::Assign(assignment)
                if let Some(place) = self.deferred_locals.refilled_place(assignment) =>
            {
                self.refill(&place, assignment)
            }
            _ if let Some(call) = PassedCall::of(expr) => self.call(&call),
            TypedExprKind::Control(control) => self.control(control, usage),
            TypedExprKind::Struct(structure) => self.structure(expr, structure, usage),
            other => self.nested_expr(expr, other),
        }
    }

    fn refill(&mut self, place: &FieldPlace, assignment: &TypedAssignment) {
        let (position, value) = (assignment.value_position(), assignment.value());
        let usage = self.argument_usage(&assignment.template, position, value);
        self.expr(&value.value, usage);
        self.moved = Refills::at(place).end_moves(std::mem::take(&mut self.moved));
        if place.reads_field() {
            self.expr(&assignment.place().value, ReadUsage::Borrow);
        }
    }

    fn nested_expr(&mut self, expr: &TypedExpr, kind: &TypedExprKind) {
        match kind {
            TypedExprKind::Recur(arguments) => self.recur(arguments),
            TypedExprKind::Variant(_, arguments, _) => self.expressions(arguments),
            TypedExprKind::Assoc(value, path, item) => self.assoc(value, path, item),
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

    fn assoc(&mut self, value: &TypedExpr, path: &AccessPath<TypedExpr>, item: &TypedExpr) {
        self.expr(value, ReadUsage::Move);
        path.keys().for_each(|key| self.expr(key, ReadUsage::Move));
        self.expr(item, ReadUsage::Move);
    }

    fn leaf(&mut self, leaf: &TypedLeaf, expr: &TypedExpr, usage: ReadUsage) {
        match leaf {
            TypedLeaf::Local(binding) => self.local(*binding, expr, usage),
            TypedLeaf::Global(binding, _) if usage == ReadUsage::Move => {
                let moved = self.definition_problems.moved(*binding, expr);
                self.diagnostics.extend(moved.map(PendingDiagnostic::from));
            }
            _ => {}
        }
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
                let bases = UpdateBases::new(self.undivided.types().structs(), &self.copy);
                let unlisted = bases.unlisted_fields(&update.ty, fields);
                let moved = bases.moved_fields(&unlisted);
                self.unlisted_read(&place, MovingRead::root_span(base), &unlisted);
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
        self.place_read(&place, MovingRead::root_span(read));
        self.record_place_use(&place, read, usage);
    }

    fn record_place_use(&mut self, place: &FieldPlace, read: &TypedExpr, usage: ReadUsage) {
        if !place.reads_field() {
            self.record_use(place.root, read, usage);
        } else if usage.moves_field(read, place, &self.copy) {
            self.move_field(place, MovingRead::of(read));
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

    fn move_fields(&mut self, place: &FieldPlace, read: MovingRead, moving: Vec<Rc<str>>) {
        let moved = MovedPlace::of(place, self.bindings).owned();
        let site = MoveSite::Field { read, place: moved };
        for field in moving {
            let path = MovedField::path_within(place, field);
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
            .move_field(place.root, MovedField::path_of(place), site);
    }

    fn control(&mut self, control: &TypedControl, usage: ReadUsage) {
        match control {
            TypedControl::Block(block) => self.block(block, usage),
            TypedControl::If(test, then, otherwise) => self.branches(test, then, otherwise, usage),
            TypedControl::Match(matched) => {
                self.scrutinee(matched);
                let before = self.moved.clone();
                let mut arm_moves = Vec::new();
                for arm in &matched.arms {
                    self.moved.clone_from(&before);
                    self.closure_kinds.record_taken(&arm.pattern);
                    self.block(&arm.body, usage);
                    arm_moves.push(self.moved.clone());
                }
                self.moved = before;
                (arm_moves.into_iter()).for_each(|moved| self.moved.merge(moved));
            }
        }
    }

    fn scrutinee(&mut self, matched: &TypedMatch) {
        let (value, usage) = (&matched.value, ReadUsage::of_scrutinee(matched, &self.copy));
        let here = value
            .field_place()
            .filter(|place| self.deferred_locals.owns(place.root));
        let Some(place) = here else {
            return self.expr(value, usage);
        };
        let parts = MatchedPlace::of(matched, self.undivided.types()).read();
        match self.moved.site_matched(&place, &parts) {
            Some(site) => self.use_after_move(&place, MovingRead::root_span(value), &site),
            None => self.record_place_use(&place, value, usage),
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

    fn bind(&mut self, binder: &TypedBinder, value: &TypedExpr) {
        self.copied_owners
            .enter_local_if_its_type_is_inferred(binder);
        self.bound_field_moves.bind(value.span, binder.binding);
        self.bound_value(value);
        let captures = MovedCaptures::new(&self.copy, self.undivided);
        self.closure_kinds.record(binder.binding, value, captures);
    }

    fn bound_value(&mut self, value: &TypedExpr) {
        match &value.kind {
            TypedExprKind::Fn(lambda) => self.deferred_closure(lambda),
            TypedExprKind::Leaf(TypedLeaf::Global(_, _) | TypedLeaf::Rust(_)) => {}
            _ => self.expr(value, ReadUsage::Move),
        }
    }

    fn deferred_closure(&mut self, lambda: &TypedLambda) {
        let enclosing = self.deferred_locals.enter(lambda);
        self.closure(lambda);
        self.deferred_locals.leave(enclosing);
        self.move_captures(lambda);
    }

    fn move_captures(&mut self, lambda: &TypedLambda) {
        let captures = MovedCaptures::new(&self.copy, self.undivided);
        for captured in self.closure_kinds.moved_into(lambda, captures) {
            let (root, site) = (captured.root(), captured.site(self.bindings));
            self.moved.move_field(root, captured.into_path(), site);
        }
    }

    fn call(&mut self, call: &PassedCall) {
        match &call.callee.kind {
            TypedExprKind::Fn(body) => return self.immediate_call(call, body),
            TypedExprKind::Leaf(TypedLeaf::Global(_, _) | TypedLeaf::Rust(_)) => {}
            _ => {
                let usage = self.callee_usage(call.callee);
                self.expr(call.callee, usage);
            }
        }
        self.arguments(call);
    }

    fn immediate_call(&mut self, call: &PassedCall, body: &TypedLambda) {
        let refills = CallRefills::new(call, body, self.deferred_locals.innermost());
        let before_body = refills.before_body(self.moved.clone());
        self.moved = refills.before_first_values(std::mem::take(&mut self.moved));
        self.arguments(call);
        let after_first_values = std::mem::replace(&mut self.moved, before_body);
        let first_values = FirstValueMoves::new(call.arguments, after_first_values);
        first_values
            .closures()
            .for_each(|closure| self.move_captures(closure));
        let mut before_body = self.moved.clone();
        let moved_by_body = self.immediate_body(body, &before_body);
        let repeated = first_values.repeated_by(&moved_by_body);
        if !repeated.is_empty() {
            before_body.merge(repeated);
            self.immediate_body(body, &before_body);
        }
        self.moved = refills.after_call(first_values.into_moved(), std::mem::take(&mut self.moved));
    }

    fn immediate_body(&mut self, body: &TypedLambda, before: &MovedValues) -> MovedValues {
        self.moved.clone_from(before);
        self.closure(body);
        self.moved.moved_since(before)
    }

    fn arguments(&mut self, call: &PassedCall) {
        for (position, argument) in call.arguments.iter().enumerate() {
            let usage = self.argument_usage(call.callee, position, argument);
            self.expr(&argument.value, usage);
        }
    }

    fn callee_usage(&self, callee: &TypedExpr) -> ReadUsage {
        if self.closure_kinds.is_moved_by_call(callee) {
            ReadUsage::Move
        } else {
            ReadUsage::Borrow
        }
    }

    fn argument_usage(
        &self,
        callee: &TypedExpr,
        position: usize,
        argument: &TypedArgument,
    ) -> ReadUsage {
        if (self.closure_kinds).may_lend(&argument.value, callee, position) {
            ReadUsage::Borrow
        } else {
            ArgumentUsage::new(self.template_borrows).of(callee, position, argument)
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
                TypedBodyItem::Let(binder, value) => self.bind(binder, value),
                TypedBodyItem::Expr(expr) if Some(position) == last => self.expr(expr, usage),
                TypedBodyItem::Expr(expr) => self.expr(expr, ReadUsage::Move),
            }
        }
    }

    fn local(&mut self, binding: BindingId, read: &TypedExpr, usage: ReadUsage) {
        match self.moved.site_overlapping(binding, std::iter::empty()) {
            Some(site) => {
                self.use_after_move(&FieldPlace::whole(binding, &read.ty), read.span, &site)
            }
            None => self.record_use(binding, read, usage),
        }
    }

    fn use_after_move(&mut self, place: &FieldPlace, span: Span, site: &MoveSite) {
        let binding = place.root;
        if self.copied_owners.may_copy(place, &self.parameters) {
            return self.copied_owners.record(place, span);
        }
        if !self.reported.insert(binding) {
            return;
        }
        let moved_use = MovedUse::new(place, span, site);
        let offered = self.use_after_move_diagnostic(&moved_use);
        let pending = self.bound_field_moves.offer(&moved_use, offered, |site| {
            self.use_after_move_diagnostic(&moved_use.after(site))
        });
        self.diagnostics.push(pending);
    }

    fn use_after_move_diagnostic(&self, moved_use: &MovedUse) -> Diagnostic {
        MovedUseHelp::new(self.program, &self.parameters, &self.changed)
            .explained(moved_use, &self.moved_by_earlier_pass)
    }

    fn record_use(&mut self, binding: BindingId, read: &TypedExpr, usage: ReadUsage) {
        let is_copy = self.copy.is_copy(&read.ty) || self.closure_kinds.is_copied(binding);
        if usage == ReadUsage::Move && !is_copy {
            self.moved.move_whole(binding, MovingRead::of(read));
            self.bound_field_moves.record_move(binding);
        }
    }
}
