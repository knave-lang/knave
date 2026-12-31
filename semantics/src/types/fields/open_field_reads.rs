use super::declaring_structs::DeclaringStructs;
use super::possibly_private_read::PossiblyPrivateRead;
use super::shared_fields::SharedFields;
use crate::core::{BindingId, FieldLabel};
use crate::source::Span;
use crate::types::bounds::BoundOrigin;
use crate::types::declarations::Declarations;
use crate::types::inferred_read::InferredRead;
use crate::types::open_read_facts::{OpenReadFacts, OpenedRead};
use crate::types::settled_read::{PinnedStruct, SettledRead};
use crate::types::ty::{Bound, Type, TypeVar};
use crate::types::unifier::Unifier;

pub(in crate::types) struct OpenFieldReads<'c> {
    unifier: &'c mut Unifier,
    reads: &'c mut OpenReadFacts,
    declarations: &'c Declarations,
}

impl<'c> OpenFieldReads<'c> {
    pub(in crate::types) fn new(
        unifier: &'c mut Unifier,
        reads: &'c mut OpenReadFacts,
        declarations: &'c Declarations,
    ) -> Self {
        Self {
            unifier,
            reads,
            declarations,
        }
    }

    pub(in crate::types) fn infer(&mut self, owner: &Type, label: &FieldLabel) -> Option<Type> {
        let binding = SharedFields::new(self.declarations).trait_for(label)?;
        let owner = self.open_owner(owner, label)?;
        Some(self.open(owner, binding, label))
    }

    pub(in crate::types) fn record_if_possibly_private(
        &mut self,
        owner: &Type,
        label: &FieldLabel,
    ) {
        if SharedFields::new(self.declarations).may_be_hidden_from(label) {
            let possibly_private = PossiblyPrivateRead::new(owner.clone(), label.clone());
            (self.reads.possibly_private_mut()).record([possibly_private]);
        }
    }

    pub(in crate::types) fn is_judged(&self, label: &FieldLabel) -> bool {
        self.reads.possibly_private().is_judged(label.span)
    }

    pub(in crate::types) fn only_owner(&self, label: &FieldLabel) -> Option<PinnedStruct> {
        self.pinned_owner(label.span)
            .or_else(|| self.sole_declarer(label))
    }

    fn sole_declarer(&self, label: &FieldLabel) -> Option<PinnedStruct> {
        match DeclaringStructs::of(self.declarations.types(), &[label])
            .seen()
            .as_slice()
        {
            [declarer] => Some(PinnedStruct::by_value(*declarer)),
            _ => None,
        }
    }

    fn open_owner(&self, owner: &Type, label: &FieldLabel) -> Option<TypeVar> {
        match self.unifier.substitution().shallow(owner) {
            Type::Ref(_, inner) | Type::Mut(_, inner) => self.open_owner(&inner, label),
            Type::Var(var) if self.is_open(var, label) => Some(var),
            _ => None,
        }
    }

    fn is_open(&self, owner: TypeVar, label: &FieldLabel) -> bool {
        let pinned = self.pinned_owner(label.span).is_some();
        self.unifier.substitution().literal_kind(owner).is_none() && !pinned
    }

    fn pinned_owner(&self, read: Span) -> Option<PinnedStruct> {
        match self.reads.settled(read)? {
            SettledRead::Owner(owner) => Some(*owner),
            SettledRead::Read(_) => None,
        }
    }

    fn open(&mut self, owner: TypeVar, binding: BindingId, label: &FieldLabel) -> Type {
        let read = label.span;
        let known = (self.unifier.substitution().bounds(owner).iter())
            .find(|bound| bound.binding == binding);
        if let Some(argument) = known.and_then(|bound| bound.argument.clone()) {
            return argument;
        }
        let (argument, origin) = match self.reads.settled(read) {
            Some(SettledRead::Read(settled)) => (settled.clone(), InferredRead::settled(read)),
            _ => (self.unifier.variables().fresh(), InferredRead::open(read)),
        };
        let mut bound = Bound::with_argument(binding, argument.clone());
        bound.origins.add(BoundOrigin::InferredRead(origin));
        self.unifier.variables().state_mut(owner).bounds.add(bound);
        let opened = OpenedRead {
            owner,
            read: argument.clone(),
            label: label.clone(),
        };
        self.reads.open(opened);
        argument
    }
}
