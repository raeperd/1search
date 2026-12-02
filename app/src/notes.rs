// What a note is: a Markdown file in `<data dir>/notes/` whose file name, without `.md`, is a
// name. The notes window, the `onesearch.notes` table and the `onesearch://note/<name>` link all
// ask here, so they list the same notes and turn the same text into the same file.

use std::path::PathBuf;

/// Every note's name, most recently edited first; notes edited at the same time are in name order.
pub fn list() -> Vec<String> {
    let mut notes: Vec<_> = std::fs::read_dir(dir())
        .into_iter()
        .flatten()
        .filter_map(|entry| {
            let entry = entry.ok()?;
            let file = entry.file_name().into_string().ok()?;
            let stem = file.strip_suffix(".md").filter(|stem| name(stem).as_deref() == Some(*stem))?;
            Some((entry.metadata().ok()?.modified().ok()?, stem.to_string()))
        })
        .collect();
    notes.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    notes.into_iter().map(|(_, name)| name).collect()
}

/// The name `text` gives a note. A name is one file in the notes folder, so a `/` becomes `-`,
/// and never a hidden one, so leading dots go. None when that leaves nothing to read.
pub fn name(text: &str) -> Option<String> {
    let name = text.replace('/', "-");
    let name = name.trim_start_matches('.');
    (!name.trim().is_empty()).then(|| name.to_string())
}

/// The file of the note called `name`.
pub fn path(name: &str) -> PathBuf {
    dir().join(format!("{name}.md"))
}

fn dir() -> PathBuf {
    crate::config::data_dir().join("notes")
}
