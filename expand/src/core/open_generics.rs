use super::lexeme::Lexeme;
use super::lexeme_trail::LexemeTrail;
use super::open_regions::OpenRegions;
use super::template_region::TemplateRegion;

pub(super) struct OpenGenerics<'r, 't> {
    regions: &'r mut OpenRegions,
    trail: &'r LexemeTrail<'t>,
}

impl<'r, 't> OpenGenerics<'r, 't> {
    const CLOSER: char = '>';
    const RESULT_ARROW_START: Lexeme<'static> = Lexeme::Symbol('-');

    pub fn new(regions: &'r mut OpenRegions, trail: &'r LexemeTrail<'t>) -> Self {
        Self { regions, trail }
    }

    pub fn open(&mut self) {
        self.regions
            .pop_if(|region| region == TemplateRegion::ForPattern);
        if self.trail.expects_generics() || self.are_open() || self.are_in_the_head_of_an_item() {
            self.regions.push(TemplateRegion::Bracket {
                closer: Self::CLOSER,
            });
        }
    }

    fn are_in_the_head_of_an_item(&mut self) -> bool {
        self.regions
            .statement()
            .is_some_and(|statement| statement.is_an_item())
    }

    fn are_open(&self) -> bool {
        self.regions
            .innermost_first()
            .next()
            .is_some_and(|region| region.closes_with(Self::CLOSER))
    }

    pub fn are_ended_by(&self, lexeme: Lexeme<'_>) -> bool {
        lexeme == Lexeme::Symbol(Self::CLOSER)
            && self.are_open()
            && !self.trail.follows(Self::RESULT_ARROW_START)
    }
}
