# Sources

Every fact mcp-poe-2 gives comes from one of two places, and says which.

## Path of Building

Path of Building (PoB) for Path of Exile 2 is the game data and the calculation
engine. One tag of it is one game patch, and mcp-poe-2 is built on `v0.26.0`.

Gems, passive nodes, unique items, bases, mods, runes, minions, areas, the
permanent bonuses of the campaign and every calculated number are PoB's. Nothing
about the game is written by hand in mcp-poe-2. If PoB is wrong, so is the
answer, and the fix belongs in PoB.

### License

PoB is MIT licensed, like mcp-poe-2, on the condition that its notice goes with
every copy. Its files are inside the binary, so the notice is in the release
next to the license of mcp-poe-2, in `share/licenses/mcp-poe-2`. The notice also
covers the small Lua libraries that PoB bundles. They are MIT, except
`base64.lua`, which is LGPL 2. It is a plain Lua file among the files of PoB,
and the `pob_src` setting loads another copy of PoB in their place, so it can be
replaced. The game data in PoB comes from the game, which belongs to Grinding
Gear Games.

## poe.ninja

Prices are not in PoB, so mcp-poe-2 asks poe.ninja. Every answer says the league
and when the price was fetched. Only its documented economy endpoints are used:

- The exchange, for things traded in bulk: currency, fragments, essences, runes,
  soul cores, uncut gems and the like. Prices are in divine orbs, and the other
  currencies come with their rates to it.
- The item lists, for unique weapons, armour, accessories, jewels and flasks.
  Each line is one unique with one base type and one corruption state.
- The league list, shown when a league name is wrong.

poe.ninja's rules are followed. PoE 2 data refreshes about once an hour, so a
list is kept for an hour (`price_cache_seconds`). It asks for a `User-Agent`
that names the app and a contact, which is `ninja_contact`. The league is a
case-sensitive name that changes every league, so it is a setting (`league`).
