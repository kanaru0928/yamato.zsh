use super::{ARROW, Prompt, resize, visible};
use std::{fmt::Write, fs, path::Path};

// ZLE clears to the end of the screen before painting a complete prompt.
// A resize may also repaint the previous layout before yamato recalculates it.
fn frame(output: &str, marker: &str) -> String {
    let (_, body) = output.rsplit_once("\x1b[J").expect("missing ZLE redraw");
    body.replace('\r', "") + marker
}

fn capture() -> [(&'static str, u16, String); 3] {
    let mut p = Prompt::start(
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
unsetopt prompt_sp
YAMATO_LEFT=(dir git)
YAMATO_RIGHT=(tools)
YAMATO_INPUT=(arrow)
YAMATO_DIR_DEPTH=2
YAMATO_DIR_FORMAT='%F{cyan}$path%f'
YAMATO_GIT_FORMAT='%F{magenta}git:$branch%f$status'
YAMATO_GIT_STATUS_FORMAT=' %F{red}[$flags]%f'
YAMATO_TOOL_FORMAT='%F{yellow}$name v$version%f'
mkdir -p "$ZDOTDIR/project/src"
cd "$ZDOTDIR/project/src"
"#,
    );

    let initial = frame(&p.initial, ARROW.trim_end());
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
    for (name, cols, screen) in capture() {
        actual += &format!("--- {name} ({cols} columns) ---\n{}\n", visible(&screen));
    }
    print!("{actual}");
    assert_eq!(actual, include_str!("../snapshots/prompt.txt"));
}

// The fixture uses single-cell characters and basic foreground colors only.
fn svg(cols: u16, screen: &str) -> String {
    let width = cols * 10 + 32;
    let height = screen.lines().count() * 24 + 32;
    let mut image = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{}" height="{}" viewBox="0 0 {width} {height}" font-family="monospace" font-size="16" xml:space="preserve">
<rect width="{width}" height="{height}" fill="#171923"/>
"##,
        width * 2,
        height * 2
    );
    let mut color = "#e6edf3";
    for (row, line) in screen.lines().enumerate() {
        let mut x = 16;
        let y = 34 + row * 24;
        let mut parts = line.split("\x1b[");
        let mut run = parts.next().unwrap();
        loop {
            let width = run.chars().count() * 10;
            if !run.trim().is_empty() {
                let text = run
                    .replace('&', "&amp;")
                    .replace('<', "&lt;")
                    .replace('>', "&gt;");
                writeln!(image, r#"<text x="{x}" y="{y}" fill="{color}" textLength="{width}" lengthAdjust="spacingAndGlyphs">{text}</text>"#).unwrap();
            }
            x += width;
            let Some(part) = parts.next() else { break };
            let (code, rest) = part.split_once('m').expect("expected SGR");
            color = match code {
                "31" => "#ff7b72",
                "33" => "#e3b341",
                "35" => "#d2a8ff",
                "36" => "#56d4dd",
                "39" => "#e6edf3",
                _ => panic!("unexpected color {code}"),
            };
            run = rest;
        }
    }
    image + "</svg>\n"
}

#[test]
#[ignore = "writes terminal images to target/screenshots"]
fn save_screenshots() {
    let dir = Path::new("target/screenshots");
    fs::create_dir_all(dir).unwrap();
    for (name, cols, screen) in capture() {
        fs::write(dir.join(format!("{name}.svg")), svg(cols, &screen)).unwrap();
    }
}
