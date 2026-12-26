//! "Learn by comparing" — compares two save snapshots and lists the minimal
//! set of changed fields so players or agents can discover where any game stores stats.

use crate::patch::join_pointer;
use crate::surgical::raw_value_info;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompareChange {
    pub pointer: String,
    pub kind: String,
    pub before: Option<String>,
    pub after: Option<String>,
    pub is_large_int: bool,
}

pub fn compare_values(before: &Value, after: &Value, max_changes: usize) -> Vec<CompareChange> {
    let mut out = Vec::new();
    walk_diff("", before, after, max_changes, &mut out);
    out
}

fn walk_diff(
    pointer: &str,
    before: &Value,
    after: &Value,
    max_changes: usize,
    out: &mut Vec<CompareChange>,
) {
    if out.len() >= max_changes || before == after {
        return;
    }

    match (before, after) {
        (Value::Object(a), Value::Object(b)) => {
            for (k, av) in a {
                if out.len() >= max_changes {
                    return;
                }
                let p = join_pointer(pointer, k);
                match b.get(k) {
                    Some(bv) => walk_diff(&p, av, bv, max_changes, out),
                    None => {
                        let (raw, is_large) = raw_value_info(av);
                        out.push(CompareChange {
                            pointer: p,
                            kind: "removed".into(),
                            before: Some(truncate(&raw, 100)),
                            after: None,
                            is_large_int: is_large,
                        });
                    }
                }
            }
            for (k, bv) in b {
                if out.len() >= max_changes {
                    return;
                }
                if !a.contains_key(k) {
                    let p = join_pointer(pointer, k);
                    let (raw, is_large) = raw_value_info(bv);
                    out.push(CompareChange {
                        pointer: p,
                        kind: "added".into(),
                        before: None,
                        after: Some(truncate(&raw, 100)),
                        is_large_int: is_large,
                    });
                }
            }
        }
        (Value::Array(a), Value::Array(b)) => {
            let shared = a.len().min(b.len());
            for i in 0..shared {
                if out.len() >= max_changes {
                    return;
                }
                walk_diff(
                    &join_pointer(pointer, &i.to_string()),
                    &a[i],
                    &b[i],
                    max_changes,
                    out,
                );
            }
            if a.len() != b.len() && out.len() < max_changes {
                out.push(CompareChange {
                    pointer: pointer.to_string(),
                    kind: "length_changed".into(),
                    before: Some(format!("{} items", a.len())),
                    after: Some(format!("{} items", b.len())),
                    is_large_int: false,
                });
            }
        }
        _ => {
            let (raw_a, large_a) = raw_value_info(before);
            let (raw_b, large_b) = raw_value_info(after);
            out.push(CompareChange {
                pointer: pointer.to_string(),
                kind: "changed".into(),
                before: Some(truncate(&raw_a, 100)),
                after: Some(truncate(&raw_b, 100)),
                is_large_int: large_a || large_b,
            });
        }
    }
}

fn truncate(s: &str, max_chars: usize) -> String {
    let mut chars = s.chars();
    let head: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{head}…")
    } else {
        head
    }
}
