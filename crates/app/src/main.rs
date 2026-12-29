#![windows_subsystem = "windows"]

#[cfg(windows)]
fn main() {
    use file_memory::{system::Signal, window};
    use std::path::PathBuf;

    // A backup that stops without a word is worse than none.
    std::panic::set_hook(Box::new(|mistake| {
        window::complain(&format!(
            "File Memory has stopped because of a mistake in the program. The copies that it made \
             are safe. Please start it again.\n\n{mistake}"
        ));
    }));

    let mut args = std::env::args_os().skip(1);
    let (mut home, mut hidden) = (None, false);
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--hidden") => hidden = true,
            Some("--home") => home = args.next().map(PathBuf::from),
            _ => {}
        }
    }
    let own =
        || std::env::var_os("LOCALAPPDATA").map(|path| PathBuf::from(path).join("File Memory"));
    let Some(home) = home.or_else(own) else {
        return window::complain("Windows does not say where programs keep their settings.");
    };
    let first = std::fs::create_dir_all(&home).and_then(|()| Signal::first(&home));
    match first {
        Ok(Some(signal)) => window::run(home, hidden, signal),
        Ok(None) => {}
        Err(error) => window::complain(&format!("File Memory cannot start: {error}")),
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("File Memory is a program for Windows.");
}
