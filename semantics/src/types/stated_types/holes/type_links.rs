use super::linked_type::LinkedType;
use super::trait_row::TraitRow;
use super::type_holes::TypeHoles;
use crate::core::BindingId;
use crate::types::ty::{Bound, Type};
use crate::types::typed::TypedProgram;

pub(in crate::types::stated_types) struct TypeLinks<'p> {
    program: &'p TypedProgram,
    links: Vec<TypeLink>,
}

pub(in crate::types::stated_types) enum TypeLink {
    Bound(BoundLink),
    Receiver(ReceiverLink),
}

pub(in crate::types::stated_types) struct BoundLink {
    pub(in crate::types::stated_types) implementor: LinkedType,
    pub(in crate::types::stated_types) rust_trait: BindingId,
    pub(in crate::types::stated_types) argument: LinkedType,
}

pub(in crate::types::stated_types) struct ReceiverLink {
    pub(in crate::types::stated_types) receiver: Type,
    pub(in crate::types::stated_types) signature: LinkedType,
}

impl<'p> TypeLinks<'p> {
    pub(in crate::types::stated_types) fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            links: Vec::new(),
        }
    }

    pub(in crate::types::stated_types) fn add(&mut self, link: TypeLink) {
        self.links.push(link);
    }

    pub(in crate::types::stated_types) fn set_aside(&mut self) -> Vec<TypeLink> {
        std::mem::take(&mut self.links)
    }

    pub(in crate::types::stated_types) fn restore(&mut self, links: Vec<TypeLink>) {
        self.links = links;
    }

    pub(in crate::types::stated_types) fn follow(&mut self, holes: &mut TypeHoles) {
        let mut settled_some = true;
        while std::mem::take(&mut settled_some) {
            for link in std::mem::take(&mut self.links) {
                if self.settle(&link, holes) {
                    settled_some = true;
                } else {
                    self.links.push(link);
                }
            }
        }
    }

    fn settle(&self, link: &TypeLink, holes: &mut TypeHoles) -> bool {
        match link {
            TypeLink::Bound(link) => self.settle_bound(link, holes),
            TypeLink::Receiver(link) => {
                let settles = holes.is_filled(&link.receiver);
                if settles {
                    holes.meet(&link.signature.opened, &link.signature.known);
                }
                settles
            }
        }
    }

    fn settle_bound(&self, link: &BoundLink, holes: &mut TypeHoles) -> bool {
        match self.row(link, holes) {
            TraitRow::Lone {
                implementor,
                argument,
            } => {
                holes.meet(&link.implementor.opened, &implementor);
                holes.meet(&link.argument.opened, &argument);
                true
            }
            TraitRow::Missing if holes.is_filled(&link.implementor.opened) => {
                holes.meet(&link.argument.opened, &link.argument.known);
                true
            }
            TraitRow::Missing | TraitRow::Several => false,
        }
    }

    fn row(&self, link: &BoundLink, holes: &TypeHoles) -> TraitRow {
        let implementor = LinkedType {
            opened: holes.beneath_pointers(&link.implementor.opened),
            known: holes.beneath_pointers(&link.implementor.known),
        };
        let bound = Bound::with_argument(link.rust_trait, holes.resolved(&link.argument.opened));
        TraitRow::of(self.program, &implementor, (&bound, &link.argument.known))
    }

    pub(in crate::types::stated_types) fn lone_argument(
        &self,
        rust_trait: BindingId,
        implementor: &Type,
        holes: &mut TypeHoles,
    ) -> Option<Type> {
        let open = holes.hole();
        let link = BoundLink {
            implementor: LinkedType {
                opened: implementor.clone(),
                known: implementor.clone(),
            },
            rust_trait,
            argument: LinkedType {
                opened: open.clone(),
                known: open,
            },
        };
        match self.row(&link, holes) {
            TraitRow::Lone { argument, .. } => Some(argument),
            TraitRow::Several | TraitRow::Missing => None,
        }
    }
}
