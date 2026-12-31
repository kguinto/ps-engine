//! Conditions on one Pokémon, which Showdown calls volatiles: they last only while it's
//! on the field, and go when it leaves.
//!
//! Showdown numbers each one's state as it starts if the Pokémon is on the field
//! ([`StartOrder`]), and keeps a Pokémon's in the order they started. Only the
//! conditions the engine plays are named here, in [`Volatile`], which ties them together. What
//! each does, and its state's struct, are in the file of the move or effect that makes it,
//! or in its own under `conditions/` if several make it. Here each variant is tied to its
//! hook tables in `volatile_hooks.rs`; its id and the effect the log names it by are in
//! `volatile_ids.rs`.

use serde::{Deserialize, Serialize};

use super::AllySwitch;
use super::AquaRing;
use super::Attract;
use super::BanefulBunker;
use super::BeakBlast;
use super::Bounce;
use super::Charge;
use super::Charging;
use super::ChillyReception;
use super::ChoiceLock;
use super::Commanded;
use super::Commanding;
use super::Confusion;
use super::Counter;
use super::Curse;
use super::DestinyBond;
use super::Dig;
use super::Disable;
use super::Dive;
use super::DragonCheer;
use super::Electrify;
use super::Encore;
use super::Endure;
use super::FlashFire;
use super::Flinch;
use super::Fling;
use super::Fly;
use super::FocusEnergy;
use super::FocusPunch;
use super::FollowMe;
use super::GastroAcid;
use super::Gem;
use super::GlaiveRush;
use super::HealBlock;
use super::HelpingHand;
use super::Imprison;
use super::Ingrain;
use super::KingsShield;
use super::LeechSeed;
use super::LockOn;
use super::LockedMove;
use super::MagnetRise;
use super::Metronome;
use super::Minimize;
use super::MustRecharge;
use super::NoRetreat;
use super::Octolock;
use super::PartiallyTrapped;
use super::PerishSong;
use super::PhantomForce;
use super::PowerTrick;
use super::Protect;
use super::RagePowder;
use super::Roost;
use super::SaltCure;
use super::SmackDown;
use super::SparklingAria;
use super::SpikyShield;
use super::Stall;
#[cfg(doc)]
use super::StartOrder;
use super::Stockpile;
use super::Substitute;
use super::SyrupBomb;
use super::Taunt;
use super::ThroatChop;
use super::Torment;
use super::Trapped;
use super::Trapper;
use super::TwoTurnMove;
use super::Unburden;
use super::Uproar;
use super::Yawn;

/// A condition on a Pokémon, named as Showdown names it, with its own state.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "id", rename_all = "lowercase")]
#[non_exhaustive]
pub enum Volatile {
    /// It used Ally Switch, and notes the odds against the next use in a row working.
    AllySwitch(AllySwitch),
    /// It used Aqua Ring: it heals at the end of each turn.
    AquaRing(AquaRing),
    /// It's infatuated, and may not move for love of the Pokémon that infatuated it.
    Attract(Attract),
    /// It used Baneful Bunker: moves that Protect blocks don't reach it this turn, and
    /// one that touches it poisons its user.
    BanefulBunker(BanefulBunker),
    /// It's heating up its beak for Beak Blast: an attack that touches it this turn burns
    /// its user.
    BeakBlast(BeakBlast),
    /// It's in the air in the middle of Bounce, and most moves miss it.
    Bounce(Bounce),
    /// Charge, which doubles its holder's next Electric move.
    Charge(Charge),
    /// Chilly Reception's mark on its user before any move is used this turn.
    ChillyReception(ChillyReception),
    /// A Choice item's lock into the move its holder used.
    ChoiceLock(ChoiceLock),
    /// It has a Tatsugiri inside its mouth through Commander: its stats rose, and it
    /// can't leave the field.
    Commanded(Commanded),
    /// It's inside its partner Dondozo's mouth through Commander: it makes no choice,
    /// moves can't reach it, and it can't leave the field.
    Commanding(Commanding),
    /// It's confused, and may hurt itself instead of moving.
    Confusion(Confusion),
    /// It chose Counter, and notes the last physical attack by a foe that hurt it this
    /// turn.
    Counter(Counter),
    /// It's cursed by a Ghost type's Curse, and loses HP at the end of each turn.
    Curse(Curse),
    /// It used Destiny Bond: a foe whose move knocks it out before it moves again faints
    /// too.
    DestinyBond(DestinyBond),
    /// It's underground in the middle of Dig, and most moves miss it.
    Dig(Dig),
    /// Disable, which stops its holder using the move it used last.
    Disable(Disable),
    /// It's underwater in the middle of Dive, and most moves miss it.
    Dive(Dive),
    /// Dragon Cheer, which raises its holder's critical-hit stage.
    DragonCheer(DragonCheer),
    /// It's charging Electro Shot.
    ElectroShot(Charging),
    /// Electrify made it: its moves this turn are Electric.
    Electrify(Electrify),
    /// Encore, which keeps its holder to the move it used last.
    Encore(Encore),
    /// It used Endure, and can't be knocked out by a move this turn.
    Endure(Endure),
    /// Flash Fire's boost, after a Fire move hit its holder.
    FlashFire(FlashFire),
    /// It's throwing its item with Fling, which it loses once the move has hit.
    Fling(Fling),
    /// It used Follow Me, and draws foes' moves to itself this turn.
    FollowMe(FollowMe),
    /// It flinched, and can't move this turn.
    Flinch(Flinch),
    /// It's in the air in the middle of Fly, and most moves miss it.
    Fly(Fly),
    /// Focus Energy, which raises its holder's critical-hit stage.
    FocusEnergy(FocusEnergy),
    /// It's tightening its focus for Focus Punch this turn, which an attack that hits it
    /// breaks.
    FocusPunch(FocusPunch),
    /// Gastro Acid, which suppresses its holder's ability.
    GastroAcid(GastroAcid),
    /// It used up a gem, which makes its attacks stronger this turn.
    Gem(Gem),
    /// It used Glaive Rush: moves aimed at it can't miss and do twice the damage until it
    /// moves again.
    GlaiveRush(GlaiveRush),
    /// Heal Block, which stops it healing and using moves that heal.
    HealBlock(HealBlock),
    /// Its ally's Helping Hand, which makes its move stronger this turn.
    HelpingHand(HelpingHand),
    /// It used Imprison, which stops its foes using the moves it knows.
    Imprison(Imprison),
    /// It used Ingrain: it heals at the end of each turn, and can't switch out or be
    /// forced out.
    Ingrain(Ingrain),
    /// It used No Retreat, and can't use it again while it stays on the field.
    NoRetreat(NoRetreat),
    /// It's held by Octolock: it can't switch out while the move's user is on the field,
    /// and its Defense and Special Defense fall at the end of each turn.
    Octolock(Octolock),
    /// It used King's Shield: attacks that Protect blocks don't reach it this turn, and
    /// one that touches it lowers its user's Attack.
    KingsShield(KingsShield),
    /// It's seeded by Leech Seed, and loses HP at the end of each turn to whoever is in
    /// the seeder's position.
    LeechSeed(LeechSeed),
    /// It used Lock-On: its next move against the Pokémon it locked on to can't miss.
    LockOn(LockOn),
    /// It's on a rampage, as after Outrage: locked into the move, then confused.
    LockedMove(LockedMove),
    /// It used Magnet Rise, and floats off the ground.
    MagnetRise(MagnetRise),
    /// It used Minimize: moves that stomp on a small target can't miss it and do twice
    /// the damage.
    Minimize(Minimize),
    /// It's charging Meteor Beam.
    MeteorBeam(Charging),
    /// Its Metronome item's count of the times it used the same move in a row.
    Metronome(Metronome),
    /// It chose Mirror Coat, and notes the last special attack by a foe that hurt it
    /// this turn.
    MirrorCoat(Counter),
    /// It has to recharge after a move such as Hyper Beam.
    MustRecharge(MustRecharge),
    /// It's held by a move such as Whirlpool: it's hurt at the end of each turn, and
    /// can't switch out while the move's user is on the field.
    PartiallyTrapped(PartiallyTrapped),
    /// Perish Song's count: its holder faints when it runs out.
    PerishSong(PerishSong),
    /// It's out of sight in the middle of Phantom Force, and every move misses it.
    PhantomForce(PhantomForce),
    /// It's charging Sky Attack.
    SkyAttack(Charging),
    /// It's charging Solar Beam.
    SolarBeam(Charging),
    /// It's charging Solar Blade.
    SolarBlade(Charging),
    /// It used Power Trick, and its Attack and Defense stats are swapped.
    PowerTrick(PowerTrick),
    /// It used Protect, and moves that Protect blocks don't reach it this turn.
    Protect(Protect),
    /// It used Rage Powder, and draws foes' moves to itself this turn, unless they're
    /// immune to powder.
    RagePowder(RagePowder),
    /// It's cured in salt by Salt Cure, and loses HP at the end of each turn.
    SaltCure(SaltCure),
    /// It used Roost, and isn't a Flying type for the rest of the turn.
    Roost(Roost),
    /// It was brought down by Smack Down, and is on the ground while it stays in.
    SmackDown(SmackDown),
    /// Sparkling Aria hit it, and is to cure its burn once it's done.
    SparklingAria(SparklingAria),
    /// It used Spiky Shield: moves that Protect blocks don't reach it this turn, and one
    /// that touches it hurts its user.
    SpikyShield(SpikyShield),
    /// It used a move of the Protect family, and using one again soon may not work.
    Stall(Stall),
    /// What it has stored with Stockpile, for Spit Up and Swallow.
    Stockpile(Stockpile),
    /// Its substitute, which takes hits meant for it.
    Substitute(Substitute),
    /// It's covered in syrup by Syrup Bomb, and its Speed drops at the end of each turn
    /// while the move's user is on the field.
    SyrupBomb(SyrupBomb),
    /// Taunt, which stops its holder using status moves.
    Taunt(Taunt),
    /// It was hit by Throat Chop, and can't use sound moves.
    ThroatChop(ThroatChop),
    /// Torment, which stops its holder using the same move twice in a row.
    Torment(Torment),
    /// It was trapped by a move such as Mean Look, and can't switch out while the move's
    /// user is on the field.
    Trapped(Trapped),
    /// It trapped a Pokémon with a move such as Mean Look, which goes free when it leaves
    /// the field.
    Trapper(Trapper),
    /// It's charging a move that strikes next turn, such as Bounce, and is locked into
    /// it.
    TwoTurnMove(TwoTurnMove),
    /// It has lost its item since Unburden came in, which doubles its Speed while it
    /// holds nothing.
    Unburden(Unburden),
    /// It's making an uproar, locked into Uproar, and nobody can fall asleep.
    Uproar(Uproar),
    /// It's drowsy from Yawn, and falls asleep at the end of the next turn.
    Yawn(Yawn),
}
