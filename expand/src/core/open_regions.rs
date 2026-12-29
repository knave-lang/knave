use super::leading_block::LeadingBlock;
use super::lexeme::Lexeme;
use super::lexeme_trail::LexemeTrail;
use super::open_arm::OpenArm;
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

    pub fn pop_if(
        &mut self,
        accepts: impl FnOnce(TemplateRegion) -> bool,
    ) -> Option<TemplateRegion> {
        self.regions.pop_if(|region| accepts(*region))
    }

    pub fn reads_a_condition(&self) -> bool {
        self.innermost_first()
            .find(|region| !region.is_closure_expression())
            .is_some_and(TemplateRegion::reads_a_condition)
    }

    pub fn advance(&mut self, lexeme: Lexeme<'_>, trail: &LexemeTrail<'_>, end: TemplatePoint) {
        if let Some(region) = self.regions.last_mut() {
            *region = region.before(lexeme, trail, end);
        }
    }

    pub fn innermost_first(&self) -> impl Iterator<Item = TemplateRegion> {
        self.regions.iter().rev().copied()
    }

    pub fn statement(&mut self) -> Option<&mut LeadingBlock> {
        match self.regions.last_mut()? {
            TemplateRegion::Statement(statement) => Some(statement),
            _ => None,
        }
    }

    pub fn arm(&mut self) -> OpenArm<'_> {
        OpenArm::new(&mut self.regions)
    }
}
