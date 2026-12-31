usage() {
  cat <<'EOF'
Start a test db.

Usage: testdb <postgres|mysql|sqlite>
       testdb stop

Commands:
  postgres  Start PostgreSQL and export PG_DATABASE_URL
  mysql     Start MySQL and export MYSQL_ADMIN_DATABASE_URL
  sqlite    Create a tmp SQLite file export SQLITE_DATABASE_URL
  stop      Remove pgsql/mysql containers
EOF
}

remove() {
  local id
  id=$(docker container ls --all --quiet --filter "name=^/tern-testdb-$1\$")
  if [[ -n $id ]]; then
    docker container rm --force --volumes "$id" >/dev/null
    echo "removed tern-testdb-$1" >&2
  fi
}

# start <name> <container port>
start() {
  local root image
  root=$(git rev-parse --show-toplevel)
  image=$(nix build --no-link --print-out-paths "$root#testdb-$1")
  docker image load --input "$image" >&2
  remove "$1"
  docker container run --detach --name "tern-testdb-$1" \
    --publish "127.0.0.1::$2" "tern-$1:testdb" >/dev/null
}

# wait_for <name> <command...>
wait_for() {
  local name="tern-testdb-$1"
  shift
  echo "waiting for $name" >&2
  for _ in {1..90}; do
    if docker container exec "$name" "$@" >/dev/null 2>&1; then
      return
    fi
    if [[ $(docker container inspect --format '{{.State.Running}}' "$name") != true ]]; then
      break
    fi
    sleep 1
  done
  docker container logs "$name" >&2
  echo "testdb: $name did not become ready" >&2
  exit 1
}

# address <name> <container port>
address() {
  docker container port "tern-testdb-$1" "$2/tcp"
}

case "${1:-}" in
  postgres)
    start postgres 5432
    wait_for postgres pg_isready --host=127.0.0.1 --username=postgres
    addr=$(address postgres 5432)
    echo "export PG_DATABASE_URL='postgres://postgres@$addr/postgres'"
    ;;
  mysql)
    start mysql 3306
    wait_for mysql mysql --host=127.0.0.1 --user=root --password=tern \
      --execute="SELECT 1" tern
    addr=$(address mysql 3306)
    echo "export MYSQL_ADMIN_DATABASE_URL='mysql://root:tern@$addr/tern'"
    ;;
  sqlite)
    dir=$(mktemp -d "${TMPDIR:-/tmp}/tern-testdb.XXXXXX")
    # VACUUM writes a header so this becomes an actual db and not just an empty file
    sqlite3 "$dir/tern.db" "VACUUM;"
    echo "export SQLITE_DATABASE_URL='sqlite://$dir/tern.db'"
    ;;
  stop)
    remove postgres
    remove mysql
    ;;
  help | -h | --help)
    usage
    ;;
  *)
    usage >&2
    exit 2
    ;;
esac
