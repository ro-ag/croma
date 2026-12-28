//! Command-line surface for `croma`, defined with clap's derive API.
//!
//! This module only describes argument parsing. The actual pipeline logic lives
//! in `main.rs`; the structs here lower into the core option types
//! (`ParseOptions`, `ExportOptions`, ...).

use std::path::PathBuf;

use clap::{Args, Parser, Subcommand, ValueEnum};
use croma_core::{AbcSpecVersion, ParseMode, ParseOptions};

/// `croma` — an ABC notation toolkit.
#[derive(Debug, Parser)]
#[command(
    name = "croma",
    about = "ABC notation toolkit",
    // `version` (bare) wires up `croma --version`, derived from CARGO_PKG_VERSION
    // (the workspace-inherited crate version), so it stays in lockstep with the
    // published version automatically.
    version,
    disable_help_subcommand = false
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Export an ABC file to MusicXML.
    Xml(XmlArgs),
    /// Parse and validate an ABC file, reporting diagnostics only.
    Check(CheckArgs),
    /// Dump intermediate representations for debugging.
    Dump(DumpArgs),
    /// Format an ABC file (canonical formatting, in the style of rustfmt/gofmt).
    Fmt(FmtArgs),
    /// Print a score's outline and its harmony: keys, chords and cadences.
    Analyze(AnalyzeArgs),
    /// Explain croma's non-standard ABC notations to an AI agent/LLM.
    ///
    /// Prints help topics for the `[I:cr <code>]` / `%%cr <code>` carriers — the
    /// annotations that make MusicXML facts survive the round trip through ABC.
    /// `croma agent` lists the topics; `croma agent <topic>` shows one with a
    /// copy-paste example.
    Agent(AgentArgs),
    /// Read a MusicXML file back into a Score and project it.
    ///
    /// Inverts croma's own MusicXML writer. Built on the `musicxml-reader`
    /// feature, which the CLI enables.
    #[cfg(feature = "musicxml-reader")]
    Read(ReadArgs),
    /// Convert a MusicXML file to ABC (read MusicXML -> Score -> write ABC).
    ///
    /// A discoverable alias for `read --format abc`. Built on the
    /// `musicxml-reader` feature, which the CLI enables.
    #[cfg(feature = "musicxml-reader")]
    Musicxml2abc(Musicxml2abcArgs),
}

/// Options shared by every subcommand that feed the parser and diagnostics.
#[derive(Debug, Args, Clone)]
pub struct ParseArgs {
    /// Parse in strict mode (default).
    #[arg(long, group = "parse_mode_group", global = true)]
    pub strict: bool,
    /// Parse in loose mode.
    #[arg(long, group = "parse_mode_group", global = true)]
    pub loose: bool,
    /// Parse in recover mode.
    #[arg(long, group = "parse_mode_group", global = true)]
    pub recover: bool,
    /// Interpret the source against the ABC 2.2 draft spec.
    #[arg(long = "abc-2.2-draft", global = true)]
    pub abc_2_2_draft: bool,
    /// Suppress warnings for unrecognized croma private carriers.
    #[arg(long, global = true)]
    pub silence_croma_carrier_warnings: bool,
}

#[derive(Debug, Args, Clone)]
pub struct CommonArgs {
    #[command(flatten)]
    pub parse: ParseArgs,
    /// Diagnostics output format.
    #[arg(long, value_enum, default_value_t = DiagnosticsFormat::Text, global = true)]
    pub diagnostics: DiagnosticsFormat,
    /// Treat warnings as errors (non-zero exit when any warning is present).
    #[arg(long, global = true)]
    pub warnings_as_errors: bool,
}

impl ParseArgs {
    fn spec(&self) -> AbcSpecVersion {
        if self.abc_2_2_draft {
            AbcSpecVersion::V22Draft
        } else {
            AbcSpecVersion::V21
        }
    }

    fn parse_mode(&self) -> ParseMode {
        if self.loose {
            ParseMode::Loose
        } else if self.recover {
            ParseMode::Recover
        } else {
            ParseMode::Strict
        }
    }

    /// Lower the parse flags into core `ParseOptions`.
    pub fn parse_options(&self) -> ParseOptions {
        let options = ParseOptions::new(self.spec(), self.parse_mode());
        if self.silence_croma_carrier_warnings {
            options.suppress_croma_carrier_warnings()
        } else {
            options
        }
    }
}

impl CommonArgs {
    /// Lower the common flags into core `ParseOptions`.
    pub fn parse_options(&self) -> ParseOptions {
        self.parse.parse_options()
    }

    /// The chosen diagnostics format.
    pub fn diagnostics_format(&self) -> DiagnosticsFormat {
        self.diagnostics
    }

    /// Whether warnings should be promoted to errors.
    pub fn warnings_as_errors(&self) -> bool {
        self.warnings_as_errors
    }
}

#[derive(Debug, Args)]
pub struct XmlArgs {
    /// The ABC file to export.
    pub file: PathBuf,
    /// Write MusicXML to this path instead of stdout.
    #[arg(short = 'o', long = "output")]
    pub output: Option<PathBuf>,
    /// Emit computed engraving hints (beams and convention-default tuplet display)
    /// so renderers do not have to auto-beam. The default export stays byte-for-byte
    /// the round-trip form.
    #[arg(long = "engrave")]
    pub engrave: bool,
    #[command(flatten)]
    pub common: CommonArgs,
}

#[derive(Debug, Args)]
pub struct CheckArgs {
    /// The ABC file to validate.
    pub file: PathBuf,
    #[command(flatten)]
    pub common: CommonArgs,
}

#[derive(Debug, Args)]
pub struct AnalyzeArgs {
    /// The ABC file to analyze.
    pub file: PathBuf,
    /// Only the harmony of these bars, counted from 1: `5` or `5-12`. A
    /// pickup is bar 0.
    #[arg(long, value_parser = parse_bars)]
    pub bars: Option<(u32, u32)>,
    /// Only the harmony of this voice; repeat for several.
    #[arg(long = "voice")]
    pub voices: Vec<String>,
    #[command(flatten)]
    pub common: CommonArgs,
}

fn parse_bars(text: &str) -> Result<(u32, u32), String> {
    let (first, last) = text.split_once('-').unwrap_or((text, text));
    match (first.trim().parse(), last.trim().parse()) {
        (Ok(first), Ok(last)) if first <= last => Ok((first, last)),
        _ => Err("expected a bar such as 5, or a range such as 5-12".to_owned()),
    }
}

#[derive(Debug, Args)]
pub struct AgentArgs {
    /// A topic or carrier name to explain. Omit to list every topic.
    pub topic: Option<String>,
}

#[derive(Debug, Args)]
pub struct DumpArgs {
    /// What to dump.
    #[arg(value_enum)]
    pub kind: DumpKind,
    /// The ABC file to dump.
    pub file: PathBuf,
    #[command(flatten)]
    pub common: CommonArgs,
}

#[derive(Debug, Args)]
pub struct FmtArgs {
    /// The ABC file to format.
    pub file: PathBuf,
    /// Check whether the file is formatted; exit non-zero if it would change.
    #[arg(long)]
    pub check: bool,
    /// Write the formatted result back to the file in place.
    #[arg(short = 'w', long)]
    pub write: bool,
    /// Apply safe, pitch-preserving auto-fixes in addition to formatting.
    #[arg(long)]
    pub auto_fix: bool,
    // Not `CommonArgs`: formatting reports no diagnostics.
    #[command(flatten)]
    pub parse: ParseArgs,
}

/// Arguments for `croma read`: read a MusicXML file and project the
/// reconstructed `Score` per `--format`.
#[cfg(feature = "musicxml-reader")]
#[derive(Debug, Args)]
pub struct ReadArgs {
    /// The MusicXML file to read.
    pub file: PathBuf,
    /// Write the projection to this path instead of stdout.
    #[arg(short = 'o', long = "output")]
    pub output: Option<PathBuf>,
    /// How to project the reconstructed Score (default: MusicXML re-emission).
    #[arg(long, value_enum, default_value_t = ReadFormat::Xml)]
    pub format: ReadFormat,
    /// Prefix the ABC output with a comment block explaining the croma carrier
    /// codes it uses.
    #[arg(long)]
    pub legend: bool,
}

/// Arguments for `croma musicxml2abc`: read a MusicXML file and write ABC.
#[cfg(feature = "musicxml-reader")]
#[derive(Debug, Args)]
pub struct Musicxml2abcArgs {
    /// The MusicXML file to convert.
    pub file: PathBuf,
    /// Write the ABC to this path instead of stdout.
    #[arg(short = 'o', long = "output")]
    pub output: Option<PathBuf>,
    /// Prefix the ABC output with a comment block explaining the croma carrier
    /// codes it uses.
    #[arg(long)]
    pub legend: bool,
}

/// The projection of a Score reconstructed from MusicXML, selected by
/// `croma read --format`.
#[cfg(feature = "musicxml-reader")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ReadFormat {
    /// Re-emit MusicXML from the reconstructed Score (the writer's inverse-image).
    Xml,
    /// Write ABC from the reconstructed Score.
    Abc,
    /// Pretty-print the reconstructed `Score` debug representation.
    Dump,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum DiagnosticsFormat {
    Text,
    Json,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum DumpKind {
    Tokens,
    Tree,
    Score,
    Abc,
}
