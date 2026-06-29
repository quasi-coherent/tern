{
  imports = [ ./perSystem.nix ];

  perSystem =
    {
      config,
      pkgs,
      self',
      ...
    }:
    {
      apps = {
        open-rustdocs = {
          program = pkgs.writeShellApplication {
            name = "open-rustdocs";
            text = ''
              ${pkgs.static-web-server}/bin/static-web-server \
                --host 127.0.0.1 \
                --port 47292 \
                --root ${self'.packages.ternDocs}/share/doc \
                --log-level info
            '';
          };
        };

        dot-github =
          let
            inherit (config.githubActions) workflowsDir;
          in
          {
            program = pkgs.writeShellApplication {
              name = "dot-github";
              runtimeInputs = [
                pkgs.coreutils
                pkgs.git
              ];
              text = ''
                prj="$(git rev-parse --show-toplevel)"
                rm -rf "$prj/.github/workflows" && mkdir -p "$prj/.github/workflows"
                cp -R --no-preserve=mode ${workflowsDir}/* "$prj/.github/workflows/"
              '';
            };
          };
      };
    };
}
