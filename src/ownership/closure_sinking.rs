use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};

use super::helper_value::HelperValue;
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
            match self.take_host_of(&item) {
                Some(host) => {
                    block.items.extend(self.effects_of(&mut item));
                    self.expr(item.expr_mut());
                    self.carried.entry(host).or_default().push(item);
                }
                None => {
                    self.expr(item.expr_mut());
                    block.items.push(item);
                }
            }
        }
    }

    fn take_host_of(&mut self, item: &TypedBodyItem) -> Option<LambdaAddress> {
        self.hosts.remove(&HelperValue::address_in(item.expr())?)
    }

    fn effects_of(&mut self, helper: &mut TypedBodyItem) -> Vec<TypedBodyItem> {
        let mut effects = HelperValue::take_effects(helper.expr_mut());
        for effect in &mut effects {
            self.expr(effect.expr_mut());
        }
        effects
    }
}
