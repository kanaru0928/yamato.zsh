use super::{Prompt, resize, visible};
use std::{
    env, fs,
    path::{Path, PathBuf},
};

mod image;

// ZLE clears to the end of the screen before painting a complete prompt.
// A resize may also repaint the previous layout before yamato recalculates it.
fn frame(output: &str, marker: &str) -> String {
    let (_, body) = output.rsplit_once("\x1b[J").expect("missing ZLE redraw");
    body.replace('\r', "") + marker
}

fn capture(theme: Option<&Path>) -> [(&'static str, u16, String); 3] {
    let home = tempfile::tempdir().unwrap();
    if let Some(theme) = theme {
        let dir = home.path();
        fs::copy(theme, dir.join("yamato.toml")).unwrap();
        yamato_core::config::sync(dir, dir, &dir.join("cache/config.zsh")).unwrap();
    }
    let mut p = Prompt::spawn(
        0,
        5000,
        Some(
            r#"
request || exit 1
until [[ -e "$ZDOTDIR/show" ]]; do zselect -t 1; done
print -r -- "$id directory 9999999999999"$'\thead=main\tmodified\n'"$id tools 9999999999999"$'\trust=1.82.0\n'"$id done"
request
"#,
        ),
        r#"
bindkey -e
unsetopt prompt_sp
YAMATO_LEFT=(dir git)
YAMATO_RIGHT=(tools)
YAMATO_INPUT=(arrow)
YAMATO_DIR_DEPTH=2
source ./yamato.plugin.zsh
mkdir -p "$ZDOTDIR/project/src"
cd "$ZDOTDIR/project/src"
"#,
        Some(home.path()),
        false,
    );

    // The arrow itself can be styled or replaced by the theme.
    let initial = frame(&p.expect("\x1b[K"), "");
    // Release the backend only after ZLE has echoed the pending input.
    p.send("echo hello");
    p.expect("hello");
    fs::write(p._home.path().join("show"), "").unwrap();
    let edited = frame(&p.expect("hello"), "hello");
    resize(&p, 30);
    p.send("x");
    let narrow = frame(&p.expect("x"), "x");
    [
        ("initial", 80, initial),
        ("redraw", 80, edited),
        ("narrow", 30, narrow),
    ]
}

#[test]
fn prompt_screens() {
    let mut actual = String::new();
    for (name, cols, screen) in capture(None) {
        actual += &format!(
            "--- {name} ({cols} columns) ---\n{}\n",
            visible(&screen).trim_end()
        );
    }
    print!("{actual}");
    assert_eq!(actual, include_str!("../snapshots/prompt.txt"));
}

#[test]
#[ignore = "writes terminal images to target/screenshots"]
fn save_screenshots() {
    let theme = env::var_os("YAMATO_SCREENSHOT_THEME").map(PathBuf::from);
    let mut dir = PathBuf::from("target/screenshots");
    if let Some(path) = &theme {
        dir.push(path.file_stem().unwrap());
    }
    let default_font = Path::new("target/screenshot-font/JetBrainsMonoNerdFontMono-Regular.ttf");
    let font_path = env::var_os("YAMATO_SCREENSHOT_FONT")
        .map(PathBuf::from)
        .or_else(|| default_font.exists().then(|| default_font.to_owned()));
    let data =
        font_path.map(|path| fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display())));
    let font = data
        .as_deref()
        .map(|bytes| ttf_parser::Face::parse(bytes, 0).expect("invalid font"));
    assert!(
        theme.is_none() || font.is_some(),
        "set YAMATO_SCREENSHOT_FONT to a Nerd Font Mono file (see CONTRIBUTING.md)"
    );
    fs::create_dir_all(&dir).unwrap();
    for (name, cols, screen) in capture(theme.as_deref()) {
        let svg = image::svg(cols, &screen, font.as_ref());
        if font.is_some() {
            image::rasterize(&svg)
                .save_png(dir.join(format!("{name}.png")))
                .unwrap();
        }
        fs::write(dir.join(format!("{name}.svg")), svg).unwrap();
    }
}
