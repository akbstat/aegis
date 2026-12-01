//! Pure functions over a conversation's turns.
//!
//! The tree's shape carries the rules: a branch is a root-to-leaf
//! path, a fork hangs off a sibling, and a summary covers a prefix
//! named by the turn it covers through. These functions read that
//! shape without touching a database.

use uuid::Uuid;

use super::{Summary, Turn, TurnRole};

/// How many characters a conversation's preview keeps.
pub const PREVIEW_MAX_CHARS: usize = 80;

/// How many characters a conversation's title keeps.
pub const TITLE_MAX_CHARS: usize = 60;

/// The path from the leaf up to the root, ordered root first.
///
/// A conversation with no leaf has no path. A turn that is not in
/// `turns` ends the walk: the path is the part of the tree that is
/// known.
pub fn active_path(turns: &[Turn], leaf: Option<Uuid>) -> Vec<Uuid> {
    let Some(leaf) = leaf else {
        return Vec::new();
    };

    let mut path: Vec<Uuid> = Vec::new();
    let mut current = Some(leaf);
    while let Some(turn_id) = current {
        // A malformed tree could loop. The turn count bounds the
        // walk, so a cycle cannot hang the caller.
        if path.len() > turns.len() {
            break;
        }
        let Some(turn) = turns.iter().find(|turn| turn.id == turn_id) else {
            break;
        };
        path.push(turn_id);
        current = turn.parent_turn_id;
    }
    path.reverse();
    path
}

/// The most recent thing that was said on the branch ending at
/// `leaf`, untruncated.
///
/// Walks up from the leaf and takes the last text part of the first
/// turn that has one. The system turn is never the preview — it
/// holds a setting, not something that was said.
pub fn branch_text(turns: &[Turn], leaf: Option<Uuid>) -> Option<&str> {
    for turn_id in active_path(turns, leaf).iter().rev() {
        let Some(turn) = turns.iter().find(|turn| turn.id == *turn_id) else {
            continue;
        };
        if turn.role == TurnRole::System {
            continue;
        }
        if let Some(text) = turn.last_text() {
            return Some(text);
        }
    }
    None
}

/// The most recent thing that was said on the branch ending at
/// `leaf`, truncated for display.
pub fn preview(turns: &[Turn], leaf: Option<Uuid>) -> Option<String> {
    branch_text(turns, leaf).map(|text| truncate(text, PREVIEW_MAX_CHARS))
}

/// The summaries valid for the branch `path` names.
///
/// A summary covers a prefix of a branch, and a prefix is named by
/// its last turn — so a summary is valid for every branch that
/// passes through the turn it covers, and for no other. The result is
/// ordered shallowest cut first.
pub fn summaries_for_path<'a>(summaries: &'a [Summary], path: &[Uuid]) -> Vec<&'a Summary> {
    let mut valid: Vec<&Summary> = summaries
        .iter()
        .filter(|summary| path.contains(&summary.upto_turn_id))
        .collect();
    valid.sort_by_key(|summary| {
        path.iter()
            .position(|turn_id| *turn_id == summary.upto_turn_id)
            .unwrap_or(usize::MAX)
    });
    valid
}

/// Truncate `text` to `max_chars` characters, marking the cut with
/// an ellipsis so a clipped preview does not look like a whole one.
pub fn truncate(text: &str, max_chars: usize) -> String {
    if max_chars == 0 {
        return String::new();
    }
    let mut chars = text.chars();
    let mut out: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        // There was more text than the budget allowed: give up one
        // character to make room for the ellipsis.
        out.pop();
        out.push('…');
    }
    out
}
