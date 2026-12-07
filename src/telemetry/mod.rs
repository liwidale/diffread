use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ReadAction {
    Full,
    Stub,
    Diff,
    Passthrough,
    CompactionReset,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReadEvent {
    pub id: u64,
    pub timestamp: DateTime<Utc>,
    pub session_id: String,
    pub agent: String,
    pub protocol: String,
    #[serde(default)]
    pub model: Option<String>,
    pub turn_index: usize,
    pub call_id: String,
    pub file_path: String,
    pub source_tool: String,
    pub action: ReadAction,
    pub reason: String,
    pub raw_bytes: usize,
    pub sent_bytes: usize,
    pub raw_tokens: usize,
    pub sent_tokens: usize,
    pub saved_tokens: usize,
    pub lines_added: usize,
    pub lines_removed: usize,
    pub baseline_turn: Option<usize>,
    pub dry_run: bool,
    pub kv_preserved: bool,
    pub diff_preview: Option<String>,
    pub raw_preview: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ApiUsageSample {
    pub input_tokens: u64,
    pub cache_read_tokens: u64,
    pub cache_creation_tokens: u64,
    pub output_tokens: u64,
    pub model: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TurnSegment {
    pub turn: usize,
    pub session_id: String,
    pub action: ReadAction,
    pub raw_tokens: usize,
    pub sent_tokens: usize,
    pub kv_intact: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionSummary {
    pub session_id: String,
    pub agent: String,
    pub protocol: String,
    pub turns: usize,
    pub tracked_files: usize,
    pub reads_total: u64,
    pub reads_deduped: u64,
    pub stubs_served: u64,
    pub diffs_served: u64,
    pub compaction_resets: u64,
    pub kv_verified_turns: u64,
    pub kv_prefix_breaks: u64,
    pub raw_read_tokens: u64,
    pub sent_read_tokens: u64,
    pub saved_tokens: u64,
    pub api_input_tokens: u64,
    pub api_cache_read_tokens: u64,
    pub api_cache_creation_tokens: u64,
    pub last_active: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct HistoryBucket {
    pub reads: u64,
    pub deduped: u64,
    pub diffs: u64,
    pub stubs: u64,
    pub raw_tokens: u64,
    pub sent_tokens: u64,
    pub saved_tokens: u64,
    pub savings_percent: f64,
    pub est_usd_saved: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AgentHistoryBucket {
    pub agent: String,
    pub reads: u64,
    pub deduped: u64,
    pub saved_tokens: u64,
    pub est_usd_saved: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct HistorySummary {
    pub today: HistoryBucket,
    pub last_7d: HistoryBucket,
    pub all_time: HistoryBucket,
    #[serde(default)]
    pub by_agent: Vec<AgentHistoryBucket>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DashboardSnapshot {
    pub started_at: DateTime<Utc>,
    pub dry_run: bool,
    pub paused: bool,
    pub total_reads: u64,
    pub total_deduped: u64,
    pub stubs_served: u64,
    pub diffs_served: u64,
    pub compaction_resets: u64,
    pub total_raw_tokens: u64,
    pub total_sent_tokens: u64,
    pub total_saved_tokens: u64,
    pub savings_percent: f64,
    pub runway_multiplier: f64,
    pub est_usd_saved: f64,
    pub kv_verified_turns: u64,
    pub kv_prefix_breaks: u64,
    pub api_input_tokens: u64,
    pub api_cache_read_tokens: u64,
    pub api_cache_creation_tokens: u64,
    pub kv_cache_hit_percent: f64,
    #[serde(default)]
    pub history: HistorySummary,
    pub sessions: Vec<SessionSummary>,
    pub timeline: Vec<TurnSegment>,
    pub recent_events: Vec<ReadEvent>,
}

impl DashboardSnapshot {
    pub fn estimate_usd_saved(saved_tokens: u64) -> f64 {
        Self::estimate_usd_saved_for_model(saved_tokens, None)
    }

    pub fn estimate_usd_saved_for_model(saved_tokens: u64, model: Option<&str>) -> f64 {
        let rate_per_million = match model.map(str::to_ascii_lowercase) {
            Some(m) if m.contains("opus") => 15.0,
            Some(m) if m.contains("gpt-5") || m.contains("o3") || m.contains("o1") => 5.0,
            Some(m)
                if m.contains("haiku")
                    || m.contains("flash")
                    || m.contains("-mini")
                    || m.contains("-nano") =>
            {
                0.50
            }
            Some(m)
                if m.contains("deepseek")
                    || m.contains("kimi")
                    || m.contains("moonshot")
                    || m.contains("glm")
                    || m.contains("zai") =>
            {
                0.55
            }
            Some(m)
                if m.contains("gemini-2.5-pro")
                    || m.contains("gemini-3")
                    || m.contains("gpt-4o")
                    || m.contains("gpt-4.1") =>
            {
                2.50
            }
            _ => 3.0,
        };
        (saved_tokens as f64 / 1_000_000.0) * rate_per_million
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn model_pricing_scales_by_model_family() {
        assert!(
            (DashboardSnapshot::estimate_usd_saved_for_model(1_000_000, Some("claude-opus-4-1"))
                - 15.0)
                .abs()
                < 0.001
        );
        assert!(
            (DashboardSnapshot::estimate_usd_saved_for_model(1_000_000, Some("gpt-5-codex")) - 5.0)
                .abs()
                < 0.001
        );
        assert!(
            (DashboardSnapshot::estimate_usd_saved_for_model(1_000_000, Some("gemini-2.5-pro"))
                - 2.5)
                .abs()
                < 0.001
        );
        assert!(
            (DashboardSnapshot::estimate_usd_saved_for_model(1_000_000, Some("claude-haiku-4"))
                - 0.5)
                .abs()
                < 0.001
        );
        assert!(
            (DashboardSnapshot::estimate_usd_saved_for_model(1_000_000, None) - 3.0).abs() < 0.001
        );
    }
}
