use crate::tools::{
    Tool,
    VersionCommand::{self, *},
};

const fn tool(
    name: &'static str,
    programs: &'static [&'static str],
    command: VersionCommand,
    markers: &'static [&'static str],
    extensions: &'static [&'static str],
) -> Tool {
    Tool {
        name,
        programs,
        command,
        activation_env: None,
        markers,
        extensions,
    }
}

#[rustfmt::skip]
pub const DEFAULTS: &[Tool] = &[
    tool("rust", &["rustc"], Rust, &["Cargo.toml", "rust-toolchain", "rust-toolchain.toml"], &["rs"]),
    tool("node", &["node"], Simple("--version"), &["package.json", ".nvmrc", ".node-version", "node_modules"], &["js", "cjs", "mjs", "ts"]),
    tool("bun", &["bun"], Simple("--version"), &["bun.lock", "bun.lockb", "bunfig.toml"], &[]),
    tool("deno", &["deno"], Simple("--version"), &["deno.json", "deno.jsonc"], &[]),
    tool("python", &["python3", "python"], Simple("--version"), &["pyproject.toml", "requirements.txt", "Pipfile", ".python-version", "uv.lock"], &["py"]).activated_by("VIRTUAL_ENV"),
    tool("uv", &["uv"], Simple("--version"), &["uv.lock"], &[]),
    tool("go", &["go"], Go, &["go.mod", "go.work", "Gopkg.toml"], &["go"]),
    tool("ruby", &["ruby"], Simple("--version"), &["Gemfile", "Rakefile", ".ruby-version"], &["rb"]),
    tool("java", &["java"], Simple("-version"), &["pom.xml", "build.gradle", "build.gradle.kts", ".java-version"], &["java", "class", "jar", "war"]),
    tool("kotlin", &["kotlinc"], Simple("-version"), &[], &["kt", "kts"]),
    tool("scala", &["scalac"], Simple("-version"), &["build.sbt", ".metals"], &["scala", "sbt"]),
    tool("php", &["php"], Simple("-v"), &["composer.json"], &["php"]),
    tool("swift", &["swift"], Swift, &["Package.swift"], &["swift", "xcworkspace", "xcodeproj"]),
    tool("xcode", &["xed"], Simple("--version"), &["Package.swift"], &["xcworkspace", "xcodeproj"]),
    tool("dotnet", &["dotnet"], Simple("--version"), &["global.json", "project.json", "paket.dependencies"], &["csproj", "fsproj", "sln", "slnx"]),
    tool("zig", &["zig"], Simple("version"), &["build.zig"], &["zig"]),
    tool("dart", &["dart"], Simple("--version"), &["pubspec.yaml", "pubspec.lock"], &["dart"]),
    tool("elixir", &["elixir"], Elixir, &["mix.exs"], &["ex", "exs"]),
    tool("erlang", &["erl"], Erlang, &["rebar.config", "erlang.mk"], &["erl", "hrl"]),
    tool("gleam", &["gleam"], Simple("--version"), &["gleam.toml"], &["gleam"]),
    tool("elm", &["elm"], Simple("--version"), &["elm.json", "elm-package.json"], &["elm"]),
    tool("haskell", &["ghc"], Simple("--numeric-version"), &["stack.yaml", "cabal.project"], &["cabal", "hs"]),
    tool("lua", &["lua"], Simple("-v"), &[".lua-version"], &["lua"]),
    tool("perl", &["perl"], Perl, &["cpanfile", ".perl-version"], &["pl", "pm"]),
    tool("julia", &["julia"], Simple("--version"), &["JuliaProject.toml", "Project.toml"], &["jl"]),
    tool("R", &["R"], Simple("--version"), &[".Rprofile", "renv.lock"], &["R", "Rproj"]),
    tool("ocaml", &["ocaml"], Simple("-vnum"), &["dune-project", "dune", "_opam"], &["ml", "mli", "opam"]),
    tool("crystal", &["crystal"], Simple("--version"), &["shard.yml"], &["cr"]),
    tool("haxe", &["haxe"], Simple("--version"), &["haxelib.json", ".haxerc"], &["hx", "hxml"]),
    tool("v", &["v"], Simple("version"), &["v.mod"], &["v"]),
    tool("purescript", &["purs", "purescript"], Simple("--version"), &["spago.dhall", "spago.yaml"], &["purs"]),
    tool("red", &["red"], Simple("--version"), &["red.rc"], &["red", "reds"]),
];
