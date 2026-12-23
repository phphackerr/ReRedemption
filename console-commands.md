# Console commands

Every command of the in-game console, with the exact values each one takes. Lists too long for this
page (templates, scenes, camera paths, texts, particle emitters, chronicle flags and the multiplayer
chronicles) are in [console-values.md](console-values.md).

- [Using the console](#using-the-console)
- [All commands by name](#all-commands-by-name)
- [Help and output](#help-and-output)
- [Time and leaving the game](#time-and-leaving-the-game)
- [Character](#character)
- [Fighting and states](#fighting-and-states)
- [Disciplines](#disciplines)
- [Money and items](#money-and-items)
- [Travelling](#travelling): `jump` with [every location](#locations-of-the-story)
- [The world around you](#the-world-around-you)
- [Scripts and the story](#scripts-and-the-story)
- [Player and camera](#player-and-camera)
- [Picture](#picture)
- [Sound](#sound)
- [Measurements](#measurements)
- [Network](#network)

## Using the console

| Key | What it does |
| --- | --- |
| `` ` `` (the key above Tab, whatever the layout) | Opens and closes the console |
| Esc | Closes it |
| Enter | Runs the line |
| ↑ ↓ | Go through the lines entered before |
| Page Up, Page Down | Scroll the output by 6 lines; the last 256 are kept |
| Tab | Completes the name of a command, or prints those that begin like the typed text |
| Backspace, Delete | Delete the last character, or the whole line |

Commands can also be typed into the terminal the game was started from.

**How the syntax is written here.** `<value>` is required, `[value]` may be left out; the brackets
themselves are not typed. `a|b` means one or the other. Commands with the same description do the
same thing.

**How a line is read**

- Values are separated by spaces. One with spaces in it goes in double or single quotes:
  `rename "Christof Romuald"`. Inside quotes `\"` is a quote mark and `\\` a backslash.
- The case of command names and of names from the game's files does not matter. Type the fixed words
  (`on`, `off`, `side`, `first`…) in lower case.
- Fractions are written with a dot: `0.5`. Where this page says *whole number*, a fraction is an
  error.
- Extra values at the end of a line are ignored unless the description says otherwise.

**Switches.** There are three kinds, and leaving the value out means something else in each:

| Written as | Without a value | Accepted values |
| --- | --- | --- |
| `[off]` | turns it **on** | `off` turns it off, anything else turns it on |
| `[switch]` | shows the state | `on` `1` `true`, `off` `0` `false`, `toggle` |
| `[layer switch]` | toggles | the same as `[switch]` |

**IDs.** Many commands take or print the ID of a thing: a whole number the game gives it. `items`
prints the IDs of items, `health` of the creatures nearby, `addthing` of what it has made.

**Before you start.** Commands about the character and the world need a running game. What they
change goes into the next save, so keep a separate save before experimenting. Invulnerability is
saved too: `god 0` takes it off. The other switches, such as `freecasting` or `ai off`, are not
saved and last until the game is left.

## All commands by name

| | Commands |
| --- | --- |
| A | [`addalldisciplines`](#disciplines) [`adddiscipline`](#disciplines) [`addthing`](#money-and-items) [`advance`](#scripts-and-the-story) [`advancement`](#character) [`ai`](#fighting-and-states) [`aitrace`](#fighting-and-states) [`ambientvolume`](#sound) [`aura`](#character) [`autoswitchtest`](#money-and-items) |
| C | [`cam_speed`](#player-and-camera) [`camtest`](#player-and-camera) [`cash`](#money-and-items) [`castdiscipline`](#disciplines) [`changechronicle`](#travelling) [`changescene`](#travelling) [`chronicle`](#travelling) [`clear`](#help-and-output) [`clearchronflag`](#scripts-and-the-story) [`combatmessages`](#fighting-and-states) [`commands`](#help-and-output) |
| D | [`damageme`](#fighting-and-states) [`diseaseme`](#fighting-and-states) [`dropcash`](#money-and-items) |
| E | [`echo`](#help-and-output) [`embraceme`](#character) [`emit`](#picture) [`endgame`](#time-and-leaving-the-game) [`enemycount`](#the-world-around-you) [`exit`](#time-and-leaving-the-game) [`exits`](#travelling) |
| F | [`fog`](#picture) [`framerate`](#measurements) [`freeammo`](#money-and-items) [`freecasting`](#disciplines) [`freeze`](#time-and-leaving-the-game) [`frenzyme`](#fighting-and-states) |
| G | [`gamma`](#picture) [`gammaramp`](#picture) [`getchronflag`](#scripts-and-the-story) [`getcls`](#travelling) [`god`](#fighting-and-states) |
| H | [`hands`](#picture) [`heads`](#picture) [`health`](#fighting-and-states) [`help`](#help-and-output) [`humanity`](#character) |
| I | [`idkfa`](#money-and-items) [`interact`](#the-world-around-you) [`inventory`](#money-and-items) [`items`](#money-and-items) |
| J, K | [`jump`](#travelling) [`killme`](#fighting-and-states) |
| L | [`layer`](#picture) [`level`](#travelling) [`lightblobs`](#picture) [`loadchronicle`](#travelling) [`loadlevel`](#travelling) [`loadpath`](#player-and-camera) [`loadscene`](#travelling) [`lookat`](#player-and-camera) |
| M | [`map`](#travelling) [`maxfps`](#measurements) [`maxopenedlocs`](#travelling) [`modellod`](#picture) [`musicvolume`](#sound) |
| N | [`near`](#the-world-around-you) [`netstat`](#network) [`noclip`](#player-and-camera) [`noitemstatchecks`](#money-and-items) [`numshadows`](#picture) |
| P | [`pack`](#money-and-items) [`particles`](#picture) [`pause`](#time-and-leaving-the-game) [`perf`](#measurements) [`ping`](#network) [`playambient`](#sound) [`player`](#player-and-camera) [`playmusic`](#sound) [`poisonme`](#fighting-and-states) [`prelights`](#picture) [`profile`](#measurements) |
| Q | [`quest`](#scripts-and-the-story) [`quests`](#scripts-and-the-story) [`quit`](#time-and-leaving-the-game) |
| R | [`read`](#scripts-and-the-story) [`reload`](#travelling) [`rename`](#character) [`resume`](#time-and-leaving-the-game) [`revive`](#fighting-and-states) [`roomtype`](#sound) [`routes`](#travelling) |
| S | [`savepath`](#player-and-camera) [`scaleme`](#character) [`scene`](#travelling) [`scenelist`](#travelling) [`scripts`](#scripts-and-the-story) [`setchronflag`](#scripts-and-the-story) [`setdetect`](#fighting-and-states) [`sethide`](#fighting-and-states) [`setsoak`](#fighting-and-states) [`shadow`](#picture) [`shapeshift`](#character) [`shell`](#picture) [`sky`](#picture) [`soundcache`](#sound) [`speed`](#time-and-leaving-the-game) [`stakeme`](#fighting-and-states) [`stats`](#measurements) [`statustest`](#character) [`stcmd`](#scripts-and-the-story) [`stcmd2`](#scripts-and-the-story) [`stopambient`](#sound) [`stopmusic`](#sound) |
| T | [`team`](#fighting-and-states) [`teleport`](#player-and-camera) [`thinglights`](#picture) [`throwgib`](#picture) [`timescale`](#time-and-leaving-the-game) [`totals`](#the-world-around-you) [`tp`](#player-and-camera) |
| U | [`unwear`](#money-and-items) [`unworn`](#money-and-items) [`use`](#the-world-around-you) [`useitem`](#money-and-items) |
| V, W | [`vault`](#money-and-items) [`vertexlight`](#picture) [`wear`](#money-and-items) [`whereis`](#player-and-camera) |
| X, Z | [`xp`](#character) [`zclip`](#picture) |

## Help and output

| Command | What it does |
| --- | --- |
| `commands [prefix]`<br>`help [prefix]` | Prints the names of the commands; with a prefix, those that begin with it: `commands add`. |
| `echo <text>` | Prints the text. |
| `clear` | Clears the output. The lines entered before stay within reach of ↑. |

## Time and leaving the game

| Command | What it does |
| --- | --- |
| `pause` | Stops the game. |
| `resume` | Lets it go on. An open menu, map or book can still hold the time. |
| `freeze [off]` | Stops the animation of the selected character. The rest of the world goes on. |
| `timescale [0–20]` | How fast time goes: `1` is normal, `0.5` half as fast, `0` stands still. Without a value shows it. |
| `speed <0–6>` | Makes the whole party faster, see below. `0` takes it off. Numbers outside the range count as the nearest end of it. |
| `endgame` | Goes to the main menu and closes the console. Nothing is saved. |
| `quit`<br>`exit` | Closes the program. Nothing is saved. |

| `speed` | 0 | 1 | 2 | 3 | 4 | 5 | 6 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Movement | ×1 | ×2 | ×3 | ×4 | ×5 | ×7.5 | ×10 |

## Character

These act on the character selected at the moment.

| Command | What it does |
| --- | --- |
| `xp [points]` | Gives experience: a whole number from 0 up, `1000` if left out. |
| `advancement` | Opens the screen where experience is spent. |
| `humanity <0–100>` | Sets humanity, both the base and the current value. Numbers outside the range count as the nearest end of it. |
| `rename <name>` | Changes the name: `rename "Brother Christof"`. |
| `embraceme` | Makes the character a vampire for the scripts of the game. The scene of the Embrace is not played. |
| `aura <text>` | What Aura Perception says about the character, up to 128 bytes: `aura "A pale silver glow"`. |
| `shapeshift [template]` | Takes the shape of a creature: `shapeshift bat`, `shapeshift alligator`. Without a value changes back. [All creatures](console-values.md#creatures-and-people-619) |
| `scaleme [ms x y z]` | Changes the size along each axis over that many milliseconds; all four numbers or none. `scaleme 1000 2 2 2` doubles it in a second. Without values returns to the usual size in 5 seconds. |
| `statustest` | Does nothing in a single-player game. |

## Fighting and states

These act on the selected character unless the description says otherwise.

| Command | What it does |
| --- | --- |
| `god <mode>` | Makes a character invulnerable, see below. |
| `health` | Prints the health of the character, then the ID, distance and health of up to 8 of the nearest creatures. |
| `damageme [damage] [type]` | Hurts the character: a whole number, `20` if left out, and a [damage type](#damage-types), `0` if left out. |
| `killme` | Does more damage than anyone survives. Invulnerability still helps. |
| `revive` | Gives back full health and raises the dead. |
| `setsoak <type> <value>` | Sets how much damage of a [type](#damage-types) the character soaks: `setsoak 4 50` against fire. The value may be a fraction. |
| `poisonme [seconds] [level]` | Poisons. `30` seconds and level `0` if left out. Levels `0`–`5` do 1–6 damage every 2 seconds. |
| `diseaseme [seconds] [level]` | Infects. The same values; the damage comes every 10 seconds. |
| `frenzyme [off\|0]` | Drives into a frenzy, or ends it. |
| `stakeme` | Drives a stake into the character. The second time pulls it out. |
| `setdetect <0–255>` | Sets how well the character notices the hidden. |
| `sethide <0–255>` | Sets how well the character is hidden. |
| `team [0–19]` | Shows or sets whose side the character is on, see below. |
| `ai [off]` | Lets creatures look for targets and fight, or stops them. |
| `aitrace [number]` | Any number but `0` prints whom creatures pick as a target and why they let go of it. `0` or nothing stops that. |
| `combatmessages [off]` | Shows the ID and the damage of everyone who is hurt. |

| `god` | Whom | |
| --- | --- | --- |
| `1`, `on` | the first member of the party | invulnerable |
| `0`, `off` | the first member of the party | as usual |
| `2` | the selected character | invulnerable |
| `3` | the selected character | as usual |

| `team` | Side |
| --- | --- |
| `0`–`7` | Players; the party of a single-player game is `0` |
| `8` | Nobody's |
| `9` | Takes no part: flying creatures, horses |
| `10` | Passers-by |
| `11` | The law |
| `12`–`19` | Enemies, eight separate sides |

### Damage types

For `damageme` and `setsoak`.

| Number | Type | Number | Type |
| ---: | --- | ---: | --- |
| `0` | Normal | `5` | Sunlight |
| `1` | Lethal | `6` | Faith |
| `2` | Aggravated | `7` | Cold |
| `3` | Electric | `8` | Poison |
| `4` | Fire | `9` | Disease |

## Disciplines

| Command | What it does |
| --- | --- |
| `adddiscipline <name>` | Gives the character a discipline at the second level. |
| `addalldisciplines [0–4]` | Gives every discipline at a level counted from zero: `0` is the first, `4` the fifth. The third (`2`) if left out. |
| `castdiscipline <name> [target ID]` | Casts a discipline the character has, on the character if no target is given. The usual conditions hold: blood, distance, a fitting target. |
| `freecasting [off]` | Disciplines cost no blood or mana. |

`addalldisciplines 4`, then `freecasting`, then `castdiscipline Fireball 1234` with an ID from
`health` is a quick way to try things out.

### Discipline names

<!-- list:disciplines -->

| Group | Names |
| --- | --- |
| Common | `Feed`, `BloodHealing`, `BloodStrength`, `BloodDexterity`, `BloodStamina`, `Awaken`, `WalkTheAbyss` |
| Animalism | `FeralWhispers`, `Beckoning`, `QuellBeast`, `SubsumeTheSpirit`, `DrawingOutBeast` |
| Auspex | `HeightenedSenses`, `AuraPerception`, `SpiritsTouch`, `PsychicProjection` |
| Celerity | `Celerity` |
| Obfuscate | `CloakOfShadows`, `Mask1000Faces`, `CloakTheGathering` |
| Dementation | `Passion`, `TheHaunting`, `EyesOfChaos`, `VoiceOfMadness` |
| Dominate | `Command`, `Mesmerize`, `TheForgetfulMind`, `Possession` |
| Fortitude | `Fortitude` |
| Potence | `Potence` |
| Protean | `EyesOfTheBeast`, `FeralClaws`, `EarthMeld`, `ShapeOfTheBeast`, `MistForm` |
| Presence | `Awe`, `DreadGaze`, `Entrancement`, `Majesty` |
| Mortis | `ShamblingHordes`, `VigorMortis`, `SummonSoul`, `PlagueWind`, `BlackDeath` |
| Thaumaturgy, Blood Path | `BloodRage`, `BloodOfPotency`, `TheftOfVitae`, `CauldronOfBlood` |
| Thaumaturgy, Lure of Flames | `Torch`, `Fireball`, `FlameRing`, `Immolate`, `FireStorm` |
| Thaumaturgy, Hands of Destruction | `Decay`, `AcidicTouch`, `Atrophy`, `TurnToDust` |
| Thaumaturgy, Rituals | `HeartOfStone`, `PrisonOfIce`, `CallLightning`, `IgnoreFlame`, `SummonElemental` |
| Faith | `Heal`, `Prayer`, `TrueFaith` |
| Numina | `Invisibility`, `Flash`, `TrueSight` |
| Obtenebration | `DarkHunter` |
| Serpentis | `EyesOfTheSerpent`, `TongueOfTheAsp`, `SkinOfTheAdder`, `HatchTheViper` |

<!-- /list -->

## Money and items

| Command | What it does |
| --- | --- |
| `cash [amount]` | Shows the money of the character or sets it to a whole number. |
| `dropcash [amount]` | Puts a bag with that much money in front of the character, `1000` if left out. |
| `inventory`<br>`items` | Prints the items the character has: ID, template and whether it is worn. |
| `wear [item]` | Puts an item on or takes it in hand. |
| `unwear [item]`<br>`unworn [item]` | Takes an item off. |
| `useitem [item]` | Uses an item. |
| `pack` | Lays the items in the backpack out anew. |
| `vault` | Opens the vault of the haven. |
| `autoswitchtest` | Takes in hand the first weapon in the inventory that is not in use. |
| `freeammo [off]`<br>`idkfa [off]` | Weapons do not run out of ammunition. |
| `noitemstatchecks [off]` | Items can be used and worn whatever the statistics of the character. |
| `addthing <template>` | Makes anything the game knows at the feet of the character and prints its ID: an item, a creature, a piece of furniture. |

**The item** of `wear`, `unwear` and `useitem` is one of:

| Value | Which item |
| --- | --- |
| an ID | the one `items` prints under that number |
| `first`, `held`, nothing | the first in the list |
| `worn` | the first in the list that is worn |

**The template** of `addthing` is one of these, 2381 in all:

| Examples | Full list |
| --- | --- |
| `broadsword`, `assaultrifle` | [Weapons](console-values.md#weapons-249) |
| `chainmail`, `gauntlets` | [Armour, clothes and jewellery](console-values.md#armour-clothes-and-jewellery-105) |
| `vitaered`, `arrows_20` | [Other items](console-values.md#other-items-303) |
| `rat_small_wander`, `alligator` | [Creatures and people](console-values.md#creatures-and-people-619) |
| `chest1`, `container_barrel1` | [Containers](console-values.md#containers-19) |
| `altar`, `anvil` | [Scenery, lights and effects](console-values.md#scenery-lights-and-effects-873) |
| `christof`, `serena` | [Playable characters](console-values.md#playable-characters-30) |
| `gib_4_0`, `arrow` | [Projectiles and thrown pieces](console-values.md#projectiles-and-thrown-pieces-148) |
| `exp_grenade`, `exp_fireball` | [Explosions](console-values.md#explosions-35) |

## Travelling

| Command | What it does |
| --- | --- |
| `jump <location> [entrance]`<br>`jump <location>,<entrance>` | Goes to a place of the chronicle being played, taking the party along. |
| `scenelist` | Prints the places of the chronicle with their numbers. |
| `getcls` | Prints the chronicle, the location and the scene. |
| `exits`<br>`routes` | Prints the ways out of the place, where they lead and which are closed. |
| `chronicle <chronicle> [location]`<br>`loadchronicle …`<br>`changechronicle …` | Goes to a chronicle, to its opening place if none is given: `chronicle vienna OrsiMansion`. The party comes along; the flags, the journal and the state of the places stay behind. |
| `map <scene>`<br>`loadscene <scene>`<br>`changescene <scene>` | Opens a scene by its file: `map otdy_4_1`. [All scenes](console-values.md#levels-and-scenes) |
| `level <level>`<br>`loadlevel <level>` | Opens the bare geometry of a level, with nobody in it: `level p1_otdy`. [All levels](console-values.md#levels-112) |
| `reload` | Opens again what was opened last. |
| `scene` | Prints the scene on screen and what it was opened with. |
| `maxopenedlocs [2–99]` | Shows or sets how many places are kept in memory, `10` at first. Numbers outside the range count as the nearest end of it. |

**`jump`**

- The location is its name, the name of its level, the name of its first scene, or `#` and its
  number. These are the same place: `jump OldTownDay`, `jump p1_otdy`, `jump otdy_4_1`, `jump #2`.
- The entrance is a number from the last column below. Without one, or with one the place does not
  have, the party arrives where the scene is set to begin.
- The game does not check that the story has got that far. A place opens with the scene the story
  has left there, or with its first scene.
- Three numbers instead of a name move the character within the place, like
  [`teleport`](#player-and-camera).

```text
jump Convent
jump OldTownDay 9
jump #2,9
```

**Chronicles.** The story goes through `prague`, `vienna`, `prague2`, `london` and `new_york`. The
multiplayer ones can be opened to look around: `mp_cursedarkness`, `mp_dainn`, `mp_leavesthree`,
`mp_london_null`, `mp_new_york_null`, `mp_prague_null`, `mp_princemansion`, `mp_raveclub`,
`mp_vienna_null` ([their locations](console-values.md#multiplayer-chronicles)).

### Locations of the story

*From* after an entrance names the place whose exit leads to it. A dash under *First scene* means
the place opens with its standing furniture only.

#### Prague, Dark Ages: `prague`

Locations 25–27 only mark closed roads on the map and cannot be opened.

<!-- list:prague -->

| # | Location | Level | First scene | Entrances |
| ---: | --- | --- | --- | --- |
| 0 | `Convent` | `P1_CNVT` | `CNVT_3_1` | `0`; `1` from OldTown |
| 1 | `ConventDay` | `P1_CTDY` | `CTDY_4_1` | `0` from OldTownDay; `2` |
| 2 | `OldTownDay` | `P1_OTDY` | `OTDY_4_1` | `0`; `1`; `2` from University; `3` from EastGate; `4` from ConventDay; `5` from StThomas; `7` from VysMountain; `8` from JudithBridgeDay; `9` from SmithyDay; `10` from Inn4StagsDay; `11` from NQuarter |
| 3 | `SmithyDay` | `P1_SMYD` | `SMYD_4_1` | `0` from OldTownDay |
| 4 | `Inn4StagsDay` | `P1_IN4D` | `IN4D_4_1` | `0` from OldTownDay |
| 5 | `JudithBridgeDay` | `P1_JUDBD` | `JUDBD_4_1` | `0` from OldTownDay; `1` from GoldenLaneDay; `2` from PragueCastle; `3` from PetrinHillDay |
| 6 | `University` | `P1_UNIV` | `UNIV_4_1` | `0` from OldTownDay |
| 7 | `StThomas` | `P1_STHM` | `STHM_4_1` | `0` from OldTownDay |
| 8 | `GoldenLaneDay` | `P1_GOLDD` | `GOLDD_4_1` | `0` from JudithBridgeDay; `1` from UnornaDay; `2` from ArdanChantry |
| 9 | `UnornaDay` | `P1_UNORD` | `UNORD_4_1` | `0` from GoldenLaneDay |
| 10 | `EastGate` | `P1_EGAT` | `EGAT_5_1` | `0` from OldTownDay; `1` from SilverMines |
| 11 | `EastGateNight` | `P1_EGNT` | — | `0`; `1` from SilverMinesNight; `2` from OldTown |
| 12 | `OldTown` | `P1_OLDT` | `OLDT_7_1` | `0`; `1` from Haven; `2`; `3` from EastGateNight; `4` from Convent; `5`; `7` from VysMountain; `8` from JudithBridge; `9` from Smithy; `10` from Inn4Stags; `11` from NQuarter; `12` |
| 13 | `Smithy` | `P1_SMTY` | `SMTY_7_1` | `0` from OldTown |
| 14 | `Inn4Stags` | `P1_INN4` | `INN4_7_1` | `0` from OldTown |
| 15 | `JudithBridge` | `P1_JUDB` | `JUDB_7_1` | `0` from OldTown; `1` from GoldenLane; `2`; `3` from PetrinHill |
| 16 | `Unorna` | `P1_UNOR` | `UNOR_7_1` | `0` from GoldenLane |
| 17 | `Haven` | `P1_HAVN` | `HAVN_7_7` | `0` from OldTown; `1`; `15` |
| 18 | `PetrinHill` | `P1_HILL` | `HILL_7_1` | `0` from JudithBridge; `1` from PetrinHill |
| 19 | `PetrinHillDay` | `P1_HILLD` | `HILLD_4_1` | `0` from JudithBridgeDay; `1` from Monastery |
| 20 | `AnezkaRoom` | `P1_ANZK` | `ANZK_8_4` | `0` |
| 21 | `NQuarter` | `p1_nqtr` | `NQTR_11_1` | `0` from OldTownDay, OldTown; `1` from JosefTunnels; `2`; `3`; `4`; `15` |
| 22 | `PragueCastle` | `P1_CAST` | `CAST_15_1` | `0` from JudithBridgeDay; `1` from PrinceBrandl; `2` |
| 23 | `PrinceBrandl` | `P1_PRIN` | `PRIN_14_1` | `0` from PragueCastle; `1` |
| 24 | `GoldenLane` | `P1_GOLD` | `GOLD_7_1` | `0` from JudithBridge; `1` from Unorna; `2` from ArdanChantry; `3` from JosefTunnels2 |
| 25 | `DummyNorthQuarter` | `dummy` | — | none |
| 26 | `DummyNorthGate` | `dummy` | — | none |
| 27 | `DummyNorthQuarterGate` | `dummy` | — | none |
| 28 | `SilverMines` | `P1_SIM1` | `SIM1_5_1` | `0` from EastGate; `1` from SilverMines2; `2` from SilverMines3; `3` from SilverMines2 |
| 29 | `SilverMines2` | `P1_SIM2` | `SIM2_5_1` | `0` from SilverMines; `1` from SilverMines3; `2` from SilverMines |
| 30 | `SilverMines3` | `P1_SIM3` | `SIM3_5_1` | `0` from SilverMines2; `1` from SilverMines; `2` |
| 31 | `SilverMinesNight` | `P1_SIMN` | `SIMN_7_1` | `0` from EastGateNight; `1` from SilverMinesNight; `2` from SilverMinesNight; `3` from SilverMinesNight |
| 32 | `Monastery` | `P1_MON1` | `MON1_8_2` | `0` from PetrinHillDay; `1` from Monastery2; `2`; `3`; `4`; `5` |
| 33 | `Monastery2` | `P1_MON2` | `MON2_8_2` | `0` from Monastery; `1` from Monastery3 |
| 34 | `Monastery3` | `P1_MON3` | `MON3_8_3` | `0` from Monastery2; `1`; `2`; `3`; `4`; `5` |
| 35 | `ArdanChantry` | `p1_arc1` | `ARC1_17_1` | `0` from GoldenLane, GoldenLaneDay; `1` from ArdanChantry2 |
| 36 | `ArdanChantry2` | `p1_arc2` | `ARC2_17_1` | `0` from ArdanChantry; `1` from ArdanChantry3 |
| 37 | `ArdanChantry3` | `p1_arc3` | `ARC3_17_1` | `0` from ArdanChantry2; `1` from ArdanChantry4 |
| 38 | `ArdanChantry4` | `p1_arc4` | `ARC4_17_1` | `0` from ArdanChantry3 |
| 39 | `JosefTunnels` | `p1_jos1` | `JOS1_15_1` | `0` from NQuarter; `1` from JosefTunnels2 |
| 40 | `JosefTunnels2` | `p1_jos2` | `JOS2_15_1` | `0` from JosefTunnels; `1` from JosefTunnels3; `2` from GoldenLane |
| 41 | `JosefTunnels3` | `p1_jos3` | `JOS3_15_1` | `0` from JosefTunnels2; `2`; `10`; `11`; `12`; `13`; `14`; `15` |
| 42 | `VysMountain` | `P2_VYSM` | — | `0` from OldTownDay, OldTown; `1` |

<!-- /list -->

#### Vienna: `vienna`

<!-- list:vienna -->

| # | Location | Level | First scene | Entrances |
| ---: | --- | --- | --- | --- |
| 0 | `NorthernRingStrasse` | `V1_NRTH` | `NRTH_23_1` | `0`; `1` from Church; `2` from OutterStradt; `3` |
| 1 | `InnerStradt` | `V1_INNR` | `INNR_20_1` | `0` from EasternRingStrasse, OutterStradt; `1` from WesternRingStrasse, OutterStradt; `2` from InnerHouse; `3` from TeutonicKnightBase1; `5` from InnerHouse |
| 2 | `OutterStradt` | `V1_OUTR` | `OUTR_20_1` | `0` from InnerStradt; `1` from InnerStradt; `2` from WesternRingStrasse; `3` from NorthernRingStrasse; `4` from EasternRingStrasse; `5` from SouthernRingStrasse; `6` from WeaponSmith |
| 3 | `Stephansdom1` | `V1_STE1` | `STE1_21_1` | `0` from InnerStradt; `1` from Stephansdom2 |
| 4 | `Stephansdom2` | `V1_STE2` | `STE2_21_1` | `0` from Stephansdom1; `1` from Stephansdom3 |
| 5 | `Stephansdom3` | `V1_STE3` | `STE3_21_1` | `0` from Stephansdom2; `1`; `2`; `3` |
| 6 | `EasternRingStrasse` | `V1_EAST` | `VEST_20_1` | `0` from InnerStradt, OutterStradt; `1` from GreenfrogInn; `2` from OrderOfHermes |
| 7 | `OrderOfHermes` | `V1_ORDR` | `ORDR_20_1` | `0` from EasternRingStrasse |
| 8 | `GreenfrogInn` | `V1_FROG` | `FROG_20_1` | `0` from EasternRingStrasse |
| 9 | `TeutonicKnightBase1` | `v1_teu1` | `TEU1_22_1` | `0` from InnerStradt; `1` from TeutonicKnightBase2 |
| 10 | `TeutonicKnightBase2` | `v1_teu2` | `TEU2_22_1` | `0` from TeutonicKnightBase1; `1` from TeutonicKnightBase3 |
| 11 | `TeutonicKnightBase3` | `v1_teu3` | `TEU3_22_1` | `0` from TeutonicKnightBase2; `1` from TeutonicKnightBase4 |
| 12 | `TeutonicKnightBase4` | `v1_teu4` | `TEU4_22_1` | `0` from TeutonicKnightBase3; `1`; `2` |
| 13 | `WesternRingStrasse` | `V1_WEST` | `WEST_20_5` | `0` from OutterStradt; `1` from InnerStradt, OrsiMansion |
| 14 | `OrsiMansion` | `V1_ORSI` | `ORSI_20_5` | `0` from WesternRingStrasse; `1` |
| 15 | `Church` | `V1_HAVN` | `HAVN_20_1` | `0` from NorthernRingStrasse; `15` |
| 16 | `WeaponSmith` | `V1_WEAP` | `WEAP_20_2` | `0` from OutterStradt |
| 17 | `InnerHouse` | `V1_ROOF` | `ROOF_20_1` | `0` from InnerStradt; `1` from InnerStradt |
| 18 | `SouthernRingStrasse` | `V1_SOUT` | `SOUT_20_1` | `0` from OutterStradt; `1` from HausDeHexe1 |
| 19 | `HausDeHexe1` | `V1_HHX1` | `HHX1_23_1` | `0` from SouthernRingStrasse; `1` from HausDeHexe2; `2` from HausDeHexe4; `3` from HausDeHexe3; `10` |
| 20 | `HausDeHexe2` | `V1_HHX2` | `HHX2_23_1` | `0` from HausDeHexe1; `1` |
| 21 | `HausDeHexe3` | `V1_HHX3` | `HHX3_23_1` | `0` from HausDeHexe1 |
| 22 | `HausDeHexe4` | `V1_HHX4` | `HHX4_23_1` | `0` from HausDeHexe1 |

<!-- /list -->

#### Prague, the return: `prague2`

<!-- list:prague2 -->

| # | Location | Level | First scene | Entrances |
| ---: | --- | --- | --- | --- |
| 0 | `EastGateNight` | `P1_EGNT` | `EGNT_25_1` | `0`; `1`; `2` from OldTown |
| 1 | `OldTown` | `P2_OLDT` | `OLDT_25_1` | `0`; `1` from Haven; `2` from University; `3` from EastGateNight; `7` from VysMountain; `10` from Inn4Stags |
| 2 | `Haven` | `P1_HAVN` | `HAVN_25_1` | `0` from OldTown; `1`; `15` |
| 3 | `University` | `P1_UNIV` | `UNIV_25_1` | `0` from OldTown |
| 4 | `Convent` | `P1_CNVT` | — | `0`; `1` from OldTown |
| 5 | `StThomas` | `P1_STHM` | — | `0` from OldTown |
| 6 | `Inn4Stags` | `P1_INN4` | — | `0` from OldTown |
| 7 | `VysMountain` | `P2_VYSM` | `VYSM_25_1` | `0` from OldTown; `1` from VysCastle1 |
| 8 | `VysCastle1` | `P2_VYC1` | `VYC1_25_1` | `0` from VysMountain; `1` from VysCastle2 |
| 9 | `VysCastle2` | `P2_VYC2` | `VYC2_25_1` | `0` from VysCastle1; `1` from VysCastle3 |
| 10 | `VysCastle3` | `P2_VYC3` | `VYC3_25_1` | `0` from VysCastle2; `1` from VysCastle4 |
| 11 | `VysCastle4` | `P2_VYC4` | `VYC4_25_1` | `0` from VysCastle3 |

<!-- /list -->

#### London: `london`

<!-- list:london -->

| # | Location | Level | First scene | Entrances |
| ---: | --- | --- | --- | --- |
| 0 | `SocietyOfLeopold3` | `L1_SOC3` | `SOC3_27_2` | `0`; `1` from SocietyOfLeopold2; `2`; `3` |
| 1 | `SocietyOfLeopold2` | `L1_SOC2` | `SOC2_27_2` | `0` from SocietyOfLeopold3; `1` from SocietyOfLeopold1 |
| 2 | `SocietyOfLeopold1` | `L1_SOC1` | `SOC1_27_2` | `0` from WestLondon; `1` from SocietyOfLeopold2 |
| 3 | `WestLondon` | `l1_west` | `WEST_28_1` | `0` from SocietyOfLeopold1; `1` from CurioShop; `2` from EastLondon; `3` from ClubTenebrae |
| 4 | `EastLondon` | `l1_east` | `EAST_28_1` | `0` from WestLondon; `1` from TowerOfLondon1; `2` from Bridge; `3` from CargoShip; `4` from Brothel |
| 5 | `TowerOfLondon1` | `l1_tol1` | `TOL1_30_1` | `0` from EastLondon; `1` from TowerOfLondon2 |
| 6 | `TowerOfLondon2` | `l1_tol2` | `TOL2_30_1` | `0` from TowerOfLondon1; `1` from TowerOfLondon3 |
| 7 | `TowerOfLondon3` | `l1_tol3` | `TOL3_30_1` | `0` from TowerOfLondon2; `1` from TowerOfLondon4 |
| 8 | `TowerOfLondon4` | `l1_tol4` | `TOL4_30_1` | `0` from TowerOfLondon3 |
| 9 | `Bridge` | `l1_havn` | `HAVN_28_1` | `0` from EastLondon; `15` |
| 10 | `Brothel` | `l1_brot` | `BROT_29_1` | `0` from EastLondon; `1` from SetiteTemple1; `2` |
| 11 | `SetiteTemple1` | `L1_SET1` | `SET1_29_2` | `0` from Brothel; `1` from SetiteTemple2 |
| 12 | `SetiteTemple2` | `L1_SET2` | `SET2_29_2` | `0` from SetiteTemple1; `1` from SetiteTemple3 |
| 13 | `SetiteTemple3` | `L1_SET3` | `SET3_29_2` | `0` from SetiteTemple2; `1` from SetiteTemple4 |
| 14 | `SetiteTemple4` | `L1_SET4` | `SET4_29_2` | `0` from SetiteTemple3 |
| 15 | `CurioShop` | `L1_CURI` | `CURI_28_4` | `0` from WestLondon |
| 16 | `ClubTenebrae` | `L1_TEN1` | `TEN1_28_1` | `0` from WestLondon |
| 17 | `CargoShip` | `L1_CARG` | `CARG_32_1` | `0` from EastLondon; `1`; `2`; `3` |

<!-- /list -->

#### New York: `new_york`

<!-- list:new_york -->

| # | Location | Level | First scene | Entrances |
| ---: | --- | --- | --- | --- |
| 0 | `NewYorkDocks` | `n1_dock` | `DOCK_33_1` | `0`; `1` from GunHaven; `2` from Sewers1; `3` from NewYorkUptown; `4` from DevNullApartment; `5` from GiovanniWarehouse1; `6` |
| 1 | `NewYorkUptown` | `n1_utwn` | `UTWN_33_1` | `0` from NewYorkDocks; `1` from Sewers4; `2` from BarclayLobby; `3` from OrsiFactory4; `4` from NewMoon; `5` from CathedralOfFlesh1; `6` from BarclayStorageRoom |
| 2 | `OrsiFactory1` | `n1_fac1` | `FAC1_37_4` | `0` from OrsiFactory4; `1` from OrsiFactory4 |
| 3 | `OrsiFactory2` | `n1_fac2` | `FAC2_37_4` | `0` from OrsiFactory4; `1` from OrsiFactory4 |
| 4 | `OrsiFactory3` | `n1_fac3` | `FAC3_37_4` | `0` from OrsiFactory4; `1` from OrsiFactory4 |
| 5 | `OrsiFactory4` | `n1_fac4` | `FAC4_37_4` | `0` from NewYorkUptown; `1` from OrsiFactory1; `2` from OrsiFactory1; `3` from OrsiFactory2; `4` from OrsiFactory2; `5` from OrsiFactory3; `6` from OrsiFactory3; `10` |
| 6 | `Sewers1` | `N1_SEW1` | `SEW1_35_1` | `0` from NewYorkDocks; `1` from Sewers2 |
| 7 | `Sewers2` | `N1_SEW2` | `SEW2_35_1` | `0` from Sewers1; `1` from Sewers3 |
| 8 | `Sewers3` | `N1_SEW3` | `SEW3_35_1` | `0` from Sewers2; `1` from Sewers4; `2` |
| 9 | `Sewers4` | `N1_SEW4` | `SEW4_35_1` | `0` from Sewers3; `1` from NewYorkUptown |
| 10 | `GiovanniWarehouse1` | `N1_WAR1` | `WAR1_36_1` | `0` from NewYorkDocks; `1` from GiovanniWarehouse2; `2` from GiovanniWarehouse3; `3` |
| 11 | `GiovanniWarehouse2` | `N1_WAR2` | `WAR2_36_1` | `0` from GiovanniWarehouse1; `1` from GiovanniWarehouse3 |
| 12 | `GiovanniWarehouse3` | `N1_WAR3` | `WAR3_36_1` | `0` from GiovanniWarehouse2; `1` from GiovanniWarehouse1 |
| 13 | `CathedralOfFlesh1` | `N1_FLS1` | `FLS1_40_1` | `0` from NewYorkUptown; `1` from CathedralOfFlesh2; `2` from CathedralOfFlesh3 |
| 14 | `CathedralOfFlesh2` | `N1_FLS2` | `FLS2_40_1` | `0` from CathedralOfFlesh1; `1` from CathedralOfFlesh3; `2` |
| 15 | `CathedralOfFlesh3` | `N1_FLS3` | `FLS3_40_1` | `0` from CathedralOfFlesh2; `1` from CathedralOfFlesh1; `2`; `3`; `4`; `5`; `6`; `7`; `8` |
| 16 | `GunHaven` | `N1_GUNH` | `GUNH_35_1` | `0` from NewYorkDocks |
| 17 | `OrsiPenthouse` | `N1_ORSI` | `ORSI_37_4` | `0` from BarclayLobby |
| 18 | `NewMoon` | `N1_NEWM` | `NEWM_37_4` | `0` from NewYorkUptown |
| 19 | `DevNullApartment` | `N1_DEVN` | `DEVN_33_2` | `0` from NewYorkDocks; `15` |
| 20 | `BarclayLobby` | `N1_LOBY` | `LOBY_33_1` | `0` from NewYorkUptown; `1` from OrsiPenthouse; `2`; `3`; `5`; `6` |
| 21 | `BarclayStorageRoom` | `N1_STOR` | `STOR_38_1` | `0` from NewYorkUptown |

<!-- /list -->

## The world around you

| Command | What it does |
| --- | --- |
| `near [radius]` | Prints up to 8 things that can be used within a radius, `128` if left out, nearest first: `near 500`. |
| `interact [radius]`<br>`use [radius]` | Uses the best of them. If there is nothing within the radius, looks further by itself: up to 768 for things and 1024 for exits. |
| `enemycount [file]` | Counts the enemies of the place by template, up to 64 kinds. |
| `totals [file]` | Adds up the experience, money and price of loot the living enemies of the place would give. Loot is drawn by lot, so the sums differ from time to time. |

With a file name both reports are written to a **new** file in the game folder:
`enemycount enemies.txt`. The name may have letters, digits, spaces and `_ - .`; an existing file is
never overwritten. `totals` with a file still prints its three sums, and the file holds every enemy.

## Scripts and the story

| Command | What it does |
| --- | --- |
| `quest`<br>`quests` | Opens and closes the journal. |
| `read <key>` | Opens a book, letter or note: `read CuthbertLetter`. [All keys](console-values.md#texts) |
| `getchronflag <0–1023>` | Prints `1` if the flag is set and `0` if not. |
| `setchronflag <0–1023>` | Sets a flag. |
| `clearchronflag <0–1023>` | Clears a flag. |
| `scripts` | Prints how many scripts the scene runs and what they have done. |
| `advance <scene> <part>` | Calls `advance` in the scripts of the scene with two whole numbers and prints how many answered. |
| `stcmd <text> [whole number] [x] [y] [z] [w]` | Calls `stcommand` with a text, a whole number and four numbers; those left out are zero. |
| `stcmd2 <text>` | Calls `stcommand2` with everything after the name of the command. |

**Flags** are how a chronicle remembers what has happened in it: in `prague`, flag 531
(`SIM4_AHZRADEAD`) says that Ahzra is dead. The same number means something else in another
chronicle. [All flags](console-values.md#chronicle-flags)

Setting a flag does not play the event it stands for, and can leave the story without a way on. Save
first.

`stcmd` and `stcmd2` were made for the storyteller of a multiplayer game. Of the game's own scripts
only `ClickExit` answers them, by printing the text.

## Player and camera

| Command | What it does |
| --- | --- |
| `whereis` | Prints where the camera and the character are, and where the camera looks. |
| `teleport <x> <y> <z>`<br>`tp <x> <y> <z>`<br>`jump <x> <y> <z>` | Moves the character, or the camera when there is none. Unless `noclip` is on, the character is then set on the ground: `tp 100 200 30`. |
| `noclip [switch]` | Lets the character go through walls. |
| `player [switch]` | Gives the controls to the character or to the free camera. Without a value also prints the position. |
| `cam_speed [speed]` | Shows or sets how fast the free camera flies; more than zero. |
| `lookat <x> <y> <z>` | Turns the camera to a point. |
| `loadpath <name> [speed]` | Flies the camera along a path; the usual speed is `1`: `loadpath oldtownday 0.5`. [All paths](console-values.md#camera-paths) |
| `savepath <name>` | Writes the path being flown to `paths/<name>.ncp` in the game folder. The name may have letters, digits, `_` and `-`; an existing file is never overwritten. |
| `camtest <shot> <height> <distance>` | Moves the camera of conversations in half a second to a shot of the character and somebody else in the place. |
| `camtest side` | Makes the shots after it look from the other side. |

**`camtest`** takes three whole numbers:

| Shot | With two people | With one |
| ---: | --- | --- |
| `1` | The other's face over the character | From beside the character |
| `2` | Both from the side | From the right |
| `3` | The character over the other | From beside, the other way |
| `4` | Over the shoulder of the character | The face, from off to the side |
| `5` | Over the shoulder of the other | The face, from the other side |
| `6` | The character, from beside the other | From in front |
| `7` | The other, from beside the character | From behind |
| `8` | The character from the side, room before the face | The same |
| `9` | The other from the side | From the side, room behind the head |

| Value | `0` | `1` | `2` | `3` | `4` |
| --- | --- | --- | --- | --- | --- |
| Height | lowest | low | level | high | highest |
| Distance | very close | close | medium | whole body | far |

With any other number the camera stays where it is.

## Picture

Except for `numshadows` and `vertexlight`, none of this is written to the settings.

| Command | What it does |
| --- | --- |
| `gamma [0.5–2]` | Shows or sets the brightness of the scene. Numbers outside the range count as the nearest end of it. |
| `gammaramp [mode]` | How the brightness of the finished picture is corrected: `off` (at first) shows it as drawn, `plain` brightens it by the gamma setting, `calibrated` uses the curve meant for calibrated displays. Without a value shows the mode. |
| `layer [name] [layer switch]` | Hides a part of the picture, see below. Without a name prints which are on. |
| `sky [off]` | The sky. |
| `lightblobs [off]` | Spots of light on the walls and the floor. |
| `particles [switch]` | Smoke, fire, sparks and other particles. |
| `heads [switch]` | The heads of the party on the status bar. |
| `hands [off]` | The empty hands of the selected character. |
| `prelights [off]` | The light worked out beforehand for models. |
| `vertexlight [on\|1\|off\|0]` | `1` turns the light maps of the walls off, `0` turns them on. Without a value shows the setting. **Saved.** |
| `thinglights [0–8]` | Shows or sets how many lights can light one thing. More than 8 counts as 8. |
| `numshadows [0–10]` | Shows or sets how many shadows one thing can cast. More than 10 counts as 10; `on` is 1 and `off` is 0. **Saved.** |
| `shadow [type] [detail] [height] [full] [farthest]` | Shows or sets the shadows, see below. |
| `fog [switch]`<br>`fog <mode> [r g b start end]` | The fog, see below. |
| `zclip [0–1000000]` | Shows or sets how far the scene is drawn. |
| `modellod [factor]` | Shows or sets how soon distant models lose detail: from 0 up, `0.001` at first. |
| `shell [material] [opacity]` | Wraps the selected character in a material, see below. `off` or nothing takes it off. |
| `emit [emitter]` | Sets a source of particles where the character stands: `emit greysmoke`. [All emitters](console-values.md#particle-emitters) |
| `throwgib <template>` | Throws a piece from the head of the character: `throwgib gib_4_0`. [All pieces](console-values.md#projectiles-and-thrown-pieces-148) |

**`layer`** knows these parts:

| Name | What it is |
| --- | --- |
| `world` | Walls, floors and the rest of the level |
| `lightmaps` | The light maps on them |
| `overlays` | What darkens or tints the level: marks, stained surfaces |
| `models` | Creatures, items and furniture |
| `shells` | Effects around models, those of `shell` among them |
| `blobshadows` | Round shadows |
| `silhouettes` | Shadows in the shape of what casts them |
| `lightblobs` | Spots of light |
| `sky` | The sky |

**`shadow`** takes a type and up to four numbers; those left out stay as they are. The best quality
in the settings is `shadow 3 1 4 3000 6000`.

| Type | Shadows |
| --- | --- |
| `0`, `off` | None |
| `1` | A round one straight below each thing |
| `2` | Round ones cast by the lights around |
| `3`, `on` | In the shape of the thing near by, round ones cast by the lights elsewhere |
| `4`, `5` | Round ones cast by the lights, but none near by for things that have a shaped shadow |

| Number | Meaning |
| --- | --- |
| detail | How detailed the shaped shadows are |
| height | How far a shadow can fall |
| full | Up to what distance the shaped shadows are drawn |
| farthest | Up to what distance any are |

**`fog`** with a word turns the fog of the scene on or off. With a number it sets new fog; what is
left out is zero, so give a colour and distances: `fog 1 0.3 0.3 0.4 100 2000`. The colour is red,
green and blue from 0 to 1. `0` and `1` are always modes here, not off and on, and new fog replaces
the fog of the scene: to look without it and bring it back, use `fog off` and `fog on`.

| Mode | Fog | `start` | `end` |
| ---: | --- | --- | --- |
| `0` | None | | |
| `1` | Grows evenly from one distance to the other | where it begins | where nothing is seen |
| `2` | Thickens fast at first, then slower | density, such as `0.001` | not used |
| `3` | Thin near by, then thick | density, such as `0.001` | not used |

**`shell`** takes any material of the game; its files are in `3D/Materials` and `Materials`. The
opacity is from 0 to 1, `1` if left out. The scripts of the game use these: `redCloudShell`,
`redCloudShell_b`, `redCloudShell_g`, `redCloudShell_y`, `shellSprite_white`, `shellSprite_blue`,
`BlueLightning`, `snakeSkinShell`, `iceShell`, `LensFlare1_green`, `red`, `white`.

## Sound

| Command | What it does |
| --- | --- |
| `playmusic <track>` | Plays music over and over, at full volume: `playmusic Prague_Hub`. |
| `stopmusic` | Stops it. |
| `musicvolume <0–100>` | Sets its volume in percent. More than 100 counts as 100. |
| `playambient <track>` | Plays the sounds of a place the same way: `playambient amb_monastery`. |
| `stopambient` | Stops them. |
| `ambientvolume <0–100>` | Sets their volume in percent. |
| `roomtype [0–25]` | Shows or sets how sounds echo, see below. |
| `soundcache [bytes]` | Shows or sets how much memory sounds may take, `8000000` at first. `0` turns the store off. |

### Music

Names for `playmusic`.

<!-- list:music -->

```text
Anezka_Theme  Christof_Theme  DA_Boss_1  DA_Boss_1_Modern  DA_Boss_2  DA_Boss_3  DA_Conversation_1
DA_Conversation_2  DA_MagicStore_1  DA_MagicStore_2  DA_PubTheme  DA_WeaponStore  Haven
London_Brothel  London_ClubTen  London_ClubTen_Outside  London_Hub  London_Setite  London_Society
London_Tower  MD_BeterGit  MD_Boss_1  MD_Boss_2  MD_Boss_3  MD_Boss_4  MD_ChristofPrelude
MD_ChristofTheme2  MD_Conversation_1  MD_Conversation_2  MD_HipDaddy  MD_Hunter  MD_MagicStore
MD_NewAge  MD_TheFly  MD_WeaponStore_1  NYC_Cathedral  NYC_Factory  NYC_Giovanni  NYC_Hub
NYC_Hub_Rap  NYC_Sewers  Prague_ArdanChantry  Prague_Hub  Prague_Hub2  Prague_JosefTunnels
Prague_NQGolem  Prague_Petrin  Prague_SilverMines  Prague_Vysehrad  RedemptionTheme
RedemptionTheme_Modern  Vienna_Haus  Vienna_Hub  Vienna_Orsi  Vienna_Stephansdom  Vienna_Teutonic
```

<!-- /list -->

### Sounds of places

Names for `playambient`. Either command takes any track of both lists.

<!-- list:ambient -->

```text
amb_cargoShip  amb_cathedralCrumble  amb_emptyViennaHouse  amb_hausdehexe  amb_heartbeat
amb_industrialRoom  amb_laboratory  amb_londonStreet  amb_monastery  amb_night_crickets
amb_night_crickets_02  amb_pragueInFlames  amb_rainfall_heavy  amb_rainfall_medium
amb_roomTone_large  amb_roomTone_med  amb_setiteTemple  amb_silverMine  amb_snow_wind  bloodPump_amb
cathedralOfFlesh_amb  city_heavyTraffic_amb  city_lightTraffic_amb  clubTenebrae_amb
creakingBuilding_amb  crowd_fourStags_amb  crowd_greenFrog_amb  crowd_timesSquare_amb  factory_amb
gentleBirds_amb  harbor_city_amb  magicalHum_amb  nosferatu_amb  orsiParty_amb  sewer_amb
smithy_amb  snakePit_amb  stThomas_amb  thunderstorm_amb  towerOfLondon_amb  unorna_amb
village_day_amb  village_night_amb  waterAndWind_amb  wetCave_amb  wind_eerie_amb  wind_heavy_amb
wind_whistly_amb
```

<!-- /list -->

### Echoes

For `roomtype`.

| | Room | | Room | | Room |
| ---: | --- | ---: | --- | ---: | --- |
| `0` | No echo | `9` | Arena | `18` | Quarry |
| `1` | Padded cell | `10` | Hangar | `19` | Plain |
| `2` | Room | `11` | Carpeted hallway | `20` | Parking lot |
| `3` | Bathroom | `12` | Hallway | `21` | Sewer pipe |
| `4` | Living room | `13` | Stone corridor | `22` | Underwater |
| `5` | Stone room | `14` | Alley | `23` | Drugged |
| `6` | Auditorium | `15` | Forest | `24` | Dizzy |
| `7` | Concert hall | `16` | City | `25` | Psychotic |
| `8` | Cave | `17` | Mountains | | |

## Measurements

| Command | What it does |
| --- | --- |
| `framerate <number> [side]` | `0` hides the counter in the corner of the screen, `1` shows the frame rate, `2` shows the frame rate, the slowest frames and what the game takes of the computer, see [below](#the-performance-display). Any other whole number is the same as `1`. `left` or `right` after it moves it to that side: `framerate 2 left`. |
| `maxfps [frames]` | Sets the most frames a second, `maxfps 60`. `0` or nothing removes the limit. Fractions are allowed. |
| `stats` | Prints how much of the scene is drawn and how long the last frame took. |
| `perf [mode]`<br>`profile [mode]` | Measures frame times: `on` prints a summary every second, `off` stops, `toggle` switches, `reset` starts the count anew. Without a value prints the summary. |

### The performance display

It can be chosen in the launcher as well: **Display**, **Performance display**. It is kept as
`performance` in the `[engine]` section of `reredemption.ini`: `off`, `fps` or `full`, and its corner
as `performanceSide`: `right` or `left`. The command changes both until the game is closed.

| Line | What it tells |
| --- | --- |
| `FPS` | The frame rate of the last half a second. |
| `0.1%` | The frame rate of the slowest thousandth of the frames of the last minute. |
| `AVG` | The average frame rate of the last minute. Loading a place does not count. |
| `CPU` | How busy the game keeps the whole processor, all its cores together: one core of sixteen is 6%. |
| `RAM` | The memory the game takes. |
| `GPU` | The part of the time the graphics card spends on the frames of the game. |
| `VRAM` | The memory of the graphics card the game takes. On Android, where the memory is shared, what it takes for graphics. |
| `DX12`, `Vulkan`, `Metal`, `OpenGL` or `GLES` | The graphics backend in use: with `Automatic` in the launcher, the one the game has picked. |

A `-` stands for what the device does not tell.

## Network

There is no multiplayer yet. `ping` and `netstat` answer `No multiplayer session`.

---

The lists on this page and in console-values.md come from the files of the game. After a change in
how they are read, write them anew with

```sh
cargo run -p re_app --example list_console_values -- <game folder>
```
