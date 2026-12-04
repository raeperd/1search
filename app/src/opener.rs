// What the settings window opens goes through here: a file or a link, handed to macOS's `open`.
// Extensions open through `onesearch.open` in src/api.lua. A test names another program in
// NATIVECAST_OPEN, which runs in place of `open` and writes its arguments down.

/// Opens `target`, a path or a link, as a double click in Finder would, or with `editor` in the
/// default text editor. It does not wait: a target that does not open goes unreported.
pub fn open(target: String, editor: bool) {
    let program = std::env::var_os("NATIVECAST_OPEN").unwrap_or_else(|| "/usr/bin/open".into());
    std::thread::spawn(move || std::process::Command::new(program).args(editor.then_some("-t")).arg(target).status());
}
