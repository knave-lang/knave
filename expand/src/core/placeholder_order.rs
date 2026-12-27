use super::template::ParsedTemplate;

pub struct PlaceholderOrder {
    positions: Vec<usize>,
}

impl PlaceholderOrder {
    pub fn of(template: &ParsedTemplate) -> Self {
        Self {
            positions: template.placeholders().collect(),
        }
    }

    pub fn binds_arguments(&self, places: &[bool]) -> bool {
        self.repeats_or_reorders_arguments() && !places.contains(&true)
    }

    pub fn repeats_or_reorders_arguments(&self) -> bool {
        (self.positions.windows(2)).any(|pair| pair[0] >= pair[1])
    }
}
