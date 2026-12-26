use super::callee::Callee;
use super::evaluated_paths::EvaluatedPaths;
use super::lexeme::Lexeme;
use super::lexeme_context::LexemeContext;
use super::region::Region;
use super::region_ending::RegionEnding;
use super::region_form::RegionForm;
use super::region_stack::RegionStack;
use super::standard_macro::StandardMacro;

pub(super) struct RegionOpening<'s, 'l, 't> {
    stack: &'s mut RegionStack<'t>,
    context: LexemeContext<'l, 't>,
}

impl<'s, 'l, 't> RegionOpening<'s, 'l, 't> {
    const BLOCK_OPENER: char = '{';
    const BLOCK_CLOSER: char = '}';
    const ARROW: [Lexeme<'static>; 2] = [Lexeme::Symbol('='), Lexeme::Symbol('>')];

    pub fn new(stack: &'s mut RegionStack<'t>, context: LexemeContext<'l, 't>) -> Self {
        Self { stack, context }
    }

    pub fn open(&mut self, opener: char, closer: char) {
        match Callee::before_an_opener(self.context.before()) {
            Callee::Macro(standard) => self.open_macro(standard, closer),
            _ if opener == Self::BLOCK_OPENER => self.open_block(),
            Callee::FunctionThatLeaves => {
                self.leave();
                self.start(RegionForm::Group, closer);
            }
            Callee::Other => self.start(RegionForm::Group, closer),
        }
    }

    fn open_macro(&mut self, standard: Option<StandardMacro>, closer: char) {
        if standard.is_some_and(StandardMacro::leaves) {
            self.leave();
        }
        let arguments_left = standard.map_or(0, StandardMacro::evaluated_arguments);
        self.start(RegionForm::Macro { arguments_left }, closer);
    }

    fn leave(&mut self) {
        *self.stack.paths() = EvaluatedPaths::NoneArrive;
    }

    fn start(&mut self, form: RegionForm, closer: char) {
        self.stack.start(Region {
            closer: Some(closer),
            label: self.context.own_label(),
            ..Region::of(form)
        });
    }

    fn open_block(&mut self) {
        if !self.context.is_at_an_operand() && self.is_after_a_head() {
            RegionEnding::new(self.stack).end_expressions();
            self.open_the_body_of_the_head();
        } else {
            let form = self.block_form();
            self.start(form, Self::BLOCK_CLOSER);
        }
    }

    fn is_after_a_head(&self) -> bool {
        let is_head = |region: &Region<'_>| matches!(region.form, RegionForm::Head(_));
        let head = self.stack.innermost(is_head);
        head.is_some()
            && head == (self.stack).innermost(|region| region.form != RegionForm::RightSide)
    }

    fn open_the_body_of_the_head(&mut self) {
        if let Some((region, paths)) = self.stack.last()
            && let RegionForm::Head(head) = region.form
        {
            region.form = head.body();
            region.closer = Some(Self::BLOCK_CLOSER);
            region.paths.enter(paths);
        }
    }

    fn block_form(&mut self) -> RegionForm {
        let last = self.stack.last().map(|(region, _)| region.form);
        match last {
            Some(RegionForm::ClosureHead) => {
                self.stack.end_last();
                RegionForm::Closure
            }
            Some(RegionForm::Arm) if self.context.before().ends_with(&Self::ARROW) => {
                RegionForm::ArmBlock
            }
            _ => RegionForm::Group,
        }
    }
}
