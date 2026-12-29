#![cfg_attr(all(not(debug_assertions), feature = "desktop"), windows_subsystem = "windows")]

use serde::{Deserialize, Serialize};
use sverust::__private::axum::Json;
use sverust::__private::axum::routing::post;

#[derive(Deserialize)]
struct CalcRequest {
    expr: String,
}

#[derive(Serialize)]
struct CalcResponse {
    ok: bool,
    value: Option<f64>,
    error: Option<String>,
}

/// Tiny pure-Rust recursive-descent arithmetic parser (`+`, `-`, `*`, `/`, parentheses).
fn eval_expr(input: &str) -> Result<f64, String> {
    struct Parser<'a> {
        bytes: &'a [u8],
        pos: usize,
    }
    impl<'a> Parser<'a> {
        fn skip_ws(&mut self) {
            while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_whitespace() {
                self.pos += 1;
            }
        }
        fn parse_expr(&mut self) -> Result<f64, String> {
            let mut val = self.parse_term()?;
            loop {
                self.skip_ws();
                match self.bytes.get(self.pos) {
                    Some(b'+') => {
                        self.pos += 1;
                        val += self.parse_term()?;
                    }
                    Some(b'-') => {
                        self.pos += 1;
                        val -= self.parse_term()?;
                    }
                    _ => break,
                }
            }
            Ok(val)
        }
        fn parse_term(&mut self) -> Result<f64, String> {
            let mut val = self.parse_factor()?;
            loop {
                self.skip_ws();
                match self.bytes.get(self.pos) {
                    Some(b'*') => {
                        self.pos += 1;
                        val *= self.parse_factor()?;
                    }
                    Some(b'/') => {
                        self.pos += 1;
                        let denom = self.parse_factor()?;
                        if denom == 0.0 {
                            return Err("Division by zero".into());
                        }
                        val /= denom;
                    }
                    _ => break,
                }
            }
            Ok(val)
        }
        fn parse_factor(&mut self) -> Result<f64, String> {
            self.skip_ws();
            match self.bytes.get(self.pos) {
                Some(b'-') => {
                    self.pos += 1;
                    Ok(-self.parse_factor()?)
                }
                Some(b'+') => {
                    self.pos += 1;
                    self.parse_factor()
                }
                Some(b'(') => {
                    self.pos += 1;
                    let inner = self.parse_expr()?;
                    self.skip_ws();
                    if self.bytes.get(self.pos) != Some(&b')') {
                        return Err("Missing closing parenthesis".into());
                    }
                    self.pos += 1;
                    Ok(inner)
                }
                _ => {
                    let start = self.pos;
                    let mut seen_dot = false;
                    while let Some(&b) = self.bytes.get(self.pos) {
                        if b.is_ascii_digit() {
                            self.pos += 1;
                        } else if b == b'.' && !seen_dot {
                            seen_dot = true;
                            self.pos += 1;
                        } else {
                            break;
                        }
                    }
                    if self.pos == start {
                        return Err("Expected number".into());
                    }
                    let slice = std::str::from_utf8(&self.bytes[start..self.pos])
                        .map_err(|_| "Invalid UTF-8")?;
                    slice.parse::<f64>().map_err(|_| "Invalid number".into())
                }
            }
        }
    }

    let mut p = Parser {
        bytes: input.as_bytes(),
        pos: 0,
    };
    let val = p.parse_expr()?;
    p.skip_ws();
    if p.pos != p.bytes.len() {
        return Err("Unexpected trailing characters".into());
    }
    if !val.is_finite() {
        return Err("Result overflow".into());
    }
    Ok(val)
}

async fn api_eval(Json(req): Json<CalcRequest>) -> Json<CalcResponse> {
    match eval_expr(&req.expr) {
        Ok(value) => Json(CalcResponse {
            ok: true,
            value: Some(value),
            error: None,
        }),
        Err(err) => Json(CalcResponse {
            ok: false,
            value: None,
            error: Some(err),
        }),
    }
}

fn main() -> std::io::Result<()> {
    let app = sverust::app!()
        .with_security_headers()
        .with_health_check()
        .api("/api/eval", post(api_eval));

    #[cfg(feature = "desktop")]
    {
        return app.serve_desktop_with(
            sverust::DesktopOptions::new("Sverust Calculator")
                .size(360.0, 520.0)
                .min_size(320.0, 460.0)
                .background_color(14, 16, 21)
                .single_instance(true),
        );
    }

    #[cfg(not(feature = "desktop"))]
    app.serve()
}

#[cfg(test)]
mod tests {
    use super::eval_expr;

    #[test]
    fn evaluates_arithmetic() {
        assert_eq!(eval_expr("2 + 3 * (4 - 1)").unwrap(), 11.0);
        assert!(eval_expr("5 / 0").is_err());
    }
}
