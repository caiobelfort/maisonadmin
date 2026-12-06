#!/bin/sh
set -eu
umask 077

# Pasta do host escolhida em MAISON_BACKUP_DIR, montada pelo Compose.
backup_dir=/backups
partial="$backup_dir/.maison.dump.tmp"

# Um único gravador por pasta, inclusive durante a limpeza.
exec 9>"$backup_dir/.backup.lock"
flock -n 9 || { echo "Já existe um job usando a pasta de backup." >&2; exit 1; }
trap 'rm -f "$partial"' EXIT
trap 'exit 0' INT TERM

# Uma cópia por janela de 6 horas (00h, 06h, 12h e 18h). No ambiente local,
# o Compose pode estar desligado no início da janela: faça a cópia assim que
# estiver disponível, se a janela atual ainda não tiver uma.
while :; do
    stamp=$(date '+%F %H')
    day=${stamp% *}
    hour=${stamp#* }
    hour=${hour#0}
    slot=$(printf '%02d' $((hour / 6 * 6)))
    backup="$backup_dir/maison-$day-${slot}h.dump"
    if [ ! -f "$backup" ]; then
        if pg_dump --no-password --format=custom --lock-wait-timeout=30s --file="$partial" &&
            mv -f "$partial" "$backup"; then
            printf 'Backup concluído: %s\n' "$backup"
            if ! find "$backup_dir" -maxdepth 1 -type f -name 'maison-????-??-??-??h.dump' -mtime +29 -delete; then
                echo "Não foi possível remover todos os backups antigos." >&2
            fi
        else
            rm -f "$partial"
            printf 'Falha no backup de %s %sh; nova tentativa em 60 segundos.\n' "$day" "$slot" >&2
        fi
    fi
    sleep 60 &
    wait "$!"
done
