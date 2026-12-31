//! Which of an effect's handlers ran, as the trace names it ([`Handler`]): one variant
//! for each handler the engine runs, with Showdown's name for it.

/// Which of an effect's handlers ran, by Showdown's name for it without `on`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Handler {
    /// Its holder came in, or a condition started: `onStart`.
    Start,
    /// A condition was started again while it was there: `onRestart`.
    Restart,
    /// A condition or an ability ended: `onEnd`.
    End,
    /// Anyone came in: `onAnySwitchIn`.
    AnySwitchIn,
    /// The effect's holder came in, for an entry hazard on its side: `onSwitchIn`.
    SwitchIn,
    /// Anyone used a move: `onAnyAfterMove`.
    AnyAfterMove,
    /// Anyone Mega Evolved: `onAnyAfterMega`.
    AnyAfterMega,
    /// Anyone is about to use a move, after its `move` line: `onAnyTryMove`.
    AnyTryMove,
    /// A foe of the effect's holder is about to use a move, after its `move` line:
    /// `onFoeTryMove`.
    FoeTryMove,
    /// The effect's holder used a move: `onAfterMove`.
    AfterMove,
    /// The end of the turn: `onResidual`.
    Residual,
    /// The end of the turn, for an effect on the field: `onFieldResidual`.
    FieldResidual,
    /// The end of the turn, for an effect on a side: `onSideResidual`.
    SideResidual,
    /// A move checks whether it can hit: `onTryHit`.
    TryHit,
    /// A move aimed at a side or a team checks whether it can act there, which the
    /// effect's holder or an ally is the first aimed at: `onAllyTryHitSide`.
    AllyTryHitSide,
    /// A move is about to be used, after its `move` line: `onTryMove`, the move's own or
    /// its user's effects'.
    TryMove,
    /// The effect's holder had its move stopped before it was used: `onMoveAborted`.
    MoveAborted,
    /// A move aimed at the effect's holder takes its PP: `onDeductPP`.
    DeductPp,
    /// A move checks whether the effect's holder is out of its reach: `onInvulnerability`.
    Invulnerability,
    /// A move checks whether anyone is out of its reach: `onAnyInvulnerability`.
    AnyInvulnerability,
    /// The effect's holder uses a move, which checks whether its target is out of its
    /// reach: `onSourceInvulnerability`.
    SourceInvulnerability,
    /// A move hit: `onHit`.
    Hit,
    /// An attack hurt the effect's holder: `onDamagingHit`.
    DamagingHit,
    /// An attack by the effect's holder hurt a target: `onSourceDamagingHit`.
    SourceDamagingHit,
    /// An attack has hurt a target, after its `onDamagingHit` handlers: the move's own
    /// `onAfterHit`.
    AfterHit,
    /// A move reached none of its targets: `onMoveFail`.
    MoveFail,
    /// A check for effects waiting to act, after each action: `onUpdate`.
    Update,
    /// The effect's holder is about to have its stats changed: `onTryBoost`.
    TryBoost,
    /// The effect's holder is about to lose HP: `onDamage`.
    Damage,
    /// Anyone is about to lose HP: `onAnyDamage`.
    AnyDamage,
    /// The effect's holder is about to take a critical hit: `onCriticalHit`.
    CriticalHit,
    /// The effect's holder has just flinched: `onFlinch`.
    Flinch,
    /// A move's effectiveness against one of the effect's holder's types is being worked
    /// out: `onEffectiveness`.
    Effectiveness,
    /// The effect's holder's stats have just been changed, or asked to: `onAfterBoost`.
    AfterBoost,
    /// A foe's stats have just been changed, or asked to: `onFoeAfterBoost`.
    FoeAfterBoost,
    /// The effect's holder's stats are about to change, before the cap: `onChangeBoost`.
    ChangeBoost,
    /// One of the effect's holder's stats has just changed: `onAfterEachBoost`.
    AfterEachBoost,
    /// The stat stages a calculation uses are being worked out, for anyone:
    /// `onAnyModifyBoost`.
    AnyModifyBoost,
    /// The effect's holder is about to hit a target: `onSourceTryPrimaryHit`.
    SourceTryPrimaryHit,
    /// A move is about to hit the effect's holder, before its damage is worked out:
    /// `onTryPrimaryHit`.
    TryPrimaryHit,
    /// The effect's holder has used an attack: `onAfterMoveSecondarySelf`.
    AfterMoveSecondarySelf,
    /// An attack that reached the effect's holder is done: `onAfterMoveSecondary`.
    AfterMoveSecondary,
    /// A move is about to force the effect's holder out: `onDragOut`.
    DragOut,
    /// The weather makes the effect's holder react to it: `onWeather`.
    Weather,
    /// The terrain has started, changed or ended: `onTerrainChange`.
    TerrainChange,
    /// The stats of the effect's holder or an ally are about to change:
    /// `onAllyTryBoost`.
    AllyTryBoost,
    /// A status is about to start on the effect's holder: `onSetStatus`.
    SetStatus,
    /// A status is about to start on the effect's holder or its ally: `onAllySetStatus`.
    AllySetStatus,
    /// A status is about to start on anyone on the field: `onAnySetStatus`.
    AnySetStatus,
    /// A status has just started on the effect's holder: `onAfterSetStatus`.
    AfterSetStatus,
    /// A condition is about to start on the effect's holder: `onTryAddVolatile`.
    TryAddVolatile,
    /// A condition is about to start on the effect's holder or its ally:
    /// `onAllyTryAddVolatile`.
    AllyTryAddVolatile,
    /// An attack's side effects on the effect's holder are about to be rolled:
    /// `onModifySecondaries`.
    ModifySecondaries,
    /// The effect's holder's attack's side effects are about to be rolled:
    /// `onSourceModifySecondaries`.
    SourceModifySecondaries,
    /// The effect's holder is about to use a move: `onBeforeMove`.
    BeforeMove,
    /// A foe of the effect's holder is about to use a move: `onFoeBeforeMove`.
    FoeBeforeMove,
    /// The effect's holder, or for a move its user, is about to use a move, just before
    /// its `move` line: `onModifyMove`.
    ModifyMove,
    /// The effect's holder, or for a move its user, is about to use a move, just before
    /// its `onModifyMove`: `onModifyType`.
    ModifyType,
    /// The fraction of priority the effect's holder's move gets this turn is worked out:
    /// `onFractionalPriority`.
    FractionalPriority,
    /// The priority of the effect's holder's move is worked out: `onModifyPriority`.
    ModifyPriority,
    /// A move checks whether it can affect a target, before accuracy: `onTryImmunity`.
    TryImmunity,
    /// A move's own code before anything else in the turn: `beforeTurnCallback`, which
    /// Showdown calls straight from the move.
    BeforeTurnCallback,
    /// A move's own choice of whom it's aimed at: `onModifyTarget`.
    ModifyTarget,
    /// The effect's holder's move is aimed somewhere else: `onRedirectTarget`.
    RedirectTarget,
    /// The effect's holder is checked for being immune to a status or a weather's harm:
    /// `onImmunity`.
    Immunity,
    /// The Speed of the effect's holder, or of a Pokémon on its side, is worked out:
    /// `onModifySpe`.
    ModifySpe,
    /// The weight of the effect's holder is worked out: `onModifyWeight`.
    ModifyWeight,
    /// A move checks whether it can be used at all: `onTry`.
    Try,
    /// The effect's holder has just lost its item: `onAfterUseItem`.
    AfterUseItem,
    /// The effect's holder or its ally has just lost its item: `onAllyAfterUseItem`.
    AllyAfterUseItem,
    /// The effect's holder's ally has just fainted: `onAllyFaint`.
    AllyFaint,
    /// The effect's holder has just fainted: `onFaint`.
    Faint,
    /// The faint queue was resolved, and the effect's holder made the last Pokémon in it
    /// faint: `onSourceAfterFaint`.
    SourceAfterFaint,
    /// A condition was passed on by Baton Pass: `onCopy`.
    Copy,
    /// The effect's holder is about to eat a berry: `onTryEatItem`.
    TryEatItem,
    /// A foe is about to eat a berry: `onFoeTryEatItem`.
    FoeTryEatItem,
    /// The effect's holder has just eaten a berry: `onEatItem`.
    EatItem,
    /// A berry is eaten, for the berry's own effect: `onEat`.
    Eat,
    /// An item is about to be taken from the effect's holder, or given: `onTakeItem`.
    TakeItem,
    /// The effect's holder is about to be healed: `onTryHeal`.
    TryHeal,
    /// Someone is about to be healed by something the effect's holder is the source of:
    /// `onSourceTryHeal`.
    SourceTryHeal,
    /// A move hit the substitute of the effect's holder: `onAfterSubDamage`.
    AfterSubDamage,
    /// The moves of the effect's holder are checked for being disabled as the turn
    /// starts: `onDisableMove`.
    DisableMove,
    /// A foe's moves are checked for being disabled as the turn starts:
    /// `onFoeDisableMove`.
    FoeDisableMove,
    /// Whether the effect's holder can switch out is worked out as the turn starts:
    /// `onTrapPokemon`.
    TrapPokemon,
    /// Whether a foe can switch out is worked out as the turn starts:
    /// `onFoeTrapPokemon`.
    FoeTrapPokemon,
    /// Whether the effect's holder might be trapped is worked out as the turn starts:
    /// `onMaybeTrapPokemon`.
    MaybeTrapPokemon,
    /// Whether a foe might be trapped is worked out as the turn starts:
    /// `onFoeMaybeTrapPokemon`.
    FoeMaybeTrapPokemon,
    /// Showdown asks what the effect's holder is locked into: `onLockMove`. Asking
    /// changes nothing, so it isn't traced (`options/lock.rs`).
    LockMove,
    /// The effect's holder may have lost half its HP: `onEmergencyExit`.
    EmergencyExit,
    /// The effect's holder is about to switch out with HP left: `onSwitchOut`.
    SwitchOut,
    /// The effect's holder attacks, and the power is worked out: `onBasePower`.
    BasePower,
    /// Anyone attacks, and the power is worked out: `onAnyBasePower`.
    AnyBasePower,
    /// The effect's holder or an ally attacks, and the power is worked out:
    /// `onAllyBasePower`.
    AllyBasePower,
    /// The effect's holder is attacked, and the power is worked out: `onSourceBasePower`.
    SourceBasePower,
    /// The effect's holder attacks, and the same-type bonus is worked out:
    /// `onModifySTAB`.
    ModifyStab,
    /// The effect's holder attacks with its Attack: `onModifyAtk`.
    ModifyAtk,
    /// The effect's holder attacks with its Special Attack: `onModifySpA`.
    ModifySpA,
    /// The effect's holder is hit by an attack using Attack: `onSourceModifyAtk`.
    SourceModifyAtk,
    /// The effect's holder is hit by an attack using Special Attack:
    /// `onSourceModifySpA`.
    SourceModifySpA,
    /// The effect's holder is hit by an attack against its Defense: `onModifyDef`.
    ModifyDef,
    /// The effect's holder is hit by an attack against its Special Defense:
    /// `onModifySpD`.
    ModifySpD,
    /// The final change to the damage of the holder's attack: `onModifyDamage`.
    ModifyDamage,
    /// The final change to the damage of an attack on the holder:
    /// `onSourceModifyDamage`.
    SourceModifyDamage,
    /// The final change to the damage of anyone's attack: `onAnyModifyDamage`.
    AnyModifyDamage,
    /// A move with an accuracy is aimed at the effect's holder: `onModifyAccuracy`.
    ModifyAccuracy,
    /// The effect's holder uses a move with an accuracy: `onSourceModifyAccuracy`.
    SourceModifyAccuracy,
    /// Anyone's move has its accuracy checked: `onAnyAccuracy`.
    AnyAccuracy,
    /// The effect's holder's move has its accuracy checked: `onSourceAccuracy`.
    SourceAccuracy,
    /// A move is about to hit, once Showdown knows whether it's a spread move:
    /// `onPrepareHit`.
    PrepareHit,
    /// A move aimed at the effect's holder has its accuracy checked: `onAccuracy`.
    Accuracy,
    /// The effect's holder's move meets a protection of the Protect family:
    /// `onHitProtect`.
    HitProtect,
    /// The weather has started, ended, or been suppressed or let act again:
    /// `onWeatherChange`.
    WeatherChange,
}

impl Handler {
    /// Showdown's name for it, such as `onStart`.
    #[must_use]
    #[allow(
        clippy::too_many_lines,
        reason = "one arm per handler: a table, which grows with each one ported"
    )]
    pub const fn showdown_name(self) -> &'static str {
        match self {
            Self::Start => "onStart",
            Self::Restart => "onRestart",
            Self::End => "onEnd",
            Self::AnySwitchIn => "onAnySwitchIn",
            Self::SwitchIn => "onSwitchIn",
            Self::AnyAfterMove => "onAnyAfterMove",
            Self::AnyAfterMega => "onAnyAfterMega",
            Self::AnyTryMove => "onAnyTryMove",
            Self::FoeTryMove => "onFoeTryMove",
            Self::TryMove => "onTryMove",
            Self::MoveAborted => "onMoveAborted",
            Self::DeductPp => "onDeductPP",
            Self::Invulnerability => "onInvulnerability",
            Self::AnyInvulnerability => "onAnyInvulnerability",
            Self::SourceInvulnerability => "onSourceInvulnerability",
            Self::AfterMove => "onAfterMove",
            Self::Residual => "onResidual",
            Self::FieldResidual => "onFieldResidual",
            Self::SideResidual => "onSideResidual",
            Self::TryHit => "onTryHit",
            Self::AllyTryHitSide => "onAllyTryHitSide",
            Self::Hit => "onHit",
            Self::DamagingHit => "onDamagingHit",
            Self::SourceDamagingHit => "onSourceDamagingHit",
            Self::AfterHit => "onAfterHit",
            Self::MoveFail => "onMoveFail",
            Self::Update => "onUpdate",
            Self::TryBoost => "onTryBoost",
            Self::Damage => "onDamage",
            Self::AnyDamage => "onAnyDamage",
            Self::CriticalHit => "onCriticalHit",
            Self::Flinch => "onFlinch",
            Self::Effectiveness => "onEffectiveness",
            Self::AfterBoost => "onAfterBoost",
            Self::FoeAfterBoost => "onFoeAfterBoost",
            Self::ChangeBoost => "onChangeBoost",
            Self::AfterEachBoost => "onAfterEachBoost",
            Self::AnyModifyBoost => "onAnyModifyBoost",
            Self::SourceTryPrimaryHit => "onSourceTryPrimaryHit",
            Self::TryPrimaryHit => "onTryPrimaryHit",
            Self::AfterMoveSecondarySelf => "onAfterMoveSecondarySelf",
            Self::AfterMoveSecondary => "onAfterMoveSecondary",
            Self::DragOut => "onDragOut",
            Self::Weather => "onWeather",
            Self::TerrainChange => "onTerrainChange",
            Self::AllyTryBoost => "onAllyTryBoost",
            Self::SetStatus => "onSetStatus",
            Self::AllySetStatus => "onAllySetStatus",
            Self::AnySetStatus => "onAnySetStatus",
            Self::AfterSetStatus => "onAfterSetStatus",
            Self::TryAddVolatile => "onTryAddVolatile",
            Self::AllyTryAddVolatile => "onAllyTryAddVolatile",
            Self::ModifySecondaries => "onModifySecondaries",
            Self::SourceModifySecondaries => "onSourceModifySecondaries",
            Self::BeforeMove => "onBeforeMove",
            Self::FoeBeforeMove => "onFoeBeforeMove",
            Self::ModifyMove => "onModifyMove",
            Self::ModifyType => "onModifyType",
            Self::FractionalPriority => "onFractionalPriority",
            Self::ModifyPriority => "onModifyPriority",
            Self::TryImmunity => "onTryImmunity",
            Self::BeforeTurnCallback => "beforeTurnCallback",
            Self::ModifyTarget => "onModifyTarget",
            Self::RedirectTarget => "onRedirectTarget",
            Self::Immunity => "onImmunity",
            Self::ModifySpe => "onModifySpe",
            Self::ModifyWeight => "onModifyWeight",
            Self::Try => "onTry",
            Self::AfterUseItem => "onAfterUseItem",
            Self::AllyAfterUseItem => "onAllyAfterUseItem",
            Self::AllyFaint => "onAllyFaint",
            Self::Faint => "onFaint",
            Self::SourceAfterFaint => "onSourceAfterFaint",
            Self::Copy => "onCopy",
            Self::TryEatItem => "onTryEatItem",
            Self::FoeTryEatItem => "onFoeTryEatItem",
            Self::EatItem => "onEatItem",
            Self::Eat => "onEat",
            Self::TakeItem => "onTakeItem",
            Self::TryHeal => "onTryHeal",
            Self::SourceTryHeal => "onSourceTryHeal",
            Self::AfterSubDamage => "onAfterSubDamage",
            Self::DisableMove => "onDisableMove",
            Self::FoeDisableMove => "onFoeDisableMove",
            Self::TrapPokemon => "onTrapPokemon",
            Self::FoeTrapPokemon => "onFoeTrapPokemon",
            Self::MaybeTrapPokemon => "onMaybeTrapPokemon",
            Self::FoeMaybeTrapPokemon => "onFoeMaybeTrapPokemon",
            Self::LockMove => "onLockMove",
            Self::EmergencyExit => "onEmergencyExit",
            Self::SwitchOut => "onSwitchOut",
            Self::BasePower => "onBasePower",
            Self::AnyBasePower => "onAnyBasePower",
            Self::AllyBasePower => "onAllyBasePower",
            Self::SourceBasePower => "onSourceBasePower",
            Self::ModifyStab => "onModifySTAB",
            Self::ModifyAtk => "onModifyAtk",
            Self::ModifySpA => "onModifySpA",
            Self::SourceModifyAtk => "onSourceModifyAtk",
            Self::SourceModifySpA => "onSourceModifySpA",
            Self::ModifyDef => "onModifyDef",
            Self::ModifySpD => "onModifySpD",
            Self::ModifyDamage => "onModifyDamage",
            Self::SourceModifyDamage => "onSourceModifyDamage",
            Self::AnyModifyDamage => "onAnyModifyDamage",
            Self::ModifyAccuracy => "onModifyAccuracy",
            Self::SourceModifyAccuracy => "onSourceModifyAccuracy",
            Self::AnyAccuracy => "onAnyAccuracy",
            Self::SourceAccuracy => "onSourceAccuracy",
            Self::PrepareHit => "onPrepareHit",
            Self::Accuracy => "onAccuracy",
            Self::HitProtect => "onHitProtect",
            Self::WeatherChange => "onWeatherChange",
        }
    }
}
