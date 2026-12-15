# Limitations

What mcp-poe-2 does not do, and why. Each section says whether something cannot
be done with the sources there are, was left out on purpose, or was not checked.

## Cannot be done with the sources there are

- **What top players run.** poe.ninja's API reference says its builds and
  profiles API is internal, "not available for third-party use", and that
  clients which misuse it are blocked. Only its economy endpoints are public.
  Using the builds API anyway would be scraping, so there is no tool for it.
- **Bosses.** PoB has none for Path of Exile 2: its `Bosses.lua` and
  `BossSkills.lua` are leftovers of Path of Exile 1. poe2db.tw has the data and
  no documented API, and scraping is ruled out. So there is no boss lookup and
  no way to say whether a build can beat a boss. The configuration has only the
  generic boss.
- **A campaign route.** PoB has the permanent campaign rewards and every area
  with its act and level, and `lookup` gives those. It has no route, no order to
  do things in, and no gems, gold or vendor items. The wiki and poe2db have web
  pages and no API.
- **A character from the account.** GGG's OAuth API can read a character's
  equipment and passives, but it needs a client id, and GGG says it is not
  processing new applications. The Path of Exile 2 stash cannot be read at all.
  The `POESESSID` cookie is a full login and is never used. Until then a build
  comes in as a link to a PoB code.
- **Prices from more than poe.ninja.** poe2scout has no usable API. GGG's
  currency exchange API gives only hourly ratios between pairs of items, so a
  price would have to be worked out from them. GGG's trade API has live listings
  and strict rate limits. poe.ninja only indexes the current league, so Standard
  has almost no prices.

## Left out on purpose

- **The party tab** of PoB. It is left for a later version.
- **The rules of the game.** mcp-poe-2 leaves them to PoB and checks only that a
  name exists and a value has the right shape. So PoB decides what a change
  does: it adds a socket to an item without looking at the base, and it does not
  say whether a skill may take a support gem. Where PoB would stay silent about
  something it did not do, such as a node out of reach, mcp-poe-2 makes it an
  error.
- **PoB codes.** No tool takes or returns one. mcp-poe-2 writes only to files,
  never to an `https://` link, and a link has to give the code and nothing else.

## What `optimize` does not do

- **Free passive points.** It moves the points a build has spent and never takes
  a new one, so a build with points left (or points freed by a move to the
  latest tree) keeps them. The assistant spends those first, with `report` and
  `modify`, and `optimize` then refines.
- **Rare items.** Their mods are too many to walk. The assistant can build one
  with `lookup` and `modify`.
- **Combined moves.** It is a hill climb, so it does not find a change that
  needs two moves that are each worse alone, such as a node and a gem that only
  work together. It only drops the ends of branches of the passive tree.
- **Legal suggestions.** PoB calculates a support gem and does not say whether
  the game lets the skill take it. The lineage supports are the ones to check
  with `lookup`.
- **Big builds inside the default limits.** On a build of level 99 a calculation
  costs 6 to 8 ms. Searching one kind of change to its end took 27 seconds for
  passive nodes, 35 for uniques and 51 for support gems, and all three together
  were not done after 5 minutes. So the default limits, 5000 calculations and 30
  seconds, often end a search before it can say `nothing_better`. Ask for one
  kind of change or some slots at a time, or raise `optimize_evaluations` and
  `optimize_seconds`. A limit is only checked between rounds, so it can be
  passed by one round.
- **Prices it cannot find.** With a price limit, a unique with no poe.ninja
  price is left out.
- **The configuration, level, class and main skill.** It never changes them.
- **A second answer** that trades some of the stat for a looser constraint. Ask
  again with another limit.

## Older builds

- **Moving to the latest tree loses points.** `modify` can move a build to the
  latest passive tree, and it keeps the nodes that tree still has and drops the
  rest, as PoB does. A build made on tree `0_4` kept 51 of its 143 passive
  points on `1_0`. The free points are not spent again, and `optimize` does not
  spend them either (see "Free passive points" above).
- **The ascendancy has to be chosen again.** The moved build keeps the name of
  its old ascendancy even when the latest tree has no nodes for it, as with
  `Abyssal Lich` and `Lich`. `modify` with the new name fixes it.

## What was not checked

- **That PoB's numbers equal the game's.** The test build's damage was not
  compared with the author's own PoB.
- **Which mechanics PoB cannot calculate.** A community note says that
  energy-meta triggers are among them.
- **Flask and charm effects.** `modify` puts them in switched off and can switch
  them on, but a unique one changed no number in the test. It may be how PoB
  works, and the game is new.
- **Stages and mines.** `modify` takes them, and no skill in this PoB version
  showed them, so they are not shown to work.
- **Jewels in item sockets.** The sockets of passive nodes are tested, and the
  ones some items have (`Weapon 1 Jewel Socket 1`) are not.
- **The price limit against live prices.** Its tests use made-up prices.

## What PoB does not calculate

- **Some summons.** For these gems `calc` has no `Minion.<stat>`, because PoB
  models only what they do to the player, if anything: Beetle Swarm, Bone, Pain
  and Soul Offering, Dead Ringer, Demon Magus, Keeper of the Flame, Lightless
  Stalker, Manifest Weapon, Mist Raven, Raise Husk, Skittering Stone, Skyfall,
  Soul Crystal, Spirit Vessel, Summon Squire, Verisium Manifestations and
  Werewolf Pack. The list came from asking PoB about every gem that summons, so
  a new patch can change it, and Manifest Weapon may only make a minion when a
  weapon is equipped, which was not tried.
- **A secondary ascendancy.** PoB 0.26 has none in its latest tree.
- **The ascendancy `Abyssal Lich`.** A build made on an older tree can name it,
  and PoB's latest tree lists it with no nodes next to `Lich`. `lookup` shows it
  as it is.

## Search and prices

- **Spelling.** The search forgives missing letters, and does not forgive a
  wrong or swapped one: `hienkora` finds nothing. The assistant tries another
  spelling.
- **Rare and magic items have no price**, so the cost of a build is a floor.
- **A price is for a name, a base type and a corruption state.** A price from
  few trades or listings is called thin in the answer.
- **Prices can be up to two hours old.** poe.ninja refreshes about hourly, and
  mcp-poe-2 keeps a list for an hour.

## How it runs

- **One build at a time.** PoB keeps one build, so the tools take turns.
- **x86_64 Linux only.** The releases have no aarch64 build, because the static
  binary does not link there yet. The cryptography for asking poe.ninja is
  graviola, a pure Rust provider that runs on x86_64 and aarch64, so the code
  itself is not what stops an arm build.
