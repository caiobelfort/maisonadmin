#!/bin/sh
set -eu
umask 077

backup_dir=/var/lib/postgresql/data
partial="$backup_dir/.maison.dump.tmp"

# Um único gravador por volume, inclusive durante a limpeza.
exec 9>"$backup_dir/.backup.lock"
flock -n 9 || { echo "Já existe um job usando o volume de backup." >&2; exit 1; }
trap 'rm -f "$partial"' EXIT
trap 'exit 0' INT TERM

# No ambiente local, o Compose pode estar desligado na virada do dia.
# Faça o backup assim que estiver disponível, se ainda não houver um hoje.
while :; do
    day=$(date +%F)
    backup="$backup_dir/maison-$day.dump"
    if [ ! -f "$backup" ]; then
        if pg_dump --no-password --format=custom --lock-wait-timeout=30s --file="$partial" &&
            mv -f "$partial" "$backup"; then
            printf 'Backup concluído: %s\n' "$backup"
            if ! find "$backup_dir" -maxdepth 1 -type f -name 'maison-????-??-??.dump' -mtime +29 -delete; then
                echo "Não foi possível remover todos os backups antigos." >&2
            fi
        else
            rm -f "$partial"
            printf 'Falha no backup de %s; nova tentativa em 60 segundos.\n' "$day" >&2
        fi
    fi
    sleep 60 &
    wait "$!"
done
