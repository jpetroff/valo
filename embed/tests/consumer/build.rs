fn main() {
    println!("cargo:rerun-if-changed=scripts/pricing.vl");
    let text = std::fs::read_to_string("scripts/pricing.vl").expect("the script");
    let sm = valo_compiler::span::SourceMap::new("scripts/pricing.vl", text);
    let program = valo_compiler::compile_source(&sm, Default::default()).expect("it compiles");
    let out =
        std::path::Path::new(&std::env::var_os("OUT_DIR").expect("OUT_DIR")).join("pricing.vlc");
    std::fs::write(out, valo_vm::portable::program_bytes(&program)).expect("written");
}
