use std::convert::Infallible;
use std::ops::ControlFlow;

use super::called_body::CalledBody;
use super::loan::Loan;
use super::temporary_scope::TemporaryScope;
use crate::types::{TypedBlock, TypedBodyItem};

#[derive(Clone, Copy)]
pub struct BlockLoans<'e> {
    block: &'e TypedBlock,
    scope: TemporaryScope,
}

impl<'e> BlockLoans<'e> {
    pub fn new(block: &'e TypedBlock, scope: TemporaryScope) -> Self {
        Self { block, scope }
    }

    pub fn of_called(called: CalledBody<'e>) -> Self {
        Self::new(called.block, called.scope)
    }

    pub fn for_each(self, mut lend: impl FnMut(Loan<'e>)) {
        let _: ControlFlow<Infallible> = self.try_each(&mut |loan| {
            lend(loan);
            ControlFlow::Continue(())
        });
    }

    pub fn try_each<B>(self, lend: &mut impl FnMut(Loan<'e>) -> ControlFlow<B>) -> ControlFlow<B> {
        (self.block.items.iter())
            .filter_map(|item| match item {
                TypedBodyItem::Let(_, value) => Some(value),
                TypedBodyItem::Expr(_) => None,
            })
            .try_for_each(|bound| lend(Loan::Operand(bound, TemporaryScope::Statement)))?;
        match self.block.tail() {
            Some(tail) => lend(Loan::Operand(tail, self.scope)),
            None => ControlFlow::Continue(()),
        }
    }
}
