//! Builds yamato.plugin.zsh from plugin/*.zsh.
//!
//! plugin/yamato.zsh is the entry. The other files are modules, put where the
//! entry says `# @modules`. Modules only define functions and global state,
//! so their order does not matter. A function marked with `# @inline` on the
//! line above it is removed with its comment, and each line that only calls
//! it is replaced by its body.

use std::collections::{BTreeMap, HashSet};
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub const HEADER: &str =
    "# Generated from plugin/*.zsh by `cargo xtask build-plugin`. Do not edit.";
const ENTRY: &str = "yamato.zsh";
const MODULES: &str = "# @modules";
const INLINE: &str = "# @inline";

#[derive(Debug)]
pub enum Error {
    Io(PathBuf, io::Error),
    /// A problem at a source line, given as `plugin/FILE:LINE` when known.
    Source(String, String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io(path, error) => write!(f, "{}: {error}", path.display()),
            Error::Source(origin, message) if origin.is_empty() => f.write_str(message),
            Error::Source(origin, message) => write!(f, "{origin}: {message}"),
        }
    }
}

impl std::error::Error for Error {}

struct Line {
    text: String,
    origin: String,
}

fn error(origin: &str, message: impl Into<String>) -> Error {
    Error::Source(origin.to_owned(), message.into())
}

fn read_lines(path: &Path) -> Result<Vec<Line>, Error> {
    let text = fs::read_to_string(path).map_err(|e| Error::Io(path.to_owned(), e))?;
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    Ok(text
        .lines()
        .enumerate()
        .map(|(i, line)| Line {
            text: line.to_owned(),
            origin: format!("plugin/{name}:{}", i + 1),
        })
        .collect())
}

/// The name in a line of the form `_name() {`.
fn function_name(line: &str) -> Option<&str> {
    let name = line.strip_suffix("() {")?;
    is_name(name).then_some(name)
}

fn is_name(text: &str) -> bool {
    text.starts_with('_') && text.bytes().all(|b| b == b'_' || b.is_ascii_lowercase())
}

/// Index of the first line at or after `from` that is exactly `end`.
fn find_end(lines: &[Line], from: usize, end: &str) -> Result<usize, Error> {
    lines[from..]
        .iter()
        .position(|line| line.text == end)
        .map(|offset| from + offset)
        .ok_or_else(|| error(&lines[from].origin, format!("no closing {end}")))
}

/// Fails unless the module has only comments, function definitions and
/// `typeset -g`, which may continue up to a line with a closing parenthesis.
fn check_module(lines: &[Line]) -> Result<(), Error> {
    let mut k = 0;
    while k < lines.len() {
        let text = &lines[k].text;
        if function_name(text).is_some() {
            k = find_end(lines, k, "}")?;
        } else if text.starts_with("typeset -g") && text.ends_with('(') {
            k = find_end(lines, k, ")")?;
        } else if !(text.is_empty() || text.starts_with('#') || text.starts_with("typeset -g")) {
            return Err(error(
                &lines[k].origin,
                "modules only define functions and global state",
            ));
        }
        k += 1;
    }
    Ok(())
}

/// Builtins an inlined body cannot run: it would declare locals in the
/// caller, or leave the caller early.
const NOT_INLINABLE: [&str; 9] = [
    "local", "typeset", "declare", "integer", "float", "readonly", "private", "return", "shift",
];

/// Words and positional parameters of one line of zsh, found in a single
/// pass. Comments and single-quoted strings are skipped.
#[derive(Default)]
struct Scan<'a> {
    words: Vec<&'a str>,
    positional: bool,
}

fn is_word_byte(b: u8) -> bool {
    b == b'_' || b.is_ascii_alphanumeric()
}

fn scan(text: &str) -> Scan<'_> {
    let bytes = text.as_bytes();
    let mut scan = Scan::default();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 1,
            b'\'' => {
                // $'...' honors backslash escapes, plain '...' does not.
                let escapes = i > 0 && bytes[i - 1] == b'$';
                i += 1;
                while i < bytes.len() && bytes[i] != b'\'' {
                    i += if escapes && bytes[i] == b'\\' { 2 } else { 1 };
                }
            }
            b'#' if i == 0 || matches!(bytes[i - 1], b' ' | b'\t' | b';') => break,
            b'$' => {
                let rest = &bytes[i + 1..];
                let (braced, rest) = match rest.split_first() {
                    Some((b'{', rest)) => (true, rest),
                    _ => (false, rest),
                };
                scan.positional |= match rest {
                    [b'0'..=b'9' | b'@' | b'*', ..] => true,
                    // $# and ${#} count arguments, ${#name} and $#name are lengths.
                    [b'#', b'}', ..] => braced,
                    [b'#', next, ..] => !braced && !is_word_byte(*next) && *next != b'{',
                    [b'#'] => !braced,
                    _ => false,
                };
            }
            b if is_word_byte(b) => {
                let start = i;
                while i + 1 < bytes.len() && is_word_byte(bytes[i + 1]) {
                    i += 1;
                }
                scan.words.push(&text[start..=i]);
            }
            _ => {}
        }
        i += 1;
    }
    scan
}

/// Inlined bodies run in the caller, so they take input only from its
/// variables and must not declare locals or leave early.
fn check_inline_body(line: &Line, name: &str) -> Result<(), Error> {
    let scan = scan(&line.text);
    if scan.positional || scan.words.iter().any(|word| NOT_INLINABLE.contains(word)) {
        return Err(error(
            &line.origin,
            format!("{name} cannot be inlined: {}", line.text.trim()),
        ));
    }
    Ok(())
}

/// Fails if a line that is not expanded mentions an inlined function.
fn check_unexpanded(line: &Line, names: &HashSet<&str>) -> Result<(), Error> {
    match scan(&line.text)
        .words
        .into_iter()
        .find(|word| names.contains(word))
    {
        Some(word) => Err(error(
            &line.origin,
            format!("{word} is used other than as a whole-line call"),
        )),
        None => Ok(()),
    }
}

fn join(plugin: &Path) -> Result<Vec<Line>, Error> {
    let mut modules = Vec::new();
    for entry in fs::read_dir(plugin).map_err(|e| Error::Io(plugin.to_owned(), e))? {
        let path = entry.map_err(|e| Error::Io(plugin.to_owned(), e))?.path();
        let name = path.file_name().unwrap_or_default();
        if path.extension().is_some_and(|ext| ext == "zsh") && name != ENTRY {
            modules.push(path);
        }
    }
    // Any order works. Sorting keeps the output stable.
    modules.sort();

    let mut lines = Vec::new();
    for line in read_lines(&plugin.join(ENTRY))? {
        if line.text != MODULES {
            lines.push(line);
            continue;
        }
        for (i, path) in modules.iter().enumerate() {
            let module = read_lines(path)?;
            check_module(&module)?;
            if i > 0 {
                lines.push(Line {
                    text: String::new(),
                    origin: String::new(),
                });
            }
            lines.extend(module);
        }
    }
    Ok(lines)
}

/// Returns the contents of yamato.plugin.zsh for the plugin/ directory.
pub fn build(plugin: &Path) -> Result<String, Error> {
    let lines = join(plugin)?;
    let mut bodies = BTreeMap::new();
    let mut keep = vec![true; lines.len()];
    let mut i = 0;
    while i < lines.len() {
        if lines[i].text != INLINE {
            i += 1;
            continue;
        }
        let name = lines
            .get(i + 1)
            .and_then(|line| function_name(&line.text))
            .ok_or_else(|| {
                error(
                    &lines[i].origin,
                    "@inline must precede a function definition",
                )
            })?;
        let mut start = i;
        while start > 0 && lines[start - 1].text.starts_with('#') {
            start -= 1;
        }
        let mut end = find_end(&lines, i + 1, "}")?;
        let mut body = Vec::new();
        for line in &lines[i + 2..end] {
            check_inline_body(line, name)?;
            body.push(line);
        }
        bodies.insert(name, body);
        if lines.get(end + 1).is_some_and(|line| line.text.is_empty()) {
            end += 1;
        }
        keep[start..=end].fill(false);
        i = end + 1;
    }

    let names: HashSet<&str> = bodies.keys().copied().collect();
    // Bodies are not expanded again, so they cannot call inlined functions.
    for line in bodies.values().flatten() {
        check_unexpanded(line, &names)?;
    }
    let mut result = vec![HEADER.to_owned()];
    for (line, _) in lines.iter().zip(&keep).filter(|(_, keep)| **keep) {
        let call = line.text.trim_start_matches(' ');
        let body = bodies.get(call);
        if body.is_none() {
            check_unexpanded(line, &names)?;
        }
        match body {
            Some(body) => {
                let indent = &line.text[..line.text.len() - call.len()];
                result.extend(body.iter().map(|line| match line.text.strip_prefix("  ") {
                    _ if line.text.is_empty() => String::new(),
                    Some(text) => format!("{indent}{text}"),
                    None => format!("{indent}{}", line.text),
                }));
            }
            None => result.push(line.text.clone()),
        }
    }
    let mut output = result.join("\n");
    output.push('\n');
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn build_files(files: &[(&str, &str)]) -> Result<String, Error> {
        let dir = std::env::temp_dir().join(format!(
            "yamato-xtask-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        for (name, text) in files {
            fs::write(dir.join(name), text).unwrap();
        }
        let result = build(&dir);
        fs::remove_dir_all(&dir).unwrap();
        result
    }

    #[test]
    fn inlines_marked_functions_into_modules() {
        let output = build_files(&[
            ("yamato.zsh", "a=1\n\n# @modules\n\nzle -N _b\n"),
            (
                "a.zsh",
                "# Sets REPLY.\n# @inline\n_a() {\n  REPLY=$x\n\n  REPLY+=y\n}\n\n_b() {\n  local x\n  _a\n}\n",
            ),
            ("b.zsh", "typeset -ga _list=(\n  one\n)\n"),
        ])
        .unwrap();
        let expected = format!(
            "{HEADER}\na=1\n\n_b() {{\n  local x\n  REPLY=$x\n\n  REPLY+=y\n}}\n\ntypeset -ga _list=(\n  one\n)\n\nzle -N _b\n"
        );
        assert_eq!(output, expected);
    }

    #[test]
    fn modules_cannot_run_commands() {
        let error = build_files(&[
            ("yamato.zsh", "# @modules\n"),
            ("a.zsh", "_a() {\n  :\n}\nprint hi\n"),
        ])
        .unwrap_err();
        assert_eq!(
            error.to_string(),
            "plugin/a.zsh:4: modules only define functions and global state"
        );
    }

    #[test]
    fn inline_bodies_cannot_leave_early_or_use_arguments() {
        for body in ["return 0", "local x", "x=$1", "x=${@}", "shift"] {
            let module = format!("# @inline\n_a() {{\n  {body}\n}}\n");
            let error =
                build_files(&[("yamato.zsh", "# @modules\n"), ("a.zsh", &module)]).unwrap_err();
            assert_eq!(
                error.to_string(),
                format!("plugin/a.zsh:3: _a cannot be inlined: {body}")
            );
        }
    }

    #[test]
    fn inline_functions_must_be_called_on_their_own_line() {
        let error = build_files(&[
            ("yamato.zsh", "# @modules\n"),
            ("a.zsh", "# @inline\n_a() {\n  :\n}\n\n_b() {\n  _a x\n}\n"),
        ])
        .unwrap_err();
        assert_eq!(
            error.to_string(),
            "plugin/a.zsh:7: _a is used other than as a whole-line call"
        );
    }

    #[test]
    fn inline_bodies_cannot_call_inline_functions() {
        let error = build_files(&[
            ("yamato.zsh", "# @modules\n"),
            (
                "a.zsh",
                "# @inline\n_a() {\n  :\n}\n\n# @inline\n_b() {\n  _a\n}\n",
            ),
        ])
        .unwrap_err();
        assert_eq!(
            error.to_string(),
            "plugin/a.zsh:8: _a is used other than as a whole-line call"
        );
    }

    #[test]
    fn checks_match_whole_words_outside_comments_and_quotes() {
        let output = build_files(&[
            ("yamato.zsh", "# @modules\n"),
            (
                "a.zsh",
                concat!(
                    "# @inline\n_a() {\n",
                    "  locale=${#values} n=$#values  # return\n",
                    "  print 'local $1' $'shift\\'$@'\n",
                    "}\n\n",
                    "# Calls _a.\n_b() {\n  _a\n}\n",
                ),
            ),
        ])
        .unwrap();
        assert!(output.contains("  locale=${#values} n=$#values  # return\n"));
        assert!(output.contains("  print 'local $1' $'shift\\'$@'\n"));
    }

    #[test]
    fn scan_finds_positional_parameters() {
        for text in ["$1", "${2}", "$@", "${@}", "$*", "$#", "${#}", "x$# y"] {
            assert!(scan(text).positional, "{text}");
        }
        for text in ["${#x}", "$#x", "${x[@]}", "'$1'", "x # $1", "${x#y}"] {
            assert!(!scan(text).positional, "{text}");
        }
    }
}
