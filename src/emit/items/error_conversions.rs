use knave_expand::mangle::NameMangler;

use crate::core::{BindingId, ModuleId};
use crate::emit::emitted_types::EmittedTypes;
use crate::emit::fragment::Fragment;
use crate::emit::item_lifetimes::ItemLifetimes;
use crate::emit::plan::EmitPlan;
use crate::emit::types::{LifetimeScope, RustTypes, TypePosition};
use crate::types::{Type, TypedConversion, TypedProgram, VariantDefinition};

pub(super) struct ErrorConversions<'a> {
    program: &'a TypedProgram,
    plan: &'a EmitPlan<'a>,
    types: EmittedTypes<'a>,
}

impl<'a> ErrorConversions<'a> {
    pub(super) fn new(
        program: &'a TypedProgram,
        plan: &'a EmitPlan<'a>,
        types: EmittedTypes<'a>,
    ) -> Self {
        Self {
            program,
            plan,
            types,
        }
    }

    pub(super) fn items(&self, module: ModuleId) -> Vec<Vec<Fragment>> {
        (self.program.conversions.iter())
            .filter(|conversion| {
                (self.plan.item(conversion.enum_binding)).is_some_and(|info| info.module == module)
            })
            .map(|conversion| self.item(conversion, module))
            .collect()
    }

    fn item(&self, conversion: &TypedConversion, module: ModuleId) -> Vec<Fragment> {
        let implementor = Type::Named(conversion.enum_binding, Vec::new());
        let lifetime = ItemLifetimes::new(self.program).of_implementor(&implementor);
        let scope = LifetimeScope::default().with_elided(lifetime.clone());
        let types = RustTypes::new(self.program, self.plan, self.types, module);
        let shown = |ty: &Type| types.show_in(ty, TypePosition::Signature, &scope);
        let case = self.case(conversion);
        let error = shown(case.payload_types()[0]);
        let generics = lifetime.map_or_else(String::new, |lifetime| format!("<{lifetime}>"));
        vec![
            Fragment::Text(format!(
                "impl{generics} From<{error}> for {} {{",
                shown(&implementor)
            )),
            Fragment::indented(self.method(conversion.enum_binding, case, &error)),
            Fragment::Newline,
            Fragment::Text("}".to_string()),
        ]
    }

    fn method(
        &self,
        enum_binding: BindingId,
        case: &VariantDefinition,
        error: &str,
    ) -> Vec<Fragment> {
        let info = (self.plan.item(enum_binding)).expect("a used conversion names a planned enum");
        let case_name = NameMangler::variant_name(&case.name);
        vec![
            Fragment::Newline,
            Fragment::Text(format!("fn from(error: {error}) -> Self {{")),
            Fragment::indented(vec![
                Fragment::Newline,
                Fragment::Text(format!("{}::{case_name}(error)", info.name)),
            ]),
            Fragment::Newline,
            Fragment::Text("}".to_string()),
        ]
    }

    fn case(&self, conversion: &TypedConversion) -> &'a VariantDefinition {
        let definition =
            (self.types.enums().get(conversion.enum_binding)).expect("a conversion names an enum");
        &definition.variants[conversion.variant]
    }
}
