use std::ffi::OsString;
use std::io::{BufRead, BufReader, ErrorKind, Read};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde_json::Value;

use super::application::Accounts;
use super::domain::{Account, Contributions, Day, Profile, Repository, device_code};
use crate::program::command;
use crate::{Error, Result};

const HOST: &str = "github.com";

const PROFILE: &str = "query($login: String!) { user(login: $login) {
  login name bio company location websiteUrl createdAt
  followers { totalCount } following { totalCount } starredRepositories { totalCount }
  repositories(ownerAffiliations: OWNER) { totalCount }
  organizations(first: 10) { nodes { login } }
  itemShowcase { items(first: 6) { nodes { ... on Repository {
    nameWithOwner description isPrivate stargazerCount forkCount primaryLanguage { name } } } } }
  contributionsCollection {
    totalCommitContributions totalPullRequestContributions totalPullRequestReviewContributions
    totalIssueContributions totalRepositoryContributions restrictedContributionsCount
    contributionCalendar { totalContributions
      weeks { contributionDays { date weekday contributionCount contributionLevel } } }
    commitContributionsByRepository(maxRepositories: 10) {
      repository { nameWithOwner } contributions { totalCount } } } } }";

/// The GitHub CLI, which keeps the credential to itself (ADR 0005).
pub struct GhCli {
    pub program: OsString,
}

impl Default for GhCli {
    fn default() -> Self {
        Self { program: "gh".into() }
    }
}

fn started<T>(result: std::io::Result<T>) -> Result<T> {
    result.map_err(|e| if e.kind() == ErrorKind::NotFound { Error::GhMissing } else { e.into() })
}

fn failure(message: &str) -> Error {
    if message.contains("unknown flag") {
        Error::GhOutdated
    } else {
        Error::Gh(message.trim().trim_start_matches("gh: ").into())
    }
}

impl GhCli {
    fn command(&self, args: &[&str]) -> Command {
        let mut command = command(&self.program);
        command.args(args).env("GH_PROMPT_DISABLED", "1").env("NO_COLOR", "1");
        command
    }

    fn auth(&self, action: &str) -> Command {
        self.command(&["auth", action, "--hostname", HOST])
    }

    fn run(&self, action: &str, args: &[&str]) -> Result<Vec<u8>> {
        let out = started(self.auth(action).args(args).output())?;
        if out.status.success() {
            Ok(out.stdout)
        } else {
            Err(failure(&String::from_utf8_lossy(&out.stderr)))
        }
    }
}

fn string(value: &Value) -> String {
    value.as_str().unwrap_or_default().trim().into()
}

fn count(value: &Value) -> u64 {
    value.as_u64().unwrap_or_default()
}

/// The items of a list, without the ones GitHub refused to show.
fn items(value: &Value) -> impl Iterator<Item = &Value> {
    value.as_array().into_iter().flatten().filter(|item| !item.is_null())
}

fn profile(user: &Value) -> Profile {
    let total = |name: &str| count(&user[name]["totalCount"]);
    // A gist comes empty, because the query only asks for repositories.
    let showcase = items(&user["itemShowcase"]["items"]["nodes"]).filter(|r| r["nameWithOwner"].is_string());
    Profile {
        login: string(&user["login"]),
        name: string(&user["name"]),
        bio: string(&user["bio"]),
        company: string(&user["company"]),
        location: string(&user["location"]),
        website: string(&user["websiteUrl"]),
        organizations: items(&user["organizations"]["nodes"]).map(|o| string(&o["login"])).collect(),
        since: string(&user["createdAt"]).chars().take(4).collect(),
        followers: total("followers"),
        following: total("following"),
        repositories: total("repositories"),
        stars: total("starredRepositories"),
        contributions: contributions(&user["contributionsCollection"]),
        showcase: showcase
            .map(|r| Repository {
                name: string(&r["nameWithOwner"]),
                description: string(&r["description"]),
                language: string(&r["primaryLanguage"]["name"]),
                private: r["isPrivate"] == true,
                stars: count(&r["stargazerCount"]),
                forks: count(&r["forkCount"]),
            })
            .collect(),
    }
}

fn contributions(found: &Value) -> Contributions {
    let calendar = &found["contributionCalendar"];
    let day = |day: &Value| Day {
        date: string(&day["date"]),
        weekday: count(&day["weekday"]).min(6) as u8,
        count: count(&day["contributionCount"]),
        level: match day["contributionLevel"].as_str() {
            Some("FIRST_QUARTILE") => 1,
            Some("SECOND_QUARTILE") => 2,
            Some("THIRD_QUARTILE") => 3,
            Some("FOURTH_QUARTILE") => 4,
            _ => 0,
        },
    };
    Contributions {
        total: count(&calendar["totalContributions"]),
        commits: count(&found["totalCommitContributions"]),
        pull_requests: count(&found["totalPullRequestContributions"]),
        reviews: count(&found["totalPullRequestReviewContributions"]),
        issues: count(&found["totalIssueContributions"]),
        repositories: count(&found["totalRepositoryContributions"]),
        private: count(&found["restrictedContributionsCount"]),
        weeks: items(&calendar["weeks"])
            .map(|week| items(&week["contributionDays"]).map(day).collect())
            .collect(),
        by_repository: items(&found["commitContributionsByRepository"])
            .filter(|r| r["repository"]["nameWithOwner"].is_string())
            .map(|r| (string(&r["repository"]["nameWithOwner"]), count(&r["contributions"]["totalCount"])))
            .collect(),
    }
}

impl Accounts for GhCli {
    fn current(&self) -> Result<Option<Account>> {
        let answer = self.run("status", &["--json", "hosts"])?;
        let answer: Value = serde_json::from_slice(&answer).map_err(std::io::Error::from)?;
        let accounts = answer["hosts"][HOST].as_array().into_iter().flatten();
        Ok(accounts.into_iter().find(|a| a["active"] == true).and_then(|account| {
            Some(Account {
                login: account["login"].as_str()?.into(),
                confirmed: account["state"] == "success",
            })
        }))
    }

    fn login(&self) -> Result<Option<String>> {
        let out = started(self.command(&["config", "get", "user", "--host", HOST]).output())?;
        // Without an account, `gh` fails because the key does not exist.
        let login = String::from_utf8_lossy(&out.stdout).trim().to_owned();
        Ok((out.status.success() && !login.is_empty()).then_some(login))
    }

    fn profile(&self, login: &str) -> Result<Profile> {
        let (query, login) = (format!("query={PROFILE}"), format!("login={login}"));
        let args = ["api", "graphql", "--hostname", HOST, "-f", &query, "-f", &login];
        let out = started(self.command(&args).output())?;
        // An organization that refuses its part makes `gh` fail, but the rest of the answer is there.
        let answer: Value = serde_json::from_slice(&out.stdout).unwrap_or_default();
        match &answer["data"]["user"] {
            Value::Null => Err(failure(&String::from_utf8_lossy(&out.stderr))),
            user => Ok(profile(user)),
        }
    }

    fn connect(&self, show: &dyn Fn(&str), cancelled: &AtomicBool) -> Result<()> {
        let mut login = self.auth("login");
        login.args(["--web", "--skip-ssh-key"]).stdout(Stdio::null());
        let mut child = started(login.spawn())?;
        let mut output = BufReader::new(child.stderr.take().expect("stderr is piped"));
        let mut said = String::new();
        loop {
            let mut line = String::new();
            if output.read_line(&mut line)? == 0 {
                break;
            }
            if let Some(code) = device_code(&line) {
                show(code);
                break;
            }
            said += &line;
        }
        // `gh` waits for the person, for as long as the code lasts.
        let status = loop {
            if let Some(status) = child.try_wait()? {
                break status;
            }
            if cancelled.load(Ordering::Relaxed) {
                child.kill()?;
                child.wait()?;
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(100));
        };
        output.read_to_string(&mut said)?;
        if status.success() { Ok(()) } else { Err(failure(&said)) }
    }

    fn disconnect(&self, login: &str) -> Result<()> {
        self.run("logout", &["--user", login]).map(drop)
    }
}
