use super::drop_ranges::DropRanges;
use super::dropped_loans::DroppedLoans;
use super::value_drops::ValueDrops;
use super::value_events::ValueEvents;
use crate::ownership::loans::point_graph::PointGraph;
use crate::ownership::loans::value_regions::ValueRegions;

pub struct RecordedDrops {
    events: ValueEvents,
    regions: Option<ValueRegions>,
}

impl RecordedDrops {
    pub fn events(&self) -> &ValueEvents {
        &self.events
    }

    pub fn loans<'e>(
        &'e self,
        graph: &PointGraph,
        without_replacements: &ValueRegions,
    ) -> DroppedLoans<'e> {
        let ranges = DropRanges::of(graph, &self.events);
        DroppedLoans::of(
            ranges,
            self.regions.as_ref().unwrap_or(without_replacements),
        )
    }
}

impl From<ValueDrops> for RecordedDrops {
    fn from(drops: ValueDrops) -> Self {
        Self {
            regions: drops.replaced.regions_at_drops(),
            events: drops.events,
        }
    }
}
