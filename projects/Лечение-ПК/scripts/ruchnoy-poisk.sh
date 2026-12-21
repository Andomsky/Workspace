#!/usr/bin/env bash
# Ручной поиск следов вируса на диске Windows из Ubuntu.
# Только читает, ничего не меняет. Отчёт пишет в ~/otchet1.txt.
# Запуск: bash ruchnoy-poisk.sh /run/media/ubuntu/<диск-Windows>
# Нужен reglookup (sudo apt install reglookup).

W="${1:-/run/media/ubuntu/661E25191E24E431}"
T="$W/Windows/System32/Tasks"
S="$W/Windows/System32/config/SOFTWARE"
Y="$W/Windows/System32/config/SYSTEM"
OUT="${2:-$HOME/otchet1.txt}"

# Команда и аргументы задачи планировщика (XML в UTF-16 или UTF-8).
task() { tr -d '\000' < "$1" | grep -oE '<(Command|Arguments)>[^<]*' | sed -E 's/<[A-Za-z]+>//' | tr '\n' ' '; }

{
echo "### Диск: $W"; ls "$W"

echo; echo "### hosts (без комментариев)"
grep -vE '^[[:space:]]*(#|$)' "$W/Windows/System32/drivers/etc/hosts"

echo; echo "### Задачи планировщика вне папки Microsoft: дата | имя -> команда"
find "$T" -type f -not -path "$T/Microsoft/*" | while read -r f; do
  echo "$(date -r "$f" +%F) | ${f#"$T"/} -> $(task "$f")"
done | sort -r | cut -c1-300

echo; echo "### Подозрительные задачи внутри папки Microsoft"
find "$T/Microsoft" -type f | while read -r f; do
  c=$(task "$f")
  echo "$c" | grep -qiE 'powershell|cmd\.exe|wscript|cscript|mshta|appdata|programdata|\\users\\|\\temp\\|\.(vbs|js|bat|ps1|cmd)( |"|$)' \
    && echo "$(date -r "$f" +%F) | ${f#"$T"/} -> $c"
done | cut -c1-300

echo; echo "### Автозапуск всей системы (HKLM Run)"
for k in /Microsoft/Windows/CurrentVersion/Run /Microsoft/Windows/CurrentVersion/RunOnce \
         /WOW6432Node/Microsoft/Windows/CurrentVersion/Run; do
  reglookup -H -p "$k" "$S"
done

echo; echo "### Автозапуск пользователей (HKCU Run)"
for u in "$W"/Users/*/NTUSER.DAT; do
  echo "== ${u#"$W"/Users/}"
  reglookup -H -p /Software/Microsoft/Windows/CurrentVersion/Run "$u"
done

echo; echo "### Исключения и политики Defender"
reglookup -H -p "/Microsoft/Windows Defender/Exclusions" "$S"
reglookup -H -p "/Policies/Microsoft/Windows Defender" "$S"

echo; echo "### Службы, запускаемые не из System32"
reglookup -H -p /ControlSet001/Services "$Y" | grep -i '/ImagePath,' | grep -viE 'system32|syswow64'

echo; echo "### Папки автозагрузки"
ls -la "$W/ProgramData/Microsoft/Windows/Start Menu/Programs/Startup" \
       "$W"/Users/*/"AppData/Roaming/Microsoft/Windows/Start Menu/Programs/Startup"

echo; echo "### Самые свежие папки в ProgramData"
ls -lt --time-style=+%F "$W/ProgramData" | head -25

echo; echo "### Самые свежие папки в AppData пользователей"
for d in "$W"/Users/*/AppData/Roaming "$W"/Users/*/AppData/Local; do
  echo "== ${d#"$W"/Users/}"
  ls -lt --time-style=+%F "$d" | head -15
done
echo; echo "### Известные следы майнера RealtekHD/WindowsTask (найден ClamAV 2026-12-21)"
ls -la "$W/ProgramData/ReaItekHD" "$W/ProgramData/RealtekHD" "$W/ProgramData/WindowsTask" \
       "$W/ProgramData/Setup" "$W"/Users/*/AppData/Local/Microsoft/WindowsUpdate

echo; echo "### Файлы с именами майнера вне System32, SysWOW64 и WinSxS"
find "$W" \( -path "$W/Windows/WinSxS" -o -path "$W/Windows/System32" -o -path "$W/Windows/SysWOW64" \
  -o -path "$W/Windows/servicing" \) -prune -o -type f \( -iname 'taskhost*.exe' -o -iname 'AppModule.exe' \
  -o -iname 'MicrosoftHost.exe' -o -iname 'AMD.exe' -o -iname 'updatechecker.exe' -o -iname 'Packs.exe' \
  -o -iname 'WinRing0*' \) -print
} > "$OUT" 2>&1

echo "Готово: $OUT, строк: $(wc -l < "$OUT")"
