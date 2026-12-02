// Launch at login: a LaunchAgent that starts this app's own executable when the user logs in.
// It is written or removed only; nothing loads it now, so it takes effect at the next login.

use std::path::PathBuf;

const LABEL: &str = "dev.1search.app";

/// Writes the LaunchAgent when `on`, and removes it otherwise.
pub fn set(on: bool) {
    let dir = std::env::var_os("NATIVECAST_LAUNCH_AGENTS_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").expect("HOME")).join("Library/LaunchAgents"));
    let file = dir.join(format!("{LABEL}.plist"));
    if !on {
        _ = std::fs::remove_file(file);
        return;
    }
    let executable = std::env::current_exe().expect("own executable");
    let executable = executable.display().to_string().replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let plist = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key><string>{LABEL}</string>
  <key>ProgramArguments</key><array><string>{executable}</string></array>
  <key>RunAtLoad</key><true/>
</dict>
</plist>
"#
    );
    _ = std::fs::create_dir_all(&dir);
    _ = std::fs::write(file, plist);
}
