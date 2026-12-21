//! Sanitized, read-only comparison of two adapter projections into the IR.
use portage::adapters;
use portage::ir::{Block, Session};
use serde_json::{json, Value};

fn failure(status: &str) -> (Value, i32) {
    (json!({"schema_version": 1, "status": status}), 1)
}

pub fn report(from: &str, original: &str, to: &str, converted: &str, mode: &str) -> (Value, i32) {
    if !matches!(mode, "unknown" | "replay" | "handoff") {
        return (json!({"schema_version": 1, "status": "invalid_arguments"}), 2);
    }
    let source = match adapters::by_name(from) {
        Ok(a) if a.can_read() && a.name() != "opencode" => a,
        _ => return failure("unsupported_source"),
    };
    let target = match adapters::by_name(to) {
        Ok(a) if a.can_read() && a.name() != "opencode" => a,
        _ => return failure("unsupported_target"),
    };
    let original = match source.read(original) {
        Ok(s) => s,
        Err(_) => return failure("source_error"),
    };
    let converted = match target.read(converted) {
        Ok(s) => s,
        Err(_) => return failure("target_error"),
    };
    let paired = original.messages.iter().zip(&converted.messages);
    let role_mismatches = paired.clone().filter(|(a, b)| a.role != b.role).count();
    let content_mismatches = paired.filter(|(a, b)| {
        a.blocks.len() != b.blocks.len() || a.blocks.iter().zip(&b.blocks).any(|(x, y)| !same_block(x, y))
    }).count();
    let same_length = original.messages.len() == converted.messages.len();
    (json!({
        "schema_version": 1,
        "status": "ok",
        "mode_claimed": mode,
        "original": counts(&original),
        "converted": counts(&converted),
        "comparison": {
            "paired_messages": original.messages.len().min(converted.messages.len()),
            "unpaired_original_messages": original.messages.len().saturating_sub(converted.messages.len()),
            "unpaired_converted_messages": converted.messages.len().saturating_sub(original.messages.len()),
            "role_mismatches": role_mismatches,
            "content_mismatches": content_mismatches,
            "role_order_equal": same_length && role_mismatches == 0,
            "content_equal": same_length && content_mismatches == 0,
        },
        "limitations": {
            "comparison": "positional_ir_only",
            "conversion_provenance": "unverified",
            "native_resume": "untested",
            "metadata_and_tool_ids": "not_compared",
            "unrecognized_input": "unknown",
            "handoff_and_preamble_may_change_content": true,
            "format_loss_may_change_content": true
        }
    }), 0)
}

fn counts(session: &Session) -> Value {
    let (mut text, mut reasoning, mut calls, mut results) = (0, 0, 0, 0);
    for block in session.messages.iter().flat_map(|m| &m.blocks) {
        match block {
            Block::Text { .. } => text += 1,
            Block::Reasoning { .. } => reasoning += 1,
            Block::ToolCall { .. } => calls += 1,
            Block::ToolResult { .. } => results += 1,
        }
    }
    json!({"messages": session.messages.len(), "text_blocks": text,
        "reasoning_blocks": reasoning, "tool_calls": calls, "tool_results": results,
        "lossy_input": !session.losses.is_empty(), "loss_categories": session.losses.len()})
}

fn same_block(a: &Block, b: &Block) -> bool {
    match (a, b) {
        (Block::Text { text: x }, Block::Text { text: y }) |
        (Block::Reasoning { text: x }, Block::Reasoning { text: y }) => x == y,
        (Block::ToolCall { name: an, input: ai, .. }, Block::ToolCall { name: bn, input: bi, .. }) => an == bn && ai == bi,
        (Block::ToolResult { output: ao, is_error: ae, .. }, Block::ToolResult { output: bo, is_error: be, .. }) => ao == bo && ae == be,
        _ => false,
    }
}
