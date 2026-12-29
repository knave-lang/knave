use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use std::{env, fs, thread};

use knave::language::Language;

use super::Sandbox;
use crate::support::outcome::Outcome;
use crate::support::programs::{LOOP_SHAPE, LOOPING_LIBRARY_ROOT};

impl Sandbox {
    const GIT_MESSAGE: &str = "git says:";
    const LINKED_LIBRARY: &str = "linked-lib";
    const LINKED_MODULE: &str = "linked-module";
    const OUTSIDE_FROM_STORE: &str = "../../../../../keymap/src/lib.knv";
    const FIXTURE_COMMIT_DATE: &str = "2026-01-01T00:00:00Z";
    const FAKE_GIT: &str = "#!/bin/sh\necho \"fatal: prompt=$GIT_TERMINAL_PROMPT schemes=$GIT_ALLOW_PROTOCOL ssh=$GIT_SSH_COMMAND\" >&2\nexit 1\n";
    const MASKED_GIT_MESSAGE: &str = "  = note: git says: <message>";
    const PROCESS_POLL: Duration = Duration::from_millis(50);

    pub fn with_git_library(self, commit_override: Option<&str>) -> (Self, String) {
        let sandbox = self.with_fixture_tree("libraries");
        let commit = sandbox.git_repository("keymap");
        let project = format!(
            "(defproject app (libraries (keymap :git \"../keymap.git\" :rev \"{}\")))\n",
            commit_override.unwrap_or(&commit)
        );
        let sandbox = sandbox.with_file(
            &format!("git-app/{}", Language::project_file_name()),
            &project,
        );
        (sandbox, commit)
    }

    pub fn with_one_git_library(self, library: &str, url: &str) -> Self {
        self.with_fixture_tree("libraries")
            .with_one_git_library_from_tree(library, url)
    }

    pub fn with_one_git_library_from_tree(self, library: &str, url: &str) -> Self {
        let commit = self.git_repository(library);
        let project =
            format!("(defproject app (libraries ({library} :git \"{url}\" :rev \"{commit}\")))\n");
        self.with_file(
            &format!("git-app/{}", Language::project_file_name()),
            &project,
        )
    }

    pub fn with_looping_git_library(self) -> Self {
        self.with_file(
            &format!("looping/{}", Language::project_file_name()),
            "(defproject looping)\n",
        )
        .with_file("looping/src/lib.knv", LOOPING_LIBRARY_ROOT)
        .with_file("looping/src/shapes/loops.knv", LOOP_SHAPE)
        .with_one_git_library_from_tree("looping", "../looping.git")
    }

    pub fn git_repository(&self, library: &str) -> String {
        let source = format!("{library}-source");
        Self::copy_tree(&self.directory.join(library), &self.directory.join(&source));
        if library == Self::LINKED_LIBRARY {
            std::os::unix::fs::symlink("..", self.directory.join(&source).join("outer"))
                .expect("the sandbox accepts symbolic links");
        }
        if library == Self::LINKED_MODULE {
            std::os::unix::fs::symlink(
                Self::OUTSIDE_FROM_STORE,
                self.directory.join(&source).join("src/other.knv"),
            )
            .expect("the sandbox accepts symbolic links");
        }
        self.git(&source, &["init", "--quiet"]);
        self.git(&source, &["add", "--all"]);
        self.git(
            &source,
            &["commit", "--quiet", "--message", "Add the library"],
        );
        let commit = self.git(&source, &["rev-parse", "HEAD"]);
        let bare = format!("{library}.git");
        self.git(".", &["clone", "--quiet", "--bare", &source, &bare]);
        commit
    }

    pub fn git(&self, working_directory: &str, arguments: &[&str]) -> String {
        let output = Command::new("git")
            .args(arguments)
            .current_dir(self.directory.join(working_directory))
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_AUTHOR_NAME", "Fixture Author")
            .env("GIT_AUTHOR_EMAIL", "author@example.com")
            .env("GIT_COMMITTER_NAME", "Fixture Author")
            .env("GIT_COMMITTER_EMAIL", "author@example.com")
            .env("GIT_AUTHOR_DATE", Self::FIXTURE_COMMIT_DATE)
            .env("GIT_COMMITTER_DATE", Self::FIXTURE_COMMIT_DATE)
            .output()
            .expect("git starts");
        assert!(
            output.status.success(),
            "git {arguments:?} fails: {output:?}"
        );
        String::from_utf8(output.stdout)
            .expect("git prints text")
            .trim()
            .to_string()
    }

    pub fn git_store(&self) -> PathBuf {
        self.directory
            .join(Self::CACHE_DIRECTORY)
            .join(Language::NAME)
            .join("git")
    }

    pub fn without_git_messages(stderr: &str) -> String {
        stderr
            .lines()
            .map(|line| {
                if line.contains(Self::GIT_MESSAGE) {
                    Self::MASKED_GIT_MESSAGE
                } else {
                    line
                }
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    pub fn compiler_with_fake_git(&self, ssh_command: Option<&str>) -> Outcome {
        let mut command = self.compiler_with_git_script(Self::FAKE_GIT, &["check"]);
        if let Some(ssh_command) = ssh_command {
            command.env("GIT_SSH_COMMAND", ssh_command);
        }
        Outcome::of(&mut command)
    }

    pub fn compiler_with_silent_git(&self, arguments: &[&str]) -> Outcome {
        let script = format!("#!/bin/sh\nexec {} 30\n", Self::sleep_command().display());
        Outcome::of(&mut self.compiler_with_git_script(&script, arguments))
    }

    pub fn check_with_a_lingering_git_child(&self) -> (Child, PathBuf) {
        let pid_file = self.directory.join("lingering.pid");
        let script = format!(
            "#!/bin/sh\n{} 30 &\necho $! > {}\nwait\n",
            Self::sleep_command().display(),
            pid_file.display()
        );
        let compiler = self
            .compiler_with_git_script(&script, &["check"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("the compiler starts");
        (compiler, pid_file)
    }

    pub fn check_ignoring_hangups_from_its_git(&self) -> Outcome {
        let script = format!(
            "#!/bin/sh\nkill -HUP $PPID\nexec {} \"$@\"\n",
            Self::command_on_path("git").display()
        );
        let mut command = self.compiler_with_git_script(&script, &["check"]);
        unsafe {
            command.pre_exec(|| {
                libc::signal(libc::SIGHUP, libc::SIG_IGN);
                Ok(())
            })
        };
        Outcome::of(&mut command)
    }

    fn compiler_with_git_script(&self, script: &str, arguments: &[&str]) -> Command {
        let fake_git = self.directory.join("fake-bin/git");
        fs::create_dir_all(fake_git.parent().expect("the fake git has a directory"))
            .expect("the sandbox accepts directories");
        fs::write(&fake_git, script).expect("the sandbox accepts files");
        fs::set_permissions(&fake_git, fs::Permissions::from_mode(Self::EXECUTABLE))
            .expect("the sandbox sets permissions");
        let mut command = self.command(Path::new(Self::COMPILER), arguments);
        command
            .current_dir(self.directory.join("git-app"))
            .env("PATH", self.directory.join("fake-bin"))
            .env_remove("GIT_SSH_COMMAND");
        command
    }

    fn sleep_command() -> PathBuf {
        Self::command_on_path("sleep")
    }

    fn command_on_path(name: &str) -> PathBuf {
        env::split_paths(&env::var_os("PATH").expect("the tests have a PATH"))
            .map(|directory| directory.join(name))
            .find(|command| command.is_file())
            .unwrap_or_else(|| panic!("`{name}` is on the PATH"))
    }

    pub fn process_written_to(pid_file: &Path) -> libc::pid_t {
        let deadline = Instant::now() + Self::INPUT_PATIENCE;
        while Instant::now() < deadline {
            let written = fs::read_to_string(pid_file).unwrap_or_default();
            if let Ok(process) = written.trim().parse() {
                return process;
            }
            thread::sleep(Self::PROCESS_POLL);
        }
        panic!("the fake git writes its child's id");
    }

    pub fn terminate(process: &Child) {
        let process = libc::pid_t::try_from(process.id()).expect("a process id fits a `pid_t`");
        unsafe { libc::kill(process, libc::SIGTERM) };
    }
}
