//! loglens: parse Common Log Format web server logs (with optional
//! trailing response time in ms) and report top URLs, error rates
//! and the slowest requests.

use std::collections::HashMap;

/// One successfully parsed log line.
#[derive(Debug, Clone, PartialEq)]
pub struct LogLine {
    pub ip: String,
    pub method: String,
    pub path: String,
    pub status: u16,
    pub bytes: u64,
    /// Optional response time in milliseconds (trailing number on the line).
    pub response_ms: Option<u64>,
}

/// Aggregate report over a whole log file.
#[derive(Debug, Clone, PartialEq)]
pub struct Stats {
    pub total_lines: usize,
    pub parsed: usize,
    pub malformed: usize,
    /// Top URLs by request count (max 10), sorted by count desc, path asc.
    pub top_urls: Vec<(String, u64)>,
    pub count_4xx: u64,
    pub count_5xx: u64,
    /// (4xx + 5xx) / parsed, in percent. 0.0 when nothing parsed.
    pub error_rate_pct: f64,
    /// Slowest requests (max 5) by response time, desc; ties by path asc.
    pub slowest: Vec<LogLine>,
}

/// Parse a single Common Log Format line.
///
/// Expected shape:
/// `IP ident user [date] "METHOD PATH PROTO" STATUS BYTES [MS]`
///
/// The trailing response time in ms is optional. Returns `None` for any
/// malformed line (never panics).
pub fn parse_line(line: &str) -> Option<LogLine> {
    let line = line.trim();
    if line.is_empty() {
        return None;
    }

    // Everything between the first and last double quote is the request.
    let first_q = line.find('"')?;
    let last_q = line.rfind('"')?;
    if last_q <= first_q {
        return None;
    }

    // Head part: "IP ident user [date]". We only need the first token (IP).
    let head = line[..first_q].trim();
    let ip = head.split_whitespace().next()?;
    if ip.is_empty() {
        return None;
    }

    // Request part: METHOD PATH PROTO
    let request = &line[first_q + 1..last_q];
    let mut req_parts = request.split_whitespace();
    let method = req_parts.next()?.to_string();
    let path = req_parts.next()?.to_string();
    if method.is_empty() || path.is_empty() {
        return None;
    }

    // Tail part: STATUS BYTES [MS]
    let tail = line[last_q + 1..].trim();
    let mut tail_parts = tail.split_whitespace();
    let status: u16 = tail_parts.next()?.parse().ok()?;
    if !(100..=599).contains(&status) {
        return None;
    }
    let bytes_raw = tail_parts.next()?;
    let bytes: u64 = if bytes_raw == "-" {
        0
    } else {
        bytes_raw.parse().ok()?
    };
    let response_ms = tail_parts.next().and_then(|ms| ms.parse::<u64>().ok());

    Some(LogLine {
        ip: ip.to_string(),
        method,
        path,
        status,
        bytes,
        response_ms,
    })
}

/// Parse every line of a log, returning stats. Malformed lines are skipped
/// and counted; the function never panics.
pub fn analyze(lines: impl Iterator<Item = String>) -> Stats {
    let mut total_lines = 0usize;
    let mut malformed = 0usize;
    let mut counts: HashMap<String, u64> = HashMap::new();
    let mut parsed_lines: Vec<LogLine> = Vec::new();
    let mut count_4xx = 0u64;
    let mut count_5xx = 0u64;

    for line in lines {
        total_lines += 1;
        match parse_line(&line) {
            Some(entry) => {
                parsed_lines.push(entry.clone());
                *counts.entry(entry.path.clone()).or_insert(0) += 1;
                match entry.status {
                    400..=499 => count_4xx += 1,
                    500..=599 => count_5xx += 1,
                    _ => {}
                }
            }
            None => malformed += 1,
        }
    }

    let parsed = parsed_lines.len();

    let mut top_urls: Vec<(String, u64)> = counts.into_iter().collect();
    top_urls.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    top_urls.truncate(10);

    let mut slowest = parsed_lines
        .into_iter()
        .filter(|e| e.response_ms.is_some())
        .collect::<Vec<_>>();
    slowest.sort_by(|a, b| {
        b.response_ms
            .cmp(&a.response_ms)
            .then_with(|| a.path.cmp(&b.path))
    });
    slowest.truncate(5);

    let error_rate_pct = if parsed == 0 {
        0.0
    } else {
        (count_4xx + count_5xx) as f64 * 100.0 / parsed as f64
    };

    Stats {
        total_lines,
        parsed,
        malformed,
        top_urls,
        count_4xx,
        count_5xx,
        error_rate_pct,
        slowest,
    }
}

/// Escape a string for JSON output (RFC 8259 basics).
pub fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out
}

/// Render stats as machine-readable JSON.
pub fn stats_to_json(stats: &Stats) -> String {
    let mut out = String::new();
    out.push_str("{\n");
    out.push_str(&format!("  \"total_lines\": {},\n", stats.total_lines));
    out.push_str(&format!("  \"parsed\": {},\n", stats.parsed));
    out.push_str(&format!("  \"malformed\": {},\n", stats.malformed));

    out.push_str("  \"top_urls\": [\n");
    for (i, (path, count)) in stats.top_urls.iter().enumerate() {
        out.push_str(&format!(
            "    {{ \"path\": \"{}\", \"count\": {} }}{}\n",
            json_escape(path),
            count,
            if i + 1 < stats.top_urls.len() {
                ","
            } else {
                ""
            }
        ));
    }
    out.push_str("  ],\n");

    out.push_str(&format!("  \"count_4xx\": {},\n", stats.count_4xx));
    out.push_str(&format!("  \"count_5xx\": {},\n", stats.count_5xx));
    out.push_str(&format!(
        "  \"error_rate_pct\": {:.2},\n",
        stats.error_rate_pct
    ));

    out.push_str("  \"slowest\": [\n");
    for (i, e) in stats.slowest.iter().enumerate() {
        out.push_str(&format!(
            "    {{ \"method\": \"{}\", \"path\": \"{}\", \"status\": {}, \"response_ms\": {} }}{}\n",
            json_escape(&e.method),
            json_escape(&e.path),
            e.status,
            e.response_ms.unwrap_or(0),
            if i + 1 < stats.slowest.len() { "," } else { "" }
        ));
    }
    out.push_str("  ]\n");
    out.push_str("}\n");
    out
}

/// Render stats as human-readable text.
pub fn stats_to_text(stats: &Stats) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "Lines: {} total, {} parsed, {} malformed (skipped)\n",
        stats.total_lines, stats.parsed, stats.malformed
    ));

    out.push_str("\nTop URLs:\n");
    if stats.top_urls.is_empty() {
        out.push_str("  (no valid lines)\n");
    }
    for (i, (path, count)) in stats.top_urls.iter().enumerate() {
        out.push_str(&format!("  {:>2}. {} — {} requests\n", i + 1, path, count));
    }

    let parsed = stats.parsed.max(1) as f64;
    out.push_str(&format!(
        "\nErrors: {} 4xx ({:.1}%), {} 5xx ({:.1}%), combined error rate {:.1}%\n",
        stats.count_4xx,
        stats.count_4xx as f64 * 100.0 / parsed,
        stats.count_5xx,
        stats.count_5xx as f64 * 100.0 / parsed,
        stats.error_rate_pct
    ));

    out.push_str("\nSlowest requests:\n");
    if stats.slowest.is_empty() {
        out.push_str("  (no response times found)\n");
    }
    for e in &stats.slowest {
        out.push_str(&format!(
            "  {} {} -> {} in {} ms\n",
            e.method,
            e.path,
            e.status,
            e.response_ms.unwrap_or(0)
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_valid_line_without_response_time() {
        let line =
            r#"127.0.0.1 - frank [10/Oct/2023:13:55:36 -0700] "GET /index.html HTTP/1.1" 200 2326"#;
        let e = parse_line(line).expect("valid line");
        assert_eq!(e.ip, "127.0.0.1");
        assert_eq!(e.method, "GET");
        assert_eq!(e.path, "/index.html");
        assert_eq!(e.status, 200);
        assert_eq!(e.bytes, 2326);
        assert_eq!(e.response_ms, None);
    }

    #[test]
    fn parses_valid_line_with_response_time() {
        let line =
            r#"10.0.0.7 - - [01/Jan/2024:00:00:01 +0000] "POST /api/orders HTTP/1.1" 500 512 4210"#;
        let e = parse_line(line).expect("valid line");
        assert_eq!(e.method, "POST");
        assert_eq!(e.path, "/api/orders");
        assert_eq!(e.status, 500);
        assert_eq!(e.response_ms, Some(4210));
    }

    #[test]
    fn parses_dash_bytes_as_zero() {
        let line = r#"10.0.0.1 - - [01/Jan/2024:00:00:00 +0000] "HEAD /ping HTTP/1.1" 200 -"#;
        let e = parse_line(line).expect("valid line");
        assert_eq!(e.bytes, 0);
    }

    #[test]
    fn rejects_garbage() {
        assert!(parse_line("this is not a log line").is_none());
    }

    #[test]
    fn rejects_missing_quotes() {
        assert!(parse_line("127.0.0.1 - - [10/Oct/2023] GET /index.html 200 100").is_none());
    }

    #[test]
    fn rejects_invalid_status() {
        let line = r#"127.0.0.1 - - [10/Oct/2023:13:55:36 -0700] "GET / HTTP/1.1" abc 100"#;
        assert!(parse_line(line).is_none());
        let line2 = r#"127.0.0.1 - - [10/Oct/2023:13:55:36 -0700] "GET / HTTP/1.1" 999 100"#;
        assert!(parse_line(line2).is_none());
    }

    #[test]
    fn rejects_empty_and_whitespace() {
        assert!(parse_line("").is_none());
        assert!(parse_line("   ").is_none());
    }

    #[test]
    fn analyze_counts_and_rates() {
        let lines = vec![
            r#"1.1.1.1 - - [t] "GET /a HTTP/1.1" 200 10 100"#.to_string(),
            r#"1.1.1.1 - - [t] "GET /a HTTP/1.1" 200 10 200"#.to_string(),
            r#"1.1.1.1 - - [t] "GET /b HTTP/1.1" 404 10 50"#.to_string(),
            r#"1.1.1.1 - - [t] "GET /c HTTP/1.1" 500 10 900"#.to_string(),
            "garbage".to_string(),
        ];
        let s = analyze(lines.into_iter());
        assert_eq!(s.total_lines, 5);
        assert_eq!(s.parsed, 4);
        assert_eq!(s.malformed, 1);
        assert_eq!(s.count_4xx, 1);
        assert_eq!(s.count_5xx, 1);
        assert!((s.error_rate_pct - 50.0).abs() < 1e-9);
        assert_eq!(s.top_urls[0], ("/a".to_string(), 2));
    }

    #[test]
    fn analyze_empty_input() {
        let s = analyze(Vec::<String>::new().into_iter());
        assert_eq!(s.parsed, 0);
        assert_eq!(s.error_rate_pct, 0.0);
        assert!(s.top_urls.is_empty());
        assert!(s.slowest.is_empty());
    }

    #[test]
    fn slowest_is_sorted_and_capped() {
        let lines: Vec<String> = (1..=8)
            .map(|i| {
                format!(
                    r#"1.1.1.1 - - [t] "GET /p{} HTTP/1.1" 200 10 {}"#,
                    i,
                    i * 100
                )
            })
            .collect();
        let s = analyze(lines.into_iter());
        assert_eq!(s.slowest.len(), 5);
        assert_eq!(s.slowest[0].response_ms, Some(800));
        assert_eq!(s.slowest[4].response_ms, Some(400));
    }

    #[test]
    fn json_escape_works() {
        assert_eq!(json_escape("a\"b\\c\nd"), "a\\\"b\\\\c\\nd");
        assert_eq!(json_escape("plain"), "plain");
    }

    #[test]
    fn json_output_is_valid_shape() {
        let s = analyze(vec!["garbage".to_string()].into_iter());
        let j = stats_to_json(&s);
        assert!(j.contains("\"malformed\": 1"));
        assert!(j.contains("\"top_urls\": []") || j.contains("\"top_urls\": [\n"));
    }
}
