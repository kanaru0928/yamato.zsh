//! Turns yamato.toml into a zsh script that the plugin sources at startup.
//!
//! A top-level key `left` becomes `YAMATO_LEFT`, a key `format` in `[dir]`
//! becomes `YAMATO_DIR_FORMAT`, and a table such as `[git.symbols]` becomes
//! the associative array `YAMATO_GIT_SYMBOLS`. Variables already set in the
//! shell take precedence over the file.
use std::{
    fs, io,
    path::{Path, PathBuf},
};
use toml::{Table, Value};

/// The first existing file wins.
pub fn find(home: &Path) -> Option<PathBuf> {
    [
        home.join("yamato.toml"),
        home.join(".config/yamato/yamato.toml"),
    ]
    .into_iter()
    .find(|path| path.is_file())
}

pub fn render(text: &str) -> Result<String, String> {
    let table: Table = text.parse().map_err(|e: toml::de::Error| e.to_string())?;
    let mut script = String::new();
    for (key, value) in &table {
        let name = format!("YAMATO_{}", upper(key)?);
        match value {
            Value::Table(inner) => {
                for (key, value) in inner {
                    let name = format!("{name}_{}", upper(key)?);
                    match value {
                        Value::Table(map) => assoc(&mut script, &name, map)?,
                        value => assign(&mut script, &name, value)?,
                    }
                }
            }
            value => assign(&mut script, &name, value)?,
        }
    }
    Ok(script)
}

/// Rewrites the script only when its content changes, and removes it when
/// there is no configuration file. A file that fails to parse keeps the last
/// good script. Returns whether the script changed.
pub fn sync(home: &Path, output: &Path) -> io::Result<bool> {
    let Some(path) = find(home) else {
        return match fs::remove_file(output) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
            result => result.map(|()| true),
        };
    };
    let script = render(&fs::read_to_string(path)?)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    if fs::read_to_string(output).is_ok_and(|old| old == script) {
        return Ok(false);
    }
    if let Some(dir) = output.parent() {
        fs::create_dir_all(dir)?;
    }
    let temporary = output.with_extension(format!("{}.tmp", std::process::id()));
    fs::write(&temporary, script)?;
    fs::rename(&temporary, output).inspect_err(|_| {
        let _ = fs::remove_file(&temporary);
    })?;
    Ok(true)
}

fn upper(key: &str) -> Result<String, String> {
    if key.is_empty()
        || !key
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
    {
        return Err(format!("invalid key: {key:?}"));
    }
    Ok(key.to_ascii_uppercase())
}

fn assign(script: &mut String, name: &str, value: &Value) -> Result<(), String> {
    let (flag, words) = match value {
        Value::Array(items) => {
            let words = items
                .iter()
                .map(|item| {
                    item.as_str()
                        .map(quote)
                        .ok_or(format!("{name}: expected strings"))
                })
                .collect::<Result<Vec<_>, _>>()?;
            ("-ga", format!("({})", words.join(" ")))
        }
        value => ("-g", quote(&scalar(name, value)?)),
    };
    declare(script, name, flag, &words);
    Ok(())
}

fn assoc(script: &mut String, name: &str, map: &Table) -> Result<(), String> {
    let mut words = Vec::new();
    for (key, value) in map {
        words.push(quote(key));
        words.push(quote(&scalar(name, value)?));
    }
    declare(script, name, "-gA", &format!("({})", words.join(" ")));
    Ok(())
}

fn declare(script: &mut String, name: &str, flag: &str, words: &str) {
    script.push_str(&format!(
        "((${{+{name}}})) || typeset {flag} {name}={words}\n"
    ));
}

fn scalar(name: &str, value: &Value) -> Result<String, String> {
    match value {
        Value::String(text) if !text.contains('\0') => Ok(text.clone()),
        Value::Integer(number) => Ok(number.to_string()),
        Value::Boolean(flag) => Ok(u8::from(*flag).to_string()),
        _ => Err(format!("{name}: unsupported value")),
    }
}

/// Single-quoted words never put two quotes next to each other, so the
/// result does not depend on RC_QUOTES.
fn quote(text: &str) -> String {
    if text.is_empty() {
        return "''".to_owned();
    }
    text.split('\'')
        .map(|part| {
            if part.is_empty() {
                String::new()
            } else {
                format!("'{part}'")
            }
        })
        .collect::<Vec<_>>()
        .join("\\'")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tables_become_prefixed_variables() {
        let script = render(
            r#"
left = ["dir", "git"]
separator = " "
[dir]
depth = 2
repo = false
format = "%F{cyan}$path%f"
[git.symbols]
modified = "*"
"#,
        )
        .unwrap();
        assert_eq!(
            script,
            "((${+YAMATO_DIR_DEPTH})) || typeset -g YAMATO_DIR_DEPTH='2'\n\
             ((${+YAMATO_DIR_FORMAT})) || typeset -g YAMATO_DIR_FORMAT='%F{cyan}$path%f'\n\
             ((${+YAMATO_DIR_REPO})) || typeset -g YAMATO_DIR_REPO='0'\n\
             ((${+YAMATO_GIT_SYMBOLS})) || typeset -gA YAMATO_GIT_SYMBOLS=('modified' '*')\n\
             ((${+YAMATO_LEFT})) || typeset -ga YAMATO_LEFT=('dir' 'git')\n\
             ((${+YAMATO_SEPARATOR})) || typeset -g YAMATO_SEPARATOR=' '\n"
        );
    }

    #[test]
    fn quotes_survive_any_text() {
        assert_eq!(quote("a'b"), r"'a'\''b'");
        assert_eq!(quote("'"), r"\'");
        assert_eq!(quote("''x"), r"\'\''x'");
        assert_eq!(quote(""), "''");
    }

    #[test]
    fn invalid_input_is_rejected() {
        for text in [
            "left = [1]",
            "Left = 'x'",
            "[a.b.c]\nd = 'x'",
            "x = 1.5",
            "x = \"\\u0000\"",
            "x = [",
        ] {
            assert!(render(text).is_err(), "{text}");
        }
    }

    #[test]
    fn first_file_wins_and_missing_file_removes_script() {
        let home = tempfile::tempdir().unwrap();
        let output = home.path().join("cache/config.zsh");
        let script = || fs::read_to_string(&output).unwrap();
        assert!(!sync(home.path(), &output).unwrap());
        assert!(!output.exists());
        fs::create_dir_all(home.path().join(".config/yamato")).unwrap();
        fs::write(home.path().join(".config/yamato/yamato.toml"), "a = 'x'").unwrap();
        assert!(sync(home.path(), &output).unwrap());
        assert!(script().contains("YAMATO_A='x'"));
        assert!(!sync(home.path(), &output).unwrap());
        fs::write(home.path().join("yamato.toml"), "b = 'y'").unwrap();
        assert!(sync(home.path(), &output).unwrap());
        assert!(script().contains("YAMATO_B='y'"));
        fs::write(home.path().join("yamato.toml"), "b = [").unwrap();
        assert!(sync(home.path(), &output).is_err());
        assert!(script().contains("YAMATO_B='y'"));
        fs::remove_file(home.path().join("yamato.toml")).unwrap();
        fs::remove_file(home.path().join(".config/yamato/yamato.toml")).unwrap();
        assert!(sync(home.path(), &output).unwrap());
        assert!(!output.exists());
        assert!(!sync(home.path(), &output).unwrap());
    }
}
