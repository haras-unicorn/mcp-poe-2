# Tools

mcp-poe-2 has ten tools. The assistant sees their descriptions and parameters
through MCP, so this page is the overview: what each is for, and how the answers
read.

## Naming a build

A build is named by a link, and the tools read it themselves:

- `file:///path/to/build.txt` is a file whose text is a PoB code, the long text
  that PoB's export gives.
- `https://...` is a page whose body is a PoB code and nothing else. A site that
  serves a web page and not the bare code does not work: for pobb.in, add `/raw`
  to the end of the link.

No tool takes a PoB code as an argument, and none returns one. A code is
thousands of characters of random-looking text, and a model copying it makes
mistakes, so the assistant only ever writes a link.

The server keeps no builds. A build is where the link says, and every call reads
it again, so builds can live in files and in git. A link is kept for a while
(`link_cache_seconds`).

## A typical session

1. Start with a link to a build, or `new` for an empty one.
2. `inspect` and `calc` show what it is and what it does.
3. `report` and `optimize` find what would make it better.
4. `modify` makes the changes, to a copy with `out` if the original should stay,
   and `compare` shows what they did.
5. `cost` says what the build costs.

## Looking at a build

- `inspect` shows a build: an overview with the class, ascendancy, level, skill
  groups and a line for each item, and with a `section` the full text of every
  item slot, the passive nodes taken, the configuration, or the damage of a
  skill (`dps`). Its names are the ones `modify` takes. It works on a build that
  cannot be loaded, and says what is wrong with it.
- `calc` calculates a build: a summary and the headline stats, or the stats
  asked for. When the main skill summons a minion, its stats come too, named
  `Minion.<stat>`.
- `compare` calculates two builds and lists the stats that differ, the biggest
  relative change first.
- `report` is PoB's power report for one stat: what each passive node near the
  build would add if it is not taken, or cost if it is, and how many points away
  it is.

## Changing a build

- `modify` takes a list of changes, makes them in order, and writes the build
  over the original or to `out`. It answers with what each change did to the
  numbers. If one change cannot be made, none are and nothing is written. It
  takes: passive nodes (taken or dropped, for a weapon set, with a choice, and
  the tree version), the class, ascendancy and level, gems and skill groups
  (minions, sets of stats, stages, mines, main skill, weapon sets), sets of
  items, skills, configurations and trees, items in slots (as text, or a unique
  with its variant), flasks and charms on or off, the active weapon set, runes
  and soul cores, and configuration options.
- `new` starts an empty build of a class and writes it to a file that does not
  exist yet. It never replaces a file.

mcp-poe-2 checks that a name exists and a value has the right shape, and leaves
the rules of the game to PoB. Where PoB would stay silent about something it did
not do, such as a node out of reach, mcp-poe-2 makes that an error.

## Searching for a better build

`optimize` searches for changes that make one stat as high as it can be while
others hold: "maximize `FullDPS` with `FireResist` at least 75 and `Life` at
least 3500". It tries passive nodes, support gems of the main skill and unique
items, and answers with suggestions. It moves the passive points a build has and
does not spend free ones, so spend those first with `report` and `modify`. It
writes nothing:

- `changes`: everything it found, in one list that `modify` takes as it is.
- `steps`: the moves in the order they were made, each with what it did and what
  the numbers were after it, in pages.
- `before` and `after` of the stat and of each constraint, and why it stopped:
  `nothing_better` is the end of the search, and `evaluations` or `time` mean it
  hit a limit and may have more to find.

`change` says what may be touched: `passives`, `support_gems` and `uniques`, the
first two when left out, because they cost nothing. `slots` limits the uniques
to some slots, and `max_price_divine` limits them by their poe.ninja price. A
build that already breaks a constraint is an error: improving a build and
repairing it are two jobs.

It makes the best move it can find, again and again, until nothing helps or a
limit (`optimize_evaluations`, `optimize_seconds`) is reached. Nothing is
random, so the same question has the same answer, and every move is calculated
by PoB.

## Game data

`lookup` searches what PoB knows. Its `kind` is one of:

- `gem`, `node` (in any tree version), `unique`
- `quest` (the permanent bonuses of the campaign) and `area`
- `config` (the options of the configuration, with their choices and defaults)
- `ascendancy` (with its nodes) and `minion` (minions, spectres and companions)
- `rune` (runes and soul cores, and where each fits)
- `base` (what items are made from) and `affix` (the mods they can get, and the
  tags of the bases each can come up on)

## Prices

- `prices` says what items cost on poe.ninja, in divine, chaos and exalted orbs.
  Unique items come from poe.ninja's item lists, and things traded in bulk
  (currency, fragments, essences, runes, soul cores, uncut gems) from its
  exchange. A unique is priced for each base type, and for corrupted and not.
  Rare and magic items have no price.
- `cost` prices a whole build: each unique, each rune and soul core in a socket
  and each gem that has a price, with the total. Rare items have no price, so
  the total is a floor, and the answer says which lines have none.

Every answer says the league, where the prices come from, and when they were
fetched, and warns about prices that rest on few trades or listings.

## How answers read

**Pages.** A tool that can give a long list takes an optional `page`, counting
from 1, and answers with that page, the number of pages and the length of the
whole list. The same request gives the same page. What was calculated is kept
for a while (`page_cache_seconds`), so asking for another page is a slice of it
and not a new calculation.

**Warnings.** Every answer about a build has `warnings`. Some are mcp-poe-2's:
the passive tree is not the latest, or there is no main skill. The rest are
PoB's own, the lines of the box under its stats: a requirement the character
does not meet, a skill it cannot pay for, too many points, too many gems in a
group. PoB makes them again with every calculation, so a change that fixes one
takes it away.

**Versions.** Every answer carries the PoB version and the passive tree version
of the build. A build made for an older tree is calculated on that tree, and a
warning says so. `modify` can move it to the latest tree, which keeps only the
nodes that tree still has, see [Limitations](limitations.md).

**Breakdowns.** For most stats PoB keeps a few lines that say how the number
came to be: `61.9 (average hit)`, `x 1.43 (cast rate)`, `= 88.4`. `inspect` with
the section `dps` and a `stat` gives the lines of that one stat, with PoB's
color codes taken out. For a skill that is not the main one, mcp-poe-2 makes it
the main one for the time it takes to read, and puts it back. Nothing is
written. The tables that some breakdowns carry are left out, because the lines
say the same in words.

**Search.** Every search, in `lookup` and in `prices`, works the same way, so a
name does not have to be spelled out. The query is cut into words, in any letter
case, with punctuation ignored. Each word is matched fuzzily, like fzf: its
letters have to be in the name in order, not too far apart. So `lock hinekora`
finds `Hinekora's Lock`, `atziri splendor` finds `Atziri's Splendour`, and
`sable blade` finds `Sable Edge`, a unique made from a Covetous Blade. A name
that is what the query says comes first, then names that have every word, then
things that say the words in a line of their text.

**The numbers are PoB's.** If PoB is wrong about something, so is the answer.
