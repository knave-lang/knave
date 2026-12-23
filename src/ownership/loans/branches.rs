use super::body_builder::BodyBuilder;
use super::holdings::Holdings;
use super::point_id::PointId;
use super::walked::Walked;

pub struct Branches(pub Vec<Walked>);

impl Branches {
    pub fn joined(self, builder: &mut BodyBuilder<'_>) -> Walked {
        let (ends, held): (Vec<PointId>, Vec<Holdings>) = (self.0.into_iter())
            .map(|branch| (branch.end, branch.held))
            .unzip();
        let held = (held.into_iter()).fold(Holdings::default(), Holdings::merged);
        Walked::holding(builder.join(&ends), held)
    }
}
