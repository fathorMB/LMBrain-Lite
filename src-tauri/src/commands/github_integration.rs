use keyring::{Entry, Error as KeyringError};
use serde::{Deserialize, Serialize};

const SERVICE_NAME: &str = "lmbrain";
const USERNAME: &str = "github_pat";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GitHubPullRequest {
    pub number: u64,
    pub title: String,
    pub html_url: String,
    pub state: String,
    pub user: String,
    pub draft: bool,
    pub created_at: String,
    pub updated_at: String,
    pub head_branch: String,
    pub head_sha: String,
    /// `approved`, `changes_requested`, `commented` or `review_required`.
    /// `None` when the app did not read the reviews (no token, or an error).
    pub review_state: Option<String>,
    /// The check runs of the head commit. `None` when the app did not read them.
    pub checks: Option<GitHubChecks>,
}

/// The check runs of a commit, by outcome.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GitHubChecks {
    pub passed: u32,
    pub failed: u32,
    pub pending: u32,
    pub skipped: u32,
}

/// The app reads the reviews and the checks of this many pull requests, to
/// keep the number of API calls small.
const DETAILED_PULLS: usize = 10;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GitHubWorkflowRun {
    pub id: u64,
    pub name: String,
    pub display_title: String,
    pub head_branch: String,
    pub head_sha: String,
    pub status: String,
    pub conclusion: Option<String>,
    pub event: String,
    pub run_number: u64,
    pub run_attempt: u64,
    pub actor: Option<String>,
    pub html_url: String,
    pub created_at: String,
    pub updated_at: String,
    pub run_started_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GitHubDashboard {
    pub has_token: bool,
    pub pull_requests: Vec<GitHubPullRequest>,
    pub workflow_runs: Vec<GitHubWorkflowRun>,
}

fn github_pat_entry() -> Result<Entry, String> {
    Entry::new(SERVICE_NAME, USERNAME)
        .map_err(|error| format!("Could not open the operating-system credential store: {error}"))
}

pub fn get_github_pat() -> Result<Option<String>, String> {
    match github_pat_entry()?.get_password() {
        Ok(token) if token.trim().is_empty() => Ok(None),
        Ok(token) => Ok(Some(token)),
        Err(KeyringError::NoEntry) => Ok(None),
        Err(error) => Err(format!(
            "Could not read the GitHub PAT from the credential store: {error}"
        )),
    }
}

pub fn save_github_pat(token: &str) -> Result<(), String> {
    let token = token.trim();
    if token.is_empty() {
        return Err("The GitHub PAT cannot be empty.".to_string());
    }

    github_pat_entry()?.set_password(token).map_err(|error| {
        format!("Could not save the GitHub PAT in the credential store: {error}")
    })?;

    // A keyring build without a native backend silently uses an in-memory mock.
    // Re-open the entry so a non-persistent write cannot report false success.
    if get_github_pat()?.as_deref() != Some(token) {
        return Err(
            "The credential store accepted the GitHub PAT but did not persist it.".to_string(),
        );
    }

    Ok(())
}

pub fn delete_github_pat() -> Result<(), String> {
    match github_pat_entry()?.delete_credential() {
        Ok(()) | Err(KeyringError::NoEntry) => Ok(()),
        Err(error) => Err(format!(
            "Could not delete the GitHub PAT from the credential store: {error}"
        )),
    }
}

pub fn get_github_dashboard(owner: &str, repo: &str) -> Result<GitHubDashboard, String> {
    let token = get_github_pat()?;
    let has_token = token.is_some();

    let mut prs = fetch_pull_requests(owner, repo, token.as_deref())?;
    // Without a token the rate limit is 60 calls an hour: read no details.
    if let Some(token) = token.as_deref().filter(|token| !token.is_empty()) {
        for pr in prs.iter_mut().take(DETAILED_PULLS) {
            let reviews = get_json(
                &format!(
                    "https://api.github.com/repos/{owner}/{repo}/pulls/{}/reviews?per_page=100",
                    pr.number
                ),
                Some(token),
            );
            if let Ok(reviews) = reviews {
                pr.review_state = Some(review_state(&reviews, pr.review_state.is_some()));
            }
            if !pr.head_sha.is_empty() {
                let runs = get_json(
                    &format!(
                        "https://api.github.com/repos/{owner}/{repo}/commits/{}/check-runs?per_page=100",
                        pr.head_sha
                    ),
                    Some(token),
                );
                if let Ok(runs) = runs {
                    pr.checks = Some(check_counts(&runs));
                }
            }
        }
    }
    let runs = fetch_workflow_runs(owner, repo, token.as_deref())?;
    Ok(GitHubDashboard {
        has_token,
        pull_requests: prs,
        workflow_runs: runs,
    })
}

fn fetch_pull_requests(
    owner: &str,
    repo: &str,
    token: Option<&str>,
) -> Result<Vec<GitHubPullRequest>, String> {
    let url = format!(
        "https://api.github.com/repos/{}/{}/pulls?state=open&per_page=30",
        owner, repo
    );
    let mut req = ureq::get(&url)
        .set("Accept", "application/vnd.github+json")
        .set("User-Agent", "lmbrain");

    if let Some(t) = token {
        if !t.is_empty() {
            req = req.set("Authorization", &format!("Bearer {}", t));
        }
    }

    let response = match req.call() {
        Ok(res) => res,
        Err(ureq::Error::Status(status, res)) => {
            let body = res.into_string().unwrap_or_default();
            return Err(format!(
                "GitHub API Pulls request failed with status {status}: {body}"
            ));
        }
        Err(e) => {
            return Err(format!("GitHub API Pulls connection failed: {e}"));
        }
    };

    let json_array: serde_json::Value = response
        .into_json()
        .map_err(|e| format!("Failed to parse Pull Requests JSON: {e}"))?;

    let mut prs = Vec::new();
    if let Some(arr) = json_array.as_array() {
        for item in arr {
            let number = item.get("number").and_then(|v| v.as_u64()).unwrap_or(0);
            let title = item
                .get("title")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let html_url = item
                .get("html_url")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let state = item
                .get("state")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let user = item
                .get("user")
                .and_then(|u| u.get("login"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let draft = item.get("draft").and_then(|v| v.as_bool()).unwrap_or(false);
            let created_at = item
                .get("created_at")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let updated_at = item
                .get("updated_at")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();

            let head = item.get("head");
            let head_branch = head
                .and_then(|h| h.get("ref"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let head_sha = head
                .and_then(|h| h.get("sha"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            // A requested reviewer marks a pull request that waits for a review.
            // `fetch` replaces this marker with the state of the reviews.
            let requested = item
                .get("requested_reviewers")
                .and_then(|v| v.as_array())
                .is_some_and(|reviewers| !reviewers.is_empty());

            prs.push(GitHubPullRequest {
                number,
                title,
                html_url,
                state,
                user,
                draft,
                created_at,
                updated_at,
                head_branch,
                head_sha,
                review_state: requested.then(|| "review_required".to_string()),
                checks: None,
            });
        }
    }

    Ok(prs)
}

fn get_json(url: &str, token: Option<&str>) -> Result<serde_json::Value, String> {
    let mut req = ureq::get(url)
        .set("Accept", "application/vnd.github+json")
        .set("User-Agent", "lmbrain");
    if let Some(t) = token.filter(|t| !t.is_empty()) {
        req = req.set("Authorization", &format!("Bearer {t}"));
    }
    req.call()
        .map_err(|error| error.to_string())?
        .into_json()
        .map_err(|error| error.to_string())
}

/// The review state of a pull request from its reviews: the last decision of
/// each reviewer counts. A change request wins over an approval.
pub fn review_state(reviews: &serde_json::Value, requested: bool) -> String {
    let mut latest: std::collections::BTreeMap<String, String> = std::collections::BTreeMap::new();
    let mut commented = false;
    for review in reviews.as_array().into_iter().flatten() {
        let user = review
            .get("user")
            .and_then(|u| u.get("login"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let state = review.get("state").and_then(|v| v.as_str()).unwrap_or("");
        match state {
            "APPROVED" | "CHANGES_REQUESTED" | "DISMISSED" => {
                latest.insert(user, state.to_string());
            }
            "COMMENTED" => commented = true,
            _ => {}
        }
    }
    if latest.values().any(|state| state == "CHANGES_REQUESTED") {
        "changes_requested".into()
    } else if latest.values().any(|state| state == "APPROVED") {
        "approved".into()
    } else if requested || !commented {
        "review_required".into()
    } else {
        "commented".into()
    }
}

/// The check runs of a commit by outcome.
pub fn check_counts(runs: &serde_json::Value) -> GitHubChecks {
    let mut checks = GitHubChecks::default();
    for run in runs
        .get("check_runs")
        .and_then(|v| v.as_array())
        .into_iter()
        .flatten()
    {
        let status = run.get("status").and_then(|v| v.as_str()).unwrap_or("");
        let conclusion = run.get("conclusion").and_then(|v| v.as_str()).unwrap_or("");
        if status != "completed" {
            checks.pending += 1;
            continue;
        }
        match conclusion {
            "success" | "neutral" => checks.passed += 1,
            "skipped" => checks.skipped += 1,
            _ => checks.failed += 1,
        }
    }
    checks
}

fn fetch_workflow_runs(
    owner: &str,
    repo: &str,
    token: Option<&str>,
) -> Result<Vec<GitHubWorkflowRun>, String> {
    // Intentionally unfiltered: the dashboard must surface every outcome
    // (success, failure, cancelled, skipped, queued, in-progress, ...).
    let url = format!(
        "https://api.github.com/repos/{}/{}/actions/runs?per_page=30",
        owner, repo
    );
    let mut req = ureq::get(&url)
        .set("Accept", "application/vnd.github+json")
        .set("User-Agent", "lmbrain");

    if let Some(t) = token {
        if !t.is_empty() {
            req = req.set("Authorization", &format!("Bearer {}", t));
        }
    }

    let response = match req.call() {
        Ok(res) => res,
        Err(ureq::Error::Status(status, res)) => {
            let body = res.into_string().unwrap_or_default();
            return Err(format!(
                "GitHub API Runs request failed with status {status}: {body}"
            ));
        }
        Err(e) => {
            return Err(format!("GitHub API Runs connection failed: {e}"));
        }
    };

    let json_response: serde_json::Value = response
        .into_json()
        .map_err(|e| format!("Failed to parse Workflow Runs JSON: {e}"))?;

    let mut runs = Vec::new();
    if let Some(runs_arr) = json_response
        .get("workflow_runs")
        .and_then(|v| v.as_array())
    {
        for item in runs_arr {
            let id = item.get("id").and_then(|v| v.as_u64()).unwrap_or(0);
            let name = item
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let display_title = item
                .get("display_title")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let head_branch = item
                .get("head_branch")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let head_sha = item
                .get("head_sha")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let status = item
                .get("status")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let conclusion = item
                .get("conclusion")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            let event = item
                .get("event")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let run_number = item.get("run_number").and_then(|v| v.as_u64()).unwrap_or(0);
            let run_attempt = item
                .get("run_attempt")
                .and_then(|v| v.as_u64())
                .unwrap_or(1);
            let actor = item
                .get("actor")
                .and_then(|a| a.get("login"))
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            let html_url = item
                .get("html_url")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let created_at = item
                .get("created_at")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let updated_at = item
                .get("updated_at")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let run_started_at = item
                .get("run_started_at")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());

            runs.push(GitHubWorkflowRun {
                id,
                name,
                display_title,
                head_branch,
                head_sha,
                status,
                conclusion,
                event,
                run_number,
                run_attempt,
                actor,
                html_url,
                created_at,
                updated_at,
                run_started_at,
            });
        }
    }

    Ok(runs)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{check_counts, review_state, GitHubChecks};

    #[test]
    fn the_last_decision_of_each_reviewer_counts() {
        let reviews = json!([
            {"user": {"login": "a"}, "state": "CHANGES_REQUESTED"},
            {"user": {"login": "a"}, "state": "APPROVED"},
            {"user": {"login": "b"}, "state": "COMMENTED"}
        ]);
        assert_eq!(review_state(&reviews, false), "approved");
        let blocked = json!([
            {"user": {"login": "a"}, "state": "APPROVED"},
            {"user": {"login": "b"}, "state": "CHANGES_REQUESTED"}
        ]);
        assert_eq!(review_state(&blocked, false), "changes_requested");
        let comments = json!([{"user": {"login": "b"}, "state": "COMMENTED"}]);
        assert_eq!(review_state(&comments, false), "commented");
        assert_eq!(review_state(&comments, true), "review_required");
        assert_eq!(review_state(&json!([]), false), "review_required");
    }

    #[test]
    fn the_check_runs_are_counted_by_outcome() {
        let runs = json!({"check_runs": [
            {"status": "completed", "conclusion": "success"},
            {"status": "completed", "conclusion": "failure"},
            {"status": "completed", "conclusion": "timed_out"},
            {"status": "completed", "conclusion": "skipped"},
            {"status": "in_progress", "conclusion": null},
            {"status": "queued", "conclusion": null}
        ]});
        assert_eq!(
            check_counts(&runs),
            GitHubChecks {
                passed: 1,
                failed: 2,
                pending: 2,
                skipped: 1
            }
        );
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn native_windows_credential_store_persists_across_entries() {
        let service = format!("lmbrain-keyring-test-{}", uuid::Uuid::new_v4());
        let username = "github_pat_test";
        let token = "temporary-test-token";

        keyring::Entry::new(&service, username)
            .expect("create credential entry")
            .set_password(token)
            .expect("write temporary credential");

        let second_entry =
            keyring::Entry::new(&service, username).expect("re-open credential entry");
        let readback = second_entry.get_password();
        let cleanup = second_entry.delete_credential();

        assert_eq!(readback.expect("read temporary credential"), token);
        cleanup.expect("delete temporary credential");
    }
}
