{ self, ... }:

let
  # NOTE: no aarch64-linux. The static musl build fails to link there, because
  # LuaJIT asks for `__clear_cache` and nothing in the musl toolchain has it.
  # Linking libgcc might fix it, but only an arm runner can tell, and nobody has
  # asked for arm yet
  systems = [ "x86_64-linux" ];

  # NOTE: the GitHub runner that builds for each system, which is the only
  # place that has to know about a new system besides the list above
  runners = {
    x86_64-linux = "ubuntu-latest";
  };

  runnerOf =
    system:
    runners.${system} or (builtins.throw "there is no GitHub runner for ${system}");
in
{
  inherit systems;

  self.overlays.namespace = "mcpPoe2Packages";

  self.overlays.overlays.mcp-poe-2-docs = {
    flake = true;

    value = final: _prev: {
      mcp-poe-2-docs = final.harasPackages.mkMdbook {
        name = "mcp-poe-2-docs";
        src = self;
      };
    };
  };

  self.devShells.default = {
    flake = true;

    value =
      {
        config,
        lib,
        pkgs,
        self,
        ...
      }:
      let
        system = pkgs.stdenv.hostPlatform.system;

        rust = self.packages.${system}.mcp-poe-2-toolchain;

        vendor = self.packages.${system}.mcp-poe-2-vendor;

        pob = pkgs.mcpPoe2Packages.mcp-poe-2-pob;

        # NOTE: what crates.io takes for one crate, which is a limit of theirs
        # and not ours: 10 MiB
        crateSizeLimit = 10485760;

        # NOTE: only the Nix build sandbox needs this, and it is the only place
        # where the home is not writable. The shell already has the generated
        # link in `.cargo`, and there cargo keeps using the cache in the home. A
        # clean copy of the repository has no generated link.
        cargoSetup = ''
          export MCP_POE_2_POB_ARCHIVE=${pob}
          if [ ! -w "$HOME" ]; then
            export CARGO_HOME="$PWD/target/cargo-home"
            mkdir -p "$CARGO_HOME" .cargo
            ln -sf ${vendor}/config.toml .cargo/config.toml
          fi
        '';

        yaml = pkgs.formats.yaml { };

        toml = pkgs.formats.toml { };

        json = pkgs.formats.json { };

        prettierConfig = yaml.generate "prettier.yaml" {
          printWidth = 80;
          tabWidth = 2;
          useTabs = false;
          trailingComma = "all";
          endOfLine = "lf";
          proseWrap = "always";
        };

        cspellConfig = yaml.generate "cspell.yaml" {
          useGitignore = true;
          version = "0.2";
          language = "en";
          ignorePaths = [
            "docs/src/config.schema.json"
            "flake.nix"
            "src/crates/mcp-poe-2/tests/fixtures"
            "Cargo.lock"
            "CHANGELOG.md"
          ];
          words = [
            "ascendancies"
            "ascendancy"
            "atziri"
            "atziri's"
            "attrset"
            "brotli"
            "bubblewrap"
            "mcp-poe-2"
            "bwrap"
            "cachix"
            "chakra"
            "chrono"
            "clearfell"
            "clippy"
            "chas"
            "clearfel"
            "codegen"
            "cspell"
            "currencyexchange"
            "datamined"
            "deadrabb"
            "diffutils"
            "direnv"
            "dkjson"
            "dtolnay"
            "dofile"
            "dotenv"
            "envrc"
            "éllo"
            "exilado"
            "fieldless"
            "flate"
            "graviola"
            "gsub"
            "guia"
            "haras"
            "haraspkgs"
            "héllo"
            "hienkora"
            "hinekora"
            "hinekora's"
            "hinekoras"
            "hinkora"
            "implicits"
            "jsonrpc"
            "kalandra"
            "langservers"
            "lgwin"
            "libluajit"
            "libz"
            "lich"
            "luajit"
            "luautf"
            "markdownignore"
            "markdownlint"
            "mcp"
            "mcpc"
            "mdbook"
            "mirr"
            "mlkem"
            "mobalytics"
            "mlua"
            "moka"
            "nixfmt"
            "nixos"
            "nixpak"
            "nixpkgs"
            "nucleo"
            "nushell"
            "olléh"
            "pathofexile"
            "pgid"
            "pkce"
            "pkgs"
            "plz"
            "pname"
            "pobb"
            "proficienc"
            "poe2db"
            "poe2scout"
            "poe2wiki"
            "poecdn"
            "POESESSID"
            "reqwest"
            "rmcp"
            "runeseeker's"
            "rustc"
            "rustflags"
            "rustfmt"
            "rustls"
            "schemars"
            "sergeyklay"
            "serde"
            "skyfall"
            "sparkline"
            "sprk"
            "splendour"
            "stdenv"
            "stylua"
            "taplo"
            "thiserror"
            "tokio"
            "treefmt"
            "tunables"
            "unpadded"
            "verisium"
            "wilk"
            "wraeclast"
            "zahduk"
            "zlib"
            "loadstring"
            "findutils"
            "gnutar"
          ];
        };

        markdownlintConfig = json.generate "markdownlint.json" {
          "$schema" =
            "https://raw.githubusercontent.com/DavidAnson/markdownlint/main/schema/markdownlint-config-schema.json";
          first-line-heading = false;
          fenced-code-language = false;
          line-length.tables = false;
        };

        markdownLinkCheckConfig = json.generate "markdown-link-check.json" {
          ignorePatterns = [
            { pattern = "^#"; }
            { pattern = "^https://localhost"; }
            { pattern = "^http://localhost"; }
            { pattern = "^https://haras-unicorn.github.io/mcp-poe-2"; }
            { pattern = "^https://github.com/haras-unicorn/mcp-poe-2"; }
          ];
        };

        helixServers = lib.mapAttrs (
          _: server:
          {
            inherit (server) command;
          }
          // lib.optionalAttrs (server.arguments != [ ]) {
            args = server.arguments;
          }
          // lib.optionalAttrs (server.config != { }) {
            inherit (server) config;
          }
        ) config.languages.servers;

        helixLanguages = lib.mapAttrsToList (
          name: language:
          {
            inherit name;
            auto-format = language.auto-format;
          }
          // lib.optionalAttrs (language.servers != [ ]) {
            language-servers = language.servers;
          }
          // lib.optionalAttrs (language.formatter != null) {
            formatter = {
              inherit (language.formatter) command;
            }
            // lib.optionalAttrs (language.formatter.arguments != [ ]) {
              args = language.formatter.arguments;
            };
          }
        ) config.languages.languages;

        helixLanguagesToml = toml.generate "languages.toml" (
          lib.optionalAttrs (helixServers != { }) {
            language-server = helixServers;
          }
          // lib.optionalAttrs (helixLanguages != [ ]) {
            language = helixLanguages;
          }
        );

        nixfmtWrapped = pkgs.harasPackages.makeBubblewrapWrapper {
          name = "nixfmt";
          package = pkgs.nixfmt;
        };

        prettierWrapped = pkgs.harasPackages.makeBubblewrapWrapper {
          name = "prettier";
          package = pkgs.prettier;
        };

        styluaWrapped = pkgs.harasPackages.makeBubblewrapWrapper {
          name = "stylua";
          package = pkgs.stylua;
        };

        taploWrapped = pkgs.harasPackages.makeBubblewrapWrapper {
          name = "taplo";
          package = pkgs.taplo;
        };

        rustfmtConfig = toml.generate "rustfmt.toml" {
          max_width = 80;
          tab_spaces = 2;
        };

        # NOTE: `cargo fmt` and rust-analyzer both run the `rustfmt` they find
        # on the path, so wrapping it gives them the settings at the root
        # without a file in the repository
        rustfmtWrapped = pkgs.harasPackages.makeBubblewrapWrapper {
          name = "rustfmt";
          package = rust.overrideAttrs ({ meta.mainProgram = "rustfmt"; });
          files = {
            "rustfmt.toml" = {
              mode = "ro";
              source = rustfmtConfig;
            };
          };
        };

        cspellWrapped = pkgs.harasPackages.makeBubblewrapWrapper {
          name = "cspell";
          package = pkgs.cspell;
        };

        hxWrapped = pkgs.harasPackages.makeBubblewrapWrapper {
          name = "hx";
          package = pkgs.helix;
          # NOTE: an editor stops when it reads the terminal from another process
          # group
          nixpakModule.bubblewrap.sharePgid = true;
          files = {
            "~/.cache/helix" = {
              mode = "rw";
            };
            ".helix/languages.toml" = {
              mode = "ro";
              source = helixLanguagesToml;
            };
          };
        };

        # NOTE: what linking the server takes, which is a C compiler, and the
        # LuaJIT that mlua embeds, found through pkg-config
        linking = [
          pkgs.stdenv.cc
          pkgs.pkg-config
          pkgs.luajit
        ];

        # NOTE: `mcpc` connects to a server through an entry of a config file
        # and cannot take a command, so the wrapper writes that file at the
        # root of the repository, under a name that starts with `result` so
        # git ignores it. The entry runs the built binary and not `cargo run`,
        # because `mcpc` starts the server with a few variables of the
        # environment only, and cargo needs the ones of this shell (the path
        # of pkg-config for LuaJIT, for one) to build. So the wrapper builds,
        # where the shell's environment is, and the session only runs the
        # result. `mcpc-mcp-poe-2 restart` builds again and starts the new binary.
        mcpcMcpPoe2 = pkgs.harasPackages.writeNushellApplication {
          name = "mcpc-mcp-poe-2";
          environment.MCP_POE_2_POB_ARCHIVE = "${pob}";
          runtimeInputs = [
            pkgs.mcpc
            pkgs.harasPackages.flake-root
            rust
          ]
          ++ linking;
          text = ''
            def --wrapped main [...arguments: string] {
              let session = "@mcp-poe-2"
              let command = ($arguments | get 0? | default "")
              if $command in ["restart" "close"] {
                ^mcpc $command $session
                return
              }

              let root = (^flake-root | str trim)
              let config = $"($root)/result-mcpc.json"
              cd $root

              let target = (
                ^cargo metadata --format-version 1 --no-deps
                | from json
                | get target_directory
              )

              {
                mcpServers: {
                  mcp-poe-2: {
                    command: $"($target)/debug/mcp-poe-2"
                    args: []
                  }
                }
              } | save --force $config

              print -e "Checking mcp-poe-2 connection..."
              if (^mcpc $session ping | complete).exit_code != 0 {
                print -e "Building mcp-poe-2..."
                ^cargo build --bin mcp-poe-2
                print -e "Connecting to mcp-poe-2..."
                ^mcpc connect $"($config):mcp-poe-2" $session
              }

              ^mcpc $session ...$arguments
            }
          '';
        };

        external = [
          pkgs.nil
          pkgs.fd
          pkgs.mdbook
          pkgs.jq
          pkgs.git
          pkgs.yaml-language-server
          pkgs.vscode-langservers-extracted
          pkgs.markdownlint-cli
          pkgs.markdown-link-check
          pkgs.marksman
          pkgs.cargo-edit
          pkgs.mcpc
        ];
      in
      {
        name = "mcp-poe-2-dev-shell";

        env = {
          # NOTE: the PoB files that go into the binary, as an archive, which
          # the compiler reads. One tag of PoB is one game patch. To try
          # another one, point `MCP_POE_2__POB_SRC` at a checkout of it.
          MCP_POE_2_POB_ARCHIVE = "${pob}";
        };

        nativeBuildInputs = linking;

        packages = [
          rust
          # NOTE: both the toolchain and the wrapper have a `rustfmt`, and the
          # first on the path wins, so the wrapper that has the settings is first
          rustfmtWrapped
          nixfmtWrapped
          prettierWrapped
          styluaWrapped
          taploWrapped
          cspellWrapped
          hxWrapped
          mcpcMcpPoe2
        ]
        ++ linking
        ++ external;

        bwrap.files = {
          "cspell.yaml".source = cspellConfig;
        };

        git = {
          enable = true;
          ignore = {
            templates = [
              "Nix"
              "Rust"
            ];
            patterns = ''
              # Repository

              .env
              docs/book
              src/crates/mcp-poe-2-pob/pob
            '';
          };
          attributes = ''
            * text=auto eol=lf
          '';
        };

        direnv = {
          enable = true;
          extra = "dotenv_if_exists .env";
        };

        nushell.enable = true;

        editorconfig = {
          enable = true;
          settings."*" = {
            end_of_line = "lf";
            charset = "utf-8";
            max_line_length = 80;
            indent_style = "space";
            indent_size = 2;
            tab_width = 2;
            insert_final_newline = true;
            trim_trailing_whitespace = true;
          };
        };

        languages = {
          servers = {
            nil.command = "nil";

            rust-analyzer = {
              command = "rust-analyzer";
              config = {
                inlayHints.bindingModeHints.enable = false;
                inlayHints.closingBraceHints.minLines = 10;
                inlayHints.closureReturnTypeHints.enable = "with_block";
                inlayHints.discriminantHints.enable = "fieldless";
                inlayHints.lifetimeElisionHints.enable = "skip_trivial";
                inlayHints.typeHints.hideClosureInitialization = false;
                procMacro.enable = true;
                cargo.features = "all";
                check.features = "all";
              };
            };

            taplo = {
              command = "taplo";
              arguments = [
                "lsp"
                "stdio"
              ];
            };

            yaml-language-server = {
              command = "yaml-language-server";
              arguments = [ "--stdio" ];
            };

            marksman = {
              command = "marksman";
              arguments = [ "server" ];
            };

            vscode-json-language-server = {
              command = "vscode-json-language-server";
              arguments = [ "--stdio" ];
              config = {
                provideFormatter = true;
                format.enable = true;
                json.validate.enable = true;
              };
            };
          };

          languages = {
            nix = {
              servers = [ "nil" ];
              formatter = {
                command = lib.getExe pkgs.nixfmt;
                arguments = [
                  "--width"
                  "80"
                  "--filename"
                  "%{buffer_name}"
                ];
              };
            };

            rust.servers = [ "rust-analyzer" ];

            lua.formatter = {
              command = lib.getExe pkgs.stylua;
              arguments = [
                "--indent-type"
                "Spaces"
                "--indent-width"
                "2"
                "--column-width"
                "80"
                "-"
              ];
            };

            toml.servers = [ "taplo" ];

            yaml = {
              servers = [ "yaml-language-server" ];
              formatter = {
                command = lib.getExe pkgs.prettier;
                arguments = [
                  "--config"
                  (builtins.toString prettierConfig)
                  "--parser"
                  "yaml"
                ];
              };
            };

            json = {
              servers = [ "vscode-json-language-server" ];
              formatter = {
                command = lib.getExe pkgs.prettier;
                arguments = [
                  "--config"
                  (builtins.toString prettierConfig)
                  "--parser"
                  "json"
                ];
              };
            };

            markdown = {
              servers = [ "marksman" ];
              formatter = {
                command = lib.getExe pkgs.prettier;
                arguments = [
                  "--config"
                  (builtins.toString prettierConfig)
                  "--parser"
                  "markdown"
                ];
              };
            };
          };
        };

        license = {
          enable = true;
          spdx = "MIT";
          path = "LICENSE.md";
          attrs = {
            "<year>" = "2026";
            "<copyright holders>" = "haras-unicorn";
          };
        };

        codeOfConduct.contributorCovenant = {
          enable = true;
          path = "CODE_OF_CONDUCT.md";
        };

        contributing = {
          enable = true;
          path = "CONTRIBUTING.md";
        };

        file.".cargo/config.toml".source = "${vendor}/config.toml";

        cli.commands = {
          schema = {
            description = "Regenerate the committed configuration schema.";
            packages = [
              rust
              prettierWrapped
            ]
            ++ linking;
            commands = ''
              cargo run --quiet --bin mcp-poe-2 -- schema \
                | prettier --config ${prettierConfig} --parser json \
                > docs/src/config.schema.json.new
              mv docs/src/config.schema.json.new docs/src/config.schema.json
            '';
          };

          vendor = {
            description = "Pack the PoB files into the mcp-poe-2-pob package.";
            packages = [
              rust
              pkgs.coreutils
            ]
            ++ linking;
            commands = ''
              MCP_POE_2_POB_VENDOR=1 cargo build --release --package mcp-poe-2-pob
              size="$(stat --format=%s src/crates/mcp-poe-2-pob/pob/pob.tar.br)"
              echo "the blob is $size bytes"
              test "$size" -lt ${builtins.toString crateSizeLimit}
            '';
          };

          docs = {
            description = "Build the documentation.";
            packages = [ pkgs.nix ];
            commands = ''nix build ".#mcp-poe-2-docs" --no-link --print-out-paths'';
          };

          check-links = {
            description = "Check Markdown links.";
            packages = [
              pkgs.fd
              pkgs.markdown-link-check
            ];
            commands = ''
              fd --glob '*.md' . -0 | xargs -0 -r markdown-link-check \
                --config ${markdownLinkCheckConfig} \
                --quiet
            '';
          };
        };

        workflows = {
          check = {
            on.pull_request = { };
            installable = null;
            steps = [
              { run = "nix flake check --show-trace --print-build-logs --keep-going"; }
            ];
          };

          docs = {
            on.push.branches = [ "main" ];
            permissions = {
              contents = "read";
              "id-token" = "write";
              pages = "write";
            };
            installable = ".#mcp-poe-2-docs";
            steps = [
              {
                uses = "actions/upload-pages-artifact@v3";
                "with".path = "./result";
              }
              { uses = "actions/deploy-pages@v4"; }
            ];
          };

          # NOTE: the token is a personal one and not the `GITHUB_TOKEN`, because
          # what the latter makes, the release pull request and the release,
          # does not start other workflows, and `check` and `build` have to
          # start
          release = {
            on.push.branches = [ "main" ];
            permissions = {
              contents = "write";
              "pull-requests" = "write";
            };
            installable = null;
            steps = [
              {
                # NOTE: the published `mcp-poe-2-pob` has the files of PoB inside,
                # which only the shell can make. The shell also links the
                # vendored dependencies as the source of crates.io, and
                # `cargo publish` refuses to run with that
                run = ''
                  nix develop --command dev vendor
                  rm .cargo/config.toml
                '';
              }
              {
                # NOTE: release-plz builds a package before it publishes it,
                # and `mlua` finds LuaJIT through `pkg-config`
                run = "sudo apt-get install --yes libluajit-5.1-dev pkg-config";
              }
              { uses = "dtolnay/rust-toolchain@stable"; }
              {
                uses = "release-plz/action@v0.5";
                env = {
                  GITHUB_TOKEN = "\${{ secrets.RELEASE_PLZ_TOKEN }}";
                  CARGO_REGISTRY_TOKEN = "\${{ secrets.CARGO_REGISTRY_TOKEN }}";
                };
              }
            ];
          };

          build = {
            on.push.tags = [ "v[0-9]+.*" ];
            permissions.contents = "write";
            matrix.os = builtins.map runnerOf systems;
            installable = ".#mcp-poe-2";
            steps = [
              {
                env.GH_TOKEN = "\${{ secrets.GITHUB_TOKEN }}";
                run = ''
                  asset="mcp-poe-2-$GITHUB_REF_NAME-$(uname -m)-linux"
                  tar --create --gzip --file "$asset.tar.gz" \
                    --directory result bin/mcp-poe-2 share/licenses
                  sha256sum "$asset.tar.gz" > "$asset.tar.gz.sha256"
                  gh release upload "$GITHUB_REF_NAME" \
                    "$asset.tar.gz" "$asset.tar.gz.sha256" --clobber
                '';
              }
            ];
          };
        };

        check.checks = {
          cspell = {
            packages = [ cspellWrapped ];
            commands = "cspell lint . --no-progress";
          };

          markdownlint = {
            packages = [ pkgs.markdownlint-cli ];
            commands = ''
              markdownlint --config ${markdownlintConfig} --ignore-path .gitignore --ignore CHANGELOG.md --ignore LICENSE.md .
            '';
          };

          lint = {
            packages = [ rust ] ++ linking;
            commands = ''
              ${cargoSetup}
              cargo clippy --all-targets -- -D warnings
            '';
          };

          test = {
            packages = [ rust ] ++ linking;
            commands = ''
              ${cargoSetup}
              cargo test
            '';
          };

          schema = {
            packages = [
              rust
              prettierWrapped
              pkgs.diffutils
            ]
            ++ linking;
            commands = ''
              ${cargoSetup}
              cargo run --quiet --bin mcp-poe-2 -- schema \
                | prettier --config ${prettierConfig} --parser json \
                | diff docs/src/config.schema.json -
            '';
          };

          nil = {
            packages = [
              pkgs.fd
              pkgs.nil
            ];
            commands = ''
              status=0
              output="$(fd --glob '*.nix' . -0 | xargs -0 -r nil diagnostics 2>&1)" || status=$?
              if [ -n "$output" ]; then
                printf '%s\n' "$output" >&2
                status=1
              fi
              test "$status" -eq 0
            '';
          };
        };

        format.formatters = {
          nixfmt = {
            packages = [ nixfmtWrapped ];
            command = "nixfmt";
            options = [
              "--width"
              "80"
            ];
            includes = [ "*.nix" ];
          };

          stylua = {
            packages = [ styluaWrapped ];
            command = "stylua";
            options = [
              "--indent-type"
              "Spaces"
              "--indent-width"
              "2"
              "--column-width"
              "80"
            ];
            includes = [ "*.lua" ];
          };

          taplo = {
            packages = [ taploWrapped ];
            command = "taplo";
            options = [ "format" ];
            includes = [ "*.toml" ];
          };

          rustfmt = {
            packages = [ rustfmtWrapped ];
            command = "rustfmt";
            options = [
              "--edition"
              "2024"
            ];
            includes = [ "*.rs" ];
          };

          prettier = {
            packages = [ prettierWrapped ];
            command = "prettier";
            options = [
              "--write"
              "--config"
              (builtins.toString prettierConfig)
            ];
            includes = [
              "*.json"
              "*.md"
              "*.yaml"
              "*.yml"
            ];
            excludes = [
              "flake.lock"
              "CHANGELOG.md"
              "LICENSE.md"
            ];
          };
        };
      };
  };
}
