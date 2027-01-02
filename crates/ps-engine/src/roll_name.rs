//! Roll names: what a roll is called, and how a name is written and read as text.
//!
//! A roll's name is a [`RollId`]: when it happens ([`Moment`]), who causes it, and
//! what it decides ([`Question`]). This file holds those types, their text form
//! and its parser. It doesn't know how a roll is decided: that's `rolls.rs`.
//!
//! # Roll names
//!
//! A name says when a roll happens, who causes it, and what it decides. As text:
//!
//! ```text
//! t3 : p1a : bulletseed : p2b : hit2 : crit
//! │    │     │            │     │      └ what it decides: a Question
//! │    │     │            │     └ which hit, for moves that hit more than once
//! │    │     │            └ the target, if there is one; `self` for the user
//! │    │     └ the move, ability, item or condition that rolls
//! │    └ whose it is
//! └ the turn; the first Pokémon come in on turn 0
//! ```
//!
//! Speed ties are rolls too. They're named after the moment rather than the
//! Pokémon involved: `t3:start:move-order`, `t3:after-p2a:move-order`,
//! `t3:end-10:effect-order`. The number is the step of the end of the turn, as
//! numbered by Showdown. The effects that can change how much HP a Pokémon is about
//! to lose are named after its position, counting each time in the turn:
//! `t3:hp-loss-p2a#2:effect-order`, and so is Focus Band's roll then:
//! `t3:hp-loss-p2a:focusband`. Those that disable a Pokémon's moves as the turn
//! starts are named after its position too: `t3:disable-move-p1a:effect-order`, and
//! so are those that trap it, or might: `t3:trap-pokemon-p1a:effect-order`,
//! `t3:maybe-trap-pokemon-p1a:effect-order`. Ties within an effect are named after it
//! and its part: `t3:p1a:bulletseed:after-hits:effect-order`, or
//! `t3:p2a:airballoon:after-use-item:effect-order` for the effects that react once an
//! item has been used, `t3:p2a:sitrusberry:try-eat-item:effect-order` for those that
//! may stop a berry being eaten, `t3:p1a:drain:try-heal:effect-order` for those that may
//! change how much a Pokémon is healed, named after it and what heals it, `t3:p1a:explosion:try-move:effect-order` for those
//! that check whether a move can be used,
//! `t3:p1a:healbell:try-hit-side:effect-order` for those that react as a move aimed at a
//! side is about to act,
//! `t3:p1a:matchagotcha:after-move-secondary:effect-order` for those of an attack's
//! targets that react once it's done, or `t3:p2a:slp:set-status:effect-order` and
//! `t3:p2a:confusion:try-add-volatile:effect-order` for those that may stop a status or
//! condition starting on a Pokémon, named after it and what would start, or
//! `t3:p2a:charm:try-boost:effect-order` for those that may change or stop a change to a
//! Pokémon's stats, named after it and what caused the change, and
//! `t3:p2a:dragondance:after-boost:effect-order` for those that react once it's made.
//! A change of the weather or the terrain during a move's use is named after the use,
//! `t3:p1a:sunnyday:weather-order`, and each later change of the same kind in that use is
//! counted in the stage's place: `t3:p1b:skillswap:change2:weather-order`.
//! The check for waiting effects (Showdown's `Update`) puts the Pokémon on the field in
//! order under its own name, such as `t3:after-p2a:effect-order`, and then each one's own
//! effects under the same moment with a question of their own:
//! `t3:after-p2a:own-effect-order`.
//!
//! - **`p1a` is a position, not a Pokémon.** It means whoever is there when the roll
//!   happens.
//! - **A repeat within a turn gets a number**, as when Dancer makes a Pokémon act
//!   twice: `t3:p1a:quiverdance#2:…`, `t3:switch-in#2:effect-order`.
//! - **Future Sight's hit is named as a use of the move** by the position its user was
//!   in when it used it, as it lands at the end of a later turn, whoever is there then:
//!   `t3:p2a:futuresight:p1a:damage`.
//! - **Moments are counted whether or not there's a tie,** separately for each
//!   question. So a tie early in a turn doesn't rename later ones.
//! - **Names are unstable until the first release.** Saved data refers to them, so a
//!   name is renamed or removed only on purpose, and the pull request says so in a
//!   `## Roll names changed` section of its body. `roll-names.txt`, next to this
//!   crate's `Cargo.toml`, lists them, and CI fails a pull request that removes or
//!   changes one without that section; a new one is added to the list. After the
//!   first release they become permanent, unless that's decided again. The order
//!   they sort in isn't fixed: it can change when new ones are added.

use std::borrow::Cow;
use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::{EffectName, Position};

/// A roll's name. See the module's description for how it's written as text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct RollId {
    /// The turn. The first Pokémon come in on turn 0.
    pub turn: u16,
    /// When in the turn.
    pub moment: Moment,
    /// Which time this moment has come up this turn for this question, from 1. For an
    /// effect, which time its user has used it this turn.
    pub occurrence: u8,
    /// What it decides.
    pub question: Question,
}

/// When in a turn a roll happens.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum Moment {
    /// The start of the turn, once everyone has chosen.
    Start,
    /// After Pokémon have switched in.
    SwitchIn,
    /// After whoever is in this position has acted.
    After(Position),
    /// As whoever is in this position is about to lose HP, when its effects can change
    /// how much: Showdown's `Damage` event. Counted each time it comes up in the turn.
    HpLoss(Position),
    /// As the turn starts and whoever is in this position has its moves checked for
    /// being disabled: Showdown's `DisableMove` event.
    DisableMove(Position),
    /// As the turn starts and whoever is in this position has worked out whether it can
    /// switch out: Showdown's `TrapPokemon` event.
    TrapPokemon(Position),
    /// As the turn starts and whoever is in this position has worked out whether its
    /// player is told it might be trapped: Showdown's `MaybeTrapPokemon` event.
    MaybeTrapPokemon(Position),
    /// A step of the end of the turn, by Showdown's number for it.
    EndStep(u8),
    /// Once the turn is over.
    End,
    /// While a move, ability, item or condition is doing something.
    Effect(EffectMoment),
}

/// When in an effect a roll happens.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub struct EffectMoment {
    /// Whose effect it is.
    pub user: Position,
    /// The effect.
    pub effect: EffectName,
    /// Who it's being applied to.
    pub target: Option<RollTarget>,
    /// Which hit, from 1, for moves that hit more than once.
    pub hit: Option<u8>,
    /// Which part of the effect, for rolls between a move's hits and the next action,
    /// or once an item has been used.
    pub stage: Option<Stage>,
}

/// Who an effect is being applied to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RollTarget {
    /// Its own user.
    User,
    /// Whoever is in this position.
    Position(Position),
}

/// The parts of an effect around what it does: of a move as it's about to be used, after
/// its hits, or stopped before it was used, and of an item once it has been used.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum Stage {
    /// After the last hit.
    AfterHits,
    /// After everything else in the move.
    AfterMove,
    /// The move was stopped before it was used, as by paralysis: Showdown's
    /// `MoveAborted`.
    MoveAborted,
    /// As the move is about to be used, when its user's, its foes' and the field's
    /// effects may stop it, as sleep and a foe's Imprison do: Showdown's `BeforeMove`.
    /// `t3:p1a:nastyplot:before-move:effect-order`, counted as the use it would be.
    BeforeMove,
    /// After an item has been used up, eaten or popped, when its holder's and its
    /// allies' effects react to it: `t3:p2a:airballoon:after-use-item:effect-order`.
    /// The effect is the item, and its user is whoever held it.
    AfterUseItem,
    /// As a berry is about to be eaten, when its eater's and its foes' effects may stop
    /// it, as Unnerve does: `t3:p2a:sitrusberry:try-eat-item:effect-order`. The effect is
    /// the berry, and its user is whoever eats it.
    TryEatItem,
    /// As a Pokémon is about to be healed, when its effects and those of whoever heals it
    /// may change how much, as Big Root and Liquid Ooze do: Showdown's `TryHeal`.
    /// `t3:p1a:drain:try-heal:effect-order`. The effect is what heals, and its user is
    /// the Pokémon to be healed.
    TryHeal,
    /// After the move's `move` line, as effects such as Damp check whether it can be
    /// used: Showdown's `TryMove`. `t3:p1a:explosion:try-move:effect-order`.
    TryMove,
    /// As a move aimed at a side or a team is about to act, when the effects of the
    /// Pokémon on that side react to it, as Soundproof does to Heal Bell: Showdown's
    /// `TryHitSide`. `t3:p1a:healbell:try-hit-side:effect-order`, counted as the use.
    TryHitSide,
    /// As a status is about to start on a Pokémon, when its effects, its allies', its
    /// side's and the field's may stop it, as Insomnia and Safeguard do: Showdown's
    /// `SetStatus`. `t3:p2a:slp:set-status:effect-order`. The effect is the status, and
    /// its user is the Pokémon it would start on.
    SetStatus,
    /// As a condition is about to start on a Pokémon, when its effects, its allies', its
    /// side's and the field's may stop it, as Inner Focus does a flinch: Showdown's
    /// `TryAddVolatile`. `t3:p2a:confusion:try-add-volatile:effect-order`. The effect is
    /// the condition, and its user is the Pokémon it would start on.
    TryAddVolatile,
    /// As a Pokémon's stats are about to change, when its effects and its allies' may
    /// change or stop that, as Clear Body and Flower Veil do: Showdown's `TryBoost`.
    /// `t3:p2a:charm:try-boost:effect-order`. The effect is what caused the change, and
    /// its user is the Pokémon whose stats change.
    TryBoost,
    /// Once a Pokémon's stats have changed, or been asked to, when its effects and its
    /// foes' react, as Mirror Herb notes a foe's raise: Showdown's `AfterBoost`.
    /// `t3:p2a:dragondance:after-boost:effect-order`. The effect is what caused the
    /// change, and its user is the Pokémon whose stats changed.
    AfterBoost,
    /// Once an attack's hits are done, when its targets' effects react to it, as freeze
    /// thaws after Scald: Showdown's `AfterMoveSecondary`.
    /// `t3:p1a:matchagotcha:after-move-secondary:effect-order`, counted as the use.
    AfterMoveSecondary,
    /// A later change of the weather or the terrain in the same use of a move, counted
    /// from 2 for each kind: `t3:p1b:skillswap:change2:weather-order`, as Skill Swap moving
    /// Cloud Nine ends its suppression and then starts it again. The first change in a use
    /// has no stage: `t3:p1b:skillswap:weather-order`.
    Change(u8),
}

/// A stat that can be raised and lowered in battle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BoostStat {
    /// Attack.
    Atk,
    /// Defense.
    Def,
    /// Special Attack.
    Spa,
    /// Special Defense.
    Spd,
    /// Speed.
    Spe,
    /// Accuracy.
    Accuracy,
    /// Evasion.
    Evasion,
}

/// Whether a stat goes up or down.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Direction {
    /// Up.
    Up,
    /// Down.
    Down,
}

const BOOSTS: [(BoostStat, &str, &str); 7] = [
    (BoostStat::Atk, "atk-up", "atk-down"),
    (BoostStat::Def, "def-up", "def-down"),
    (BoostStat::Spa, "spa-up", "spa-down"),
    (BoostStat::Spd, "spd-up", "spd-down"),
    (BoostStat::Spe, "spe-up", "spe-down"),
    (BoostStat::Accuracy, "accuracy-up", "accuracy-down"),
    (BoostStat::Evasion, "evasion-up", "evasion-down"),
];

macro_rules! questions {
    ($($(#[$meta:meta])* $name:ident = $text:literal,)*) => {
        /// What a roll decides.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
        #[non_exhaustive]
        pub enum Question {
            /// Does a side effect change this stat? Written `atk-up`, `spe-down`.
            Boost(BoostStat, Direction),
            $($(#[$meta])* #[doc = concat!(" Written `", $text, "`.")] $name,)*
        }

        impl Question {
            /// Every question except [`Question::Boost`].
            const PLAIN: &'static [Self] = &[$(Self::$name,)*];

            /// The question as it's written in a roll's name.
            #[must_use]
            pub fn as_str(self) -> &'static str {
                match self {
                    Self::Boost(stat, direction) => {
                        let (_, up, down) = BOOSTS[stat as usize];
                        match direction {
                            Direction::Up => up,
                            Direction::Down => down,
                        }
                    }
                    $(Self::$name => $text,)*
                }
            }
        }
    };
}

questions! {
    /// Does it hit?
    Accuracy = "accuracy",
    /// Is it a critical hit?
    Crit = "crit",
    /// How much of its full damage does it do?
    Damage = "damage",
    /// How many times does it hit?
    Hits = "hits",
    /// Who does it hit or affect?
    Target = "target",
    /// Who does it hit or affect, picked again as it starts because the foe picked for
    /// it as the choice was made has fainted or left? The first pick is still where it
    /// was aimed (`first_pick.rs`).
    Retarget = "retarget",
    /// Which target does the log name for a spread move?
    ShownTarget = "shown-target",
    /// Who does it bring in?
    DraggedIn = "dragged-in",

    /// Does a side effect burn?
    Burn = "brn",
    /// Does a side effect poison?
    Poison = "psn",
    /// Does a side effect badly poison?
    Toxic = "tox",
    /// Does a side effect paralyze?
    Paralysis = "par",
    /// Does a side effect freeze?
    Freeze = "frz",
    /// Does a side effect make the target flinch?
    Flinch = "flinch",
    /// Does a side effect confuse?
    Confusion = "confusion",
    /// Does a side effect raise every stat?
    AllUp = "all-up",
    /// Does some other side effect happen?
    SideEffect = "effect",

    /// Who readies their move before the turn first, as Counter does?
    BeforeTurnOrder = "before-turn-order",
    /// Who switches first?
    SwitchOrder = "switch-order",
    /// Who revives first, when both sides choose whom to revive with Revival Blessing
    /// at once?
    RevivalOrder = "revival-order",
    /// Who Mega Evolves first?
    MegaOrder = "mega-order",
    /// How many of the actions already queued that are tied with a new one go ahead of
    /// it? Showdown's `insertChoice` picks its place among them at random, which decides
    /// something only for White Herb's queued checks before 2026.6.17, as they run
    /// before the queue is sorted again (`event_actions.rs`). A number, from 0.
    EventPlace = "event-place",
    /// Whose White Herb check goes first, of those queued before 2026.6.17 and tied in
    /// Speed, when Showdown sorts its queue with them before a move moved up to go next
    /// (`event_actions.rs`)? An order of positions, which names a holder once for each of
    /// its checks.
    EventOrder = "event-order",
    /// Who shows their charge-up message first?
    ChargeOrder = "charge-order",
    /// Who moves next?
    MoveOrder = "move-order",
    /// Whose effects go first?
    EffectOrder = "effect-order",
    /// Which of one Pokémon's own effects goes first, where the check for waiting effects
    /// (Showdown's `Update`) runs on it, once the Pokémon on the field are put in order
    /// under the check's `effect-order`?
    OwnEffectOrder = "own-effect-order",
    /// Whose effects react to a change of weather first?
    WeatherOrder = "weather-order",
    /// Whose effects react to a change of terrain first?
    TerrainOrder = "terrain-order",
    /// Which damage modifiers apply first?
    DamageOrder = "damage-order",
    /// Which effects that change an attack's power apply first?
    PowerOrder = "power-order",
    /// Which effects that change an attack's attacking stat apply first?
    AttackOrder = "attack-order",
    /// Which effects that change an attack's defending stat apply first?
    DefenseOrder = "defense-order",
    /// Which effects act first as an attack is about to hit a target?
    PrimaryHitOrder = "primary-hit-order",
    /// Which effects that change a move's accuracy apply first?
    AccuracyOrder = "accuracy-order",
    /// Which effects act first as a move's accuracy is checked, as No Guard does?
    AccuracyCheckOrder = "accuracy-check-order",
    /// Which effects act first on an attack's side effects, as Shield Dust does?
    SecondariesOrder = "secondaries-order",

    /// Does a condition stop it from moving?
    Stopped = "stopped",
    /// Does it thaw out?
    Thaw = "thaw",
    /// How many turns does it last?
    Turns = "turns",
    /// Does confusion make it hurt itself?
    HurtsItself = "hurts-itself",
    /// Does a move that can fail when repeated work?
    Works = "works",

    /// Does it activate?
    Activates = "activates",
    /// What does it do?
    Result = "result",
    /// Which move? Answered with the move, or with the move and whose it is when it can
    /// be one of several Pokémon's, as Forewarn's.
    Move = "move",
    /// Which stat does it raise?
    Raises = "raises",
    /// Which stat does it lower?
    Lowers = "lowers",
    /// Whose item does it take?
    TakesFrom = "from",
    /// Does the target's Focus Band save it?
    FocusBand = "focusband",

    /// Which stat?
    Stat = "stat",
    /// Which type?
    Type = "type",
    /// Which status condition?
    Status = "status",
    /// Is its power doubled?
    DoublePower = "double-power",
    /// Is it physical rather than special?
    Physical = "physical",
}

impl Question {
    fn parse(s: &str) -> Option<Self> {
        Self::PLAIN
            .iter()
            .copied()
            .find(|question| question.as_str() == s)
            .or_else(|| {
                BOOSTS.iter().find_map(|&(stat, up, down)| {
                    if s == up {
                        Some(Self::Boost(stat, Direction::Up))
                    } else if s == down {
                        Some(Self::Boost(stat, Direction::Down))
                    } else {
                        None
                    }
                })
            })
    }
}

impl fmt::Display for RollId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "t{}:", self.turn)?;
        write_moment(f, self.moment, self.occurrence)?;
        write!(f, ":{}", self.question.as_str())
    }
}

/// A moment as it's written in a roll's name, such as `after-p1a` or
/// `p1a:tackle:p2a:hit1`.
impl fmt::Display for Moment {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_moment(f, *self, 1)
    }
}

/// A moment, with which time it has come up when that isn't the first.
fn write_moment(f: &mut fmt::Formatter<'_>, moment: Moment, occurrence: u8) -> fmt::Result {
    match moment {
        Moment::Start => f.write_str("start")?,
        Moment::SwitchIn => f.write_str("switch-in")?,
        Moment::After(position) => write!(f, "after-{position}")?,
        Moment::HpLoss(position) => write!(f, "hp-loss-{position}")?,
        Moment::DisableMove(position) => write!(f, "disable-move-{position}")?,
        Moment::TrapPokemon(position) => write!(f, "trap-pokemon-{position}")?,
        Moment::MaybeTrapPokemon(position) => write!(f, "maybe-trap-pokemon-{position}")?,
        Moment::EndStep(step) => write!(f, "end-{step}")?,
        Moment::End => f.write_str("end")?,
        Moment::Effect(EffectMoment { user, effect, .. }) => write!(f, "{user}:{effect}")?,
    }
    if occurrence != 1 {
        write!(f, "#{occurrence}")?;
    }
    if let Moment::Effect(EffectMoment {
        target, hit, stage, ..
    }) = moment
    {
        match target {
            None => {}
            Some(RollTarget::User) => f.write_str(":self")?,
            Some(RollTarget::Position(position)) => write!(f, ":{position}")?,
        }
        if let Some(hit) = hit {
            write!(f, ":hit{hit}")?;
        }
        match stage {
            None => {}
            Some(Stage::AfterHits) => f.write_str(":after-hits")?,
            Some(Stage::AfterMove) => f.write_str(":after-move")?,
            Some(Stage::MoveAborted) => f.write_str(":move-aborted")?,
            Some(Stage::BeforeMove) => f.write_str(":before-move")?,
            Some(Stage::AfterUseItem) => f.write_str(":after-use-item")?,
            Some(Stage::TryEatItem) => f.write_str(":try-eat-item")?,
            Some(Stage::TryHeal) => f.write_str(":try-heal")?,
            Some(Stage::TryMove) => f.write_str(":try-move")?,
            Some(Stage::TryHitSide) => f.write_str(":try-hit-side")?,
            Some(Stage::SetStatus) => f.write_str(":set-status")?,
            Some(Stage::TryAddVolatile) => f.write_str(":try-add-volatile")?,
            Some(Stage::TryBoost) => f.write_str(":try-boost")?,
            Some(Stage::AfterBoost) => f.write_str(":after-boost")?,
            Some(Stage::AfterMoveSecondary) => f.write_str(":after-move-secondary")?,
            Some(Stage::Change(n)) => write!(f, ":change{n}")?,
        }
    }
    Ok(())
}

/// Text that isn't a roll's name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseRollIdError {
    text: String,
    problem: Cow<'static, str>,
}

impl fmt::Display for ParseRollIdError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "not a roll name: {:?}: {}", self.text, self.problem)
    }
}

impl std::error::Error for ParseRollIdError {}

impl FromStr for RollId {
    type Err = ParseRollIdError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        parse(text).map_err(|problem| ParseRollIdError {
            text: text.to_owned(),
            problem,
        })
    }
}

impl TryFrom<String> for RollId {
    type Error = ParseRollIdError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        text.parse()
    }
}

impl From<RollId> for String {
    fn from(id: RollId) -> Self {
        id.to_string()
    }
}

fn parse(text: &str) -> Result<RollId, Cow<'static, str>> {
    let mut parts: Vec<&str> = text.split(':').collect();
    let question = parts.pop().unwrap_or_default();
    let question =
        Question::parse(question).ok_or_else(|| format!("nothing is called {question:?}"))?;
    let mut parts = parts.into_iter().peekable();
    let turn = parts
        .next()
        .and_then(|part| part.strip_prefix('t'))
        .and_then(number)
        .ok_or("it should start with a turn, such as t3")?;
    let first = parts.next().ok_or("it doesn't say when in the turn")?;

    let (moment, occurrence) = if let Ok(user) = first.parse() {
        let effect = parts.next().ok_or("it doesn't say which effect")?;
        let (effect, occurrence) = split_occurrence(effect)?;
        let effect =
            EffectName::new(effect).ok_or_else(|| format!("there's no effect {effect:?}"))?;
        let target = parts.next_if(|part| *part == "self").map_or_else(
            || {
                parts
                    .next_if(|part| part.parse::<Position>().is_ok())
                    .and_then(|part| part.parse().ok())
                    .map(RollTarget::Position)
            },
            |_| Some(RollTarget::User),
        );
        let hit = parts
            .next_if(|part| hit_number(part).is_some())
            .and_then(hit_number);
        let stage = parts.peek().and_then(|part| match *part {
            "after-hits" => Some(Stage::AfterHits),
            "after-move" => Some(Stage::AfterMove),
            "move-aborted" => Some(Stage::MoveAborted),
            "before-move" => Some(Stage::BeforeMove),
            "after-use-item" => Some(Stage::AfterUseItem),
            "try-eat-item" => Some(Stage::TryEatItem),
            "try-heal" => Some(Stage::TryHeal),
            "try-move" => Some(Stage::TryMove),
            "try-hit-side" => Some(Stage::TryHitSide),
            "set-status" => Some(Stage::SetStatus),
            "try-add-volatile" => Some(Stage::TryAddVolatile),
            "try-boost" => Some(Stage::TryBoost),
            "after-boost" => Some(Stage::AfterBoost),
            "after-move-secondary" => Some(Stage::AfterMoveSecondary),
            other => change_number(other).map(Stage::Change),
        });
        if stage.is_some() {
            parts.next();
        }
        let moment = EffectMoment {
            user,
            effect,
            target,
            hit,
            stage,
        };
        (Moment::Effect(moment), occurrence)
    } else {
        let (name, occurrence) = split_occurrence(first)?;
        let moment = match name {
            "start" => Moment::Start,
            "switch-in" => Moment::SwitchIn,
            "end" => Moment::End,
            _ => parse_numbered_moment(name)
                .ok_or_else(|| format!("{name:?} isn't a moment or a position"))?,
        };
        (moment, occurrence)
    };
    if let Some(extra) = parts.next() {
        return Err(format!("{extra:?} doesn't belong there").into());
    }
    Ok(RollId {
        turn,
        moment,
        occurrence,
        question,
    })
}

fn parse_numbered_moment(name: &str) -> Option<Moment> {
    if let Some(position) = name.strip_prefix("after-") {
        position.parse().ok().map(Moment::After)
    } else if let Some(position) = name.strip_prefix("hp-loss-") {
        position.parse().ok().map(Moment::HpLoss)
    } else if let Some(position) = name.strip_prefix("disable-move-") {
        position.parse().ok().map(Moment::DisableMove)
    } else if let Some(position) = name.strip_prefix("trap-pokemon-") {
        position.parse().ok().map(Moment::TrapPokemon)
    } else if let Some(position) = name.strip_prefix("maybe-trap-pokemon-") {
        position.parse().ok().map(Moment::MaybeTrapPokemon)
    } else {
        name.strip_prefix("end-")
            .and_then(number)
            .map(Moment::EndStep)
    }
}

/// `hit2` is 2. Hits are counted from 1.
fn hit_number(part: &str) -> Option<u8> {
    part.strip_prefix("hit")
        .and_then(number)
        .filter(|hit| *hit > 0)
}

/// `change2` is 2. The first change has no stage, so they're counted from 2.
fn change_number(part: &str) -> Option<u8> {
    part.strip_prefix("change")
        .and_then(number)
        .filter(|n| *n > 1)
}

/// `earthquake#2` is the second `earthquake`. The first isn't numbered.
fn split_occurrence(part: &str) -> Result<(&str, u8), &'static str> {
    match part.split_once('#') {
        None => Ok((part, 1)),
        Some((name, n)) => number(n)
            .filter(|n| *n > 1)
            .map(|n| (name, n))
            .ok_or("a repeat should be numbered from #2"),
    }
}

/// A number written the one way [`fmt::Display`] writes it, so that each roll has
/// only one name.
fn number<T: FromStr>(s: &str) -> Option<T> {
    let canonical = s.bytes().all(|b| b.is_ascii_digit()) && (s == "0" || !s.starts_with('0'));
    canonical.then(|| s.parse().ok()).flatten()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::RollValue;

    fn parse(text: &str) -> RollId {
        text.parse().unwrap()
    }

    #[test]
    fn a_later_field_change_in_a_use_is_counted_from_two() {
        let id = RollId {
            turn: 3,
            moment: Moment::Effect(EffectMoment {
                user: Position::P1B,
                effect: EffectName::new("skillswap").unwrap(),
                target: None,
                hit: None,
                stage: Some(Stage::Change(2)),
            }),
            occurrence: 1,
            question: Question::WeatherOrder,
        };
        assert_eq!(id.to_string(), "t3:p1b:skillswap:change2:weather-order");
        assert_eq!(parse("t3:p1b:skillswap:change2:weather-order"), id);
        // Each name has one spelling: the first change has no stage.
        for text in [
            "t3:p1b:skillswap:change1:weather-order",
            "t3:p1b:skillswap:change0:weather-order",
            "t3:p1b:skillswap:change02:weather-order",
        ] {
            assert!(text.parse::<RollId>().is_err(), "{text}");
        }
    }

    #[test]
    fn a_name_has_every_part() {
        let id = RollId {
            turn: 3,
            moment: Moment::Effect(EffectMoment {
                user: Position::P1A,
                effect: EffectName::new("bulletseed").unwrap(),
                target: Some(RollTarget::Position(Position::P2B)),
                hit: Some(2),
                stage: None,
            }),
            occurrence: 1,
            question: Question::Crit,
        };
        assert_eq!(id.to_string(), "t3:p1a:bulletseed:p2b:hit2:crit");
        assert_eq!(parse("t3:p1a:bulletseed:p2b:hit2:crit"), id);
    }

    /// The committed list of roll names. Its lines must keep reading and writing the
    /// same, and it must name every question, so a name can't be removed or changed
    /// without the list changing too.
    const ROLL_NAMES: &str = include_str!("../roll-names.txt");

    fn listed_names() -> impl Iterator<Item = &'static str> {
        ROLL_NAMES
            .lines()
            .filter(|line| !line.is_empty() && !line.starts_with('#'))
    }

    fn all_questions() -> Vec<Question> {
        let boosts = BOOSTS.iter().flat_map(|&(stat, ..)| {
            [Direction::Up, Direction::Down].map(|direction| Question::Boost(stat, direction))
        });
        Question::PLAIN.iter().copied().chain(boosts).collect()
    }

    #[test]
    fn listed_names_survive_being_read_and_written() {
        for text in listed_names() {
            let id = text.parse::<RollId>().unwrap_or_else(|error| {
                panic!("{error}. Roll names change only on purpose: see roll-names.txt")
            });
            assert_eq!(id.to_string(), text);
        }
    }

    #[test]
    fn every_question_is_listed() {
        // A line that doesn't parse fails `listed_names_survive_being_read_and_written`.
        let listed: std::collections::BTreeSet<_> = listed_names()
            .filter_map(|text| text.parse::<RollId>().ok())
            .map(|id| id.question)
            .collect();
        for question in all_questions() {
            assert!(
                listed.contains(&question),
                "{:?} isn't in roll-names.txt: add a name that uses it",
                question.as_str()
            );
        }
    }

    #[test]
    fn every_question_has_its_own_name() {
        let all = all_questions();
        for question in &all {
            assert_eq!(Question::parse(question.as_str()), Some(*question));
        }
        let names: std::collections::BTreeSet<_> = all.iter().map(|q| q.as_str()).collect();
        assert_eq!(names.len(), all.len());
    }

    #[test]
    fn other_text_is_refused() {
        for text in [
            "",
            "crit",
            "t3:crit",
            "3:start:move-order",
            "t03:start:move-order",
            "t+3:start:move-order",
            "t3:middle:move-order",
            "t3:start#1:move-order",
            "t3:start:p1a:move-order",
            "t3:p1a:crit",
            "t3:p1a:nosuchmove:p2b:crit",
            "t3:p1a:bulletseed:hit0:crit",
            "t3:p1a:bulletseed:hit2:p2b:crit",
            "t3:p1a:bulletseed:p2c:crit",
            "t3:p1a:bulletseed:p2b:luck",
        ] {
            assert!(text.parse::<RollId>().is_err(), "{text:?} was accepted");
        }
    }

    #[test]
    fn chosen_rolls_can_be_saved() {
        let chosen = BTreeMap::from([
            (
                parse("t3:p1a:earthquake:p2b:crit"),
                RollValue::Happens(true),
            ),
            (
                parse("t3:start:move-order"),
                RollValue::Order(vec![Position::P2B, Position::P1A]),
            ),
        ]);
        let json = serde_json::to_string(&chosen).unwrap();
        assert_eq!(
            json,
            r#"{"t3:start:move-order":{"order":["p2b","p1a"]},"t3:p1a:earthquake:p2b:crit":{"happens":true}}"#
        );
        assert_eq!(
            serde_json::from_str::<BTreeMap<RollId, RollValue>>(&json).unwrap(),
            chosen
        );
    }
}
