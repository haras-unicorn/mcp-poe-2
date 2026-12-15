# mcp-poe-2

mcp-poe-2 is an [MCP](https://modelcontextprotocol.io) server that lets an AI
assistant work on Path of Exile 2 builds with real numbers. It runs Path of
Building (PoB), the community's calculator, inside itself, headless, and puts
its calculations and game data behind a few tools.

The rule behind everything here is that game facts and numbers come from tools,
never from the memory of the assistant. A claim that no tool can back up is
marked as an assumption.

## What it can do

- Look at a build, calculate it, and compare two builds.
- Change a build and write it back, or start a new one.
- Say which passive nodes would add the most.
- Search for changes that raise one stat while others hold.
- Search the game data: gems, passive nodes, unique items, runes, bases, mods,
  ascendancies, minions, campaign bonuses and areas.
- Price items, and a whole build, on poe.ninja.

A build is named by a link, a `file://` or `https://` URL. The assistant never
has to write out a PoB code.

## Where to read next

- [Installation](installation.md): get it running and connect a client.
- [Configuration](config.md): the settings.
- [Tools](tools.md): what each tool does and how its answers read.
- [Sources](sources.md): where the data comes from.
- [Limitations](limitations.md): what mcp-poe-2 does not do, and why.
