pub struct StandardMacros;

impl StandardMacros {
    const NAMES: &'static str = "\
        __internal_declare_basic_blocks __internal_extract_let __internal_remove_let \
        addr_of addr_of_mut asm assert assert_eq assert_matches assert_ne cfg cfg_select \
        column compile_error concat concat_bytes const_error const_format_args dbg \
        debug_assert debug_assert_eq debug_assert_matches debug_assert_ne deref env \
        eprint eprintln file format format_args global_asm include_bytes include_str \
        is_aarch64_feature_detected is_arm_feature_detected \
        is_loongarch_feature_detected is_mips64_feature_detected \
        is_mips_feature_detected is_powerpc64_feature_detected \
        is_powerpc_feature_detected is_riscv_feature_detected is_s390x_feature_detected \
        is_x86_feature_detected iter join line log_syntax matches mir module_path \
        naked_asm offset_of option_env panic panic_2015 panic_2021 pattern_type pin \
        place print println ready simd_swizzle stringify thread_local thread_local_inner \
        thread_local_process_attrs todo trace_macros try type_ascribe unimplemented \
        unreachable unwrap_binder vec wrap_binder write writeln";
    const THAT_BRING_IN_CODE_FROM_OUTSIDE: [&'static str; 1] = ["include"];

    pub fn holding_all_their_code() -> impl Iterator<Item = &'static str> {
        Self::NAMES.split_ascii_whitespace()
    }

    pub fn bringing_in_code_from_outside() -> impl Iterator<Item = &'static str> {
        Self::THAT_BRING_IN_CODE_FROM_OUTSIDE.into_iter()
    }
}
