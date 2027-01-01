# loglens

A small Rust CLI that reads a web server log in **Common Log Format** (with an
optional response time in milliseconds appended at the end of each line) and
reports:

- the **top 10 URLs** by request count
- the **4xx / 5xx error rate**
- the **5 slowest requests** (when response times are present)

Malformed lines are skipped and counted — the tool never panics on bad input.

## Usage

```text
loglens [OPTIONS] <LOGFILE>

Arguments:
  <LOGFILE>  Path to the log file to analyze

Options:
  --json  Print the report as JSON instead of human-readable text
  -h, --help  Print help
```

Example:

```console
$ loglens sample_logs/access.log
```

## Log format

Each line is standard CLF:

```text
203.0.113.10 - - [12/Mar/2025:08:01:02 +0000] "GET /index.html HTTP/1.1" 200 3421 45
```

The trailing `45` is an optional response time in milliseconds. Lines without
it are still parsed; `response_ms` is simply `null` in JSON output.

## Example output

Real run against `sample_logs/access.log` (fake data, RFC 5737 documentation
IPs):

```console
$ loglens sample_logs/access.log
Lines: 32 total, 28 parsed, 4 malformed (skipped)

Top URLs:
   1. /index.html — 5 requests
   2. /api/orders — 4 requests
   3. /api/users — 4 requests
   4. /admin — 3 requests
   5. /about — 2 requests
   6. /products — 2 requests
   7. /style.css — 2 requests
   8. /api/health — 1 requests
   9. /api/orders/42 — 1 requests
  10. /api/users/1 — 1 requests

Errors: 6 4xx (21.4%), 4 5xx (14.3%), combined error rate 35.7%

Slowest requests:
  GET /api/orders -> 502 in 9800 ms
  GET /api/orders -> 500 in 4210 ms
  GET /api/orders -> 500 in 3980 ms
  GET /api/users/1 -> 500 in 1500 ms
  POST /api/orders -> 201 in 655 ms
```

With `--json`:

```console
$ loglens --json sample_logs/access.log
{
  "total_lines": 32,
  "parsed": 28,
  "malformed": 4,
  "top_urls": [
    { "path": "/index.html", "count": 5 },
    { "path": "/api/orders", "count": 4 },
    { "path": "/api/users", "count": 4 },
    { "path": "/admin", "count": 3 },
    { "path": "/about", "count": 2 },
    { "path": "/products", "count": 2 },
    { "path": "/style.css", "count": 2 },
    { "path": "/api/health", "count": 1 },
    { "path": "/api/orders/42", "count": 1 },
    { "path": "/api/users/1", "count": 1 }
  ],
  "count_4xx": 6,
  "count_5xx": 4,
  "error_rate_pct": 35.71,
  "slowest": [
    { "method": "GET", "path": "/api/orders", "status": 502, "response_ms": 9800 },
    { "method": "GET", "path": "/api/orders", "status": 500, "response_ms": 4210 },
    { "method": "GET", "path": "/api/orders", "status": 500, "response_ms": 3980 },
    { "method": "GET", "path": "/api/users/1", "status": 500, "response_ms": 1500 },
    { "method": "POST", "path": "/api/orders", "status": 201, "response_ms": 655 }
  ]
}
```

Exit codes: `0` on success, `2` on usage or I/O errors (missing file, etc.).

## Building and testing

```console
cargo build --release
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

## Built with

Built with Qwen4 35B-A3B running locally through AnviLLM.
Human help: TODO

Hardware the model ran on (verified via system query, not measured by the tool):

- CPU: AMD Ryzen 7 4800H with Radeon Graphics
- RAM: 32 GB
- GPU: NVIDIA GeForce GTX 1660 Ti (4 GB VRAM) + AMD Radeon integrated graphics
- Quantization: TODO (not measurable from inside the session — fill in from your runner config)
- Tokens/sec: TODO (fill in from your runner's benchmark)
