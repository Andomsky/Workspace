#!/usr/bin/env bash
# Второй осмотр диска Windows из Ubuntu: разбор того, что всплыло в отчёте №1.
# Только читает, ничего не меняет. Отчёт пишет в ~/otchet2.txt.
# Запуск: bash poisk2.sh /run/media/ubuntu/<диск-Windows> [папка-для-поиска-репака]

W="${1:-/run/media/ubuntu/661E25191E24E431}"
G="${2:-/run/media/ubuntu/H2A1}"
OUT="${3:-$HOME/otchet2.txt}"
PD="$W/ProgramData"
S="$W/Windows/System32/config/SOFTWARE"
Y="$W/Windows/System32/config/SYSTEM"
SAM="$W/Windows/System32/config/SAM"
txt() { tr -d '\000' < "$1" | head -c "${2:-3000}"; echo; }

{
echo "### 1. Папки майнера и подозрительные папки ProgramData (с содержимым)"
for d in "WindowsTask" "Windows Tasks Service" "Install" "Google" "Microsoft/DRM"; do
  echo "== $d"; ls -laR --time-style=+%F "$PD/$d" 2>&1 | head -40
done
echo "== Папки из 12 случайных букв в ProgramData"
find "$PD" -maxdepth 1 -type d -regextype posix-extended -regex '.*/[a-z]{12}' | while read -r d; do
  echo "-- ${d#"$PD"/}: $(find "$d" | wc -l) объектов"; ls -la --time-style=+%F "$d" | head -10
done
echo "== Файлы temp.txt, D.txt, ntuser.pol"
ls -la --time-style=+%F "$PD/temp.txt" "$PD/D.txt" "$PD/ntuser.pol"
echo "-- ntuser.pol (текст без нулей):"; txt "$PD/ntuser.pol" 400 | tr -c '[:print:]\n' '.'

echo; echo "### 2. Текстовые файлы майнера"
echo "== WindowsTask/winlogon.bat"; txt "$PD/WindowsTask/winlogon.bat"
echo "== WindowsTask/new.xml (команды и описание)"
tr -d '\000' < "$PD/WindowsTask/new.xml" | grep -iE '<(Command|Arguments|URI|Author|Description|WorkingDirectory)>' | head -20
for f in "$PD"/Microsoft/DRM/*/*.bat; do echo "== ${f#"$PD"/}"; txt "$f"; done

echo; echo "### 3. Удалённый доступ: RDP Wrapper, RMS, пользователи"
ls -la --time-style=+%F "$W/Program Files/RDP Wrapper" 2>&1
for d in "$W"/Users/*/AppData/Roaming/RMS_settings; do echo "== ${d#"$W"/Users/}"; ls -laR --time-style=+%F "$d" | head -20; done
echo "-- TermService (при RDP Wrapper тут rdpwrap.dll):"
reglookup -H -p /ControlSet001/Services/TermService/Parameters "$Y" | grep -i servicedll
echo "-- Учётные записи Windows (SAM) с датами:"
reglookup -H -p /SAM/Domains/Account/Users/Names "$SAM" | grep ',KEY,' | grep -v 'Names,KEY'
echo "-- Скрытые из входа пользователи (SpecialAccounts):"
reglookup -H -p "/Microsoft/Windows NT/CurrentVersion/Winlogon/SpecialAccounts" "$S"
echo "-- Winlogon Shell/Userinit (должны быть explorer.exe и userinit.exe):"
reglookup -H -p "/Microsoft/Windows NT/CurrentVersion/Winlogon" "$S" | grep -iE '/(Shell|Userinit),'

echo; echo "### 4. Блокировки антивирусов и диспетчера задач"
echo "-- Перехват запуска программ (IFEO Debugger):"
reglookup -H -p "/Microsoft/Windows NT/CurrentVersion/Image File Execution Options" "$S" | grep -i '/Debugger,'
echo "-- Политики HKLM:"
reglookup -H -p /Microsoft/Windows/CurrentVersion/Policies "$S" | grep -iE 'DisallowRun|DisableTaskMgr|DisableRegistryTools|DisableCMD|RestrictRun'
for u in "$W"/Users/*/NTUSER.DAT; do
  echo "-- Политики пользователя ${u#"$W"/Users/}:"
  reglookup -H -p /Software/Microsoft/Windows/CurrentVersion/Policies "$u" | grep -iE 'DisallowRun|DisableTaskMgr|DisableRegistryTools|DisableCMD|RestrictRun'
done

echo; echo "### 5. Неясная служба DemoService (дата установки)"
ls -la --time-style=+%F "$W/Program Files (x86)/DemoService" "$W/Program Files (x86)/Common Files/InstallShield/DemoService" 2>&1 | head -20

echo; echo "### 6. Файлы программ удалённого доступа и майнера по имени"
find "$W" \( -path "$W/Windows/WinSxS" -o -path "$W/Windows/servicing" \) -prune -o -type f \( \
  -iname 'rutserv.exe' -o -iname 'rfusclient.exe' -o -iname 'rdpwrap*' -o -iname 'winserv.exe' \
  -o -iname 'MapInfoY*' -o -iname 'SRBHost.exe' -o -iname 'WildHost.exe' -o -iname 'AppHost.exe' \
  -o -iname 'AnyDesk*.exe' -o -iname 'xmrig*' \) -print

echo; echo "### 7. Где лежит репак и установленная игра"
find "$G" -maxdepth 3 \( -iname '*selezen*' -o -iname '*repack*' -o -iname '*titan*' \)
} > "$OUT" 2>&1

echo "Готово: $OUT, строк: $(wc -l < "$OUT")"
