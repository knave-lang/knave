use super::body_shape::BodyShape;
use super::open_regions::OpenRegions;
use super::placeholder_body::PlaceholderBody;
use super::scanned_placeholders::ScannedPlaceholders;
use super::template_point::TemplatePoint;
use super::template_region::TemplateRegion;

#[derive(Default)]
pub(super) struct OpenBodies {
    regions: OpenRegions,
    placeholders: ScannedPlaceholders,
}

impl OpenBodies {
    pub fn regions(&self) -> &OpenRegions {
        &self.regions
    }

    pub fn regions_mut(&mut self) -> &mut OpenRegions {
        &mut self.regions
    }

    pub fn add_placeholder(&mut self, index: usize) {
        self.placeholders
            .add(index, PlaceholderBody::inside(&self.regions));
    }

    pub fn end_if(
        &mut self,
        accepts: impl FnOnce(TemplateRegion) -> bool,
        end: TemplatePoint,
    ) -> Option<TemplateRegion> {
        let region = self.regions.pop_if(accepts)?;
        self.end(region, end);
        Some(region)
    }

    pub fn end_closures(&mut self, end: TemplatePoint) {
        while self
            .end_if(TemplateRegion::is_closure_expression, end)
            .is_some()
        {}
    }

    pub fn close(&mut self, closer: char, symbol: std::ops::Range<TemplatePoint>) {
        while let Some(region) = self.regions.pop_if(|_| true) {
            if region.closes_with(closer) {
                self.end_if(
                    |region| matches!(region, TemplateRegion::LetLoop { .. }),
                    symbol.end,
                );
                return;
            }
            self.end(region, symbol.start);
        }
    }

    pub fn into_bodies(mut self, end: TemplatePoint) -> Vec<(usize, PlaceholderBody)> {
        while self.end_if(|_| true, end).is_some() {}
        self.placeholders
            .shape_bodies_from(TemplatePoint::default(), BodyShape::Expression { end });
        self.placeholders.into_bodies()
    }

    fn end(&mut self, region: TemplateRegion, end: TemplatePoint) {
        if let Some((start, shape)) = region.body_at(end) {
            self.placeholders.shape_bodies_from(start, shape);
        }
    }
}
