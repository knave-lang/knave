use super::borrow_depth::BorrowDepth;
use super::borrow_layers::BorrowLayers;
use super::borrowing_argument::BorrowingArgument;
use super::passage::Passage;
use crate::types::{GenericId, Lifetime, MentionedGenerics, Type, TypeLifetimes};

#[derive(Clone, Copy)]
pub(super) struct SignatureReach<'t> {
    parameters: &'t [Type],
    target: &'t Type,
    instantiated: &'t [Type],
    layers: BorrowLayers<'t>,
    is_lent: bool,
}

impl<'t> SignatureReach<'t> {
    pub(super) fn new(
        (parameters, target): (&'t [Type], &'t Type),
        callee: &'t Type,
        layers: BorrowLayers<'t>,
    ) -> Self {
        Self {
            parameters,
            target,
            instantiated: callee.parameters().unwrap_or_default(),
            layers,
            is_lent: false,
        }
    }

    pub(super) fn lent(&self, position: usize) -> BorrowingArgument {
        let lending = Self {
            is_lent: true,
            ..*self
        };
        lending.borrowing(position, BorrowDepth::OUTERMOST)
    }

    pub(super) fn through_generics(&self, depth: BorrowDepth) -> Vec<BorrowingArgument> {
        MentionedGenerics::of(self.target)
            .into_ids()
            .into_iter()
            .flat_map(|generic| {
                let layers = Self::layers_above(self.target, generic).unwrap_or_default();
                let inside = depth.inside(layers);
                (self.parameters.iter().enumerate()).filter_map(move |(position, parameter)| {
                    let layers = Self::layers_above(parameter, generic)?;
                    Some(self.borrowing(position, inside.beneath(layers)))
                })
            })
            .collect()
    }

    pub(super) fn has_an_untied_borrow(&self, lending: &[usize]) -> bool {
        let has_no_source = !(lending.iter()).any(|position| {
            self.layers
                .hold_a_borrow(&self.parameters[*position], BorrowDepth::OUTERMOST)
        });
        has_no_source
            || (TypeLifetimes::of(self.target).all().into_iter())
                .filter(|lifetime| *lifetime != Lifetime::Elided)
                .any(|written| !self.is_named_by_a_parameter(written))
    }

    fn is_named_by_a_parameter(&self, written: Lifetime) -> bool {
        (self.parameters.iter())
            .any(|parameter| TypeLifetimes::of(parameter).all().contains(&written))
    }

    fn borrowing(&self, position: usize, depth: BorrowDepth) -> BorrowingArgument {
        BorrowingArgument {
            position,
            depth,
            passage: self.passage(position, depth),
        }
    }

    pub(super) fn passage(&self, position: usize, depth: BorrowDepth) -> Passage {
        let parameter = self.parameters.get(position);
        let is_whole = (parameter.zip(self.instantiated.get(position))).is_some_and(
            |(parameter, instantiated)| self.takes_every_borrow(parameter, instantiated, depth),
        );
        if is_whole {
            Passage::Certain
        } else {
            Passage::Possible
        }
    }

    fn layers_above(ty: &Type, generic: GenericId) -> Option<usize> {
        match ty {
            Type::Generic(found) => (*found == generic).then_some(0),
            Type::Ref(_, inner) | Type::Mut(_, inner) => {
                Self::layers_above(inner, generic).map(|layers| layers + 1)
            }
            Type::Named(_, arguments) => (arguments.iter())
                .filter_map(|argument| Self::layers_above(argument, generic))
                .min(),
            Type::Function(_, _, result) => Self::layers_above(result, generic),
            _ => None,
        }
    }

    fn takes_every_borrow(
        &self,
        parameter: &Type,
        instantiated: &Type,
        depth: BorrowDepth,
    ) -> bool {
        if !self.layers.hold_a_borrow(instantiated, depth) {
            return true;
        }
        match (parameter, instantiated) {
            (Type::Generic(generic), _) => self.target.mentions(*generic),
            (Type::Named(..), Type::Named(..)) => {
                self.takes_every_part(parameter, instantiated, depth)
            }
            _ => self.takes_every_layer(parameter, instantiated, depth),
        }
    }

    fn takes_every_part(&self, parameter: &Type, instantiated: &Type, depth: BorrowDepth) -> bool {
        let takes_its_own =
            !self.layers.hold_a_borrow(parameter, depth) || self.takes_the_borrow_of(parameter);
        takes_its_own
            && (parameter.parts().into_iter().zip(instantiated.parts()))
                .all(|(part, instantiated)| self.takes_every_borrow(part, instantiated, depth))
    }

    fn takes_every_layer(&self, parameter: &Type, instantiated: &Type, depth: BorrowDepth) -> bool {
        match (parameter, instantiated) {
            (Type::Ref(..) | Type::Mut(..), _) if depth.is_outermost() => {
                self.takes_the_borrow_of(parameter)
            }
            (
                Type::Ref(_, inner) | Type::Mut(_, inner),
                Type::Ref(_, instantiated) | Type::Mut(_, instantiated),
            ) => self.takes_every_borrow(inner, instantiated, depth.inside(1)),
            (Type::Function(_, _, result), Type::Function(_, _, instantiated)) => {
                self.takes_every_borrow(result, instantiated, depth)
            }
            _ => false,
        }
    }

    fn takes_the_borrow_of(&self, parameter: &Type) -> bool {
        self.is_lent
            && (self
                .layers
                .hold_one_borrow(parameter, BorrowDepth::OUTERMOST)
                || Self::ties_its_borrows_to_one_lifetime(parameter))
    }

    fn ties_its_borrows_to_one_lifetime(parameter: &Type) -> bool {
        !TypeLifetimes::of(parameter).names_written()
    }
}
