#!/usr/bin/env bash
set -euo pipefail
umask 022
base=/opt/smooth-u/mirror
site=${1:-/opt/smooth-u/current}
src=$(cd -- "$(dirname -- "$0")" && pwd)
[[ $(uname -s) == Linux && $EUID == 0 ]] || { echo "请用 sudo bash 执行"; exit 1; }
[[ -d /run/systemd/system ]] || { echo "需要 systemd"; exit 1; }
for tool in systemctl curl openssl python3 useradd; do
  command -v "$tool" >/dev/null || { echo "缺少 $tool"; exit 1; }
done
[[ -d "$site" && -f "$site/index.html" ]] || { echo "请传入官网实际根目录作为第一个参数"; exit 1; }
if [[ -e "$site/updates" || -L "$site/updates" ]]; then
  [[ $(readlink "$site/updates" || true) == "$base/data/public" ]] || { echo "已有其他 updates 目录，未覆盖"; exit 1; }
fi
[[ ! -L /opt/smooth-u && ! -L "$base" && ! -L "$base/data" ]] || exit 1
[[ -d /opt/smooth-u ]] || mkdir -m 755 /opt/smooth-u
for path in /opt/smooth-u "$base"; do
  if [[ -e "$path" ]]; then
    [[ $(stat -c %u "$path") == 0 && -z $(find "$path" -maxdepth 0 -perm /022 -print) ]] || { echo "安装目录必须由 root 管理且不可由其他用户写入"; exit 1; }
  fi
done
if [[ -e "$base" && ! -f "$base/.managed" ]]; then echo "目标目录已被占用"; exit 1; fi
if ! id smooth-u-sync >/dev/null 2>&1; then
  useradd --system --user-group --no-create-home --home-dir /nonexistent --shell /usr/sbin/nologin smooth-u-sync
elif [[ ! -f "$base/.managed" ]]; then
  echo "同名系统账号已存在，停止安装"; exit 1
fi
install -d -m 755 "$base"
touch "$base/.managed"
install -d -m 755 -o smooth-u-sync -g smooth-u-sync "$base/data"
for file in sync.py update-key.hex v0.6.3.json; do
  install -m 644 "$src/$file" "$base/$file"
done
cat >/etc/systemd/system/smooth-u-sync.service <<'UNIT'
[Unit]
Description=Mirror signed Smooth U releases
After=network-online.target
Wants=network-online.target

[Service]
Type=oneshot
User=smooth-u-sync
Group=smooth-u-sync
UMask=0022
ExecStart=/usr/bin/python3 -I -B /opt/smooth-u/mirror/sync.py
TimeoutStartSec=4min
NoNewPrivileges=yes
PrivateTmp=yes
ProtectSystem=strict
ProtectHome=yes
ReadWritePaths=/opt/smooth-u/mirror/data
UNIT
cat >/etc/systemd/system/smooth-u-sync.timer <<'UNIT'
[Unit]
Description=Check for stable Smooth U releases every five minutes

[Timer]
OnBootSec=60s
OnUnitActiveSec=5min
AccuracySec=10s
Unit=smooth-u-sync.service

[Install]
WantedBy=timers.target
UNIT
if [[ ! -L "$site/updates" ]]; then ln -s "$base/data/public" "$site/updates"; fi
systemctl daemon-reload
systemctl enable --now smooth-u-sync.timer
systemctl start smooth-u-sync.service || { journalctl -u smooth-u-sync.service -n 16 --no-pager; exit 1; }
if curl -fsS --max-time 15 https://smoothu.walifun.com/updates/latest.json | cmp -s - "$base/data/public/latest.json"; then
  echo "签名清单已上线，自动同步已启用。"
else
  echo "同步完成，但外网校验未通过。请检查站点根目录、符号链接、HTTPS 和 CDN 缓存。"
  exit 2
fi
