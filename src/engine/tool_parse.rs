use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileReadTarget {
    pub path: String,
    pub offset: Option<usize>,
    pub limit: Option<usize>,
    pub source_tool: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileMutationTarget {
    pub path: String,
    pub source_tool: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToolCallKind {
    FileRead(FileReadTarget),
    FileMutation(FileMutationTarget),
    Other,
}

pub fn classify_tool_call(tool_name: &str, input: &Value) -> ToolCallKind {
    let lower = tool_name.trim().to_ascii_lowercase();

    if matches!(
        lower.as_str(),
        "str_replace_editor" | "str_replace_based_edit_tool"
    ) {
        let cmd = input
            .get("command")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if let Some(path) = extract_path(input) {
            if cmd == "view" {
                let (offset, limit) = extract_view_range(input);
                return ToolCallKind::FileRead(FileReadTarget {
                    path,
                    offset,
                    limit,
                    source_tool: tool_name.to_string(),
                });
            }
            return ToolCallKind::FileMutation(FileMutationTarget {
                path,
                source_tool: tool_name.to_string(),
            });
        }
        return ToolCallKind::Other;
    }

    if is_read_tool(&lower) {
        if let Some(path) = extract_path(input) {
            let (offset, limit) = extract_range(input);
            return ToolCallKind::FileRead(FileReadTarget {
                path,
                offset,
                limit,
                source_tool: tool_name.to_string(),
            });
        }
        return ToolCallKind::Other;
    }

    if is_mutation_tool(&lower) {
        if let Some(path) = extract_path(input) {
            return ToolCallKind::FileMutation(FileMutationTarget {
                path,
                source_tool: tool_name.to_string(),
            });
        }
        return ToolCallKind::Other;
    }

    if is_shell_tool(&lower)
        && let Some(cmd) = extract_shell_command(input)
        && let Some(target) = parse_safe_shell_read(&cmd, tool_name)
    {
        return ToolCallKind::FileRead(target);
    }

    ToolCallKind::Other
}

fn is_read_tool(lower: &str) -> bool {
    matches!(
        lower,
        "read"
            | "read_file"
            | "readfile"
            | "view_file"
            | "viewfile"
            | "file_read"
            | "fileread"
            | "get_file"
            | "get_file_contents"
            | "open_file"
            | "fs_read"
            | "cat_file"
            | "read_text_file"
            | "view"
    )
}

fn is_mutation_tool(lower: &str) -> bool {
    matches!(
        lower,
        "edit"
            | "multiedit"
            | "multi_edit"
            | "write"
            | "edit_file"
            | "editfile"
            | "write_file"
            | "writefile"
            | "write_to_file"
            | "replace_file_content"
            | "multi_replace_file_content"
            | "apply_patch"
            | "patch_file"
            | "create_file"
            | "replace_in_file"
            | "notebookedit"
    )
}

fn is_shell_tool(lower: &str) -> bool {
    matches!(
        lower,
        "bash"
            | "shell"
            | "shell_command"
            | "run_command"
            | "execute_command"
            | "exec_command"
            | "terminal"
            | "run_shell_command"
            | "local_shell"
    )
}

pub fn normalize_path(raw: &str) -> String {
    let trimmed = raw
        .trim()
        .trim_matches('"')
        .trim_matches('\'')
        .strip_prefix("file://")
        .unwrap_or(raw.trim().trim_matches('"').trim_matches('\''));
    trimmed.replace('\\', "/")
}

fn extract_path(input: &Value) -> Option<String> {
    let keys = [
        "file_path",
        "path",
        "Path",
        "AbsolutePath",
        "absolute_path",
        "target_file",
        "targetFile",
        "TargetFile",
        "filePath",
        "filename",
        "file",
        "uri",
    ];
    for key in keys {
        if let Some(s) = input.get(key).and_then(Value::as_str)
            && !s.trim().is_empty()
        {
            return Some(normalize_path(s));
        }
    }
    None
}

fn extract_view_range(input: &Value) -> (Option<usize>, Option<usize>) {
    if let Some(arr) = input.get("view_range").and_then(Value::as_array)
        && arr.len() == 2
        && let (Some(start), Some(end)) = (arr[0].as_i64(), arr[1].as_i64())
    {
        let offset = usize::try_from(start.max(1)).ok();
        let limit = if end > 0 && end >= start {
            usize::try_from(end - start + 1).ok()
        } else {
            None
        };
        return (offset, limit);
    }
    (None, None)
}

fn extract_range(input: &Value) -> (Option<usize>, Option<usize>) {
    let offset = first_usize(
        input,
        &[
            "offset",
            "start_line",
            "StartLine",
            "startLine",
            "line_offset",
            "from_line",
        ],
    );
    let direct_limit = first_usize(input, &["limit", "max_lines", "line_count", "num_lines"]);
    if direct_limit.is_some() {
        return (offset, direct_limit);
    }
    let end_line = first_usize(input, &["end_line", "EndLine", "endLine", "to_line"]);
    if let Some(end) = end_line {
        let start = offset.unwrap_or(1).max(1);
        if end >= start {
            return (Some(start), Some(end - start + 1));
        }
    }
    (offset, None)
}

fn first_usize(input: &Value, keys: &[&str]) -> Option<usize> {
    for key in keys {
        if let Some(n) = input.get(key).and_then(Value::as_u64) {
            return usize::try_from(n).ok();
        }
    }
    None
}

fn extract_shell_command(input: &Value) -> Option<String> {
    if let Some(s) = input
        .get("command")
        .or_else(|| input.get("cmd"))
        .or_else(|| input.get("CommandLine"))
        .and_then(Value::as_str)
    {
        return Some(s.to_string());
    }
    if let Some(arr) = input.get("command").and_then(Value::as_array) {
        let parts: Vec<&str> = arr.iter().filter_map(Value::as_str).collect();
        if !parts.is_empty() {
            if parts.len() >= 3
                && matches!(parts[0], "bash" | "sh" | "zsh" | "/bin/bash" | "/bin/sh")
                && parts[1] == "-lc"
            {
                return Some(parts[2].to_string());
            }
            return Some(parts.join(" "));
        }
    }
    None
}

fn parse_safe_shell_read(command: &str, tool_name: &str) -> Option<FileReadTarget> {
    let cmd = command.trim();
    if cmd.is_empty()
        || cmd.contains('\n')
        || cmd.contains('|')
        || cmd.contains(';')
        || cmd.contains('&')
        || cmd.contains('>')
        || cmd.contains('<')
        || cmd.contains('`')
        || cmd.contains("$(")
        || cmd.contains('*')
        || cmd.contains('?')
    {
        return None;
    }

    let tokens = split_simple_args(cmd)?;
    if tokens.len() < 2 {
        return None;
    }

    match tokens[0].as_str() {
        "cat" => {
            let mut files = Vec::new();
            for tok in &tokens[1..] {
                if tok == "-n" || tok == "-b" || tok == "--number" {
                    continue;
                }
                if tok.starts_with('-') {
                    return None;
                }
                files.push(tok.as_str());
            }
            if files.len() == 1 {
                return Some(FileReadTarget {
                    path: normalize_path(files[0]),
                    offset: Some(1),
                    limit: None,
                    source_tool: format!("{tool_name}:cat"),
                });
            }
            None
        }
        "nl" => {
            let mut files = Vec::new();
            let mut skip_next = false;
            for tok in &tokens[1..] {
                if skip_next {
                    skip_next = false;
                    continue;
                }
                if matches!(tok.as_str(), "-ba" | "-bt" | "-bn" | "-p") {
                    continue;
                }
                if matches!(tok.as_str(), "-w" | "-s" | "-v" | "-i") {
                    skip_next = true;
                    continue;
                }
                if tok.starts_with('-') {
                    return None;
                }
                files.push(tok.as_str());
            }
            if files.len() == 1 {
                return Some(FileReadTarget {
                    path: normalize_path(files[0]),
                    offset: Some(1),
                    limit: None,
                    source_tool: format!("{tool_name}:nl"),
                });
            }
            None
        }
        "head" => {
            if tokens.len() == 4 && tokens[1] == "-n" {
                let limit = tokens[2].parse::<usize>().ok()?;
                return Some(FileReadTarget {
                    path: normalize_path(&tokens[3]),
                    offset: Some(1),
                    limit: Some(limit),
                    source_tool: format!("{tool_name}:head"),
                });
            }
            if tokens.len() == 2 && !tokens[1].starts_with('-') {
                return Some(FileReadTarget {
                    path: normalize_path(&tokens[1]),
                    offset: Some(1),
                    limit: Some(10),
                    source_tool: format!("{tool_name}:head"),
                });
            }
            None
        }
        "sed" => {
            if tokens.len() == 4 && tokens[1] == "-n" {
                let expr = tokens[2].trim_matches('\'').trim_matches('"');
                let range_str = expr.strip_suffix('p')?;
                let (s, e) = range_str.split_once(',')?;
                let start = s.parse::<usize>().ok()?;
                let end = e.parse::<usize>().ok()?;
                if start >= 1 && end >= start {
                    return Some(FileReadTarget {
                        path: normalize_path(&tokens[3]),
                        offset: Some(start),
                        limit: Some(end - start + 1),
                        source_tool: format!("{tool_name}:sed"),
                    });
                }
            }
            None
        }
        _ => None,
    }
}

fn split_simple_args(cmd: &str) -> Option<Vec<String>> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;

    for ch in cmd.chars() {
        match quote {
            Some(q) if ch == q => quote = None,
            Some(_) => current.push(ch),
            None if ch == '\'' || ch == '"' => quote = Some(ch),
            None if ch.is_ascii_whitespace() => {
                if !current.is_empty() {
                    args.push(std::mem::take(&mut current));
                }
            }
            None => current.push(ch),
        }
    }
    if quote.is_some() {
        return None;
    }
    if !current.is_empty() {
        args.push(current);
    }
    Some(args)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_claude_read() {
        let kind = classify_tool_call(
            "Read",
            &json!({"file_path": "src/app.ts", "offset": 10, "limit": 100}),
        );
        assert_eq!(
            kind,
            ToolCallKind::FileRead(FileReadTarget {
                path: "src/app.ts".into(),
                offset: Some(10),
                limit: Some(100),
                source_tool: "Read".into(),
            })
        );
    }

    #[test]
    fn parses_codex_sed_read_and_rejects_pipes() {
        let safe = classify_tool_call(
            "shell",
            &json!({"command": ["bash", "-lc", "sed -n '1,200p' src/main.rs"]}),
        );
        assert!(
            matches!(safe, ToolCallKind::FileRead(t) if t.path == "src/main.rs" && t.limit == Some(200))
        );

        let piped = classify_tool_call("Bash", &json!({"command": "cat src/main.rs | grep foo"}));
        assert_eq!(piped, ToolCallKind::Other);
    }
}
