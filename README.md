# mcp-poe-2

An MCP server that lets an AI assistant work on Path of Exile 2 builds with real
numbers. It runs Path of Building, the community's calculator, inside itself, so
damage, life and resistances come from its calculation and not from guesses.

With it an assistant can look at a build, calculate and compare builds, change
one and write it back, say which passive nodes would add the most, search for
changes that raise one stat while others hold, look up gems, nodes, uniques,
runes and mods, and price items and whole builds on poe.ninja.

A build is a `file://` or `https://` link to a PoB code, so the assistant never
writes a code out.

```sh
mcp-poe-2
```

serves MCP on standard input and output. Point an MCP client at the binary:

```json
{ "mcpServers": { "mcp-poe-2": { "command": "mcp-poe-2" } } }
```

Read more in [the docs](https://haras-unicorn.github.io/mcp-poe-2/). To work on
mcp-poe-2 itself, see [CONTRIBUTING.md](CONTRIBUTING.md).
