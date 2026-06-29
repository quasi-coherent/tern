{
  dockerTools,
  lib,
  stdenv,
}:
let
  arch = stdenv.hostPlatform.go.GOARCH;

  imageName = "mysql";
  finalImageTag = "9.7.4";

  imageDigest = "sha256:5f4a2cb7e07ec00c119d129fea05b4f6013017ff1967eec9754c33dbb076be96";
  # The hash of the tarball `pullImage` makes.
  hash =
    {
      amd64 = "sha256-QYWE44kkWIi01RNCOgzMMa7a0ey96tyW97JvrEcrVZY=";
      arm64 = "sha256-Cqzp/XQz/Ir+BhB30gOKLQ5qV/DdlbOUtN+sWW1UymA=";
    }
    .${arch};

  fromImage = dockerTools.pullImage {
    inherit
      arch
      imageName
      finalImageTag
      imageDigest
      hash
      ;
  };
in
dockerTools.buildLayeredImage {
  inherit fromImage;
  name = "tern-mysql";
  tag = "testdb";
  created = "now";
  # Only `Env` is inherited from the base image.
  config = {
    Entrypoint = [ "docker-entrypoint.sh" ];
    Cmd = [ "mysqld" ];
    Env = [
      "MYSQL_DATABASE=tern"
      "MYSQL_ROOT_PASSWORD=tern"
    ];
    ExposedPorts."3306/tcp" = { };
  };
  meta.platforms = lib.platforms.linux;
}
