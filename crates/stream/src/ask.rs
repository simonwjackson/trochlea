//! Starts yt-dlp, with a time limit, and brings back what it said.

use std::{
    io::Read,
    os::unix::process::CommandExt,
    path::{Path, PathBuf},
    process::{Child, Command, ExitStatus, Stdio},
    thread,
    time::{Duration, Instant},
};

use trochlea_core::{Trouble, VideoId};

use crate::{
    answer::PRINT,
    errors::{Fault, meaning},
};

const START: &str = include_str!("start.py");
/// `start.py` ends with this when YouTube refuses.
const REFUSED: i32 = 7;
/// The first lookup after YouTube brought out a new player takes ten seconds on a desktop, and longer on a phone.
const LOOKUP: Duration = Duration::from_secs(75);
pub(crate) const START_ONLY: Duration = Duration::from_secs(60);

/// The programs that the app ships beside yt-dlp. On NixOS they come from there.
#[derive(Clone, Debug)]
pub struct Tools {
    pub python: PathBuf,
    /// QuickJS solves the puzzles in YouTube's player. Without it the addresses end after one megabyte.
    pub quickjs: PathBuf,
    /// A list of certificates, for a system that has none.
    pub certificates: Option<PathBuf>,
}

/// How a video is asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Way {
    /// Three requests in the name of a television. The app knows the rest from the watch page.
    Short,
    /// As yt-dlp likes it now. A later version may know better what works than the short way does.
    Usual,
}

/// Clients that yt-dlp would add by itself where YouTube asks for an account. The app never goes around that.
const NOT_AROUND: &str = "-web_embedded,-web_creator,-android,-mweb,-ios_producer";

/// One unpacked version of yt-dlp, with what it needs to run.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Program<'a> {
    pub tools: &'a Tools,
    pub tree: &'a Path,
    pub cache: &'a Path,
}

impl Program<'_> {
    /// The lines that yt-dlp prints for a video. When the short way gives no clear answer, it asks once more in the
    /// usual way. After a refusal nobody asks again.
    pub fn look_up<T>(
        &self,
        video: &VideoId,
        visitor: Option<&str>,
        read: impl Fn(&str) -> Option<T>,
    ) -> Result<T, Fault> {
        let ask = |way| {
            let said = self.run("ask", &arguments(video, visitor, way), LOOKUP)?;
            let unreadable = || {
                Fault::Unclear(Trouble::Changed {
                    what: "streams: no format that plays".to_owned(),
                })
            };
            read(&said).ok_or_else(unreadable)
        };
        match ask(Way::Short) {
            Err(Fault::Unclear(why)) => {
                tracing::info!(%why, "the short lookup was not clear, asking in the usual way");
                ask(Way::Usual)
            }
            clear => clear,
        }
    }

    /// Lets QuickJS read YouTube's current player, so that nobody waits for it later. Asks for no stream.
    pub fn prepare(&self) -> Result<(), Fault> {
        self.run("prepare", &[], LOOKUP * 2).map(drop)
    }

    /// What it calls itself. This is also the proof that it starts.
    pub fn version(&self) -> Result<String, Fault> {
        let said = self.run("ask", &["--version".to_owned()], START_ONLY)?;
        Ok(said.trim().to_owned())
    }

    #[cfg(test)]
    pub fn print_for_a_test(&self, found: &Path, print: &str) -> Result<String, Fault> {
        let found = found.display().to_string();
        let arguments = ["--print", print, "--load-info-json", &found].map(str::to_owned);
        self.run("ask", &arguments, LOOKUP)
    }

    #[cfg(test)]
    pub fn run_for_a_test(&self, limit: Duration) -> Result<String, Fault> {
        self.run("ask", &[], limit)
    }

    fn command(&self, job: &str, arguments: &[String]) -> Command {
        let mut command = Command::new(&self.tools.python);
        // Isolated: nothing that the user has in his own Python can change this one.
        command.args(["-I", "-c", START]).arg(self.tree).arg(job);
        if arguments != ["--version"] {
            command.args([
                "--ignore-config",
                "--no-plugin-dirs",
                "--no-update",
                "--no-js-runtimes",
                "--js-runtimes",
            ]);
            command.arg(format!("quickjs:{}", self.tools.quickjs.display()));
            command.arg("--cache-dir").arg(self.cache);
            command.args(["--socket-timeout", "15", "--extractor-retries", "1"]);
        }
        command.args(arguments);
        if let Some(certificates) = &self.tools.certificates {
            command.env("SSL_CERT_FILE", certificates);
        }
        command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .process_group(0);
        command
    }

    fn run(&self, job: &str, arguments: &[String], limit: Duration) -> Result<String, Fault> {
        let mut child = self.command(job, arguments).spawn().map_err(|why| {
            Fault::Clear(Trouble::Disk {
                why: format!("Python does not start: {why}"),
            })
        })?;
        // Beside each other: a program that fills one of them would wait for ever otherwise.
        let said = child.stdout.take().map(collect);
        let complained = child.stderr.take().map(collect);
        let status = wait(&mut child, limit);
        let text = |reader: Option<thread::JoinHandle<String>>| {
            reader
                .and_then(|reader| reader.join().ok())
                .unwrap_or_default()
        };
        let (said, complained) = (text(said), text(complained));
        match status {
            Some(status) if status.success() => Ok(said),
            Some(status) if status.code() == Some(REFUSED) => Err(Fault::Refused),
            Some(_) => Err(meaning(&complained)),
            None => Err(Fault::Clear(Trouble::NotAnswering)),
        }
    }
}

fn collect(mut from: impl Read + Send + 'static) -> thread::JoinHandle<String> {
    thread::spawn(move || {
        let mut bytes = Vec::new();
        // What came before an error is still worth reading.
        let _ = from.read_to_end(&mut bytes);
        String::from_utf8_lossy(&bytes).into_owned()
    })
}

/// `None` when the time was over. Python and the QuickJS that it started are gone then.
fn wait(child: &mut Child, limit: Duration) -> Option<ExitStatus> {
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Some(status),
            Ok(None) if started.elapsed() < limit => thread::sleep(Duration::from_millis(10)),
            _ => {
                let group = rustix::process::Pid::from_child(child);
                let _ = rustix::process::kill_process_group(group, rustix::process::Signal::KILL);
                let _ = child.wait();
                return None;
            }
        }
    }
}

fn arguments(video: &VideoId, visitor: Option<&str>, way: Way) -> Vec<String> {
    let mut site = match way {
        Way::Short => format!(
            "youtube:player_client=tv_samsung,{NOT_AROUND};player_skip=webpage,initial_data;skip=hls,dash,translated_subs"
        ),
        Way::Usual => {
            format!("youtube:player_client=default,{NOT_AROUND};skip=hls,dash,translated_subs")
        }
    };
    // Always the one that was kept. Without it yt-dlp would make a new one for each lookup.
    let is_id = |c: char| c.is_ascii_alphanumeric() || "-_%=".contains(c);
    if let Some(visitor) = visitor.filter(|id| !id.is_empty() && id.chars().all(is_id)) {
        site.push_str(";visitor_data=");
        site.push_str(visitor);
    }
    [
        "--no-playlist",
        "--no-check-formats",
        "--format",
        "bv*+ba/b/bv*/ba",
        "--print",
        PRINT,
        "--extractor-args",
        &site,
        "--",
        &format!("https://www.youtube.com/watch?v={}", video.as_str()),
    ]
    .map(str::to_owned)
    .into()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_visitor_id_cannot_become_another_setting() {
        let video = VideoId::new("inv0001cloc").unwrap();
        let all = |visitor| arguments(&video, Some(visitor), Way::Short).join(" ");
        assert!(all("Cgt-abc_D%3D%3D").contains(";visitor_data=Cgt-abc_D%3D%3D"));
        assert!(!all("a;player_client=web").contains("visitor_data"));
        assert!(!all("").contains("visitor_data"));
    }

    #[test]
    fn d20_no_way_around_an_account_is_ever_asked_for() {
        let video = VideoId::new("inv0001cloc").unwrap();
        for way in [Way::Short, Way::Usual] {
            let all = arguments(&video, None, way).join(" ");
            assert!(all.contains("-web_embedded") && all.contains("-web_creator"));
            assert!(!all.contains("cookies") && !all.contains("proxy"));
        }
    }
}
