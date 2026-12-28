use std::{
    env, fs,
    path::{Path, PathBuf},
    process::ExitCode,
};

mod image;

const USAGE: &str =
    "usage: cargo xtask screenshot [--theme NAME|FILE.toml] [--font FILE] [--tool NAME=VERSION]...
  --tool NAME=VERSION  Show tools in argument order (default: rust=1.82.0)";

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("screenshot: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let mut theme = env::var_os("YAMATO_SCREENSHOT_THEME").map(PathBuf::from);
    let mut font = env::var_os("YAMATO_SCREENSHOT_FONT").map(PathBuf::from);
    let mut tools = Vec::new();
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--theme" => theme = Some(args.next().ok_or(USAGE)?.into()),
            "--font" => font = Some(args.next().ok_or(USAGE)?.into()),
            "--tool" => tools.push(args.next().ok_or(USAGE)?),
            "--help" | "-h" => {
                println!("{USAGE}");
                return Ok(());
            }
            _ => return Err(USAGE.into()),
        }
    }

    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()?;
    let mut dir = root.join("target/screenshots");
    if let Some(path) = &mut theme {
        if path.components().count() == 1 && path.extension().is_none() {
            *path = root.join("themes").join(&path).with_extension("toml");
        }
        dir.push(path.file_stem().ok_or(USAGE)?);
    }
    let default_font = root.join("target/screenshot-font/JetBrainsMonoNerdFontMono-Regular.ttf");
    let font = font.or_else(|| default_font.is_file().then_some(default_font));
    let data = font
        .map(|path| fs::read(&path).map_err(|e| format!("{}: {e}", path.display())))
        .transpose()?;
    let face = data
        .as_deref()
        .map(|bytes| ttf_parser::Face::parse(bytes, 0))
        .transpose()?;
    if theme.is_some() && face.is_none() {
        return Err(
            "provide a Nerd Font Mono with --font or run zsh tests/screenshot-font.zsh".into(),
        );
    }

    let screens = yamato_pty::capture(theme.as_deref(), &tools).map_err(|e| match &theme {
        Some(path) => format!("{}: {e}", path.display()),
        None => e.to_string(),
    })?;
    fs::create_dir_all(&dir)?;
    for (name, cols, screen) in screens {
        let svg = image::svg(cols, &screen, face.as_ref())?;
        if face.is_some() {
            image::rasterize(&svg).save_png(dir.join(format!("{name}.png")))?;
        }
        fs::write(dir.join(format!("{name}.svg")), svg)?;
    }
    println!(
        "{}: {}",
        dir.display(),
        if face.is_some() {
            "PNG, SVG"
        } else {
            "SVG only (use --font for PNG)"
        }
    );
    Ok(())
}
