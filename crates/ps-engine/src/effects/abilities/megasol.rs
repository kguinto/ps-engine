//! Mega Sol, Mega Meganium's ability: the moves its holder uses act as if in harsh
//! sunlight, whatever the weather.
//!
//! It has no handlers here. Showdown makes it part of a Pokémon's `effectiveWeather`:
//! while its holder is using a move, the move's own effects and the weather's handlers
//! see sun, as Weather Ball's type and Thunder's accuracy do, even under Cloud Nine
//! (`effective_weather.rs`). Its own `onWeatherModifyDamage` makes sun's change to its
//! holder's damage, a stronger Fire move and a weaker Water move, before the weather's
//! own, which then doesn't run (`damage.rs`).

use crate::effects::Hooks;

pub(super) const HOOKS: Hooks = Hooks::NONE;
