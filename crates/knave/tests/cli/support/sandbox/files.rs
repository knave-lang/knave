use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use super::Sandbox;

const UNREADABLE_SOURCE: &[u8] = b"\xff\xfe";

impl Sandbox {
    pub const EXECUTABLE: u32 = 0o755;
    pub const READ_ONLY: u32 = 0o444;
    pub const PRIVATE_FILE: u32 = 0o600;
    pub const UNWRITABLE_DIRECTORY: u32 = 0o555;
    pub const NO_ACCESS: u32 = 0o000;
    pub const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures");
    pub const GIT_FOLDER: &str = ".git";
    const SANDBOX_MASK: &str = "<sandbox>";

    pub fn with_file(self, name: &str, source: &str) -> Self {
        let path = self.directory.join(name);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("the sandbox accepts directories");
        }
        fs::write(path, source).expect("the sandbox accepts files");
        self
    }

    pub fn with_executable(self, name: &str, script: &str) -> Self {
        let sandbox = self.with_file(name, script);
        let permissions = fs::Permissions::from_mode(Self::EXECUTABLE);
        fs::set_permissions(sandbox.directory.join(name), permissions)
            .expect("the sandbox marks files executable");
        sandbox
    }

    pub fn with_unreadable_entry(self) -> Self {
        self.with_unreadable_file("src/main.knv")
    }

    pub fn with_unreadable_file(self, path: &str) -> Self {
        let file = self.directory.join(path);
        fs::create_dir_all(file.parent().expect("a file has a folder"))
            .expect("the sandbox accepts directories");
        fs::write(file, UNREADABLE_SOURCE).expect("the sandbox accepts a source file");
        self
    }

    pub fn with_fixture_tree(self, name: &str) -> Self {
        Self::copy_tree(&Path::new(Self::FIXTURES).join(name), &self.directory);
        self
    }

    pub fn copy_tree(from: &Path, to: &Path) {
        fs::create_dir_all(to).expect("the sandbox accepts directories");
        for entry in fs::read_dir(from).expect("the fixture tree is readable") {
            let entry = entry.expect("the fixture tree lists its entries");
            let target = to.join(entry.file_name());
            if entry.path().is_dir() {
                Self::copy_tree(&entry.path(), &target);
            } else {
                fs::copy(entry.path(), target).expect("the sandbox accepts files");
            }
        }
    }

    pub fn without_file(self, name: &str) -> Self {
        fs::remove_file(self.directory.join(name)).expect("the sandbox removes files");
        self
    }

    pub fn without_directory(self, name: &str) -> Self {
        fs::remove_dir_all(self.directory.join(name)).expect("the sandbox removes directories");
        self
    }

    pub fn delete_directory(&self, name: &str) {
        fs::remove_dir_all(self.directory.join(name)).expect("the sandbox removes directories");
    }

    pub fn contents(&self, name: &str) -> String {
        fs::read_to_string(self.directory.join(name)).expect("the sandbox file is readable")
    }

    pub fn written_file(&self, name: &str) -> String {
        fs::read_to_string(self.directory.join(name)).expect("the command wrote the file")
    }

    pub fn project_files(&self, directory: &str) -> Vec<String> {
        self.files_under(directory)
            .into_iter()
            .filter(|file| !Path::new(file).starts_with(Self::GIT_FOLDER))
            .collect()
    }

    pub fn files_under(&self, directory: &str) -> Vec<String> {
        let root = self.directory.join(directory);
        let mut pending = vec![root.clone()];
        let mut files = Vec::new();
        while let Some(folder) = pending.pop() {
            for entry in fs::read_dir(&folder).expect("the sandbox folder is readable") {
                let path = entry.expect("the sandbox folder lists").path();
                if path.is_dir() {
                    pending.push(path);
                } else {
                    let relative = path.strip_prefix(&root).expect("the file is inside");
                    files.push(relative.display().to_string());
                }
            }
        }
        files.sort();
        files
    }

    pub fn files_with_bytes(&self, directory: &str) -> Vec<(String, Vec<u8>)> {
        self.project_files(directory)
            .into_iter()
            .map(|file| {
                let bytes = fs::read(self.directory.join(directory).join(&file))
                    .expect("the sandbox file is readable");
                (file, bytes)
            })
            .collect()
    }

    pub fn files_with_contents(&self, directory: &str) -> Vec<(String, String)> {
        self.project_files(directory)
            .into_iter()
            .map(|file| {
                let text = self.contents(&format!("{directory}/{file}"));
                (file, text)
            })
            .collect()
    }

    pub fn masked(&self, text: &str) -> String {
        let canonical = fs::canonicalize(&self.directory).expect("the sandbox resolves");
        [canonical, self.directory.clone()]
            .iter()
            .fold(text.to_string(), |masked, spelling| {
                masked.replace(&spelling.display().to_string(), Self::SANDBOX_MASK)
            })
    }
}
