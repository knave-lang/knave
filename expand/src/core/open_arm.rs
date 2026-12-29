use super::lexeme_trail::LexemeTrail;
use super::match_arm::MatchArm;
use super::pattern_bars::PatternBars;
use super::template_region::TemplateRegion;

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
            .find(|region| !matches!(region, TemplateRegion::Bracket { .. }))
            .is_some_and(|region| matches!(region, TemplateRegion::Arm(MatchArm::Pattern(_))))
    }

    pub fn start_pattern(&mut self) {
        self.move_to(MatchArm::START);
    }

    pub fn read_bar(&mut self, trail: &LexemeTrail<'_>) {
        if trail.ends_operand() {
            self.add_alternative();
        } else {
            self.move_to(MatchArm::Pattern(PatternBars {
                starts_the_pattern: true,
                separates_alternatives: false,
            }));
        }
    }

    fn add_alternative(&mut self) {
        let bars = self
            .regions
            .iter_mut()
            .rev()
            .find_map(|region| match region {
                TemplateRegion::Arm(MatchArm::Pattern(bars)) => Some(bars),
                _ => None,
            });
        if let Some(bars) = bars {
            bars.separates_alternatives = true;
        }
    }

    pub fn start_condition(&mut self) {
        let condition = match self.regions.last() {
            Some(TemplateRegion::Arm(MatchArm::Pattern(bars))) => TemplateRegion::Guard(*bars),
            _ => TemplateRegion::BranchHead,
        };
        self.regions.push(condition);
    }

    pub fn start_value(&mut self) {
        self.regions
            .pop_if(|region| matches!(region, TemplateRegion::Guard(_)));
        self.move_to(MatchArm::ValueStart);
    }

    fn move_to(&mut self, next: MatchArm) {
        if let Some(TemplateRegion::Arm(arm)) = self.regions.last_mut() {
            *arm = next;
        }
    }
}
