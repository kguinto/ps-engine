//! Changing a Pokémon's types: Showdown's `setType` and `addType`, and the `-start` lines
//! effects write about them. What's kept is in `pokemon_types.rs`.
//!
//! Setting a Pokémon's types takes away a type added before, and adding a type replaces
//! one added before. Showdown refuses to set the types of Arceus and Silvally, to set
//! Stellar, and to change the types of a Terastallized Pokémon; none of those can come
//! up in Champions, so here a change always happens. Whether it's worth making, such as
//! Soak's on a Pokémon that's only Water already, is up to each effect.
//!
//! Most effects say the new types with `-start|p1a: Kecleon|typechange|Dark`, with what
//! caused it after `[from]` for an ability, Burn Up and Double Shock, and an added type
//! with `-start|p2a: Snorlax|typeadd|Ghost|[from] move: Trick-or-Treat`. Reflect Type
//! writes its own line, which doesn't name the types, and may leave the types its user's
//! foes were shown as they were; the next turn shows the real ones as it starts
//! (`pokemon_types.rs`).

use crate::battle::Battle;
use crate::pokemon_types::{self, PokemonType, TypeChange};
use crate::{Arg, Effect, LineKind, PokemonId, Tag, TypeName};

impl Battle<'_> {
    /// Sets a Pokémon's types, as Showdown's `setType`, taking away any type added.
    pub(crate) fn set_type(&mut self, pokemon: PokemonId, types: Vec<PokemonType>) {
        let change = TypeChange {
            set: Some(types),
            ..TypeChange::default()
        };
        self.write_type_change(pokemon, change);
    }

    /// Adds a type to a Pokémon's, as Showdown's `addType`, in place of any added before.
    pub(crate) fn add_type(&mut self, pokemon: PokemonId, kind: TypeName) {
        let mut change = self.state.pokemon(pokemon).type_change().clone();
        change.added = Some(kind);
        self.write_type_change(pokemon, change);
    }

    /// Says a Pokémon's types are now what they are, the added one included, with what
    /// caused the change after `[from]` if given.
    pub(crate) fn say_types(&mut self, pokemon: PokemonId, from: Option<Effect>) {
        let types = self.state.pokemon(pokemon).listed_types(true);
        let mut args = vec![
            self.pokemon_arg(pokemon),
            Arg::Text("typechange".into()),
            Arg::Text(pokemon_types::shown(&types).into()),
        ];
        args.extend(from.map(Arg::from_effect));
        self.add(LineKind::VolatileStart, args);
    }

    /// Says a type was added to a Pokémon's, by `from`.
    pub(crate) fn say_type_added(&mut self, pokemon: PokemonId, kind: TypeName, from: Effect) {
        let args = vec![
            self.pokemon_arg(pokemon),
            Arg::Text("typeadd".into()),
            Arg::Text(PokemonType::Typed(kind).to_string().into()),
            Arg::from_effect(from),
        ];
        self.add(LineKind::VolatileStart, args);
    }

    /// As the turn starts, makes a Pokémon's types known if it keeps a record of any
    /// attack, even an ally's status move (`attacked_by.rs`), and
    /// shows its real types, without an added type, if its foes were last shown others,
    /// then the added type again, since the first line takes it away in the client:
    /// Showdown's `endTurn`. Under Illusion, the types are those of the Pokémon it looks
    /// like, and what its foes were shown of them (`illusion.rs`), but the added type is
    /// its own.
    pub(crate) fn show_real_types(&mut self, pokemon: PokemonId) {
        let holder = self.state.pokemon(pokemon);
        let mut change = holder.type_change().clone();
        if !holder.attacked_by().is_empty() {
            change.unknown = false;
        }
        let added = change.added;
        let seen = self.disguise(pokemon).unwrap_or(pokemon);
        if seen != pokemon {
            self.write_type_change(pokemon, change);
            change = self.state.pokemon(seen).type_change().clone();
        }
        let real = self.state.pokemon(seen).listed_types(false);
        let shown = change
            .apparent
            .as_ref()
            .is_some_and(|apparent| *apparent != real);
        if shown {
            change.apparent = None;
        }
        self.write_type_change(seen, change);
        if !shown {
            return;
        }
        let args = vec![
            self.pokemon_arg(pokemon),
            Arg::Text("typechange".into()),
            Arg::Text(pokemon_types::shown(&real).into()),
            Arg::Tag(Tag::Silent, None),
        ];
        self.add(LineKind::VolatileStart, args);
        if let Some(added) = added {
            let args = vec![
                self.pokemon_arg(pokemon),
                Arg::Text("typeadd".into()),
                Arg::Text(PokemonType::Typed(added).to_string().into()),
                Arg::Tag(Tag::Silent, None),
            ];
            self.add(LineKind::VolatileStart, args);
        }
    }
}
