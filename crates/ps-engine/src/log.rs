//! What happened during a step, one line at a time.
//!
//! The lines follow Showdown's battle log: a kind of line with a list of
//! arguments, in the same order. The arguments are typed rather than text, so
//! nothing has to parse them back.

use std::borrow::Cow;

use serde::{Deserialize, Serialize};

use crate::{BoostStat, Effect, MoveId, PokemonId, Position, SideId, SpeciesId, StatusId};

/// A line in the log.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LogEntry {
    /// Everyone sees the same line.
    Line(Line),
    /// One side sees more than everyone else, such as exact HP.
    Split {
        /// The side that sees the secret line.
        side: SideId,
        /// What that side sees.
        secret: Line,
        /// What everyone else sees, or `None` if they see nothing.
        public: Option<Line>,
    },
}

/// A kind of line and its arguments.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Line {
    /// What the line is about.
    pub kind: LineKind,
    /// Its arguments, in Showdown's order.
    pub args: Vec<Arg>,
}

/// One argument of a line.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum Arg {
    /// A Pokémon.
    Pokemon(PokemonRef),
    /// What a Pokémon looks like: its species and forme, level, gender and whether it's
    /// shiny.
    Details(PokemonRef),
    /// A side.
    Side(SideId),
    /// A species or forme, by its name. After `[from]`, the species that caused the line,
    /// which Showdown writes with its kind: `[from] pokemon: Mimikyu-Busted`.
    Species(SpeciesId),
    /// A move, ability, item or condition, written as the kind of line it's in usually
    /// writes one.
    Effect(Effect),
    /// An effect written without its kind where lines of its kind usually give it: Showdown
    /// writes `Reflect`, not `move: Reflect`, as it starts and ends. Where lines choose
    /// between the two for a kind of effect, such as a side condition's, a function beside
    /// them does, like `named` in `moves/side_condition.rs`.
    BareEffect(Effect),
    /// An effect written with its kind where lines of its kind usually leave it out.
    KindedEffect(Effect),
    /// The condition a move makes, where Showdown tells it apart from the move: as the
    /// cause of a heal, `[from] Ingrain`, rather than `[from] move: Ingrain`.
    MoveCondition(MoveId),
    /// HP and status. Its own player sees it exactly, and everyone else as a share of
    /// the maximum, so a line with one is always a [`LogEntry::Split`].
    Hp(HpInfo),
    /// A stat that can be raised or lowered.
    Stat(BoostStat),
    /// An extra detail, such as what caused the line.
    Tag(Tag, Option<Box<Arg>>),
    /// A number.
    Number(i32),
    /// Any other text.
    Text(Cow<'static, str>),
}

impl Arg {
    /// `[from]` an effect.
    pub(crate) fn from_effect(effect: Effect) -> Self {
        Self::from_arg(Self::Effect(effect))
    }

    /// `[from]` something, such as an effect named a particular way, or a word like
    /// `recoil` that isn't an effect.
    pub(crate) fn from_arg(cause: Self) -> Self {
        Self::Tag(Tag::From, Some(Box::new(cause)))
    }

    /// `[of]` a Pokémon, whose effect or action it was.
    pub(crate) fn of(pokemon: Self) -> Self {
        Self::Tag(Tag::Of, Some(Box::new(pokemon)))
    }
}

/// A Pokémon as it was when the line was written.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct PokemonRef {
    /// Which Pokémon it really is. Under Illusion, only its own player should know.
    pub id: PokemonId,
    /// Which Pokémon it looks like: itself, except under Illusion.
    pub looks_like: PokemonId,
    /// The species and forme it looks like, as its details show it: the forme it has for
    /// the rest of the battle (`Pokemon::base_species`).
    pub species: SpeciesId,
    /// Where it was, or `None` if it was off the field.
    pub position: Option<Position>,
}

/// HP and status as they were when the line was written.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct HpInfo {
    /// HP left; 0 means it has fainted.
    pub hp: u16,
    /// Maximum HP.
    pub max_hp: u16,
    /// Its status condition.
    pub status: Option<StatusId>,
}

/// An extra detail on a line. In Showdown's log these are in brackets.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum Tag {
    /// What caused it.
    From,
    /// Who caused it.
    Of,
    /// Shown without a message.
    Silent,
    /// The move had no animation.
    Still,
    /// The move missed.
    Miss,
    /// The move had no target.
    NoTarget,
    /// Which animation to use.
    Anim,
    /// Which positions a spread move hit.
    Spread,
    /// Weather or terrain that was already there.
    Upkeep,
    /// Shown as a message.
    Msg,
    /// An item that was eaten.
    Eat,
    /// A berry that weakened a hit.
    Weaken,
    /// Protection that a move broke through.
    Broken,
    /// Caused by being tired after Outrage or similar.
    Fatigue,
    /// Who made the Wish.
    Wisher,
    /// Caused by a trapping move such as Bind.
    PartiallyTrapped,
    /// Damage from an effect that was already active.
    Damage,
    /// A charging move that was interrupted.
    Interrupt,
    /// Immune to a one-hit knockout move, as an Ice type to Sheer Cold.
    Ohko,
    /// The move a gem was used up for.
    Move,
    /// Shown before the move it prepares, as Chilly Reception's joke.
    Premajor,
    /// Its user had too little HP, as for Shed Tail at half its HP or less.
    Weak,
    /// The ability a Pokémon had before Mummy replaced it.
    Ability,
}

/// What a line is about. The names follow Showdown's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum LineKind {
    /// An empty line, which comes before each turn's actions and before the effects at
    /// the end of a turn.
    Spacer,
    /// A player's name.
    Player,
    /// How many Pokémon a player brings.
    TeamSize,
    /// Singles or doubles.
    GameType,
    /// The generation.
    Gen,
    /// The format.
    Tier,
    /// One of the format's rules.
    Rule,
    /// Team preview begins.
    ClearPoke,
    /// A Pokémon in team preview.
    Poke,
    /// Players choose their teams.
    TeamPreview,
    /// A player's full team, when both agreed to show them.
    ShowTeam,
    /// The battle starts.
    Start,
    /// A turn starts.
    Turn,
    /// End-of-turn effects are about to run.
    Upkeep,
    /// A player won.
    Win,
    /// The battle was a tie.
    Tie,
    /// A message.
    Message,
    /// A Pokémon used a move.
    Move,
    /// A Pokémon switched in.
    Switch,
    /// A Pokémon was dragged in.
    Drag,
    /// A Pokémon changed forme for the rest of the battle.
    DetailsChange,
    /// Illusion ended.
    Replace,
    /// Two Pokémon swapped places.
    Swap,
    /// A Pokémon couldn't move.
    Cant,
    /// A Pokémon fainted.
    Faint,
    /// A Pokémon changed forme until it switches out.
    FormeChange,
    /// Something failed.
    Fail,
    /// An effect blocked a move.
    Block,
    /// A move had no target.
    NoTarget,
    /// A move missed.
    Miss,
    /// A Pokémon took damage.
    Damage,
    /// A Pokémon was healed.
    Heal,
    /// A Pokémon's HP was set.
    SetHp,
    /// A Pokémon got a status condition.
    Status,
    /// A status condition was cured.
    CureStatus,
    /// A whole team's status conditions were cured.
    CureTeam,
    /// A stat rose.
    Boost,
    /// A stat fell.
    Unboost,
    /// A stat's stage was set.
    SetBoost,
    /// Two Pokémon swapped stat stages.
    SwapBoost,
    /// A Pokémon's stat stages were reversed.
    InvertBoost,
    /// A Pokémon's stat stages were reset.
    ClearBoost,
    /// Everyone's stat stages were reset.
    ClearAllBoost,
    /// A Pokémon's raised stats were reset.
    ClearPositiveBoost,
    /// A Pokémon's lowered stats were reset.
    ClearNegativeBoost,
    /// A Pokémon copied another's stat stages.
    CopyBoost,
    /// The weather.
    Weather,
    /// A field effect started.
    FieldStart,
    /// A field effect ended.
    FieldEnd,
    /// A field effect did something.
    FieldActivate,
    /// A side condition started.
    SideStart,
    /// A side condition ended.
    SideEnd,
    /// The sides swapped their conditions.
    SwapSideConditions,
    /// A condition on a Pokémon started.
    VolatileStart,
    /// A condition on a Pokémon ended.
    VolatileEnd,
    /// A critical hit.
    Crit,
    /// A super effective hit.
    SuperEffective,
    /// A resisted hit.
    Resisted,
    /// A Pokémon was immune.
    Immune,
    /// An item was gained or shown.
    Item,
    /// An item was lost.
    EndItem,
    /// An ability was gained or shown.
    Ability,
    /// An ability was suppressed.
    EndAbility,
    /// A Pokémon transformed.
    Transform,
    /// A Pokémon Mega Evolved.
    Mega,
    /// An effect did something.
    Activate,
    /// An explanation of something that might be unclear.
    Hint,
    /// A message centered on the field.
    Center,
    /// A message from an effect.
    MinorMessage,
    /// Two moves were combined.
    Combine,
    /// A Pokémon is waiting for its partner's move.
    Waiting,
    /// A charging move is being prepared.
    Prepare,
    /// A Pokémon has to recharge.
    MustRecharge,
    /// A move had no effect at all.
    Nothing,
    /// How many times a move hit.
    HitCount,
    /// An effect that lasts for one move.
    SingleMove,
    /// An effect that lasts for one turn.
    SingleTurn,
    /// A one-hit knockout.
    Ohko,
    /// A move got through a protection, weakened, as a Z-Move does: in Champions, a
    /// contact move from a Pokémon with Unseen Fist or Piercing Drill.
    ZBroken,
    /// Play an animation.
    Anim,
}
