use super::leading_block::LeadingBlock;
use super::lexeme_trail::LexemeTrail;
use super::match_arm::MatchArm;
use super::pattern_bars::PatternBars;
use super::template_point::TemplatePoint;
use super::template_region::TemplateRegion;
use super::unbraced_body::UnbracedBody;

pub(super) struct OpenArm<'r> {
    regions: &'r mut Vec<TemplateRegion>,
}

impl<'r> OpenArm<'r> {
    pub fn new(regions: &'r mut Vec<TemplateRegion>) -> Self {
        Self { regions }
    }

    pub fn reads_a_pattern(&self) -> bool {
        self.regions
            .iter()
            .rev()
            .find(|region| {
                !matches!(
                    region,
                    TemplateRegion::Bracket { .. } | TemplateRegion::Statement(_)
                )
            })
            .is_some_and(|region| matches!(region, TemplateRegion::Arm(MatchArm::Pattern(_))))
    }

    pub fn read_comma(&mut self) {
        if let Some(TemplateRegion::Arm(arm)) = self.regions.last_mut() {
            *arm = arm.after_a_comma();
        }
    }

    pub fn read_bar(&mut self, trail: &LexemeTrail<'_>) {
        match self.regions.last_mut() {
            Some(TemplateRegion::Arm(MatchArm::Pattern(bars))) if trail.ends_operand() => {
                *bars = bars.after_an_alternative();
            }
            Some(TemplateRegion::Arm(MatchArm::Pattern(bars))) => *bars = PatternBars::Leading,
            _ => self.read_bar_in_brackets(),
        }
    }

    fn read_bar_in_brackets(&mut self) {
        let bars = self
            .regions
            .iter_mut()
            .rev()
            .find_map(|region| match region {
                TemplateRegion::Arm(MatchArm::Pattern(bars)) => Some(bars),
                _ => None,
            });
        if let Some(bars) = bars {
            *bars = bars.after_a_bar_in_brackets();
        }
    }

    pub fn start_condition(&mut self, start: TemplatePoint) {
        let condition = match self.regions.last() {
            Some(TemplateRegion::Arm(MatchArm::Pattern(bars))) => TemplateRegion::Guard {
                bars: *bars,
                body: UnbracedBody::new(start),
            },
            _ => TemplateRegion::BranchHead,
        };
        self.regions.push(condition);
    }

    pub fn start_value(&mut self) {
        self.move_to(MatchArm::Value(LeadingBlock::ArmStart));
    }

    fn move_to(&mut self, next: MatchArm) {
        if let Some(TemplateRegion::Arm(arm)) = self.regions.last_mut() {
            *arm = next;
        }
    }
}
