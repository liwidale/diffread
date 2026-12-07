use sha2::{Digest, Sha256};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineNumberStyle {
    None,
    Arrow,
    Tab,
    Pipe,
    Colon,
}

#[derive(Debug, Clone)]
pub struct NormalizedRead {
    pub lines: Vec<String>,
    pub start_line: usize,
    pub end_line: usize,
    pub raw_bytes: usize,
    pub sha256_short: String,
    pub is_binary: bool,
    pub style: LineNumberStyle,
}

impl NormalizedRead {
    pub fn line_count(&self) -> usize {
        self.lines.len()
    }

    pub fn clean_text(&self) -> String {
        self.lines.join("\n")
    }
}

pub fn normalize_file_output(raw: &str, hint_offset: Option<usize>) -> NormalizedRead {
    let raw_bytes = raw.len();
    if looks_binary(raw) {
        return NormalizedRead {
            lines: Vec::new(),
            start_line: hint_offset.unwrap_or(1).max(1),
            end_line: hint_offset.unwrap_or(1).max(1),
            raw_bytes,
            sha256_short: short_sha256(raw.as_bytes()),
            is_binary: true,
            style: LineNumberStyle::None,
        };
    }

    let raw_lines: Vec<&str> = raw
        .split('\n')
        .map(|l| l.strip_suffix('\r').unwrap_or(l))
        .collect();

    let (lines, start_line, style) = if let Some(stripped) = try_strip_line_numbers(&raw_lines) {
        stripped
    } else {
        let owned = raw_lines.iter().map(|s| (*s).to_string()).collect();
        (
            owned,
            hint_offset.unwrap_or(1).max(1),
            LineNumberStyle::None,
        )
    };

    let end_line = if lines.is_empty() {
        start_line
    } else {
        start_line + lines.len() - 1
    };

    let joined = lines.join("\n");
    let sha256_short = short_sha256(joined.as_bytes());

    NormalizedRead {
        lines,
        start_line,
        end_line,
        raw_bytes,
        sha256_short,
        is_binary: false,
        style,
    }
}

pub fn short_sha256(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let digest = hasher.finalize();
    hex::encode(&digest[..4])
}

pub fn estimate_tokens(text: &str) -> usize {
    if text.is_empty() {
        return 0;
    }
    // Byte-to-token ratio for code averages ~3.6 chars per token across BPE tokenizers.
    text.len().div_ceil(4)
}

fn looks_binary(raw: &str) -> bool {
    if raw.starts_with("data:image/") || raw.starts_with("data:application/octet-stream") {
        return true;
    }
    let nul_or_ctrl = raw
        .as_bytes()
        .iter()
        .take(4096)
        .filter(|&&b| b == 0 || (b < 0x09) || (0x0E..0x20).contains(&b))
        .count();
    nul_or_ctrl > 8
}

fn try_strip_line_numbers(raw_lines: &[&str]) -> Option<(Vec<String>, usize, LineNumberStyle)> {
    let non_empty: Vec<&str> = raw_lines
        .iter()
        .copied()
        .filter(|l| !l.trim().is_empty())
        .collect();
    if non_empty.len() < 3 {
        return None;
    }

    let styles = [
        LineNumberStyle::Arrow,
        LineNumberStyle::Tab,
        LineNumberStyle::Pipe,
        LineNumberStyle::Colon,
    ];

    for style in styles {
        let mut parsed_nums = Vec::with_capacity(raw_lines.len());
        let mut stripped_lines = Vec::with_capacity(raw_lines.len());
        let mut matched = 0usize;
        let mut sequential = 0usize;
        let mut prev_num: Option<usize> = None;

        for (idx, line) in raw_lines.iter().enumerate() {
            if idx + 1 == raw_lines.len() && line.is_empty() {
                continue;
            }
            if let Some((num, rest)) = strip_line_prefix(line, style) {
                matched += 1;
                if let Some(prev) = prev_num
                    && num == prev + 1
                {
                    sequential += 1;
                }
                prev_num = Some(num);
                parsed_nums.push(num);
                stripped_lines.push(rest.to_string());
            } else {
                // System reminder trailers appended by agents break line-number sequence.
                if line.starts_with("<system-reminder>") || line.starts_with("[") {
                    break;
                }
                stripped_lines.push((*line).to_string());
            }
        }

        let total_checked = stripped_lines.len().max(1);
        let match_ratio = matched as f64 / total_checked as f64;
        let seq_ratio = if matched > 1 {
            sequential as f64 / (matched - 1) as f64
        } else {
            0.0
        };

        // Colon style requires near-100% monotonicity to avoid stripping YAML or JSON keys.
        let required_seq = match style {
            LineNumberStyle::Colon => 0.95,
            _ => 0.85,
        };

        if match_ratio >= 0.85 && seq_ratio >= required_seq && !parsed_nums.is_empty() {
            return Some((stripped_lines, parsed_nums[0].max(1), style));
        }
    }

    None
}

fn strip_line_prefix(line: &str, style: LineNumberStyle) -> Option<(usize, &str)> {
    let trimmed = line.trim_start_matches(' ');
    let digit_len = trimmed.bytes().take_while(|b| b.is_ascii_digit()).count();
    if digit_len == 0 || digit_len > 7 {
        return None;
    }
    let num: usize = trimmed[..digit_len].parse().ok()?;
    let after = &trimmed[digit_len..];

    match style {
        LineNumberStyle::Arrow => {
            let rest = after.strip_prefix('\u{2192}')?;
            Some((num, rest))
        }
        LineNumberStyle::Tab => {
            let rest = after.strip_prefix('\t')?;
            Some((num, rest))
        }
        LineNumberStyle::Pipe => {
            let after_ws = after.trim_start_matches(' ');
            let rest = after_ws.strip_prefix('|')?;
            let rest = rest.strip_prefix(' ').unwrap_or(rest);
            Some((num, rest))
        }
        LineNumberStyle::Colon => {
            let rest = after.strip_prefix(": ")?;
            Some((num, rest))
        }
        LineNumberStyle::None => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_claude_arrow_line_numbers() {
        let input = "     1\u{2192}use std::io;\n     2\u{2192}fn main() {\n     3\u{2192}    println!(\"ok\");\n     4\u{2192}}\n";
        let norm = normalize_file_output(input, None);
        assert_eq!(norm.style, LineNumberStyle::Arrow);
        assert_eq!(norm.start_line, 1);
        assert_eq!(norm.end_line, 4);
        assert_eq!(norm.lines[0], "use std::io;");
        assert_eq!(norm.lines[3], "}");
    }

    #[test]
    fn preserves_plain_yaml_without_false_colon_strip() {
        let input = "1: foo\n2: bar\nname: test\nvalue: 42\n";
        let norm = normalize_file_output(input, None);
        assert_eq!(norm.style, LineNumberStyle::None);
        assert_eq!(norm.lines[0], "1: foo");
    }

    #[test]
    fn strips_pipe_line_numbers_with_offset() {
        let input = " 10 | let a = 1;\n 11 | let b = 2;\n 12 | let c = 3;\n";
        let norm = normalize_file_output(input, None);
        assert_eq!(norm.style, LineNumberStyle::Pipe);
        assert_eq!(norm.start_line, 10);
        assert_eq!(norm.end_line, 12);
        assert_eq!(norm.lines[1], "let b = 2;");
    }
}
