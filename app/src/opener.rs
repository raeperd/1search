// Everything 1search opens goes through here: a file, a folder, an app or a link, handed to macOS's
// `open`. A test names another program in NATIVECAST_OPEN, which runs in its place with the same
// arguments and writes them down instead of opening anything.

/// How a target is opened. Extensions name one as `onesearch.open`'s second argument: `"reveal"` or
/// `"editor"`.
#[derive(serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum How {
    /// As a double click in Finder would: with the app macOS has for it.
    Default,
    /// Selected in a Finder window.
    Reveal,
    /// In the default text editor.
    Editor,
}

/// Opens `target`, a path or a link, and returns once macOS has taken it.
pub fn open(target: &str, how: How) -> Result<(), String> {
    let program = std::env::var_os("NATIVECAST_OPEN").unwrap_or_else(|| "/usr/bin/open".into());
    let mut command = std::process::Command::new(program);
    match how {
        How::Default => &mut command,
        How::Reveal => command.arg("-R"),
        How::Editor => command.arg("-t"),
    };
    match command.arg(target).status() {
        Ok(status) if status.success() => Ok(()),
        Ok(_) => Err(format!("could not open {target}")),
        Err(error) => Err(error.to_string()),
    }
}

/// `open` for the UI thread, which does not wait: a target that does not open goes unreported.
pub fn open_without_waiting(target: String, how: How) {
    std::thread::spawn(move || open(&target, how));
}
