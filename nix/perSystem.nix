{ inputs, ... }:
let
  perSystem =
    {
      inputs',
      lib,
      pkgs,
      self',
      ...
    }:
    let
      root = ../.;

      stableToolchain = inputs'.fenix.packages.stable.toolchain;
      crane = (inputs.crane.mkLib pkgs).overrideToolchain stableToolchain;

      nightlyToolchain = inputs'.fenix.packages.default.toolchain;
      craneNightly = (inputs.crane.mkLib pkgs).overrideToolchain nightlyToolchain;

      src = crane.cleanCargoSource root;

      baseArgs = {
        inherit src;
        strictDeps = true;
        cargoBuildExtraArgs = "--all-features";
      };

      # Build only dependencies.
      cargoArtifacts = crane.buildDepsOnly baseArgs;

      args = baseArgs // {
        inherit cargoArtifacts;
        src = lib.fileset.toSource {
          inherit root;
          fileset = lib.fileset.unions [
            (crane.fileset.commonCargoSources root)
            (lib.fileset.fileFilter (f: f.hasExt "sql") root)
          ];
        };
        doInstallCargoArtifacts = false;
      };
    in
    {
      devShells.default =
        let
          fmtt = pkgs.writeShellApplication {
            name = "fmtt";
            text = ''${lib.getExe self'.formatter} "$@"'';
          };
        in
        pkgs.mkShell {
          RUST_SRC_PATH = "${lib.getLib stableToolchain}/lib/rustlib/src/rust/library";
          packages = [
            fmtt
            pkgs.cachix
            pkgs.cargo-expand
            pkgs.cargo-hakari
            pkgs.cargo-llvm-cov
            pkgs.cargo-machete
            pkgs.cargo-msrv
            pkgs.mysql-shell
            pkgs.nixd
            pkgs.postgresql_16
            self'.legacyPackages.testing.testdb
            stableToolchain
          ];
        };

      packages = {
        ternDocs =
          let
            src = craneNightly.cleanCargoSource root;
            args = {
              inherit src;
              strictDeps = true;
              doCheck = false;
              cargoExtraArgs = "--locked --all-features";
            };
            cargoArtifacts = craneNightly.buildDepsOnly args;
          in
          craneNightly.cargoDoc (
            args
            // {
              inherit cargoArtifacts;
              env.RUSTDOCFLAGS = "--cfg docsrs";
              cargoDocExtraArgs = "--no-deps";
            }
          );
      };

      checks = {
        ternTest = crane.cargoNextest (
          args
          // {
            partitions = 1;
            partitionType = "count";
            cargoNextestPartitionsExtraArgs = "--no-tests=pass";
          }
        );

        ternLint = crane.cargoClippy (
          args
          // {
            cargoClippyExtraArgs = "--all-targets --keep-going -- -Dwarnings";
          }
        );

        ternDocTest = crane.cargoDocTest args;
      };

      treefmt =
        let
          nightlyToolchain = inputs'.fenix.packages.default;
        in
        {
          projectRootFile = ".envrc";
          programs = {
            mdformat.enable = true;
            nixfmt = {
              enable = true;
              package = pkgs.nixfmt-rs;
            };
            rustfmt = {
              enable = true;
              package = nightlyToolchain.rustfmt;
            };
            taplo.enable = true;
            typos.enable = true;
          };
          settings = {
            "cargo-sort-derives" = {
              command = pkgs.cargo-sort-derives;
              options = [
                "--color"
                "never"
              ];
              includes = [ "*.rs" ];
            };
            global.exclude = [ ".direnv/*" ];
          };
        };

      githubActions = {
        enable = true;
        workflows = {
          ci = {
            name = "ci";
            on = {
              pullRequest.branches = [
                "master"
                "dev/*"
              ];
              push.branches = [ "master" ];
            };
            concurrency = {
              cancelInProgress = true;
              group = "\${{ github.workflow }}-\${{ github.event.pull_request.number || github.sha }}";
            };
            jobs = {
              check.steps = [
                { uses = "actions/checkout@v7"; }
                {
                  uses = "cachix/install-nix-action@v32";
                  with_.nix_path = "nixpkgs=channel:nixos-unstable";
                }
                {
                  uses = "cachix/cachix-action@v18";
                  with_ = {
                    name = "tern";
                    authToken = "\${{ secrets.CACHIX_AUTH_TOKEN }}";
                  };
                }
                {
                  name = "flake-check";
                  run = "nix -Lv flake check";
                }
              ];
            };
          };
        };
      };
    };
in
{
  imports = [
    ./testdb
    inputs.treefmt-nix.flakeModule
    inputs.github-actions.flakeModules.default
  ];

  inherit perSystem;
}
