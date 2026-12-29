use super::placeholder_body::PlaceholderBody;
use super::template_point::TemplatePoint;

#[derive(Default)]
pub(super) struct ScannedPlaceholders {
    placeholders: Vec<(usize, PlaceholderBody)>,
}

impl ScannedPlaceholders {
    pub fn add(&mut self, index: usize, body: PlaceholderBody) {
        self.placeholders.push((index, body));
    }

    pub fn move_before_the_loop(&mut self, condition: TemplatePoint, around: PlaceholderBody) {
        for body in self.bodies_from(condition) {
            *body = PlaceholderBody {
                assigns_again: true,
                is_deferred: true,
                ..around
            };
        }
    }

    pub fn end_bodies_from(&mut self, start: TemplatePoint, end: TemplatePoint) {
        for body in self.bodies_from(start) {
            body.unbraced_end = Some(end);
        }
    }

    pub fn into_bodies(self) -> Vec<(usize, PlaceholderBody)> {
        self.placeholders
    }

    fn bodies_from(&mut self, start: TemplatePoint) -> impl Iterator<Item = &mut PlaceholderBody> {
        self.placeholders
            .iter_mut()
            .map(|(_, body)| body)
            .filter(move |body| body.start == start)
    }
}
