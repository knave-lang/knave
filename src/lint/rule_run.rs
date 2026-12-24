use super::rule_call::RuleCall;
use crate::reader::Form;

pub struct RuleRun {
    pub rules: Vec<Form>,
    pub call: RuleCall,
}
