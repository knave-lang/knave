use super::body_builder::BodyBuilder;
use super::closure_captures::ClosureCaptures;
use super::loan_rules::LoanRules;
use super::named_closure::NamedClosure;
use super::point_id::PointId;
use super::walked_body::WalkedBody;

pub struct CapturedClosures<'c, 'w> {
    named: &'c [NamedClosure<'w>],
    rules: &'w LoanRules<'w>,
}

impl<'c, 'w> CapturedClosures<'c, 'w> {
    pub fn new(named: &'c [NamedClosure<'w>], rules: &'w LoanRules<'w>) -> Self {
        Self { named, rules }
    }

    pub fn lent_in(&self, builder: &mut BodyBuilder<'w>) -> WalkedBody<'w> {
        let mut body = WalkedBody::default();
        for named in self.named {
            let captured =
                ClosureCaptures::of(named.lambda, self.rules).lend_at(builder, PointId::ENTRY);
            body.name_closure(NamedClosure {
                held: captured.held,
                ..*named
            });
        }
        body
    }
}
