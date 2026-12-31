use super::definition_reach::DefinitionReach;
use super::test_only_exports::TestOnlyExports;

pub struct ModuleFindings<'p> {
    pub reach: DefinitionReach,
    pub test_only: Option<&'p TestOnlyExports<'p>>,
}
