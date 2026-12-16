//! Repository maintenance commands.
//!
//! `check-status` validates the public repository surface. It checks only
//! structure: allowed file extensions, the status table schema, commit
//! footers, the comment policy, test naming and the `.gitignore` allowlist.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::process::{Command, ExitCode};

/// Path of the public status table.
const STATUS_PATH: &str = "docs/STATUS.md";
/// Path of the public ignore file.
const GITIGNORE_PATH: &str = ".gitignore";
/// Required status table header.
const STATUS_HEADER: &str = "| Task ID | Milestone | Description | Status |";
/// Allowed status values.
const ALLOWED_STATUS: [&str; 4] = ["todo", "in-progress", "done", "out-of-scope"];
/// Allowed `.gitignore` lines.
const GITIGNORE_ALLOWED: [&str; 5] = ["/target", "*.log", ".env", ".env.*", ".DS_Store"];

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("check-status") => {
            let errors = check_status();
            if errors.is_empty() {
                println!("check-status: PASS");
                ExitCode::SUCCESS
            } else {
                for error in &errors {
                    println!("FAIL: {error}");
                }
                println!("check-status: FAIL ({} problem(s))", errors.len());
                ExitCode::FAILURE
            }
        }
        other => {
            println!("usage: cargo run -p xtask -- check-status (got {other:?})");
            ExitCode::from(2)
        }
    }
}

/// Runs every structural check and returns the collected problems.
fn check_status() -> Vec<String> {
    let mut errors = Vec::new();
    let files = git_files().unwrap_or_else(|error| {
        errors.push(error);
        Vec::new()
    });

    for file in &files {
        if !has_allowed_path(file) {
            errors.push(format!("non-whitelisted file extension: {file}"));
        }
    }

    let ids = match load_status(&mut errors) {
        Some(rows) => rows.into_iter().map(|row| row.id).collect::<BTreeSet<_>>(),
        None => BTreeSet::new(),
    };

    match git_log_messages() {
        Ok(log) => errors.extend(check_commit_footers(&log, &ids)),
        Err(error) => errors.push(error),
    }

    for file in &files {
        if !file.ends_with(".rs") {
            continue;
        }
        match fs::read_to_string(file) {
            Ok(content) => {
                errors.extend(check_comment_policy(file, &content));
                errors.extend(check_test_names(file, &content));
            }
            Err(error) => errors.push(format!("cannot read {file}: {error}")),
        }
    }

    match fs::read_to_string(GITIGNORE_PATH) {
        Ok(content) => errors.extend(check_gitignore(&content)),
        Err(error) => errors.push(format!("cannot read {GITIGNORE_PATH}: {error}")),
    }

    errors
}

/// One parsed row of the status table.
#[derive(Debug)]
struct StatusRow {
    id: String,
    milestone: String,
    description: String,
    status: String,
}

/// Loads and validates the status table, recording schema problems.
fn load_status(errors: &mut Vec<String>) -> Option<Vec<StatusRow>> {
    let content = match fs::read_to_string(STATUS_PATH) {
        Ok(content) => content,
        Err(error) => {
            errors.push(format!("cannot read {STATUS_PATH}: {error}"));
            return None;
        }
    };
    if !content.contains(STATUS_HEADER) {
        errors.push(format!("{STATUS_PATH} is missing the table header"));
    }

    let mut rows = Vec::new();
    for (index, line) in content.lines().enumerate() {
        let trimmed = line.trim();
        if !trimmed.starts_with('|') || !trimmed.contains("TASK-") {
            continue;
        }
        let cells: Vec<&str> = trimmed
            .trim_matches('|')
            .split('|')
            .map(str::trim)
            .collect();
        if cells.len() != 4 {
            errors.push(format!(
                "{STATUS_PATH}:{}: expected 4 columns, got {}",
                index + 1,
                cells.len()
            ));
            continue;
        }
        rows.push(StatusRow {
            id: cells[0].to_string(),
            milestone: cells[1].to_string(),
            description: cells[2].to_string(),
            status: cells[3].to_string(),
        });
    }

    let mut seen = BTreeSet::new();
    for row in &rows {
        if !is_task_id(&row.id) {
            errors.push(format!("{STATUS_PATH}: invalid task id {:?}", row.id));
        }
        if !seen.insert(row.id.clone()) {
            errors.push(format!("{STATUS_PATH}: duplicate task id {}", row.id));
        }
        if row.milestone.is_empty() {
            errors.push(format!("{STATUS_PATH}: {} has an empty milestone", row.id));
        }
        if row.description.is_empty() {
            errors.push(format!(
                "{STATUS_PATH}: {} has an empty description",
                row.id
            ));
        } else if !is_valid_description(&row.description) {
            errors.push(format!(
                "{STATUS_PATH}: {} has a non-ASCII or malformed description",
                row.id
            ));
        }
        if !ALLOWED_STATUS.contains(&row.status.as_str()) {
            errors.push(format!(
                "{STATUS_PATH}: {} has invalid status {:?}",
                row.id, row.status
            ));
        }
    }

    Some(rows)
}

/// Whether a description is printable ASCII with at least one letter.
fn is_valid_description(description: &str) -> bool {
    !description.is_empty()
        && description.chars().all(|c| (' '..='~').contains(&c))
        && description.chars().any(|c| c.is_ascii_alphabetic())
}

/// Whether a task identifier has the form `TASK-<letter>-<number>`.
fn is_task_id(id: &str) -> bool {
    let Some(rest) = id.strip_prefix("TASK-") else {
        return false;
    };
    let mut chars = rest.chars();
    let Some(letter) = chars.next() else {
        return false;
    };
    if !letter.is_ascii_uppercase() || chars.next() != Some('-') {
        return false;
    }
    let number: String = chars.collect();
    !number.is_empty() && number.chars().all(|c| c.is_ascii_digit())
}

/// Whether a path may be tracked in the public repository.
fn has_allowed_path(path: &str) -> bool {
    if path.starts_with(".github/") || path == STATUS_PATH {
        return true;
    }
    let name = path.rsplit('/').next().unwrap_or(path);
    if matches!(
        name,
        "Cargo.toml"
            | "Cargo.lock"
            | "README.md"
            | "CHANGELOG.md"
            | ".gitignore"
            | ".gitattributes"
    ) {
        return true;
    }
    matches!(
        Path::new(path).extension().and_then(|ext| ext.to_str()),
        Some("rs" | "ron" | "png" | "ogg")
    )
}

/// Files that would be committed: tracked plus untracked-but-not-ignored.
fn git_files() -> Result<Vec<String>, String> {
    let mut files = Vec::new();
    for args in [
        &["ls-files"][..],
        &["ls-files", "--others", "--exclude-standard"][..],
    ] {
        for line in run_git(args)?.lines() {
            let trimmed = line.trim();
            if !trimmed.is_empty() {
                files.push(trimmed.to_string());
            }
        }
    }
    files.sort();
    files.dedup();
    Ok(files)
}

/// Commit messages of the current branch, NUL separated; empty before the first commit.
fn git_log_messages() -> Result<String, String> {
    if run_git(&["rev-parse", "--verify", "HEAD"]).is_err() {
        return Ok(String::new());
    }
    run_git(&["log", "--format=%B%x00"])
}

/// Runs git and returns stdout, mapping failures to a message.
fn run_git(args: &[&str]) -> Result<String, String> {
    let output = Command::new("git")
        .args(args)
        .output()
        .map_err(|error| format!("cannot run git {args:?}: {error}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("git {args:?} failed: {stderr}"));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Checks that every `Refs: TASK-...` footer points at a known task.
fn check_commit_footers(log: &str, ids: &BTreeSet<String>) -> Vec<String> {
    let mut errors = Vec::new();
    for message in log.split('\0') {
        for line in message.lines() {
            let Some(rest) = line.trim().strip_prefix("Refs:") else {
                continue;
            };
            for token in rest.split([',', ' ', ';']) {
                let token = token.trim();
                if token.starts_with("TASK-") && !ids.contains(token) {
                    errors.push(format!(
                        "commit references {token}, which is not in {STATUS_PATH}"
                    ));
                }
            }
        }
    }
    errors
}

/// Replaces string literal contents with spaces so `//` inside strings is ignored.
fn strip_strings(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut in_string = false;
    let mut escaped = false;
    for ch in line.chars() {
        if in_string {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
            out.push(' ');
        } else if ch == '"' {
            in_string = true;
            out.push(' ');
        } else {
            out.push(ch);
        }
    }
    out
}

/// Flags inline `//` comments; `///` and `//!` documentation is allowed.
fn check_comment_policy(path: &str, content: &str) -> Vec<String> {
    let mut errors = Vec::new();
    for (index, line) in content.lines().enumerate() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("///") || trimmed.starts_with("//!") {
            continue;
        }
        if strip_strings(line).contains("//") {
            errors.push(format!(
                "{path}:{}: inline // comment is forbidden",
                index + 1
            ));
        }
    }
    errors
}

/// Extracts the function name following `fn` on a line.
fn fn_name(line: &str) -> Option<&str> {
    let start = line.find("fn ")? + 3;
    let rest = &line[start..];
    let end = rest
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .unwrap_or(rest.len());
    if end == 0 {
        None
    } else {
        Some(&rest[..end])
    }
}

/// Whether a test name follows `test_<verb>_<noun>`.
fn is_valid_test_name(name: &str) -> bool {
    let Some(rest) = name.strip_prefix("test_") else {
        return false;
    };
    !rest.is_empty()
        && rest
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// Validates names of functions marked with `#[test]`.
fn check_test_names(path: &str, content: &str) -> Vec<String> {
    let mut errors = Vec::new();
    let mut awaiting_test_fn = false;
    for (index, line) in content.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.starts_with("#[test]") || trimmed.starts_with("#[tokio::test") {
            awaiting_test_fn = true;
            continue;
        }
        if !awaiting_test_fn || trimmed.starts_with("#[") {
            continue;
        }
        if let Some(name) = fn_name(trimmed) {
            if !is_valid_test_name(name) {
                errors.push(format!(
                    "{path}:{}: test fn {name} does not match test_<verb>_<noun>",
                    index + 1
                ));
            }
            awaiting_test_fn = false;
        }
    }
    errors
}

/// Checks that `.gitignore` contains only whitelisted lines.
fn check_gitignore(content: &str) -> Vec<String> {
    let mut errors = Vec::new();
    for (index, line) in content.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if !GITIGNORE_ALLOWED.contains(&trimmed) {
            errors.push(format!(
                "{GITIGNORE_PATH}:{}: non-whitelisted line {trimmed:?}",
                index + 1
            ));
        }
    }
    errors
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_validates_task_id_format() {
        assert!(is_task_id("TASK-A-01"));
        assert!(is_task_id("TASK-J-128"));
        assert!(!is_task_id("TASK-1"));
        assert!(!is_task_id("A-01"));
        assert!(!is_task_id("TASK-a-01"));
        assert!(!is_task_id("TASK-A-"));
    }

    #[test]
    fn test_allows_whitelisted_paths() {
        assert!(has_allowed_path("Cargo.toml"));
        assert!(has_allowed_path("docs/STATUS.md"));
        assert!(has_allowed_path("crates/bc-core/src/lib.rs"));
        assert!(has_allowed_path("assets/levels/stage-1.ron"));
        assert!(has_allowed_path(".github/workflows/ci.yml"));
    }

    #[test]
    fn test_rejects_non_whitelisted_paths() {
        assert!(!has_allowed_path("data.bin"));
        assert!(!has_allowed_path("src/main.ts"));
        assert!(!has_allowed_path("notes.txt"));
        assert!(!has_allowed_path(".cargo/config.toml"));
    }

    #[test]
    fn test_rejects_inline_comments() {
        let errors = check_comment_policy("x.rs", "let a = 1; // bad\n");
        assert_eq!(errors.len(), 1);
    }

    #[test]
    fn test_accepts_doc_comments() {
        let errors = check_comment_policy("x.rs", "/// good\n//! good\nlet a = 1;\n");
        assert!(errors.is_empty());
    }

    #[test]
    fn test_ignores_slashes_inside_strings() {
        let errors = check_comment_policy("x.rs", "let s = \"not // a comment\";\n");
        assert!(errors.is_empty());
    }

    #[test]
    fn test_validates_test_names() {
        assert!(is_valid_test_name("test_move_tank"));
        assert!(!is_valid_test_name("moves_tank"));
        assert!(!is_valid_test_name("test_Move"));
        assert!(!is_valid_test_name("test_"));
    }

    #[test]
    fn test_flags_bad_test_fn() {
        let errors = check_test_names("x.rs", "#[test]\nfn moves_tank() {}\n");
        assert_eq!(errors.len(), 1);
    }

    #[test]
    fn test_validates_gitignore_lines() {
        assert!(check_gitignore("/target\n*.log\n.env\n").is_empty());
        assert_eq!(check_gitignore("*.tmp\n").len(), 1);
        assert_eq!(check_gitignore("# comment\n").len(), 1);
    }

    #[test]
    fn test_validates_description_charset() {
        assert!(is_valid_description("Tank movement and wall collision"));
        assert!(is_valid_description("Fixed step (1/60 s)"));
        assert!(!is_valid_description(""));
        assert!(!is_valid_description("Tank\twall"));
        assert!(!is_valid_description("Tank \u{2192} wall"));
    }
}
