use super::body_builder::BodyBuilder;
use super::dropped_value::DroppedValue;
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

    pub fn return_to_the_loop(self) -> Walked {
        let left = self.builder.loops().open_locals().in_the_innermost_loop();
        self.leave(&left, |builder, dropped| {
            builder.loops().return_to_innermost(dropped);
        })
    }

    pub fn leave_the_body(self) -> Walked {
        let left = self.builder.loops().open_locals().in_the_whole_body();
        self.leave(&left, |_, _| {})
    }

    fn leave(
        self,
        left: &[DroppedValue],
        proceed: impl FnOnce(&mut BodyBuilder<'w>, PointId),
    ) -> Walked {
        let dropped = (self.builder.evaluation()).drop_opaque_holders(left, self.at);
        proceed(self.builder, dropped);
        Walked::at(self.builder.join(&[]))
    }
}
