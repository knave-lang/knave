use std::ptr;
use std::rc::Rc;

use rustc_hash::FxHashSet;

use super::captured_extent::CapturedExtent;
use super::definitions::LocalDefinitions;
use crate::core::BindingId;
use crate::types::{FieldPlace, TypedExpr, TypedLambda};

pub struct CapturedRead<'l> {
    pub place: FieldPlace<'l>,
    pub read: &'l TypedExpr,
    pub extent: CapturedExtent<'l>,
}

pub struct CapturedReads<'l> {
    own: Rc<FxHashSet<BindingId>>,
    unread: Vec<&'l TypedExpr>,
    reads: Vec<CapturedRead<'l>>,
}

impl<'l> CapturedReads<'l> {
    pub fn of(closure: &'l TypedLambda) -> Vec<CapturedRead<'l>> {
        Self::except(Vec::new(), closure)
    }

    pub fn except(unread: Vec<&'l TypedExpr>, closure: &'l TypedLambda) -> Vec<CapturedRead<'l>> {
        let mut captured = Self {
            own: LocalDefinitions::default().of(closure),
            unread,
            reads: Vec::new(),
        };
        for expr in closure.body.expressions() {
            captured.collect(expr);
        }
        captured.reads
    }

    fn collect(&mut self, used: &'l TypedExpr) {
        if self.unread.iter().any(|unread| ptr::eq(*unread, used)) {
            return;
        }
        let (read, extent) = CapturedExtent::in_use(used);
        match read.field_place() {
            Some(place) => {
                if !self.own.contains(&place.root) {
                    self.reads.push(CapturedRead {
                        place,
                        read,
                        extent,
                    });
                }
                self.collect_children_except(used, read);
            }
            None => self.collect_children_except(used, used),
        }
    }

    fn collect_children_except(&mut self, used: &'l TypedExpr, read: &'l TypedExpr) {
        if ptr::eq(used, read) && read.field_place().is_some() {
            return;
        }
        for child in used.children() {
            if !ptr::eq(child, read) {
                self.collect(child);
            }
        }
    }
}
