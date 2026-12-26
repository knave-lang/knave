use super::lexeme::Lexeme;
use super::placeholder_body::PlaceholderBody;
use super::template_point::TemplatePoint;
use super::template_region::TemplateRegion;

#[derive(Default)]
pub(super) struct OpenRegions {
    regions: Vec<TemplateRegion>,
}

impl OpenRegions {
    pub fn push(&mut self, region: TemplateRegion) {
        self.regions.push(region);
    }

    pub fn pop(&mut self) -> Option<TemplateRegion> {
        self.regions.pop()
    }

    pub fn pop_if(
        &mut self,
        accepts: impl FnOnce(TemplateRegion) -> bool,
    ) -> Option<TemplateRegion> {
        self.regions.pop_if(|region| accepts(*region))
    }

    pub fn innermost_is(&self, accepts: impl FnOnce(TemplateRegion) -> bool) -> bool {
        self.regions.last().copied().is_some_and(accepts)
    }

    pub fn advance(&mut self, lexeme: Lexeme<'_>) -> Option<TemplatePoint> {
        let region = self.regions.last_mut()?;
        let advanced = region.before(lexeme);
        let left = std::mem::replace(region, advanced);
        left.unbraced_start()
            .filter(|_| advanced == TemplateRegion::WhileLetPattern)
    }

    pub fn body(&self) -> PlaceholderBody {
        let mut assigns_again = false;
        for region in self.regions.iter().rev() {
            if let Some(start) = region.body_start() {
                return PlaceholderBody {
                    start,
                    unbraced_end: None,
                    assigns_again,
                };
            }
            assigns_again |= *region == TemplateRegion::WhileLetValue;
        }
        PlaceholderBody {
            start: TemplatePoint::default(),
            unbraced_end: None,
            assigns_again,
        }
    }

    pub fn reads_a_condition(&self) -> bool {
        self.regions
            .iter()
            .rev()
            .find(|region| !region.is_closure_expression())
            .is_some_and(|region| region.reads_a_condition())
    }
}
