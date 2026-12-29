use super::body_shape::BodyShape;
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

    pub fn shape_bodies_from(&mut self, start: TemplatePoint, shape: BodyShape) {
        for (_, body) in &mut self.placeholders {
            if body.start == start {
                body.shape = shape;
            }
        }
    }

    pub fn into_bodies(self) -> Vec<(usize, PlaceholderBody)> {
        self.placeholders
    }
}
