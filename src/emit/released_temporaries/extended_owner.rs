use crate::emit::called_templates::CalledTemplates;
use crate::emit::owner_rules::OwnerRules;
use crate::emit::path_step::PathStep;
use crate::types::{
    LentPlaces, TypedControl, TypedExpr, TypedExprKind, TypedLambda, TypedStructExpr,
};

#[derive(Clone, Copy)]
pub struct ExtendedOwner<'r, 'p> {
    rules: &'r OwnerRules<'p>,
}

impl<'r, 'p> ExtendedOwner<'r, 'p> {
    pub fn new(rules: &'r OwnerRules<'p>) -> Self {
        Self { rules }
    }

    pub fn is_in_a_called_closure(self, path: &[&TypedExpr]) -> bool {
        let builders = (path.windows(2).rev())
            .take_while(|step| self.extends(step))
            .count();
        let outermost = path.len() - builders;
        (path[..outermost].windows(2).last()).is_some_and(|step| {
            (PathStep::first_of(step).passed_argument())
                .is_some_and(|(call, _)| TypedLambda::inlinable_literal(call.callee).is_some())
        })
    }

    pub fn ends(self, path: &[&TypedExpr]) -> bool {
        let Some((temporary, outside)) = path.split_last() else {
            return false;
        };
        let values = if self.is_a_part(temporary) {
            path
        } else {
            outside
        };
        let part = self.outermost_part(values);
        part < values.len() && self.each_extends(&path[..=part])
    }

    pub fn keeps_with_the_binding(self, path: &[&TypedExpr]) -> bool {
        let outermost = self.outermost_part(&path[..path.len() - 1]);
        self.is_borrowed(path, outermost)
            || self.is_lent_as_read(path[outermost]) && self.each_extends(&path[..=outermost])
    }

    fn is_lent_as_read(self, value: &TypedExpr) -> bool {
        LentPlaces::new(self.rules.program()).lends_read(value)
            || self.templates().read_an_item(value)
    }

    fn is_borrowed(self, path: &[&TypedExpr], position: usize) -> bool {
        let outside = &path[..position];
        outside.last().is_some_and(|form| Self::is_a_borrow(form)) && self.each_extends(outside)
    }

    fn outermost_part(self, values: &[&TypedExpr]) -> usize {
        (values.iter().enumerate().rev())
            .take_while(|(_, value)| self.is_a_part(value) || Self::is_a_borrow(value))
            .filter(|(_, value)| self.is_a_part(value))
            .last()
            .map_or(values.len(), |(part, _)| part)
    }

    fn is_a_borrow(value: &TypedExpr) -> bool {
        matches!(value.kind, TypedExprKind::Borrow(..))
    }

    fn each_extends(self, builders: &[&TypedExpr]) -> bool {
        builders.windows(2).all(|step| self.extends(step))
    }

    fn is_a_part(self, value: &TypedExpr) -> bool {
        matches!(
            value.kind,
            TypedExprKind::Struct(TypedStructExpr::Field(..))
        ) || self.templates().read_an_item(value)
    }

    fn extends(self, step: &[&TypedExpr]) -> bool {
        match &step[0].kind {
            TypedExprKind::Borrow(..)
            | TypedExprKind::Variant(..)
            | TypedExprKind::Struct(TypedStructExpr::New(..)) => true,
            TypedExprKind::Control(TypedControl::Block(block)) => {
                block.tail().is_some_and(|tail| std::ptr::eq(tail, step[1]))
            }
            _ => self.templates().build_a_pair(PathStep::first_of(step)),
        }
    }

    fn templates(self) -> CalledTemplates<'p> {
        CalledTemplates::new(self.rules.program(), self.rules.plan())
    }
}
