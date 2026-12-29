use super::body_shape::BodyShape;
use super::open_regions::OpenRegions;
use super::pattern_bars::PatternBars;
use super::template_point::TemplatePoint;
use super::template_region::TemplateRegion;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct PlaceholderBody {
    pub start: TemplatePoint,
    pub shape: BodyShape,
    pub is_deferred: bool,
}

impl PlaceholderBody {
    pub fn inside(regions: &OpenRegions) -> Self {
        let start = regions
            .innermost_first()
            .find_map(TemplateRegion::body_start)
            .unwrap_or_default();
        Self {
            start,
            shape: BodyShape::Block { start },
            is_deferred: regions.innermost_first().any(Self::defers),
        }
    }

    fn defers(region: TemplateRegion) -> bool {
        const BARS_THAT_DEFER: PatternBars = PatternBars {
            starts_the_pattern: true,
            separates_alternatives: true,
        };
        matches!(
            region,
            TemplateRegion::DeferredBlock { .. }
                | TemplateRegion::ClosureBlock { .. }
                | TemplateRegion::ClosureExpression(_)
                | TemplateRegion::WhileCondition(_)
                | TemplateRegion::WhileLetValue { .. }
                | TemplateRegion::Guard {
                    bars: BARS_THAT_DEFER,
                    ..
                }
                | TemplateRegion::LetGuard {
                    bars: BARS_THAT_DEFER,
                    ..
                }
        )
    }
}
