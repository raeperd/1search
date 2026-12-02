// Snippet files: what the `.txt` and `.md` files in the data folder's `snippets` folder mean.
// The snippets extension reads them as `onesearch.snippets()` and the expander calls `read`.

use std::collections::HashMap;

use mlua::{Lua, Table};

use crate::config;

pub struct Snippet {
    /// The front matter's `name:`, or the file name without its extension.
    pub name: String,
    /// The front matter's `keyword:`, which typing expands.
    pub keyword: Option<String>,
    /// The text after the front matter, with each `{snippet:<name>}` replaced by that snippet's body.
    pub body: String,
}

/// Every snippet, sorted by name without regard to case. The folder is read on each call.
pub fn read() -> Vec<Snippet> {
    let Ok(entries) = std::fs::read_dir(config::data_dir().join("snippets")) else { return Vec::new() };
    let mut paths: Vec<_> = entries.filter_map(|entry| Some(entry.ok()?.path())).collect();
    paths.sort();
    let mut snippets: Vec<Snippet> = paths
        .iter()
        .filter_map(|path| {
            path.extension().filter(|ext| *ext == "txt" || *ext == "md")?;
            let text = std::fs::read_to_string(path).ok()?;
            let (front, body) = front_matter(&text);
            let field = |key: &str| {
                let value = front.lines().rev().find_map(|line| line.strip_prefix(key)?.strip_prefix(':'))?.trim();
                let value = value.strip_prefix('"').and_then(|v| v.strip_suffix('"')).unwrap_or(value);
                (!value.is_empty()).then(|| value.to_string())
            };
            Some(Snippet {
                name: field("name").unwrap_or_else(|| path.file_stem().unwrap().to_string_lossy().into_owned()),
                keyword: field("keyword"),
                body: body.to_string(),
            })
        })
        .collect();
    // An included body goes in as its file has it, so inclusion is one level deep.
    let written: HashMap<String, String> =
        snippets.iter().map(|snippet| (snippet.name.to_lowercase(), snippet.body.clone())).collect();
    for snippet in &mut snippets {
        snippet.body = include(&snippet.body, &written);
    }
    snippets.sort_by_key(|snippet| snippet.name.to_lowercase());
    snippets
}

/// `onesearch.snippets()`: what `read` returns, as a list of `{ name, keyword, body }`.
pub fn install(lua: &Lua, api: &Table) -> mlua::Result<()> {
    api.set(
        "snippets",
        lua.create_function(|lua, ()| {
            read()
                .into_iter()
                .map(|snippet| {
                    let table = lua.create_table()?;
                    table.set("name", snippet.name)?;
                    table.set("keyword", snippet.keyword)?;
                    table.set("body", snippet.body)?;
                    Ok(table)
                })
                .collect::<mlua::Result<Vec<_>>>()
        })?,
    )
}

/// The lines between a leading `---` line and the next one, and the text after them. A file
/// without that block is all body.
fn front_matter(text: &str) -> (&str, &str) {
    let block = || {
        let rest = text.strip_prefix("---")?.trim_start_matches('\r').strip_prefix('\n')?;
        let (front, body) = rest.split_once("\n---")?;
        let body = body.trim_start_matches('\r');
        Some((front, body.strip_prefix('\n').unwrap_or(body)))
    };
    block().unwrap_or(("", text))
}

/// `body` with each `{snippet:<name>}` replaced by the body in `written` under that name in
/// lower case. One that names no snippet stays as written.
fn include(body: &str, written: &HashMap<String, String>) -> String {
    let mut out = String::new();
    let mut rest = body;
    while let Some(start) = rest.find("{snippet:") {
        let token = &rest[start..];
        let Some(end) = token.find('}') else { break };
        out.push_str(&rest[..start]);
        let name = &token["{snippet:".len()..end];
        out.push_str(written.get(&name.to_lowercase()).map_or(&token[..=end], String::as_str));
        rest = &token[end + 1..];
    }
    out + rest
}
