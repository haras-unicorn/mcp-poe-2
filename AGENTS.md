# mcp-poe-2

A repository of Path of Exile 2 builds, planned together with an AI assistant. A
build goes from an idea to a guide with the key points of the game, the gear per
stage and the cost in time and currency. The human is not a mechanics expert and
wants to understand each build without experimenting much.

The assistant gets its numbers and facts from `mcp-poe-2`, an MCP server in this
repository. It runs Path of Building (PoB), the community's calculator,
headless, and puts its calculations and game data behind a few tools.

## Structure

- `src/crates/mcp-poe-2-pob/`: the files of PoB packed for the binary. Its
  `build.rs` makes a Brotli blob of an archive, and a published crate has that
  blob inside.
- `src/crates/mcp-poe-2/`: the main crate, a library and a binary that uses it.
  - The library is the server. `engine` runs PoB in an embedded LuaJIT through
    `mlua`, and the Lua files in `engine/api/` are the one place that knows what
    PoB's own tables look like. They list data, save a build and make the
    changes to it, one file for each kind of work, and the ranking is done in
    Rust. The engine loads them in the order `engine.rs` lists, and what they
    share goes through the `lib` table that each starts with. `tools` is what
    each MCP tool does, as plain functions over the engine, with a file for each
    tool and one each for the requests and the answers, and `server` is the only
    module that knows MCP. `refs` reads and writes the places builds are kept,
    and `pages` caches what tools calculated and cuts long answers into pages.
    `ninja` is the only module that knows poe.ninja. `search` ranks what every
    tool searches, with `nucleo-matcher`. `optimize` is the search for a better
    build: Rust picks the moves and Lua only calculates them (`passive_moves`,
    `unique_moves` and `try` in `engine/api/optimize.lua`), and it never writes
    a build. `code`, `stats`, `report`, `prices`, `model` and `settings` are the
    plain logic and types around them. `source` serves the files of PoB,
    `console` captures what PoB prints, and `utf8` stands in for the `lua-utf8`
    C library that PoB asks for.
  - The binary is `main.rs` with `args.rs`, `config.rs`, `log.rs` and `run.rs`.
  - `tests/` has the tests that start a real PoB, and the server over the
    protocol. `tests/fixtures/` has a build that PoB itself saved.
- `src/nix/`: all the Nix, each file is a haraspkgs flake module. `dev.nix` is
  the dev shell with its checks, formatters, generated files and workflows, and
  it also has the flake's systems and the mdbook package. `packages.nix` has the
  toolchain, the vendored dependencies and the package.
- `docs/`: the mdbook, for the people who use mcp-poe-2: installation,
  configuration, tools, sources and limitations. What mcp-poe-2 does not do, and
  why, goes in `limitations.md`, and a finding about a source goes in
  `sources.md`.
- Scratch directories are named `result*`, which Nix's `.gitignore` template
  already ignores.

## Development

Enter the dev shell with direnv or `nix develop`.

- format: `dev format`
- check: `dev check`. It runs clippy, the tests, spelling, Markdown, Nix and
  formatting, and the generated files. The same checks are in `nix flake check`.
- check Markdown links: `dev check-links` (separate because it needs the
  network)
- try the server by hand: `mcpc-mcp-poe-2`, a wrapper around the command line
  MCP client [mcpc](https://github.com/apify/mcpc) that builds the server from
  the checkout first, for example
  `mcpc-mcp-poe-2 tools-call prices query:=mirror`. It keeps a session named
  `@mcp-poe-2` (and writes `result-mcpc.json`), which runs the binary it started
  with, so `mcpc-mcp-poe-2 restart` picks up a change and `mcpc-mcp-poe-2 close`
  ends it. The server needs the system's certificates, which the nix MCP sandbox
  does not have.
- the `optimized` test keeps the answer of the search for a build in
  `tests/fixtures/*.optimized.json` and compares it. It takes about two minutes.
  When a change to the search or to PoB moves the answer on purpose,
  `cargo test --test optimized` with `MCP_POE_2_UPDATE_SNAPSHOT=1` writes the
  new one.
- plain `cargo` commands work for something more specific, for example
  `cargo test <name>`. The binary has the files of PoB inside. `mcp-poe-2-pob`
  makes them from the archive that `MCP_POE_2_POB_ARCHIVE` points at, which the
  shell and the checks set, and without it the build stops. `dev vendor` packs
  them for publishing, see `docs/src/installation.md`.

The nix MCP sandbox has no network. Locking or updating flake inputs, and
locking new Cargo dependencies, is done by the human on the host. Cargo works
offline from the vendored dependencies, which are built from the tracked source,
so after a change to the dependencies the files have to be added to git and the
shell entered again.

## Generated files

The shell is declared in `src/nix/dev.nix`. It generates `.gitignore`,
`.gitattributes`, `.envrc`, `LICENSE.md`, `CODE_OF_CONDUCT.md`,
`CONTRIBUTING.md`, `.release-plz.toml`, `.github/workflows/*.yaml` and
`.cargo/config.toml` when it starts, so edit the declaration and not those
files. `.cargo/config.toml` is a link to the vendored Cargo dependencies.
`flake.lock` and `Cargo.lock` are changed with `nix` and `cargo`. The JSON
Schema of the configuration, `docs/src/config.schema.json`, comes from the
binary: `dev schema` writes it and the `schema` check compares it.

The repository has no `rustfmt.toml`. The `rustfmt` in the shell is a wrapper
that has the settings, and `dev format` and rust-analyzer run it. `cargo fmt`
does not: cargo puts the toolchain's own `rustfmt` first, which does not know
the settings and reformats everything with four spaces. Use `dev format`.

## Releases

[release-plz](https://release-plz.dev) makes the releases, and it is configured
in `.release-plz.toml`. On every push to `main`, the `release` workflow tags and
releases a version that is not tagged yet, and opens or updates a pull request
that bumps the version and the `CHANGELOG.md` from the commits since the last
tag. Merging that pull request makes the next release. Versions come from git
tags (`v<version>`) and both crates are published to crates.io. `mcp-poe-2` and
`mcp-poe-2-pob` are one version group: they share the version, and the tag, the
GitHub release and the changelog are `mcp-poe-2`'s. Before it publishes, the
workflow makes the files of PoB that `mcp-poe-2-pob` carries with `dev vendor`,
and removes the link to the vendored dependencies, because `cargo publish` does
not run with crates.io replaced. When a tag is pushed, the `build` workflow
builds the static binary with Nix on each system and uploads it with its
checksum to the release.

The `release` workflow needs the repository secrets `CARGO_REGISTRY_TOKEN`, a
crates.io token that can publish, and `RELEASE_PLZ_TOKEN`, a personal access
token that can write contents and pull requests. The `GITHUB_TOKEN` is not used
for it, because what that makes does not start the `check` and `build`
workflows.

## Conventions

- Standard output is the protocol, so nothing but the MCP server writes to it
  while serving. PoB prints a lot, and `Console` takes that over. Logs are JSON
  on standard error.
- PoB never touches the real file system. It opens its files by relative paths
  with `io.open`, `loadfile`, `dofile` and `require`, and `engine/vfs.lua`
  replaces those four with ones that ask a `Source`. PoB only reads, so
  everything is read-only, and the engine does not care where the process is.
  The files come from an archive inside the binary, and the `pob_src` setting
  swaps it for a checkout of PoB.
- No tool takes a PoB code as an argument, and none returns one. A build is a
  ref, a `file://` or `https://` URL that `refs` reads and writes, so an AI
  never has to write a code out. An answer that can be long takes a `page`, and
  `pages` caches what was calculated so the next page is a slice. See
  `docs/src/tools.md`.
- Every search goes through `search`, and a thing that can be searched
  implements `Searchable` there. The Lua side lists in an order that does not
  change between runs, because the order decides ties.
- The library asks for an HTTP client and does not pick the TLS. The binary
  does, in `run.rs`: rustls with graviola and the system's certificates. Tests
  that need a client install the same provider and talk to a wiremock server.
- Errors are `anyhow` everywhere, library included, and not `thiserror` types.
  Nothing matches on the kind of an error: it ends up as text for the AI that
  asked.
- The package is a static musl binary. `mlua` does not bundle LuaJIT, so
  `src/nix/packages.nix` points it at the musl build in `pkgsStatic` through
  `LUA_LIB`, `LUA_LIB_NAME` and `LUA_LINK`. The dev shell and the checks, `test`
  and `lint`, link the dynamic LuaJIT of the shell through `pkg-config` instead.
  That stays on purpose, because tests need no musl target, and the code is the
  same.

## Game data

- The game data and the calculation engine are Path of Building for PoE 2,
  pinned as the `pob-poe2` flake input. One tag is one game patch.
- The PoE 2 releases are the `v0.*` tags. The `v2.*` tags in that repository are
  Path of Exile 1 leftovers from the fork, so never pin one.
- Game facts and numbers come from tools, never from model memory. When no tool
  can back up a claim, say it is an assumption.
- Nothing about the game is written by hand in this repository: no data files,
  no tables, no routes. PoB is the one source of game data, read from its packed
  files. What PoB does not have, such as prices and the account, is fetched live
  from the service that owns it and comes with its source and time. A fact that
  no source has is left out and not written in.
- A build made for an older passive tree is calculated on that tree. The tools
  report the tree version and warn when it is not the latest.
