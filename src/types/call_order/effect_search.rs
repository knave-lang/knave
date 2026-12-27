use rustc_hash::FxHashSet;

use super::changed_arguments::ChangedArguments;
use super::effects::Effects;
use super::loan_place::LoanPlace;
use super::place_origins::PlaceOrigins;
use crate::core::BindingId;
use crate::types::changed_root::ChangedRoot;
use crate::types::copy::CopyRules;
use crate::types::passing::PassedCall;
use crate::types::program_definitions::ProgramDefinitions;
use crate::types::ty::Type;
use crate::types::typed::{TypedArgument, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram};
use crate::types::unborrowed::Unborrowed;

pub(super) struct EffectSearch<'p> {
    definitions: ProgramDefinitions<'p>,
    changed: ChangedArguments<'p>,
    copy: CopyRules<'p>,
    followed: FxHashSet<BindingId>,
    called_bodies: usize,
    effects: Effects,
}

impl<'p> EffectSearch<'p> {
    pub(super) fn new(program: &'p TypedProgram) -> Self {
        Self {
            definitions: ProgramDefinitions::new(program),
            changed: ChangedArguments::new(&program.ownership.parameter_modes),
            copy: CopyRules::new(&program.declarations, &program.generics),
            followed: FxHashSet::default(),
            called_bodies: 0,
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
        if let TypedExprKind::Leaf(TypedLeaf::Global(binding, _)) = expr.kind {
            return self.follow_definition(binding);
        }
        let changed = self.changed.places_changed_by(expr).into_iter();
        (self.effects.changed).extend(changed.flat_map(PlaceOrigins::of));
        self.effects.acts |= self.acts_by_itself(expr);
        for child in expr.children() {
            self.follow(child);
        }
    }

    fn read(&mut self, expr: &TypedExpr, place: LoanPlace) {
        if Self::is_function(expr) {
            self.follow_local(place.root());
        }
        if self.copy.is_copy(&expr.ty) {
            self.effects.copied.push(place);
        } else {
            self.effects.borrowed.push(place);
        }
    }

    fn follow_local(&mut self, function: BindingId) {
        if !self.followed.insert(function) {
            return;
        }
        match self.bound_value(function) {
            Some(value) => self.follow_captures(value),
            None => self.effects.acts |= self.called_bodies == 0,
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

    fn follow_definition(&mut self, binding: BindingId) {
        if self.followed.insert(binding)
            && let Some(definition) = self.definitions.find(binding)
        {
            self.called_bodies += 1;
            let outside = std::mem::take(&mut self.effects);
            self.follow(&definition.value);
            let acts = self.effects.acts || outside.acts;
            self.effects = Effects { acts, ..outside };
            self.called_bodies -= 1;
        }
    }

    fn acts_by_itself(&self, expr: &TypedExpr) -> bool {
        PassedCall::of(expr).is_some_and(|call| {
            expr.ty == Type::unit()
                && !(call.arguments.iter()).any(|argument| Self::is_function(&argument.value))
                && !self.runs_a_written_body(call.callee)
                && self.changed.of(call).is_empty()
        })
    }

    fn runs_a_written_body(&self, callee: &TypedExpr) -> bool {
        match callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(binding, _)) => (self.definitions.find(binding))
                .is_some_and(|definition| definition.value.lambda_value().is_some()),
            TypedExprKind::Leaf(TypedLeaf::Local(_)) | TypedExprKind::Fn(_) => true,
            _ => false,
        }
    }

    pub(super) fn is_function(expr: &TypedExpr) -> bool {
        matches!(Unborrowed::of(&expr.ty), Type::Function(..))
    }
}
