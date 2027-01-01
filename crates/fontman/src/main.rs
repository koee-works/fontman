//! `fontman`: find fonts in your Font Manager library and switch them on and
//! off, from a terminal, a script or an AI tool that can run commands.
//!
//! It works on the same library as the app, whether or not the app is open.

mod library;
mod mcp;
mod show;

use clap::builder::PossibleValuesParser;
use clap::{Args, Parser, Subcommand};
use font_core::traits;
use library::{Filter, Library, State};
use serde::Serialize;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Parser)]
#[command(
    name = "fontman",
    version,
    about = "Find fonts in your Font Manager library and switch them on and off.",
    after_help = "Names can be a family (\"Inter\"), a style (\"Inter Bold\"), a PostScript name \
                  (Inter-Bold) or the start of an id from --json.\n\
                  Exit codes: 0 done, 1 something wasn't found or failed, 2 a mistake in the command."
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
    /// Print JSON, for scripts and AI tools
    #[arg(long, global = true)]
    json: bool,
    /// Include where each font file is
    #[arg(long, global = true)]
    paths: bool,
    /// Use the library in this folder
    #[arg(long, global = true, hide = true, env = "FONTMAN_DATA_DIR")]
    data_dir: Option<PathBuf>,
}

#[derive(Subcommand)]
enum Command {
    /// Find families by name, tag, weight and more
    Search(SearchArgs),
    /// Show a family's styles, features, axes, tags and collections
    Show { name: String },
    /// Switch fonts on
    On(SwitchArgs),
    /// Switch fonts off
    Off(SwitchArgs),
    /// Check a list of font names against the library
    Match {
        /// A text file with one font name per line, or - to read them from input
        file: PathBuf,
        /// Also switch on the ones you have that are off
        #[arg(long)]
        on: bool,
        /// With --on, show what would change without changing it
        #[arg(long, requires = "on")]
        dry_run: bool,
    },
    /// List your collections
    Collections,
    /// List your tags
    Tags,
    /// Connect an AI tool to your library (it starts this itself)
    #[command(long_about = "Connect an AI tool to your library over MCP.\n\n\
        The AI tool starts this itself and talks to it over standard input and output; it \
        opens no network port. Font Manager's Settings, under AI tools, has the line to add \
        to each tool, and decides what tools may change.")]
    Mcp,
}

fn category() -> PossibleValuesParser {
    [traits::SERIF, traits::SANS, traits::DISPLAY, traits::HANDWRITING, traits::MONOSPACE, traits::SYMBOLS].into()
}

fn script() -> PossibleValuesParser {
    traits::script_ids().collect::<Vec<_>>().into()
}

#[derive(Args)]
struct SearchArgs {
    /// Words in the family, style or tag names
    text: Vec<String>,
    /// Has this weight, such as 700
    #[arg(long, value_parser = clap::value_parser!(u16).range(1..=1000))]
    weight: Option<u16>,
    /// What kind of typeface it is
    #[arg(long, value_parser = category())]
    category: Option<String>,
    /// Covers this writing system (repeat for more)
    #[arg(long, value_parser = script(), hide_possible_values = true)]
    script: Vec<String>,
    /// Has this OpenType feature, such as smcp (repeat for more)
    #[arg(long)]
    feature: Vec<String>,
    /// Carries this tag
    #[arg(long)]
    tag: Option<String>,
    /// Is in this collection
    #[arg(long)]
    collection: Option<String>,
    /// Is on, including fonts installed on your system
    #[arg(long, conflicts_with = "off")]
    on: bool,
    /// Is off
    #[arg(long)]
    off: bool,
    #[arg(long)]
    italic: bool,
    #[arg(long)]
    variable: bool,
    #[arg(long)]
    monospaced: bool,
    /// Show at most this many families
    #[arg(long, default_value_t = 50)]
    limit: usize,
}

#[derive(Args)]
struct SwitchArgs {
    /// Families or styles
    #[arg(required_unless_present_any = ["collection", "tag"])]
    names: Vec<String>,
    /// Every style in this collection
    #[arg(long)]
    collection: Option<String>,
    /// Every family with this tag
    #[arg(long)]
    tag: Option<String>,
    /// Show what would change without changing it
    #[arg(long)]
    dry_run: bool,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let json = cli.json;
    match run(cli) {
        Ok((text, complete)) => {
            // A closed pipe, as with `| head`, is no reason to complain.
            let _ = std::io::stdout().write_all(text.as_bytes());
            ExitCode::from(u8::from(!complete))
        }
        Err(e) if json => {
            println!("{}", serde_json::json!({ "error": e.to_string() }));
            ExitCode::FAILURE
        }
        Err(e) => {
            eprintln!("{}", show::clean(&e.to_string()));
            ExitCode::FAILURE
        }
    }
}

/// What to print, and whether everything asked for was found and done.
fn run(cli: Cli) -> library::Result<(String, bool)> {
    let dir = match cli.data_dir {
        Some(d) => d,
        None => library::default_data_dir()?,
    };
    if matches!(cli.command, Command::Mcp) {
        mcp::serve(dir)?;
        return Ok((String::new(), true));
    }
    let mut lib = Library::open(&dir, cli.paths)?;
    let json = cli.json;
    Ok(match cli.command {
        Command::Search(a) => {
            let filter = Filter {
                text: a.text.join(" "),
                weight: a.weight,
                category: a.category,
                scripts: a.script,
                features: a.feature,
                tag: a.tag,
                collection: a.collection,
                state: if a.on { Some(State::On) } else { a.off.then_some(State::Off) },
                italic: a.italic,
                variable: a.variable,
                monospaced: a.monospaced,
            };
            let found = lib.search(&filter, a.limit)?;
            (render(json, &found, show::found), true)
        }
        Command::Show { name } => match lib.details(&name) {
            Ok(d) => (render(json, &d, |d| show::details(d)), true),
            Err(u) => {
                let report = library::MatchReport { missing: vec![u], ..Default::default() };
                (render(json, &report, show::report), false)
            }
        },
        Command::On(a) => switch(&mut lib, a, true, json)?,
        Command::Off(a) => switch(&mut lib, a, false, json)?,
        Command::Match { file, on, dry_run } => {
            let names = read_names(&file)?;
            if on {
                let changes = lib.switch(&names, None, None, true, dry_run)?;
                (render(json, &changes, |c| show::changes(c, true)), changes.complete())
            } else {
                let report = lib.check(&names);
                let complete = report.choose.is_empty() && report.missing.is_empty();
                (render(json, &report, show::report), complete)
            }
        }
        Command::Collections => (render(json, &lib.collections()?, |g| show::groups(g, "style", "collections")), true),
        Command::Mcp => unreachable!("served above"),
        Command::Tags => (render(json, &lib.tags()?, |g| show::groups(g, "family", "tags")), true),
    })
}

fn switch(lib: &mut Library, a: SwitchArgs, on: bool, json: bool) -> library::Result<(String, bool)> {
    let c = lib.switch(&a.names, a.collection.as_deref(), a.tag.as_deref(), on, a.dry_run)?;
    Ok((render(json, &c, |c| show::changes(c, on)), c.complete()))
}

fn render<T: Serialize>(json: bool, value: &T, text: impl Fn(&T) -> String) -> String {
    if json {
        serde_json::to_string_pretty(value).expect("plain data") + "\n"
    } else {
        text(value)
    }
}

/// One name per line. Blank lines and repeats are dropped.
fn read_names(file: &PathBuf) -> std::io::Result<Vec<String>> {
    let mut bytes = Vec::new();
    if file.as_os_str() == "-" {
        std::io::stdin().read_to_end(&mut bytes)?;
    } else {
        bytes = std::fs::read(file)
            .map_err(|e| std::io::Error::new(e.kind(), format!("Can't read {}: {e}", file.display())))?;
    }
    let text = decode(&bytes);
    let mut names: Vec<String> = Vec::new();
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if !names.iter().any(|n| n == line) {
            names.push(line.to_string());
        }
    }
    Ok(names)
}

/// UTF-8, or the UTF-16 that Windows PowerShell writes with `>`.
fn decode(bytes: &[u8]) -> String {
    let utf16 = |from: fn([u8; 2]) -> u16| {
        let units: Vec<u16> = bytes[2..].as_chunks().0.iter().map(|c| from(*c)).collect();
        String::from_utf16_lossy(&units)
    };
    match bytes {
        [0xFF, 0xFE, ..] => utf16(u16::from_le_bytes),
        [0xFE, 0xFF, ..] => utf16(u16::from_be_bytes),
        _ => String::from_utf8_lossy(bytes).trim_start_matches('\u{feff}').to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn the_command_line_is_well_formed() {
        Cli::command().debug_assert();
    }

    #[test]
    fn lists_from_any_shell_are_read() {
        let utf16: Vec<u8> =
            [0xFF, 0xFE].into_iter().chain("Inter Bold\r\n".encode_utf16().flat_map(u16::to_le_bytes)).collect();
        assert_eq!(decode(&utf16).trim(), "Inter Bold");
        assert_eq!(decode("\u{feff}Inter".as_bytes()), "Inter");
        assert_eq!(decode("Søren".as_bytes()), "Søren");
    }
}
