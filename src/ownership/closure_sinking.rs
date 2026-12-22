use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};

use super::lambda_address::LambdaAddress;
use crate::types::{
    TypedBlock, TypedBodyItem, TypedControl, TypedExpr, TypedExprKind, TypedLambda, TypedProgram,
};

pub struct ClosureSinking {
    hosts: FxHashMap<LambdaAddress, LambdaAddress>,
    ancestors: FxHashSet<LambdaAddress>,
    carried: FxHashMap<LambdaAddress, Vec<TypedBodyItem>>,
}

impl ClosureSinking {
    pub fn new(
        hosts: FxHashMap<LambdaAddress, LambdaAddress>,
        ancestors: FxHashSet<LambdaAddress>,
    ) -> Self {
        Self {
            hosts,
            ancestors,
            carried: FxHashMap::default(),
        }
    }

    pub fn apply(mut self, program: &mut TypedProgram) {
        for definition in program
            .modules
            .iter_mut()
            .flat_map(|module| &mut module.definitions)
        {
            self.expr(&mut definition.value);
        }
    }

    fn expr(&mut self, expr: &mut TypedExpr) {
        match &mut expr.kind {
            TypedExprKind::Fn(lambda) => self.lambda(lambda),
            TypedExprKind::Control(TypedControl::Block(block)) => self.block(block),
            TypedExprKind::Control(TypedControl::Match(matched)) => {
                self.expr(&mut matched.value);
                for arm in &mut matched.arms {
                    self.block(&mut arm.body);
                }
            }
            _ => {
                for child in expr.children_mut() {
                    self.expr(child);
                }
            }
        }
    }

    fn lambda(&mut self, lambda: &mut Rc<TypedLambda>) {
        let address = LambdaAddress::of(lambda);
        if self.ancestors.contains(&address) {
            self.block(&mut Rc::make_mut(lambda).body);
        }
        if let Some(helpers) = self.carried.remove(&address) {
            Rc::make_mut(lambda).body.items.splice(0..0, helpers);
        }
    }

    fn block(&mut self, block: &mut TypedBlock) {
        for mut item in std::mem::take(&mut block.items) {
            let host = self.host_of(&item);
            self.expr(item.expr_mut());
            match host {
                Some(host) => self.carried.entry(host).or_default().push(item),
                None => block.items.push(item),
            }
        }
    }

    fn host_of(&self, item: &TypedBodyItem) -> Option<LambdaAddress> {
        match &item.expr().kind {
            TypedExprKind::Fn(closure) => self.hosts.get(&LambdaAddress::of(closure)).copied(),
            _ => None,
        }
    }
}
