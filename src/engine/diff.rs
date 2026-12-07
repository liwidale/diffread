use crate::config::Config;
use crate::engine::normalize::NormalizedRead;
use similar::{Algorithm, ChangeTag, TextDiff};

#[derive(Debug, Clone)]
pub struct BaselineSnapshot {
    pub path: String,
    pub lines: Vec<String>,
    pub start_line: usize,
    pub end_line: usize,
    pub sha256_short: String,
    pub turn_index: usize,
    pub call_id: String,
    pub edited_since_read_turn: Option<usize>,
    pub last_dedup_turn: Option<usize>,
    pub last_dedup_sha256: Option<String>,
    pub latest_diff_sha256: Option<String>,
    pub latest_diff_turn: Option<usize>,
    pub latest_diff_call_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PassThroughReason {
    FirstRead,
    BinaryOrMedia,
    BelowSizeThreshold,
    RangeNotCovered,
    LoopBreaker,
    DiffRatioExceeded,
    CompactionReset,
    IgnoredByGlob,
}

#[derive(Debug, Clone)]
pub enum DiffDecision {
    PassThrough {
        reason: PassThroughReason,
    },
    UnchangedStub {
        replacement: String,
        baseline_turn: usize,
        baseline_call_id: String,
    },
    UnifiedDiff {
        replacement: String,
        baseline_turn: usize,
        baseline_call_id: String,
        added: usize,
        removed: usize,
    },
}

pub fn evaluate_read(
    path: &str,
    current: &NormalizedRead,
    baseline: Option<&BaselineSnapshot>,
    current_turn: usize,
    compaction_reset: bool,
    cfg: &Config,
) -> DiffDecision {
    if cfg.is_ignored_path(path) {
        return DiffDecision::PassThrough {
            reason: PassThroughReason::IgnoredByGlob,
        };
    }

    if current.is_binary {
        return DiffDecision::PassThrough {
            reason: PassThroughReason::BinaryOrMedia,
        };
    }

    if current.line_count() < cfg.min_lines || current.raw_bytes < cfg.min_bytes {
        return DiffDecision::PassThrough {
            reason: PassThroughReason::BelowSizeThreshold,
        };
    }

    let Some(base) = baseline else {
        return DiffDecision::PassThrough {
            reason: if compaction_reset {
                PassThroughReason::CompactionReset
            } else {
                PassThroughReason::FirstRead
            },
        };
    };

    if let Some(last_dedup) = base.last_dedup_turn
        && current_turn.saturating_sub(last_dedup) <= cfg.loop_breaker_turns
        && base.last_dedup_sha256.as_deref() == Some(current.sha256_short.as_str())
    {
        return DiffDecision::PassThrough {
            reason: PassThroughReason::LoopBreaker,
        };
    }

    if current.start_line < base.start_line || current.end_line > base.end_line + 250 {
        if current.start_line < base.start_line {
            return DiffDecision::PassThrough {
                reason: PassThroughReason::RangeNotCovered,
            };
        }
        // Only treat an extended end line as uncovered when baseline itself was a partial window.
        if base.start_line > 1 || current.end_line > base.end_line + 250 {
            return DiffDecision::PassThrough {
                reason: PassThroughReason::RangeNotCovered,
            };
        }
    }

    let base_slice = slice_baseline(base, current.start_line, current.end_line);
    if base_slice == current.lines.as_slice() {
        let mut msg = format!(
            "[DiffRead: unchanged] {path} (lines {}-{}, sha256:{})\nContent matches snapshot already in context from turn #{} (call_id: {}).\nNo lines changed; reference the turn #{} snapshot directly.",
            current.start_line,
            current.end_line,
            current.sha256_short,
            base.turn_index,
            base.call_id,
            base.turn_index,
        );
        if let Some(edit_turn) = base.edited_since_read_turn {
            msg.push_str(&format!(
                "\nNote: edit recorded at turn #{edit_turn} produced identical lines."
            ));
        }
        return DiffDecision::UnchangedStub {
            replacement: msg,
            baseline_turn: base.turn_index,
            baseline_call_id: base.call_id.clone(),
        };
    }

    if base.latest_diff_sha256.as_deref() == Some(current.sha256_short.as_str())
        && let (Some(diff_turn), Some(diff_cid)) =
            (base.latest_diff_turn, &base.latest_diff_call_id)
    {
        let msg = format!(
            "[DiffRead: unchanged] {path} (lines {}-{}, sha256:{})\nContent matches version already in context (baseline turn #{} + unified diff at turn #{diff_turn}, call_id: {diff_cid}).\nNo lines changed since turn #{diff_turn}.",
            current.start_line, current.end_line, current.sha256_short, base.turn_index,
        );
        return DiffDecision::UnchangedStub {
            replacement: msg,
            baseline_turn: diff_turn,
            baseline_call_id: diff_cid.clone(),
        };
    }

    let (diff_body, added, removed, shift_note) = build_numbered_unified_diff(
        base_slice,
        &current.lines,
        current.start_line,
        cfg.context_lines,
    );

    let mut header = format!(
        "[DiffRead: unified diff] {path} (lines {}-{}, +{added}/-{removed} vs turn #{}, sha256:{})\nBase snapshot: turn #{} (call_id: {}). Apply this delta to the turn #{} snapshot.",
        current.start_line,
        current.end_line,
        base.turn_index,
        current.sha256_short,
        base.turn_index,
        base.call_id,
        base.turn_index,
    );
    if let Some(edit_turn) = base.edited_since_read_turn {
        header.push_str(&format!(
            "\nIncludes all changes since turn #{} (agent edited file at turn #{edit_turn}).",
            base.turn_index
        ));
    }
    if let Some(note) = shift_note {
        header.push('\n');
        header.push_str(&note);
    }

    let replacement = format!(
        "{header}\n\n--- a/{path} (turn #{})\n+++ b/{path} (current)\n{diff_body}",
        base.turn_index
    );

    let ratio = replacement.len() as f64 / current.raw_bytes.max(1) as f64;
    if ratio > cfg.max_diff_ratio {
        return DiffDecision::PassThrough {
            reason: PassThroughReason::DiffRatioExceeded,
        };
    }

    DiffDecision::UnifiedDiff {
        replacement,
        baseline_turn: base.turn_index,
        baseline_call_id: base.call_id.clone(),
        added,
        removed,
    }
}

fn slice_baseline(base: &BaselineSnapshot, start_line: usize, end_line: usize) -> &[String] {
    if start_line == base.start_line && end_line >= base.end_line {
        return &base.lines;
    }
    let rel_start = start_line.saturating_sub(base.start_line);
    if rel_start >= base.lines.len() {
        return &[];
    }
    let rel_end = (end_line.saturating_sub(base.start_line) + 1).min(base.lines.len());
    &base.lines[rel_start..rel_end]
}

fn build_numbered_unified_diff(
    old_lines: &[String],
    new_lines: &[String],
    start_line: usize,
    context_radius: usize,
) -> (String, usize, usize, Option<String>) {
    let old_refs: Vec<&str> = old_lines.iter().map(String::as_str).collect();
    let new_refs: Vec<&str> = new_lines.iter().map(String::as_str).collect();

    let diff = TextDiff::configure()
        .algorithm(Algorithm::Patience)
        .diff_slices(&old_refs, &new_refs);

    let mut out = String::new();
    let mut total_added = 0usize;
    let mut total_removed = 0usize;
    let mut last_new_line_in_hunk = 0usize;

    for group in diff.grouped_ops(context_radius) {
        let first = group.first();
        let last = group.last();
        let (Some(first), Some(last)) = (first, last) else {
            continue;
        };

        let old_start = first.old_range().start + start_line;
        let old_len = last.old_range().end - first.old_range().start;
        let new_start = first.new_range().start + start_line;
        let new_len = last.new_range().end - first.new_range().start;

        out.push_str(&format!(
            "@@ -{old_start},{old_len} +{new_start},{new_len} @@\n"
        ));

        for op in group {
            for change in diff.iter_changes(&op) {
                let line = change.value();
                match change.tag() {
                    ChangeTag::Equal => {
                        let new_num = change.new_index().unwrap_or(0) + start_line;
                        out.push_str(&format!(" {new_num:>5} | {line}\n"));
                    }
                    ChangeTag::Delete => {
                        total_removed += 1;
                        let old_num = change.old_index().unwrap_or(0) + start_line;
                        out.push_str(&format!("-{old_num:>5} | {line}\n"));
                    }
                    ChangeTag::Insert => {
                        total_added += 1;
                        let new_num = change.new_index().unwrap_or(0) + start_line;
                        last_new_line_in_hunk = new_num;
                        out.push_str(&format!("+{new_num:>5} | {line}\n"));
                    }
                }
            }
        }
    }

    let net_shift = total_added as isize - total_removed as isize;
    let shift_note = if net_shift != 0 && last_new_line_in_hunk > 0 {
        let sign = if net_shift > 0 { "+" } else { "" };
        Some(format!(
            "Line shift note: lines after line {last_new_line_in_hunk} shifted by {sign}{net_shift}."
        ))
    } else {
        None
    };

    (
        out.trim_end().to_string(),
        total_added,
        total_removed,
        shift_note,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::normalize::normalize_file_output;

    fn make_large_file(mut_line: Option<(usize, &str)>) -> String {
        let mut lines = Vec::new();
        for i in 1..=120 {
            if let Some((idx, text)) = mut_line
                && i == idx
            {
                lines.push(format!("{i:>5}\u{2192}{text}"));
            } else {
                lines.push(format!(
                    "{i:>5}\u{2192}export const item_{i} = computeValue({i}, \"stable-payload-{i}\");"
                ));
            }
        }
        lines.join("\n")
    }

    #[test]
    fn returns_unchanged_stub_when_identical() {
        let cfg = Config::default();
        let raw = make_large_file(None);
        let norm = normalize_file_output(&raw, None);
        let base = BaselineSnapshot {
            path: "src/app.ts".into(),
            lines: norm.lines.clone(),
            start_line: norm.start_line,
            end_line: norm.end_line,
            sha256_short: norm.sha256_short.clone(),
            turn_index: 1,
            call_id: "toolu_1".into(),
            edited_since_read_turn: None,
            last_dedup_turn: None,
            last_dedup_sha256: None,
            latest_diff_sha256: None,
            latest_diff_turn: None,
            latest_diff_call_id: None,
        };

        let dec = evaluate_read("src/app.ts", &norm, Some(&base), 5, false, &cfg);
        assert!(matches!(dec, DiffDecision::UnchangedStub { .. }));
    }

    #[test]
    fn returns_compact_unified_diff_when_few_lines_change() {
        let cfg = Config::default();
        let raw_v1 = make_large_file(None);
        let raw_v2 = make_large_file(Some((
            45,
            "export const item_45 = computeUpdatedValue(45);",
        )));
        let norm_v1 = normalize_file_output(&raw_v1, None);
        let norm_v2 = normalize_file_output(&raw_v2, None);

        let base = BaselineSnapshot {
            path: "src/app.ts".into(),
            lines: norm_v1.lines.clone(),
            start_line: norm_v1.start_line,
            end_line: norm_v1.end_line,
            sha256_short: norm_v1.sha256_short.clone(),
            turn_index: 2,
            call_id: "toolu_2".into(),
            edited_since_read_turn: None,
            last_dedup_turn: None,
            last_dedup_sha256: None,
            latest_diff_sha256: None,
            latest_diff_turn: None,
            latest_diff_call_id: None,
        };

        let dec = evaluate_read("src/app.ts", &norm_v2, Some(&base), 6, false, &cfg);
        match dec {
            DiffDecision::UnifiedDiff {
                replacement,
                added,
                removed,
                ..
            } => {
                assert_eq!(added, 1);
                assert_eq!(removed, 1);
                assert!(replacement.contains("computeUpdatedValue(45)"));
                assert!(replacement.len() < raw_v2.len() / 3);
            }
            other => panic!("expected UnifiedDiff, got {other:?}"),
        }
    }

    #[test]
    fn loop_breaker_passes_full_file_on_immediate_reread() {
        let cfg = Config::default();
        let raw = make_large_file(None);
        let norm = normalize_file_output(&raw, None);
        let base = BaselineSnapshot {
            path: "src/app.ts".into(),
            lines: norm.lines.clone(),
            start_line: norm.start_line,
            end_line: norm.end_line,
            sha256_short: norm.sha256_short.clone(),
            turn_index: 1,
            call_id: "toolu_1".into(),
            edited_since_read_turn: None,
            last_dedup_turn: Some(4),
            last_dedup_sha256: Some(norm.sha256_short.clone()),
            latest_diff_sha256: None,
            latest_diff_turn: None,
            latest_diff_call_id: None,
        };

        let dec = evaluate_read("src/app.ts", &norm, Some(&base), 5, false, &cfg);
        assert!(matches!(
            dec,
            DiffDecision::PassThrough {
                reason: PassThroughReason::LoopBreaker
            }
        ));
    }
}
