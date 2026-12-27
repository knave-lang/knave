use crate::emit::assigned_in_place::AssignedInPlace;
use crate::emit::bound_before::BoundBefore;
use crate::emit::lift_placement::LiftPlacement;
use crate::emit::short_form::ShortForm;
use crate::emit::tree_position::TreePosition;
use crate::types::TypedExpr;
use crate::types::owners::TemporaryScope;

#[derive(Clone, Copy)]
pub struct StatementStart<'p> {
    short_form: ShortForm<'p>,
    root: Option<usize>,
}

impl<'p> StatementStart<'p> {
    pub fn new(short_form: ShortForm<'p>) -> Self {
        Self {
            short_form,
            root: Some(0),
        }
    }

    pub fn of_the_last_node(self, path: &[&TypedExpr], scope: TemporaryScope) -> Self {
        Self {
            root: (scope == TemporaryScope::Binding).then_some(path.len() - 1),
            ..self
        }
    }

    pub fn admits(&self, path: &[&TypedExpr]) -> bool {
        self.root
            .is_some_and(|root| self.short_form.admits(&path[root..]))
    }

    pub fn placement(
        &self,
        path: &[&TypedExpr],
        in_place: AssignedInPlace,
    ) -> Box<dyn LiftPlacement> {
        if self.admits(path) {
            Box::new(BoundBefore::new(TreePosition::along(path)))
        } else {
            Box::new(in_place)
        }
    }
}
