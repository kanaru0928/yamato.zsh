use super::{ARROW, Prompt};

#[test]
fn prompt_screens() {
    let mut actual = String::new();
    for (name, cols, screen) in yamato_pty::capture(None, &[]).unwrap() {
        actual += &format!(
            "--- {name} ({cols} columns) ---\n{}\n",
            visible(&screen).trim_end()
        );
    }
    print!("{actual}");
    assert_eq!(actual, include_str!("../snapshots/prompt.txt"));
}

#[test]
fn screenshot_tools_replace_rust_in_argument_order() {
    let tools = ["python=3.13.2".into(), "node=22.14.0".into()];
    let [_, (_, _, redraw), _] = yamato_pty::capture(None, &tools).unwrap();
    let text = visible(&redraw);
    assert!(text.contains("python v3.13.2 node v22.14.0"), "{text}");
    assert!(!text.contains("rust"));
}

#[test]
fn screenshot_rejects_invalid_tools() {
    for field in [
        "node",
        "=22",
        "node=",
        "unknown=1",
        "node=22\trust=1",
        "node=22\n",
    ] {
        let error = yamato_pty::capture(None, &[field.into()]).unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::InvalidInput);
    }
}

fn project_prompt(extra: &str) -> Prompt {
    Prompt::real(&format!(
        "YAMATO_LEFT=(dir git)\nYAMATO_RIGHT=(tools)\n{extra}"
    ))
}

#[test]
fn real_two_lines_from_nested_repo_preserve_edit_and_refresh_after_cd() {
    let mut p = project_prompt(
        r#"
mkdir -p "$ZDOTDIR/project/src" "$ZDOTDIR/bin"
cd "$ZDOTDIR/project"
git init -q -b trunk
touch Cargo.toml
print -r -- '#!/bin/sh
sleep 0.2
echo rustc 1.82.0' > "$ZDOTDIR/bin/rustc"
chmod +x "$ZDOTDIR/bin/rustc"
PATH="$ZDOTDIR/bin:$PATH"
cd src
"#,
    );
    assert!(p.initial.ends_with("project/src\r\n"), "{:?}", p.initial);
    p.send("echo ac\x02");
    let left = "project/src git:trunk [?]";
    p.expect(left);
    let right = "rust v1.82.0";
    p.expect(&format!(
        "{left}{right:>width$}\r\n{ARROW}",
        width = 79 - left.len()
    ));
    p.send("b\r");
    p.expect("abc\r\n");
    p.expect(ARROW);
    p.send("cd /\r");
    let line = p.expect(ARROW);
    assert!(!line.contains("trunk") && !line.contains("rust v"));
    assert!(line.contains("/"));
}

#[test]
fn long_multibyte_context_and_literal_prompt_data() {
    let mut p = project_prompt(
        r#"
setopt prompt_subst prompt_bang
mkdir -p "$ZDOTDIR/bin" "$ZDOTDIR/"'東京%F{red}!$(touch oops)'
cd "$ZDOTDIR/"'東京%F{red}!$(touch oops)'
git init -q -b 'test%F{red}!$(id)'
touch package.json
print -r -- '#!/bin/sh
echo v20.1.2' > "$ZDOTDIR/bin/node"
chmod +x "$ZDOTDIR/bin/node"
PATH="$ZDOTDIR/bin:$PATH:${(l:6000::あ:):-}"
"#,
    );
    assert!(
        p.initial.contains("東京%F{red}!$(touch oops)"),
        "{:?}",
        p.initial
    );
    p.expect("git:test%F{red}!$(id)");
    p.expect("node v20.1.2");
    p.send("[[ ! -e oops ]] && print safe''-data\r");
    p.expect("safe-data\r\n");
}

#[test]
fn local_directory_without_backend_and_custom_order() {
    let mut p = project_prompt(
        r#"
YAMATO_BIN=/nonexistent
YAMATO_LEFT=(venv dir)
YAMATO_DIR_DEPTH=1
VIRTUAL_ENV=/some/env
mkdir "$ZDOTDIR/project"
cd "$ZDOTDIR/project"
"#,
    );
    assert!(p.initial.ends_with("env project\r\n"), "{:?}", p.initial);
    p.send("echo still''-alive\r");
    p.expect("still-alive\r\n");
}

#[test]
fn truncation_prefix_marks_only_shortened_paths() {
    let mut p = project_prompt(
        r#"
YAMATO_BIN=/nonexistent
YAMATO_DIR_DEPTH=1
YAMATO_DIR_TRUNCATION_PREFIX='.../'
mkdir "$ZDOTDIR/project"
cd "$ZDOTDIR/project"
"#,
    );
    assert!(p.initial.ends_with(".../project\r\n"), "{:?}", p.initial);
    p.send("cd /\r");
    p.expect(&format!("\r\n/\r\n{ARROW}"));
}

#[test]
fn truncation_prefix_marks_repository_paths() {
    let mut p = project_prompt(
        r#"
YAMATO_DIR_DEPTH=0
YAMATO_DIR_TRUNCATION_PREFIX='.../'
mkdir -p "$ZDOTDIR/project/src"
cd "$ZDOTDIR/project"
git init -q -b main
cd src
"#,
    );
    assert!(!p.initial.contains(".../"), "{:?}", p.initial);
    p.expect(&format!(".../project/src git:main\r\n{ARROW}"));
}

#[test]
fn narrow_header_drops_tools_and_never_wraps() {
    let mut p = project_prompt(
        r#"
YAMATO_DIR_DEPTH=1
mkdir "$ZDOTDIR/東京"
cd "$ZDOTDIR/東京"
git init -q -b main
touch package.json
mkdir "$ZDOTDIR/bin"
print -r -- '#!/bin/sh
echo v20.1.2' > "$ZDOTDIR/bin/node"
chmod +x "$ZDOTDIR/bin/node"
PATH="$ZDOTDIR/bin:$PATH"
"#,
    );
    p.expect(&format!(
        "東京 git:main [?]{:>62}\r\n{ARROW}",
        "node v20.1.2"
    ));
    p.session.resize(20);
    p.send("x");
    p.expect(&format!("東京 git:main [?]\r\n{ARROW}"));
    p.session.resize(60);
    p.send("y");
    p.expect(&format!(
        "東京 git:main [?]{:>42}\r\n{ARROW}",
        "node v20.1.2"
    ));
}

#[test]
fn fill_draws_line_between_sides() {
    let mut p = project_prompt(
        r#"
YAMATO_DIR_DEPTH=1
YAMATO_FILL='─'
YAMATO_FILL_FORMAT=' %F{8}$fill%f '
mkdir "$ZDOTDIR/東京"
cd "$ZDOTDIR/東京"
git init -q -b main
touch package.json
mkdir "$ZDOTDIR/bin"
print -r -- '#!/bin/sh
echo v20.1.2' > "$ZDOTDIR/bin/node"
chmod +x "$ZDOTDIR/bin/node"
PATH="$ZDOTDIR/bin:$PATH"
"#,
    );
    let header = |p: &mut Prompt| loop {
        let header = visible(&p.expect(&format!("\r\n{ARROW}")));
        // Git and the tools arrive separately.
        if header.contains("node v20.1.2") && header.contains("main") {
            break header;
        }
    };
    // 東京 takes four cells, so the line takes 79 - 17 - 12 - 2 cells.
    let left = "東京 git:main [?]";
    let right = "node v20.1.2";
    let found = header(&mut p);
    assert!(
        found.ends_with(&format!("{left} {} {right}", "─".repeat(48))),
        "{found:?}"
    );
    // Spaces fill the cells too narrow for another repetition.
    p.send("YAMATO_FILL=ab YAMATO_FILL_FORMAT=' $fill'\r");
    let line = format!("{left} {} {right}", "ab".repeat(24));
    let found = header(&mut p);
    assert!(found.ends_with(&line), "{found:?}");
    // Without prompt_percent, only the visible text of the format remains.
    p.send("unsetopt prompt_percent; YAMATO_FILL_FORMAT=' %F{8}$fill%f%%'\r");
    let line = format!("{left} {}%{right}", "ab".repeat(24));
    let found = header(&mut p);
    assert!(found.ends_with(&line), "{found:?}");
    p.session.resize(31);
    p.send("x");
    p.expect(&format!("{left}\r\n{ARROW}"));
}

#[test]
fn tool_selection_and_transient_errors_are_isolated() {
    let mut p = project_prompt(
        r#"
mkdir -p "$ZDOTDIR/bin" "$ZDOTDIR/project"
cd "$ZDOTDIR/project"
touch Cargo.toml package.json go.mod
print -r -- '#!/bin/sh
test ! -e fail || exit 1
echo rustc 1.90.0' > "$ZDOTDIR/bin/rustc"
print -r -- '#!/bin/sh
if test -e fail; then echo v22.1.0; else echo v20.0.0; fi' > "$ZDOTDIR/bin/node"
print -r -- '#!/bin/sh
touch unexpected' > "$ZDOTDIR/bin/go"
chmod +x "$ZDOTDIR"/bin/*
PATH="$ZDOTDIR/bin:$PATH"
YAMATO_LEFT=(dir)
YAMATO_RIGHT=(node rust)
YAMATO_TOOL_SEPARATOR=" | "
"#,
    );
    p.expect("node v20.0.0 rust v1.90.0");
    p.send("touch fail\r");
    p.expect("node v22.1.0 rust v1.90.0");
    p.send("YAMATO_NODE_FORMAT='N $version'\r");
    p.expect("N 22.1.0 rust v1.90.0");
    p.send("unset YAMATO_NODE_FORMAT\r");
    p.expect("node v22.1.0 rust v1.90.0");
    p.send("[[ ! -e unexpected ]] && print selec''ted\r");
    p.expect("selected\r\n");
}

#[test]
fn a_repo_boundary_stops_parent_project_detection() {
    let mut p = project_prompt(
        r#"
mkdir -p "$ZDOTDIR/bin" "$ZDOTDIR/project"
touch "$ZDOTDIR/package.json"
cd "$ZDOTDIR/project"
git init -q -b boundary
print -r -- '#!/bin/sh
touch unexpected
echo v22.0.0' > "$ZDOTDIR/bin/node"
chmod +x "$ZDOTDIR/bin/node"
PATH="$ZDOTDIR/bin:$PATH"
YAMATO_RIGHT=(node)
"#,
    );
    p.expect("git:boundary");
    p.send("[[ ! -e unexpected ]] && touch child.js\r");
    p.expect("node v22.0.0");
}

#[test]
fn environment_changes_reach_the_running_backend() {
    let mut p = project_prompt(
        r#"
mkdir -p "$ZDOTDIR/skip" "$ZDOTDIR/bin" "$ZDOTDIR/project"
cd "$ZDOTDIR/project"
touch Cargo.toml "$ZDOTDIR/skip/rustc"
print -r -- '#!/bin/sh
echo "rustc ${RUSTUP_TOOLCHAIN-1.0.0}"' > "$ZDOTDIR/bin/rustc"
chmod +x "$ZDOTDIR/bin/rustc"
PATH=".:$ZDOTDIR/skip:$ZDOTDIR/bin:$PATH"
export RUSTUP_TOOLCHAIN=1.2.3
YAMATO_RIGHT=(rust)
"#,
    );
    p.expect("rust v1.2.3");
    p.send("export RUSTUP_TOOLCHAIN=2.0.0\r");
    assert!(!p.expect(ARROW).contains("rust v1.2.3"));
    p.expect("rust v2.0.0");
    p.send("unset RUSTUP_TOOLCHAIN\r");
    p.expect("rust v1.0.0");
}

#[test]
fn failed_git_status_preserves_directory_and_does_not_spin() {
    let mut p = project_prompt(
        r#"
mkdir -p "$ZDOTDIR/bin" "$ZDOTDIR/repo/deep/src"
cd "$ZDOTDIR/repo/deep/src"
YAMATO_DIR_DEPTH=1
print -r -- '#!/bin/sh
if test "$1" = rev-parse; then cd ../.. && pwd -P; exit 0; fi
echo attempt >> attempts
exit 1' > "$ZDOTDIR/bin/git"
chmod +x "$ZDOTDIR/bin/git"
PATH="$ZDOTDIR/bin:$PATH"
"#,
    );
    p.expect(&format!("repo/deep/src\r\n{ARROW}"));
    p.send(&"\r".repeat(10));
    for _ in 0..10 {
        p.expect(ARROW);
    }
    p.send("print -r -- tries-$(wc -l < attempts | tr -d ' ')\r");
    p.expect("tries-1\r\n");
}

fn visible(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            if chars.next() == Some('[') {
                for c in chars.by_ref() {
                    if c.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

#[test]
fn powerline_segments_keep_header_width() {
    let mut p = project_prompt(
        r#"
YAMATO_DIR_DEPTH=1
YAMATO_DIR_FORMAT=' %F{white}$path%f '
YAMATO_DIR_BG=blue
YAMATO_GIT_FORMAT=' $branch$status '
YAMATO_GIT_BG=green
YAMATO_NODE_FORMAT=' N $version '
YAMATO_TOOL_BG=yellow
YAMATO_FILL='─'
YAMATO_FILL_FORMAT=' %F{8}$fill%f '
mkdir "$ZDOTDIR/東京"
cd "$ZDOTDIR/東京"
git init -q -b main
touch package.json
mkdir "$ZDOTDIR/bin"
print -r -- '#!/bin/sh
echo v20.1.2' > "$ZDOTDIR/bin/node"
chmod +x "$ZDOTDIR/bin/node"
PATH="$ZDOTDIR/bin:$PATH"
"#,
    );
    let left = " 東京 \u{e0b0} main [?] \u{e0b0}";
    let right = "\u{e0b2} N 20.1.2 ";
    // 東京 takes four cells.
    let pad = 79 - (left.chars().count() + 2) - right.chars().count();
    let expected = format!("{left} {} {right}", "─".repeat(pad - 2));
    loop {
        let header = visible(&p.expect(&format!("\r\n{ARROW}")));
        // Git and the tools arrive separately.
        if header.contains("N 20.1.2") && header.contains("main") {
            assert!(header.ends_with(&expected), "{header:?}");
            break;
        }
    }
}

#[test]
fn blank_line_precedes_each_prompt_unless_disabled() {
    for (setting, header) in [
        ("", "\n\nproject\n❯ "),
        ("YAMATO_ADD_NEWLINE=0", "\nproject\n❯ "),
    ] {
        let mut p = project_prompt(&format!(
            r#"
# PROMPT_SP would hide its mark by overwriting it, out of reach of visible().
unsetopt prompt_sp
YAMATO_BIN=/nonexistent
YAMATO_DIR_DEPTH=1
{setting}
mkdir "$ZDOTDIR/project"
cd "$ZDOTDIR/project"
"#
        ));
        for _ in 0..2 {
            p.send("\r");
            let output = visible(&p.expect(ARROW)).replace('\r', "") + ARROW;
            assert!(output.ends_with(header), "{setting:?}: {output:?}");
            assert!(!output.ends_with(&format!("\n{header}")), "{output:?}");
        }
    }
}

#[test]
fn default_local_items_update_without_backend() {
    let mut p = Prompt::real(
        r#"
YAMATO_BIN=/nonexistent
OSTYPE=linux-gnu
cd /
AWS_PROFILE=dev AWS_DEFAULT_REGION=west AWS_REGION=east
CLOUDSDK_CORE_PROJECT=demo AZURE_SUBSCRIPTION_ID=sub
"#,
    );
    let header = visible(&p.initial);
    assert!(header.contains("Linux /"), "{header:?}");
    assert!(
        header.contains("aws:dev (east) gcp:demo azure:sub "),
        "{header:?}"
    );
    let clock = header.split_whitespace().last().unwrap();
    assert_eq!(clock.len(), 8);
    assert!(clock.split(':').all(|part| part.parse::<u8>().is_ok()));
    p.send("unset AWS_REGION AWS_PROFILE CLOUDSDK_CORE_PROJECT AZURE_SUBSCRIPTION_ID\r");
    let header = visible(&p.expect(ARROW));
    assert!(
        header.contains("aws:west ") && !header.contains("gcp:") && !header.contains("azure:"),
        "{header:?}"
    );
}

#[test]
fn local_items_escape_values_and_support_custom_formats() {
    let mut p = Prompt::real(
        r#"
YAMATO_BIN=/nonexistent
setopt prompt_subst prompt_bang
OSTYPE=darwin
YAMATO_LEFT=() YAMATO_RIGHT=() YAMATO_INPUT=(os aws gcloud azure arrow)
YAMATO_OS_FORMAT='$symbol'
YAMATO_AWS_FORMAT='$profile/$region'
YAMATO_GCLOUD_FORMAT='$project'
YAMATO_AZURE_FORMAT='$subscription'
AWS_PROFILE='%F{red}!$(id)$region' AWS_REGION=us
GOOGLE_CLOUD_PROJECT=project AZURE_SUBSCRIPTION_ID=test
"#,
    );
    assert!(
        p.initial
            .ends_with("\u{f179} %F{red}!$(id)$region/us project test "),
        "{:?}",
        p.initial
    );
    p.send("unset AWS_PROFILE AWS_REGION GOOGLE_CLOUD_PROJECT AZURE_SUBSCRIPTION_ID\r");
    p.expect(&format!("\u{f179} {ARROW}"));
}

#[test]
fn kubernetes_follows_shell_context_and_escapes_prompt_data() {
    let mut p = Prompt::real(
        r#"
setopt prompt_subst prompt_bang
YAMATO_LEFT=(kubernetes) YAMATO_RIGHT=()
YAMATO_KUBERNETES_FORMAT='k8s:$name'
cd "$HOME"
mkdir .kube
print -r -- 'current-context: dev
contexts:
- name: dev
  context: {namespace: team}' > .kube/config
print -r -- 'current-context: prod%F{red}!$(id)' > other
"#,
    );
    assert!(!p.initial.contains("k8s:"));
    p.expect(&format!("k8s:dev (team)\r\n{ARROW}"));
    p.send("KUBECONFIG=other\r");
    assert!(!p.expect(ARROW).contains("k8s:dev"));
    p.expect(&format!("k8s:prod%F{{red}}!$(id)\r\n{ARROW}"));
    p.send("KUBECONFIG=missing\r");
    assert!(!p.expect(ARROW).contains("k8s:"));
}

#[test]
fn time_changes_on_empty_enter_but_not_redraw() {
    let mut p = Prompt::real(
        r#"
YAMATO_BIN=/nonexistent
YAMATO_LEFT=(time) YAMATO_RIGHT=()
refresh_clock() {
  sleep 1.1
  YAMATO_TIME_FORMAT='again:$time'
  _yamato_render redraw local
}
zle -N refresh_clock
bindkey '^G' refresh_clock
"#,
    );
    let initial = visible(&p.initial);
    let clock = initial.split_whitespace().last().unwrap();
    p.send("\x07");
    p.expect(&format!("again:{clock}\r\n{ARROW}"));
    p.send("\r");
    let next = p.expect(ARROW);
    assert!(next.contains("again:") && !next.contains(clock), "{next:?}");
}

#[test]
fn placement_controls_clock_and_kubeconfig_sampling() {
    let mut p = Prompt::real(
        r#"
YAMATO_BIN=/nonexistent
YAMATO_LEFT=() YAMATO_RIGHT=()
KUBECONFIG=probe
YAMATO_TIME_FORMAT='$time'
_yamato_clock() { _yamato_time=sampled }
"#,
    );
    p.send("[[ -z $_yamato_time && $_yamato_env != *KUBECONFIG* ]] && print both''-off\r");
    p.expect("both-off\r\n");
    p.expect(ARROW);
    p.send("YAMATO_INPUT=(time kubernetes arrow)\r");
    p.expect(&format!("sampled {ARROW}"));
    p.send("[[ $_yamato_env == *KUBECONFIG=probe* ]] && print kube''-enabled\r");
    p.expect("kube-enabled\r\n");
    p.expect(ARROW);
    p.send("YAMATO_INPUT=(arrow)\r");
    assert!(!p.expect(ARROW).contains("sampled"));
}

#[test]
fn clock_reuses_only_the_same_second_and_timezone() {
    let mut p = Prompt::real(
        r#"
YAMATO_BIN=/nonexistent
YAMATO_LEFT=() YAMATO_RIGHT=()
check_clock() {
  local -h EPOCHSECONDS=100
  local TZ=UTC0
  _yamato_clock
  _yamato_cached_time=sentinel
  _yamato_clock
  [[ $_yamato_time == sentinel ]] || return 1
  TZ=UTC1
  _yamato_clock
  [[ $_yamato_time != sentinel ]] || return 1
  _yamato_cached_time=sentinel
  EPOCHSECONDS=101
  _yamato_clock
  [[ $_yamato_time != sentinel ]]
}
"#,
    );
    p.send("check_clock && print clock''-ok\r");
    p.expect("clock-ok\r\n");
}

#[test]
fn grouped_tools_restore_the_group_background_between_versions() {
    let home = tempfile::tempdir().unwrap();
    std::fs::write(
        home.path().join("yamato.toml"),
        r#"
[tool]
separator = "|"
format = " $name $version "
bg = "yellow"
[rust]
bg = "red"
[node]
bg = ""
[go]
format = ""
"#,
    )
    .unwrap();
    yamato_core::config::sync(home.path(), home.path(), &home.path().join("config.zsh")).unwrap();
    let output = std::process::Command::new("zsh")
        .env_clear()
        .env("LC_ALL", "C.UTF-8")
        .env("HOME", home.path())
        .env("YAMATO_CACHE_DIR", home.path())
        .args([
            "-ifc",
            r#"
source ./yamato.plugin.zsh
_yamato_same_context
_yamato_value[tools]=$'rust=1\tgo=2\tnode=3\tpython=4'
typeset -A sections bgs
_yamato_sections cached
print -r -- "$bgs[tools]:$sections[tools]"
"#,
        ])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "yellow:%K{red} rust 1%K{yellow}|%knode 3%K{yellow}|python 4 \n"
    );
}

#[test]
fn local_segments_fall_back_to_directory_and_tool_styles() {
    for (settings, left, right) in [
        (
            "YAMATO_DIR_BG=blue YAMATO_TOOL_BG=yellow YAMATO_DIR_FORMAT=' $path '",
            " \u{f17c} \u{e0b0} / \u{e0b0}",
            "\u{e0b2} \u{f0150} 12:34:56 ",
        ),
        (
            "YAMATO_DIR_FORMAT='\u{f07b} $path'",
            "\u{f17c} \u{f07b} /",
            "\u{f0150} 12:34:56",
        ),
        (
            "YAMATO_DIR_BG=blue YAMATO_TOOL_BG=yellow YAMATO_OS_BG='' YAMATO_TIME_BG='' YAMATO_OS_FORMAT='$name' YAMATO_TIME_FORMAT='at:$time'",
            "Linux /\u{e0b0}",
            "at:12:34:56",
        ),
    ] {
        let output = std::process::Command::new("zsh")
            .env_clear()
            .env("LC_ALL", "C.UTF-8")
            .env("YAMATO_CACHE_DIR", "/nonexistent")
            .args([
                "-ifc",
                &format!(
                    r#"
{settings}
source ./yamato.plugin.zsh
cd /
COLUMNS=80 OSTYPE=linux-gnu _yamato_time=12:34:56
_yamato_same_context
_yamato_layout local
print -Pr -- "$_yamato_next"
"#
                ),
            ])
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        let text = visible(&String::from_utf8(output.stdout).unwrap());
        let header = text.lines().find(|line| line.contains("12:34:56")).unwrap();
        assert!(header.starts_with(left), "{header:?}");
        assert!(header.ends_with(right), "{header:?}");
        assert_eq!(header.chars().count(), 79);
    }
}

#[test]
fn bundled_themes_draw_icons_and_join_visible_segments() {
    let home = tempfile::tempdir().unwrap();
    let cache = home.path().join("config.zsh");
    for theme in [
        "powerline",
        "nerdfont",
        "catppuccin",
        "tokyonight",
        "dracula",
    ] {
        let file = format!("{}/themes/{theme}.toml", env!("CARGO_MANIFEST_DIR"));
        std::fs::write(home.path().join("yamato.toml"), format!("theme = '{file}'")).unwrap();
        yamato_core::config::sync(home.path(), home.path(), &cache).unwrap();
        let output = std::process::Command::new("zsh")
            .env_clear()
            .env("LC_ALL", "C.UTF-8")
            .env("HOME", home.path())
            .env("YAMATO_CACHE_DIR", home.path())
            .args([
                "-ifc",
                r#"
source ./yamato.plugin.zsh
cd /
COLUMNS=100 OSTYPE=linux-gnu
AWS_PROFILE=dev CLOUDSDK_CORE_PROJECT=demo AZURE_SUBSCRIPTION_ID=sub
_yamato_value=(directory head=main tools $'rust=1.9\tnode=22' kubernetes $'prod\tteam')
_yamato_time=12:34:56
_yamato_same_context
_yamato_layout cached
print -Pr -- "$_yamato_next"
unset AWS_PROFILE CLOUDSDK_CORE_PROJECT AZURE_SUBSCRIPTION_ID
_yamato_value[kubernetes]=''
for YAMATO_TOOL_SEPARATOR in ' | ' ''; do
  _yamato_layout cached
  print -Pr -- "$_yamato_next"
done
_yamato_layout local
print -Pr -- "$_yamato_next"
"#,
            ])
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{theme}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let text = visible(&String::from_utf8(output.stdout).unwrap());
        let headers: Vec<_> = text.lines().filter(|l| l.contains("12:34:56")).collect();
        assert_eq!(headers.len(), 4, "{theme}: {text:?}");
        let node = match theme {
            "powerline" => "node 22",
            "nerdfont" => "\u{e718} v22",
            _ => "\u{e718} 22",
        };
        for (header, separator) in headers.iter().zip([" ", " | ", ""]) {
            assert!(
                header.contains(&format!("1.9{separator}{node}")),
                "{theme}: {header}"
            );
        }
        for header in &headers {
            assert_eq!(header.chars().count(), 99, "{theme}: {header:?}");
            if theme == "nerdfont" {
                assert!(header.starts_with("\u{f17c} \u{f07b} / "), "{header}");
                assert!(!header.contains(['\u{e0b0}', '\u{e0b2}']), "{header}");
            } else {
                assert!(
                    header.starts_with(" \u{f17c} \u{e0b0} / \u{e0b0} "),
                    "{header}"
                );
            }
        }
        let items = [
            node,
            "\u{f0e0f} dev",
            "\u{f11f6} demo",
            "\u{f0805} sub",
            "\u{f10fe} prod (team)",
            "\u{f0150} 12:34:56",
        ];
        let sep = if theme == "nerdfont" {
            " "
        } else {
            " \u{e0b2} "
        };
        assert!(
            headers[0].trim_end().ends_with(&items.join(sep)),
            "{theme}: {text}"
        );
        assert!(
            headers[1]
                .trim_end()
                .ends_with(&[items[0], items[5]].join(sep)),
            "{theme}: {text}"
        );
        assert!(
            headers[3]
                .trim_end()
                .ends_with(&format!("{sep}{}", items[5]))
        );
        assert!(!headers[3].contains("1.9"));
    }
}
