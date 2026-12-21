#!/usr/bin/env bash
# Удаление остатков вируса с диска Windows из Ubuntu (список утверждён пользователем).
# Сначала показывает список и спрашивает подтверждение: без ответа «да» ничего не удаляет.
# Задачи планировщика и записи реестра НЕ трогает: их чистим в Windows командами.
# Запуск: sudo bash udalenie.sh /run/media/ubuntu/<диск-Windows> [диск-с-репаком]

W="${1:-/run/media/ubuntu/661E25191E24E431}"
G="${2:-/run/media/ubuntu/H2A1}"
OUT="${3:-/home/ubuntu/udalenie-otchet.txt}"
PD="$W/ProgramData"

# Папки целиком (вирус, его программа удалённого доступа RMS, его скрипты).
DIRS=(
  "$PD/WindowsTask"
  "$PD/Windows Tasks Service"
  "$PD/ReaItekHD"
  "$PD/Setup"
  "$PD/Install"
  "$PD/Microsoft/DRM/BnzGEzTzeDB"
  "$G/.Trash-1000/files/Attack on Titan 3 [Repack by SeleZen]"
)
for d in "$W"/Users/*/AppData/Roaming/RMS_settings; do [ -e "$d" ] && DIRS+=("$d"); done
# Отдельные файлы.
FILES=(
  "$PD/temp.txt"
  "$PD/D.txt"
  "$W/PROGRAMM/4.NETWORK/suka/UltimateFix.bat"
  "$G/.Trash-1000/info/Attack on Titan 3 [Repack by SeleZen].trashinfo"
)
# Пустой файл-заглушка вируса: удаляем, только если он действительно пустой.
STUB="$PD/Google/Chrome/updater.exe"
# Пустые папки со случайными именами (созданы вирусом 2026-12-11): только если пустые.
RND=(bfdbhehxpjxd czyuzabpfprl deafrqsiaenk dmnxhvzbkpku dnbelrbqlcud nalfdgwigwyg
     oaocofwmfjha qhpxndiguijf tfkxupgodbpx txcxjqisprgo vgodrqhybann yzksdkbakpnl
     ztbhbqffszlu jbteoxfgouip knifdidgrtye)

st() { if [ -e "$1" ]; then echo "есть"; else echo "нет "; fi; }

echo "Будет удалено (только то, что помечено «есть»):"
echo "-- Папки целиком:";            for p in "${DIRS[@]}";  do echo "  [$(st "$p")] ${p#"$W"/}"; done
echo "-- Файлы:";                    for p in "${FILES[@]}"; do echo "  [$(st "$p")] ${p#"$W"/}"; done
echo "-- Пустой файл-заглушка:";     echo "  [$(st "$STUB")] ${STUB#"$W"/} (только если 0 байт)"
echo "-- Пустые папки со случайными именами (только если пустые):"
for n in "${RND[@]}"; do echo -n "  [$(st "$PD/$n")] $n"; done; echo
echo
read -r -p "Удалить? Введите да и нажмите Enter: " a
[ "$a" = "да" ] || { echo "Отменено, ничего не удалено."; exit 1; }

{
echo "=== Удаление $(date '+%F %T')"
for p in "${DIRS[@]}" "${FILES[@]}"; do
  [ -e "$p" ] || { echo "нет      ${p#"$W"/}"; continue; }
  rm -rf -- "$p"
  if [ -e "$p" ]; then echo "ОШИБКА   ${p#"$W"/}"; else echo "удалено  ${p#"$W"/}"; fi
done
if [ -f "$STUB" ] && [ ! -s "$STUB" ]; then
  rm -f -- "$STUB" && echo "удалено  ${STUB#"$W"/}"
  rmdir "$PD/Google/Chrome" "$PD/Google" 2>/dev/null
elif [ -s "$STUB" ]; then
  echo "ОСТАВЛЕН ${STUB#"$W"/}: файл не пустой, нужно разобраться"
fi
for n in "${RND[@]}"; do
  [ -d "$PD/$n" ] || continue
  if rmdir "$PD/$n" 2>/dev/null; then echo "удалено  ProgramData/$n"; else echo "ОСТАВЛЕН ProgramData/$n: папка не пустая"; fi
done
echo "=== Готово"
} 2>&1 | tee "$OUT"
echo "Отчёт: $OUT"
