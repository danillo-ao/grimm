//! Runs the system `git` (ADR 0002). Shared by the infrastructure of every context.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use crate::program::hide_window;
use crate::{Error, Result};

/// Splits on the unit separator; free text goes last so it can contain anything.
pub fn fields<const N: usize>(record: &str) -> Option<[&str; N]> {
    record.splitn(N, '\x1f').collect::<Vec<_>>().try_into().ok()
}

pub struct Git<'a> {
    pub root: &'a Path,
}

impl Git<'_> {
    pub fn bytes(&self, args: &[&str]) -> Result<Vec<u8>> {
        self.checked(args, None)
    }

    pub fn text(&self, args: &[&str]) -> Result<String> {
        Ok(String::from_utf8_lossy(&self.bytes(args)?).into_owned())
    }

    pub fn line(&self, args: &[&str]) -> Result<String> {
        Ok(self.text(args)?.trim_end_matches(['\r', '\n']).to_owned())
    }

    pub fn with_input(&self, args: &[&str], input: &[u8]) -> Result<String> {
        let out = self.bytes_with_input(args, input)?;
        Ok(String::from_utf8_lossy(&out).trim_end().to_owned())
    }

    pub fn bytes_with_input(&self, args: &[&str], input: &[u8]) -> Result<Vec<u8>> {
        self.checked(args, Some(input))
    }

    pub fn succeeds(&self, args: &[&str]) -> Result<bool> {
        Ok(self.output(args, None)?.status.success())
    }

    pub fn git_dir(&self) -> Result<PathBuf> {
        Ok(self.line(&["rev-parse", "--absolute-git-dir"])?.into())
    }

    /// What a `diff` says. With `--no-index`, finding a difference is a failure of code 1.
    pub fn difference(&self, args: &[&str]) -> Result<String> {
        let out = self.output(args, None)?;
        let differs = out.status.code() == Some(1) && !out.stdout.is_empty();
        let said = if differs { out.stdout } else { Self::said(args, out)? };
        Ok(String::from_utf8_lossy(&said).into_owned())
    }

    fn checked(&self, args: &[&str], input: Option<&[u8]>) -> Result<Vec<u8>> {
        Self::said(args, self.output(args, input)?)
    }

    fn said(args: &[&str], out: Output) -> Result<Vec<u8>> {
        if out.status.success() {
            return Ok(out.stdout);
        }
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_owned();
        let stdout = String::from_utf8_lossy(&out.stdout).trim().to_owned();
        Err(Error::Git {
            command: args[0].to_owned(),
            message: if stderr.is_empty() { stdout } else { stderr },
        })
    }

    fn output(&self, args: &[&str], input: Option<&[u8]>) -> Result<Output> {
        // `stash` cleans untracked files with a `:/` of its own, which would be taken for a file name.
        let pathspecs = if args[0] == "stash" { "--no-literal-pathspecs" } else { "--literal-pathspecs" };
        let mut command = Command::new("git");
        command
            .arg("-C")
            .arg(self.root)
            .args([pathspecs, "-c", "core.quotepath=false"])
            .args(args)
            .env("LC_ALL", "C")
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_OPTIONAL_LOCKS", "0")
            // `--continue` must take the prepared message instead of opening an editor.
            .env("GIT_EDITOR", "true")
            .stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        hide_window(&mut command);
        let mut child = command.spawn().map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => Error::GitMissing,
            _ => Error::Io(e),
        })?;
        let pipe = child.stdin.take();
        std::thread::scope(|scope| {
            // On its own thread: `cat-file --batch` prints while it reads, and both pipes could fill up.
            let writer = input.zip(pipe).map(|(input, mut pipe)| scope.spawn(move || pipe.write_all(input)));
            let output = child.wait_with_output()?;
            if let Some(writer) = writer {
                writer.join().expect("writing does not panic")?;
            }
            Ok(output)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_that_prints_while_it_reads_does_not_hang() {
        let dir = tempfile::TempDir::new().unwrap();
        let git = Git { root: dir.path() };
        git.bytes(&["init", "-q"]).unwrap();
        let hash = git.with_input(&["hash-object", "-w", "--stdin"], &[b'a'; 100]).unwrap();
        // More than a pipe holds, on both ways.
        let count = 20_000;
        let asked = format!("{hash}\n").repeat(count);
        let answer = git.bytes_with_input(&["cat-file", "--batch"], asked.as_bytes()).unwrap();
        assert_eq!(answer.len(), count * (hash.len() + " blob 100\n".len() + 101));
    }
}
