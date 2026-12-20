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

### Шаг 3. Обновление баз ClamAV через прокси Hiddify

```bash
P=ПОРТ_ИЗ_HIDDIFY
printf 'HTTPProxyServer 127.0.0.1\nHTTPProxyPort %s\n' "$P" | sudo tee -a /etc/clamav/freshclam.conf
sudo freshclam
```

## Статус

В работе.
