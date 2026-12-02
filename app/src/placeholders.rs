// Placeholders: what `{argument}`, `{clipboard}`, `{date}` and the other tokens in a snippet
// body or a quicklink mean. Extensions call this as `onesearch.placeholders`; the expander
// calls `fill`.
//
// A token is `{kind key="value" ... | raw}`. One this file cannot read stays as written.
//
// | Token                      | Gives                                                         |
// | -------------------------- | ------------------------------------------------------------- |
// | `{argument}`, `{query}`    | A value from the caller; every one without a name is the same |
// | `{argument name="who"}`    | The same, as an argument of its own with a name to show       |
// | `{argument default="all"}` | `all` when the caller gave no value                           |
// | `{clipboard}`              | The clipboard's text                                          |
// | `{date}`, `{time}`         | Now, as `2026-12-02` and `14:05`                              |
// | `{date format="dd MMMM"}`  | Now in a pattern of `yyyy`, `MM`, `MMMM`, `dd`, `EEEE`, `HH`  |
// |                            | and `mm`, or in a `strftime` format when it has a `%`         |
// | `{cursor}`                 | Nothing                                                       |

use std::ffi::CString;

use mlua::{Either, Lua, Table};

#[derive(Default)]
pub struct Fill<'a> {
    pub arguments: Arguments<'a>,
    /// Percent-encodes each value put in, except one whose token ends in `| raw`.
    pub encode: bool,
    /// Fills in the arguments and leaves every other token as written.
    pub arguments_only: bool,
}

/// The values of the arguments, in the order `arguments` names them.
pub enum Arguments<'a> {
    /// What was typed: a word for each argument, the last one taking the rest.
    Typed(&'a str),
    Values(&'a [String]),
}

impl Default for Arguments<'_> {
    fn default() -> Self {
        Self::Values(&[])
    }
}

pub struct Filled {
    pub text: String,
    /// The names of the named arguments that were given no value.
    pub missing: Vec<String>,
    /// Why the text is not what its author meant, such as an empty clipboard.
    pub problem: Option<&'static str>,
}

/// The names of the arguments in `text`, in the order they first appear. `{argument}` and
/// `{query}` without a `name` are one argument named `""`.
pub fn arguments(text: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find('{') {
        rest = &rest[start..];
        let (token, length) = Token::read(rest).unwrap_or((Token::default(), 1));
        if let Some(name) = token.argument().filter(|name| !names.iter().any(|known| known == name)) {
            names.push(name.to_string());
        }
        rest = &rest[length..];
    }
    names
}

pub fn fill(text: &str, how: &Fill) -> Filled {
    let names = arguments(text);
    let values = match how.arguments {
        Arguments::Typed(typed) => split(typed, names.len()),
        Arguments::Values(values) => values.to_vec(),
    };
    let mut filled = Filled { text: String::new(), missing: Vec::new(), problem: None };
    let mut clipboard = None;
    let mut rest = text;
    while let Some(start) = rest.find('{') {
        filled.text.push_str(&rest[..start]);
        rest = &rest[start..];
        let read = Token::read(rest).and_then(|(token, length)| {
            let value = if let Some(name) = token.argument() {
                let value = names.iter().position(|known| known == name).and_then(|index| values.get(index));
                if value.is_none() && !name.is_empty() && !filled.missing.iter().any(|known| known == name) {
                    filled.missing.push(name.to_string());
                }
                value.map(String::as_str).or(token.attribute("default")).unwrap_or_default().to_string()
            } else if how.arguments_only {
                return None;
            } else {
                match token.kind {
                    "clipboard" => {
                        let text: &String = clipboard.get_or_insert_with(|| {
                            let pasted = std::process::Command::new("pbpaste").output();
                            pasted.map(|out| String::from_utf8_lossy(&out.stdout).into_owned()).unwrap_or_default()
                        });
                        if text.is_empty() {
                            filled.problem = Some("The clipboard is empty");
                        }
                        text.clone()
                    }
                    "date" => now(token.attribute("format").unwrap_or("yyyy-MM-dd")),
                    "time" => now(token.attribute("format").unwrap_or("HH:mm")),
                    "cursor" => String::new(),
                    _ => return None,
                }
            };
            Some((if how.encode && !token.raw { crate::extensions::percent_encode(&value) } else { value }, length))
        });
        let (value, length) = read.unwrap_or_else(|| ("{".to_string(), 1));
        filled.text.push_str(&value);
        rest = &rest[length..];
    }
    filled.text.push_str(rest);
    filled
}

/// `onesearch.placeholders.arguments(text)` and `onesearch.placeholders.fill(text, how)`.
pub fn install(lua: &Lua, api: &Table) -> mlua::Result<()> {
    let placeholders = lua.create_table()?;
    placeholders.set("arguments", lua.create_function(|_, text: String| Ok(arguments(&text)))?)?;
    placeholders.set(
        "fill",
        lua.create_function(|_, (text, how): (String, Table)| {
            let given: Option<Either<String, Vec<String>>> = how.get("arguments")?;
            let filled = fill(
                &text,
                &Fill {
                    arguments: match &given {
                        Some(Either::Left(typed)) => Arguments::Typed(typed),
                        Some(Either::Right(values)) => Arguments::Values(values),
                        None => Arguments::default(),
                    },
                    encode: how.get::<Option<bool>>("encode")?.unwrap_or(false),
                    arguments_only: how.get::<Option<bool>>("arguments_only")?.unwrap_or(false),
                },
            );
            Ok((filled.text, filled.missing, filled.problem))
        })?,
    )?;
    api.set("placeholders", placeholders)
}

#[derive(Default)]
struct Token<'a> {
    kind: &'a str,
    attributes: Vec<(&'a str, &'a str)>,
    raw: bool,
}

impl<'a> Token<'a> {
    /// The token `text` starts with and its length in bytes.
    fn read(text: &'a str) -> Option<(Self, usize)> {
        let inside = text.strip_prefix('{')?;
        let (kind, mut rest) = inside.split_at(inside.find(|c: char| !c.is_ascii_alphabetic())?);
        let mut token = Token { kind, ..Token::default() };
        loop {
            rest = rest.trim_start();
            if let Some(after) = rest.strip_prefix('}') {
                return Some((token, text.len() - after.len()));
            }
            if let Some(modifier) = rest.strip_prefix('|') {
                rest = modifier.trim_start().strip_prefix("raw")?;
                token.raw = true;
                continue;
            }
            let (key, after) = rest.split_once("=\"")?;
            let (value, after) = after.split_once('"')?;
            if key.is_empty() || !key.chars().all(|c| c.is_ascii_alphabetic()) {
                return None;
            }
            token.attributes.push((key, value));
            rest = after;
        }
    }

    fn attribute(&self, key: &str) -> Option<&'a str> {
        self.attributes.iter().find(|(known, _)| *known == key).map(|(_, value)| *value)
    }

    /// The name of the argument this token stands for, when it is one.
    fn argument(&self) -> Option<&'a str> {
        matches!(self.kind, "argument" | "query").then(|| self.attribute("name").unwrap_or(""))
    }
}

/// `typed` as at most `count` values: a word each, the last one taking the rest.
fn split(typed: &str, count: usize) -> Vec<String> {
    let mut values = Vec::new();
    let mut rest = typed.trim();
    while !rest.is_empty() && values.len() < count {
        let (word, after) = match rest.split_once(char::is_whitespace) {
            Some(parts) if values.len() + 1 < count => parts,
            _ => (rest, ""),
        };
        values.push(word.to_string());
        rest = after.trim_start();
    }
    values
}

/// The local time now in `format`: a pattern such as `yyyy-MM-dd`, or a `strftime` format when it has a `%`.
fn now(format: &str) -> String {
    let mut pattern = String::new();
    let mut rest = format;
    while let Some(letter) = rest.chars().next() {
        let (run, after) = rest.split_at(rest.find(|c: char| c != letter).unwrap_or(rest.len()));
        pattern.push_str(match run {
            "yyyy" => "%Y",
            "MMMM" => "%B",
            "MM" => "%m",
            "dd" => "%d",
            "EEEE" => "%A",
            "HH" => "%H",
            "mm" => "%M",
            _ => run,
        });
        rest = after;
    }
    let Ok(format) = CString::new(if format.contains('%') { format } else { &pattern }) else { return String::new() };
    let mut text = [0u8; 256];
    let length = unsafe {
        let now = libc::time(std::ptr::null_mut());
        let mut local: libc::tm = std::mem::zeroed();
        libc::localtime_r(&now, &mut local);
        libc::strftime(text.as_mut_ptr().cast(), text.len(), format.as_ptr(), &local)
    };
    String::from_utf8_lossy(&text[..length]).into_owned()
}
