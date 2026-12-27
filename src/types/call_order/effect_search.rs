use rustc_hash::FxHashSet;

use super::changed_arguments::ChangedArguments;
use super::effect::Effect;
use super::effects::Effects;
use super::loan_place::LoanPlace;
use super::place_origins::PlaceOrigins;
use super::shown_calls::ShownCalls;
use super::shown_drops::ShownDrops;
use crate::core::BindingId;
use crate::types::changed_root::ChangedRoot;
use crate::types::copy::CopyRules;
use crate::types::program_definitions::ProgramDefinitions;
use crate::types::ty::Type;
use crate::types::typed::{
    Borrow, TypedArgument, TypedDefinition, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf,
    TypedProgram,
};
use crate::types::unborrowed::Unborrowed;

pub(super) struct EffectSearch<'p> {
    definitions: ProgramDefinitions<'p>,
    changed: ChangedArguments<'p>,
    copy: CopyRules<'p>,
    shown: ShownCalls<'p>,
    drops: ShownDrops<'p>,
    followed: FxHashSet<BindingId>,
    running: FxHashSet<BindingId>,
    given: FxHashSet<BindingId>,
    effects: Effects,
}

impl<'p> EffectSearch<'p> {
    pub(super) fn new(program: &'p TypedProgram) -> Self {
        Self {
            definitions: ProgramDefinitions::new(program),
            changed: ChangedArguments::new(&program.ownership.parameter_modes),
            copy: CopyRules::new(&program.declarations, &program.generics),
            shown: ShownCalls::new(program),
            drops: ShownDrops::new(program),
            followed: FxHashSet::default(),
            running: FxHashSet::default(),
            given: FxHashSet::default(),
            effects: Effects::default(),
        }
    }

    pub(super) fn through_argument(mut self, argument: &TypedArgument) -> Effects {
        let changed = ChangedRoot::place_changed_by(argument, None).into_iter();
        (self.effects).extend(changed.flat_map(PlaceOrigins::of).map(Effect::Changes));
        self.follow_argument(argument);
        self.effects
    }

    fn follow(&mut self, expr: &TypedExpr) {
        self.show_drop_of(expr);
        if let Some(place) = LoanPlace::read_by(expr) {
            return self.read(expr, place);
        }
        let changed = self.changed.places_changed_by(expr).into_iter();
        (self.effects).extend(changed.flat_map(PlaceOrigins::of).map(Effect::Changes));
        self.follow_parts_of(expr);
    }

    fn follow_parts_of(&mut self, expr: &TypedExpr) {
        match &expr.kind {
            TypedExprKind::Leaf(leaf) => self.follow_leaf(expr, leaf),
            TypedExprKind::Fn(lambda) => self.follow_body(lambda),
            TypedExprKind::Assign(assignment) => {
                self.effects.extend(
                    self.shown
                        .assignment_may_show(&assignment.template)
                        .then_some(Effect::Shows),
                );
                self.follow_arguments(&assignment.arguments);
            }
            TypedExprKind::Call(callee, arguments) => {
                self.follow(callee);
                self.follow_arguments(arguments);
            }
            TypedExprKind::Borrow(_, place) | TypedExprKind::Deref(place) => {
                self.follow_borrowed(place);
            }
            TypedExprKind::Try { .. } | TypedExprKind::Recur(_) | TypedExprKind::Assoc(..) => {
                self.follow_shown(expr);
            }
            TypedExprKind::Infer(_)
            | TypedExprKind::Control(_)
            | TypedExprKind::Struct(_)
            | TypedExprKind::Variant(..)
            | TypedExprKind::TraitObject(..) => self.follow_all(expr.children()),
        }
    }

    fn follow_shown(&mut self, expr: &TypedExpr) {
        self.effects.record(Effect::Shows);
        if let TypedExprKind::Try { .. } = expr.kind {
            self.effects.record(Effect::Leaves);
        }
        self.follow_all(expr.children());
    }

    fn show_drop_of(&mut self, expr: &TypedExpr) {
        let may_show = if self.running.is_empty() {
            self.drops.may_show(&expr.ty)
        } else {
            self.drops.may_show_in_a_called_function(&expr.ty)
        };
        self.effects.extend(may_show.then_some(Effect::Shows));
    }

    fn follow_all<'e>(&mut self, parts: impl IntoIterator<Item = &'e TypedExpr>) {
        for part in parts {
            self.follow(part);
        }
    }

    fn follow_arguments(&mut self, arguments: &[TypedArgument]) {
        for argument in arguments {
            self.follow_argument(argument);
        }
    }

    fn follow_argument(&mut self, argument: &TypedArgument) {
        if argument.borrow == Borrow::None {
            self.follow(&argument.value);
        } else {
            self.follow_borrowed(&argument.value);
        }
    }

    fn follow_borrowed(&mut self, value: &TypedExpr) {
        match LoanPlace::read_by(value) {
            Some(place) => self.read(value, place),
            None => self.follow(value),
        }
    }

    fn follow_leaf(&mut self, expr: &TypedExpr, leaf: &TypedLeaf) {
        match leaf {
            TypedLeaf::Global(binding, _) => {
                let is_template = |value| matches!(value, &TypedExprKind::Leaf(TypedLeaf::Rust(_)));
                match self.definitions.find(*binding) {
                    Some(definition) if !is_template(&definition.value.kind) => {
                        self.follow_definition(definition);
                    }
                    _ => self.show_by(expr),
                }
            }
            TypedLeaf::Rust(_) => self.show_by(expr),
            TypedLeaf::Literal(_) | TypedLeaf::Local(_) => {}
        }
    }

    fn show_by(&mut self, function: &TypedExpr) {
        self.effects
            .extend(self.shown.may_show(function).then_some(Effect::Shows));
        self.effects
            .extend(self.shown.may_leave(function).then_some(Effect::Leaves));
    }

    fn follow_body(&mut self, function: &TypedLambda) {
        let body = self.effects_apart(|search| search.follow_all(function.body.expressions()));
        (self.effects).extend(body.into_each().filter_map(Effect::of_a_closure_body));
    }

    fn read(&mut self, expr: &TypedExpr, place: LoanPlace) {
        if Self::is_function(expr) {
            self.follow_function_at(&place);
        }
        if self.copy.is_copy(&expr.ty) {
            self.effects.record(Effect::Copies(place));
        } else {
            self.effects.record(Effect::Borrows(place));
        }
    }

    fn follow_function_at(&mut self, place: &LoanPlace) {
        let root = place.root();
        if !self.followed.insert(root) {
            return;
        }
        match self.bound_value(root) {
            Some(value) => self.follow_captures(value),
            None if place.is_whole() && self.given.contains(&root) => {}
            None => self.effects.record(Effect::Shows),
        }
    }

    fn follow_captures(&mut self, function: &TypedExpr) {
        let closure = self.effects_apart(|search| search.follow(function));
        (self.effects).extend(closure.into_each().map(Effect::of_a_captured_closure));
    }

    fn effects_apart(&mut self, follow: impl FnOnce(&mut Self)) -> Effects {
        let outside = std::mem::take(&mut self.effects);
        follow(self);
        std::mem::replace(&mut self.effects, outside)
    }

    fn bound_value(&self, local: BindingId) -> Option<&'p TypedExpr> {
        (self.definitions.iter())
            .flat_map(|definition| definition.value.let_bindings())
            .find(|(binder, _)| binder.binding == local)
            .map(|(_, value)| value)
    }

    fn follow_definition(&mut self, definition: &'p TypedDefinition) {
        self.effects.extend(
            self.running
                .contains(&definition.binding)
                .then_some(Effect::Shows),
        );
        if self.followed.insert(definition.binding) {
            if let Some(lambda) = definition.value.lambda_value() {
                (self.given).extend(lambda.params.iter().map(|given| given.binding));
            }
            self.running.insert(definition.binding);
            let called = self.effects_apart(|search| search.follow(&definition.value));
            self.running.remove(&definition.binding);
            (self.effects).extend(called.into_each().filter_map(Effect::of_a_called_function));
        }
    }

    pub(super) fn is_function(expr: &TypedExpr) -> bool {
        matches!(Unborrowed::of(&expr.ty), Type::Function(..))
    }
}
