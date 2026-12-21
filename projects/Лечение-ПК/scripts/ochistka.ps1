# Очистка следов вируса в Windows после удаления его файлов из Ubuntu.
# Убирает: задачи планировщика вируса, его автозапуск, запрет запуска антивирусов,
# запись скрытого пользователя John, политики и исключения Defender от вируса,
# правила AppLocker и брандмауэра для файлов вируса. Ваши настройки не трогает.
# Запуск: PowerShell от имени администратора:
#   powershell -ExecutionPolicy Bypass -File C:\Lechenie\ochistka.ps1
# Журнал: C:\Lechenie\ochistka-log.txt

$ErrorActionPreference = 'Continue'
$dir = 'C:\Lechenie'
if (-not (Test-Path $dir)) { New-Item -ItemType Directory -Path $dir | Out-Null }
Start-Transcript -Path (Join-Path $dir 'ochistka-log.txt') -Append | Out-Null

function Info($t) { Write-Host $t -ForegroundColor Cyan }
function Ok($t)   { Write-Host "  OK  $t" -ForegroundColor Green }
function Skip($t) { Write-Host "  --  $t" -ForegroundColor Gray }
function Warn($t) { Write-Host "  !!  $t" -ForegroundColor Yellow }

$me = [Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()
if (-not $me.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
  Write-Host 'Нужен PowerShell от имени администратора: правый клик по кнопке Пуск -> Терминал (администратор).' -ForegroundColor Red
  Stop-Transcript | Out-Null
  exit 1
}

# Пути вируса: всё, что на них ссылается, удаляем.
$bad = 'ReaItekHD|\\WindowsTask\\|Windows Tasks Service|MapInfoY|\\ProgramData\\Setup\\|\\ProgramData\\Install\\|RDP Wrapper'

Info '1. Задачи планировщика вируса'
$tasks = @(Get-ScheduledTask -ErrorAction SilentlyContinue | Where-Object {
  (@($_.Actions | ForEach-Object { "$($_.Execute) $($_.Arguments)" }) -join ' ') -match $bad
})
if ($tasks.Count -eq 0) { Skip 'не найдено' }
foreach ($t in $tasks) {
  $a = @($t.Actions | ForEach-Object { "$($_.Execute) $($_.Arguments)" }) -join '; '
  try {
    Unregister-ScheduledTask -TaskName $t.TaskName -TaskPath $t.TaskPath -Confirm:$false -ErrorAction Stop
    Ok "удалена $($t.TaskPath)$($t.TaskName) -> $a"
  } catch { Warn "не удалось удалить $($t.TaskPath)$($t.TaskName): $($_.Exception.Message)" }
}
try {
  $svc = New-Object -ComObject Schedule.Service
  $svc.Connect()
  $svc.GetFolder('\Microsoft\Windows').DeleteFolder('MapInfoY', 0)
  Ok 'удалена папка задач \Microsoft\Windows\MapInfoY'
} catch { Skip 'папки задач MapInfoY нет (или она не пустая)' }

Info '2. Автозапуск вируса'
$runKeys = @('HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Run',
             'HKLM:\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Run',
             'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run')
$found = $false
foreach ($p in $runKeys) {
  $k = Get-ItemProperty -Path $p -ErrorAction SilentlyContinue
  if (-not $k) { continue }
  foreach ($prop in $k.PSObject.Properties) {
    if ($prop.Name -in 'PSPath','PSParentPath','PSChildName','PSDrive','PSProvider') { continue }
    if ("$($prop.Value)" -match $bad -or $prop.Name -eq 'UltimateFix.bat') {
      Remove-ItemProperty -Path $p -Name $prop.Name -ErrorAction SilentlyContinue
      Ok "$($prop.Name) -> $($prop.Value)"
      $found = $true
    }
  }
}
if (-not $found) { Skip 'не найдено' }

Info '3. Запрет запуска антивирусов (DisallowRun)'
$e = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Policies\Explorer'
if (Test-Path "$e\DisallowRun") { Remove-Item "$e\DisallowRun" -Recurse -Force; Ok 'список запрещённых программ удалён' } else { Skip 'списка нет' }
if ($null -ne (Get-ItemProperty $e -Name DisallowRun -ErrorAction SilentlyContinue)) {
  Remove-ItemProperty $e -Name DisallowRun; Ok 'запрет выключен'
}

Info '4. Скрытый пользователь John и администраторы'
$ul = 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon\SpecialAccounts\UserList'
if ($null -ne (Get-ItemProperty $ul -Name John -ErrorAction SilentlyContinue)) {
  Remove-ItemProperty $ul -Name John; Ok 'запись о скрытии John удалена'
} else { Skip 'записи нет' }
$j = Get-LocalUser -Name John -ErrorAction SilentlyContinue
if ($j) { Warn "учётная запись John СУЩЕСТВУЕТ (включена: $($j.Enabled)) — сообщите об этом" } else { Ok 'учётной записи John нет' }
$adm = Get-LocalGroupMember -SID 'S-1-5-32-544' -ErrorAction SilentlyContinue
Info "  Администраторы ПК: $((@($adm | ForEach-Object { $_.Name })) -join ', ')"

Info '5. Defender: политики и исключения вируса'
$pol = 'HKLM:\SOFTWARE\Policies\Microsoft\Windows Defender'
if (Test-Path $pol) {
  Remove-Item $pol -Recurse -Force -ErrorAction SilentlyContinue
  # Служебный пустой подраздел Policy Manager Windows не даёт удалить: это нормально.
  $left = @(Get-ChildItem $pol -Recurse -ErrorAction SilentlyContinue | Where-Object { $_.PSChildName -ne 'Policy Manager' })
  $vals = @((Get-Item $pol -ErrorAction SilentlyContinue).Property)
  if ($left.Count -eq 0 -and $vals.Count -eq 0) { Ok 'политики вируса для Defender удалены (служебный Policy Manager остался, это нормально)' }
  else { Warn "в политиках Defender осталось: $(@($left | ForEach-Object { $_.PSChildName }) + $vals -join ', ')" }
} else { Skip 'политик нет' }
$badEx = @('C:\ProgramData', 'C:\Program Files\RDP Wrapper')
foreach ($x in @((Get-MpPreference).ExclusionPath)) {
  if ($x -and (($badEx -contains $x) -or ($x -match $bad))) {
    Remove-MpPreference -ExclusionPath $x -ErrorAction SilentlyContinue
    Ok "исключение убрано: $x"
  }
}
Info "  Оставшиеся исключения (ваши): $(@((Get-MpPreference).ExclusionPath) -join '; ')"
try {
  Set-MpPreference -MAPSReporting Advanced -SubmitSamplesConsent SendSafeSamples -ErrorAction Stop
  Ok 'облачная защита и отправка образцов включены'
} catch { Warn "облачную защиту включить не удалось: $($_.Exception.Message)" }

Info '6. AppLocker'
try {
  $x = Get-AppLockerPolicy -Effective -Xml -ErrorAction Stop
  if ($x -match 'Action="Deny"') {
    $empty = Join-Path $env:TEMP 'empty-applocker.xml'
    '<AppLockerPolicy Version="1" />' | Out-File -FilePath $empty -Encoding utf8
    Set-AppLockerPolicy -XmlPolicy $empty -ErrorAction Stop
    Ok 'запрещающие правила AppLocker сброшены'
  } else { Skip 'запрещающих правил нет' }
} catch { Skip "AppLocker недоступен в этой версии Windows или пуст ($($_.Exception.Message))" }

Info '7. Правила брандмауэра для файлов вируса'
$fw = @(Get-NetFirewallApplicationFilter -ErrorAction SilentlyContinue | Where-Object { $_.Program -match $bad })
if ($fw.Count -eq 0) { Skip 'не найдено' }
foreach ($f in $fw) {
  $r = $f | Get-NetFirewallRule
  Remove-NetFirewallRule -Name $r.Name -ErrorAction SilentlyContinue
  Ok "удалено правило: $($r.DisplayName) -> $($f.Program)"
}

Info '8. Проверка: процессы из ProgramData, файл hosts, папки вируса'
$pr = @(Get-Process -ErrorAction SilentlyContinue | Where-Object {
  $_.Path -like 'C:\ProgramData\*' -and $_.Path -notlike 'C:\ProgramData\Microsoft\Windows Defender\*' })
if ($pr.Count -eq 0) { Ok 'посторонних процессов из ProgramData нет' }
foreach ($q in $pr) { Warn "процесс из ProgramData: $($q.Name) $($q.Path)" }
$h = @(Get-Content "$env:windir\System32\drivers\etc\hosts" -ErrorAction SilentlyContinue | Where-Object { $_ -notmatch '^\s*(#|$)' })
if ($h.Count -eq 0) { Ok 'hosts чистый' } else { $h | ForEach-Object { Warn "hosts: $_" } }
foreach ($p in 'C:\ProgramData\WindowsTask', 'C:\ProgramData\ReaItekHD', 'C:\ProgramData\Windows Tasks Service',
               'C:\ProgramData\Setup', 'C:\ProgramData\Install') {
  if (Test-Path $p) { Warn "папка вируса снова есть: $p" } else { Ok "нет: $p" }
}

Info '9. Defender: обновление баз и быстрая проверка'
$ans = Read-Host 'Обновить базы Defender и запустить быструю проверку сейчас? Введите да или нет'
if ($ans -eq 'да' -or $ans -eq 'y') {
  try { Update-MpSignature -ErrorAction Stop; Ok 'базы обновлены' } catch { Warn "базы не обновились: $($_.Exception.Message)" }
  $scanOk = $true
  try { Start-MpScan -ScanType QuickScan -ErrorAction Stop }
  catch {
    $scanOk = $false
    Warn "проверка Defender прервалась с ошибкой: $($_.Exception.Message)"
    Warn 'запустите её заново: Безопасность Windows -> Защита от вирусов и угроз -> Быстрая проверка'
  }
  $thr = @(Get-MpThreatDetection -ErrorAction SilentlyContinue | Where-Object { $_.InitialDetectionTime -gt (Get-Date).AddHours(-2) })
  foreach ($d in $thr) { Warn "Defender нашёл: $($d.ThreatID) $(@($d.Resources) -join '; ')" }
  if ($thr.Count -eq 0) {
    if ($scanOk) { Ok 'быстрая проверка завершена: угроз нет' } else { Skip 'до обрыва проверки угроз не найдено, но проверка не завершена' }
  }
}

Info 'Готово. Журнал: C:\Lechenie\ochistka-log.txt'
Stop-Transcript | Out-Null
