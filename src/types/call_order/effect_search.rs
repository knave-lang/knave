use rustc_hash::FxHashSet;

use super::changed_arguments::ChangedArguments;
use super::effects::Effects;
use super::loan_place::LoanPlace;
use super::place_origins::PlaceOrigins;
use super::shown_calls::ShownCalls;
use crate::core::BindingId;
use crate::types::changed_root::ChangedRoot;
use crate::types::copy::CopyRules;
use crate::types::program_definitions::ProgramDefinitions;
use crate::types::ty::Type;
use crate::types::typed::{
    TypedArgument, TypedDefinition, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf, TypedProgram,
};
use crate::types::unborrowed::Unborrowed;

pub(super) struct EffectSearch<'p> {
    definitions: ProgramDefinitions<'p>,
    changed: ChangedArguments<'p>,
    copy: CopyRules<'p>,
    shown: ShownCalls<'p>,
    followed: FxHashSet<BindingId>,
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
            followed: FxHashSet::default(),
            given: FxHashSet::default(),
            effects: Effects::default(),
        }
    }

    fn through(mut self, expr: &TypedExpr) -> Effects {
        self.follow(expr);
        self.effects
    }

    pub(super) fn through_argument(mut self, argument: &TypedArgument) -> Effects {
        let changed = ChangedRoot::place_changed_by(argument, None).into_iter();
        (self.effects.changed).extend(changed.flat_map(PlaceOrigins::of));
        self.through(&argument.value)
    }

    fn follow(&mut self, expr: &TypedExpr) {
        if let Some(place) = LoanPlace::read_by(expr) {
            return self.read(expr, place);
        }
        let changed = self.changed.places_changed_by(expr).into_iter();
        (self.effects.changed).extend(changed.flat_map(PlaceOrigins::of));
        match &expr.kind {
            TypedExprKind::Leaf(leaf) => self.follow_leaf(expr, leaf),
            TypedExprKind::Fn(lambda) => self.follow_body(lambda),
            TypedExprKind::Assign(assignment) => {
                self.effects.shows |= self.shown.assignment_may_show(&assignment.template);
                self.follow_all((assignment.arguments.iter()).map(|argument| &argument.value));
            }
            _ => {
                self.effects.shows |= matches!(expr.kind, TypedExprKind::Assoc(..));
                self.effects.leaves |= matches!(expr.kind, TypedExprKind::Try { .. });
                self.follow_all(expr.children());
            }
        }
    }

    fn follow_all<'e>(&mut self, parts: impl IntoIterator<Item = &'e TypedExpr>) {
        for part in parts {
            self.follow(part);
        }
    }

    fn follow_leaf(&mut self, expr: &TypedExpr, leaf: &TypedLeaf) {
        match leaf {
            TypedLeaf::Global(binding, _) => match self.definitions.find(*binding) {
                Some(definition) if !Self::is_template(definition) => {
                    self.follow_definition(definition);
                }
                _ => self.show_by(expr),
            },
            TypedLeaf::Rust(_) => self.show_by(expr),
            TypedLeaf::Literal(_) | TypedLeaf::Local(_) => {}
        }
    }

    fn is_template(definition: &TypedDefinition) -> bool {
        let value = &definition.value.kind;
        matches!(value, TypedExprKind::Leaf(TypedLeaf::Rust(_)))
    }

    fn show_by(&mut self, function: &TypedExpr) {
        self.effects.shows |= self.shown.may_show(function);
        self.effects.leaves |= self.shown.may_leave(function);
    }

    fn follow_body(&mut self, function: &TypedLambda) {
        let leaves = self.effects.leaves;
        self.follow_all(function.body.expressions());
        self.effects.leaves = leaves;
    }

    fn read(&mut self, expr: &TypedExpr, place: LoanPlace) {
        if Self::is_function(expr) {
            self.follow_function_at(&place);
        }
        if self.copy.is_copy(&expr.ty) {
            self.effects.copied.push(place);
        } else {
            self.effects.borrowed.push(place);
        }
    }

    fn follow_function_at(&mut self, place: &LoanPlace) {
        let root = place.root();
        if !self.followed.insert(root) {
            return;
        }
        match self.bound_value(root) {
            Some(value) => self.follow_captures(value),
            None => self.effects.shows |= !(place.is_whole() && self.given.contains(&root)),
        }
    }

    fn follow_captures(&mut self, function: &TypedExpr) {
        let copied = std::mem::take(&mut self.effects.copied);
        self.follow(function);
        let captured = std::mem::replace(&mut self.effects.copied, copied);
        self.effects.borrowed.extend(captured);
    }

    fn bound_value(&self, local: BindingId) -> Option<&'p TypedExpr> {
        (self.definitions.iter())
            .flat_map(|definition| definition.value.let_bindings())
            .find(|(binder, _)| binder.binding == local)
            .map(|(_, value)| value)
    }

    fn follow_definition(&mut self, definition: &'p TypedDefinition) {
        if self.followed.insert(definition.binding) {
            if let Some(lambda) = definition.value.lambda_value() {
                (self.given).extend(lambda.params.iter().map(|given| given.binding));
            }
            let outside = std::mem::take(&mut self.effects);
            self.follow(&definition.value);
            let shows = self.effects.shows || outside.shows;
            self.effects = Effects { shows, ..outside };
        }
    }

    pub(super) fn is_function(expr: &TypedExpr) -> bool {
        matches!(Unborrowed::of(&expr.ty), Type::Function(..))
    }
}
