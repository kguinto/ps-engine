//! A move as it's being used: [`Usable`], its data and hooks, with the marks that
//! `onModifyMove` and `onPrepareHit` handlers can change for that use, as Showdown's
//! active move carries them: its type, which immunities it ignores, whether it ignores
//! evasion or makes contact, how many times it hits and whether it checks accuracy for
//! each hit. `moves::usable` makes one from the data; effects change it as it's used
//! (`modify_move.rs`, `prepare_hit.rs`).

use ps_data::{Move, MultiHit};

use super::{AttackHooks, MoveHooks};
use crate::{MoveId, TypeName};

/// A move the engine can use: its data, and what it does beyond that.
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a separate mark on Showdown's active move, which effects set apart"
)]
pub(crate) struct Usable {
    pub id: MoveId,
    pub data: &'static Move,
    pub hooks: Option<MoveHooks>,
    /// What an attack does beyond its data.
    pub attack: Option<AttackHooks>,
    /// Its type, or `None` for Struggle, which Showdown makes typeless (`???`): it gets no
    /// same-type bonus, every type takes it normally, and nothing that acts on a type acts
    /// on it.
    pub kind: Option<TypeName>,
    /// Which types the target's types can't make it immune to: Showdown's
    /// `ignoreImmunity`, from its data, which `onModifyMove` handlers such as Scrappy's
    /// can change (`modify_move.rs`). Future Sight ignores them as it's used, but not as
    /// it lands (`moves/futuresight.rs`).
    pub ignored_immunity: IgnoredImmunity,
    /// Whether it ignores the target's evasion: Showdown's `ignoreEvasion`, from its data,
    /// which `onModifyMove` handlers such as Keen Eye's can set (`accuracy.rs`).
    pub ignores_evasion: bool,
    /// Whether it makes contact: its `contact` flag, which `onModifyMove` handlers such as
    /// Long Reach's can take away (`modify_move.rs`).
    pub contact: bool,
    /// How many times it hits, if more than once: its `multihit`, which `onModifyMove`
    /// handlers such as Skill Link's can change (`modify_move.rs`).
    pub multihit: Option<MultiHit>,
    /// Whether it checks its accuracy again before each hit after the first: its
    /// `multiaccuracy`, which Skill Link's `onModifyMove` takes away (`multiaccuracy.rs`).
    pub multiaccuracy: bool,
    /// Whether it hits twice, the second time weaker: Showdown's `multihitType` of
    /// `parentalbond`, which Parental Bond's `onPrepareHit` sets (`prepare_hit.rs`).
    pub parental_bond: bool,
}

/// Which types' immunities a move ignores: Showdown's `ignoreImmunity`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum IgnoredImmunity {
    /// Every type's: `true`, as a status move's is unless its data says otherwise.
    All,
    /// None: `false`.
    None,
    /// Normal's and Fighting's, as Scrappy's `onModifyMove` makes a move ignore that
    /// ignored none: `{ Normal: true, Fighting: true }`.
    NormalAndFighting,
}

impl Usable {
    /// Whether the target's types can't make it immune to the move, of its type:
    /// Showdown's check of `ignoreImmunity` in `runImmunity`.
    pub(crate) const fn ignores_immunity(&self, kind: TypeName) -> bool {
        match self.ignored_immunity {
            IgnoredImmunity::All => true,
            IgnoredImmunity::None => false,
            IgnoredImmunity::NormalAndFighting => {
                matches!(kind, TypeName::Normal | TypeName::Fighting)
            }
        }
    }
}
