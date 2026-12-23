use rustc_hash::FxHashSet;

use super::destructor_move_problems::{BoundPart, DestructorMoveProblems};
use super::move_problem::MoveProblem;
use super::update_bases::UpdateBases;
use crate::core::{BindingId, FieldLabel};
use crate::diagnostic::Diagnostic;
use crate::types::{
    CopyRules, Destructors, EnumCases, Type, TypedBinder, TypedControl, TypedExpr, TypedExprKind,
    TypedMatch, TypedPattern, TypedPatternKind, TypedProgram, TypedStructExpr,
};

pub struct DestructorMoves<'p> {
    program: &'p TypedProgram,
    copy: CopyRules<'p>,
    destroyed: FxHashSet<BindingId>,
}

pub struct DestructorMove<'p> {
    diagnostic: Diagnostic,
    moved: &'p TypedExpr,
}

struct Update<'p> {
    expr: &'p TypedExpr,
    owner: BindingId,
    base: &'p TypedExpr,
    fields: &'p [(FieldLabel, TypedExpr)],
}

struct TakenPart<'t> {
    binder: &'t TypedBinder,
    owner: BindingId,
}

impl DestructorMove<'_> {
    pub fn explains(&self, problem: &MoveProblem) -> bool {
        problem.moved.is_some_and(|moved| moved.is(self.moved))
    }

    pub fn into_diagnostic(self) -> Diagnostic {
        self.diagnostic
    }
}

impl<'p> DestructorMoves<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            copy: CopyRules::new(&program.declarations, &program.generics),
            destroyed: Destructors::new(program.declarations.traits()).types(),
        }
    }

    pub fn check(&self, value: &'p TypedExpr) -> Vec<DestructorMove<'p>> {
        let mut moves = Vec::new();
        if !self.destroyed.is_empty() {
            self.walk(value, &mut moves);
        }
        moves
    }

    fn walk(&self, expr: &'p TypedExpr, moves: &mut Vec<DestructorMove<'p>>) {
        moves.extend(self.move_of(expr));
        for child in expr.children() {
            self.walk(child, moves);
        }
    }

    fn move_of(&self, expr: &'p TypedExpr) -> Option<DestructorMove<'p>> {
        match &expr.kind {
            TypedExprKind::Control(TypedControl::Match(matched)) => self.matched_part(matched),
            TypedExprKind::Struct(TypedStructExpr::Update(owner, base, fields)) => self
                .carried_fields(&Update {
                    expr,
                    owner: *owner,
                    base,
                    fields,
                }),
            _ => None,
        }
    }

    fn matched_part(&self, matched: &'p TypedMatch) -> Option<DestructorMove<'p>> {
        let taken = (matched.arms.iter()).find_map(|arm| self.taken_part(&arm.pattern))?;
        let part = BoundPart {
            name: self.name(taken.binder.binding),
            owner: self.name(taken.owner),
            span: taken.binder.span,
        };
        let diagnostic = DestructorMoveProblems::bound_part(&part, matched.value.span);
        Some(DestructorMove {
            diagnostic,
            moved: &matched.value,
        })
    }

    fn taken_part<'t>(&self, pattern: &'t TypedPattern) -> Option<TakenPart<'t>> {
        let (owner, parts) = match &pattern.kind {
            TypedPatternKind::Struct(owner, parts) => (Some(*owner), parts),
            TypedPatternKind::Variant(variant, parts) => {
                (EnumCases::new(self.program).owner_of(*variant), parts)
            }
            _ => return None,
        };
        match owner.filter(|owner| self.destroyed.contains(owner)) {
            Some(owner) => (pattern.binders().into_iter())
                .find(|binder| self.moves(&binder.ty))
                .map(|binder| TakenPart { binder, owner }),
            None => parts.iter().find_map(|part| self.taken_part(part)),
        }
    }

    fn moves(&self, ty: &Type) -> bool {
        !ty.is_reference() && !self.copy.is_copy(ty)
    }

    fn carried_fields(&self, update: &Update<'p>) -> Option<DestructorMove<'p>> {
        if !self.destroyed.contains(&update.owner) {
            return None;
        }
        let bases = UpdateBases::new(self.program.declarations.types().structs(), &self.copy);
        let carried = bases.moved_fields(&bases.unlisted_fields(update.expr, update.fields));
        (!carried.is_empty()).then(|| DestructorMove {
            diagnostic: DestructorMoveProblems::carried_fields(
                &carried,
                self.name(update.owner),
                update.expr.span,
            ),
            moved: update.base,
        })
    }

    fn name(&self, binding: BindingId) -> &str {
        self.program.bindings.get(binding).name()
    }
}
