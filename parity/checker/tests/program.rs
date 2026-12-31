//! Runs the `parity` program as the site's workflow and the nightly random battles do, to
//! check that its arguments go where they should, and that its exit status is right. What
//! each command does is tested beside its code.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::{env, fs, process};

use parity::check;
use parity::disk::{read_json, write_file};
use parity::view::{self, About};
use parity_files::{Repo, Versions};
use serde_json::{Value, json};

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

#[test]
fn explore_reports_every_battle_even_when_one_cant_be_read() {
    let folder = Folder::new("explore");
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/example");
    let mut recording: Value = read_json(&example.join("recording.json")).unwrap();
    // As if recorded on the Showdown the example's patch uses now, so it can be checked.
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let versions = Versions::read(&Repo::at(&root)).unwrap();
    recording["showdown"] = json!(versions.commit(None).unwrap());
    let battle = json!({
        "scenario": read_json::<Value>(&example.join("scenario.json")).unwrap(),
        "recording": recording,
    });
    for number in ["1001", "1003"] {
        let file = folder.0.join(format!("battles/{number}.json"));
        write_file(&file, &battle.to_string()).unwrap();
    }
    write_file(&folder.0.join("battles/1002.json"), "{\"scenario\": 7}").unwrap();

    let output = folder.run(&["explore", "battles", "reports", "1001", "1004"]);
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("1 battle couldn't be checked"), "{stderr}");
    let report: Value = read_json(&folder.0.join("reports/report.json")).unwrap();
    assert_eq!(report["played"], 3, "{report}");
    assert_eq!(report["not_recorded"], json!([1004]));
    assert_eq!(report["not_checked"][0]["number"], 1002);
    let reason = report["not_checked"][0]["reason"].as_str().unwrap();
    assert!(reason.starts_with("invalid type"), "{reason}");
    assert_eq!(report["not_checked"].as_array().unwrap().len(), 1);
    // Both good battles were checked: they match, or they're grouped.
    let grouped: u64 = report["groups"]
        .as_array()
        .unwrap()
        .iter()
        .map(|group| group["count"].as_u64().unwrap())
        .sum();
    assert_eq!(report["matched"].as_u64().unwrap() + grouped, 2, "{report}");
    assert!(folder.has("reports/report.md"));
}
