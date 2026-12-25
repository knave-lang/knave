use knave_expand::mangle::NameMangler;
use knave_expand::numbered_name::NumberedName;
use rustc_hash::FxHashSet;

use crate::core::{BindingArena, BindingId, TemplateCode};
use crate::types::TypedLambda;

pub struct EmittedNames<'p> {
    bindings: &'p BindingArena,
    named_by_a_template: FxHashSet<BindingId>,
}

impl<'p> EmittedNames<'p> {
    pub fn new(bindings: &'p BindingArena) -> Self {
        Self {
            bindings,
            named_by_a_template: FxHashSet::default(),
        }
    }

    pub fn record_template_closure(&mut self, closure: &TypedLambda) {
        let parameters = closure.params.iter().map(|parameter| parameter.binding);
        self.named_by_a_template.extend(parameters);
    }

    pub fn may_be_rebound_by(&self, code: &TemplateCode, local: BindingId) -> bool {
        if self.named_by_a_template.contains(&local) {
            return code.binds_a_name();
        }
        let name = NameMangler::local(self.bindings.get(local).name());
        code.names(|word| NumberedName::may_replace(&name, word))
    }
}
