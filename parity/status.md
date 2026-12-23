<!-- Written by `cargo xtask parity check --write`. Don't edit. -->

# Parity with Pokémon Showdown

[See every scenario on `main` step by step](https://ps-engine-parity.pages.dev).

| | |
|---|---|
| Scenarios matched | 215 of 1556 |
| Battle engine scenarios matched | 119 of 195 |
| &emsp;in `start/` | 24 of 24 |
| &emsp;in `turn/` | 30 of 47 |
| &emsp;in `attack/` | 48 of 106 |
| &emsp;in `choice/` | 17 of 18 |
| Effect scenarios matched | 96 of 1361 |
| &emsp;in `ability/` | 28 of 427 |
| &emsp;in `item/` | 29 of 152 |
| &emsp;in `move/` | 32 of 634 |
| &emsp;in `condition/` | 7 of 63 |
| &emsp;in `mega-stone/` | 0 of 85 |
| Random battles matched | 0 of 1000 |
| Average share of a random battle matched | 6.0% |

## Showdown's code

What the scenarios run on Showdown, and what's verified: run by scenarios that the engine matches from start to end. Code that isn't counted is left out. An effect is tested in full when a scenario is written to test it, and the scenarios run all of its code and give every outcome of its rolls.

| | Run by a scenario | Verified |
|---|---|---|
| Battle engine methods run in full | 331 of 331 | 208 of 331 |
| Battle engine blocks not run | 0 | 317 |
| Outcomes of the battle engine's rolls | 63 of 63 | 51 of 63 |
| Effects tested in full | 665 of 665 | 41 of 665 |

## Effects ported

Of the effects that Showdown has code for, those the engine does, those that need nothing yet in the battles it can play (quiet), and those that stop a battle that reaches them.

| | Ported | Quiet | Unported | Of |
|---|---|---|---|---|
| Effects with code | 90 | 14 | 703 | 807 |
| &emsp;Abilities | 40 | 7 | 268 | 315 |
| &emsp;Items | 32 | 7 | 139 | 178 |
| &emsp;Moves | 9 | 0 | 271 | 280 |
| &emsp;Conditions | 9 | 0 | 25 | 34 |

## What stopped the scenarios

| | Scenarios |
|---|---|
| unported: ability: Infiltrator | 24 |
| unported: item: Metronome | 18 |
| unported: move: Super Fang | 18 |
| unported: ability: Commander | 15 |
| unported: move: Substitute | 13 |
| unported: item: Leftovers | 12 |
| unported: ability: Static | 11 |
| unported: ability: Disguise | 10 |
| unported: ability: Flower Veil | 10 |
| unported: ability: Magic Bounce | 10 |
| unported: ability: Keen Eye | 9 |
| unported: ability: Limber | 9 |
| unported: ability: Magic Guard | 9 |
| unported: ability: Mold Breaker | 9 |
| unported: ability: Stance Change | 9 |
| unported: move: Protect | 9 |
| unported: ability: Torrent | 8 |
| unported: item: Iron Ball | 8 |
| unported: move: Future Sight | 8 |
| unported: move: Solar Beam | 8 |
| unported: move: Taunt | 8 |
| unported: move: Will-O-Wisp | 8 |
| unported: ability: Flash Fire | 7 |
| unported: ability: Symbiosis | 7 |
| unported: move: Belly Drum | 7 |
| unported: move: Dragon Cheer | 7 |
| unported: move: Endure | 7 |
| unported: move: Sandstorm | 7 |
| unported: move: Stockpile | 7 |
| unported: ability: Effect Spore | 6 |
| unported: ability: Flame Body | 6 |
| unported: item: Leppa Berry | 6 |
| unported: move: Copycat | 6 |
| unported: move: Encore | 6 |
| unported: move: Focus Energy | 6 |
| unported: move: Instruct | 6 |
| unported: move: Leech Seed | 6 |
| unported: move: Mean Look | 6 |
| unported: move: Misty Terrain | 6 |
| unported: move: Reflect | 6 |
| unported: move: Shell Side Arm | 6 |
| unported: move: Stealth Rock | 6 |
| unported: move: Sunny Day | 6 |
| unported: ability: Compound Eyes | 5 |
| unported: ability: Cute Charm | 5 |
| unported: ability: Insomnia | 5 |
| unported: ability: Klutz | 5 |
| unported: ability: Opportunist | 5 |
| unported: ability: Ripen | 5 |
| unported: ability: Snow Cloak | 5 |
| unported: ability: Soundproof | 5 |
| unported: ability: Steadfast | 5 |
| unported: ability: Storm Drain | 5 |
| unported: ability: Swarm | 5 |
| unported: ability: Synchronize | 5 |
| unported: item: Choice Band | 5 |
| unported: item: Gengarite | 5 |
| unported: item: Mental Herb | 5 |
| unported: item: Mirror Herb | 5 |
| unported: move: Ally Switch | 5 |
| unported: move: Aurora Veil | 5 |
| unported: move: Charge | 5 |
| unported: move: Dig | 5 |
| unported: move: Disable | 5 |
| unported: move: Dragon Darts | 5 |
| unported: move: Fling | 5 |
| unported: move: Gravity | 5 |
| unported: move: Light Screen | 5 |
| unported: move: Rain Dance | 5 |
| unported: move: Safeguard | 5 |
| unported: move: Spiky Shield | 5 |
| unported: move: Terrain Pulse | 5 |
| unported: move: Toxic Spikes | 5 |
| unported: move: Weather Ball | 5 |
| unported: move: Wonder Room | 5 |
| unported: ability: Armor Tail | 4 |
| unported: ability: Cloud Nine | 4 |
| unported: ability: Dry Skin | 4 |
| unported: ability: Emergency Exit | 4 |
| unported: ability: Forewarn | 4 |
| unported: ability: Illuminate | 4 |
| unported: ability: Imposter | 4 |
| unported: ability: Moody | 4 |
| unported: ability: Natural Cure | 4 |
| unported: ability: Oblivious | 4 |
| unported: ability: Poison Point | 4 |
| unported: ability: Sand Rush | 4 |
| unported: ability: Unburden | 4 |
| unported: ability: Water Bubble | 4 |
| unported: item: Air Balloon | 4 |
| unported: item: Choice Specs | 4 |
| unported: item: Kangaskhanite | 4 |
| unported: move: Acupressure | 4 |
| unported: move: Baneful Bunker | 4 |
| unported: move: Destiny Bond | 4 |
| unported: move: Dive | 4 |
| unported: move: Electric Terrain | 4 |
| unported: move: Facade | 4 |
| unported: move: Magnet Rise | 4 |
| unported: move: Octolock | 4 |
| unported: move: Outrage | 4 |
| unported: move: Pollen Puff | 4 |
| unported: move: Psychic Terrain | 4 |
| unported: move: Raging Bull | 4 |
| unported: move: Rest | 4 |
| unported: move: Shed Tail | 4 |
| unported: move: Simple Beam | 4 |
| unported: move: Sleep Talk | 4 |
| unported: move: Throat Chop | 4 |
| unported: move: Toxic | 4 |
| unported: move: Transform | 4 |
| unported: move: Tri Attack | 4 |
| unported: Curse from a Ghost type | 3 |
| unported: Cursed Body disabling a move | 3 |
| unported: ability: Anticipation | 3 |
| unported: ability: Battle Bond | 3 |
| unported: ability: Berserk | 3 |
| unported: ability: Cud Chew | 3 |
| unported: ability: Harvest | 3 |
| unported: ability: Healer | 3 |
| unported: ability: Hunger Switch | 3 |
| unported: ability: Ice Body | 3 |
| unported: ability: Illusion | 3 |
| unported: ability: Iron Fist | 3 |
| unported: ability: Lightning Rod | 3 |
| unported: ability: Liquid Ooze | 3 |
| unported: ability: Magician | 3 |
| unported: ability: Magma Armor | 3 |
| unported: ability: Minus | 3 |
| unported: ability: Protean | 3 |
| unported: ability: Purifying Salt | 3 |
| unported: ability: Queenly Majesty | 3 |
| unported: ability: Receiver | 3 |
| unported: ability: Slow Start | 3 |
| unported: ability: Sweet Veil | 3 |
| unported: ability: Thermal Exchange | 3 |
| unported: ability: Toxic Debris | 3 |
| unported: ability: Vital Spirit | 3 |
| unported: ability: Zero to Hero | 3 |
| unported: item: Black Belt | 3 |
| unported: item: Eelektrossite | 3 |
| unported: item: Focus Band | 3 |
| unported: item: Light Clay | 3 |
| unported: item: Lum Berry | 3 |
| unported: item: Meganiumite | 3 |
| unported: item: Metal Coat | 3 |
| unported: item: Oran Berry | 3 |
| unported: item: Pinsirite | 3 |
| unported: item: Scovillainite | 3 |
| unported: item: Victreebelite | 3 |
| unported: move: After You | 3 |
| unported: move: Attract | 3 |
| unported: move: Block | 3 |
| unported: move: Burn Up | 3 |
| unported: move: Comeuppance | 3 |
| unported: move: Counter | 3 |
| unported: move: Dire Claw | 3 |
| unported: move: Eerie Spell | 3 |
| unported: move: Fake Out | 3 |
| unported: move: Fly | 3 |
| unported: move: Focus Punch | 3 |
| unported: move: Follow Me | 3 |
| unported: move: Forest's Curse | 3 |
| unported: move: Gastro Acid | 3 |
| unported: move: Grassy Terrain | 3 |
| unported: move: Healing Wish | 3 |
| unported: move: Jaw Lock | 3 |
| unported: move: Low Kick | 3 |
| unported: move: Magic Room | 3 |
| unported: move: Mirror Coat | 3 |
| unported: move: Skill Swap | 3 |
| unported: move: Sleep Powder | 3 |
| unported: move: Smack Down | 3 |
| unported: move: Snowscape | 3 |
| unported: move: Solar Blade | 3 |
| unported: move: Stone Axe | 3 |
| unported: move: Thunder | 3 |
| unported: move: Triple Axel | 3 |
| unported: move: Wish | 3 |
| unported: move: Yawn | 3 |
| unported: status: frz | 3 |
| unported: Struggle | 2 |
| unported: a side effect's confusion | 2 |
| unported: ability: Anger Point | 2 |
| unported: ability: Aroma Veil | 2 |
| unported: ability: Battle Armor | 2 |
| unported: ability: Big Pecks | 2 |
| unported: ability: Color Change | 2 |
| unported: ability: Contrary | 2 |
| unported: ability: Damp | 2 |
| unported: ability: Download | 2 |
| unported: ability: Electromorphosis | 2 |
| unported: ability: Forecast | 2 |
| unported: ability: Friend Guard | 2 |
| unported: ability: Good as Gold | 2 |
| unported: ability: Gooey | 2 |
| unported: ability: Heatproof | 2 |
| unported: ability: Leaf Guard | 2 |
| unported: ability: Libero | 2 |
| unported: ability: Mega Launcher | 2 |
| unported: ability: Mimicry | 2 |
| unported: ability: Motor Drive | 2 |
| unported: ability: Mummy | 2 |
| unported: ability: Overcoat | 2 |
| unported: ability: Own Tempo | 2 |
| unported: ability: Pickpocket | 2 |
| unported: ability: Pickup | 2 |
| unported: ability: Poison Touch | 2 |
| unported: ability: Punk Rock | 2 |
| unported: ability: Pure Power | 2 |
| unported: ability: Quick Draw | 2 |
| unported: ability: Regenerator | 2 |
| unported: ability: Rivalry | 2 |
| unported: ability: Run Away | 2 |
| unported: ability: Sap Sipper | 2 |
| unported: ability: Shed Skin | 2 |
| unported: ability: Solid Rock | 2 |
| unported: ability: Stakeout | 2 |
| unported: ability: Stalwart | 2 |
| unported: ability: Stench | 2 |
| unported: ability: Sticky Hold | 2 |
| unported: ability: Supreme Overlord | 2 |
| unported: ability: Surge Surfer | 2 |
| unported: ability: Tough Claws | 2 |
| unported: ability: Unaware | 2 |
| unported: ability: Volt Absorb | 2 |
| unported: ability: Wandering Spirit | 2 |
| unported: ability: Water Absorb | 2 |
| unported: ability: Water Veil | 2 |
| unported: ability: White Smoke | 2 |
| unported: item: Adrenaline Orb | 2 |
| unported: item: Big Root | 2 |
| unported: item: Eject Button | 2 |
| unported: item: Flame Orb | 2 |
| unported: item: Gardevoirite | 2 |
| unported: item: Houndoominite | 2 |
| unported: item: Light Ball | 2 |
| unported: item: Lopunnite | 2 |
| unported: item: Meowsticite | 2 |
| unported: item: Metagrossite | 2 |
| unported: item: Pecha Berry | 2 |
| unported: item: Red Card | 2 |
| unported: item: Rocky Helmet | 2 |
| unported: item: Silk Scarf | 2 |
| unported: item: Weakness Policy | 2 |
| unported: move: Axe Kick | 2 |
| unported: move: Baton Pass | 2 |
| unported: move: Brick Break | 2 |
| unported: move: Ceaseless Edge | 2 |
| unported: move: Clangorous Soul | 2 |
| unported: move: Confuse Ray | 2 |
| unported: move: Conversion 2 | 2 |
| unported: move: Court Change | 2 |
| unported: move: Crush Grip | 2 |
| unported: move: Detect | 2 |
| unported: move: Electrify | 2 |
| unported: move: Electro Shot | 2 |
| unported: move: Endeavor | 2 |
| unported: move: Final Gambit | 2 |
| unported: move: First Impression | 2 |
| unported: move: Grass Knot | 2 |
| unported: move: Growth | 2 |
| unported: move: Hard Press | 2 |
| unported: move: Haze | 2 |
| unported: move: Heal Pulse | 2 |
| unported: move: Heat Crash | 2 |
| unported: move: Heavy Slam | 2 |
| unported: move: Hurricane | 2 |
| unported: move: Ice Spinner | 2 |
| unported: move: Ingrain | 2 |
| unported: move: Knock Off | 2 |
| unported: move: Lock-On | 2 |
| unported: move: Metal Burst | 2 |
| unported: move: No Retreat | 2 |
| unported: move: Payback | 2 |
| unported: move: Perish Song | 2 |
| unported: move: Phantom Force | 2 |
| unported: move: Power Trick | 2 |
| unported: move: Psychic Fangs | 2 |
| unported: move: Quash | 2 |
| unported: move: Quick Guard | 2 |
| unported: move: Rage Powder | 2 |
| unported: move: Recycle | 2 |
| unported: move: Reflect Type | 2 |
| unported: move: Rising Voltage | 2 |
| unported: move: Role Play | 2 |
| unported: move: Round | 2 |
| unported: move: Sparkling Aria | 2 |
| unported: move: Spikes | 2 |
| unported: move: Spirit Shackle | 2 |
| unported: move: Steel Beam | 2 |
| unported: move: Steel Roller | 2 |
| unported: move: Strength Sap | 2 |
| unported: move: Stuff Cheeks | 2 |
| unported: move: Sucker Punch | 2 |
| unported: move: Swagger | 2 |
| unported: move: Syrup Bomb | 2 |
| unported: move: Topsy-Turvy | 2 |
| unported: move: Trick-or-Treat | 2 |
| unported: move: Upper Hand | 2 |
| unported: Grassy Terrain's healing | 1 |
| unported: a choice refused with a new request | 1 |
| unported: a move aimed at random by an automatic choice | 1 |
| unported: ability: Adaptability | 1 |
| unported: ability: Aftermath | 1 |
| unported: ability: Analytic | 1 |
| unported: ability: Bulletproof | 1 |
| unported: ability: Cheek Pouch | 1 |
| unported: ability: Competitive | 1 |
| unported: ability: Corrosion | 1 |
| unported: ability: Costar | 1 |
| unported: ability: Curious Medicine | 1 |
| unported: ability: Defiant | 1 |
| unported: ability: Dragon's Maw | 1 |
| unported: ability: Earth Eater | 1 |
| unported: ability: Filter | 1 |
| unported: ability: Fluffy | 1 |
| unported: ability: Frisk | 1 |
| unported: ability: Gale Wings | 1 |
| unported: ability: Gluttony | 1 |
| unported: ability: Grass Pelt | 1 |
| unported: ability: Heavy Metal | 1 |
| unported: ability: Hospitality | 1 |
| unported: ability: Hustle | 1 |
| unported: ability: Hydration | 1 |
| unported: ability: Justified | 1 |
| unported: ability: Liquid Voice | 1 |
| unported: ability: Long Reach | 1 |
| unported: ability: Merciless | 1 |
| unported: ability: Moxie | 1 |
| unported: ability: Multiscale | 1 |
| unported: ability: Parental Bond | 1 |
| unported: ability: Plus | 1 |
| unported: ability: Poison Heal | 1 |
| unported: ability: Quick Feet | 1 |
| unported: ability: Rain Dish | 1 |
| unported: ability: Rattled | 1 |
| unported: ability: Reckless | 1 |
| unported: ability: Refrigerate | 1 |
| unported: ability: Sand Spit | 1 |
| unported: ability: Seed Sower | 1 |
| unported: ability: Sharpness | 1 |
| unported: ability: Shell Armor | 1 |
| unported: ability: Skill Link | 1 |
| unported: ability: Slush Rush | 1 |
| unported: ability: Sniper | 1 |
| unported: ability: Stamina | 1 |
| unported: ability: Steely Spirit | 1 |
| unported: ability: Strong Jaw | 1 |
| unported: ability: Super Luck | 1 |
| unported: ability: Supersweet Syrup | 1 |
| unported: ability: Tangled Feet | 1 |
| unported: ability: Telepathy | 1 |
| unported: ability: Toxic Boost | 1 |
| unported: ability: Transistor | 1 |
| unported: ability: Weak Armor | 1 |
| unported: item: Absolite | 1 |
| unported: item: Absolite Z | 1 |
| unported: item: Aerodactylite | 1 |
| unported: item: Altarianite | 1 |
| unported: item: Aspear Berry | 1 |
| unported: item: Binding Band | 1 |
| unported: item: Black Glasses | 1 |
| unported: item: Blazikenite | 1 |
| unported: item: Charizardite X | 1 |
| unported: item: Charizardite Y | 1 |
| unported: item: Cheri Berry | 1 |
| unported: item: Chesnaughtite | 1 |
| unported: item: Chesto Berry | 1 |
| unported: item: Chimechite | 1 |
| unported: item: Crabominite | 1 |
| unported: item: Delphoxite | 1 |
| unported: item: Dragon Fang | 1 |
| unported: item: Dragoninite | 1 |
| unported: item: Electric Seed | 1 |
| unported: item: Emboarite | 1 |
| unported: item: Expert Belt | 1 |
| unported: item: Fairy Feather | 1 |
| unported: item: Floettite | 1 |
| unported: item: Garchompite | 1 |
| unported: item: Garchompite Z | 1 |
| unported: item: Glalitite | 1 |
| unported: item: Golurkite | 1 |
| unported: item: Grassy Seed | 1 |
| unported: item: Gyaradosite | 1 |
| unported: item: Hard Stone | 1 |
| unported: item: Latiasite | 1 |
| unported: item: Latiosite | 1 |
| unported: item: Leek | 1 |
| unported: item: Lucarionite | 1 |
| unported: item: Lucarionite Z | 1 |
| unported: item: Magnet | 1 |
| unported: item: Manectite | 1 |
| unported: item: Mawilite | 1 |
| unported: item: Miracle Seed | 1 |
| unported: item: Misty Seed | 1 |
| unported: item: Muscle Band | 1 |
| unported: item: Mystic Water | 1 |
| unported: item: Never-Melt Ice | 1 |
| unported: item: Persim Berry | 1 |
| unported: item: Poison Barb | 1 |
| unported: item: Psychic Seed | 1 |
| unported: item: Pyroarite | 1 |
| unported: item: Rawst Berry | 1 |
| unported: item: Salamencite | 1 |
| unported: item: Sceptilite | 1 |
| unported: item: Sharp Beak | 1 |
| unported: item: Sharpedonite | 1 |
| unported: item: Shed Shell | 1 |
| unported: item: Silver Powder | 1 |
| unported: item: Slowbronite | 1 |
| unported: item: Soft Sand | 1 |
| unported: item: Spell Tag | 1 |
| unported: item: Staraptite | 1 |
| unported: item: Steelixite | 1 |
| unported: item: Tatsugirinite | 1 |
| unported: item: Toxic Orb | 1 |
| unported: item: Twisted Spoon | 1 |
| unported: item: Tyranitarite | 1 |
| unported: item: Venusaurite | 1 |
| unported: item: Wise Glasses | 1 |
| unported: item: Zoom Lens | 1 |
| unported: move: Alluring Voice | 1 |
| unported: move: Aqua Ring | 1 |
| unported: move: Assurance | 1 |
| unported: move: Avalanche | 1 |
| unported: move: Barb Barrage | 1 |
| unported: move: Beak Blast | 1 |
| unported: move: Beat Up | 1 |
| unported: move: Belch | 1 |
| unported: move: Blizzard | 1 |
| unported: move: Bounce | 1 |
| unported: move: Bug Bite | 1 |
| unported: move: Burning Jealousy | 1 |
| unported: move: Clear Smog | 1 |
| unported: move: Conversion | 1 |
| unported: move: Defog | 1 |
| unported: move: Doodle | 1 |
| unported: move: Double Shock | 1 |
| unported: move: Dragon Energy | 1 |
| unported: move: Electro Ball | 1 |
| unported: move: Entrainment | 1 |
| unported: move: Eruption | 1 |
| unported: move: Expanding Force | 1 |
| unported: move: Explosion | 1 |
| unported: move: Fairy Lock | 1 |
| unported: move: Feint | 1 |
| unported: move: Fell Stinger | 1 |
| unported: move: Fickle Beam | 1 |
| unported: move: Flail | 1 |
| unported: move: Flying Press | 1 |
| unported: move: Freeze-Dry | 1 |
| unported: move: Glaive Rush | 1 |
| unported: move: Grassy Glide | 1 |
| unported: move: Grav Apple | 1 |
| unported: move: Guard Split | 1 |
| unported: move: Guard Swap | 1 |
| unported: move: Gyro Ball | 1 |
| unported: move: Heal Bell | 1 |
| unported: move: Hex | 1 |
| unported: move: High Jump Kick | 1 |
| unported: move: Hypnosis | 1 |
| unported: move: Infernal Parade | 1 |
| unported: move: Lash Out | 1 |
| unported: move: Last Resort | 1 |
| unported: move: Last Respects | 1 |
| unported: move: Magic Powder | 1 |
| unported: move: Magnetic Flux | 1 |
| unported: move: Meteor Beam | 1 |
| unported: move: Minimize | 1 |
| unported: move: Misty Explosion | 1 |
| unported: move: Moonlight | 1 |
| unported: move: Morning Sun | 1 |
| unported: move: Order Up | 1 |
| unported: move: Pain Split | 1 |
| unported: move: Pluck | 1 |
| unported: move: Poison Powder | 1 |
| unported: move: Power Split | 1 |
| unported: move: Power Swap | 1 |
| unported: move: Power Trip | 1 |
| unported: move: Psychic Noise | 1 |
| unported: move: Rage Fist | 1 |
| unported: move: Reversal | 1 |
| unported: move: Roost | 1 |
| unported: move: Salt Cure | 1 |
| unported: move: Scald | 1 |
| unported: move: Sky Attack | 1 |
| unported: move: Snore | 1 |
| unported: move: Soak | 1 |
| unported: move: Speed Swap | 1 |
| unported: move: Spit Up | 1 |
| unported: move: Spore | 1 |
| unported: move: Sticky Web | 1 |
| unported: move: Stomping Tantrum | 1 |
| unported: move: Stored Power | 1 |
| unported: move: Supercell Slam | 1 |
| unported: move: Switcheroo | 1 |
| unported: move: Synthesis | 1 |
| unported: move: Teatime | 1 |
| unported: move: Temper Flare | 1 |
| unported: move: Tidy Up | 1 |
| unported: move: Torment | 1 |
| unported: move: Trick | 1 |
| unported: move: Uproar | 1 |
| unported: move: Venoshock | 1 |
| unported: move: Water Shuriken | 1 |
| unported: move: Water Spout | 1 |
| unported: move: Whirlpool | 1 |
| unported: move: Wide Guard | 1 |
| unported: move: Worry Seed | 1 |
| unported: status: brn | 1 |
| unported: status: tox | 1 |

## What stopped the random battles

| | Battles |
|---|---|
| unported: ability: Friend Guard | 20 |
| unported: ability: Frisk | 17 |
| unported: ability: Limber | 17 |
| unported: ability: Torrent | 17 |
| unported: ability: Ice Body | 16 |
| unported: ability: Aroma Veil | 15 |
| unported: ability: Infiltrator | 15 |
| unported: ability: Keen Eye | 15 |
| unported: ability: Compound Eyes | 14 |
| unported: ability: Moxie | 14 |
| unported: ability: Pickup | 12 |
| unported: ability: Static | 12 |
| unported: item: Mystic Water | 12 |
| unported: ability: Flash Fire | 11 |
| unported: ability: Gluttony | 11 |
| unported: ability: Sweet Veil | 11 |
| unported: ability: Synchronize | 11 |
| unported: ability: Justified | 10 |
| unported: ability: Steadfast | 10 |
| unported: ability: Weak Armor | 10 |
| unported: ability: Battle Bond | 9 |
| unported: ability: Defiant | 9 |
| unported: ability: Iron Fist | 9 |
| unported: ability: Mold Breaker | 9 |
| unported: ability: Swarm | 9 |
| unported: ability: Commander | 8 |
| unported: ability: Pickpocket | 8 |
| unported: ability: Plus | 8 |
| unported: ability: Poison Point | 8 |
| unported: ability: Poison Touch | 8 |
| unported: ability: Regenerator | 8 |
| unported: ability: Unburden | 8 |
| unported: item: Light Clay | 8 |
| unported: ability: Cute Charm | 7 |
| unported: ability: Oblivious | 7 |
| unported: ability: Own Tempo | 7 |
| unported: ability: Sap Sipper | 7 |
| unported: ability: Stance Change | 7 |
| unported: ability: Telepathy | 7 |
| unported: item: Big Root | 7 |
| unported: item: Lum Berry | 7 |
| unported: item: Rocky Helmet | 7 |
| unported: ability: Competitive | 6 |
| unported: ability: Damp | 6 |
| unported: ability: Flame Body | 6 |
| unported: ability: Good as Gold | 6 |
| unported: ability: Hunger Switch | 6 |
| unported: ability: Lightning Rod | 6 |
| unported: ability: Magic Bounce | 6 |
| unported: ability: Sniper | 6 |
| unported: ability: Soundproof | 6 |
| unported: ability: Storm Drain | 6 |
| unported: ability: Symbiosis | 6 |
| unported: item: Black Belt | 6 |
| unported: item: Persim Berry | 6 |
| unported: item: Poison Barb | 6 |
| unported: item: Twisted Spoon | 6 |
| unported: ability: Corrosion | 5 |
| unported: ability: Disguise | 5 |
| unported: ability: Insomnia | 5 |
| unported: ability: Moody | 5 |
| unported: ability: Protean | 5 |
| unported: ability: Sand Rush | 5 |
| unported: ability: Shed Skin | 5 |
| unported: ability: Snow Cloak | 5 |
| unported: ability: Solid Rock | 5 |
| unported: ability: Surge Surfer | 5 |
| unported: ability: Tough Claws | 5 |
| unported: ability: Water Bubble | 5 |
| unported: ability: Zero to Hero | 5 |
| unported: item: Binding Band | 5 |
| unported: item: Eject Button | 5 |
| unported: item: Flame Orb | 5 |
| unported: item: Focus Band | 5 |
| unported: item: Grassy Seed | 5 |
| unported: ability: Adaptability | 4 |
| unported: ability: Flower Veil | 4 |
| unported: ability: Forecast | 4 |
| unported: ability: Gale Wings | 4 |
| unported: ability: Harvest | 4 |
| unported: ability: Hustle | 4 |
| unported: ability: Hydration | 4 |
| unported: ability: Illusion | 4 |
| unported: ability: Imposter | 4 |
| unported: ability: Leaf Guard | 4 |
| unported: ability: Multiscale | 4 |
| unported: ability: Natural Cure | 4 |
| unported: ability: Punk Rock | 4 |
| unported: ability: Sharpness | 4 |
| unported: ability: Vital Spirit | 4 |
| unported: item: Aspear Berry | 4 |
| unported: item: Cheri Berry | 4 |
| unported: item: Fairy Feather | 4 |
| unported: item: Gengarite | 4 |
| unported: item: Leek | 4 |
| unported: item: Light Ball | 4 |
| unported: item: Oran Berry | 4 |
| unported: item: Spell Tag | 4 |
| unported: item: Steelixite | 4 |
| unported: item: Victreebelite | 4 |
| unported: item: Weakness Policy | 4 |
| unported: item: Wise Glasses | 4 |
| unported: ability: Anger Point | 3 |
| unported: ability: Battle Armor | 3 |
| unported: ability: Cheek Pouch | 3 |
| unported: ability: Cud Chew | 3 |
| unported: ability: Dry Skin | 3 |
| unported: ability: Emergency Exit | 3 |
| unported: ability: Gooey | 3 |
| unported: ability: Healer | 3 |
| unported: ability: Heavy Metal | 3 |
| unported: ability: Klutz | 3 |
| unported: ability: Long Reach | 3 |
| unported: ability: Merciless | 3 |
| unported: ability: Motor Drive | 3 |
| unported: ability: Mummy | 3 |
| unported: ability: Opportunist | 3 |
| unported: ability: Pure Power | 3 |
| unported: ability: Reckless | 3 |
| unported: ability: Refrigerate | 3 |
| unported: ability: Rivalry | 3 |
| unported: ability: Sand Spit | 3 |
| unported: ability: Skill Link | 3 |
| unported: ability: Slow Start | 3 |
| unported: ability: Stamina | 3 |
| unported: ability: Sticky Hold | 3 |
| unported: ability: Strong Jaw | 3 |
| unported: ability: Tangled Feet | 3 |
| unported: ability: Toxic Boost | 3 |
| unported: ability: Water Absorb | 3 |
| unported: item: Air Balloon | 3 |
| unported: item: Choice Specs | 3 |
| unported: item: Garchompite Z | 3 |
| unported: item: Leppa Berry | 3 |
| unported: item: Magnet | 3 |
| unported: item: Metronome | 3 |
| unported: item: Miracle Seed | 3 |
| unported: item: Mirror Herb | 3 |
| unported: item: Muscle Band | 3 |
| unported: item: Pecha Berry | 3 |
| unported: item: Red Card | 3 |
| unported: item: Sceptilite | 3 |
| unported: item: Scizorite | 3 |
| unported: item: Sharp Beak | 3 |
| unported: item: Silver Powder | 3 |
| unported: ability: Aftermath | 2 |
| unported: ability: Download | 2 |
| unported: ability: Dragon's Maw | 2 |
| unported: ability: Fluffy | 2 |
| unported: ability: Grass Pelt | 2 |
| unported: ability: Illuminate | 2 |
| unported: ability: Liquid Ooze | 2 |
| unported: ability: Magic Guard | 2 |
| unported: ability: Mega Launcher | 2 |
| unported: ability: Overcoat | 2 |
| unported: ability: Pixilate | 2 |
| unported: ability: Receiver | 2 |
| unported: ability: Ripen | 2 |
| unported: ability: Run Away | 2 |
| unported: ability: Screen Cleaner | 2 |
| unported: ability: Stakeout | 2 |
| unported: ability: Steely Spirit | 2 |
| unported: ability: Super Luck | 2 |
| unported: ability: Transistor | 2 |
| unported: ability: Unaware | 2 |
| unported: ability: Volt Absorb | 2 |
| unported: item: Adrenaline Orb | 2 |
| unported: item: Aerodactylite | 2 |
| unported: item: Chesnaughtite | 2 |
| unported: item: Chesto Berry | 2 |
| unported: item: Chimechite | 2 |
| unported: item: Choice Band | 2 |
| unported: item: Dragon Fang | 2 |
| unported: item: Eelektrossite | 2 |
| unported: item: Garchompite | 2 |
| unported: item: Houndoominite | 2 |
| unported: item: Iron Ball | 2 |
| unported: item: Kangaskhanite | 2 |
| unported: item: Leftovers | 2 |
| unported: item: Malamarite | 2 |
| unported: item: Metagrossite | 2 |
| unported: item: Metal Coat | 2 |
| unported: item: Psychic Seed | 2 |
| unported: item: Salamencite | 2 |
| unported: item: Sharpedonite | 2 |
| unported: item: Shed Shell | 2 |
| unported: item: Soft Sand | 2 |
| unported: item: Tyranitarite | 2 |
| unported: item: Venusaurite | 2 |
| unported: item: Zoom Lens | 2 |
| unported: ability: Analytic | 1 |
| unported: ability: Anticipation | 1 |
| unported: ability: Armor Tail | 1 |
| unported: ability: Berserk | 1 |
| unported: ability: Bulletproof | 1 |
| unported: ability: Color Change | 1 |
| unported: ability: Contrary | 1 |
| unported: ability: Costar | 1 |
| unported: ability: Curious Medicine | 1 |
| unported: ability: Earth Eater | 1 |
| unported: ability: Electromorphosis | 1 |
| unported: ability: Heatproof | 1 |
| unported: ability: Liquid Voice | 1 |
| unported: ability: Magician | 1 |
| unported: ability: Magma Armor | 1 |
| unported: ability: Minus | 1 |
| unported: ability: Quick Feet | 1 |
| unported: ability: Rain Dish | 1 |
| unported: ability: Seed Sower | 1 |
| unported: ability: Shell Armor | 1 |
| unported: ability: Slush Rush | 1 |
| unported: ability: Stench | 1 |
| unported: ability: Supreme Overlord | 1 |
| unported: ability: Thermal Exchange | 1 |
| unported: ability: Wandering Spirit | 1 |
| unported: ability: White Smoke | 1 |
| unported: item: Banettite | 1 |
| unported: item: Black Glasses | 1 |
| unported: item: Blazikenite | 1 |
| unported: item: Charizardite Y | 1 |
| unported: item: Crabominite | 1 |
| unported: item: Dragoninite | 1 |
| unported: item: Electric Seed | 1 |
| unported: item: Expert Belt | 1 |
| unported: item: Feraligite | 1 |
| unported: item: Froslassite | 1 |
| unported: item: Glalitite | 1 |
| unported: item: Hard Stone | 1 |
| unported: item: Latiosite | 1 |
| unported: item: Mawilite | 1 |
| unported: item: Mental Herb | 1 |
| unported: item: Meowsticite | 1 |
| unported: item: Misty Seed | 1 |
| unported: item: Never-Melt Ice | 1 |
| unported: item: Pinsirite | 1 |
| unported: item: Pyroarite | 1 |
| unported: item: Rawst Berry | 1 |
| unported: item: Scraftinite | 1 |
| unported: item: Silk Scarf | 1 |
| unported: item: Staraptite | 1 |
| unported: item: Toxic Orb | 1 |

## Scenarios

| | |
|---|---|
| ability/adaptability-boosts-own-type | unported: ability: Adaptability |
| ability/aerilate-makes-normal-moves-flying | unported: item: Pinsirite |
| ability/aerilate-not-weather-ball | unported: item: Pinsirite |
| ability/aftermath-hurts-attacker | unported: ability: Aftermath |
| ability/analytic-boosts-when-last | unported: ability: Analytic |
| ability/anger-point-critical-hit | unported: ability: Anger Point |
| ability/anger-point-knocked-out | unported: ability: Anger Point |
| ability/anticipation-no-danger | unported: ability: Anticipation |
| ability/anticipation-one-hit-move | unported: ability: Anticipation |
| ability/anticipation-super-effective-move | unported: ability: Anticipation |
| ability/armor-tail-allows-side-moves-and-self-moves | unported: ability: Armor Tail |
| ability/armor-tail-blocks-prankster-perish-song | unported: ability: Armor Tail |
| ability/armor-tail-blocks-priority | unported: ability: Armor Tail |
| ability/armor-tail-ignored-by-mold-breaker | unported: ability: Armor Tail |
| ability/aroma-veil-blocks-cute-charm | unported: ability: Aroma Veil |
| ability/aroma-veil-blocks-taunt | unported: ability: Aroma Veil |
| ability/aura-guard-halves-contact | unported: item: Lucarionite Z |
| ability/battle-armor-blocks-critical-hits | unported: ability: Battle Armor |
| ability/battle-bond-boosts-once | unported: ability: Battle Bond |
| ability/battle-bond-not-from-item | unported: ability: Battle Bond |
| ability/battle-bond-water-shuriken | unported: ability: Battle Bond |
| ability/berserk-before-berry | unported: ability: Berserk |
| ability/berserk-two-hits | unported: ability: Berserk |
| ability/big-pecks-blocks-screech | unported: ability: Big Pecks |
| ability/big-pecks-blocks-silently | unported: ability: Big Pecks |
| ability/blaze-boosts-physical | unported: move: Super Fang |
| ability/blaze-boosts-special | unported: move: Super Fang |
| ability/bulletproof-blocks-shadow-ball | unported: ability: Bulletproof |
| ability/cheek-pouch-heals-after-berry | unported: ability: Cheek Pouch |
| ability/chlorophyll-doubles-speed-in-sun | unported: move: Sunny Day |
| ability/clear-body-blocks-side-effects-silently | unported: move: Octolock |
| ability/clear-body-blocks-stat-drop | unported: move: Swagger |
| ability/clear-body-ignored-by-mold-breaker | unported: ability: Mold Breaker |
| ability/cloud-nine-does-not-stop-electric-terrain | unported: ability: Cloud Nine |
| ability/cloud-nine-keeps-weather-ball-normal | unported: ability: Cloud Nine |
| ability/cloud-nine-stops-swift-swim | unported: ability: Cloud Nine |
| ability/cloud-nine-stops-weather | unported: ability: Cloud Nine |
| ability/color-change-before-curse | unported: ability: Color Change |
| ability/color-change-takes-type | unported: ability: Color Change |
| ability/commander-copied-by-ditto | unported: ability: Imposter |
| ability/commander-does-nothing-in-singles | unported: ability: Commander |
| ability/commander-dondozo-cannot-be-roared | unported: ability: Commander |
| ability/commander-dondozo-faints | unported: ability: Commander |
| ability/commander-enters-dondozo | unported: ability: Commander |
| ability/commander-only-once | unported: ability: Commander |
| ability/commander-partner-switches | unported: ability: Commander |
| ability/competitive-foe-lowers-stat | unported: ability: Competitive |
| ability/compound-eyes-helps-accuracy | unported: ability: Compound Eyes |
| ability/compound-eyes-hurricane-in-rain | unported: ability: Compound Eyes |
| ability/contrary-reverses-stat-changes | unported: ability: Contrary |
| ability/corrosion-poisons-steel-type | unported: ability: Corrosion |
| ability/costar-copies-boosts | unported: move: Dragon Cheer |
| ability/costar-copies-focus-energy | unported: move: Focus Energy |
| ability/costar-no-partner | unported: ability: Costar |
| ability/cud-chew-after-end-of-turn-berry | unported: ability: Cud Chew |
| ability/cud-chew-eats-berry-again | unported: ability: Cud Chew |
| ability/curious-medicine-resets-partner | unported: ability: Curious Medicine |
| ability/cursed-body-disables-move | unported: Cursed Body disabling a move |
| ability/cursed-body-does-not-always-disable | unported: Cursed Body disabling a move |
| ability/cute-charm-infatuates | unported: ability: Cute Charm |
| ability/damp-blocks-explosions | unported: ability: Damp |
| ability/damp-stops-aftermath | unported: ability: Damp |
| ability/defiant-foe-lowers-stat | unported: ability: Defiant |
| ability/disguise-behind-substitute | unported: ability: Disguise |
| ability/disguise-infiltrator | unported: ability: Disguise |
| ability/disguise-stealth-rock | unported: move: Stealth Rock |
| ability/disguise-takes-first-hit | unported: ability: Disguise |
| ability/download-in-wonder-room | unported: move: Wonder Room |
| ability/download-raises-attack | unported: ability: Download |
| ability/download-raises-special-attack | unported: ability: Download |
| ability/dragonize-makes-normal-moves-dragon | unported: ability: Torrent |
| ability/dragonize-not-weather-ball | unported: ability: Torrent |
| ability/dragons-maw-boosts-dragon-moves | unported: ability: Dragon's Maw |
| ability/drizzle-starts-rain | match |
| ability/drought-starts-sun | match |
| ability/dry-skin-absorbs-water | unported: ability: Dry Skin |
| ability/dry-skin-in-sandstorm | unported: ability: Dry Skin |
| ability/dry-skin-in-sun-and-rain | unported: ability: Dry Skin |
| ability/dry-skin-weak-to-fire | unported: ability: Dry Skin |
| ability/earth-eater-heals | unported: ability: Earth Eater |
| ability/eelevate-avoids-ground-moves | unported: item: Eelektrossite |
| ability/eelevate-knockout-raises-best-stat | unported: item: Eelektrossite |
| ability/effect-spore-can-do-nothing | unported: ability: Effect Spore |
| ability/effect-spore-paralysis | unported: ability: Effect Spore |
| ability/effect-spore-poison | unported: ability: Effect Spore |
| ability/effect-spore-sleep | unported: ability: Effect Spore |
| ability/electric-surge-starts-terrain | match |
| ability/electromorphosis-charges-up | unported: ability: Electromorphosis |
| ability/emergency-exit-leaves-below-half | unported: ability: Emergency Exit |
| ability/emergency-exit-nobody-left | unported: ability: Emergency Exit |
| ability/fairy-aura-boosts-everyone | unported: ability: Flower Veil |
| ability/fairy-aura-does-not-stack | unported: ability: Flower Veil |
| ability/fairy-aura-not-announced-under-mold-breaker | unported: ability: Flower Veil |
| ability/filter-weakens-super-effective | unported: ability: Filter |
| ability/fire-mane-boosts-fire-moves | unported: item: Pyroarite |
| ability/flame-body-burns | unported: ability: Flame Body |
| ability/flame-body-does-not-always-burn | unported: ability: Flame Body |
| ability/flash-fire-boosts-physical | unported: ability: Flash Fire |
| ability/flash-fire-boosts-special | unported: ability: Flash Fire |
| ability/flower-veil-allows-rest | unported: ability: Flower Veil |
| ability/flower-veil-blocks-side-effect-silently | unported: ability: Flower Veil |
| ability/flower-veil-blocks-stat-drop | unported: ability: Flower Veil |
| ability/flower-veil-blocks-status | unported: ability: Flower Veil |
| ability/flower-veil-blocks-synchronize | unported: ability: Flower Veil |
| ability/fluffy-contact-and-fire | unported: ability: Fluffy |
| ability/forecast-follows-weather | unported: ability: Forecast |
| ability/forecast-only-castform | unported: ability: Forecast |
| ability/forewarn-moves-without-fixed-power | unported: ability: Forewarn |
| ability/forewarn-no-attacks | unported: ability: Forewarn |
| ability/forewarn-strongest-move | unported: ability: Forewarn |
| ability/forewarn-tie | unported: ability: Forewarn |
| ability/friend-guard-protects-ally | unported: ability: Friend Guard |
| ability/frisk-reveals-items | unported: ability: Frisk |
| ability/fur-coat-doubles-defense | unported: move: Facade |
| ability/gale-wings-first-at-full-hp | unported: ability: Gale Wings |
| ability/gluttony-sitrus-berry | unported: ability: Gluttony |
| ability/good-as-gold-blocks-status-moves | unported: ability: Good as Gold |
| ability/gooey-slows-attacker | unported: ability: Gooey |
| ability/grass-pelt-in-grassy-terrain | unported: ability: Grass Pelt |
| ability/grassy-surge-starts-terrain | match |
| ability/guard-dog-raises-attack-on-intimidate | match |
| ability/guard-dog-stops-roar | match |
| ability/guard-dog-taken-by-wandering-spirit-stops-dragon-tail | unported: ability: Wandering Spirit |
| ability/guts-boosts-when-burned | unported: move: Will-O-Wisp |
| ability/harvest-can-fail-without-sun | unported: ability: Harvest |
| ability/harvest-can-work-without-sun | unported: ability: Harvest |
| ability/harvest-regrows-berry-in-sun | unported: ability: Harvest |
| ability/healer-can-fail | unported: ability: Healer |
| ability/healer-cures-ally | unported: ability: Healer |
| ability/heatproof-halves-burn | unported: ability: Heatproof |
| ability/heatproof-halves-fire | unported: ability: Heatproof |
| ability/heavy-metal-doubles-weight | unported: ability: Heavy Metal |
| ability/hospitality-heals-partner | unported: ability: Hospitality |
| ability/huge-power-doubles-attack | match |
| ability/hunger-switch-changes-form | unported: ability: Hunger Switch |
| ability/hustle-stronger-but-less-accurate | unported: ability: Hustle |
| ability/hydration-cures-status-in-rain | unported: ability: Hydration |
| ability/hyper-cutter-blocks-side-effect-silently | match |
| ability/hyper-cutter-keeps-attack | match |
| ability/ice-body-does-not-stop-sandstorm | unported: ability: Ice Body |
| ability/ice-body-heals-in-snow | unported: ability: Ice Body |
| ability/illuminate-blocks-silently | unported: ability: Illuminate |
| ability/illuminate-ignores-evasion | unported: ability: Illuminate |
| ability/illuminate-stops-reflected-drop | unported: ability: Illuminate |
| ability/illusion-breaks-when-hit | unported: ability: Illusion |
| ability/illusion-skips-fainted | unported: ability: Illusion |
| ability/immunity-blocks-poison | unported: move: Toxic |
| ability/immunity-cures-poison | unported: ability: Mold Breaker |
| ability/imposter-becomes-foe | unported: ability: Imposter |
| ability/imposter-copies-disguise-that-does-nothing | unported: ability: Imposter |
| ability/imposter-copies-levitate | unported: ability: Imposter |
| ability/infiltrator-does-not-pass-protect | unported: ability: Infiltrator |
| ability/infiltrator-ignores-reflect | unported: ability: Infiltrator |
| ability/infiltrator-passes-substitute | unported: ability: Infiltrator |
| ability/innards-out-hurts-attacker | unported: item: Victreebelite |
| ability/innards-out-misses-future-sight-user-that-left | unported: item: Choice Specs |
| ability/innards-out-two-hits | unported: item: Victreebelite |
| ability/inner-focus-blocks-intimidate | match |
| ability/inner-focus-stops-flinching | unported: move: Fake Out |
| ability/insomnia-blocks-sleep | unported: ability: Insomnia |
| ability/insomnia-wakes-up | unported: ability: Insomnia |
| ability/intimidate-given-by-skill-swap | unported: move: Skill Swap |
| ability/intimidate-substitute | unported: move: Substitute |
| ability/iron-fist-boosts-punches | unported: ability: Iron Fist |
| ability/justified-dark-hit | unported: ability: Justified |
| ability/keen-eye-blocks-silently | unported: ability: Keen Eye |
| ability/keen-eye-ignores-evasion | unported: ability: Keen Eye |
| ability/keen-eye-stops-reflected-drop | unported: ability: Keen Eye |
| ability/klutz-does-not-stop-mega-evolution | unported: ability: Klutz |
| ability/klutz-given-by-entrainment | unported: ability: Klutz |
| ability/klutz-ignores-choice-scarf | unported: ability: Klutz |
| ability/klutz-ignores-life-orb | unported: ability: Klutz |
| ability/klutz-item-does-nothing | unported: ability: Klutz |
| ability/leaf-guard-blocks-side-effect-silently | unported: ability: Leaf Guard |
| ability/leaf-guard-blocks-status-in-sun | unported: ability: Leaf Guard |
| ability/levitate-copied-by-role-play | unported: move: Role Play |
| ability/levitate-not-kept-awake-by-electric-terrain | unported: move: Spore |
| ability/levitate-taken-by-skill-swap | unported: move: Skill Swap |
| ability/libero-changes-type-once | unported: ability: Libero |
| ability/libero-waits-for-called-move | unported: ability: Libero |
| ability/light-metal-halves-weight | unported: move: Low Kick |
| ability/lightning-rod-draws-ally-move | unported: ability: Lightning Rod |
| ability/lightning-rod-draws-electric-move | unported: ability: Lightning Rod |
| ability/lightning-rod-draws-electrified-dragon-darts | unported: item: Iron Ball |
| ability/lightning-rod-draws-electrified-outrage | unported: item: Iron Ball |
| ability/lightning-rod-immune-at-highest-boost | unported: ability: Lightning Rod |
| ability/limber-blocks-paralysis | unported: ability: Limber |
| ability/limber-cures-paralysis | unported: ability: Limber |
| ability/liquid-ooze-hurts-drainers | unported: ability: Liquid Ooze |
| ability/liquid-ooze-hurts-strength-sap | unported: ability: Liquid Ooze |
| ability/liquid-voice-makes-sound-moves-water | unported: ability: Liquid Voice |
| ability/long-reach-avoids-contact | unported: ability: Long Reach |
| ability/magic-bounce-does-not-bounce-twice | unported: ability: Magic Bounce |
| ability/magic-bounce-not-while-underground | unported: ability: Magic Bounce |
| ability/magic-bounce-returns-side-move | unported: ability: Magic Bounce |
| ability/magic-bounce-returns-status-move | unported: ability: Magic Bounce |
| ability/magic-guard-does-not-stop-belly-drum | unported: ability: Magic Guard |
| ability/magic-guard-only-moves-hurt | unported: ability: Magic Guard |
| ability/magic-guard-stops-life-orb-recoil | unported: ability: Magic Guard |
| ability/magic-guard-stops-poison-damage | unported: ability: Magic Guard |
| ability/magic-guard-stops-rocky-helmet | unported: ability: Magic Guard |
| ability/magic-guard-stops-sandstorm-damage | unported: ability: Magic Guard |
| ability/magic-guard-stops-stealth-rock | unported: move: Stealth Rock |
| ability/magician-faints-from-recoil | unported: ability: Magician |
| ability/magician-takes-item | unported: ability: Magician |
| ability/magician-takes-life-orb | unported: ability: Magician |
| ability/magma-armor-blocks-freeze | unported: ability: Magma Armor |
| ability/magma-armor-cures-freeze | unported: ability: Magma Armor |
| ability/marvel-scale-raises-defense-when-paralysed | match |
| ability/marvel-scale-when-statused | unported: move: Facade |
| ability/mega-launcher-boosts-pulses | unported: ability: Mega Launcher |
| ability/mega-sol-hides-sun-from-leaf-guard | unported: item: Meganiumite |
| ability/mega-sol-treats-weather-as-sun | unported: item: Meganiumite |
| ability/merciless-crits-poisoned | unported: ability: Merciless |
| ability/mimicry-copied-by-ditto | unported: ability: Mimicry |
| ability/mimicry-follows-terrain | unported: ability: Mimicry |
| ability/minus-boosts-beside-plus | unported: ability: Minus |
| ability/mirror-armor-attacker-fainted | unported: ability: Gooey |
| ability/mirror-armor-does-not-return-twice | match |
| ability/mirror-armor-returns-stat-drop | unported: move: Swagger |
| ability/mirror-armor-stops-at-lowest-stat | unported: move: Topsy-Turvy |
| ability/mold-breaker-does-not-stop-focus-sash | unported: ability: Mold Breaker |
| ability/mold-breaker-does-not-stop-rough-skin | unported: ability: Mold Breaker |
| ability/mold-breaker-hits-levitate | unported: ability: Mold Breaker |
| ability/mold-breaker-ignores-disguise | unported: ability: Mold Breaker |
| ability/mold-breaker-ignores-multiscale | unported: ability: Mold Breaker |
| ability/mold-breaker-ignores-sturdy | unported: ability: Mold Breaker |
| ability/moody-can-lower-attack | unported: ability: Moody |
| ability/moody-raises-and-lowers-stats | unported: ability: Moody |
| ability/moody-with-every-stat-highest | unported: ability: Moody |
| ability/moody-with-every-stat-lowest | unported: ability: Moody |
| ability/motor-drive-immune-at-highest-boost | unported: ability: Motor Drive |
| ability/motor-drive-raises-speed | unported: ability: Motor Drive |
| ability/moxie-knockout-raises-attack | unported: ability: Moxie |
| ability/multiscale-at-full-hp | unported: ability: Multiscale |
| ability/mummy-ability-cannot-be-replaced | unported: ability: Mummy |
| ability/mummy-after-rocky-helmet-knocks-out-attacker | unported: ability: Static |
| ability/mummy-spreads | unported: ability: Mummy |
| ability/natural-cure-switch-out | unported: ability: Natural Cure |
| ability/natural-cure-wakes-on-switch-out | unported: ability: Natural Cure |
| ability/no-guard-hits-underground-foe | unported: move: Dig |
| ability/no-guard-holder-hit-in-the-air | unported: move: Fly |
| ability/oblivious-blocks-attract-taunt | unported: ability: Oblivious |
| ability/oblivious-cures-attract-taunt | unported: ability: Oblivious |
| ability/oblivious-ignores-cute-charm | unported: ability: Oblivious |
| ability/opportunist-against-opportunist | unported: ability: Opportunist |
| ability/opportunist-copies-end-of-turn-boost | unported: ability: Opportunist |
| ability/opportunist-copies-mega-boost | unported: ability: Opportunist |
| ability/opportunist-copies-move-boost | unported: ability: Opportunist |
| ability/opportunist-copies-switch-in-boost | unported: ability: Opportunist |
| ability/overcoat-blocks-powder | unported: ability: Overcoat |
| ability/overcoat-on-grass-type | unported: ability: Overcoat |
| ability/overgrow-boosts-physical | unported: move: Super Fang |
| ability/overgrow-boosts-special | unported: move: Super Fang |
| ability/own-tempo-blocks-confusion | unported: ability: Own Tempo |
| ability/own-tempo-cures-confusion | unported: ability: Own Tempo |
| ability/parental-bond-hits-twice | unported: item: Kangaskhanite |
| ability/pickpocket-steals-item | unported: ability: Pickpocket |
| ability/pickpocket-takes-life-orb | unported: ability: Pickpocket |
| ability/pickup-needs-empty-hands | unported: ability: Pickup |
| ability/pickup-takes-used-berry | unported: ability: Pickup |
| ability/piercing-drill-through-protect | unported: ability: Sand Rush |
| ability/pixilate-makes-normal-moves-fairy | unported: ability: Natural Cure |
| ability/plus-boosts-beside-minus | unported: ability: Plus |
| ability/poison-heal-restores-hp | unported: ability: Poison Heal |
| ability/poison-point-poisons | unported: ability: Poison Point |
| ability/poison-touch-does-not-always-poison | unported: ability: Poison Touch |
| ability/poison-touch-poisons | unported: ability: Poison Touch |
| ability/prankster-status-moves-first | unported: move: Confuse Ray |
| ability/pressure-uses-more-pp | unported: move: Throat Chop |
| ability/protean-changes-type-once | unported: ability: Protean |
| ability/protean-waits-for-called-move | unported: ability: Protean |
| ability/psychic-surge-starts-terrain | match |
| ability/punk-rock-boosts-sound | unported: ability: Punk Rock |
| ability/punk-rock-weakens-sound | unported: ability: Punk Rock |
| ability/pure-power-doubles-attack | unported: ability: Pure Power |
| ability/purifying-salt-blocks-nuzzle-silently | unported: ability: Purifying Salt |
| ability/purifying-salt-blocks-status | unported: ability: Purifying Salt |
| ability/purifying-salt-halves-ghost | unported: ability: Purifying Salt |
| ability/queenly-majesty-allows-side-moves-and-self-moves | unported: ability: Queenly Majesty |
| ability/queenly-majesty-blocks-prankster-perish-song | unported: ability: Queenly Majesty |
| ability/queenly-majesty-blocks-priority | unported: ability: Queenly Majesty |
| ability/quick-draw-does-not-always-activate | unported: ability: Quick Draw |
| ability/quick-draw-moves-first | unported: ability: Quick Draw |
| ability/quick-feet-when-poisoned | unported: ability: Quick Feet |
| ability/rain-dish-heals-in-rain | unported: ability: Rain Dish |
| ability/rattled-raises-speed | unported: ability: Rattled |
| ability/receiver-cannot-take-some-abilities | unported: ability: Receiver |
| ability/receiver-copies-psychic-surge-at-end-of-turn | unported: ability: Receiver |
| ability/receiver-takes-ally-ability | unported: ability: Receiver |
| ability/receiver-takes-terrain-ability-after-last-foe-faints | unported: move: Protect |
| ability/reckless-boosts-recoil-moves | unported: ability: Reckless |
| ability/refrigerate-makes-normal-moves-ice | unported: ability: Refrigerate |
| ability/regenerator-at-full-hp | unported: ability: Regenerator |
| ability/regenerator-switch-out | unported: ability: Regenerator |
| ability/ripen-doubles-resist-berry | unported: ability: Ripen |
| ability/ripen-doubles-sitrus-berry | unported: ability: Ripen |
| ability/ripen-mentions-leftovers | unported: ability: Ripen |
| ability/rivalry-depends-on-gender | unported: ability: Rivalry |
| ability/rock-head-no-recoil | match |
| ability/run-away-escapes-mean-look | unported: ability: Run Away |
| ability/run-away-escapes-shadow-tag | unported: ability: Run Away |
| ability/sand-force-in-sandstorm | unported: move: Sandstorm |
| ability/sand-force-not-hurt-by-sand | unported: move: Sandstorm |
| ability/sand-rush-doubles-speed | unported: ability: Sand Rush |
| ability/sand-spit-starts-sandstorm | unported: ability: Sand Spit |
| ability/sand-stream-starts-sandstorm | match |
| ability/sand-veil-lowers-accuracy | unported: move: Sandstorm |
| ability/sap-sipper-ignores-other-side-moves | unported: ability: Sap Sipper |
| ability/sap-sipper-raises-attack | unported: ability: Sap Sipper |
| ability/scrappy-blocks-intimidate | match |
| ability/scrappy-hits-ghosts | unported: move: Facade |
| ability/screen-cleaner-removes-screens | unported: move: Light Screen |
| ability/seed-sower-starts-terrain | unported: ability: Seed Sower |
| ability/shadow-tag-does-not-trap-shadow-tag | unported: item: Gengarite |
| ability/shadow-tag-gone-after-skill-swap | unported: item: Gengarite |
| ability/shadow-tag-on-pokemon-already-trapped | unported: item: Gengarite |
| ability/shadow-tag-traps-foes | unported: item: Gengarite |
| ability/sharpness-boosts-slicing | unported: ability: Sharpness |
| ability/shed-skin-cures-status | unported: ability: Shed Skin |
| ability/sheer-force-does-not-stop-rough-skin | match |
| ability/sheer-force-keeps-life-orb-recoil-on-plain-moves | match |
| ability/sheer-force-stops-life-orb-recoil | match |
| ability/sheer-force-trades-effect-for-power | unported: move: Brick Break |
| ability/shell-armor-blocks-critical-hits | unported: ability: Shell Armor |
| ability/shield-dust-blocks-added-effects | match |
| ability/simple-doubles-stat-changes | unported: move: Simple Beam |
| ability/simple-given-by-simple-beam | unported: move: Simple Beam |
| ability/skill-link-always-five-hits | unported: ability: Skill Link |
| ability/skill-link-one-accuracy-check | unported: ability: Steadfast |
| ability/slow-start-again-after-switching | unported: ability: Slow Start |
| ability/slow-start-ends-with-gastro-acid | unported: ability: Slow Start |
| ability/slow-start-wears-off | unported: ability: Slow Start |
| ability/slush-rush-doubles-speed | unported: ability: Slush Rush |
| ability/sniper-strengthens-crits | unported: ability: Sniper |
| ability/snow-cloak-lowers-accuracy | unported: ability: Snow Cloak |
| ability/snow-cloak-not-from-sand | unported: ability: Snow Cloak |
| ability/snow-warning-starts-snow | match |
| ability/solar-power-in-sandstorm | unported: move: Sandstorm |
| ability/solar-power-in-sun | unported: move: Sunny Day |
| ability/solid-rock-weakens-super-effective | unported: ability: Solid Rock |
| ability/soundproof-blocks-heal-bell | unported: ability: Soundproof |
| ability/soundproof-blocks-sound-moves | unported: ability: Soundproof |
| ability/special-order-raises-special-attack | unported: ability: Storm Drain |
| ability/speed-boost-raises-speed | match |
| ability/spicy-spray-burns-attacker | unported: item: Scovillainite |
| ability/spicy-spray-misses-future-sight-user-that-left | unported: item: Scovillainite |
| ability/stakeout-doubles-physical | unported: ability: Stakeout |
| ability/stakeout-doubles-special | unported: ability: Stakeout |
| ability/stall-moves-last | match |
| ability/stalwart-hits-through-substitute | unported: ability: Stalwart |
| ability/stalwart-ignores-follow-me | unported: ability: Stalwart |
| ability/stamina-raises-defense | unported: ability: Stamina |
| ability/stance-change-by-move | unported: ability: Stance Change |
| ability/stance-change-not-for-ditto | unported: ability: Stance Change |
| ability/static-paralyses | unported: ability: Static |
| ability/steadfast-raises-speed-on-flinch | unported: ability: Steadfast |
| ability/steely-spirit-boosts-both | unported: ability: Steely Spirit |
| ability/stench-adds-nothing-to-dark-pulse | unported: ability: Stench |
| ability/stench-can-flinch | unported: ability: Stench |
| ability/sticky-hold-blocks-knock-off | unported: ability: Sticky Hold |
| ability/sticky-hold-lost-when-fainting | unported: ability: Sticky Hold |
| ability/storm-drain-draws-random-target-move | unported: ability: Storm Drain |
| ability/storm-drain-draws-water-move | unported: ability: Storm Drain |
| ability/storm-drain-immune-at-highest-boost | unported: ability: Storm Drain |
| ability/strong-jaw-boosts-bites | unported: ability: Strong Jaw |
| ability/sturdy-survives | match |
| ability/suction-cups-stops-dragging | match |
| ability/super-luck-raises-critical-chance | unported: ability: Super Luck |
| ability/supersweet-syrup-once | unported: ability: Supersweet Syrup |
| ability/supersweet-syrup-substitute | unported: move: Substitute |
| ability/supreme-overlord-after-a-loss | unported: ability: Supreme Overlord |
| ability/supreme-overlord-ends-with-gastro-acid | unported: ability: Supreme Overlord |
| ability/surge-surfer-doubles-speed | unported: ability: Surge Surfer |
| ability/swarm-boosts-physical | unported: ability: Swarm |
| ability/swarm-boosts-special | unported: ability: Swarm |
| ability/sweet-veil-blocks-rest | unported: ability: Sweet Veil |
| ability/sweet-veil-blocks-sleep | unported: ability: Sweet Veil |
| ability/swift-swim-doubles-speed | unported: move: Rain Dance |
| ability/symbiosis-cannot-give-mega-stone | unported: ability: Symbiosis |
| ability/symbiosis-not-to-leaving-ally | unported: ability: Symbiosis |
| ability/symbiosis-passes-choice-scarf | unported: ability: Symbiosis |
| ability/symbiosis-passes-item | unported: ability: Symbiosis |
| ability/symbiosis-without-item | unported: ability: Symbiosis |
| ability/synchronize-does-not-pass-sleep | unported: ability: Synchronize |
| ability/synchronize-ignores-toxic-spikes | unported: move: Toxic Spikes |
| ability/synchronize-passes-burn-back | unported: ability: Synchronize |
| ability/tangled-feet-while-confused | unported: ability: Tangled Feet |
| ability/technician-boosts-weak-moves | unported: move: Knock Off |
| ability/telepathy-avoids-ally-attack | unported: ability: Telepathy |
| ability/thermal-exchange-cures-burn | unported: ability: Thermal Exchange |
| ability/thermal-exchange-fire-hit | unported: ability: Thermal Exchange |
| ability/thick-fat-halves-fire-and-ice | match |
| ability/torrent-boosts-physical | unported: ability: Torrent |
| ability/torrent-boosts-special | unported: ability: Torrent |
| ability/tough-claws-boosts-contact | unported: ability: Tough Claws |
| ability/toxic-boost-when-poisoned | unported: ability: Toxic Boost |
| ability/toxic-debris-hit-by-partner | unported: ability: Toxic Debris |
| ability/toxic-debris-two-layers | unported: ability: Toxic Debris |
| ability/trace-copies-a-replacement | match |
| ability/trace-copies-drizzle | match |
| ability/trace-copies-foe | unported: ability: Zero to Hero |
| ability/trace-waits-for-ability | unported: ability: Zero to Hero |
| ability/transistor-boosts-electric-moves | unported: ability: Transistor |
| ability/unaware-ignores-stat-changes | unported: ability: Unaware |
| ability/unburden-after-eating-berry | unported: ability: Unburden |
| ability/unburden-after-knock-off | unported: ability: Unburden |
| ability/unburden-ends-with-ability | unported: ability: Unburden |
| ability/unnerve-does-not-stop-leftovers | unported: item: Leftovers |
| ability/unnerve-stops-berries | unported: item: Lum Berry |
| ability/unseen-fist-through-protect | unported: ability: Iron Fist |
| ability/vital-spirit-blocks-sleep | unported: ability: Vital Spirit |
| ability/vital-spirit-wakes-up | unported: ability: Vital Spirit |
| ability/volt-absorb-heals | unported: ability: Volt Absorb |
| ability/wandering-spirit-swaps | unported: ability: Wandering Spirit |
| ability/water-absorb-heals | unported: ability: Water Absorb |
| ability/water-bubble-cures-burn-when-gained | unported: ability: Water Bubble |
| ability/water-bubble-doubles-water-moves | unported: ability: Water Bubble |
| ability/water-bubble-halves-fire | unported: ability: Water Bubble |
| ability/water-bubble-prevents-burns | unported: ability: Water Bubble |
| ability/water-compaction-water-hit | unported: ability: Flash Fire |
| ability/water-veil-blocks-burn | unported: ability: Water Veil |
| ability/water-veil-cures-burn | unported: ability: Water Veil |
| ability/weak-armor-physical-hit | unported: ability: Weak Armor |
| ability/white-smoke-blocks-side-effects-silently | unported: ability: White Smoke |
| ability/white-smoke-blocks-stat-drop | unported: ability: White Smoke |
| ability/zero-to-hero-comes-back-changed | unported: ability: Zero to Hero |
| attack/accuracy-miss | match |
| attack/accuracy-raised-by-stages | unported: a side effect's confusion |
| attack/ancient-power-raises-every-stat-only-sometimes | match |
| attack/base-power-halved-to-zero-deals-no-damage | unported: move: Endure |
| attack/blaze-and-thick-fat | match |
| attack/bright-powder-and-gravity | unported: move: Gravity |
| attack/bright-powder-and-wide-lens | unported: move: Thunder |
| attack/burn-halves-attack | unported: status: brn |
| attack/charcoal-and-helping-hand | match |
| attack/charge-and-electric-terrain | unported: move: Charge |
| attack/charge-beam-raises-special-attack-only-sometimes | match |
| attack/comeuppance-fails-without-damage-taken | unported: move: Comeuppance |
| attack/compound-eyes-and-bright-powder | unported: ability: Compound Eyes |
| attack/compound-eyes-and-gravity | unported: ability: Compound Eyes |
| attack/compound-eyes-and-sand-veil | unported: ability: Compound Eyes |
| attack/crit-ignores-attackers-lowered-attack | match |
| attack/crit-ignores-defense-boost | match |
| attack/damage-rounded-to-zero-deals-one | unported: move: Feint |
| attack/damage-with-stat-stages | match |
| attack/damp-and-metronome | unported: item: Metronome |
| attack/draco-meteor-at-the-lowest-stage | unported: move: Rest |
| attack/dragon-darts-hits-each-foe-once | unported: move: Dragon Darts |
| attack/drain-heals-user | match |
| attack/effects-use-old-speed | unported: ability: Snow Cloak |
| attack/electric-terrain-and-safeguard | unported: move: Safeguard |
| attack/electric-terrain-and-safeguard-against-yawn | unported: move: Safeguard |
| attack/flinch-slower-target | match |
| attack/flower-veil-and-keen-eye | unported: ability: Keen Eye |
| attack/focus-sash | unported: ability: Flame Body |
| attack/focus-sash-and-endure | unported: move: Endure |
| attack/foul-play-uses-the-targets-attack | match |
| attack/friend-guard-and-light-screen | unported: ability: Friend Guard |
| attack/friend-guard-and-solid-rock | unported: ability: Solid Rock |
| attack/fur-coat-in-snow | match |
| attack/giga-drain-at-full-hp | match |
| attack/helping-hand | match |
| attack/hits-five-times | match |
| attack/huge-power-and-choice-band | unported: item: Choice Band |
| attack/icy-wind-knocks-out-its-target | match |
| attack/insomnia-and-safeguard | unported: ability: Insomnia |
| attack/kings-rock-in-wonder-room | unported: move: Wonder Room |
| attack/last-pokemon-knocked-out-ends-the-battle | match |
| attack/last-pokemon-of-both-sides-knocked-out-by-explosion | unported: move: Explosion |
| attack/life-orb | match |
| attack/life-orb-and-passho-berry | match |
| attack/lowers-own-stats | unported: ability: Flash Fire |
| attack/meteor-mash-raises-attack-only-sometimes | match |
| attack/move-aimed-at-a-fainted-partner-does-not-retarget | unported: move: Pollen Puff |
| attack/move-retargets-when-its-target-faints | match |
| attack/muddy-water-lowers-accuracy-only-sometimes | match |
| attack/multi-hit-move-knocks-out-with-its-first-hit | match |
| attack/multi-hit-move-stops-when-symbiosis-gives-air-balloon | unported: ability: Symbiosis |
| attack/neutral-hit | match |
| attack/normal-gem-and-helping-hand | match |
| attack/normal-gem-and-substitute | unported: move: Substitute |
| attack/parental-bond-and-shield-dust | unported: ability: Parental Bond |
| attack/parental-bond-with-a-multi-hit-move | unported: item: Kangaskhanite |
| attack/payapa-berry-and-light-screen | unported: move: Light Screen |
| attack/phantom-force-breaks-protect | unported: move: Phantom Force |
| attack/poison-fang-badly-poisons-only-sometimes | unported: status: tox |
| attack/priority-beats-speed | unported: ability: Flash Fire |
| attack/protect-on-psychic-terrain | unported: move: Protect |
| attack/recoil-hurts-user | unported: ability: Flame Body |
| attack/resist-berry | match |
| attack/resisted-hit | match |
| attack/ripen-and-unnerve | unported: ability: Ripen |
| attack/rough-skin-on-contact | match |
| attack/sand-force-and-magnet-rise | unported: move: Magnet Rise |
| attack/sandstorm-and-assault-vest | match |
| attack/scale-shot-raises-speed-after-its-hits | match |
| attack/scope-lens-and-dragon-cheer | unported: move: Dragon Cheer |
| attack/secondary-lowers-stat | match |
| attack/sheer-cold-does-not-affect-ice-types | unported: ability: Snow Cloak |
| attack/sheer-cold-less-accurate-for-other-types | match |
| attack/sheer-force-and-kings-rock | match |
| attack/sitrus-berry-between-hits | match |
| attack/solar-power-and-choice-specs | unported: item: Choice Specs |
| attack/solar-power-and-thick-fat | match |
| attack/special-attack | match |
| attack/spread-hits-both-foes | match |
| attack/spread-hits-only-the-partner-after-both-foes-faint | match |
| attack/spread-hits-partner | match |
| attack/spread-one-misses | match |
| attack/stab-and-super-effective | unported: ability: Flame Body |
| attack/steel-beam-costs-half-its-users-hp | unported: move: Steel Beam |
| attack/steel-wing-raises-defense-only-sometimes | match |
| attack/storm-drain-and-counter | unported: ability: Storm Drain |
| attack/sturdy-and-endure | unported: move: Endure |
| attack/sturdy-and-focus-sash | match |
| attack/sturdy-and-rock-head | match |
| attack/sweet-veil-and-electric-terrain | unported: ability: Sweet Veil |
| attack/targets-partner | match |
| attack/technician-and-fairy-aura | match |
| attack/technician-and-grassy-terrain | unported: Grassy Terrain's healing |
| attack/technician-and-normal-gem | match |
| attack/technician-and-silk-scarf | unported: item: Silk Scarf |
| attack/throat-chop-and-gravity | unported: move: Throat Chop |
| attack/thunder-wave-does-not-affect-electric-or-ground-types | match |
| attack/thunder-wave-on-a-paralysed-pokemon | match |
| attack/tri-attack-usually-does-nothing-more | unported: move: Tri Attack |
| attack/triple-axel-accuracy-with-lowered-accuracy | unported: move: Triple Axel |
| attack/triple-axel-accuracy-with-lowered-evasion | unported: ability: Flower Veil |
| attack/triple-axel-accuracy-with-stages | unported: move: Triple Axel |
| attack/triple-axel-stops-on-miss | unported: move: Triple Axel |
| attack/volt-absorb-and-lightning-rod | unported: ability: Volt Absorb |
| attack/will-o-wisp-on-a-fire-type | unported: move: Will-O-Wisp |
| choice/both-mega-evolving-is-refused | match |
| choice/choices-after-the-battle-is-over-are-refused | match |
| choice/choices-for-a-fainted-pokemons-place-are-refused | match |
| choice/choices-that-can-never-work-are-refused | match |
| choice/default-replaces-fainted-pokemon-in-order | match |
| choice/default-skips-move-blocked-by-imprison-in-singles | match |
| choice/default-skips-moves-the-request-shows-disabled | match |
| choice/disabled-move-is-refused-as-unavailable-then-invalid | match |
| choice/move-blocked-by-imprison-is-refused | match |
| choice/move-blocked-by-imprison-is-refused-in-singles | match |
| choice/move-choices-that-are-refused | match |
| choice/move-named-while-recharging-needs-a-target | match |
| choice/move-targets-in-singles | match |
| choice/revival-blessing-choices | match |
| choice/switch-choices-that-are-refused | match |
| choice/switch-while-trapped-is-refused | match |
| choice/team-choices-that-are-refused | match |
| choice/testfight-while-a-move-may-be-locked-is-refused-with-a-new-request | unported: a choice refused with a new request |
| condition/bad-poison-grows-until-switching | unported: move: Toxic |
| condition/burn-from-flame-body | unported: ability: Flame Body |
| condition/choice-lock-after-magic-room | unported: move: Magic Room |
| condition/choice-lock-ends-before-moving | unported: item: Choice Band |
| condition/choice-lock-ends-when-item-is-lost | unported: move: Knock Off |
| condition/choice-lock-not-from-magic-bounce | unported: ability: Magic Bounce |
| condition/commanded-boosts-dondozo | unported: ability: Commander |
| condition/commanding-cannot-be-dragged-out | unported: ability: Commander |
| condition/commanding-dodges-future-sight | unported: ability: Commander |
| condition/commanding-loses-turn | unported: ability: Commander |
| condition/confusion-from-axe-kick | unported: move: Axe Kick |
| condition/confusion-hurts-and-wears-off | unported: move: Confuse Ray |
| condition/freeze-not-thawed-by-spent-burn-up | unported: move: Burn Up |
| condition/freeze-stops-moves-then-thaws | unported: status: frz |
| condition/freeze-thawed-by-being-scalded | unported: move: Scald |
| condition/freeze-thawed-by-fire-attack | unported: status: frz |
| condition/freeze-thawed-by-using-scald | unported: status: frz |
| condition/future-move-at-fainted-target | unported: move: Future Sight |
| condition/future-move-at-its-user | unported: move: Future Sight |
| condition/future-move-lands-two-turns-later | unported: move: Future Sight |
| condition/future-move-on-turn-255 | unported: move: Future Sight |
| condition/future-move-with-infiltrator | unported: ability: Infiltrator |
| condition/future-move-with-life-orb | unported: move: Future Sight |
| condition/locked-move-ends-in-confusion | unported: move: Outrage |
| condition/locked-move-ends-with-sleep | unported: move: Outrage |
| condition/locked-move-stopped-early | unported: move: Outrage |
| condition/must-recharge-after-hyper-beam | match |
| condition/paralysis-from-static | unported: ability: Static |
| condition/paralysis-slows-and-stops | match |
| condition/partially-trapped-by-fainted-user | unported: ability: Soundproof |
| condition/partially-trapped-by-whirlpool | unported: move: Whirlpool |
| condition/partially-trapped-with-binding-band | unported: item: Binding Band |
| condition/poison-from-poison-point | unported: ability: Poison Point |
| condition/poison-hurts-every-turn | unported: move: Poison Powder |
| condition/rain-changes-water-and-fire | unported: move: Rain Dance |
| condition/rain-ends-after-five-turns | unported: move: Rain Dance |
| condition/rain-from-drizzle | match |
| condition/rain-lasts-eight-turns-with-damp-rock | unported: move: Rain Dance |
| condition/sandstorm-ends-after-five-turns | unported: move: Sandstorm |
| condition/sandstorm-from-sand-stream | match |
| condition/sandstorm-hurts-and-protects-rock-types | unported: move: Sandstorm |
| condition/sandstorm-lasts-eight-turns-with-smooth-rock | unported: move: Sandstorm |
| condition/sleep-allows-sleep-talk | unported: move: Sleep Powder |
| condition/sleep-from-effect-spore | unported: ability: Effect Spore |
| condition/sleep-from-yawn-with-early-bird | unported: move: Yawn |
| condition/sleep-lasts-and-ends | unported: move: Sleep Powder |
| condition/sleep-stops-multi-hit-move | unported: ability: Effect Spore |
| condition/snow-ends-after-five-turns | unported: move: Snowscape |
| condition/snow-from-snow-warning | match |
| condition/snow-lasts-eight-turns-with-icy-rock | unported: move: Snowscape |
| condition/snow-protects-ice-types | unported: move: Snowscape |
| condition/stall-protect-in-a-row | unported: move: Protect |
| condition/sun-changes-fire-and-water | unported: move: Sunny Day |
| condition/sun-ends-after-five-turns | unported: move: Sunny Day |
| condition/sun-from-drought | match |
| condition/sun-lasts-eight-turns-with-heat-rock | unported: move: Sunny Day |
| condition/sun-prevents-freezing | match |
| condition/trapped-until-trapper-leaves | unported: move: Block |
| condition/two-turn-move-copied-with-copycat | unported: move: Solar Beam |
| condition/two-turn-move-interrupted | unported: move: Solar Beam |
| condition/two-turn-move-picks-the-left-slot-with-no-foe-standing | unported: move: Solar Beam |
| condition/two-turn-move-solar-beam | unported: move: Solar Beam |
| condition/two-turn-move-with-no-foe-standing | unported: move: Solar Beam |
| item/adrenaline-orb-kept-at-top-speed | unported: item: Adrenaline Orb |
| item/adrenaline-orb-on-intimidate | unported: item: Adrenaline Orb |
| item/air-balloon-pops-behind-substitute | unported: item: Air Balloon |
| item/air-balloon-pops-when-hit | unported: item: Air Balloon |
| item/aspear-berry-cures-freeze | unported: item: Aspear Berry |
| item/assault-vest-leaves-only-struggle | unported: Struggle |
| item/assault-vest-weakens-special | match |
| item/babiri-berry-behind-substitute | unported: ability: Infiltrator |
| item/babiri-berry-halves-steel | match |
| item/big-root-with-giga-drain | unported: item: Big Root |
| item/big-root-with-leech-seed | unported: item: Big Root |
| item/black-belt-boosts-fighting | unported: item: Black Belt |
| item/black-glasses-boosts-dark | unported: item: Black Glasses |
| item/bright-powder-makes-moves-miss | match |
| item/charcoal-boosts-fire | match |
| item/charti-berry-behind-substitute | unported: ability: Infiltrator |
| item/charti-berry-halves-rock | match |
| item/cheri-berry-cures-paralysis | unported: item: Cheri Berry |
| item/chesto-berry-cures-sleep | unported: item: Chesto Berry |
| item/chilan-berry-behind-substitute | unported: ability: Infiltrator |
| item/chilan-berry-halves-hyper-voice-through-substitute | unported: move: Substitute |
| item/chilan-berry-halves-normal | match |
| item/choice-band-boosts-and-locks | unported: item: Choice Band |
| item/choice-band-from-trick-unlocks | unported: item: Choice Band |
| item/choice-scarf-boosts-and-locks | match |
| item/choice-scarf-from-trick-unlocks | unported: item: Choice Band |
| item/choice-specs-boosts-and-locks | unported: item: Choice Specs |
| item/choice-specs-from-trick-unlocks | unported: item: Choice Specs |
| item/chople-berry-behind-substitute | unported: ability: Infiltrator |
| item/chople-berry-halves-fighting | match |
| item/coba-berry-behind-substitute | unported: ability: Infiltrator |
| item/coba-berry-halves-flying | match |
| item/colbur-berry-behind-substitute | unported: ability: Infiltrator |
| item/colbur-berry-halves-dark | match |
| item/dragon-fang-boosts-dragon | unported: item: Dragon Fang |
| item/eject-button-kept-by-commanded-dondozo | unported: ability: Unaware |
| item/eject-button-kept-when-attacker-leaves | unported: ability: Emergency Exit |
| item/eject-button-kept-with-nobody-to-switch-to | unported: item: Eject Button |
| item/eject-button-switches-holder-out | unported: item: Eject Button |
| item/electric-seed-on-entering-terrain | unported: move: Electric Terrain |
| item/electric-seed-when-terrain-starts | unported: item: Electric Seed |
| item/expert-belt-boosts-super-effective | unported: item: Expert Belt |
| item/fairy-feather-boosts-fairy | unported: item: Fairy Feather |
| item/flame-orb-burns-holder | unported: item: Flame Orb |
| item/floettite-stays-after-mega | unported: item: Floettite |
| item/focus-band-survives-knockout | unported: item: Focus Band |
| item/grassy-seed-on-entering-terrain | unported: move: Grassy Terrain |
| item/grassy-seed-when-terrain-starts | unported: item: Grassy Seed |
| item/haban-berry-behind-substitute | unported: ability: Infiltrator |
| item/haban-berry-halves-dragon | match |
| item/hard-stone-boosts-rock | unported: item: Hard Stone |
| item/iron-ball-grounds-and-slows | unported: item: Iron Ball |
| item/iron-ball-in-gravity | unported: item: Iron Ball |
| item/kasib-berry-behind-substitute | unported: ability: Infiltrator |
| item/kasib-berry-halves-ghost | match |
| item/kebia-berry-behind-substitute | unported: ability: Infiltrator |
| item/kebia-berry-halves-poison | match |
| item/kings-rock-adds-flinch | match |
| item/kings-rock-with-iron-head | match |
| item/leek-makes-critical-hits | unported: item: Leek |
| item/leftovers-heals-the-thief | unported: item: Leftovers |
| item/leftovers-lost-to-knock-off | unported: item: Leftovers |
| item/leppa-berry-after-knockout | unported: item: Leppa Berry |
| item/leppa-berry-flung-with-pp-full | unported: item: Leppa Berry |
| item/leppa-berry-restores-pp | unported: item: Leppa Berry |
| item/leppa-berry-stolen-with-bug-bite | unported: ability: Ripen |
| item/light-ball-doubles-pikachu-attacks | unported: item: Light Ball |
| item/light-ball-only-for-pikachu | unported: item: Light Ball |
| item/lum-berry-cures-burn | unported: item: Lum Berry |
| item/lum-berry-cures-confusion | unported: item: Lum Berry |
| item/magnet-boosts-electric | unported: item: Magnet |
| item/mental-herb-cures-attract | unported: item: Mental Herb |
| item/mental-herb-cures-taunt | unported: item: Mental Herb |
| item/mental-herb-flung-at-infatuated-ally | unported: item: Mental Herb |
| item/mental-herb-gone-when-fling-is-disabled | unported: item: Mental Herb |
| item/meowsticite-stays-after-mega | unported: item: Meowsticite |
| item/metal-coat-boosts-steel | unported: item: Metal Coat |
| item/metronome-grows-with-repeats | unported: item: Metronome |
| item/metronome-starts-again | unported: item: Metronome |
| item/metronome-stops-when-lost | unported: item: Metronome |
| item/metronome-with-copycat | unported: item: Metronome |
| item/metronome-with-fly | unported: item: Metronome |
| item/miracle-seed-boosts-grass | unported: item: Miracle Seed |
| item/mirror-herb-copies-a-boost-on-mega-evolving | unported: ability: Static |
| item/mirror-herb-copies-a-boost-on-switching-in | unported: item: Mirror Herb |
| item/mirror-herb-copies-a-move-boost | unported: item: Mirror Herb |
| item/mirror-herb-copies-an-end-of-turn-boost | unported: item: Mirror Herb |
| item/mirror-herb-ignores-opportunist | unported: item: Mirror Herb |
| item/mirror-herb-knocked-off | unported: item: Mirror Herb |
| item/mirror-herb-with-nothing-to-copy | unported: item: Altarianite |
| item/misty-seed-on-entering-terrain | unported: move: Misty Terrain |
| item/misty-seed-when-terrain-starts | unported: item: Misty Seed |
| item/muscle-band-boosts-physical | unported: item: Muscle Band |
| item/mystic-water-boosts-water | unported: item: Mystic Water |
| item/never-melt-ice-boosts-ice | unported: item: Never-Melt Ice |
| item/normal-gem-boosts-one-attack | match |
| item/occa-berry-behind-substitute | unported: ability: Infiltrator |
| item/oran-berry-at-half-hp | unported: item: Oran Berry |
| item/oran-berry-waits-for-heal-block | unported: item: Oran Berry |
| item/passho-berry-behind-substitute | unported: ability: Infiltrator |
| item/passho-berry-halves-water | match |
| item/passho-berry-ignores-normal-hits | match |
| item/payapa-berry-behind-substitute | unported: ability: Infiltrator |
| item/payapa-berry-halves-psychic | match |
| item/pecha-berry-cures-bad-poison | unported: item: Pecha Berry |
| item/pecha-berry-cures-poison | unported: item: Pecha Berry |
| item/persim-berry-cures-confusion | unported: item: Persim Berry |
| item/poison-barb-boosts-poison | unported: item: Poison Barb |
| item/psychic-seed-on-entering-terrain | unported: move: Psychic Terrain |
| item/psychic-seed-when-terrain-starts | unported: item: Psychic Seed |
| item/quick-claw-moves-first | match |
| item/quick-claw-rolls-for-a-priority-move | match |
| item/quick-claw-with-status-move | unported: move: Will-O-Wisp |
| item/rawst-berry-cures-burn | unported: item: Rawst Berry |
| item/red-card-forces-attacker-out | unported: item: Red Card |
| item/red-card-kept-with-nobody-to-bring-in | unported: item: Red Card |
| item/rindo-berry-behind-substitute | unported: ability: Infiltrator |
| item/rindo-berry-halves-grass | match |
| item/rocky-helmet-hurts-even-when-disguise-takes-the-hit | unported: ability: Disguise |
| item/rocky-helmet-hurts-on-contact | unported: item: Rocky Helmet |
| item/roseli-berry-behind-substitute | unported: ability: Infiltrator |
| item/roseli-berry-halves-fairy | match |
| item/scope-lens-makes-critical-hits-likelier | match |
| item/sharp-beak-boosts-flying | unported: item: Sharp Beak |
| item/shed-shell-allows-switching | unported: item: Shed Shell |
| item/shell-bell-heals-from-damage | unported: move: Substitute |
| item/shuca-berry-behind-substitute | unported: ability: Infiltrator |
| item/shuca-berry-halves-ground | match |
| item/silk-scarf-boosts-normal | unported: item: Silk Scarf |
| item/silver-powder-boosts-bug | unported: item: Silver Powder |
| item/sitrus-berry-given-by-trick | unported: move: Belly Drum |
| item/sitrus-berry-waits-for-heal-block | unported: move: Psychic Noise |
| item/soft-sand-boosts-ground | unported: item: Soft Sand |
| item/spell-tag-boosts-ghost | unported: item: Spell Tag |
| item/tanga-berry-behind-substitute | unported: ability: Infiltrator |
| item/tanga-berry-halves-bug | match |
| item/tatsugirinite-stays-after-mega | unported: item: Tatsugirinite |
| item/toxic-orb-poisons-holder | unported: item: Toxic Orb |
| item/twisted-spoon-boosts-psychic | unported: item: Twisted Spoon |
| item/wacan-berry-behind-substitute | unported: ability: Infiltrator |
| item/wacan-berry-halves-electric | match |
| item/weakness-policy-after-super-effective-hit | unported: item: Weakness Policy |
| item/weakness-policy-holder-knocked-out | unported: item: Weakness Policy |
| item/white-herb-after-mega-intimidate | unported: ability: Static |
| item/white-herb-after-own-attack | match |
| item/white-herb-at-the-end-of-the-turn | unported: move: Octolock |
| item/white-herb-flung-at-ally | unported: move: Fling |
| item/wide-lens-raises-accuracy | unported: a side effect's confusion |
| item/wise-glasses-boosts-special | unported: item: Wise Glasses |
| item/yache-berry-behind-substitute | unported: ability: Infiltrator |
| item/yache-berry-halves-ice | match |
| item/zoom-lens-after-the-target | unported: item: Zoom Lens |
| mega-stone/abomasite-cannot-be-knocked-off | unported: ability: Static |
| mega-stone/absolite-cannot-be-knocked-off | unported: item: Absolite |
| mega-stone/absolitez-cannot-be-knocked-off | unported: item: Absolite Z |
| mega-stone/aerodactylite-cannot-be-knocked-off | unported: item: Aerodactylite |
| mega-stone/aggronite-cannot-be-knocked-off | unported: ability: Static |
| mega-stone/alakazite-cannot-be-knocked-off | unported: ability: Synchronize |
| mega-stone/altarianite-cannot-be-knocked-off | unported: ability: Natural Cure |
| mega-stone/ampharosite-cannot-be-knocked-off | unported: ability: Static |
| mega-stone/audinite-cannot-be-knocked-off | unported: ability: Healer |
| mega-stone/banettite-cannot-be-knocked-off | unported: ability: Insomnia |
| mega-stone/barbaracite-cannot-be-knocked-off | unported: ability: Tough Claws |
| mega-stone/baxcalibrite-cannot-be-knocked-off | unported: ability: Thermal Exchange |
| mega-stone/beedrillite-cannot-be-knocked-off | unported: ability: Swarm |
| mega-stone/blastoisinite-cannot-be-knocked-off | unported: ability: Torrent |
| mega-stone/blazikenite-cannot-be-knocked-off | unported: item: Blazikenite |
| mega-stone/cameruptite-cannot-be-knocked-off | unported: ability: Magma Armor |
| mega-stone/chandelurite-cannot-be-knocked-off | unported: ability: Flash Fire |
| mega-stone/charizarditex-cannot-be-knocked-off | unported: item: Charizardite X |
| mega-stone/charizarditey-cannot-be-knocked-off | unported: item: Charizardite Y |
| mega-stone/chesnaughtite-cannot-be-knocked-off | unported: item: Chesnaughtite |
| mega-stone/chimechite-cannot-be-knocked-off | unported: item: Chimechite |
| mega-stone/clefablite-cannot-be-knocked-off | unported: ability: Cute Charm |
| mega-stone/crabominite-cannot-be-knocked-off | unported: item: Crabominite |
| mega-stone/delphoxite-cannot-be-knocked-off | unported: item: Delphoxite |
| mega-stone/dragalgite-cannot-be-knocked-off | unported: ability: Poison Point |
| mega-stone/dragoninite-cannot-be-knocked-off | unported: item: Dragoninite |
| mega-stone/drampanite-cannot-be-knocked-off | unported: ability: Berserk |
| mega-stone/eelektrossite-cannot-be-knocked-off | unported: item: Eelektrossite |
| mega-stone/emboarite-cannot-be-knocked-off | unported: item: Emboarite |
| mega-stone/excadrite-cannot-be-knocked-off | unported: ability: Sand Rush |
| mega-stone/falinksite-cannot-be-knocked-off | unported: ability: Battle Armor |
| mega-stone/feraligite-cannot-be-knocked-off | unported: ability: Torrent |
| mega-stone/floettite-cannot-be-knocked-off | unported: ability: Flower Veil |
| mega-stone/froslassite-cannot-be-knocked-off | unported: ability: Snow Cloak |
| mega-stone/galladite-cannot-be-knocked-off | unported: ability: Steadfast |
| mega-stone/garchompite-cannot-be-knocked-off | unported: item: Garchompite |
| mega-stone/garchompitez-cannot-be-knocked-off | unported: item: Garchompite Z |
| mega-stone/gardevoirite-cannot-be-knocked-off | unported: ability: Synchronize |
| mega-stone/gengarite-cannot-be-knocked-off | unported: item: Gengarite |
| mega-stone/glalitite-cannot-be-knocked-off | unported: item: Glalitite |
| mega-stone/glimmoranite-cannot-be-knocked-off | unported: ability: Toxic Debris |
| mega-stone/golisopite-cannot-be-knocked-off | unported: ability: Emergency Exit |
| mega-stone/golurkite-cannot-be-knocked-off | unported: ability: Iron Fist |
| mega-stone/greninjite-cannot-be-knocked-off | unported: ability: Torrent |
| mega-stone/gyaradosite-cannot-be-knocked-off | unported: item: Gyaradosite |
| mega-stone/hawluchanite-cannot-be-knocked-off | unported: ability: Limber |
| mega-stone/heatranite-cannot-be-knocked-off | unported: ability: Flash Fire |
| mega-stone/heracronite-cannot-be-knocked-off | unported: ability: Swarm |
| mega-stone/houndoominite-cannot-be-knocked-off | unported: item: Houndoominite |
| mega-stone/kangaskhanite-cannot-be-knocked-off | unported: item: Kangaskhanite |
| mega-stone/latiasite-cannot-be-knocked-off | unported: item: Latiasite |
| mega-stone/latiosite-cannot-be-knocked-off | unported: item: Latiosite |
| mega-stone/lopunnite-cannot-be-knocked-off | unported: ability: Cute Charm |
| mega-stone/lucarionite-cannot-be-knocked-off | unported: ability: Steadfast |
| mega-stone/lucarionitez-cannot-be-knocked-off | unported: ability: Steadfast |
| mega-stone/malamarite-cannot-be-knocked-off | unported: ability: Contrary |
| mega-stone/manectite-cannot-be-knocked-off | unported: ability: Static |
| mega-stone/mawilite-cannot-be-knocked-off | unported: item: Mawilite |
| mega-stone/medichamite-cannot-be-knocked-off | unported: ability: Pure Power |
| mega-stone/meganiumite-cannot-be-knocked-off | unported: item: Meganiumite |
| mega-stone/meowsticite-cannot-be-knocked-off | unported: ability: Keen Eye |
| mega-stone/metagrossite-cannot-be-knocked-off | unported: item: Metagrossite |
| mega-stone/pidgeotite-cannot-be-knocked-off | unported: ability: Keen Eye |
| mega-stone/pinsirite-cannot-be-knocked-off | unported: item: Pinsirite |
| mega-stone/pyroarite-cannot-be-knocked-off | unported: ability: Rivalry |
| mega-stone/raichunitex-cannot-be-knocked-off | unported: ability: Static |
| mega-stone/raichunitey-cannot-be-knocked-off | unported: ability: Static |
| mega-stone/sablenite-cannot-be-knocked-off | unported: ability: Keen Eye |
| mega-stone/salamencite-cannot-be-knocked-off | unported: item: Salamencite |
| mega-stone/sceptilite-cannot-be-knocked-off | unported: item: Sceptilite |
| mega-stone/scizorite-cannot-be-knocked-off | unported: ability: Swarm |
| mega-stone/scolipite-cannot-be-knocked-off | unported: ability: Poison Point |
| mega-stone/scovillainite-cannot-be-knocked-off | unported: item: Scovillainite |
| mega-stone/scraftinite-cannot-be-knocked-off | unported: ability: Shed Skin |
| mega-stone/sharpedonite-cannot-be-knocked-off | unported: item: Sharpedonite |
| mega-stone/skarmorite-cannot-be-knocked-off | unported: ability: Keen Eye |
| mega-stone/slowbronite-cannot-be-knocked-off | unported: ability: Oblivious |
| mega-stone/staraptite-cannot-be-knocked-off | unported: item: Staraptite |
| mega-stone/starminite-cannot-be-knocked-off | unported: ability: Illuminate |
| mega-stone/steelixite-cannot-be-knocked-off | unported: item: Steelixite |
| mega-stone/swampertite-cannot-be-knocked-off | unported: ability: Torrent |
| mega-stone/tatsugirinite-cannot-be-knocked-off | unported: ability: Commander |
| mega-stone/tyranitarite-cannot-be-knocked-off | unported: item: Tyranitarite |
| mega-stone/venusaurite-cannot-be-knocked-off | unported: item: Venusaurite |
| mega-stone/victreebelite-cannot-be-knocked-off | unported: item: Victreebelite |
| move/acrobatics-stronger-without-item | unported: item: Leftovers |
| move/acupressure-aimed-at-a-fainted-partner-raises-its-users-stat | unported: move: Acupressure |
| move/acupressure-fails-with-all-stats-maxed | unported: move: Acupressure |
| move/acupressure-on-an-ally | unported: move: Acupressure |
| move/acupressure-raises-random-stat | unported: move: Acupressure |
| move/after-you-fails-if-target-moved | unported: move: After You |
| move/after-you-fails-in-singles | unported: move: After You |
| move/after-you-moves-target-next | unported: move: After You |
| move/alluring-voice-confuses-boosted-target | unported: move: Alluring Voice |
| move/ally-switch-fails-in-singles | unported: move: Ally Switch |
| move/ally-switch-fails-without-partner | unported: move: Ally Switch |
| move/ally-switch-partner-takes-hit | unported: move: Ally Switch |
| move/ally-switch-repeated-fails | unported: move: Ally Switch |
| move/ally-switch-repeated-works-less-often | unported: move: Ally Switch |
| move/aqua-ring-heals-each-turn | unported: move: Aqua Ring |
| move/assurance-stronger-on-hurt-target | unported: move: Assurance |
| move/attract-ends-when-user-leaves | unported: move: Attract |
| move/attract-fails-on-same-gender | unported: move: Attract |
| move/attract-from-cute-charm | unported: ability: Cute Charm |
| move/attract-from-cute-charm-same-gender | unported: ability: Cute Charm |
| move/attract-stops-some-moves | unported: move: Attract |
| move/aura-wheel-fails-for-others | unported: ability: Hunger Switch |
| move/aura-wheel-type-follows-form | unported: ability: Hunger Switch |
| move/aurora-veil-does-not-add-to-screens | unported: move: Aurora Veil |
| move/aurora-veil-fails-without-snow | unported: move: Aurora Veil |
| move/aurora-veil-halves-damage-in-singles | unported: move: Aurora Veil |
| move/aurora-veil-ignored-by-critical-hit | unported: move: Aurora Veil |
| move/aurora-veil-light-clay-lasts-longer | unported: item: Light Clay |
| move/aurora-veil-weakens-both-kinds | unported: move: Aurora Veil |
| move/avalanche-stronger-after-hit | unported: move: Avalanche |
| move/axe-kick-miss-hurts-user | unported: move: Axe Kick |
| move/baneful-bunker-ends-repeated-raging-fury | unported: move: Baneful Bunker |
| move/baneful-bunker-lets-tearful-look-through | unported: move: Baneful Bunker |
| move/baneful-bunker-poisons-on-contact | unported: move: Baneful Bunker |
| move/baneful-bunker-stops-outrage | unported: move: Outrage |
| move/baneful-bunker-turns-away-dragon-darts | unported: move: Baneful Bunker |
| move/barb-barrage-stronger-on-poisoned | unported: move: Barb Barrage |
| move/baton-pass-after-protect | unported: move: Protect |
| move/baton-pass-fails-with-no-one-left | unported: move: Baton Pass |
| move/baton-pass-leaves-trapping-behind | unported: move: Mean Look |
| move/baton-pass-passes-boosts | unported: move: Baton Pass |
| move/beak-blast-burns-on-contact | unported: move: Beak Blast |
| move/beat-up-hits-once-per-healthy-ally | unported: move: Beat Up |
| move/belch-needs-eaten-berry | unported: move: Belch |
| move/belly-drum-fails-at-low-hp | unported: move: Belly Drum |
| move/belly-drum-fails-at-maximum-attack | unported: move: Belly Drum |
| move/belly-drum-maximizes-attack | unported: move: Belly Drum |
| move/blizzard-never-misses-in-snow | unported: move: Blizzard |
| move/block-cannot-trap-ghost | unported: move: Block |
| move/block-traps-a-second-foe-after-mean-look | unported: move: Mean Look |
| move/block-traps-target | unported: move: Block |
| move/bounce-avoids-most-moves | unported: move: Bounce |
| move/brick-break-removes-aurora-veil | unported: move: Brick Break |
| move/brick-break-removes-screens | unported: move: Reflect |
| move/bug-bite-cannot-take-item | unported: item: Leftovers |
| move/bug-bite-eats-berry | unported: move: Bug Bite |
| move/bug-bite-eats-leppa-berry | unported: item: Leppa Berry |
| move/burn-up-removes-fire-type | unported: move: Burn Up |
| move/burning-jealousy-burns-boosted-target | unported: move: Burning Jealousy |
| move/ceaseless-edge-sets-spikes | unported: move: Ceaseless Edge |
| move/ceaseless-edge-sets-spikes-through-substitute | unported: move: Ceaseless Edge |
| move/charge-boosts-next-electric-move | unported: move: Charge |
| move/charge-from-electromorphosis | unported: ability: Electromorphosis |
| move/charge-kept-until-electric-move | unported: move: Charge |
| move/charge-lost-when-electric-move-is-stopped | unported: move: Charge |
| move/chilly-reception-encored-into-another | unported: move: Encore |
| move/chilly-reception-fails-in-snow-with-no-one-left | match |
| move/chilly-reception-snow-and-switch | match |
| move/chilly-reception-twice-in-a-turn | match |
| move/chilly-reception-with-no-one-to-bring-in-stays-in | match |
| move/clangorous-soul-fails-at-max-stats | unported: move: Clangorous Soul |
| move/clangorous-soul-raises-all-stats | unported: move: Clangorous Soul |
| move/clear-smog-resets-stat-changes | unported: move: Clear Smog |
| move/comeuppance-after-disguise | unported: ability: Disguise |
| move/comeuppance-fails-without-damage | unported: move: Comeuppance |
| move/comeuppance-returns-damage | unported: move: Comeuppance |
| move/conversion-2-can-pick-water | unported: move: Conversion 2 |
| move/conversion-2-fails-with-no-resistant-type | unported: move: Taunt |
| move/conversion-2-resists-last-move | unported: move: Conversion 2 |
| move/conversion-changes-type | unported: move: Conversion |
| move/copycat-cannot-copy-detect | unported: move: Copycat |
| move/copycat-uses-last-move | unported: move: Copycat |
| move/copycat-with-nothing-to-copy | unported: move: Copycat |
| move/corrosive-gas-destroys-items | unported: item: Metronome |
| move/counter-after-losing-no-health | unported: item: Focus Band |
| move/counter-called-by-sleep-talk-fails | unported: move: Sleep Talk |
| move/counter-fails-against-special-attack | unported: move: Counter |
| move/counter-replaced-by-encore | unported: move: Counter |
| move/counter-returns-physical-damage | unported: move: Counter |
| move/court-change-fails-with-nothing | unported: move: Court Change |
| move/court-change-leaves-guards | unported: move: Court Change |
| move/court-change-swaps-sides | unported: move: Stealth Rock |
| move/covet-gets-nothing | unported: item: Meowsticite |
| move/covet-steals-item | unported: item: Metal Coat |
| move/covet-takes-sitrus-berry | unported: move: Belly Drum |
| move/crush-grip-on-one-hp | unported: move: Crush Grip |
| move/crush-grip-weaker-on-hurt-target | unported: move: Crush Grip |
| move/curse-aimed-at-partner-hits-foe | unported: Curse from a Ghost type |
| move/curse-fails-on-cursed-pokemon | unported: Curse from a Ghost type |
| move/curse-fails-when-no-stat-can-change | match |
| move/curse-from-ghost-hurts-each-turn | unported: Curse from a Ghost type |
| move/curse-from-others-changes-stats | match |
| move/curse-from-protean-hits-foe | unported: ability: Protean |
| move/defog-clears-both-sides | unported: move: Misty Terrain |
| move/defog-fails-against-substitute | unported: move: Defog |
| move/destiny-bond-ends-with-next-move | unported: move: Destiny Bond |
| move/destiny-bond-lost-when-asleep | unported: move: Destiny Bond |
| move/destiny-bond-spares-partner | unported: move: Destiny Bond |
| move/destiny-bond-takes-attacker-down | unported: move: Destiny Bond |
| move/detect-fails-when-moving-last | unported: move: Detect |
| move/detect-protects-user | unported: move: Detect |
| move/dig-avoids-most-moves | unported: move: Dig |
| move/dig-avoids-sandstorm | unported: move: Dig |
| move/dig-hit-by-other-moves | unported: move: Dig |
| move/dig-hit-harder-by-earthquake | unported: move: Dig |
| move/dire-claw-paralyzes | unported: move: Dire Claw |
| move/dire-claw-poisons | unported: move: Dire Claw |
| move/dire-claw-puts-to-sleep | unported: move: Dire Claw |
| move/disable-blocks-last-move | unported: move: Disable |
| move/disable-fails-before-first-move | unported: move: Disable |
| move/disable-fails-without-pp | unported: move: Disable |
| move/disable-from-cursed-body | unported: Cursed Body disabling a move |
| move/disable-stops-chosen-move | unported: move: Disable |
| move/dive-avoids-most-moves | unported: move: Dive |
| move/dive-avoids-sandstorm | unported: move: Dive |
| move/dive-hit-by-other-moves | unported: move: Dive |
| move/dive-hit-harder-by-surf | unported: move: Dive |
| move/doodle-copies-ability | unported: move: Doodle |
| move/doodle-fails-when-nothing-changes | unported: ability: Stance Change |
| move/double-shock-removes-electric-type | unported: move: Double Shock |
| move/dragon-cheer-copied-by-psych-up | unported: move: Dragon Cheer |
| move/dragon-cheer-fails-after-focus-energy | unported: move: Dragon Cheer |
| move/dragon-cheer-on-another-type | unported: move: Dragon Cheer |
| move/dragon-cheer-raises-critical-hits | unported: move: Dragon Cheer |
| move/dragon-darts-aimed-at-a-fainted-foe-hits-the-other | unported: item: Iron Ball |
| move/dragon-darts-hits-the-only-foe-twice-in-singles | unported: move: Dragon Darts |
| move/dragon-darts-hits-the-other-foe-twice-after-missing-one | unported: move: Dragon Darts |
| move/dragon-darts-hits-the-other-foe-twice-past-an-immune-one | unported: move: Dragon Darts |
| move/dragon-darts-hits-the-other-foe-twice-past-fly | unported: move: Dragon Darts |
| move/dragon-energy-weaker-when-hurt | unported: move: Dragon Energy |
| move/dragon-tail-brings-in-intimidate-at-once | match |
| move/eerie-spell-after-struggle | unported: move: Eerie Spell |
| move/eerie-spell-cuts-pp | unported: move: Eerie Spell |
| move/eerie-spell-knocks-out | unported: move: Eerie Spell |
| move/electric-terrain-boosts-and-ends | unported: move: Electric Terrain |
| move/electric-terrain-from-electric-surge | unported: move: Charge |
| move/electric-terrain-prevents-sleep | unported: move: Electric Terrain |
| move/electric-terrain-speeds-up-surge-surfer | unported: ability: Surge Surfer |
| move/electric-terrain-stops-yawn-taking-effect | unported: move: Electric Terrain |
| move/electrify-fails-on-faster-pokemon | unported: move: Electrify |
| move/electrify-makes-move-electric | unported: move: Electrify |
| move/electro-ball-stronger-when-faster | unported: move: Electro Ball |
| move/electro-shot-charges-then-hits | unported: move: Electro Shot |
| move/electro-shot-hits-at-once-in-rain | unported: move: Electro Shot |
| move/encore-after-target-moved | unported: move: Encore |
| move/encore-ends-without-pp | unported: move: Encore |
| move/encore-fails-before-first-move | unported: move: Encore |
| move/encore-fails-on-some-moves | unported: move: Encore |
| move/encore-repeats-last-move | unported: move: Encore |
| move/endeavor-cuts-to-same-hp | unported: move: Endeavor |
| move/endeavor-fails-on-lower-hp | unported: move: Endeavor |
| move/endure-does-not-stop-poison | unported: move: Endure |
| move/endure-repeated-fails | unported: move: Endure |
| move/endure-survives-with-one-hp | unported: move: Endure |
| move/entrainment-cannot-replace-disguise | unported: ability: Limber |
| move/entrainment-gives-intimidate | unported: move: Entrainment |
| move/entrainment-gives-user-ability | unported: ability: Limber |
| move/entrainment-on-partner | unported: ability: Limber |
| move/eruption-weaker-when-hurt | unported: move: Eruption |
| move/expanding-force-on-psychic-terrain | unported: move: Expanding Force |
| move/facade-stronger-when-burned | unported: move: Facade |
| move/fairy-lock-prevents-switching | unported: move: Fairy Lock |
| move/fake-out-fails-when-repeated | unported: move: Fake Out |
| move/fake-out-flinches-on-first-turn | unported: move: Fake Out |
| move/fell-stinger-boosts-after-knockout | unported: move: Fell Stinger |
| move/fickle-beam-sometimes-doubles | unported: move: Fickle Beam |
| move/final-gambit-trades-hp | unported: move: Final Gambit |
| move/first-impression-fails-when-repeated | unported: move: First Impression |
| move/first-impression-on-first-turn | unported: move: First Impression |
| move/flail-stronger-with-less-hp | unported: move: Flail |
| move/fling-berry-is-eaten-by-target | unported: move: Fling |
| move/fling-berry-with-cud-chew | unported: ability: Cud Chew |
| move/fling-cannot-throw-gem | unported: move: Fling |
| move/fling-cannot-throw-own-mega-stone | unported: item: Lucarionite |
| move/fling-fails-in-magic-room | unported: item: Black Belt |
| move/fling-fails-without-item | unported: item: Black Belt |
| move/fling-flame-orb-burns | unported: item: Flame Orb |
| move/fling-kings-rock-causes-flinch | unported: move: Fling |
| move/fling-leppa-berry-restores-pp | unported: item: Leppa Berry |
| move/fling-throws-item | unported: item: Iron Ball |
| move/fling-white-herb-restores-stats | unported: move: Fling |
| move/flip-turn-switches-its-user-out | match |
| move/fly-avoids-most-moves | unported: move: Fly |
| move/flying-press-counts-both-types | unported: move: Flying Press |
| move/focus-energy-copied-by-psych-up | unported: move: Focus Energy |
| move/focus-energy-fails-after-dragon-cheer | unported: move: Focus Energy |
| move/focus-energy-raises-critical-hits | unported: move: Focus Energy |
| move/focus-punch-hits-if-undisturbed | unported: move: Focus Punch |
| move/focus-punch-stopped-by-damage | unported: move: Focus Punch |
| move/focus-punch-user-does-not-flinch | unported: move: Focus Punch |
| move/follow-me-draws-attacks | unported: move: Follow Me |
| move/follow-me-draws-both-dragon-darts | unported: move: Follow Me |
| move/follow-me-draws-outrage | unported: move: Follow Me |
| move/forests-curse-adds-grass-type | unported: move: Forest's Curse |
| move/freeze-dry-strong-against-water | unported: move: Freeze-Dry |
| move/future-sight-aimed-at-the-partner-after-ally-switch | unported: move: Future Sight |
| move/future-sight-hits-two-turns-later | unported: move: Future Sight |
| move/gastro-acid-fails-on-some-abilities | unported: ability: Stance Change |
| move/gastro-acid-not-passed-to-some-abilities | unported: move: Gastro Acid |
| move/gastro-acid-passed-by-baton-pass | unported: move: Gastro Acid |
| move/gastro-acid-removes-ability | unported: move: Gastro Acid |
| move/gigaton-hammer-used-again-through-instruct | unported: move: Instruct |
| move/glaive-rush-leaves-user-open | unported: move: Glaive Rush |
| move/grass-knot-on-heavy-targets | unported: move: Grass Knot |
| move/grass-knot-on-light-targets | unported: move: Grass Knot |
| move/grassy-glide-first-in-grassy-terrain | unported: move: Grassy Glide |
| move/grassy-glide-no-priority-in-the-air | unported: item: Air Balloon |
| move/grassy-terrain-from-grassy-surge | unported: move: Growth |
| move/grassy-terrain-heals-and-ends | unported: move: Grassy Terrain |
| move/grassy-terrain-weakens-earthquake | unported: move: Grassy Terrain |
| move/grav-apple-stronger-in-gravity | unported: move: Grav Apple |
| move/gravity-brings-down-flying-user | unported: move: Gravity |
| move/gravity-cancels-the-attack-of-a-foe-in-the-air | unported: move: Fly |
| move/gravity-grounds-everyone | unported: move: Gravity |
| move/gravity-stops-called-move | unported: move: Gravity |
| move/gravity-stops-chosen-jump | unported: move: Gravity |
| move/growth-doubles-in-sun | unported: move: Growth |
| move/guard-split-averages-defenses | unported: move: Guard Split |
| move/guard-swap-swaps-defense-boosts | unported: move: Guard Swap |
| move/gyro-ball-stronger-when-slower | unported: move: Gyro Ball |
| move/hard-press-on-one-hp | unported: move: Hard Press |
| move/hard-press-weaker-on-hurt-target | unported: move: Hard Press |
| move/haze-resets-everyone | unported: move: Haze |
| move/heal-bell-cures-benched-pokemon | unported: move: Will-O-Wisp |
| move/heal-bell-does-not-reach-good-as-gold | unported: ability: Good as Gold |
| move/heal-bell-does-not-reach-soundproof | unported: ability: Soundproof |
| move/heal-bell-fails-with-nothing-to-cure | unported: move: Heal Bell |
| move/heal-block-stops-and-disables-healing-moves | unported: ability: Magic Bounce |
| move/heal-block-stops-healing-from-an-ally | unported: ability: Magic Bounce |
| move/heal-block-stops-healing-move-called-by-sleep-talk | unported: ability: Magic Bounce |
| move/heal-pulse-heals-foe | unported: move: Heal Pulse |
| move/heal-pulse-heals-target | unported: move: Heal Pulse |
| move/heal-pulse-with-mega-launcher | unported: ability: Mega Launcher |
| move/healing-wish-fails-without-replacement | unported: move: Healing Wish |
| move/healing-wish-not-added-while-an-earlier-one-waits | unported: move: Healing Wish |
| move/healing-wish-restores-next-pokemon | unported: move: Toxic |
| move/healing-wish-waits-for-hurt-pokemon | unported: move: Healing Wish |
| move/heat-crash-on-heavy-targets | unported: move: Heat Crash |
| move/heat-crash-on-light-targets | unported: move: Heat Crash |
| move/heavy-slam-on-heavy-targets | unported: move: Heavy Slam |
| move/heavy-slam-on-light-targets | unported: move: Heavy Slam |
| move/helping-hand-chosen-by-default-aims-at-the-partner | unported: a move aimed at random by an automatic choice |
| move/helping-hand-fails-after-partner-moved | unported: move: Instruct |
| move/helping-hand-has-no-target-in-singles | match |
| move/helping-hand-repeated-by-instruct | unported: move: Instruct |
| move/hex-stronger-on-status | unported: move: Hex |
| move/high-jump-kick-crashes | unported: move: High Jump Kick |
| move/hurricane-in-rain | unported: move: Hurricane |
| move/hurricane-in-sun | unported: move: Hurricane |
| move/ice-spinner-ends-terrain | unported: move: Ice Spinner |
| move/ice-spinner-ends-terrain-through-substitute | unported: move: Ice Spinner |
| move/imprison-blocks-shared-moves | match |
| move/infernal-parade-stronger-on-status | unported: move: Infernal Parade |
| move/ingrain-grounds-a-flying-type | unported: move: Ingrain |
| move/ingrain-heals-and-holds-ground | unported: move: Ingrain |
| move/instruct-before-target-moves | unported: move: Instruct |
| move/instruct-cannot-repeat-recharge-move | unported: move: Instruct |
| move/instruct-repeats-move | unported: move: Instruct |
| move/jaw-lock-cannot-trap-ghost | unported: move: Jaw Lock |
| move/jaw-lock-knocks-out-its-target | unported: move: Jaw Lock |
| move/jaw-lock-traps-both | unported: move: Jaw Lock |
| move/kings-shield-ends-repeated-raging-fury | unported: ability: Stance Change |
| move/kings-shield-lets-status-through | unported: ability: Stance Change |
| move/kings-shield-lowers-attack-on-contact | unported: ability: Stance Change |
| move/kings-shield-stops-outrage | unported: ability: Stance Change |
| move/kings-shield-turns-away-dragon-darts | unported: ability: Stance Change |
| move/knock-off-cannot-take-mega-stone | unported: item: Slowbronite |
| move/knock-off-stronger-and-removes-item | unported: item: Leftovers |
| move/lash-out-stronger-after-stat-drop | unported: move: Lash Out |
| move/last-resort-after-every-other-move | unported: move: Last Resort |
| move/last-resort-as-only-move | unported: Struggle |
| move/last-resort-called-too-early | unported: move: Copycat |
| move/last-resort-copied-by-pokemon-without-it | unported: move: Copycat |
| move/last-resort-copied-with-one-move | unported: move: Copycat |
| move/last-respects-stronger-with-fainted-allies | unported: move: Last Respects |
| move/leech-seed-drains-each-turn | unported: move: Leech Seed |
| move/leech-seed-fails-on-grass-types | unported: move: Leech Seed |
| move/light-screen-halves-damage-in-singles | unported: move: Light Screen |
| move/light-screen-ignored-by-critical-hit | unported: move: Light Screen |
| move/light-screen-light-clay-lasts-longer | unported: item: Light Clay |
| move/light-screen-weakens-special-attacks | unported: move: Light Screen |
| move/lock-on-does-not-help-against-others | unported: move: Lock-On |
| move/lock-on-makes-next-move-hit | unported: move: Lock-On |
| move/low-kick-on-heavy-targets | unported: move: Low Kick |
| move/low-kick-on-light-targets | unported: move: Low Kick |
| move/magic-powder-makes-target-psychic | unported: move: Magic Powder |
| move/magic-room-does-not-stop-mega-evolution | unported: move: Magic Room |
| move/magic-room-stops-items | unported: item: Leftovers |
| move/magic-room-used-again-ends-it | unported: move: Magic Room |
| move/magnet-rise-avoids-ground-moves | unported: move: Magnet Rise |
| move/magnet-rise-does-not-stop-status | unported: move: Magnet Rise |
| move/magnet-rise-fails-after-smack-down | unported: move: Magnet Rise |
| move/magnetic-flux-fails-without-plus-or-minus | unported: move: Magnetic Flux |
| move/magnetic-flux-raises-defenses | unported: ability: Minus |
| move/magnetic-flux-with-defenses-maxed | unported: ability: Minus |
| move/mean-look-cannot-trap-ghost | unported: move: Mean Look |
| move/mean-look-traps-target | unported: move: Mean Look |
| move/mean-look-user-and-target-faint-together | unported: move: Mean Look |
| move/metal-burst-after-disguise | unported: ability: Disguise |
| move/metal-burst-fails-without-damage | unported: move: Metal Burst |
| move/metal-burst-returns-damage | unported: move: Metal Burst |
| move/meteor-beam-charges-then-hits | unported: move: Meteor Beam |
| move/minimize-makes-some-moves-stronger | unported: move: Minimize |
| move/mirror-coat-after-losing-no-health | unported: item: Focus Band |
| move/mirror-coat-called-by-sleep-talk-fails | unported: move: Sleep Talk |
| move/mirror-coat-fails-against-physical-attack | unported: move: Mirror Coat |
| move/mirror-coat-replaced-by-encore | unported: move: Mirror Coat |
| move/mirror-coat-returns-special-damage | unported: move: Mirror Coat |
| move/misty-explosion-on-misty-terrain | unported: move: Misty Explosion |
| move/misty-terrain-extender-lasts-longer | unported: move: Misty Terrain |
| move/misty-terrain-prevents-status | unported: move: Misty Terrain |
| move/misty-terrain-stops-yawn-taking-effect | unported: move: Misty Terrain |
| move/misty-terrain-weakens-dragon-moves | unported: move: Misty Terrain |
| move/moonlight-heals-half | unported: move: Moonlight |
| move/moonlight-heals-less-in-rain | unported: move: Super Fang |
| move/moonlight-heals-less-in-sandstorm | unported: move: Super Fang |
| move/moonlight-heals-less-in-snow | unported: move: Super Fang |
| move/moonlight-heals-more-in-sun | unported: move: Super Fang |
| move/morning-sun-heals-half | unported: move: Morning Sun |
| move/morning-sun-heals-less-in-rain | unported: move: Super Fang |
| move/morning-sun-heals-less-in-sandstorm | unported: move: Super Fang |
| move/morning-sun-heals-less-in-snow | unported: move: Super Fang |
| move/morning-sun-heals-more-in-sun | unported: move: Super Fang |
| move/mortal-spin-clears-side-through-substitute | unported: move: Leech Seed |
| move/mortal-spin-clears-users-side | unported: move: Leech Seed |
| move/no-retreat-raises-stats-and-traps | unported: move: No Retreat |
| move/no-retreat-when-already-trapped | unported: move: No Retreat |
| move/octolock-fails-on-ghosts | unported: move: Octolock |
| move/octolock-lowers-defenses-each-turn | unported: move: Octolock |
| move/order-up-after-tatsugiri-faints | unported: ability: Commander |
| move/order-up-with-curly-tatsugiri | unported: ability: Commander |
| move/order-up-with-droopy-tatsugiri | unported: ability: Commander |
| move/order-up-with-stretchy-tatsugiri | unported: ability: Commander |
| move/order-up-without-tatsugiri | unported: move: Order Up |
| move/pain-split-shares-hp | unported: move: Pain Split |
| move/parabolic-charge-drains-nothing-after-liquid-ooze-knocks-out-its-user | unported: ability: Liquid Ooze |
| move/parting-shot-lowers-stats-and-switches | match |
| move/parting-shot-no-switch-if-stats-stay | match |
| move/parting-shot-switches-against-mirror-armor | match |
| move/parting-shot-with-no-one-to-bring-in-stays-in | match |
| move/payback-on-target-switching-in | unported: move: Payback |
| move/payback-stronger-after-target-moves | unported: move: Payback |
| move/perish-song-counts-down | unported: move: Perish Song |
| move/perish-song-misses-some | unported: ability: Soundproof |
| move/phantom-force-vanishes-then-hits | unported: move: Phantom Force |
| move/pluck-cannot-take-item | unported: item: Leftovers |
| move/pluck-eats-berry | unported: move: Pluck |
| move/pluck-eats-leppa-berry | unported: item: Leppa Berry |
| move/pollen-puff-blocked-by-heal-block | unported: move: Pollen Puff |
| move/pollen-puff-damages-foe | unported: move: Pollen Puff |
| move/pollen-puff-heals-partner | unported: move: Pollen Puff |
| move/poltergeist-uses-targets-item | unported: item: Metronome |
| move/power-split-averages-attacks | unported: move: Power Split |
| move/power-swap-swaps-attack-boosts | unported: move: Power Swap |
| move/power-trick-passed-by-baton-pass | unported: move: Power Trick |
| move/power-trick-swaps-attack-and-defense | unported: move: Power Trick |
| move/power-trip-stronger-with-boosts | unported: move: Power Trip |
| move/prankster-thunder-wave-fails-on-dark-type | match |
| move/protect-blocks-attacks | unported: move: Protect |
| move/protect-blocks-surf-before-water-absorb | unported: ability: Water Absorb |
| move/protect-does-not-block-some-moves | unported: move: Protect |
| move/protect-ends-raging-fury-used-twice | unported: move: Protect |
| move/protect-repeated-fails | unported: move: Protect |
| move/protect-sends-dragon-darts-to-partner | unported: move: Protect |
| move/psych-up-copies-dragon-cheer | unported: move: Dragon Cheer |
| move/psych-up-copies-stat-changes | unported: move: Focus Energy |
| move/psychic-fangs-removes-aurora-veil | unported: move: Psychic Fangs |
| move/psychic-fangs-removes-screens | unported: move: Psychic Fangs |
| move/psychic-terrain-boosts-and-ends | unported: move: Psychic Terrain |
| move/psychic-terrain-from-psychic-surge | match |
| move/psychic-terrain-ignores-pokemon-in-the-air | unported: move: Psychic Terrain |
| move/psychic-terrain-stops-priority-moves | unported: move: Psychic Terrain |
| move/quash-fails-if-target-moved | unported: move: Quash |
| move/quash-fails-in-singles | unported: ability: Keen Eye |
| move/quash-makes-target-move-last | unported: move: Quash |
| move/quick-guard-blocks-prankster | unported: move: Quick Guard |
| move/quick-guard-blocks-priority-moves | unported: move: Quick Guard |
| move/quick-guard-frees-locked-attacker | unported: ability: Magic Bounce |
| move/rage-fist-stronger-after-hits | unported: move: Rage Fist |
| move/rage-powder-draws-attacks | unported: move: Rage Powder |
| move/rage-powder-draws-both-dragon-darts | unported: move: Rage Powder |
| move/raging-bull-breaks-aurora-veil | unported: move: Raging Bull |
| move/raging-bull-breaks-screens | unported: move: Reflect |
| move/raging-bull-fighting-type | unported: move: Raging Bull |
| move/raging-bull-fire-type | unported: move: Raging Bull |
| move/raging-bull-water-type | unported: move: Raging Bull |
| move/rapid-spin-clears-side-through-substitute | unported: move: Leech Seed |
| move/rapid-spin-clears-users-side | unported: move: Leech Seed |
| move/recycle-restores-berry | unported: move: Recycle |
| move/recycle-while-holding-item | unported: item: Leftovers |
| move/recycle-with-nothing-to-restore | unported: move: Recycle |
| move/reflect-does-not-weaken-the-users-attacks | unported: move: Reflect |
| move/reflect-halves-damage-in-singles | unported: move: Reflect |
| move/reflect-ignored-by-critical-hit | unported: move: Reflect |
| move/reflect-light-clay-lasts-longer | unported: item: Light Clay |
| move/reflect-type-copies-foe | unported: move: Reflect Type |
| move/reflect-type-copies-only-added-type | unported: move: Forest's Curse |
| move/reflect-type-copies-partner | unported: move: Reflect Type |
| move/reflect-type-fails-on-typeless-target | unported: move: Burn Up |
| move/reflect-type-with-added-type-shown-next-turn | unported: move: Forest's Curse |
| move/reflect-weakens-physical-attacks | unported: move: Reflect |
| move/rest-fails-in-electric-terrain | unported: move: Rest |
| move/rest-fails-when-already-asleep | unported: move: Rest |
| move/rest-fails-with-insomnia | unported: ability: Insomnia |
| move/rest-fails-with-vital-spirit | unported: ability: Vital Spirit |
| move/rest-heals-and-sleeps | unported: move: Rest |
| move/reversal-stronger-with-less-hp | unported: move: Reversal |
| move/revival-blessing-brings-back-ally | unported: move: Final Gambit |
| move/revival-blessing-fails-with-no-fainted | match |
| move/revival-blessing-revives-ally-still-on-field | match |
| move/rising-voltage-on-airborne-foe-and-ally | unported: move: Rising Voltage |
| move/rising-voltage-on-electric-terrain | unported: move: Rising Voltage |
| move/roar-can-bring-in-the-last-benched-pokemon | match |
| move/roar-cancels-the-move-of-the-pokemon-it-drags-out | match |
| move/roar-fails-with-no-one-left | match |
| move/role-play-cannot-copy-disguise | unported: ability: Disguise |
| move/role-play-copies-ability | unported: ability: Limber |
| move/role-play-copies-swift-swim | unported: move: Role Play |
| move/roost-grounds-flying-user | unported: move: Roost |
| move/round-alone | unported: move: Round |
| move/round-doubles-for-second-singer | unported: move: Round |
| move/safeguard-allows-own-status | unported: move: Safeguard |
| move/safeguard-ignored-by-infiltrator | unported: ability: Infiltrator |
| move/safeguard-prevents-status | unported: move: Safeguard |
| move/safeguard-stops-added-confusion | unported: move: Safeguard |
| move/safeguard-stops-synchronize | unported: ability: Synchronize |
| move/salt-cure-hurts-each-turn | unported: move: Salt Cure |
| move/sandstorm-speeds-up-sand-rush | unported: ability: Sand Rush |
| move/shed-tail-fails-at-low-hp | unported: move: Shed Tail |
| move/shed-tail-fails-behind-substitute | unported: move: Substitute |
| move/shed-tail-fails-with-no-one-left | unported: move: Shed Tail |
| move/shed-tail-leaves-substitute | unported: move: Shed Tail |
| move/shed-tail-passes-only-the-substitute | unported: move: Focus Energy |
| move/shell-side-arm-on-ally | unported: move: Shell Side Arm |
| move/shell-side-arm-on-substitute | unported: move: Shell Side Arm |
| move/shell-side-arm-picks-better-side | unported: move: Shell Side Arm |
| move/shell-side-arm-picks-physical-at-random-on-a-tie | unported: move: Shell Side Arm |
| move/shell-side-arm-special-against-low-special-defense | unported: move: Shell Side Arm |
| move/shell-side-arm-with-no-target | unported: move: Shell Side Arm |
| move/simple-beam-cannot-replace-disguise | unported: ability: Disguise |
| move/simple-beam-ends-unburden | unported: ability: Unburden |
| move/simple-beam-makes-target-simple | unported: move: Simple Beam |
| move/skill-swap-cannot-take-disguise | unported: ability: Magic Guard |
| move/skill-swap-gives-drought | unported: move: Skill Swap |
| move/skill-swap-swaps-abilities | unported: ability: Magic Guard |
| move/skill-swap-with-partner | unported: ability: Magic Guard |
| move/sky-attack-charges-then-hits | unported: move: Sky Attack |
| move/sleep-talk-uses-random-move | unported: move: Sleep Talk |
| move/sleep-talk-with-no-usable-move | unported: move: Sleep Talk |
| move/smack-down-ends-magnet-rise | unported: move: Smack Down |
| move/smack-down-grounds-target | unported: move: Smack Down |
| move/smack-down-hits-flying-user | unported: move: Smack Down |
| move/smack-down-without-effect-on-grounded | unported: item: Iron Ball |
| move/snore-only-while-asleep | unported: move: Snore |
| move/soak-makes-target-water | unported: move: Soak |
| move/solar-beam-at-once-in-sun | unported: move: Solar Beam |
| move/solar-beam-takes-two-turns | unported: move: Solar Beam |
| move/solar-beam-weaker-in-rain | unported: move: Solar Beam |
| move/solar-blade-at-once-in-sun | unported: move: Solar Blade |
| move/solar-blade-takes-two-turns | unported: move: Solar Blade |
| move/solar-blade-weaker-in-rain | unported: move: Solar Blade |
| move/sparkling-aria-cures-burns | unported: move: Will-O-Wisp |
| move/sparkling-aria-cures-shield-dust | unported: move: Will-O-Wisp |
| move/sparkling-aria-does-nothing-if-blocked | unported: move: Sparkling Aria |
| move/sparkling-aria-with-nobody-left | unported: move: Sparkling Aria |
| move/speed-swap-swaps-speed | unported: move: Speed Swap |
| move/spikes-hurt-pokemon-switching-in | unported: move: Spikes |
| move/spikes-three-layers-at-most | unported: move: Spikes |
| move/spiky-shield-does-not-block-some-moves | unported: move: Spiky Shield |
| move/spiky-shield-ends-raging-fury-used-twice | unported: move: Spiky Shield |
| move/spiky-shield-hurts-on-contact | unported: move: Spiky Shield |
| move/spiky-shield-repeated-fails | unported: move: Spiky Shield |
| move/spiky-shield-sends-dragon-darts-to-partner | unported: move: Spiky Shield |
| move/spirit-shackle-cannot-trap-ghost | unported: move: Spirit Shackle |
| move/spirit-shackle-traps-target | unported: move: Spirit Shackle |
| move/spit-up-fails-without-stockpile | unported: move: Spit Up |
| move/spit-up-uses-stockpile | unported: move: Stockpile |
| move/spite-drains-pp | match |
| move/spite-has-no-effect-on-struggle | unported: move: Taunt |
| move/stealth-rock-hurts-by-type | unported: move: Stealth Rock |
| move/steel-beam-costs-hp | unported: move: Steel Beam |
| move/steel-beam-with-parental-bond | unported: item: Kangaskhanite |
| move/steel-roller-ends-terrain-through-substitute | unported: move: Steel Roller |
| move/steel-roller-needs-terrain | unported: move: Steel Roller |
| move/sticky-web-lowers-speed | unported: move: Sticky Web |
| move/stockpile-three-times-at-most | unported: move: Stockpile |
| move/stockpile-with-defense-at-maximum | unported: move: Stockpile |
| move/stomping-tantrum-stronger-after-failing | unported: move: Stomping Tantrum |
| move/stone-axe-sets-stealth-rock | unported: move: Stone Axe |
| move/stone-axe-sets-stealth-rock-through-substitute | unported: move: Stone Axe |
| move/stone-axe-with-sheer-force | unported: move: Stone Axe |
| move/stored-power-stronger-with-boosts | unported: move: Stored Power |
| move/strength-sap-at-full-hp | unported: move: Strength Sap |
| move/strength-sap-fails-at-lowest-attack | unported: move: Super Fang |
| move/strength-sap-heals-by-attack | unported: move: Strength Sap |
| move/struggle-recoil-after-rocky-helmet-knocks-out-its-user | unported: item: Rocky Helmet |
| move/struggle-recoils-when-disguise-takes-the-hit | unported: ability: Disguise |
| move/struggle-when-no-move-left | unported: move: Taunt |
| move/stuff-cheeks-eats-berry | unported: move: Stuff Cheeks |
| move/stuff-cheeks-with-defense-maxed | unported: move: Stuff Cheeks |
| move/substitute-blocks-will-o-wisp | unported: move: Substitute |
| move/substitute-broken-by-one-hit-knockout | unported: move: Substitute |
| move/substitute-does-not-stop-sound | unported: ability: Infiltrator |
| move/substitute-fails-with-little-health | unported: move: Endure |
| move/substitute-frees-user-from-wrap | unported: move: Substitute |
| move/substitute-left-by-shed-tail | unported: move: Shed Tail |
| move/substitute-recoil-and-drain | unported: move: Substitute |
| move/substitute-stops-imposter | unported: move: Substitute |
| move/substitute-stops-intimidate | unported: move: Substitute |
| move/substitute-stops-knock-off-taking-item | unported: item: Leftovers |
| move/substitute-stops-transform | unported: move: Transform |
| move/substitute-takes-damage | unported: move: Substitute |
| move/sucker-punch-fails-if-target-moved | unported: move: Sucker Punch |
| move/sucker-punch-hits-attacking-target | unported: move: Sucker Punch |
| move/sunny-day-speeds-up-chlorophyll-in-the-same-turn | unported: move: Sunny Day |
| move/super-fang-halves-hp | unported: move: Super Fang |
| move/supercell-slam-crashes | unported: move: Supercell Slam |
| move/swallow-at-full-hp | unported: move: Stockpile |
| move/swallow-heals-half-with-two-stockpiles | unported: move: Stockpile |
| move/swallow-heals-more-with-more-stockpiles | unported: move: Stockpile |
| move/swallow-heals-with-stockpile | unported: move: Stockpile |
| move/switcheroo-blocked-by-sticky-hold | unported: item: Metronome |
| move/switcheroo-cannot-give-away-mega-stone | unported: item: Lopunnite |
| move/switcheroo-cannot-give-mega-stone-to-its-owner | unported: item: Manectite |
| move/switcheroo-cannot-receive-own-mega-stone | unported: item: Lopunnite |
| move/switcheroo-cannot-take-mega-stone | unported: item: Metronome |
| move/switcheroo-fails-without-items | unported: move: Switcheroo |
| move/switcheroo-gives-item | unported: item: Metronome |
| move/switcheroo-swaps-items | unported: item: Metronome |
| move/switcheroo-takes-item | unported: item: Metronome |
| move/synthesis-heals-half | unported: move: Synthesis |
| move/synthesis-heals-less-in-rain | unported: move: Super Fang |
| move/synthesis-heals-less-in-sandstorm | unported: move: Super Fang |
| move/synthesis-heals-less-in-snow | unported: move: Super Fang |
| move/synthesis-heals-more-in-sun | unported: move: Super Fang |
| move/syrup-bomb-ends-when-user-leaves | unported: move: Syrup Bomb |
| move/syrup-bomb-lowers-speed-each-turn | unported: move: Syrup Bomb |
| move/tailwind-doubles-speed | match |
| move/taunt-after-target-moved | unported: move: Taunt |
| move/taunt-stops-status-moves | unported: move: Taunt |
| move/teatime-everyone-eats | unported: item: Leftovers |
| move/teatime-fails-without-berries | unported: move: Teatime |
| move/teatime-misses-pokemon-out-of-reach | unported: item: Oran Berry |
| move/teatime-symbiosis-giver-has-nothing-left-to-eat | unported: ability: Symbiosis |
| move/temper-flare-stronger-after-failing | unported: move: Temper Flare |
| move/terrain-pulse-in-the-air | unported: item: Air Balloon |
| move/terrain-pulse-on-electric-terrain | unported: move: Terrain Pulse |
| move/terrain-pulse-on-grassy-terrain | unported: move: Terrain Pulse |
| move/terrain-pulse-on-misty-terrain | unported: move: Terrain Pulse |
| move/terrain-pulse-on-psychic-terrain | unported: move: Terrain Pulse |
| move/terrain-pulse-without-terrain | unported: move: Terrain Pulse |
| move/thief-gets-nothing | unported: item: Houndoominite |
| move/thief-steals-item | unported: item: Metal Coat |
| move/throat-chop-stops-called-move | unported: move: Throat Chop |
| move/throat-chop-stops-sound-moves | unported: move: Throat Chop |
| move/thunder-in-rain | unported: move: Thunder |
| move/thunder-in-sun | unported: move: Thunder |
| move/thunder-wave-fails-on-a-burned-pokemon | unported: move: Will-O-Wisp |
| move/tidy-up-clears-field | unported: move: Stealth Rock |
| move/tidy-up-with-nothing-to-clear | unported: move: Tidy Up |
| move/tidy-up-with-stats-maxed | unported: move: Simple Beam |
| move/topsy-turvy-inverts-boosts | unported: move: Topsy-Turvy |
| move/torment-ended-by-mental-herb | unported: item: Mental Herb |
| move/torment-stops-repeating-a-move | unported: move: Torment |
| move/toxic-spikes-poison-pokemon-switching-in | unported: move: Toxic Spikes |
| move/toxic-spikes-removed-by-poison-type | unported: move: Toxic Spikes |
| move/toxic-spikes-two-layers-at-most | unported: move: Toxic Spikes |
| move/transform-copies-a-mega-evolved-pokemon-and-cannot-transform-again | unported: ability: Limber |
| move/transform-copies-levitate | unported: move: Transform |
| move/transform-copies-partner-after-roost | unported: ability: Limber |
| move/transform-copies-stat-changes | unported: move: Belly Drum |
| move/transform-copies-target | unported: move: Transform |
| move/transform-fails-on-illusion | unported: ability: Illusion |
| move/transform-fails-on-transformed-target | unported: move: Transform |
| move/tri-attack-burns | unported: move: Tri Attack |
| move/tri-attack-freezes | unported: move: Tri Attack |
| move/tri-attack-paralyzes | unported: move: Tri Attack |
| move/trick-blocked-by-sticky-hold | unported: item: Metronome |
| move/trick-cannot-give-away-mega-stone | unported: item: Gardevoirite |
| move/trick-cannot-give-mega-stone-to-its-owner | unported: item: Metagrossite |
| move/trick-cannot-receive-own-mega-stone | unported: item: Gardevoirite |
| move/trick-cannot-take-mega-stone | unported: item: Metronome |
| move/trick-fails-without-items | unported: move: Trick |
| move/trick-gives-item | unported: item: Metronome |
| move/trick-or-treat-adds-ghost-type | unported: move: Trick-or-Treat |
| move/trick-or-treat-changes-curse | unported: move: Trick-or-Treat |
| move/trick-room-reverses-order | match |
| move/trick-room-used-again-ends-it | match |
| move/trick-swaps-items | unported: item: Metronome |
| move/trick-takes-item | unported: item: Metronome |
| move/u-turn-in-singles | match |
| move/u-turn-knocks-out-its-target-then-both-are-replaced | match |
| move/u-turn-switches-its-user-out-partway-through-the-turn | match |
| move/u-turn-with-no-one-to-bring-in-stays-in | match |
| move/upper-hand-beats-priority-move | unported: move: Upper Hand |
| move/upper-hand-fails-if-target-moved | unported: move: Upper Hand |
| move/uproar-ended-by-throat-chop | unported: move: Uproar |
| move/uproar-wakes-everyone | unported: move: Hypnosis |
| move/venoshock-stronger-on-poisoned | unported: move: Venoshock |
| move/volt-switch-brings-in-intimidate-before-the-turn-goes-on | match |
| move/volt-switch-on-a-ground-type-doesnt-switch-out | match |
| move/water-shuriken-hits-several-times | unported: move: Water Shuriken |
| move/water-spout-weaker-when-hurt | unported: move: Water Spout |
| move/weather-ball-after-rain-dance-in-the-same-turn | unported: move: Rain Dance |
| move/weather-ball-in-clear-weather | unported: move: Weather Ball |
| move/weather-ball-in-rain | unported: move: Weather Ball |
| move/weather-ball-in-sandstorm | unported: move: Weather Ball |
| move/weather-ball-in-snow | unported: move: Weather Ball |
| move/weather-ball-in-sun | unported: move: Weather Ball |
| move/whirlwind-in-singles-drags-in-at-random | match |
| move/wide-guard-blocks-spread-moves | unported: move: Wide Guard |
| move/wide-guard-frees-locked-attacker | unported: ability: Magic Bounce |
| move/wide-guard-ignored-by-unseen-fist | unported: item: Golurkite |
| move/wish-fails-while-pending | unported: move: Wish |
| move/wish-heals-next-turn | unported: move: Wish |
| move/wish-on-turn-256-never-heals | unported: move: Wish |
| move/wonder-room-changes-body-press | unported: move: Wonder Room |
| move/wonder-room-swaps-defenses | unported: move: Wonder Room |
| move/wonder-room-used-again-ends-it | unported: move: Wonder Room |
| move/worry-seed-cannot-replace-disguise | unported: ability: Disguise |
| move/worry-seed-gives-insomnia | unported: move: Sleep Powder |
| move/worry-seed-stops-rest | unported: move: Worry Seed |
| move/yawn-fails-on-status | unported: move: Yawn |
| move/yawn-puts-target-to-sleep-later | unported: move: Yawn |
| start/bring-four-of-six | match |
| start/default-choices | match |
| start/drought-and-drizzle-p1-faster | match |
| start/drought-and-drizzle-p2-faster | match |
| start/drought-and-drizzle-tied | match |
| start/electric-surge-and-psychic-surge-p1-faster | match |
| start/electric-surge-and-psychic-surge-p2-faster | match |
| start/electric-surge-and-psychic-surge-tied | match |
| start/grassy-surge-and-electric-surge-p1-faster | match |
| start/grassy-surge-and-electric-surge-p2-faster | match |
| start/grassy-surge-and-electric-surge-tied | match |
| start/intimidate-and-intimidate-p1-faster | match |
| start/intimidate-and-intimidate-p2-faster | match |
| start/intimidate-on-a-pokemon-at-minus-six | match |
| start/intimidate-speed-tie | match |
| start/names-and-details | match |
| start/no-entry-effects | match |
| start/sand-stream-and-snow-warning-p1-faster | match |
| start/sand-stream-and-snow-warning-p2-faster | match |
| start/sand-stream-and-snow-warning-tied | match |
| start/stat-points-and-natures | match |
| start/trace-and-intimidate-p1-faster | match |
| start/trace-and-intimidate-p2-faster | match |
| start/trace-and-intimidate-tied | match |
| turn/agility-changes-order | match |
| turn/assault-vest-and-taunt | unported: move: Taunt |
| turn/battle-ends-with-over-500-unsent-lines | unported: move: Haze |
| turn/both-last-pokemon-faint-and-the-last-to-faint-wins | match |
| turn/both-sides-faint-together-from-perish-song | unported: move: Perish Song |
| turn/both-slots-switch | match |
| turn/burned-pokemon-comes-back-burned | unported: move: Will-O-Wisp |
| turn/chlorophyll-and-choice-scarf | match |
| turn/chlorophyll-and-paralysis | match |
| turn/choice-lock-and-taunt | unported: move: Taunt |
| turn/choice-scarf-and-tailwind | match |
| turn/chosen-move-runs-out-of-pp | match |
| turn/disable-and-imprison | unported: move: Disable |
| turn/emergency-exit-on-stealth-rock-during-double-switch | unported: move: Stealth Rock |
| turn/future-sight-ends-the-battle | unported: move: Future Sight |
| turn/gigaton-hammer-cannot-be-used-twice-in-a-row | unported: ability: Mold Breaker |
| turn/ice-body-in-sun | unported: ability: Ice Body |
| turn/last-pokemon-knocked-out-wins | match |
| turn/leftovers-fastest-first | unported: item: Leftovers |
| turn/mean-look-and-whirlpool | unported: move: Mean Look |
| turn/mega-evolution-speed-counts-this-turn | match |
| turn/mega-evolved-pokemon-faints | match |
| turn/order-all-tied | match |
| turn/order-by-priority | match |
| turn/order-by-speed | match |
| turn/paralysis-and-iron-ball | unported: item: Iron Ball |
| turn/paralysis-and-tailwind | match |
| turn/poison-knocks-out-the-last-pokemon | unported: move: Toxic |
| turn/recharge-and-paralysis | match |
| turn/recover-heals-and-fails | match |
| turn/replacements-count-earlier-switch-ins | match |
| turn/speed-changed-mid-turn | match |
| turn/stat-boosts-to-limit | match |
| turn/stat-drops-to-limit | match |
| turn/stealth-rock-knocks-out-a-pokemon-coming-in | unported: move: Belly Drum |
| turn/swift-swim-and-tailwind | match |
| turn/switch-chosen-by-name | match |
| turn/switches-under-trick-room | match |
| turn/taunt-and-torment | unported: move: Taunt |
| turn/toxic-spikes-absorbed-before-second-switch-in | unported: move: Toxic Spikes |
| turn/trick-room-and-prankster | match |
| turn/trick-room-and-priority | match |
| turn/trick-room-and-quick-claw | match |
| turn/trick-room-and-stall | match |
| turn/trick-room-and-tailwind | match |
| turn/two-replacements-come-in-together | match |
| turn/white-herb-after-intimidate | match |
