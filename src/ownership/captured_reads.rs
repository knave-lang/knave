use std::rc::Rc;

use rustc_hash::FxHashSet;

use super::definitions::LocalDefinitions;
use super::moved_place::MovedPlace;
use super::moved_values::MoveSite;
use super::moving_read::MovingRead;
use crate::core::{BindingArena, BindingId};
use crate::types::{FieldPlace, TypedExpr, TypedLambda};

pub struct CapturedRead<'l> {
    pub place: FieldPlace<'l>,
    pub read: &'l TypedExpr,
}

impl CapturedRead<'_> {
    pub fn move_site(&self, bindings: &BindingArena) -> MoveSite {
        MoveSite::Captured {
            read: MovingRead::of(self.read),
            place: MovedPlace::of(&self.place, bindings).owned(),
        }
    }
}

pub struct CapturedReads<'l> {
    own: Rc<FxHashSet<BindingId>>,
    reads: Vec<CapturedRead<'l>>,
}

impl<'l> CapturedReads<'l> {
    pub fn of(closure: &'l TypedLambda) -> Vec<CapturedRead<'l>> {
        let mut captured = Self {
            own: LocalDefinitions::default().of(closure),
            reads: Vec::new(),
        };
        for expr in closure.body.expressions() {
            captured.collect(expr);
        }
        captured.reads
    }

    fn collect(&mut self, read: &'l TypedExpr) {
        match read.field_place() {
            Some(place) if self.own.contains(&place.root) => {}
            Some(place) => self.reads.push(CapturedRead { place, read }),
            None => {
                for child in read.children() {
                    self.collect(child);
                }
            }
        }
    }
}
