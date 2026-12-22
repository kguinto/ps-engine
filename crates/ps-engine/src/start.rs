//! The two steps that start a battle, as Showdown's `start` and its `start` action.
//!
//! The first takes no choices. It writes the log's header, which says what the battle
//! is, then shows both teams for team preview, and asks each player which Pokémon to
//! bring. The second takes those choices. It sends out each side's leads, runs what
//! happens when they come in, and asks for the first turn's moves.
//!
//! The header comes from the regulation's format in ps-data. Of the rules Champions'
//! formats use, only Species Clause and Item Clause write anything, and only formats
//! with exactly those rules are supported. ps-data has only the VGC (doubles) format
//! for each regulation; a singles battle is played in Showdown's Battle Stadium
//! Singles format for it, whose name is made from the regulation's. Its rules are the
//! same but for open team sheets, which write nothing. Players bring 4 Pokémon in
//! doubles and 3 in singles, as Showdown's Flat Rules set them.

use std::borrow::Cow;

use crate::battle::Battle;
use crate::state::Progress;
use crate::{
    Arg, Choices, GameType, LineKind, PokemonId, SideId, StepError, next_turn, switch_in,
    team_choice,
};

/// The rules every Champions format has had, and the lines they write.
const RULESET: [&str; 3] = ["Flat Rules", "VGC Timer", "Open Team Sheets"];
const RULE_LINES: [&str; 2] = [
    "Species Clause: Limit one of each Pokemon",
    "Item Clause: Limit 1 of each item",
];

/// Writes the header and team preview, and asks each side for its team.
pub(crate) fn preview(battle: &mut Battle<'_>) -> Result<(), StepError> {
    let regulation = battle.state.regulation();
    let format = battle
        .patch
        .regulation(regulation.as_str())
        .expect("the battle's regulation is played in its patch")
        .format();
    if format.ruleset != RULESET {
        return Err(StepError::Unported(Cow::Owned(format!(
            "the rules of {}",
            format.name
        ))));
    }
    let game_type = battle.state.game_type();
    let name = match game_type {
        GameType::Doubles => Cow::Borrowed(format.name.as_str()),
        // ps-data has only the VGC format for each regulation. Showdown names the
        // singles one after it, with the same rules but open team sheets, which write
        // nothing.
        GameType::Singles => Cow::Owned(format!("[Gen 9 Champions] BSS Reg {regulation}")),
    };
    battle.add(
        LineKind::GameType,
        vec![Arg::Text(game_type.as_str().into())],
    );
    for side in SideId::ALL {
        let name = battle.state.side(side).name().to_owned();
        let args = vec![
            Arg::Side(side),
            Arg::Text(name.into()),
            Arg::Text("".into()),
            Arg::Text("".into()),
        ];
        battle.add(LineKind::Player, args);
    }
    battle.add(LineKind::Gen, vec![Arg::Number(9)]);
    battle.add(LineKind::Tier, vec![Arg::Text(name.into_owned().into())]);
    for rule in RULE_LINES {
        battle.add(LineKind::Rule, vec![Arg::Text(rule.into())]);
    }
    battle.add(LineKind::ClearPoke, Vec::new());
    for side in SideId::ALL {
        for index in (0..).take(battle.state.side(side).pokemon().len()) {
            let pokemon = battle.pokemon_ref(PokemonId { side, index });
            let args = vec![Arg::Side(side), Arg::Details(pokemon), Arg::Text("".into())];
            battle.add(LineKind::Poke, args);
        }
    }
    let bring = i32::from(game_type.bring());
    battle.add(LineKind::TeamPreview, vec![Arg::Number(bring)]);
    battle.state.progress = Progress::TeamPreview;
    Ok(())
}

/// Takes both teams, sends out the leads, and asks for the first turn's moves.
pub(crate) fn begin(battle: &mut Battle<'_>, choices: &Choices) -> Result<(), StepError> {
    let mut lineups = Vec::new();
    for side in SideId::ALL {
        let size = battle.state.side(side).pokemon().len();
        let bring = battle.state.game_type().bring();
        lineups.push(team_choice::read(side, choices.side(side), size, bring)?);
    }
    for (side, lineup) in SideId::ALL.into_iter().zip(lineups) {
        battle.state.side_mut(side).lineup = lineup;
    }
    battle.add(LineKind::Spacer, Vec::new());
    for side in SideId::ALL {
        let size = battle.state.side(side).lineup().len();
        let args = vec![
            Arg::Side(side),
            Arg::Number(i32::try_from(size).expect("a team has at most 6")),
        ];
        battle.add(LineKind::TeamSize, args);
    }
    battle.add(LineKind::Start, Vec::new());
    // From here, the first Pokémon in each lineup are on the field.
    battle.state.progress = Progress::Move;
    let mut leads = Vec::new();
    for side in SideId::ALL {
        let lineup = battle.state.side(side).lineup().to_vec();
        for index in lineup
            .into_iter()
            .take(battle.state.game_type().active_per_side())
        {
            let id = PokemonId { side, index };
            leads.push(id);
            let pokemon = battle.state.pokemon(id);
            let hp = crate::HpInfo {
                hp: pokemon.hp(),
                max_hp: pokemon.stats().hp,
                status: pokemon.status(),
            };
            let shown = battle.pokemon_ref(id);
            let args = vec![Arg::Pokemon(shown), Arg::Details(shown), Arg::Hp(hp)];
            battle.add_with_hp(id, LineKind::Switch, args);
        }
    }
    // Showdown records each lead's Speed as it comes in, when it queues what happens next.
    for id in &leads {
        let speed = crate::speed::action_speed(&battle.state, *id);
        battle.state.pokemon_mut(*id).set_recorded_speed(speed);
    }
    switch_in::run(battle, &leads)?;
    next_turn::begin(battle)
}
