fn main() -> Result<(), Box<dyn std::error::Error>> {
    valo_compiler::embed::Builder::new()
        .module_file("app", "api/app.vla")
        .compile_to_out_dir("scripts/pricing.vl", "pricing.vlc")?;
    Ok(())
}
