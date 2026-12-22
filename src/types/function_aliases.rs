use rustc_hash::FxHashMap;

use super::graph::Definition;
use crate::core::{BindingId, ExprKind, Lambda, Leaf};

pub(super) struct FunctionAliases<'d> {
    definitions: &'d [Definition<'d>],
    targets: FxHashMap<BindingId, BindingId>,
}

pub(super) struct AliasedFunction<'d> {
    pub(super) alias: BindingId,
    pub(super) function: BindingId,
    pub(super) lambda: &'d Lambda,
}

impl<'d> FunctionAliases<'d> {
    pub(super) fn among(definitions: &'d [Definition<'d>]) -> Self {
        let targets = (definitions.iter())
            .filter_map(|definition| Some((definition.binding, Self::target(definition)?)))
            .collect();
        Self {
            definitions,
            targets,
        }
    }

    pub(super) fn aliased(&self) -> impl Iterator<Item = AliasedFunction<'d>> {
        self.targets.keys().filter_map(|alias| {
            let function = self.end_of_chain(*alias)?;
            Some(AliasedFunction {
                alias: *alias,
                function,
                lambda: self.lambda(function)?,
            })
        })
    }

    fn target(definition: &Definition) -> Option<BindingId> {
        match definition.value.kind() {
            ExprKind::Leaf(Leaf::Var(target)) => Some(*target),
            _ => None,
        }
    }

    fn end_of_chain(&self, alias: BindingId) -> Option<BindingId> {
        let longest_chain = self.targets.len() + 1;
        std::iter::successors(Some(alias), |link| self.targets.get(link).copied())
            .take(longest_chain)
            .find(|link| !self.targets.contains_key(link))
    }

    fn lambda(&self, function: BindingId) -> Option<&'d Lambda> {
        let definition =
            (self.definitions.iter()).find(|definition| definition.binding == function)?;
        match definition.value.kind() {
            ExprKind::Fn(lambda) => Some(lambda),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::FunctionAliases;
    use crate::types::TypedSource;
    use crate::types::graph::DefinitionGraph;

    struct AliasFixture {
        source: TypedSource,
    }

    impl AliasFixture {
        fn new(text: &str) -> Self {
            Self {
                source: TypedSource::expand(text),
            }
        }

        fn function_of(&self, alias: &str) -> Option<String> {
            let program = self.source.program();
            let graph = DefinitionGraph::of(program);
            let name = |binding| program.bindings.get(binding).name().to_string();
            FunctionAliases::among(graph.definitions())
                .aliased()
                .find(|aliased| name(aliased.alias) == alias)
                .map(|aliased| name(aliased.function))
        }
    }

    #[test]
    fn a_name_of_a_function_is_an_alias_of_it() {
        let fixture = AliasFixture::new("(defn twice (x) (* 2 x))\n(def pick twice)\n");
        assert_eq!(fixture.function_of("pick").as_deref(), Some("twice"));
    }

    #[test]
    fn an_alias_of_an_alias_reaches_the_function() {
        let fixture =
            AliasFixture::new("(def last pick)\n(def pick twice)\n(defn twice (x) (* 2 x))\n");
        assert_eq!(fixture.function_of("last").as_deref(), Some("twice"));
    }

    #[test]
    fn a_name_of_a_value_is_no_function_alias() {
        let fixture = AliasFixture::new("(def limit 3)\n(def also limit)\n");
        assert_eq!(fixture.function_of("also"), None);
    }

    #[test]
    fn aliases_of_each_other_name_no_function() {
        let fixture = AliasFixture::new("(def ping pong)\n(def pong ping)\n");
        assert_eq!(fixture.function_of("ping"), None);
    }
}
