#!/usr/bin/env bash
# Проверка ClamAV с удалением угроз, как договорились в /grill-me:
#  - обычные угрозы удаляются сразу, как только ClamAV их нашёл, и пишутся в отчёт;
#  - PUA (нежелательные программы, в т.ч. майнеры) и Heuristics только в отчёт.
# Один проход вместо двух: результат тот же, времени вдвое меньше.
# Запуск: sudo bash skan.sh <папка> <имя-отчёта> [otchet]
# Пример: sudo bash skan.sh /run/media/ubuntu/661E25191E24E431 windows
# Третий аргумент otchet: ничего не удалять, только отчёт (<имя>-naideno.txt).
# Отчёты: /home/ubuntu/skan/<имя>-udaleno.txt, <имя>-pua.txt, <имя>-log.txt
# Доп. параметры clamscan можно передать через переменную CLAM_EXTRA.

set -u
P="${1:?Укажите папку для проверки}"
N="${2:-disk}"
REZHIM="${3:-udalyat}"
L="${SKAN_DIR:-/home/ubuntu/skan}"
mkdir -p "$L"
DEL="$L/$N-udaleno.txt"; PUA="$L/$N-pua.txt"; LOG="$L/$N-log.txt"
[ "$REZHIM" = otchet ] && DEL="$L/$N-naideno.txt"

echo "=== $P, начало $(date '+%F %T')" | tee -a "$DEL" "$PUA"

# shellcheck disable=SC2086
clamscan -r -i --detect-pua=yes \
  --exclude='/pagefile\.sys$' --exclude='/hiberfil\.sys$' --exclude='/swapfile\.sys$' \
  --exclude-dir='/System Volume Information$' \
  --log="$LOG" ${CLAM_EXTRA:-} "$P" 2>>"$LOG.err" |
while IFS= read -r line; do
  case "$line" in *" FOUND") ;; *) continue ;; esac
  f="${line%: * FOUND}"          # путь к файлу (в именах Windows не бывает двоеточий)
  s="${line% FOUND}"; s="${s##*: }"  # имя сигнатуры
  case "$s" in
    PUA.*|Heuristics.*)
      echo "PUA  $s | $f" | tee -a "$PUA" ;;
    *)
      if [ "$REZHIM" = otchet ]; then
        echo "НАЙДЕН  $s | $f" | tee -a "$DEL"
      elif [ -e "$f" ] && rm -f -- "$f" && [ ! -e "$f" ]; then
        echo "УДАЛЁН  $s | $f" | tee -a "$DEL"
      else
        echo "НЕ УДАЛЁН  $s | $f" | tee -a "$DEL"
      fi ;;
  esac
done

echo "=== конец $(date '+%F %T')" | tee -a "$DEL" "$PUA"
echo "Итоги ClamAV:"; sed -n '/SCAN SUMMARY/,$p' "$LOG" | tail -12
echo "Удалено: $(grep -c '^УДАЛЁН' "$DEL")   Не удалось удалить: $(grep -c '^НЕ УДАЛЁН' "$DEL")   Найдено без удаления: $(grep -c '^НАЙДЕН' "$DEL")   PUA в отчёте: $(grep -c '^PUA' "$PUA")"
