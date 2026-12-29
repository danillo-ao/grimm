/// Where the person types the code that connects the account.
pub const DEVICE_PAGE: &str = "https://github.com/login/device";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    pub login: String,
    /// GitHub accepted the credential just now. It may be over, or the computer may be offline.
    pub confirmed: bool,
}

/// What GitHub sums up about an account.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Profile {
    pub login: String,
    /// Empty when the person left it out, as the other texts.
    pub name: String,
    pub bio: String,
    pub company: String,
    pub location: String,
    pub website: String,
    pub organizations: Vec<String>,
    /// The year the account was created.
    pub since: String,
    pub followers: u64,
    pub following: u64,
    pub repositories: u64,
    pub stars: u64,
    pub contributions: Contributions,
    /// The ones pinned by the person or, without them, the most popular.
    pub showcase: Vec<Repository>,
}

/// Those of the last year, as GitHub counts them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Contributions {
    pub total: u64,
    pub commits: u64,
    pub pull_requests: u64,
    pub reviews: u64,
    pub issues: u64,
    pub repositories: u64,
    /// Counted by GitHub without saying what they were.
    pub private: u64,
    /// From Sunday to Saturday. The first and the last may be shorter.
    pub weeks: Vec<Vec<Day>>,
    /// Commits by repository, from the one with most.
    pub by_repository: Vec<(String, u64)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Day {
    /// As in `2026-12-29`.
    pub date: String,
    /// From 0, Sunday.
    pub weekday: u8,
    pub count: u64,
    /// From 0, none, to 4. GitHub compares the day with the others of the same person.
    pub level: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Repository {
    /// With its owner, as in `ana/loja`.
    pub name: String,
    pub description: String,
    pub language: String,
    pub private: bool,
    pub stars: u64,
    pub forks: u64,
}

/// The one-time code in a line of `gh`. The sentence around it changes between versions.
pub fn device_code(line: &str) -> Option<&str> {
    line.split(|c: char| !c.is_ascii_alphanumeric() && c != '-').find(|word| {
        word.len() == 9
            && word.bytes().enumerate().all(|(i, b)| match i {
                4 => b == b'-',
                _ => b.is_ascii_uppercase() || b.is_ascii_digit(),
            })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_0013_ca_09_the_code_is_found_in_any_sentence() {
        assert_eq!(device_code("! First copy your one-time code: 1A2B-C3D4"), Some("1A2B-C3D4"));
        assert_eq!(device_code("! One-time code (WXYZ-0099) copied to clipboard"), Some("WXYZ-0099"));
        assert_eq!(device_code("Open this URL: https://github.com/login/device"), None);
        assert_eq!(device_code("one-time code"), None);
    }
}
