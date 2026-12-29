use super::open_regions::OpenRegions;
use super::pattern_bars::PatternBars;
use super::template_point::TemplatePoint;
use super::template_region::TemplateRegion;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct PlaceholderBody {
    pub start: TemplatePoint,
    pub unbraced_end: Option<TemplatePoint>,
    pub assigns_again: bool,
    pub is_deferred: bool,
}

impl PlaceholderBody {
    pub fn inside(regions: &OpenRegions) -> Self {
        Self {
            start: regions
                .innermost_first()
                .find_map(TemplateRegion::body_start)
                .unwrap_or_default(),
            unbraced_end: None,
            assigns_again: regions
                .innermost_first()
                .take_while(|region| region.body_start().is_none())
                .any(Self::reruns_in_one_pass),
            is_deferred: regions.innermost_first().any(Self::defers),
        }
    }

    fn reruns_in_one_pass(region: TemplateRegion) -> bool {
        matches!(
            region,
            TemplateRegion::WhileLetValue
                | TemplateRegion::Guard(PatternBars {
                    separates_alternatives: true,
                    ..
                })
        )
    }

    fn defers(region: TemplateRegion) -> bool {
        matches!(
            region,
            TemplateRegion::DeferredBlock { .. }
                | TemplateRegion::ClosureExpression { .. }
                | TemplateRegion::WhileCondition { .. }
                | TemplateRegion::WhileLetValue
                | TemplateRegion::Guard(PatternBars {
                    starts_the_pattern: true,
                    separates_alternatives: true,
                })
        )
    }
}
