# Знания и выводы проекта Лечение-ПК

Сюда записываем то, на что ушло много времени, лимита или токенов:
найденные факты, источники, решения и причины, по которым их приняли.
Новые записи добавляем сверху.

## 2026-12-21 — Очистка в Windows: результат

- `ochistka.ps1` отработал: удалены 7 задач вируса и папка задач MapInfoY,
  автозапуск «Realtek HD Audio» и UltimateFix.bat, DisallowRun, запись John
  (учётной записи John нет), 4 правила брандмауэра «SRBhost Local» и «AppHost Local»
  (разрешения для майнера). AppLocker без Deny-правил, hosts чистый, процессов
  из ProgramData нет, папки вируса не вернулись.
- «Политики Defender не удалились» — ложная тревога: в
  `HKLM\SOFTWARE\Policies\Microsoft\Windows Defender` остаётся служебный пустой
  подраздел `Policy Manager`, который Windows не даёт удалить. Значения вируса
  удалены. Скрипт поправлен, чтобы такой случай не считался ошибкой.
- Исключения Defender после очистки: только 4 пути пользователя.
- **Симптомы ушли**: диспетчер задач не закрывается, нагрузка обычная,
  сайты антивирусов открываются.
- Подводные камни запуска: в PowerShell многострочная вставка ломает
  `powershell -ExecutionPolicy Bypass -File …`. Надёжно работают две короткие
  команды: `Set-ExecutionPolicy Bypass -Scope Process -Force`, затем путь к скрипту.
  `Start-MpScan` в скрипте **прервался с ошибкой `0x800106ba`** (HRESULT
  с кодом 1722, RPC-сервер недоступен) примерно через 28 минут. Вероятно,
  служба Defender перезапустилась после изменения политик и настроек прямо
  перед проверкой. Вывод: проверку Defender запускать отдельно, после
  изменения настроек, а не сразу в том же скрипте. Скрипт исправлен: при ошибке
  проверки он больше не пишет «угроз нет». Все 7 исключений вируса сняты,
  облачная защита включена.
  Полоса прогресса `Start-MpScan` перекрывает в консоли верхние строки вывода,
  полный текст остаётся только в журнале Start-Transcript. Быструю проверку
  Defender (`Start-MpScan QuickScan`) на этом ПК не закончили и за 30+ минут:
  ход проверки виден по событиям 1000/1001/1116 в журнале
  `Microsoft-Windows-Windows Defender/Operational`.

## 2026-12-21 — Отчёт №3 и удаление из Ubuntu

- **AppLocker:** `new.xml` содержит Deny-правила (Exe) против примерно 45 издателей
  антивирусов (Kaspersky, Dr.Web, ESET, Malwarebytes, Bitdefender, Avast, Zemana,
  GridinSoft, BleepingComputer, Cezurity, Nano…) и против файлов по имени
  (AVbr, ComboFix, AutoLogger, avz, MBSetup…). Все коллекции NotConfigured,
  а это значит «правила есть — они применяются». **Но в реестре нет SrpV2**,
  скомпилированных `*.AppLocker` нет, AppIDSvc Start=3: политика не активна
  (не применилась или её сняли раньше).
- `Install\del.bat, Del3.bat` чистят за дроппером `ProgramData\Setup\`:
  update.exe, smss.exe, Desktop.exe, install.exe, **KMS.exe, KMSUpdate.exe,
  Crack.exe**, IP.exe. Это типичная цепочка «кряк/KMS-активатор → дроппер».
- **RMS:** журнал TektonIT RMS 6.7.0.2. С 11.12 19:43 хост зарегистрирован
  на ID-сервере `92.63.224.47:5655` (Internet-ID), с 12.12 04:13 сервер
  не отвечает. Записей о подключении оператора в журнале нет (это не гарантия).
  В `settings.dat` строка `TROMServerOptions` — настройки хоста RMS.
- **Удалено из Ubuntu 2026-12-21 12:21** (`udalenie.sh`, ответ «да»):
  WindowsTask, Windows Tasks Service, ReaItekHD, Setup, Install, DRM\BnzGEzTzeDB,
  15 пустых случайных папок, temp.txt, D.txt, пустой Google\Chrome\updater.exe,
  RMS_settings, репак из корзины H2A1. `UltimateFix.bat` по указанному пути
  уже не было.
- **Дальше в Windows:** `scripts/ochistka.ps1` (PowerShell от администратора)
  удаляет задачи, ссылающиеся на пути вируса, автозапуск, DisallowRun, запись
  John, политики и исключения Defender от вируса, Deny-правила AppLocker,
  правила брандмауэра на файлы вируса. Ещё он проверяет процессы, hosts и не
  появились ли папки заново, а по желанию запускает быструю проверку Defender.
  Синтаксис проверен в pwsh 7 (парсер), регулярка проверена на путях вируса
  и на легальных задачах. Сохранён в UTF-8 с BOM для PowerShell 5.1.

## 2026-12-21 — Отчёт осмотра №2: как вирус защищался и удалённый доступ

- **Блокировка антивирусов, три слоя:**
  1. `ProgramData\WindowsTask\winlogon.bat` применяет **AppLocker**:
     `Set-AppLockerPolicy -XMLPolicy C:\ProgramData\WindowsTask\new.xml`.
     Правила хранятся в реестре (`HKLM\SOFTWARE\Policies\Microsoft\Windows\SrpV2`)
     и в `C:\Windows\System32\AppLocker`, поэтому удаления new.xml мало:
     политику нужно сбросить в Windows.
  2. `HKCU\...\Policies\Explorer\DisallowRun` — 27 имён установщиков
     антивирусов (ESET, Avast, HitmanPro, CureIt, Dr.Web, MBSetup, TDSSKiller…),
     создано 2026-12-11 12:42.
  3. Исключения и политики Defender (см. отчёт №1).
- **Удалённый доступ:** `ProgramData\Windows Tasks Service\winserv.exe`
  (10.6 МБ, 2021) + `settings.dat` + журнал `AppData\Roaming\RMS_settings\Logs\rms_log_2026-12.html`.
  Похоже на переименованный хост RMS (Remote Manipulator System). Запускается
  задачами `Wininet\winser/winsers`. RDP Wrapper не установлен, TermService
  штатный (termsrv.dll).
- **Скрытый пользователь:** `Winlogon\SpecialAccounts\UserList\John=0`
  (2026-12-11 12:43), но учётной записи John в SAM нет. Пользователи
  в SAM штатные: Администратор, Гость, DefaultAccount, WDAGUtilityAccount,
  WsiAccount и две учётки владельца.
- Прочий мусор вируса от 2026-12-11: 15 пустых папок из 12 случайных букв
  в ProgramData, `ProgramData\Install\del.bat, Del3.bat`, пустой
  `ProgramData\Google\Chrome\updater.exe` (0 байт), пустая `DRM\BnzGEzTzeDB`.
- `DemoService` (`Program Files (x86)\DemoService` с AuraInstallLog*.txt
  и `Common Files\InstallShield\DemoService`) датирован 2025-04-17, днём
  установки Windows. Вероятно, это компонент ASUS Aura, к вирусу не относится
  (не подтверждено).
- Установленная игра (`H2A1\Games\Attack on Titan 3`) по ClamAV чистая:
  1690 файлов, 11 минут. Репак пользователь уже переместил в корзину Ubuntu
  (`H2A1/.Trash-1000`), поэтому проверка по старому пути нашла 0 файлов.
- Скрипты: `poisk3.sh` (правила AppLocker, скрипты Install, журнал RMS),
  `udalenie.sh` (удаление утверждённого списка с подтверждением «да»).

## 2026-12-21 — Отчёт ручного поиска №1: что ClamAV пропустил

- **Дата заражения: 2026-12-11.** В этот день созданы задачи майнера,
  политики Defender, 10 папок из 12 случайных букв в ProgramData, `Install`,
  `temp.txt`, `D.txt`. В тот же день появились `AppData\Local\KoeiTecmo`
  (издатель Attack on Titan) и активность qBittorrent. Источник почти наверняка
  репак игры. Установленная игра лежит на H2A1 в `Games\Attack on Titan 3`.
- **ClamAV пропустил** в `ProgramData\WindowsTask`: `AppHost.exe` (3.8 МБ),
  `SRBHost.exe` (28.5 МБ), `WildHost.exe` (26 МБ), `audiodg.exe` (4.4 МБ),
  `new.xml`, `winlogon.bat`, папки `Autotune` и `Cache`. На AppHost и audiodg
  стоят исключения Defender, значит, это часть вируса. У части файлов
  расширенные ACL (`+` в `ls`): вирус защищает их от удаления.
- `ProgramData\Setup\bip39.txt` — словарь BIP39 для seed-фраз криптокошельков.
  Признак кражи криптовалюты, вместе с Nanocore.
- **Задачи планировщика вируса** (маскируются под папку Microsoft):
  `\Microsoft\Windows\WindowsBackup\{OnlogonCheck, ServiceManager, SystemSupport, WinlogonCheck}`
  (запускают ReaItekHD), `\Microsoft\Windows\Wininet\{winser, winsers}`
  (`ProgramData\Windows Tasks Service\winserv.exe`),
  `\Microsoft\Windows\MapInfoY\RecoveryHosts` (`ProgramData\Microsoft\DRM\BnzGEzTzeDB\MapInfoY.bat`).
- **Автозапуск:** HKLM Run «Realtek HD Audio» → ReaItekHD\taskhostw.exe.
- **Defender ослаблен:** исключения `C:\ProgramData` (и в Policies),
  файлы WindowsTask и ReaItekHD, `C:\Program Files\RDP Wrapper` (признак
  удалённого доступа по RDP). Политики: MpCloudBlockLevel=0,
  SpynetReporting=0, SubmitSamplesConsent=2.
- `AppData\Roaming\RMS_settings` от 2026-12-11: вероятно, следы RMS
  (Remote Manipulator System, средство удалённого доступа). Нужно проверить.
- hosts пустой. Папки автозагрузки чистые.
- Легальное у пользователя, не трогать: Hiddify, zapret (WinDivert в PROGRAMM\4.NETWORK\z7),
  Radmin VPN, Dr.Web из `D:\delete`, Moo0 SystemMonitor (WinRing0), Intel SUR
  (задача USER_ESRV_SVC_QUEENCREEK с powershell и task.bat — штатная задача Intel).
- Второй осмотр: `scripts/poisk2.sh` (содержимое папок, bat/xml, SAM, IFEO,
  политики, RDP Wrapper, RMS, DemoService, поиск репака).

## 2026-12-21 — Итоги проверки диска C ClamAV и разбор находок

- Статистика: 343 ГиБ, 1.38 млн файлов, 18.5 ч (около 5.3 МиБ/с, один поток
  `clamscan` с PUA по ntfs3). Найдено 189: удалено 36, PUA 153.
  **Вывод для других дисков:** полная проверка 4 ТБ при такой скорости заняла бы
  больше недели. Нужен выборочный скан (исполняемые файлы, скрипты, архивы)
  и/или несколько процессов параллельно (ОЗУ 31 ГБ позволяет).
- **Настоящий вирус** (все удалены):
  - `ProgramData\ReaItekHD\taskhost.exe`, `taskhostw.exe` (Win.Packed.Cerbu).
    В имени заглавная I вместо l: подделка под RealtekHD. Это известный майнер
    Monero на AutoIt. По описаниям закрепляется значениями Run «Realtek HD Audio»
    и «WindowsUpdateChecker» (`%LocalAppData%\Microsoft\WindowsUpdate\updatechecker.exe`).
    Источники: https://www.bleepingcomputer.com/virus-removal/remove-taskhostw.exe-and-windows-update-checker-miner ,
    https://blog.gridinsoft.com/realtekhd-taskhostw-exe-autoit-error/ , https://tria.ge/220823-zp8h3acfa6/behavioral1
  - `ProgramData\WindowsTask\AMD.exe`, `AppModule.exe` (Win.Coinminer.Generic),
    `MicrosoftHost.exe` (Win.Malware.Ursu). MicrosoftHost.exe в WindowsTask
    антивирусы называют майнером (Kaspersky HEUR:Trojan.Win32.Miner.gen,
    Microsoft Trojan:Win32/Tiggre). Источник: https://www.file.net/process/microsofthost.exe.html
  - `ProgramData\Setup\Packs.exe` (Win.Dropper.Nanocore). Nanocore — троян
    удалённого доступа (RAT). Считаем, что пароли могли утечь.
- **Почти наверняка ложные срабатывания** (удалены из-за `--remove`):
  - `Win.Trojan.APT_Trojan_Win_REDFLARE_1`: 24 файла `qemu-system-*.exe`
    эмулятора Android SDK (три копии папки emulator). Лечится переустановкой
    «Android Emulator» в SDK Manager.
  - `Win.Trojan.Generic-10060476-0`: Clipchamp.exe и FeedbackHub.exe
    (приложения Microsoft Store). Переустанавливаются из Store.
  - `Win.Malware.Alien-10037054-0`: `AacSetup_DRAM_AIO_CTI_1.0.8.3.exe`
    и его MSI-копии в `ProgramData\Package Cache` и `Windows\Installer`.
    По имени похоже на компонент подсветки фирменного ПО материнской платы.
  - `Win.Malware.Onlinegames`: NGEN-образ `FSharp.Compiler.Service.ni.dll`
    (Visual Studio), пересоздаётся сам.
- **PUA — все ложные или безвредные:** упаковщики (Pequake, Pseudosigner,
  Nspack на `mpengine.dll` самого Defender), `PUA.Win.File.Pemalform` на системных
  `mswsock.dll` и `sechost.dll`, `BorlandDelphiKo` на `win32u.dll`, `Xored` на JS
  и кэшах браузеров, `Outbrowse` на GPU-Z и Download Master, `Opencandy` на
  деинсталляторе VulkanRT. Майнеров среди PUA нет (нет Coinminer или Tool).
  **Системные DLL из PUA удалять нельзя: Windows сломается.**
- Почему важно: показывает, что `--remove` без разбора удаляет и легальные
  программы. Для других дисков, возможно, стоит взять другой режим.

## 2026-12-20 — Базы ClamAV из РФ: рабочий способ

- Вывод: Hiddify на Ubuntu 26.04 live в **режиме VPN** заворачивает весь трафик
  (ipinfo.io показал DE), и `freshclam` без настроек прокси скачал базы:
  daily 22 МБ, main 85 МБ, bytecode 0.3 МБ, около полутора минут.
- В режиме VPN смешанный прокси Hiddify (127.0.0.1:12334) не отвечал:
  `Download failed (7) Could not connect to server`. Режим «системный прокси»
  у пользователя ломал VPN. Значит, прокси в `freshclam.conf` не нужен.
- DNS-проверка версии баз (TXT-запись) идёт и без VPN, поэтому сообщение
  «database available for download» ещё не значит, что скачивание пройдёт.
- Предупреждение `Clamd was NOT notified: The RELOAD command is disabled`
  безвредно, когда используется `clamscan`, а не `clamd`.

## 2026-12-20 — freshclam: «штраф» после 403 и как его сбросить

- Вывод: служба `clamav-freshclam` стартует сразу после `apt install clamav`
  и без VPN получает 403 от CDN (в cf-ray суффикс `-DME`, московский узел Cloudflare).
  `freshclam` запоминает это в `/var/lib/clamav/freshclam.dat` и потом до даты
  окончания «штрафа» (около суток) даже не пытается скачать базы:
  «You are still on cool-down until after ...».
- Решение: `sudo systemctl stop clamav-freshclam && sudo rm -f /var/lib/clamav/freshclam.dat`,
  затем `sudo freshclam` через прокси. Файл создаётся заново.
- Ещё ошибки по ходу: `freshclam` без `sudo` падает на правах к
  `/var/log/clamav/freshclam.log`. В конфиге нужны `HTTPProxyServer` и `HTTPProxyPort`,
  а не два `HTTPProxyServer`.
- Откуда: вывод freshclam у пользователя, 2026-12-20.

## 2026-12-20 — Ubuntu 26.04 live: факты среды

- Ubuntu 26.04.1 live монтирует NTFS драйвером ntfs3 в `/run/media/ubuntu/<UUID или метка>`
  (не в `/media/ubuntu`). Диск Windows смонтировался rw, без гибернации.
- В репозитории 26.04 ClamAV 1.5.5: не устаревшая версия, CDN её не блокирует
  по признаку версии. `lsb_release` в live-сессии нет: версию видно на значке установщика.
- Hiddify: порт смешанного прокси у пользователя 12334 (вероятно, по умолчанию).
- Пользователь набирает команды вручную (в выводе была опечатка), а вывод
  присылает фото экрана. Длинные команды лучше копировать из чата, открытого
  в Firefox на Ubuntu, или скачивать скриптом.
- `reglookup -H -p <путь> <куст>`: путь от корня куста через `/`
  (`/Microsoft/Windows/CurrentVersion/Run`), вывод `ПУТЬ,ТИП,ЗНАЧЕНИЕ,MTIME`,
  кавычки кодируются как `%22`. Проверено на тестовых кустах из исходников hivex
  (`apt-get source hivex`, папка `images/`), их можно править через `hivexsh -w`.

## 2026-12-20 — Сетевые ограничения облачной сессии Claude

- Вывод: из облачной среды Claude не открываются `support.kaspersky.com`,
  `www.comss.ru`, `free.drweb.com` (DNS ENOTFOUND, домены вне разрешённого списка).
  Поиск (WebSearch) работает, но выдаёт только пересказ страниц.
- Почему важно: официальные инструкции Kaspersky и Dr.Web пользователь
  сверяет сам в Firefox на Ubuntu, а Claude опирается на пересказ из поиска.

## 2026-12-20 — Hiddify на Linux

- Вывод: у Hiddify есть сборки для Linux (`.deb`, AppImage) в релизах GitHub.
  Клиент принимает ссылки-подписки (Clash, sing-box, V2ray, Shadowsocks).
  Порт смешанного прокси по умолчанию подтвердить не удалось: смотреть в настройках.
- Откуда: https://github.com/hiddify/hiddify-app/releases ,
  https://hiddify.com/app/How-to-install-Hiddify-app ,
  https://www.blog.brightcoding.dev/2026/06/27/hiddify-the-revolutionary-multi-platform-proxy-client
- Почему важно: на этом клиенте держится обновление баз ClamAV из РФ.

## 2026-12-20 — ClamAV: PUA и удаление

- Вывод: поиск PUA (потенциально нежелательных программ) в ClamAV
  по умолчанию выключен, включается `--detect-pua=yes`. Среди категорий PUA есть
  `PUA.Win.Coinminer` и `PUA.Win.Tool`, то есть часть майнеров обычный скан не увидит.
- Откуда: https://docs.clamav.net/faq/faq-pua.html
- Вывод: ClamAV не лечит файлы. `--remove` удаляет файл целиком, а если угроза
  нашлась внутри архива, удаляется весь архив. Это известное поведение,
  отдельным источником в этой сессии не проверялось.
- Почему важно: без копии данных удалять безопаснее только по согласованию,
  поэтому PUA-проход делаем без удаления.

## 2026-12-20 — ClamAV заблокирован для РФ

- Вывод: с марта 2022 года CDN ClamAV (Cisco) отвечает 403 «Blocked by CDN»
  на российские IP, и `freshclam` не может скачать базы. Тот же 403 бывает
  у устаревших версий ClamAV, поэтому сначала проверить `clamscan --version`.
  У пользователя блокировка подтвердилась на практике.
- Обход: VPN или прокси (`HTTPProxyServer` и `HTTPProxyPort` в `freshclam.conf`)
  или зеркало (`DatabaseMirror`). Упоминаемые зеркала не проверены.
- Откуда: https://www.github.com/Cisco-Talos/clamav/issues/500 ,
  https://docs.clamav.net/faq/faq-freshclam.html ,
  https://noc.jinr.ru/en/info/mirr-clamav.php , https://habr.com/ru/post/655781
- Почему важно: без свежих баз ClamAV бесполезен.

## 2026-12-20 — Загрузочные антивирусы (Kaspersky, Dr.Web)

- Kaspersky Rescue Disk 2024 сканирует разделы с BitLocker, если ввести пароль,
  BEK-файл или ключ восстановления. Поддерживает только 64-битные процессоры.
  Источник: https://support.kaspersky.com/help/krd/2024/en-US/292681.htm
- Kaspersky Rescue Disk 2026 вышел, построен на Debian 13, прошивки оборудования
  встроены (по пересказу comss.ru: https://www.comss.ru/page.php?id=23050 ).
- Запись на флешку: официально через Rufus в Windows (ISO-режим, FAT32).
  Для Linux Касперский указывает `dd` (статья про KRD 18:
  https://support.kaspersky.com/14226 , по comss то же для 2026).
  По сообщению на форуме Касперского, ссылающемуся на документацию, KRD 24
  через Ventoy и в DD-режиме официально не поддерживается
  (https://support.kaspersky.com/krd/24/294012 ). Не перепроверено.
- Dr.Web LiveDisk бесплатный. Официальная программа записи на флешку сделана
  под Windows. Работает ли запись ISO через `dd` и поддерживается ли BitLocker,
  подтвердить не удалось. Источник: https://free.drweb.com/livecd/?lng=en
- Почему важно: это запасной путь, если ClamAV не справится.

## 2026-12-20 — Симптомы указывают на майнер

- Вывод: набор симптомов (нагрузка пропадает при открытии диспетчера задач,
  диспетчер закрывается, браузер закрывается на сайтах антивирусов, скачанный
  антивирус удаляется, удалённый файл восстанавливается) типичен для скрытого
  майнера с процессом-сторожем (служба, задача планировщика или второй процесс).
  Такие часто приходят с крякнутыми программами и читами, иногда вместе со стилером.
- Откуда: разбор симптомов. Конкретное семейство не определено.
- Почему важно: проверка с другой ОС обходит самозащиту вируса,
  потому что он в это время не запущен.
