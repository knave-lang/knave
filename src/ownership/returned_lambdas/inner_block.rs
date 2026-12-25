use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::ownership::definitions::LocalDefinitions;
use crate::ownership::later_change_reads::LaterChangeReads;
use crate::ownership::loans::CaptureUses;
use crate::types::{
    ReturnedValues, Type, TypedBinder, TypedBlock, TypedBodyItem, TypedControl, TypedExpr,
    TypedLambda,
};

pub struct InnerBlock<'p> {
    matched: Vec<&'p TypedBinder>,
    block: &'p TypedBlock,
    leaving: Vec<&'p TypedExpr>,
}

impl<'p> InnerBlock<'p> {
    pub fn each_with_leaving_closures(
        control: &'p TypedControl,
        values: &ReturnedValues<'_>,
    ) -> Vec<Self> {
        (Self::opened_by(control).into_iter())
            .map(|(matched, block)| Self {
                matched,
                block,
                leaving: values.closures_leaving(block),
            })
            .filter(|inner| !inner.leaving.is_empty())
            .collect()
    }

    fn opened_by(control: &'p TypedControl) -> Vec<(Vec<&'p TypedBinder>, &'p TypedBlock)> {
        match control {
            TypedControl::Block(block) => vec![(Vec::new(), block)],
            TypedControl::If(..) => Vec::new(),
            TypedControl::Match(matched) => (matched.arms.iter())
                .map(|arm| (arm.pattern.binders(), &arm.body))
                .collect(),
        }
    }

    pub fn owned(&self, definitions: &mut LocalDefinitions) -> FxHashSet<BindingId> {
        let mut owned = definitions.of_block(self.block);
        owned.extend(self.matched.iter().map(|binder| binder.binding));
        owned
    }

    pub fn closures_over_its_locals(&self) -> impl Iterator<Item = &'p TypedLambda> {
        let locals: FxHashSet<BindingId> = (self.matched.iter().copied())
            .chain(self.block.items.iter().filter_map(TypedBodyItem::binder))
            .filter(|binder| !Self::borrows_a_reference(&binder.ty))
            .map(|binder| binder.binding)
            .collect();
        let changes = LaterChangeReads::within(self.block);
        (self.leaving.iter())
            .filter_map(|value| Some((value.lambda_value()?, value.span)))
            .filter(move |(closure, made)| {
                Self::captures_any(closure, &locals) && !changes.reads_a_change_of(closure, *made)
            })
            .map(|(closure, _)| closure)
    }

    fn borrows_a_reference(ty: &Type) -> bool {
        ty.is_reference() && ty.referent().is_reference()
    }

    fn captures_any(closure: &TypedLambda, locals: &FxHashSet<BindingId>) -> bool {
        (CaptureUses::in_body_of(closure).iter())
            .any(|captured| locals.contains(&captured.place.root()))
    }
}
