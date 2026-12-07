use crate::config::Config;
use crate::engine::diff::{BaselineSnapshot, DiffDecision, PassThroughReason, evaluate_read};
use crate::engine::normalize::{estimate_tokens, normalize_file_output};
use crate::telemetry::{
    ApiUsageSample, DashboardSnapshot, ReadAction, ReadEvent, SessionSummary, TurnSegment,
};
use chrono::{DateTime, Utc};
use dashmap::DashMap;
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tokio::sync::broadcast;

#[derive(Debug, Clone)]
enum FrozenSubstitution {
    Passthrough,
    Replaced { text: String },
}

#[derive(Debug, Clone)]
struct SessionState {
    session_id: String,
    agent: String,
    protocol: String,
    turns: usize,
    baselines: HashMap<String, BaselineSnapshot>,
    frozen: HashMap<String, FrozenSubstitution>,
    last_message_hashes: Vec<String>,
    reads_total: u64,
    reads_deduped: u64,
    stubs_served: u64,
    diffs_served: u64,
    compaction_resets: u64,
    kv_verified_turns: u64,
    kv_prefix_breaks: u64,
    raw_read_tokens: u64,
    sent_read_tokens: u64,
    saved_tokens: u64,
    api_input_tokens: u64,
    api_cache_read_tokens: u64,
    api_cache_creation_tokens: u64,
    last_active: DateTime<Utc>,
}

impl SessionState {
    fn new(session_id: String, agent: String, protocol: String) -> Self {
        Self {
            session_id,
            agent,
            protocol,
            turns: 0,
            baselines: HashMap::new(),
            frozen: HashMap::new(),
            last_message_hashes: Vec::new(),
            reads_total: 0,
            reads_deduped: 0,
            stubs_served: 0,
            diffs_served: 0,
            compaction_resets: 0,
            kv_verified_turns: 0,
            kv_prefix_breaks: 0,
            raw_read_tokens: 0,
            sent_read_tokens: 0,
            saved_tokens: 0,
            api_input_tokens: 0,
            api_cache_read_tokens: 0,
            api_cache_creation_tokens: 0,
            last_active: Utc::now(),
        }
    }

    fn summary(&self) -> SessionSummary {
        SessionSummary {
            session_id: self.session_id.clone(),
            agent: self.agent.clone(),
            protocol: self.protocol.clone(),
            turns: self.turns,
            tracked_files: self.baselines.len(),
            reads_total: self.reads_total,
            reads_deduped: self.reads_deduped,
            stubs_served: self.stubs_served,
            diffs_served: self.diffs_served,
            compaction_resets: self.compaction_resets,
            kv_verified_turns: self.kv_verified_turns,
            kv_prefix_breaks: self.kv_prefix_breaks,
            raw_read_tokens: self.raw_read_tokens,
            sent_read_tokens: self.sent_read_tokens,
            saved_tokens: self.saved_tokens,
            api_input_tokens: self.api_input_tokens,
            api_cache_read_tokens: self.api_cache_read_tokens,
            api_cache_creation_tokens: self.api_cache_creation_tokens,
            last_active: self.last_active,
        }
    }
}

#[derive(Debug, Clone)]
pub struct FileReadInput {
    pub call_id: String,
    pub path: String,
    pub source_tool: String,
    pub offset: Option<usize>,
    pub raw_content: String,
}

#[derive(Debug, Clone)]
pub struct TurnTransformOutcome {
    pub session_id: String,
    pub replacements: HashMap<String, String>,
    pub new_events: Vec<ReadEvent>,
    pub compaction_reset_count: usize,
}

pub struct SessionLedger {
    config: Config,
    started_at: DateTime<Utc>,
    paused: AtomicBool,
    sessions: DashMap<String, SessionState>,
    events: Mutex<VecDeque<ReadEvent>>,
    timeline: Mutex<VecDeque<TurnSegment>>,
    next_event_id: AtomicU64,
    broadcaster: broadcast::Sender<ReadEvent>,
}

impl SessionLedger {
    pub fn new(config: Config) -> Arc<Self> {
        let (tx, _) = broadcast::channel(512);
        Arc::new(Self {
            paused: AtomicBool::new(config.dry_run),
            config,
            started_at: Utc::now(),
            sessions: DashMap::new(),
            events: Mutex::new(VecDeque::with_capacity(1024)),
            timeline: Mutex::new(VecDeque::with_capacity(256)),
            next_event_id: AtomicU64::new(1),
            broadcaster: tx,
        })
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    pub fn is_paused(&self) -> bool {
        self.paused.load(Ordering::Relaxed)
    }

    pub fn set_paused(&self, paused: bool) {
        self.paused.store(paused, Ordering::Relaxed);
    }

    pub fn subscribe(&self) -> broadcast::Receiver<ReadEvent> {
        self.broadcaster.subscribe()
    }

    pub fn derive_session_id(protocol: &str, root_parts: &[&str]) -> String {
        let mut hasher = Sha256::new();
        hasher.update(protocol.as_bytes());
        for part in root_parts {
            hasher.update(b"\x1f");
            // Cap each fingerprint segment so long system prompts hash quickly.
            let slice = if part.len() > 2048 {
                &part[..part.floor_char_boundary(2048)]
            } else {
                part
            };
            hasher.update(slice.as_bytes());
        }
        let digest = hasher.finalize();
        format!("{protocol}-{}", hex::encode(&digest[..6]))
    }

    pub fn process_reads(
        &self,
        session_id: &str,
        agent: &str,
        protocol: &str,
        active_call_ids: &HashSet<String>,
        mutated_paths: &HashSet<String>,
        reads: &[FileReadInput],
    ) -> TurnTransformOutcome {
        let mut entry = self
            .sessions
            .entry(session_id.to_string())
            .or_insert_with(|| {
                SessionState::new(
                    session_id.to_string(),
                    agent.to_string(),
                    protocol.to_string(),
                )
            });

        let session = entry.value_mut();
        session.last_active = Utc::now();
        session.turns += 1;
        let current_turn = session.turns;

        // Evict baselines whose original tool_result dropped out due to /compact or rewind.
        let mut reset_paths = HashSet::new();
        session.baselines.retain(|path, base| {
            if active_call_ids.contains(&base.call_id) {
                true
            } else {
                reset_paths.insert(path.clone());
                false
            }
        });
        for base in session.baselines.values_mut() {
            if let Some(ref diff_cid) = base.latest_diff_call_id
                && !active_call_ids.contains(diff_cid)
            {
                base.latest_diff_sha256 = None;
                base.latest_diff_turn = None;
                base.latest_diff_call_id = None;
            }
        }
        let compaction_reset_count = reset_paths.len();
        if compaction_reset_count > 0 {
            session.compaction_resets += compaction_reset_count as u64;
        }

        // Prune frozen substitutions that are no longer in the active history window.
        session
            .frozen
            .retain(|call_id, _| active_call_ids.contains(call_id));

        for path in mutated_paths {
            if let Some(base) = session.baselines.get_mut(path) {
                base.edited_since_read_turn = Some(current_turn);
            }
        }

        let mut replacements = HashMap::new();
        let mut new_events = Vec::new();

        let is_passthrough_mode = self.config.dry_run || self.is_paused();
        for read in reads {
            // Replay frozen substitution byte-for-byte so prior turns never mutate the KV prefix.
            if let Some(frozen) = session.frozen.get(&read.call_id) {
                if let FrozenSubstitution::Replaced { text } = frozen
                    && !self.config.dry_run
                {
                    replacements.insert(read.call_id.clone(), text.clone());
                }
                continue;
            }

            if self.is_paused() && !self.config.dry_run {
                session
                    .frozen
                    .insert(read.call_id.clone(), FrozenSubstitution::Passthrough);
                let raw_tokens = estimate_tokens(&read.raw_content);
                session.reads_total += 1;
                session.raw_read_tokens += raw_tokens as u64;
                session.sent_read_tokens += raw_tokens as u64;
                let event = ReadEvent {
                    id: self.next_event_id.fetch_add(1, Ordering::Relaxed),
                    timestamp: Utc::now(),
                    session_id: session_id.to_string(),
                    agent: agent.to_string(),
                    protocol: protocol.to_string(),
                    turn_index: current_turn,
                    call_id: read.call_id.clone(),
                    file_path: read.path.clone(),
                    source_tool: read.source_tool.clone(),
                    action: ReadAction::Passthrough,
                    reason: "paused by user".into(),
                    raw_bytes: read.raw_content.len(),
                    sent_bytes: read.raw_content.len(),
                    raw_tokens,
                    sent_tokens: raw_tokens,
                    saved_tokens: 0,
                    lines_added: 0,
                    lines_removed: 0,
                    baseline_turn: None,
                    dry_run: true,
                    kv_preserved: true,
                    diff_preview: None,
                    raw_preview: Some(truncate_preview(&read.raw_content, 1600)),
                };
                self.push_event(event.clone());
                self.push_timeline(TurnSegment {
                    turn: current_turn,
                    session_id: session_id.to_string(),
                    action: ReadAction::Passthrough,
                    raw_tokens,
                    sent_tokens: raw_tokens,
                    kv_intact: true,
                });
                new_events.push(event);
                continue;
            }

            let normalized = normalize_file_output(&read.raw_content, read.offset);
            let was_reset = reset_paths.contains(&read.path);
            let decision = evaluate_read(
                &read.path,
                &normalized,
                session.baselines.get(&read.path),
                current_turn,
                was_reset,
                &self.config,
            );

            let raw_tokens = estimate_tokens(&read.raw_content);
            session.reads_total += 1;
            session.raw_read_tokens += raw_tokens as u64;

            let (action, reason, sent_text, added, removed, baseline_turn) = match decision {
                DiffDecision::PassThrough { reason } => {
                    session
                        .frozen
                        .insert(read.call_id.clone(), FrozenSubstitution::Passthrough);
                    if !normalized.is_binary && normalized.line_count() >= self.config.min_lines {
                        session.baselines.insert(
                            read.path.clone(),
                            BaselineSnapshot {
                                path: read.path.clone(),
                                lines: normalized.lines.clone(),
                                start_line: normalized.start_line,
                                end_line: normalized.end_line,
                                sha256_short: normalized.sha256_short.clone(),
                                turn_index: current_turn,
                                call_id: read.call_id.clone(),
                                edited_since_read_turn: None,
                                last_dedup_turn: None,
                                last_dedup_sha256: None,
                                latest_diff_sha256: None,
                                latest_diff_turn: None,
                                latest_diff_call_id: None,
                            },
                        );
                    }
                    let (act, reason_str) = match reason {
                        PassThroughReason::FirstRead => (ReadAction::Full, "baseline snapshot"),
                        PassThroughReason::BinaryOrMedia => {
                            (ReadAction::Passthrough, "binary or media payload")
                        }
                        PassThroughReason::BelowSizeThreshold => {
                            (ReadAction::Passthrough, "below size threshold")
                        }
                        PassThroughReason::RangeNotCovered => {
                            (ReadAction::Full, "new line range outside baseline")
                        }
                        PassThroughReason::LoopBreaker => {
                            (ReadAction::Full, "loop breaker refreshed full file")
                        }
                        PassThroughReason::DiffRatioExceeded => {
                            (ReadAction::Full, "diff exceeded break-even threshold")
                        }
                        PassThroughReason::CompactionReset => (
                            ReadAction::CompactionReset,
                            "baseline dropped after compaction",
                        ),
                    };
                    (act, reason_str.to_string(), None, 0, 0, None)
                }
                DiffDecision::UnchangedStub {
                    replacement,
                    baseline_turn,
                    ..
                } => {
                    session.frozen.insert(
                        read.call_id.clone(),
                        FrozenSubstitution::Replaced {
                            text: replacement.clone(),
                        },
                    );
                    if let Some(base) = session.baselines.get_mut(&read.path) {
                        base.last_dedup_turn = Some(current_turn);
                        base.last_dedup_sha256 = Some(normalized.sha256_short.clone());
                    }
                    session.reads_deduped += 1;
                    session.stubs_served += 1;
                    if !self.config.dry_run {
                        replacements.insert(read.call_id.clone(), replacement.clone());
                    }
                    (
                        ReadAction::Stub,
                        format!("unchanged since turn #{baseline_turn}"),
                        Some(replacement),
                        0,
                        0,
                        Some(baseline_turn),
                    )
                }
                DiffDecision::UnifiedDiff {
                    replacement,
                    baseline_turn,
                    added,
                    removed,
                    ..
                } => {
                    session.frozen.insert(
                        read.call_id.clone(),
                        FrozenSubstitution::Replaced {
                            text: replacement.clone(),
                        },
                    );
                    if let Some(base) = session.baselines.get_mut(&read.path) {
                        base.last_dedup_turn = Some(current_turn);
                        base.last_dedup_sha256 = Some(normalized.sha256_short.clone());
                        base.latest_diff_sha256 = Some(normalized.sha256_short.clone());
                        base.latest_diff_turn = Some(current_turn);
                        base.latest_diff_call_id = Some(read.call_id.clone());
                    }
                    session.reads_deduped += 1;
                    session.diffs_served += 1;
                    if !self.config.dry_run {
                        replacements.insert(read.call_id.clone(), replacement.clone());
                    }
                    (
                        ReadAction::Diff,
                        format!("+{added}/-{removed} lines vs turn #{baseline_turn}"),
                        Some(replacement),
                        added,
                        removed,
                        Some(baseline_turn),
                    )
                }
            };

            let sent_bytes = sent_text
                .as_ref()
                .map_or(read.raw_content.len(), String::len);
            let sent_tokens = sent_text
                .as_ref()
                .map_or(raw_tokens, |s| estimate_tokens(s));
            let saved_tokens = raw_tokens.saturating_sub(sent_tokens);

            session.sent_read_tokens += sent_tokens as u64;
            session.saved_tokens += saved_tokens as u64;

            let event = ReadEvent {
                id: self.next_event_id.fetch_add(1, Ordering::Relaxed),
                timestamp: Utc::now(),
                session_id: session_id.to_string(),
                agent: agent.to_string(),
                protocol: protocol.to_string(),
                turn_index: current_turn,
                call_id: read.call_id.clone(),
                file_path: read.path.clone(),
                source_tool: read.source_tool.clone(),
                action: action.clone(),
                reason,
                raw_bytes: read.raw_content.len(),
                sent_bytes,
                raw_tokens,
                sent_tokens,
                saved_tokens,
                lines_added: added,
                lines_removed: removed,
                baseline_turn,
                dry_run: is_passthrough_mode,
                kv_preserved: true,
                diff_preview: sent_text.as_ref().map(|s| truncate_preview(s, 4096)),
                raw_preview: Some(truncate_preview(&read.raw_content, 1600)),
            };

            self.push_event(event.clone());
            self.push_timeline(TurnSegment {
                turn: current_turn,
                session_id: session_id.to_string(),
                action,
                raw_tokens,
                sent_tokens,
                kv_intact: true,
            });
            new_events.push(event);
        }

        drop(entry);
        self.evict_old_sessions_if_needed();

        TurnTransformOutcome {
            session_id: session_id.to_string(),
            replacements,
            new_events,
            compaction_reset_count,
        }
    }

    pub fn verify_prefix_integrity(&self, session_id: &str, message_hashes: &[String]) -> bool {
        let Some(mut entry) = self.sessions.get_mut(session_id) else {
            return true;
        };
        let session = entry.value_mut();
        let prev = &session.last_message_hashes;
        let intact = if prev.is_empty() || message_hashes.len() < prev.len() {
            // First turn or client compacted/rewound conversation history.
            true
        } else {
            message_hashes[..prev.len()] == prev[..]
        };

        if !prev.is_empty() && message_hashes.len() >= prev.len() {
            if intact {
                session.kv_verified_turns += 1;
            } else {
                session.kv_prefix_breaks += 1;
            }
        }
        session.last_message_hashes = message_hashes.to_vec();
        intact
    }

    pub fn record_api_usage(&self, session_id: &str, sample: ApiUsageSample) {
        if let Some(mut entry) = self.sessions.get_mut(session_id) {
            let s = entry.value_mut();
            s.api_input_tokens += sample.input_tokens;
            s.api_cache_read_tokens += sample.cache_read_tokens;
            s.api_cache_creation_tokens += sample.cache_creation_tokens;
            s.last_active = Utc::now();
        }
    }

    pub fn record_external_hook_event(&self, mut event: ReadEvent) {
        event.id = self.next_event_id.fetch_add(1, Ordering::Relaxed);
        let mut entry = self
            .sessions
            .entry(event.session_id.clone())
            .or_insert_with(|| {
                SessionState::new(
                    event.session_id.clone(),
                    event.agent.clone(),
                    event.protocol.clone(),
                )
            });
        let s = entry.value_mut();
        s.last_active = Utc::now();
        s.turns = s.turns.max(event.turn_index);
        s.reads_total += 1;
        s.raw_read_tokens += event.raw_tokens as u64;
        s.sent_read_tokens += event.sent_tokens as u64;
        s.saved_tokens += event.saved_tokens as u64;
        match event.action {
            ReadAction::Stub => {
                s.reads_deduped += 1;
                s.stubs_served += 1;
            }
            ReadAction::Diff => {
                s.reads_deduped += 1;
                s.diffs_served += 1;
            }
            ReadAction::CompactionReset => {
                s.compaction_resets += 1;
            }
            _ => {}
        }
        s.kv_verified_turns += 1;
        drop(entry);

        self.push_timeline(TurnSegment {
            turn: event.turn_index,
            session_id: event.session_id.clone(),
            action: event.action.clone(),
            raw_tokens: event.raw_tokens,
            sent_tokens: event.sent_tokens,
            kv_intact: event.kv_preserved,
        });
        self.push_event(event);
    }

    pub fn reset(&self) {
        self.sessions.clear();
        if let Ok(mut ev) = self.events.lock() {
            ev.clear();
        }
        if let Ok(mut tl) = self.timeline.lock() {
            tl.clear();
        }
    }

    pub fn snapshot(&self) -> DashboardSnapshot {
        let mut sessions: Vec<SessionSummary> =
            self.sessions.iter().map(|e| e.value().summary()).collect();
        sessions.sort_by_key(|s| std::cmp::Reverse(s.last_active));

        let total_reads: u64 = sessions.iter().map(|s| s.reads_total).sum();
        let total_deduped: u64 = sessions.iter().map(|s| s.reads_deduped).sum();
        let stubs_served: u64 = sessions.iter().map(|s| s.stubs_served).sum();
        let diffs_served: u64 = sessions.iter().map(|s| s.diffs_served).sum();
        let compaction_resets: u64 = sessions.iter().map(|s| s.compaction_resets).sum();
        let total_raw_tokens: u64 = sessions.iter().map(|s| s.raw_read_tokens).sum();
        let total_sent_tokens: u64 = sessions.iter().map(|s| s.sent_read_tokens).sum();
        let total_saved_tokens: u64 = sessions.iter().map(|s| s.saved_tokens).sum();
        let kv_verified_turns: u64 = sessions.iter().map(|s| s.kv_verified_turns).sum();
        let kv_prefix_breaks: u64 = sessions.iter().map(|s| s.kv_prefix_breaks).sum();
        let api_input_tokens: u64 = sessions.iter().map(|s| s.api_input_tokens).sum();
        let api_cache_read_tokens: u64 = sessions.iter().map(|s| s.api_cache_read_tokens).sum();
        let api_cache_creation_tokens: u64 =
            sessions.iter().map(|s| s.api_cache_creation_tokens).sum();

        let savings_percent = if total_raw_tokens > 0 {
            (total_saved_tokens as f64 / total_raw_tokens as f64) * 100.0
        } else {
            0.0
        };

        let runway_multiplier = if total_sent_tokens > 0 && total_raw_tokens > total_sent_tokens {
            total_raw_tokens as f64 / total_sent_tokens as f64
        } else {
            1.0
        };

        let total_cache_denom =
            api_input_tokens + api_cache_read_tokens + api_cache_creation_tokens;
        let kv_cache_hit_percent = if total_cache_denom > 0 {
            (api_cache_read_tokens as f64 / total_cache_denom as f64) * 100.0
        } else if kv_verified_turns > 0 {
            let total_kv = kv_verified_turns + kv_prefix_breaks;
            (kv_verified_turns as f64 / total_kv as f64) * 100.0
        } else {
            100.0
        };

        let recent_events = self
            .events
            .lock()
            .map(|e| e.iter().rev().cloned().collect())
            .unwrap_or_default();
        let timeline = self
            .timeline
            .lock()
            .map(|t| t.iter().cloned().collect())
            .unwrap_or_default();

        DashboardSnapshot {
            started_at: self.started_at,
            dry_run: self.config.dry_run,
            paused: self.is_paused(),
            total_reads,
            total_deduped,
            stubs_served,
            diffs_served,
            compaction_resets,
            total_raw_tokens,
            total_sent_tokens,
            total_saved_tokens,
            savings_percent,
            runway_multiplier,
            est_usd_saved: DashboardSnapshot::estimate_usd_saved(total_saved_tokens),
            kv_verified_turns,
            kv_prefix_breaks,
            api_input_tokens,
            api_cache_read_tokens,
            api_cache_creation_tokens,
            kv_cache_hit_percent,
            sessions,
            timeline,
            recent_events,
        }
    }

    fn push_event(&self, event: ReadEvent) {
        let _ = self.broadcaster.send(event.clone());
        if let Ok(mut guard) = self.events.lock() {
            if guard.len() >= self.config.max_events {
                guard.pop_front();
            }
            guard.push_back(event);
        }
    }

    fn push_timeline(&self, seg: TurnSegment) {
        if let Ok(mut guard) = self.timeline.lock() {
            if guard.len() >= 180 {
                guard.pop_front();
            }
            guard.push_back(seg);
        }
    }

    fn evict_old_sessions_if_needed(&self) {
        if self.sessions.len() <= self.config.max_sessions {
            return;
        }
        let mut oldest: Option<(String, DateTime<Utc>)> = None;
        for entry in self.sessions.iter() {
            let ts = entry.value().last_active;
            if oldest.as_ref().is_none_or(|(_, cur)| ts < *cur) {
                oldest = Some((entry.key().clone(), ts));
            }
        }
        if let Some((key, _)) = oldest {
            self.sessions.remove(&key);
        }
    }
}

pub fn hash_json_value(val: &serde_json::Value) -> String {
    let bytes = serde_json::to_vec(val).unwrap_or_default();
    let mut hasher = Sha256::new();
    hasher.update(&bytes);
    hex::encode(&hasher.finalize()[..8])
}

fn truncate_preview(text: &str, max_bytes: usize) -> String {
    if text.len() <= max_bytes {
        return text.to_string();
    }
    let end = text.floor_char_boundary(max_bytes);
    format!("{}\n... (truncated)", &text[..end])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_file(changed_line: Option<&str>) -> String {
        let mut out = Vec::new();
        for i in 1..=90 {
            if i == 30
                && let Some(c) = changed_line
            {
                out.push(format!("{i:>5}\u{2192}{c}"));
            } else {
                out.push(format!(
                    "{i:>5}\u{2192}const field_{i} = formatRecord({i}, \"value-{i}\");"
                ));
            }
        }
        out.join("\n")
    }

    #[test]
    fn replays_frozen_substitution_and_resets_on_compaction() {
        let ledger = SessionLedger::new(Config::default());
        let sid = SessionLedger::derive_session_id("anthropic", &["sys", "user1"]);

        let v1 = sample_file(None);
        let v2 = sample_file(Some("const field_30 = formatRecordUpdated(30);"));

        // Turn 1: initial full read.
        let active_t1 = HashSet::from(["t1".to_string()]);
        let r1 = ledger.process_reads(
            &sid,
            "claude-code",
            "anthropic",
            &active_t1,
            &HashSet::new(),
            &[FileReadInput {
                call_id: "t1".into(),
                path: "src/app.ts".into(),
                source_tool: "Read".into(),
                offset: Some(1),
                raw_content: v1.clone(),
            }],
        );
        assert!(r1.replacements.is_empty());

        // Turn 2: re-read after 1-line edit -> receives diff.
        let active_t2 = HashSet::from(["t1".to_string(), "t2".to_string()]);
        let r2 = ledger.process_reads(
            &sid,
            "claude-code",
            "anthropic",
            &active_t2,
            &HashSet::new(),
            &[
                FileReadInput {
                    call_id: "t1".into(),
                    path: "src/app.ts".into(),
                    source_tool: "Read".into(),
                    offset: Some(1),
                    raw_content: v1.clone(),
                },
                FileReadInput {
                    call_id: "t2".into(),
                    path: "src/app.ts".into(),
                    source_tool: "Read".into(),
                    offset: Some(1),
                    raw_content: v2.clone(),
                },
            ],
        );
        let diff_t2 = r2.replacements.get("t2").expect("diff for t2").clone();
        assert!(!r2.replacements.contains_key("t1"));

        // Turn 3: client replays t1 and t2 -> t2 must produce byte-identical frozen string.
        let active_t3 = HashSet::from(["t1".to_string(), "t2".to_string()]);
        let r3 = ledger.process_reads(
            &sid,
            "claude-code",
            "anthropic",
            &active_t3,
            &HashSet::new(),
            &[
                FileReadInput {
                    call_id: "t1".into(),
                    path: "src/app.ts".into(),
                    source_tool: "Read".into(),
                    offset: Some(1),
                    raw_content: v1,
                },
                FileReadInput {
                    call_id: "t2".into(),
                    path: "src/app.ts".into(),
                    source_tool: "Read".into(),
                    offset: Some(1),
                    raw_content: v2.clone(),
                },
            ],
        );
        assert_eq!(r3.replacements.get("t2"), Some(&diff_t2));

        // Turn 4: compaction dropped t1 -> t4 must get full file, not stub/diff.
        let active_t4 = HashSet::from(["t4".to_string()]);
        let r4 = ledger.process_reads(
            &sid,
            "claude-code",
            "anthropic",
            &active_t4,
            &HashSet::new(),
            &[FileReadInput {
                call_id: "t4".into(),
                path: "src/app.ts".into(),
                source_tool: "Read".into(),
                offset: Some(1),
                raw_content: v2,
            }],
        );
        assert_eq!(r4.compaction_reset_count, 1);
        assert!(r4.replacements.is_empty());
    }
}
