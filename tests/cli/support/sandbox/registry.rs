use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use knave::language::Language;

use super::Sandbox;
use crate::support::outcome::Outcome;

impl Sandbox {
    const TRANSLATING_CARGO: &str = r#"#!/bin/sh
printf '\n[dependencies]\nfake_json = "1.0.0"\n' >> Cargo.toml
"#;
    pub const VERSIONLESS_CARGO: &str = r#"#!/bin/sh
printf '\n[dependencies]\nfake-json = { path = "elsewhere" }\n' >> Cargo.toml
"#;

    pub fn with_fake_registry(self) -> Self {
        Self::copy_tree(
            &Path::new(Self::FIXTURES).join("registry"),
            &self.directory.join("registry"),
        );
        let config = format!(
            "[source.crates-io]\nreplace-with = \"fixtures\"\n\n[source.fixtures]\ndirectory = \"{}\"\n",
            self.directory.join("registry").display()
        );
        self.with_file("cargo-home/config.toml", &config)
            .with_file(&Language::project_file_name(), "(defproject demo)\n")
            .with_file(
                &format!("src/main.{}", Language::EXTENSION),
                "(defn main ()\n  (println \"hi\"))\n",
            )
    }

    pub fn compiler_with_registry(&self, arguments: &[&str]) -> Outcome {
        let mut command = self.command(Path::new(Self::COMPILER), arguments);
        command.env("CARGO_HOME", self.directory.join("cargo-home"));
        Outcome::of(&mut command)
    }

    pub fn compiler_with_translating_cargo(&self, arguments: &[&str]) -> Outcome {
        self.compiler_with_fake_cargo(Self::TRANSLATING_CARGO, arguments)
    }

    pub fn compiler_with_fake_cargo(&self, script: &str, arguments: &[&str]) -> Outcome {
        let fake_cargo = self.directory.join("translating-bin/cargo");
        fs::create_dir_all(fake_cargo.parent().expect("the fake cargo has a directory"))
            .expect("the sandbox accepts directories");
        fs::write(&fake_cargo, script).expect("the sandbox accepts files");
        fs::set_permissions(&fake_cargo, fs::Permissions::from_mode(Self::EXECUTABLE))
            .expect("the sandbox sets permissions");
        let mut command = self.command(Path::new(Self::COMPILER), arguments);
        command.env("PATH", self.directory.join("translating-bin"));
        Outcome::of(&mut command)
    }

    pub fn project_file_text(&self) -> String {
        fs::read_to_string(self.directory.join(Language::project_file_name()))
            .expect("the project file is readable")
    }
}
