use crate::interpret::{ListConversion, PassedLimit, StepBudget, Value};
use crate::reader::Form;
use crate::scope::Scope;

#[derive(Clone)]
pub struct FormBudget {
    remaining: usize,
    steps: StepBudget,
}

impl FormBudget {
    pub const EXPANSION_LIMIT: usize = ListConversion::FORM_LIMIT;
    const NO_ENCLOSING_LISTS: usize = 0;

    pub fn full() -> Self {
        Self {
            remaining: Self::EXPANSION_LIMIT,
            steps: StepBudget::full(),
        }
    }

    pub fn steps(&self) -> StepBudget {
        self.steps.clone()
    }

    pub fn is_exhausted(&self) -> bool {
        self.remaining == 0
    }

    pub fn form_or_charge_walk(&self, value: &Value) -> Result<Form, PassedLimit> {
        let mut allowance = self.remaining;
        let admitted = value.to_form_within(&mut allowance, Self::NO_ENCLOSING_LISTS);
        if admitted.is_err() {
            self.charge_walk(self.remaining, allowance);
        }
        admitted
    }

    pub fn flip_scope_or_charge_walk(
        &mut self,
        form: &mut Form,
        scope: Scope,
        counted_forms: usize,
    ) -> bool {
        let walk_limit = self.remaining.saturating_add(counted_forms);
        let mut allowance = walk_limit;
        let flipped = form.flip_scope_within(scope, &mut allowance);
        if flipped {
            self.remaining = allowance.min(self.remaining);
        } else {
            self.charge_walk(walk_limit, allowance);
        }
        flipped
    }

    fn charge_walk(&self, walk_limit: usize, allowance_left: usize) {
        let walked_forms = walk_limit - allowance_left;
        self.steps.spend_work_up_to_limit(walked_forms as u64);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::interpret::CodeList;
    use crate::reader::{FormKind, Symbol};
    use crate::scope::{ScopeKind, Scopes};
    use crate::source::{SourceId, Span};

    struct BudgetFixture {
        budget: FormBudget,
        scopes: Scopes,
    }

    impl BudgetFixture {
        const NOTHING_COUNTED: usize = 0;

        fn new() -> Self {
            Self {
                budget: FormBudget::full(),
                scopes: Scopes::default(),
            }
        }

        fn admits_list_of(&mut self, forms: usize) -> bool {
            let mut list = Self::list_of(forms);
            let scope = self.scopes.fresh(ScopeKind::Introduction);
            self.budget
                .flip_scope_or_charge_walk(&mut list, scope, Self::NOTHING_COUNTED)
        }

        fn admits_list_counting(&mut self, forms: usize, counted_forms: usize) -> bool {
            let mut list = Self::list_of(forms);
            let scope = self.scopes.fresh(ScopeKind::Introduction);
            self.budget
                .flip_scope_or_charge_walk(&mut list, scope, counted_forms)
        }

        fn admits_value(&self, value: &Value) -> bool {
            self.budget.form_or_charge_walk(value).is_ok()
        }

        fn limit_steps_to(&self, steps: usize) {
            self.budget.steps().set_limit(steps as u64);
        }

        fn has_steps_left(&self, steps: usize) -> bool {
            let budget = self.budget.steps();
            budget.spend_work(steps as u64).is_ok() && budget.spend_work(1).is_err()
        }

        fn list_nested(depth: usize) -> Value {
            (1..depth).fold(Self::code_list(Vec::new()), |inner, _| {
                Self::code_list(vec![inner])
            })
        }

        fn list_of(forms: usize) -> Form {
            let items = vec![Self::leaf(); forms - 1];
            Form::new(FormKind::List(items), Self::span())
        }

        fn code_list(items: Vec<Value>) -> Value {
            Value::List(CodeList::new(items, Self::span()).expect("within the limit"))
        }

        fn leaf() -> Form {
            Form::new(FormKind::Symbol(Symbol::new("leaf")), Self::span())
        }

        fn span() -> Span {
            Span::new(SourceId::new(0), 0..0)
        }
    }

    #[test]
    fn admits_an_expansion_of_exactly_the_limit() {
        let mut fixture = BudgetFixture::new();
        assert!(fixture.admits_list_of(FormBudget::EXPANSION_LIMIT));
    }

    #[test]
    fn rejects_an_expansion_one_form_past_the_limit() {
        let mut fixture = BudgetFixture::new();
        assert!(!fixture.admits_list_of(FormBudget::EXPANSION_LIMIT + 1));
    }

    #[test]
    fn admits_counted_forms_beyond_the_limit() {
        let mut fixture = BudgetFixture::new();
        assert!(fixture.admits_list_counting(FormBudget::EXPANSION_LIMIT + 1, 1));
        assert!(!fixture.admits_list_of(1));
    }

    #[test]
    fn gains_no_budget_from_counted_forms_it_did_not_return() {
        let mut fixture = BudgetFixture::new();
        assert!(fixture.admits_list_counting(1, FormBudget::EXPANSION_LIMIT));
        assert!(fixture.admits_list_of(FormBudget::EXPANSION_LIMIT));
        assert!(!fixture.admits_list_of(1));
    }

    #[test]
    fn spends_nothing_on_a_failed_expansion() {
        let mut fixture = BudgetFixture::new();
        assert!(!fixture.admits_list_counting(FormBudget::EXPANSION_LIMIT + 2, 1));
        assert!(fixture.admits_list_of(FormBudget::EXPANSION_LIMIT));
    }

    #[test]
    fn spends_a_step_on_each_form_a_failed_flip_walked() {
        let mut fixture = BudgetFixture::new();
        fixture.limit_steps_to(FormBudget::EXPANSION_LIMIT + 1);
        assert!(!fixture.admits_list_of(FormBudget::EXPANSION_LIMIT + 1));
        assert!(fixture.has_steps_left(1));
    }

    #[test]
    fn spends_no_step_on_an_admitted_flip() {
        let mut fixture = BudgetFixture::new();
        fixture.limit_steps_to(1);
        assert!(fixture.admits_list_of(FormBudget::EXPANSION_LIMIT));
        assert!(fixture.has_steps_left(1));
    }

    #[test]
    fn spends_a_step_on_each_form_a_failed_conversion_walked() {
        let leaves = vec![Value::Form(BudgetFixture::leaf()); FormBudget::EXPANSION_LIMIT];
        let list = BudgetFixture::code_list(leaves);
        let fixture = BudgetFixture::new();
        fixture.limit_steps_to(FormBudget::EXPANSION_LIMIT + 1);
        assert!(!fixture.admits_value(&list));
        assert!(fixture.has_steps_left(1));
    }

    #[test]
    fn spends_a_step_on_each_list_a_conversion_walked_past_the_nesting_limit() {
        let list = BudgetFixture::list_nested(Form::NESTING_LIMIT + 1);
        let fixture = BudgetFixture::new();
        fixture.limit_steps_to(Form::NESTING_LIMIT + 1);
        assert!(!fixture.admits_value(&list));
        assert!(fixture.has_steps_left(1));
    }

    #[test]
    fn spends_no_step_on_an_admitted_conversion() {
        let leaves = vec![Value::Form(BudgetFixture::leaf()); FormBudget::EXPANSION_LIMIT - 1];
        let list = BudgetFixture::code_list(leaves);
        let fixture = BudgetFixture::new();
        fixture.limit_steps_to(1);
        assert!(fixture.admits_value(&list));
        assert!(fixture.has_steps_left(1));
    }

    #[test]
    fn counts_the_forms_of_every_expansion_against_one_limit() {
        let mut fixture = BudgetFixture::new();
        let half = FormBudget::EXPANSION_LIMIT / 2;
        assert!(fixture.admits_list_of(half));
        assert!(fixture.admits_list_of(half));
        assert!(!fixture.admits_list_of(1));
    }

    #[test]
    fn admits_a_converted_list_of_exactly_the_limit() {
        let leaves = vec![Value::Form(BudgetFixture::leaf()); FormBudget::EXPANSION_LIMIT - 1];
        let list = BudgetFixture::code_list(leaves);
        assert!(BudgetFixture::new().admits_value(&list));
    }

    #[test]
    fn rejects_a_converted_list_whose_leaves_pass_the_limit() {
        let leaves = vec![Value::Form(BudgetFixture::leaf()); FormBudget::EXPANSION_LIMIT];
        let list = BudgetFixture::code_list(leaves);
        assert!(!BudgetFixture::new().admits_value(&list));
    }

    #[test]
    fn rejects_a_converted_list_whose_inner_lists_pass_the_limit() {
        let empty_lists = vec![BudgetFixture::code_list(Vec::new()); FormBudget::EXPANSION_LIMIT];
        let list = BudgetFixture::code_list(empty_lists);
        assert!(!BudgetFixture::new().admits_value(&list));
    }

    #[test]
    fn a_cloned_budget_spends_from_the_same_steps() {
        let budget = FormBudget::full();
        budget.steps().set_limit(1);
        let restored = budget.clone();
        assert!(restored.steps().spend_work(1).is_ok());
        assert!(budget.steps().spend_work(1).is_err());
    }

    #[test]
    fn a_full_budget_is_not_exhausted() {
        assert!(!FormBudget::full().is_exhausted());
    }

    #[test]
    fn spending_every_form_exhausts_the_budget() {
        let mut fixture = BudgetFixture::new();
        assert!(fixture.admits_list_of(FormBudget::EXPANSION_LIMIT));
        assert!(fixture.budget.is_exhausted());
    }
}
