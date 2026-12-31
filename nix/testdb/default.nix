{ inputs, ... }:
let
  perSystem =
    { pkgs, system, ... }:
    let
      linuxSystem = builtins.replaceStrings [ "darwin" ] [ "linux" ] system;
      pkgsLinux = inputs.nixpkgs.legacyPackages.${linuxSystem};

      testdb-postgres = pkgsLinux.callPackage ./postgres { };
      testdb-mysql = pkgsLinux.callPackage ./mysql { };

      testdb = pkgs.writeShellApplication {
        name = "testdb";
        runtimeInputs = with pkgs; [
          coreutils
          docker-client
          git
          sqlite
        ];
        text = builtins.readFile ./testdb.sh;
      };
    in
    {
      legacyPackages.testing = {
        inherit testdb testdb-mysql testdb-postgres;
      };
    };
in
{
  inherit perSystem;
}
