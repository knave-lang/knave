use super::body_builder::BodyBuilder;
use super::lending::Lending;
use super::loan_place::LoanPlace;
use super::walked::Walked;
use crate::source::Span;

pub struct PlaceUse<'b, 'w> {
    builder: &'b mut BodyBuilder<'w>,
    owner: Walked,
}

impl<'b, 'w> PlaceUse<'b, 'w> {
    pub fn after(owner: Walked, builder: &'b mut BodyBuilder<'w>) -> Self {
        Self { builder, owner }
    }

    pub fn lend(self, lending: Lending) -> Walked {
        let point = self.builder.join(&[self.owner.end]);
        let lent = self.builder.lender(point).lend(lending);
        Walked::holding(point, self.owner.held.merged(lent))
    }

    pub fn read(self, place: LoanPlace, span: Span) -> Walked {
        let point = self.builder.join(&[self.owner.end]);
        self.builder.lender(point).read(place, span);
        Walked::holding(point, self.owner.held)
    }
}
