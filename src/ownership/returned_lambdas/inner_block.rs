use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::ownership::definitions::LocalDefinitions;
use crate::ownership::later_change_reads::LaterChangeReads;
use crate::ownership::loans::{CaptureUses, KeptNames};
use crate::types::{
    ReturnedValues, Type, TypedArm, TypedBinder, TypedBlock, TypedBodyItem, TypedControl,
    TypedExpr, TypedLambda, TypedMatch,
};

pub struct InnerBlock<'p> {
    opened_by: Option<(&'p TypedMatch, &'p TypedArm)>,
    block: &'p TypedBlock,
    leaving: Vec<&'p TypedExpr>,
}

impl<'p> InnerBlock<'p> {
    pub fn each_with_leaving_closures(
        control: &'p TypedControl,
        values: &ReturnedValues<'_>,
    ) -> Vec<Self> {
        (Self::blocks_of(control).into_iter())
            .map(|(opened_by, block)| Self {
                opened_by,
                block,
                leaving: values.closures_leaving(block),
            })
            .filter(|inner| !inner.leaving.is_empty())
            .collect()
    }

    fn blocks_of(
        control: &'p TypedControl,
    ) -> Vec<(Option<(&'p TypedMatch, &'p TypedArm)>, &'p TypedBlock)> {
        match control {
            TypedControl::Block(block) => vec![(None, block)],
            TypedControl::If(..) => Vec::new(),
            TypedControl::Match(matched) => (matched.arms.iter())
                .map(|arm| (Some((matched, arm)), &arm.body))
                .collect(),
        }
    }

    pub fn owned(&self, definitions: &mut LocalDefinitions) -> FxHashSet<BindingId> {
        let mut owned = definitions.of_block(self.block);
        owned.extend(self.matched_binders().iter().map(|binder| binder.binding));
        owned
    }

    pub fn closures_over_its_locals(&self) -> impl Iterator<Item = &'p TypedLambda> {
        let locals: FxHashSet<BindingId> = (self.binders())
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

    pub fn binders_captured_by(&self, closure: &TypedLambda) -> Vec<&'p TypedBinder> {
        let captured = CaptureUses::in_body_of(closure);
        (self.binders())
            .filter(|binder| (captured.iter()).any(|used| used.place.root() == binder.binding))
            .collect()
    }

    pub fn names_kept_by(&self, kept: &KeptNames<'_>) -> Vec<&'p TypedBinder> {
        (self.opened_by).map_or_else(Vec::new, |(matched, arm)| kept.of_arm(matched, arm))
    }

    fn binders(&self) -> impl Iterator<Item = &'p TypedBinder> {
        (self.matched_binders().into_iter())
            .chain(self.block.items.iter().filter_map(TypedBodyItem::binder))
    }

    fn matched_binders(&self) -> Vec<&'p TypedBinder> {
        (self.opened_by).map_or_else(Vec::new, |(_, arm)| arm.pattern.binders())
    }

    fn borrows_a_reference(ty: &Type) -> bool {
        ty.is_reference() && ty.referent().is_reference()
    }

    fn captures_any(closure: &TypedLambda, locals: &FxHashSet<BindingId>) -> bool {
        (CaptureUses::in_body_of(closure).iter())
            .any(|captured| locals.contains(&captured.place.root()))
    }
}
