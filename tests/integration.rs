//! Integration tests: run the real binary against fixture logs.

use std::fs;
use std::process::Command;

fn sample_log() -> String {
    let dir = env!("CARGO_MANIFEST_DIR");
    fs::read_to_string(format!("{}/sample_logs/access.log", dir)).expect("sample log must exist")
}

fn run_bin(args: &[&str]) -> (String, String, i32) {
    let out = Command::new(env!("CARGO_BIN_EXE_loglens"))
        .args(args)
        .output()
        .expect("binary must run");
    (
        String::from_utf8_lossy(&out.stdout).to_string(),
        String::from_utf8_lossy(&out.stderr).to_string(),
        out.status.code().unwrap_or(-1),
    )
}

fn write_temp_log(name: &str, content: &str) -> String {
    let dir = env!("CARGO_MANIFEST_DIR");
    let path = format!("{}/target/test_logs/{}", dir, name);
    fs::create_dir_all(format!("{}/target/test_logs", dir)).unwrap();
    fs::write(&path, content).unwrap();
    path
}

#[test]
fn text_report_on_sample_log() {
    let path = write_temp_log("it_text.log", &sample_log());
    let (stdout, stderr, code) = run_bin(&[&path]);
    assert_eq!(code, 0, "stderr: {}", stderr);
    assert!(stdout.contains("Lines: 32 total"));
    assert!(stdout.contains("malformed"));
    assert!(stdout.contains("Top URLs:"));
    assert!(stdout.contains("/index.html"));
    assert!(stdout.contains("combined error rate"));
    assert!(stdout.contains("Slowest requests:"));
}

#[test]
fn json_report_on_sample_log() {
    let path = write_temp_log("it_json.log", &sample_log());
    let (stdout, stderr, code) = run_bin(&["--json", &path]);
    assert_eq!(code, 0, "stderr: {}", stderr);
    assert!(stdout.starts_with('{'));
    assert!(stdout.trim_end().ends_with('}'));
    assert!(stdout.contains("\"total_lines\": 32"));
    assert!(stdout.contains("\"malformed\": 4"));
    assert!(stdout.contains("\"top_urls\": ["));
    assert!(stdout.contains("\"slowest\": ["));
    assert!(stdout.contains("\"response_ms\": 9800"));
}

#[test]
fn malformed_lines_are_skipped_not_fatal() {
    let content = "garbage\n\n127.0.0.1 - - [t] \"GET /ok HTTP/1.1\" 200 10 5\n\"x\n";
    let path = write_temp_log("it_malformed.log", content);
    let (stdout, stderr, code) = run_bin(&[&path]);
    assert_eq!(code, 0, "stderr: {}", stderr);
    assert!(stdout.contains("1 parsed"));
    assert!(stdout.contains("3 malformed"));
}

#[test]
fn missing_file_fails_gracefully() {
    let (stdout, stderr, code) = run_bin(&["does_not_exist.log"]);
    assert_ne!(code, 0);
    assert!(stdout.is_empty());
    assert!(stderr.contains("cannot open"));
}

#[test]
fn no_args_prints_usage_and_fails() {
    let (_, stderr, code) = run_bin(&[]);
    assert_ne!(code, 0);
    assert!(stderr.contains("USAGE"));
}

#[test]
fn help_flag_succeeds() {
    let (stdout, _, code) = run_bin(&["--help"]);
    assert_eq!(code, 0);
    assert!(stdout.contains("USAGE"));
}

#[test]
fn empty_file_reports_zeroes() {
    let path = write_temp_log("it_empty.log", "");
    let (stdout, stderr, code) = run_bin(&[&path]);
    assert_eq!(code, 0, "stderr: {}", stderr);
    assert!(stdout.contains("0 total"));
    assert!(stdout.contains("(no valid lines)"));
}
