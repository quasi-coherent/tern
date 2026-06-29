{
  coreutils,
  dockerTools,
  lib,
  postgresql,
  writeShellApplication,
}:
let
  pg = postgresql.withPackages (ps: [ ps.pg_partman ]);

  uid = "999";
  dataDir = "/var/lib/postgresql/data";

  # Trust auth because this is only ever published locally.
  entrypoint = writeShellApplication {
    name = "entrypoint";
    runtimeInputs = [ pg ];
    text = ''
      initdb --username=postgres --auth=trust --encoding=UTF8 --no-locale
      echo "host all all all trust" >> "$PGDATA/pg_hba.conf"
      exec postgres -c listen_addresses='*' "$@"
    '';
  };
in
dockerTools.buildLayeredImage {
  name = "tern-postgres";
  tag = "testdb";
  created = "now";
  contents = [
    coreutils
    dockerTools.binSh
    pg
  ];
  fakeRootCommands = ''
    mkdir -p ./etc ./tmp ./run/postgresql .${dataDir}
    # Not `fakeNss`: `docker exec` rejects an /etc/passwd that is a symlink into
    # the store.
    echo "postgres:x:${uid}:${uid}:postgres:/var/lib/postgresql:/bin/sh" > ./etc/passwd
    echo "postgres:x:${uid}:" > ./etc/group
    chmod 1777 ./tmp
    chmod 0700 .${dataDir}
    chown -R ${uid}:${uid} ./run/postgresql ./var/lib/postgresql
  '';
  config = {
    Entrypoint = [ (lib.getExe entrypoint) ];
    Env = [
      "PATH=/bin"
      "PGDATA=${dataDir}"
    ];
    ExposedPorts."5432/tcp" = { };
    StopSignal = "SIGINT";
    User = "postgres";
  };
  meta.platforms = lib.platforms.linux;
}
