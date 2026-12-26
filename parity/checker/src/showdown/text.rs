//! How Showdown writes the things it names: species, moves, abilities, items and
//! conditions, a Pokémon's details and its HP.
//!
//! Names come from ps-data, except weather's: Showdown names a weather condition
//! differently from the move that makes it (`SunnyDay`, not `Sunny Day`), and ps-data
//! only has the move.

use ps_data::{Version, data};
use ps_engine::{ConditionId, Effect, Gender, HpInfo, SpeciesId};

/// The name of the newest version of something.
fn newest<T>(versions: &[Version<T>]) -> &T {
    &versions
        .last()
        .expect("everything in ps-data has a version")
        .data
}

/// A species' name, such as `Rotom-Wash` or `Vivillon-Polar`.
///
/// # Panics
///
/// Never: a species id is always in ps-data.
#[must_use]
pub fn species(id: SpeciesId) -> String {
    let data = data();
    if let Some(versions) = data.pokedex.get(id.as_str()) {
        return newest(versions).name.clone();
    }
    // A forme that only looks different is listed by name under its species.
    data.pokedex
        .values()
        .flat_map(|versions| newest(versions).cosmetic_formes.iter().flatten())
        .find(|name| ps_data::to_id(name) == id.as_str())
        .cloned()
        .expect("a species id is in ps-data")
}

/// The name of a move, ability, item or condition, as Showdown writes the effect on its
/// own.
///
/// # Errors
///
/// For a condition whose name this doesn't know.
pub fn effect(effect: Effect) -> Result<String, String> {
    let data = data();
    Ok(match effect {
        Effect::Move(id) => newest(&data.moves[id.as_str()]).name.clone(),
        Effect::Ability(id) => newest(&data.abilities[id.as_str()]).name.clone(),
        Effect::Item(id) => newest(&data.items[id.as_str()]).name.clone(),
        Effect::Condition(id) => condition(id)?.to_owned(),
    })
}

/// An effect with its kind, as Showdown writes it after `[from]`: `ability: Drought`.
///
/// # Errors
///
/// For a condition whose name this doesn't know.
pub fn full_effect(effect: Effect) -> Result<String, String> {
    let name = self::effect(effect)?;
    Ok(match effect {
        Effect::Move(_) => format!("move: {name}"),
        Effect::Ability(_) => format!("ability: {name}"),
        Effect::Item(_) => format!("item: {name}"),
        Effect::Condition(_) => name,
    })
}

fn condition(id: ConditionId) -> Result<&'static str, String> {
    Ok(match id.as_str() {
        "raindance" => "RainDance",
        "sunnyday" => "SunnyDay",
        "sandstorm" => "Sandstorm",
        "snowscape" => "Snowscape",
        "recoil" => "Recoil",
        "drain" => "drain",
        "brn" => "brn",
        "psn" => "psn",
        "confusion" => "confusion",
        "lockedmove" => "lockedmove",
        // Showdown names Heal Block's condition after the move, with its kind.
        "healblock" => "move: Heal Block",
        // Showdown looks up a condition named after Steel Beam, or after a move that
        // crashes, which doesn't exist, so it writes the id it was given.
        "steelbeam" => "steelbeam",
        "highjumpkick" => "highjumpkick",
        "axekick" => "axekick",
        "supercellslam" => "supercellslam",
        other => return Err(format!("how Showdown names the condition {other}")),
    })
}

/// What a Pokémon looks like: `Garchomp, L50, M, shiny`. Champions battles are always
/// at level 50.
#[must_use]
pub fn details(species: SpeciesId, gender: Gender, shiny: bool) -> String {
    let mut name = self::species(species);
    // Showdown shows these formes as their base species.
    if let Some(base) = ["Greninja-Bond", "Rockruff-Dusk"]
        .iter()
        .find(|forme| **forme == name)
    {
        name = base.split('-').next().unwrap_or(base).to_owned();
    }
    let gender = match gender {
        Gender::M => ", M",
        Gender::F => ", F",
        Gender::N => "",
    };
    let shiny = if shiny { ", shiny" } else { "" };
    format!("{name}, L50{gender}{shiny}")
}

/// HP as its own player sees it: `183/185`, with the status after it, or `0 fnt`.
#[must_use]
pub fn exact_hp(hp: &HpInfo) -> String {
    if hp.hp == 0 {
        return "0 fnt".to_owned();
    }
    with_status(format!("{}/{}", hp.hp, hp.max_hp), *hp)
}

/// HP as everyone else sees it, by Champions' rule: a percentage rounded down, but at
/// least 1, marked at exactly 20 and 50 to say which side of it the HP really is.
#[must_use]
pub fn shared_hp(hp: &HpInfo) -> String {
    if hp.hp == 0 {
        return "0 fnt".to_owned();
    }
    let (now, most) = (u32::from(hp.hp), u32::from(hp.max_hp));
    let percent = (100 * now / most).max(1);
    let mark = match percent {
        20 if now * 5 > most => "y",
        20 => "r",
        50 if now * 2 > most => "g",
        50 => "y",
        _ => "",
    };
    with_status(format!("{percent}/100{mark}"), *hp)
}

fn with_status(text: String, hp: HpInfo) -> String {
    match hp.status {
        None => text,
        Some(status) => {
            let status = serde_json::to_value(status).expect("a status can be written");
            format!("{text} {}", status.as_str().unwrap_or_default())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hp(hp: u16, max_hp: u16) -> HpInfo {
        HpInfo {
            hp,
            max_hp,
            status: None,
        }
    }

    #[test]
    fn shared_hp_follows_champions() {
        assert_eq!(shared_hp(&hp(183, 183)), "100/100");
        assert_eq!(shared_hp(&hp(1, 183)), "1/100");
        assert_eq!(shared_hp(&hp(41, 200)), "20/100y");
        assert_eq!(shared_hp(&hp(40, 200)), "20/100r");
        assert_eq!(shared_hp(&hp(101, 200)), "50/100g");
        assert_eq!(shared_hp(&hp(100, 200)), "50/100y");
        assert_eq!(shared_hp(&hp(0, 200)), "0 fnt");
    }

    #[test]
    fn formes_have_their_own_names() {
        let id = |id| SpeciesId::new(id).unwrap();
        assert_eq!(species(id("vivillonpolar")), "Vivillon-Polar");
        assert_eq!(
            details(id("rotomwash"), Gender::N, false),
            "Rotom-Wash, L50"
        );
        assert_eq!(
            details(id("garchomp"), Gender::M, true),
            "Garchomp, L50, M, shiny"
        );
    }
}
