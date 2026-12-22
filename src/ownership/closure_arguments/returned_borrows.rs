use crate::ownership::loans::{BodyFacts, BorrowOrigin, HeldValue};

#[derive(Default)]
pub struct ReturnedBorrows<'w> {
    origins: Vec<BorrowOrigin>,
    bodies: Vec<BodyFacts<'w>>,
}

impl<'w> ReturnedBorrows<'w> {
    pub fn origins(&self) -> Vec<BorrowOrigin> {
        self.origins.clone()
    }

    pub fn origins_within(&self, value: HeldValue) -> impl Iterator<Item = BorrowOrigin> + '_ {
        self.bodies.iter().flat_map(move |body| {
            (body.origins()).of_binding(value.binding(), value.kept_captures())
        })
    }

    pub fn beneath(self, layers: usize) -> Self {
        Self {
            origins: (0..layers).fold(self.origins, |origins, _| {
                origins
                    .into_iter()
                    .filter_map(BorrowOrigin::referent)
                    .collect()
            }),
            ..self
        }
    }

    pub fn merged(mut self, other: Self) -> Self {
        self.origins.extend(other.origins);
        self.bodies.extend(other.bodies);
        self
    }
}

impl<'w> From<BodyFacts<'w>> for ReturnedBorrows<'w> {
    fn from(body: BodyFacts<'w>) -> Self {
        Self {
            origins: body.origins().of_result(),
            bodies: vec![body],
        }
    }
}

impl From<HeldValue> for ReturnedBorrows<'_> {
    fn from(value: HeldValue) -> Self {
        Self {
            origins: vec![BorrowOrigin::Held(value)],
            bodies: Vec::new(),
        }
    }
}
