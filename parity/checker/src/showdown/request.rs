//! Writes the engine's requests as Showdown's request JSON, as each side's `activeRequest`.
//!
//! Showdown leaves out a flag that's false, such as `trapped`, from what a Pokémon on
//! the field can do, and so does this. A request changed by a refused choice is marked
//! `update`, and a move its player was told is disabled has an empty `disabledSource`.
//! Showdown adds `noCancel` when only one side is asked something, as when only one side
//! has Pokémon to replace.

use ps_engine::{ActiveOptions, Locked, MoveOption, PokemonInfo, Request, Requests, SideInfo};
use serde_json::{Map, Value, json};

use super::text;
use crate::recording;

/// Both sides' requests.
#[must_use]
pub fn requests(requests: &Requests) -> recording::Requests {
    let mut p1 = request(&requests.p1);
    let mut p2 = request(&requests.p2);
    let waits = |request: &Request| matches!(request, Request::Wait { .. });
    match (waits(&requests.p1), waits(&requests.p2)) {
        (false, true) => p1["noCancel"] = Value::Bool(true),
        (true, false) => p2["noCancel"] = Value::Bool(true),
        _ => {}
    }
    recording::Requests { p1, p2 }
}

/// One side's request.
#[must_use]
pub fn request(request: &Request) -> Value {
    match request {
        Request::TeamPreview { bring, side } => json!({
            "teamPreview": true,
            "maxChosenTeamSize": bring,
            "side": self::side(side),
        }),
        Request::Move {
            active,
            side,
            updated,
        } => {
            let mut request = json!({
                "active": active.iter().map(self::active).collect::<Vec<_>>(),
                "side": self::side(side),
            });
            if *updated {
                request["update"] = Value::Bool(true);
            }
            request
        }
        Request::Switch { slots, side } => json!({
            "forceSwitch": slots,
            "side": self::side(side),
        }),
        Request::Wait { side } => json!({
            "wait": true,
            "side": self::side(side),
        }),
    }
}

fn active(options: &ActiveOptions) -> Value {
    let mut data = Map::new();
    // What a Pokémon is locked into is shown with no PP, target or `disabled`.
    let moves = match options.locked {
        Some(Locked::Recharge) => json!([{ "move": "Recharge", "id": "recharge" }]),
        Some(Locked::Move(id)) => {
            let name = text::effect(ps_engine::Effect::Move(id)).expect("moves have names");
            json!([{ "move": name, "id": id.to_string() }])
        }
        None => options.moves.iter().map(move_option).collect(),
    };
    data.insert("moves".to_owned(), moves);
    let flags = [
        ("trapped", options.trapped),
        ("maybeTrapped", options.maybe_trapped),
        ("maybeDisabled", options.maybe_disabled),
        ("maybeLocked", options.maybe_locked),
        ("canMegaEvo", options.can_mega),
    ];
    for (name, set) in flags {
        if set {
            data.insert(name.to_owned(), Value::Bool(true));
        }
    }
    Value::Object(data)
}

fn move_option(option: &MoveOption) -> Value {
    let mut data = Map::new();
    let name = text::effect(ps_engine::Effect::Move(option.id)).expect("moves have names");
    data.insert("move".to_owned(), Value::String(name));
    data.insert("id".to_owned(), Value::String(option.id.to_string()));
    if let Some((pp, most)) = option.pp {
        data.insert("pp".to_owned(), pp.into());
        data.insert("maxpp".to_owned(), most.into());
    }
    if let Some(target) = option.target {
        let target = serde_json::to_value(target).expect("a target can be written");
        data.insert("target".to_owned(), target);
    }
    data.insert("disabled".to_owned(), Value::Bool(option.disabled));
    if option.refused {
        // Showdown sets it to the source it found, which is always empty, because the
        // moves it looks in don't carry one.
        data.insert("disabledSource".to_owned(), Value::String(String::new()));
    }
    Value::Object(data)
}

fn side(side: &SideInfo) -> Value {
    json!({
        "name": side.name,
        "id": side.id.to_string(),
        "pokemon": side.pokemon.iter().map(|p| pokemon(side, p)).collect::<Vec<_>>(),
    })
}

fn pokemon(side: &SideInfo, pokemon: &PokemonInfo) -> Value {
    let hp = ps_engine::HpInfo {
        hp: pokemon.hp,
        max_hp: pokemon.stats.hp,
        status: pokemon.status,
    };
    let stats = &pokemon.stats;
    json!({
        "ident": format!("{}: {}", side.id, pokemon.name),
        "details": text::details(pokemon.species, pokemon.gender, pokemon.shiny),
        "condition": text::exact_hp(&hp),
        "active": pokemon.active,
        "stats": {
            "atk": stats.atk,
            "def": stats.def,
            "spa": stats.spa,
            "spd": stats.spd,
            "spe": stats.spe,
        },
        "moves": pokemon.moves.iter().map(ToString::to_string).collect::<Vec<_>>(),
        "baseAbility": pokemon.base_ability.to_string(),
        "item": pokemon.item.map(|item| item.to_string()).unwrap_or_default(),
        "pokeball": "pokeball",
        "ability": pokemon.ability.to_string(),
        "commanding": pokemon.commanding,
        "reviving": pokemon.reviving,
    })
}
