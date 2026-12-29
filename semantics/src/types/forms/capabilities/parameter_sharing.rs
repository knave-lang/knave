use crate::types::passing::SharedVariables;
use crate::types::ty::Type;

pub(in crate::types) trait ParameterSharing {
    fn shared_variables(&self, parameters: &[Type]) -> SharedVariables;
}
