{ inputs, self, ... }:

{
  self.overlays.overlays.mcp-poe-2 = {
    flake = true;

    value =
      final: _prev:
      let
        lib = final.lib;

        cratePath = "src/crates/mcp-poe-2";

        cargoToml = builtins.fromTOML (
          builtins.readFile "${self}/${cratePath}/Cargo.toml"
        );

        workspaceToml = builtins.fromTOML (builtins.readFile "${self}/Cargo.toml");

        description = workspaceToml.workspace.package.description;

        staticTarget = "${final.stdenv.hostPlatform.parsed.cpu.name}-unknown-linux-musl";

        rust = final.harasPackages.rust.mkRustToolchain {
          rustOverlay = inputs.haraspkgs.inputs.rust-overlay;
          targets = [ staticTarget ];
          components = [
            "rustfmt"
            "clippy"
            "rust-analyzer"
            "rust-src"
          ];
        };

        baseCraneLib = final.harasPackages.rust.mkCraneLib {
          crane = inputs.haraspkgs.inputs.crane;
          toolchain = rust;
        };

        # NOTE: crane's source filter keeps only what cargo needs and drops
        # everything else. The Lua files that the engine embeds in the binary
        # and the fixtures that the tests read are not something cargo knows
        # about.
        craneLib = baseCraneLib // {
          cleanCargoSource =
            src:
            lib.cleanSourceWith {
              inherit src;
              filter =
                path: type:
                (baseCraneLib.filterCargoSources path type)
                || (lib.hasSuffix ".lua" path)
                || (lib.hasInfix "/${cratePath}/tests/" path);
              name = "source";
            };
        };

        vendor = craneLib.vendorCargoDeps {
          src = craneLib.cleanCargoSource self;
        };

        # NOTE: what a headless PoB reads, which is its Lua code and data and
        # a few small files, packed to go into the binary. The images that are
        # most of its size are left out, and so is the tooling that exports
        # the game data, which PoB does not use when it calculates.
        pob =
          final.runCommand "mcp-poe-2-pob.tar.gz"
            {
              nativeBuildInputs = [
                final.findutils
                final.gnutar
                final.gzip
              ];
            }
            ''
              cd ${inputs.pob-poe2}
              find src runtime/lua manifest.xml -type f \
                \( -name '*.lua' -o -name '*.json' -o -name '*.txt' \
                   -o -name manifest.xml \) \
                -not -path 'src/Export/*' | sort > "$TMPDIR/files"
              tar --create --files-from="$TMPDIR/files" \
                --mtime=@0 --owner=0 --group=0 --numeric-owner \
                | gzip --best --no-name > "$out"
            '';

        # NOTE: the LuaJIT that `mlua` links has to be built against musl to
        # end up in a static binary, and `pkgsStatic` is nixpkgs' musl
        staticLuajit = lib.getLib final.pkgsStatic.luajit;

        compiled = final.harasPackages.rust.mkRustPackage {
          inherit craneLib;
          src = self;
          pname = cargoToml.package.name;
          version = cargoToml.package.version;
          crate = cargoToml.package.name;
          env = {
            # NOTE: the compiler reads the archive and puts it in the binary
            MCP_POE_2_POB_ARCHIVE = "${pob}";
            CARGO_BUILD_TARGET = staticTarget;
            CARGO_BUILD_RUSTFLAGS = "-C target-feature=+crt-static";
            # NOTE: `mlua-sys` takes these in place of `pkg-config`, which
            # would find the LuaJIT of the build machine and not the musl one
            LUA_LIB = "${staticLuajit}/lib";
            LUA_LIB_NAME = "luajit-5.1";
            LUA_LINK = "static";
          };
          meta.description = description;
        };

        # NOTE: the binary has the files of PoB inside and needs nothing
        # wrapped around it. PoB is MIT licensed on the condition that its
        # notice goes with every copy, and the notice also covers the libraries
        # that PoB bundles, so it is installed next to the license of mcp-poe-2.
        package = compiled.unwrapped.overrideAttrs (old: {
          postInstall = (old.postInstall or "") + ''
            install -Dm644 ${self}/LICENSE.md \
              $out/share/licenses/mcp-poe-2/LICENSE.md
            install -Dm644 ${inputs.pob-poe2}/LICENSE.md \
              $out/share/licenses/mcp-poe-2/PathOfBuilding-LICENSE.md
          '';
          meta = (old.meta or { }) // {
            inherit description;
            mainProgram = "mcp-poe-2";
          };
        });
      in
      {
        # NOTE: the names are prefixed because overlay attributes are composed
        # un-namespaced and could shadow nixpkgs attributes
        mcp-poe-2-toolchain = rust;
        mcp-poe-2-vendor = vendor;
        mcp-poe-2-pob = pob;
        mcp-poe-2 = package;

        # NOTE: haraspkgs derives packages and apps from the overlay names, so
        # this is how a flake gets a default package and a default app
        default = package;
      };
  };
}
