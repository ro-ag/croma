use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::{Value, json};

static NEXT_TEST_DIR: AtomicUsize = AtomicUsize::new(0);

#[test]
fn analyze_prints_the_outline_and_the_harmony_of_the_bars_asked_for() {
    let dir = TestDir::new("analyze");
    let file = dir.path().join("tune.abc");
    fs::write(
        &file,
        "X:1\nM:4/4\nL:1/4\nK:C\n[CEG]4 | [B,DFG]4 | [CEGc]4 |]\n",
    )
    .expect("write the tune");
    let run = |arguments: &[&str]| {
        let mut all = vec![os("analyze"), file.as_os_str()];
        all.extend(arguments.iter().map(|argument| os(argument)));
        let output = run_croma(all);
        (output.status.success(), stdout(&output))
    };
    let (ok, text) = run(&["--bars", "2-3"]);
    assert!(ok);
    assert!(text.starts_with("bars: 3 | M:4/4 | K:C\n"), "{text}");
    assert!(text.contains("\n2: G7/B V65\n3: C I\n"), "{text}");
    assert!(!text.contains("\n1: "), "{text}");
    assert!(!run(&["--bars", "3-2"]).0);
}

#[test]
fn analyze_and_dump_report_a_parse_error_once() {
    let dir = TestDir::new("parse-error");
    let file = dir.path().join("empty.abc");
    for (source, code) in [
        ("", "abc.file.empty"),
        ("% a comment\n", "abc.file.no_tune"),
    ] {
        fs::write(&file, source).expect("write the file");
        for command in [&["analyze"][..], &["dump", "score"], &["dump", "abc"]] {
            let mut arguments: Vec<_> = command.iter().map(|argument| os(argument)).collect();
            arguments.extend([os("--diagnostics"), os("json"), file.as_os_str()]);
            let output = run_croma(arguments);
            assert!(!output.status.success());
            let text = String::from_utf8_lossy(&output.stderr).into_owned() + &stdout(&output);
            assert_eq!(text.matches("\"code\"").count(), 1, "{command:?}\n{text}");
            assert!(text.contains(code), "{command:?}\n{text}");
        }
    }
}

#[test]
fn xml_emits_musicxml_to_stdout() {
    let input = basic_abc();
    let output = run_croma([os("xml"), input.as_os_str()]);

    assert_success(&output);
    let stdout = stdout(&output);
    assert!(stdout.contains("<?xml version=\"1.0\" encoding=\"UTF-8\"?>"));
    assert!(stdout.contains("<score-partwise version=\"4.0\">"));
    assert!(stdout.contains("<work-title>Scale</work-title>"));
    assert!(stderr(&output).is_empty());
}

#[test]
fn xml_writes_to_output_file_and_keeps_stdout_quiet() {
    let dir = TestDir::new("xml-output");
    let input = basic_abc();
    let output_path = dir.path().join("basic.musicxml");
    let output = run_croma([
        os("xml"),
        input.as_os_str(),
        os("-o"),
        output_path.as_os_str(),
    ]);

    assert_success(&output);
    assert!(stdout(&output).is_empty());
    let written = read_file(&output_path);
    assert!(written.contains("<score-partwise version=\"4.0\">"));
    assert!(written.contains("<part-name>Scale</part-name>"));
}

#[test]
fn check_accepts_basic_abc() {
    let input = basic_abc();
    let output = run_croma([os("check"), input.as_os_str()]);

    assert_success(&output);
    assert!(stdout(&output).is_empty());
    assert!(stderr(&output).is_empty());
}

#[test]
fn dump_commands_emit_debug_output() {
    let cases = [
        ("tokens", "SurfaceToken"),
        ("tree", "LineMap"),
        ("score", "Score"),
    ];

    for (kind, expected) in cases {
        let input = basic_abc();
        let output = run_croma([os("dump"), OsStr::new(kind), input.as_os_str()]);

        assert_success(&output);
        assert!(stdout(&output).contains(expected));
    }
}

#[test]
fn dump_abc_roundtrips_a_simple_tune() {
    let dir = TestDir::new("dump-abc");
    let file = dir.write("t.abc", "X:1\nM:4/4\nL:1/8\nK:C\nCDEF GABc |\n");
    let output = run_croma([os("dump"), os("abc"), file.as_os_str()]);
    assert_success(&output);
    let out = stdout(&output);
    assert!(out.contains("K:C"), "missing key header in: {out:?}");
    // The writer emits canonical, fully-spaced notes (beaming is not carried by
    // the `Score` model), so the body is `C D E F ...`, not `CDEF`.
    assert!(out.contains("C D E F"), "missing note body in: {out:?}");
}

#[test]
fn json_diagnostics_are_parseable_when_diagnostics_exist() {
    let dir = TestDir::new("json-diagnostics");
    let file = dir.write("missing-key.abc", "X:1\nT:No Key\n");
    let output = run_croma([
        os("check"),
        os("--diagnostics"),
        os("json"),
        file.as_os_str(),
    ]);

    assert_failure(&output);
    let diagnostics = json_diagnostics(&output);
    assert_eq!(diagnostics[0]["code"], json!("abc.file.missing_k"));
    assert_eq!(diagnostics[0]["severity"], json!("error"));
    assert_eq!(diagnostics[0]["span"], json!({ "start": 13, "end": 13 }));
    assert_eq!(diagnostics[0]["snippet"]["marker"], json!("^"));
}

#[test]
fn missing_file_exits_nonzero_with_clear_error() {
    let path = workspace_root().join("does-not-exist.abc");
    let output = run_croma([os("check"), path.as_os_str()]);

    assert_failure(&output);
    let stderr = stderr(&output);
    assert!(stderr.contains("failed to read"));
    assert!(stderr.contains("does-not-exist.abc"));
}

#[test]
fn invalid_command_exits_nonzero_and_prints_usage() {
    let output = run_croma([os("nope")]);

    assert_failure(&output);
    let stderr = stderr(&output);
    // Wording updated for clap: the hand-rolled parser said "unknown command
    // `nope`" / "usage: croma"; clap emits "unrecognized subcommand 'nope'" and
    // a "Usage:" line. Behavior preserved: non-zero exit plus usage on stderr.
    assert!(stderr.contains("unrecognized subcommand 'nope'"));
    assert!(stderr.contains("Usage: croma"));
}

#[test]
fn invalid_option_combination_exits_nonzero() {
    let input = basic_abc();
    let output = run_croma([
        os("check"),
        os("--strict"),
        os("--loose"),
        input.as_os_str(),
    ]);

    assert_failure(&output);
    // Wording updated for clap: conflicting parse-mode flags are now enforced by
    // a clap ArgGroup, which reports "cannot be used with". Behavior preserved:
    // non-zero exit when more than one of --strict/--loose/--recover is given.
    assert!(stderr(&output).contains("cannot be used with"));
}

#[test]
fn invalid_abc_check_reports_code_span_and_snippet() {
    let dir = TestDir::new("invalid-abc");
    let file = dir.write("missing-key.abc", "X:1\nT:No Key\n");
    let output = run_croma([os("check"), file.as_os_str()]);

    assert_failure(&output);
    let stderr = stderr(&output);
    assert!(stderr.contains("error[abc.file.missing_k]"));
    assert!(stderr.contains("byte span 13..13"));
    assert!(stderr.contains("  | ^"));
}

#[test]
fn warnings_as_errors_turns_warning_only_input_into_failure() {
    let dir = TestDir::new("warnings-as-errors");
    let file = dir.write("warning.abc", "X:1\nT:Warn\nJ:ignored\nK:C\nC\n");

    let warning_only = run_croma([os("check"), file.as_os_str()]);
    assert_success(&warning_only);
    assert!(stderr(&warning_only).contains("warning[abc.field.unknown]"));

    let warnings_as_errors = run_croma([os("check"), os("--warnings-as-errors"), file.as_os_str()]);
    assert_failure(&warnings_as_errors);
    assert!(stderr(&warnings_as_errors).contains("warning[abc.field.unknown]"));
}

#[test]
fn croma_carrier_warnings_can_be_silenced_from_cli() {
    let dir = TestDir::new("silence-croma-carrier-warnings");
    let file = dir.write("carrier.abc", "X:1\nK:C\n[I:croma-future value]C\n");

    let warnings_as_errors = run_croma([os("check"), os("--warnings-as-errors"), file.as_os_str()]);
    assert_failure(&warnings_as_errors);
    assert!(stderr(&warnings_as_errors).contains("warning[abc.field.inline_ignored]"));

    let silenced = run_croma([
        os("check"),
        os("--warnings-as-errors"),
        os("--silence-croma-carrier-warnings"),
        file.as_os_str(),
    ]);
    assert_success(&silenced);
    assert!(stderr(&silenced).is_empty());
}

#[test]
fn fmt_writes_canonical_formatting_to_stdout() {
    let dir = TestDir::new("fmt-stdout");
    let file = dir.write("unformatted.abc", "X:1\nK:C\nC   D  |\n");
    let output = run_croma([os("fmt"), file.as_os_str()]);

    assert_success(&output);
    assert!(stdout(&output).contains("C D |"));
    assert!(stderr(&output).is_empty());
}

#[test]
fn fmt_check_exits_zero_when_already_formatted() {
    let dir = TestDir::new("fmt-check-clean");
    let file = dir.write("formatted.abc", "X:1\nK:C\nC D |\n");
    let output = run_croma([os("fmt"), os("--check"), file.as_os_str()]);

    assert_success(&output);
    assert!(stdout(&output).is_empty());
    assert!(stderr(&output).is_empty());
}

#[test]
fn fmt_check_exits_one_and_reports_when_unformatted() {
    let dir = TestDir::new("fmt-check-dirty");
    let file = dir.write("unformatted.abc", "X:1\nK:C\nC   D  |\n");
    let output = run_croma([os("fmt"), os("--check"), file.as_os_str()]);

    assert_failure(&output);
    assert!(stdout(&output).is_empty());
    assert!(stderr(&output).contains("would reformat:"));
    assert!(stderr(&output).contains("unformatted.abc"));
}

#[test]
fn fmt_write_updates_file_in_place() {
    let dir = TestDir::new("fmt-write");
    let file = dir.write("unformatted.abc", "X:1\nK:C\nC   D  |\n");
    let output = run_croma([os("fmt"), os("-w"), file.as_os_str()]);

    assert_success(&output);
    assert!(stdout(&output).is_empty());
    assert!(read_file(&file).contains("C D |"));
}

#[test]
fn fmt_auto_fix_applies_detached_length_and_reports_it() {
    let dir = TestDir::new("fmt-auto-fix");
    let file = dir.write("detached.abc", "X:1\nK:C\ng 2\n");
    let output = run_croma([os("fmt"), os("--auto-fix"), file.as_os_str()]);

    assert_success(&output);
    assert!(stdout(&output).contains("g2"));
    assert!(stderr(&output).contains("fixed"));
    assert!(stderr(&output).contains("detached-length"));
}

#[test]
fn fmt_check_and_write_together_is_a_usage_error() {
    let dir = TestDir::new("fmt-check-write");
    let file = dir.write("unformatted.abc", "X:1\nK:C\nC   D  |\n");
    let output = run_croma([os("fmt"), os("--check"), os("-w"), file.as_os_str()]);

    assert_failure(&output);
}

#[test]
fn xml_output_write_error_does_not_dump_partial_xml_to_stdout() {
    let input = basic_abc();
    let output = run_croma([
        os("xml"),
        input.as_os_str(),
        os("-o"),
        Path::new("/dev/null/out.musicxml").as_os_str(),
    ]);

    assert_failure(&output);
    assert!(stdout(&output).is_empty());
    assert!(stderr(&output).contains("failed to write"));
}

#[test]
fn json_diagnostics_escape_quotes_and_xml_like_text_in_messages() {
    let dir = TestDir::new("json-escaping");
    let file = dir.write(
        "quoted-message.abc",
        "X:1\nT:Quote\nI:weird\"<x> value\nK:C\nC\n",
    );
    let output = run_croma([os("check"), os("--diagnostics=json"), file.as_os_str()]);

    assert_success(&output);
    let diagnostics = json_diagnostics(&output);
    assert_eq!(
        diagnostics[0]["code"],
        json!("abc.field.unknown_instruction")
    );
    assert_eq!(
        diagnostics[0]["message"],
        json!("Unknown I: instruction `weird\"<x>` was ignored")
    );
}

fn run_croma<I, S>(args: I) -> Output
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    let mut command = Command::new(env!("CARGO_BIN_EXE_croma"));
    command.args(args);
    command.current_dir(workspace_root());
    command_output(command)
}

fn command_output(mut command: Command) -> Output {
    match command.output() {
        Ok(output) => output,
        Err(error) => panic!("failed to execute command: {error}"),
    }
}

fn workspace_root() -> PathBuf {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let Some(workspace_root) = manifest_dir.parent().and_then(Path::parent) else {
        panic!("failed to resolve workspace root from CARGO_MANIFEST_DIR");
    };
    workspace_root.to_path_buf()
}

fn basic_abc() -> PathBuf {
    workspace_root().join("examples/basic.abc")
}

fn os(value: &str) -> &OsStr {
    OsStr::new(value)
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn assert_success(output: &Output) {
    assert!(
        output.status.success(),
        "expected success\nstdout:\n{}\nstderr:\n{}",
        stdout(output),
        stderr(output)
    );
}

fn assert_failure(output: &Output) {
    assert!(
        !output.status.success(),
        "expected failure\nstdout:\n{}\nstderr:\n{}",
        stdout(output),
        stderr(output)
    );
}

fn json_diagnostics(output: &Output) -> Value {
    match serde_json::from_slice(&output.stderr) {
        Ok(value) => value,
        Err(error) => panic!("failed to parse stderr as JSON diagnostics: {error}"),
    }
}

fn read_file(path: &Path) -> String {
    match fs::read_to_string(path) {
        Ok(content) => content,
        Err(error) => panic!("failed to read {}: {error}", path.display()),
    }
}

struct TestDir {
    path: PathBuf,
}

impl TestDir {
    fn new(name: &str) -> Self {
        let id = NEXT_TEST_DIR.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("croma-cli-{name}-{}-{id}", std::process::id()));
        if let Err(error) = fs::create_dir_all(&path) {
            panic!("failed to create {}: {error}", path.display());
        }
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }

    fn write(&self, name: &str, content: &str) -> PathBuf {
        let path = self.path.join(name);
        if let Err(error) = fs::write(&path, content) {
            panic!("failed to write {}: {error}", path.display());
        }
        path
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ignored = fs::remove_dir_all(&self.path);
    }
}
