fn main() -> std::io::Result<()> {
    // The pages are built with "npm run build:program". Without them the program still compiles.
    let pages = "../../apps/web/dist-program";
    std::fs::create_dir_all(pages)?;
    println!("cargo::rerun-if-changed={pages}");
    #[cfg(windows)]
    winresource::WindowsResource::new()
        .set_icon("icons/file-memory.ico")
        .set("FileDescription", "File Memory")
        .set("ProductName", "File Memory")
        .compile()?;
    Ok(())
}
