# Installation

mcp-poe-2 is one binary. It has Path of Building for Path of Exile 2 inside,
which is the game data and the calculation engine, so it needs nothing else to
run. The releases are built for x86_64 Linux only.

## Running it

```sh
mcp-poe-2
```

serves MCP on standard input and output, which is how MCP clients start a
server. Starting takes a second or two, because PoB loads its whole tree and
game data. Point your client at the binary. In the usual MCP client
configuration that is:

```json
{
  "mcpServers": {
    "mcp-poe-2": { "command": "mcp-poe-2" }
  }
}
```

Add `"args": ["--config", "/path/to/mcp-poe-2.toml"]` to read a configuration
file that is not `mcp-poe-2.toml` in the current directory. See
[Configuration](config.md).

Two commands do not serve: `mcp-poe-2 config` prints the configuration the
server would run with, and `mcp-poe-2 schema` prints the JSON Schema of the
configuration.

The server asks poe.ninja for prices and reads builds from `https://` links, and
it trusts the certificates of the system for that. Where the system has none in
the usual place, point `SSL_CERT_FILE` or `SSL_CERT_DIR` at them.

## With Nix

The flake in the repository has the package, a static binary:

```sh
nix build
nix run
```

## Building it yourself

`mlua` does not bundle LuaJIT, so the build needs LuaJIT with its development
files, and `pkg-config` to find them. Then `cargo build --release` works, with
the files of Path of Building to embed. The binary gets them in one of two ways.

### From a published crate

A published `mcp-poe-2-pob` crate has the files inside, so with nothing set the
build uses them. Installing from crates.io needs no archive and no Nix, only
LuaJIT and `pkg-config`:

```sh
cargo install mcp-poe-2
```

### From the repository

The repository does not hold the files of PoB. The build reads an archive whose
path is in the environment variable `MCP_POE_2_POB_ARCHIVE`, and stops with an
error when it is not set. The archive is a gzipped tar of what a headless PoB
reads: the Lua code and the data under `src` and `runtime/lua`, and
`manifest.xml`. It leaves out the images, which are most of the size, and
`src/Export`, the tooling that exports the game data.

Take the tag that the flake pins as `pob-poe2` in `flake.nix`. The PoE 2
releases are the `v0.*` tags, and the `v2.*` ones are Path of Exile 1 leftovers.
Then, with GNU `tar`:

```sh
git clone --depth 1 --branch v0.26.0 \
  https://github.com/PathOfBuildingCommunity/PathOfBuilding-PoE2 pob
cd pob
find src runtime/lua manifest.xml -type f \
  \( -name '*.lua' -o -name '*.json' -o -name '*.txt' -o -name manifest.xml \) \
  -not -path 'src/Export/*' | sort \
  | tar --create --files-from=- --mtime=@0 --owner=0 --group=0 --numeric-owner \
  | gzip --best --no-name > mcp-poe-2-pob.tar.gz
export MCP_POE_2_POB_ARCHIVE="$PWD/mcp-poe-2-pob.tar.gz"
```

The path has to be absolute. The `find` line is the same as the `mcp-poe-2-pob`
package in `src/nix/packages.nix`, and the two have to stay equal.

To publish the crate, `dev vendor` makes the blob that goes inside it. crates.io
takes at most 10 MiB per crate, and the blob has to fit in that, so it is Brotli
and not gzip. `dev vendor` fails when the blob is over the limit.

## Another version of PoB

To try another PoB without a build, point the `pob_src` setting, or
`MCP_POE_2__POB_SRC`, at a checkout of it.
