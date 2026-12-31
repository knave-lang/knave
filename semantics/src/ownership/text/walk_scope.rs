use rustc_hash::FxHashSet;

use super::flow_origin::FlowOrigin;
use super::text_program::TextProgram;
use super::text_program::site::Site;
use super::tied_views::TiedViews;
use super::viewed_values::ViewedValues;
use crate::core::BindingId;
use crate::types::{Type, TypedArgument, TypedExpr};

#[derive(Clone, Copy)]
pub struct WalkScope<'w, 'p> {
    program: &'w TextProgram<'p>,
    origin: FlowOrigin,
    lent_parameters: Option<&'w FxHashSet<BindingId>>,
}

impl<'w, 'p> WalkScope<'w, 'p> {
    pub fn new(program: &'w TextProgram<'p>, origin: FlowOrigin) -> Self {
        Self {
            program,
            origin,
            lent_parameters: None,
        }
    }

    pub fn beside_lent_parameters(mut self, lent: Option<&'w FxHashSet<BindingId>>) -> Self {
        self.lent_parameters = lent;
        self
    }

    pub fn program(&self) -> &'w TextProgram<'p> {
        self.program
    }

    pub fn site(&self, expr: &TypedExpr) -> Site {
        self.program.sites().site(expr)
    }

    pub fn origin(&self) -> FlowOrigin {
        self.origin
    }

    pub fn may_view(&self, parameter: BindingId) -> bool {
        self.lent_parameters
            .is_some_and(|lent| lent.contains(&parameter))
    }

    pub fn places_a_view_at(
        &self,
        (arguments, declared): (&[TypedArgument], &[Type]),
        position: usize,
    ) -> bool {
        let Some(lent) = self.lent_parameters else {
            return false;
        };
        let viewed = ViewedValues::new(lent);
        let rows = self.program.types().text_views();
        (TiedViews::new(&viewed, rows).planned(arguments, declared))
            .is_some_and(|views| views.views_argument(position))
    }
}
