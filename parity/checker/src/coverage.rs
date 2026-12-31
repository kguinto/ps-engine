//! What the site's pages (`pages/`) know about Showdown's code: what the scenarios test
//! (`exercised.rs`), what's verified (`verified.rs`), what isn't counted, from
//! `parity/coverage-excluded.toml`, what people call each effect, and how far the engine
//! has ported each one. The site's data has it as `coverage.json`.
//!
//! A field added since the site was first made has a default, so data written before it
//! still reads: the pages say it isn't counted.

use std::collections::BTreeMap;

use parity_files::{Exclusion, Repo, exclusions};
use ps_engine::Porting;
use serde::{Deserialize, Serialize};

use crate::disk::read_json;
use crate::exercised::Exercised;
use crate::report::{Random, Status};
use crate::verified::Verified;

/// What the scenarios test, with what isn't counted. The site's data has it as
/// `coverage.json`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Coverage {
    /// What the scenarios test.
    pub exercised: Exercised,
    /// What isn't counted.
    pub excluded: Vec<Exclusion>,
    /// What people call the effects, from ps-data. A condition only has an id.
    pub names: BTreeMap<String, Name>,
    /// How the random battles went when `status.json` was last written.
    pub random: Random,
    /// What the scenarios the engine matches run. Not measured in data from before it was.
    #[serde(default)]
    pub verified: Verified,
    /// How far the engine has each effect with code, by name. Empty in data from before it
    /// was counted.
    #[serde(default)]
    pub ported: BTreeMap<String, Porting>,
}

/// What people call an effect.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Name {
    /// Such as `Leftovers`.
    pub name: String,
    /// What it does, in a sentence.
    pub about: String,
}

impl Coverage {
    /// Reads the repo's files, and the status files made from them.
    ///
    /// # Errors
    ///
    /// If one can't be read.
    pub fn read(repo: &Repo) -> Result<Self, String> {
        if !repo.exercised().exists() || !repo.status().exists() {
            return Err(format!(
                "{} has no status yet: run `cargo xtask parity check --write`, then \
                 `cargo xtask parity coverage`",
                repo.status_folder().display()
            ));
        }
        let excluded = exclusions(repo)?;
        let exercised: Exercised = read_json(&repo.exercised())?;
        let status: Status = read_json(&repo.status())?;
        let verified = if repo.verified().exists() {
            read_json(&repo.verified())?
        } else {
            Verified::default()
        };
        let names = exercised
            .effects
            .keys()
            .filter_map(|effect| Some((effect.clone(), name(effect)?)))
            .collect();
        Ok(Self {
            exercised,
            excluded,
            names,
            random: status.random,
            verified,
            ported: ps_engine::effects_with_code()
                .map(|(effect, porting)| (effect.to_owned(), porting))
                .collect(),
        })
    }

    /// Whether the engine has an effect, needs nothing for it yet (quiet), or has nothing to
    /// port because Showdown has no code for it, as for a move that only its data describes.
    /// That relies on the engine's list of effects with code being complete, which
    /// `cargo xtask parity coverage` writes and CI checks. False in data from before porting
    /// was counted.
    #[must_use]
    pub fn is_ported(&self, name: &str) -> bool {
        !self.ported.is_empty()
            && matches!(
                self.ported.get(name),
                Some(Porting::Ported | Porting::Quiet) | None
            )
    }

    /// What people call an effect, or its id.
    #[must_use]
    pub fn name<'a>(&'a self, effect: &'a str) -> &'a str {
        self.names.get(effect).map_or_else(
            || effect.split_once(':').map_or(effect, |(_, id)| id),
            |name| &name.name,
        )
    }
}

/// An effect's name in the newest patch.
fn name(effect: &str) -> Option<Name> {
    let (kind, id) = effect.split_once(':')?;
    let patch = ps_data::latest();
    let (name, about) = match kind {
        "ability" => patch.abilities.get(id).map(|a| (&a.name, &a.short_desc)),
        "item" => patch.items.get(id).map(|i| (&i.name, &i.short_desc)),
        "move" => patch.moves.get(id).map(|m| (&m.name, &m.short_desc)),
        _ => None,
    }?;
    Some(Name {
        name: name.clone(),
        about: about.clone(),
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use std::path::Path;

    use parity_files::{Answer, Block, ExcludedOutcome, ExclusionKind};

    use super::*;
    use crate::exercised::{Effect, EngineClass};

    /// An ability that ran, with a block missed, an item that never ran, a class of the battle
    /// engine with a method not run and a block missed, and exclusions of both. A scenario the
    /// engine matches tests the ability, but it isn't verified, and of the class, all but two
    /// methods are. The ability is ported, and the item quiet.
    pub(crate) fn coverage() -> Coverage {
        let drizzle = Effect {
            subject_of: vec!["turn/rain".to_owned()],
            scenarios: vec!["gone/x".to_owned(), "turn/rain".to_owned()],
            random: 20,
            missed: BTreeMap::from([("onEnd".to_owned(), vec!["return;".to_owned()])]),
            ..Effect::default()
        };
        let unused = Effect {
            not_run: vec!["onTakeItem".to_owned()],
            ..Effect::default()
        };
        let pokemon = EngineClass {
            methods: 97,
            not_run: vec!["getNature".to_owned()],
            missed: BTreeMap::from([("heal".to_owned(), vec!["return <b>;".to_owned()])]),
            spans: BTreeMap::new(),
        };
        Coverage {
            exercised: Exercised {
                showdown: "abc1234".to_owned(),
                random_battles: 1000,
                random_counted_to: 20,
                effects: BTreeMap::from([
                    ("ability:drizzle".to_owned(), drizzle),
                    ("item:unused".to_owned(), unused),
                ]),
                engine: BTreeMap::from([("pokemon".to_owned(), pokemon)]),
                outcomes: BTreeMap::new(),
            },
            excluded: vec![
                Exclusion {
                    kind: ExclusionKind::NotInChampions,
                    reason: "nothing has it".to_owned(),
                    effects: vec!["ability:airlock".to_owned()],
                    blocks: vec![],
                    needs: vec![],
                    outcomes: vec![],
                },
                Exclusion {
                    kind: ExclusionKind::NotInChampions,
                    reason: "no Z-Moves".to_owned(),
                    effects: vec![],
                    outcomes: vec![ExcludedOutcome {
                        effect: "engine".to_owned(),
                        question: "crit".to_owned(),
                        answer: Answer::Yes(true),
                    }],
                    blocks: vec![
                        Block {
                            effect: "move:taunt".to_owned(),
                            callback: "onHit".to_owned(),
                            code: Some("throw;".to_owned()),
                        },
                        Block {
                            effect: "move:curse".to_owned(),
                            callback: "onEnd".to_owned(),
                            code: None,
                        },
                        Block {
                            effect: "engine:pokemon".to_owned(),
                            callback: "getNature".to_owned(),
                            code: Some("x;".to_owned()),
                        },
                    ],
                    needs: vec![],
                },
                Exclusion {
                    kind: ExclusionKind::LeftOut,
                    reason: "the turn limit, in `tie`".to_owned(),
                    effects: vec![],
                    outcomes: vec![],
                    blocks: ["a;", "b;"]
                        .map(|code| Block {
                            effect: "engine:battle".to_owned(),
                            callback: "tie".to_owned(),
                            code: Some(code.to_owned()),
                        })
                        .to_vec(),
                    needs: vec![],
                },
            ],
            names: BTreeMap::from([(
                "ability:drizzle".to_owned(),
                Name {
                    name: "Drizzle".to_owned(),
                    about: "Sets rain".to_owned(),
                },
            )]),
            random: Random {
                battles: 10,
                matched: 3,
                average: 0,
                stopped_by: BTreeMap::from([("unported: rain".to_owned(), 7)]),
            },
            verified: verified(),
            ported: BTreeMap::from([
                ("ability:drizzle".to_owned(), Porting::Ported),
                ("item:unused".to_owned(), Porting::Quiet),
            ]),
        }
    }

    /// What's verified in [`coverage`]: the ability isn't, and all but two methods are.
    fn verified() -> Verified {
        Verified {
            showdown: "abc1234".to_owned(),
            scenarios: vec!["turn/rain".to_owned()],
            effects: BTreeMap::from([(
                "ability:drizzle".to_owned(),
                Effect {
                    subject_of: vec!["turn/rain".to_owned()],
                    scenarios: vec!["turn/rain".to_owned()],
                    missed: BTreeMap::from([("onEnd".to_owned(), vec!["return;".to_owned()])]),
                    ..Effect::default()
                },
            )]),
            engine: BTreeMap::from([(
                "pokemon".to_owned(),
                EngineClass {
                    methods: 97,
                    not_run: vec!["getNature".to_owned(), "heal".to_owned()],
                    ..EngineClass::default()
                },
            )]),
            outcomes: BTreeMap::new(),
        }
    }

    #[test]
    fn site_data_from_before_verified_or_ported_were_counted_still_reads() {
        let mut data = serde_json::to_value(coverage()).unwrap();
        let fields = data.as_object_mut().unwrap();
        fields.remove("verified");
        fields.remove("ported");
        let old: Coverage = serde_json::from_value(data).unwrap();
        assert!(!old.verified.is_measured() && old.ported.is_empty());
        assert_eq!(old.exercised, coverage().exercised);
    }

    #[test]
    fn what_comes_from_the_repo_and_game_data_can_be_read() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        assert!(!exclusions(&Repo::at(&root)).unwrap().is_empty());
        let names = Coverage {
            names: ["item:leftovers"]
                .into_iter()
                .filter_map(|effect| Some((effect.to_owned(), name(effect)?)))
                .collect(),
            ..Coverage::default()
        };
        assert_eq!(names.name("item:leftovers"), "Leftovers");
        assert_eq!(names.name("condition:brn"), "brn");
        assert!(
            ps_engine::effects_with_code()
                .any(|(effect, porting)| effect == "condition:par" && porting == Porting::Ported)
        );
    }

    #[test]
    fn missing_status_files_say_how_to_make_them() {
        let root = std::env::temp_dir().join(format!("parity-coverage-{}", std::process::id()));
        let why = Coverage::read(&Repo::at(&root)).unwrap_err();
        assert!(
            why.contains("run `cargo xtask parity check --write`"),
            "{why}"
        );
    }
}
