#!/usr/bin/env bash
# Третий осмотр: AppLocker (блокировка запуска программ), скрипты вируса, журнал RMS.
# Только читает, ничего не меняет. Отчёт пишет в ~/otchet3.txt.
# Запуск: bash poisk3.sh /run/media/ubuntu/<диск-Windows>

W="${1:-/run/media/ubuntu/661E25191E24E431}"
OUT="${2:-$HOME/otchet3.txt}"
PD="$W/ProgramData"
S="$W/Windows/System32/config/SOFTWARE"
Y="$W/Windows/System32/config/SYSTEM"

{
echo "### 1. Правила AppLocker из WindowsTask/new.xml (действие, путь/издатель/файл)"
tr -d '\000\r' < "$PD/WindowsTask/new.xml" | tr '\n' ' ' \
  | sed 's/<RuleCollection/\n<RuleCollection/g; s/<File\(Path\|Publisher\|Hash\)Rule/\n&/g' \
  | while IFS= read -r l; do
      case "$l" in
        "<RuleCollection"*) echo "== $(echo "$l" | grep -oE '(Type|EnforcementMode)="[^"]*"' | head -2 | tr '\n' ' ')" ;;
        "<File"*) echo "  $(echo "$l" | grep -oE 'Action="[^"]*"' | head -1) $(echo "$l" | grep -oE '(Path|PublisherName|SourceFileName)="[^"]*"' | tr '\n' ' ')" ;;
      esac
    done | cut -c1-220 | head -150

echo; echo "### 2. AppLocker в реестре и на диске"
echo "-- Число правил по типам (SrpV2):"
reglookup -H -p /Policies/Microsoft/Windows/SrpV2 "$S" | grep ',KEY,' | awk -F/ 'NF>=7{print $6}' | sort | uniq -c
echo "-- Режимы (EnforcementMode: 1 = блокировать):"
reglookup -H -p /Policies/Microsoft/Windows/SrpV2 "$S" | grep -i 'EnforcementMode'
echo "-- Файлы скомпилированных правил:"
ls -la --time-style=+%F "$W/Windows/System32/AppLocker"
echo "-- Служба AppIDSvc (Start: 2 = авто, 3 = вручную, 4 = отключена):"
reglookup -H -p /ControlSet001/Services/AppIDSvc "$Y" | grep -iE '/Start,'

echo; echo "### 3. Скрипты в ProgramData/Install"
for f in "$PD"/Install/*.bat; do echo "== ${f#"$PD"/}"; tr -d '\000' < "$f"; echo; done

echo; echo "### 4. Журнал RMS (последние записи, без HTML)"
for f in "$W"/Users/*/AppData/Roaming/RMS_settings/Logs/*.html; do
  echo "== ${f#"$W"/Users/}"
  tr -d '\000' < "$f" | sed 's/<[^>]*>/ /g' | tr -s ' \t' ' ' | grep -v '^ *$' | tail -40
done

echo; echo "### 5. Настройки winserv (settings.dat как текст)"
tr -d '\000' < "$PD/Windows Tasks Service/settings.dat" | tr -c '[:print:]\n' '.' | head -c 1500; echo
} > "$OUT" 2>&1

echo "Готово: $OUT, строк: $(wc -l < "$OUT")"
