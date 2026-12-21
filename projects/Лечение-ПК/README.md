# Лечение-ПК

Консультация по лечению домашнего ПК с Windows от вируса (предположительно
скрытого майнера) с загрузочной флешки Ubuntu. Claude к ПК не подключён:
он даёт команды, пользователь выполняет их сам и присылает вывод.

## Стек

- Ubuntu с флешки (live-сессия): терминал, `apt`.
- ClamAV: основной сканер. Базы обновляются через VPN-клиент Hiddify.
- Kaspersky Rescue Disk: запасной сканер со второй флешки.

## Запуск

Подробный план и решения в [CLAUDE.md](CLAUDE.md).
Команды выдаются по шагам в чате, а проверенные записываются сюда.

### Шаг 0. Диагностика (терминал Ubuntu: Ctrl+Alt+T)

```bash
lsb_release -ds; uname -m; free -h
lsblk -o NAME,SIZE,FSTYPE,LABEL,MOUNTPOINT
findmnt -t ntfs,ntfs3,fuseblk -o TARGET,SOURCE,FSTYPE,OPTIONS
```

### Шаг 1. ClamAV и утилита для чтения реестра Windows

```bash
sudo add-apt-repository -y universe
sudo apt update
sudo apt install -y clamav reglookup
sudo systemctl stop clamav-freshclam   # иначе он сам полезет за базами без VPN и займёт блокировку
clamscan --version
```

### Шаг 2. VPN-клиент Hiddify

1. В Firefox открыть https://github.com/hiddify/hiddify-app/releases
   и скачать из последнего релиза пакет для Debian/Ubuntu x64 (`.deb`).
2. Установить:
   ```bash
   sudo apt install -y "$(xdg-user-dir DOWNLOAD)"/Hiddify*.deb
   ```
3. Запустить Hiddify, добавить профиль по ссылке-подписке (код подписки
   никому не показывать), подключиться в режиме прокси.
4. В настройках Hiddify найти порт смешанного прокси (mixed port).

### Шаг 3. Обновление баз ClamAV через VPN Hiddify

Сработало так: Hiddify в **режиме VPN** (TUN), прокси в `freshclam.conf` не нужен.
В режиме VPN порт смешанного прокси (12334) не отвечал: ошибка `(7) Could not connect`.

```bash
wget -qO- https://ipinfo.io/country; echo                 # должно быть НЕ RU
sudo sed -i '/^HTTPProxy/d' /etc/clamav/freshclam.conf     # убрать прокси, если добавляли
sudo systemctl stop clamav-freshclam
sudo rm -f /var/lib/clamav/freshclam.dat                   # сброс «штрафа» после 403 без VPN
sudo freshclam                                             # только с sudo
```

Результат 2026-12-20: daily 28217, main 63, bytecode 339, всё скачалось через DE.

### Шаг 4. Проверка диска Windows ClamAV (главное)

Скрипт [scripts/skan.sh](scripts/skan.sh) запускает один проход `clamscan`
с PUA. Обычные угрозы удаляет сразу, как только найдёт (`<имя>-udaleno.txt`),
PUA и Heuristics только пишет в отчёт (`<имя>-pua.txt`). Пропускает pagefile,
hiberfil, swapfile и System Volume Information. Отчёты лежат в `/home/ubuntu/skan/`.
Проверен на тестовых сигнатурах (.hdb): удаление, архивы, PUA, исключения,
кириллица и пробелы в путях.

```bash
wget -O ~/skan.sh "https://raw.githubusercontent.com/Andomsky/Workspace/ccr-492076b9-guhiie/projects/Лечение-ПК/scripts/skan.sh"
sudo bash ~/skan.sh /run/media/ubuntu/661E25191E24E431 windows
```

### Шаг 4б. Проверка папки репака игры на диске H2A1 (только отчёт)

```bash
udisksctl mount -b /dev/disk/by-label/H2A1
wget -O ~/skan.sh "https://raw.githubusercontent.com/Andomsky/Workspace/ccr-492076b9-guhiie/projects/Лечение-ПК/scripts/skan.sh"
sudo bash ~/skan.sh "/run/media/ubuntu/H2A1/Attack on Titan 3 [Repack by SeleZen]" igra otchet
```

### Шаг 5. Ручной поиск следов вируса (по желанию, только чтение)

Скрипт [scripts/ruchnoy-poisk.sh](scripts/ruchnoy-poisk.sh) собирает в `~/otchet1.txt`
hosts, задачи планировщика с командами, автозапуск HKLM и HKCU, исключения
и политики Defender, службы не из System32, папки автозагрузки, свежие папки
в ProgramData и AppData. Можно запускать во второй вкладке терминала, пока идёт
проверка. Проверен на тестовых данных: задачи в UTF-16, тестовые кусты реестра.

```bash
wget -O ~/poisk.sh "https://raw.githubusercontent.com/Andomsky/Workspace/ccr-492076b9-guhiie/projects/Лечение-ПК/scripts/ruchnoy-poisk.sh"
bash ~/poisk.sh /run/media/ubuntu/661E25191E24E431
```

## Статус

В работе. 2026-12-21: диск C проверен ClamAV, найдены и удалены из Ubuntu
майнеры (ReaItekHD, WindowsTask), дроппер Nanocore, RMS (удалённый доступ)
и мусор вируса. Дальше: `scripts/ochistka.ps1` в Windows от администратора,
проверка симптомов. Kaspersky Rescue Disk — если симптомы останутся.