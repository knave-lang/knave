use rustc_hash::FxHashSet;

use crate::ownership::lambda_address::LambdaAddress;
use crate::types::TypedExpr;

#[derive(Clone, Default)]
pub struct HeldLends<'p> {
    pub arguments: Vec<&'p TypedExpr>,
    pub owners: Vec<&'p TypedExpr>,
    pub closures: FxHashSet<LambdaAddress>,
    pub hides_its_borrow: bool,
}

impl<'p> HeldLends<'p> {
    pub fn merged(mut self, other: Self) -> Self {
        Self::add_new(&mut self.arguments, other.arguments);
        Self::add_new(&mut self.owners, other.owners);
        self.closures.extend(other.closures);
        self.hides_its_borrow |= other.hides_its_borrow;
        self
    }

    pub fn within(self, closure: LambdaAddress) -> Self {
        Self {
            closures: std::iter::once(closure).collect(),
            ..self
        }
    }

    pub fn without_closures(self) -> Self {
        Self {
            closures: FxHashSet::default(),
            ..self
        }
    }

    pub fn reach_a_closure(&self) -> bool {
        !self.closures.is_empty()
    }

    pub fn hidden_owners(&self) -> &[&'p TypedExpr] {
        if self.hides_its_borrow {
            &self.owners
        } else {
            &[]
        }
    }

    pub fn size(&self) -> usize {
        self.arguments.len()
            + self.owners.len()
            + self.closures.len()
            + usize::from(self.hides_its_borrow)
    }

    fn add_new(held: &mut Vec<&'p TypedExpr>, added: Vec<&'p TypedExpr>) {
        for expr in added {
            if !held.iter().any(|known| std::ptr::eq(*known, expr)) {
                held.push(expr);
            }
        }
    }
}
