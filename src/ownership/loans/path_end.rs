use super::body_builder::BodyBuilder;
use super::point_id::PointId;
use super::walked::Walked;

pub struct PathEnd<'b, 'w> {
    builder: &'b mut BodyBuilder<'w>,
    at: PointId,
}

impl<'b, 'w> PathEnd<'b, 'w> {
    pub fn new(builder: &'b mut BodyBuilder<'w>, at: PointId) -> Self {
        Self { builder, at }
    }

    pub fn return_to_the_loop(mut self) -> Walked {
        let dropped = self.drop_open_holders();
        self.builder.loops().return_to_innermost(dropped);
        self.nowhere()
    }

    pub fn leave_the_body(mut self) -> Walked {
        self.drop_open_holders();
        self.nowhere()
    }

    fn drop_open_holders(&mut self) -> PointId {
        let open = self.builder.loops().open_locals().in_the_whole_body();
        (self.builder.evaluation()).drop_opaque_holders(&open, self.at)
    }

    fn nowhere(self) -> Walked {
        Walked::at(self.builder.join(&[]))
    }
}
