use std::fs;
use std::io::{self, BufRead, BufReader, Write};
use std::process::ExitCode;

use loglens::{analyze, stats_to_json, stats_to_text};

const USAGE: &str = "\
loglens - top URLs, error rates and slowest requests from a web server log

USAGE:
    loglens [OPTIONS] <FILE>

OPTIONS:
    --json      Print machine-readable JSON instead of text
    -h, --help  Print this help

The log file uses Common Log Format, with an optional response time in
milliseconds as the last number on each line:

    IP ident user [date] \"METHOD PATH PROTO\" STATUS BYTES [MS]

Malformed lines are skipped and counted. Use \"-\" as FILE to read stdin.
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();

    let mut json = false;
    let mut file: Option<String> = None;
    for arg in &args {
        match arg.as_str() {
            "--json" => json = true,
            "-h" | "--help" => {
                print!("{}", USAGE);
                return ExitCode::SUCCESS;
            }
            other if other.starts_with('-') && other != "-" => {
                eprintln!("loglens: unknown option '{}'\n\n{}", other, USAGE);
                return ExitCode::FAILURE;
            }
            other => {
                if file.is_some() {
                    eprintln!("loglens: unexpected extra argument '{}'", other);
                    return ExitCode::FAILURE;
                }
                file = Some(other.to_string());
            }
        }
    }

    let Some(file) = file else {
        eprintln!("loglens: missing log file\n\n{}", USAGE);
        return ExitCode::FAILURE;
    };

    match run(&file, json) {
        Ok(()) => ExitCode::SUCCESS,
        Err(msg) => {
            eprintln!("loglens: {}", msg);
            ExitCode::FAILURE
        }
    }
}

fn run(file: &str, json: bool) -> Result<(), String> {
    let stats = if file == "-" {
        let stdin = io::stdin();
        analyze(stdin.lock().lines().map(|l| l.unwrap_or_default()))
    } else {
        let f = fs::File::open(file).map_err(|e| format!("cannot open '{}': {}", file, e))?;
        let reader = BufReader::new(f);
        analyze(reader.lines().map(|l| l.unwrap_or_default()))
    };

    let output = if json {
        stats_to_json(&stats)
    } else {
        stats_to_text(&stats)
    };

    let mut stdout = io::stdout();
    stdout
        .write_all(output.as_bytes())
        .map_err(|e| format!("write failed: {}", e))?;
    Ok(())
}
