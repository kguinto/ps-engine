//! Whether a move can affect each target it reaches, before its accuracy is rolled:
//! Showdown's `hitStepTypeImmunity`, `hitStepTryImmunity` and the start of
//! `hitStepAccuracy`, which `hit_steps.rs` runs in order, each over every target.
//!
//! The target's types can make it immune, unless the move ignores them, as status moves
//! and Scrappy's do; then a Grass type is immune to a powder move such as Spore, then the
//! move's own check can make it immune, as Mean Look's for a Ghost type, then a
//! Dark-type foe is immune to a move made faster by Prankster; then an Ice type to Sheer
//! Cold. Each says so with `-immune`.

use ps_data::{MoveCategory, MoveFlag, Ohko};

use crate::battle::Battle;
use crate::grounded::Grounded;
use crate::moves::{self, Usable};
use crate::type_chart;
use crate::{AbilityId, Arg, Effect, LineKind, PokemonId, Tag, TypeName};

/// Whether the target's types let the move affect it, as Showdown's `runImmunity`, and
/// says so if not and `say` is on (Dragon Darts keeps quiet, `smart_target.rs`). Status
/// moves ignore types unless their data says otherwise, and Scrappy's holder's Normal
/// and Fighting moves ignore them. A Ground move affects only Pokémon on the ground.
pub(crate) fn immunity(
    battle: &mut Battle<'_>,
    usable: &Usable,
    user: PokemonId,
    target: PokemonId,
    say: bool,
) -> bool {
    let data = usable.data;
    if data
        .ignore_immunity
        .unwrap_or(data.category == MoveCategory::Status)
    {
        return true;
    }
    // Showdown lets a typeless move, as Struggle, through any type.
    let Some(kind) = usable.kind else {
        return true;
    };
    let mut args = vec![Arg::Pokemon(battle.pokemon_ref(target))];
    if kind == TypeName::Ground {
        match battle.grounded(target) {
            Grounded::Yes => return true,
            Grounded::Flying | Grounded::MagnetRise | Grounded::AirBalloon => {}
            Grounded::Levitate => {
                let levitate = AbilityId::new("levitate").expect("an ability");
                let from = Arg::Effect(Effect::Ability(levitate));
                args.push(Arg::Tag(Tag::From, Some(Box::new(from))));
            }
        }
    } else {
        let types = battle.state.pokemon(target).types();
        // Scrappy makes its holder's Normal and Fighting moves ignore immunity.
        let scrappy = AbilityId::new("scrappy").expect("an ability");
        let ignored = battle.state.pokemon(user).ability() == scrappy
            && matches!(kind, TypeName::Normal | TypeName::Fighting);
        if ignored || !type_chart::immune(battle.patch, kind, types) {
            return true;
        }
    }
    if say {
        battle.add(LineKind::Immune, args);
    }
    false
}

/// Whether a powder move can affect its target, and says so if not, as the start of
/// Showdown's `hitStepTryImmunity`: a Grass type is immune. Overcoat and Safety Goggles
/// would stop it too, but neither is ported.
pub(crate) fn powder_affects(
    battle: &mut Battle<'_>,
    usable: &Usable,
    user: PokemonId,
    target: PokemonId,
) -> bool {
    if !usable.data.flags.contains(&MoveFlag::Powder)
        || target == user
        || !battle
            .state
            .pokemon(target)
            .types()
            .contains(&TypeName::Grass)
    {
        return true;
    }
    let args = vec![Arg::Pokemon(battle.pokemon_ref(target))];
    battle.add(LineKind::Immune, args);
    false
}

/// Whether a move's own check lets it affect its target, and says so if not, as
/// Showdown's `TryImmunity` event in `hitStepTryImmunity`: Mean Look's, which a Ghost
/// type is immune to.
pub(crate) fn own_check_affects(
    battle: &mut Battle<'_>,
    usable: &Usable,
    target: PokemonId,
) -> bool {
    let Some(check) = moves::try_immunity(usable.id) else {
        return true;
    };
    if check(battle, target) {
        return true;
    }
    let args = vec![Arg::Pokemon(battle.pokemon_ref(target))];
    battle.add(LineKind::Immune, args);
    false
}

/// Whether a move made faster by Prankster can affect its target, and says so if not:
/// a Dark-type foe is immune, as the rest of Showdown's `hitStepTryImmunity`.
pub(crate) fn prankster_affects(
    battle: &mut Battle<'_>,
    usable: &Usable,
    user: PokemonId,
    target: PokemonId,
) -> bool {
    let prankster = AbilityId::new("prankster").expect("an ability");
    let boosted = usable.data.category == MoveCategory::Status
        && battle.state.pokemon(user).ability() == prankster;
    let types = battle.state.pokemon(target).types();
    if !boosted || user.side == target.side || !type_chart::immune_to_prankster(types) {
        return true;
    }
    let immune_anyway = usable
        .data
        .status
        .is_some_and(|status| type_chart::immune_to_status(status, types));
    if !immune_anyway {
        let hint = "Since gen 7, Dark is immune to Prankster moves.";
        battle.add(LineKind::Hint, vec![Arg::Text(hint.into())]);
    }
    battle.add(
        LineKind::Immune,
        vec![Arg::Pokemon(battle.pokemon_ref(target))],
    );
    false
}

/// Whether a one-hit knockout move can affect its target, and says so if not, as the
/// start of Showdown's `hitStepAccuracy`: Sheer Cold doesn't affect Ice types. Showdown
/// also makes a target of a higher level immune, which can't happen at Champions' level
/// 50.
pub(crate) fn ohko_affects(battle: &mut Battle<'_>, usable: &Usable, target: PokemonId) -> bool {
    if usable.data.ohko != Some(Ohko::Ice)
        || !battle
            .state
            .pokemon(target)
            .types()
            .contains(&TypeName::Ice)
    {
        return true;
    }
    let args = vec![
        Arg::Pokemon(battle.pokemon_ref(target)),
        Arg::Tag(Tag::Ohko, None),
    ];
    battle.add(LineKind::Immune, args);
    false
}
