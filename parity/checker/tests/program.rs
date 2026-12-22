//! Runs the `parity` program as the site's workflow does, to check that its arguments go
//! where they should. What each command does is tested beside its code.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::{env, fs, process};

use parity::check;
use parity::disk::{read_json, write_file};
use parity::view::{self, About};

/// A folder of its own for a test, deleted afterwards.
struct Folder(PathBuf);

impl Folder {
    /// Makes one that has a view named `example` in `data`.
    fn new(test: &str) -> Self {
        let folder = env::temp_dir().join(format!("parity-program-{}-{test}", process::id()));
        let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/example");
        let scenario = read_json(&example.join("scenario.json")).unwrap();
        let recording = read_json(&example.join("recording.json")).unwrap();
        let trace = read_json(&example.join("trace.json")).unwrap();
        let (outcome, engine) = check::check_traced(&scenario, &recording);
        let about = About {
            name: "example",
            outcome: &outcome,
            engine: &engine,
        };
        let view = view::build(&about, &scenario, &recording, &trace).unwrap();
        let json = serde_json::to_string(&view).unwrap();
        write_file(&folder.join("data/example.json"), &json).unwrap();
        Self(folder)
    }

    /// Runs the program here.
    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_parity"))
            .args(args)
            .current_dir(&self.0)
            .output()
            .unwrap()
    }

    fn has(&self, file: &str) -> bool {
        self.0.join(file).exists()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn refused(output: &Output) -> bool {
    !output.status.success() && String::from_utf8_lossy(&output.stderr).starts_with("usage:")
}

#[test]
fn a_preview_is_made_with_or_without_mains_data() {
    let folder = Folder::new("preview");
    let site = |site: &str, main_data: &[&str]| {
        let args = [
            "site",
            "preview",
            "data",
            site,
            "comment.md",
            "https://pr",
            "https://main",
        ];
        folder.run(&[&args[..], main_data].concat())
    };
    let comment = || fs::read_to_string(folder.0.join("comment.md")).unwrap();

    assert!(site("alone", &[]).status.success());
    assert!(folder.has("alone/index.html") && folder.has("alone/example.html"));
    assert!(comment().contains("(https://pr/)"), "{}", comment());

    // The same data as main's, so nothing differs.
    assert!(site("same", &["data"]).status.success());
    assert!(folder.has("same/index.html") && !folder.has("same/example.html"));
    assert!(comment().contains("(https://main/)"), "{}", comment());

    assert!(refused(&site("two", &["data", "data"])));
    assert!(!folder.has("two"));
}

#[test]
fn mains_site_is_made_from_its_data() {
    let folder = Folder::new("main");
    assert!(
        folder
            .run(&["site", "main", "data", "site"])
            .status
            .success()
    );
    assert!(folder.has("site/index.html") && folder.has("site/example.html"));
}

#[test]
fn commands_with_something_missing_are_refused() {
    let folder = Folder::new("missing");
    for args in [
        &["data", "traces", "out"][..],
        &["pages", "traces"],
        &["site", "main", "data"],
        &[
            "site",
            "preview",
            "data",
            "site",
            "comment.md",
            "https://pr",
        ],
        &["site"],
        &[],
    ] {
        assert!(refused(&folder.run(args)), "{args:?}");
    }
    assert!(!folder.has("out") && !folder.has("site"));
}
