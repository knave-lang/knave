pub struct RustMethodWords;

impl RustMethodWords {
    const FIRST_WORDS: &'static str = "\
        abs add advance algebraic align allocate and array as assert assume async atime \
        back before binary bit bitand bitor bitxor borrow borrowing break build by byte \
        call carrying carryless cast ceil chaining char checked chunk chunks clamp clear \
        clone cmp code collect compare const contains continue copy core count create \
        ctime current cursor custom data debug dedup deposit deref disjoint div downcast \
        drain drop duration element encode end ends ensure entry env eq error escape \
        estimated exit exp expect expose extend extract fetch field file fill filled \
        filter find finish first flat flatten floor for format front full funnel get \
        grow has hash highest index init insert inspect integer intersperse into is \
        isolate iter iterator join keep key last leading leave len lines ln local lock \
        lower lowest make makes map match max min move mtime mul multicast next no \
        normalize notify nth nul offset ok only open or overflowing pad partial \
        partition peek peer poll pop pre prepend process provide ptr push range raw \
        rchunks read recv rem remove replace reserve resize retain reverse rmatch rotate \
        round rsplit rsplitn same saturating scope seek select send set shift shl show \
        shr shrink sign sin size skip slice sort spare spawn splice split splitn st \
        stack start starts step stopped stream strict strip strong sub subsec subslice \
        substr swap symlink symmetric sync take then timed to total trailing trait trim \
        truncate try type unbounded unchecked undo unpaired unsigned unwrap upper utf8 \
        valid value values wait wake weak widening will with would wrapping write zip";
    const WORD_SEPARATOR: char = '_';

    pub fn begin(rust_name: &str) -> bool {
        let first_word = rust_name.split(Self::WORD_SEPARATOR).next();
        (Self::FIRST_WORDS.split_ascii_whitespace()).any(|word| Some(word) == first_word)
    }
}

#[cfg(test)]
mod tests {
    use super::RustMethodWords;

    #[test]
    fn only_the_first_word_of_a_name_decides() {
        assert!(RustMethodWords::begin("push_label"));
        assert!(!RustMethodWords::begin("label_push"));
    }
}
