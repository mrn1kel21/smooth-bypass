# Smooth U 备用更新源

客户端先查 GitHub 最新正式版。网络超时、限流或响应无效时，自动读取 https://smoothu.walifun.com/updates/latest.json 。若版本来自备用源，就先下载镜像文件。下载失败、大小或 SHA-256 不符时会改用另一来源重试同一个版本。两个来源都不可用时保留原程序。更新仍需用户确认。

## 首次部署

适用于 Linux、systemd、Python 3.8+、OpenSSL、curl 和已有 HTTPS 官网。需要服务器能访问 api.github.com、github.com 以及 GitHub 的 Release 下载服务。服务器不需要登录 GitHub，也不需要发布签名私钥。

1. Ubuntu 或 Debian 如缺依赖，运行 `sudo apt-get update && sudo apt-get install -y python3 curl openssl ca-certificates`。
2. 用 Termius 的 SFTP 把本地生成的 `install-smooth-u-mirror.sh` 上传到自己的主目录。运行 `sudo bash ~/install-smooth-u-mirror.sh`。也可以把源码的 scripts/mirror 目录完整上传，再执行 `sudo bash ~/mirror/install.sh`。
3. 默认网站根目录为 `/opt/smooth-u/current`。若使用其他根目录，请加参数，例如 `sudo bash ~/install-smooth-u-mirror.sh /www/wwwroot/smoothu.walifun.com`。脚本要求网站根目录含 index.html。已有其他 updates 路径时会停止。
4. 脚本创建专用账号 smooth-u-sync 和 systemd 服务，写入 `/opt/smooth-u/mirror`，把站点的 updates 软链接到 `/opt/smooth-u/mirror/data/public`。它不会更改现有 Web 服务、域名或证书。若网站重新部署后 current 切换到新目录，请重新执行安装脚本补挂链接，或使用下面的固定映射。
5. 如果使用 Cloudflare 或其他 CDN，让 `/updates/latest.json` 绕过缓存，整个 `/updates/*` 不要弹出人机验证或登录页面。确保 EXE、ZIP 和 JSON 均可匿名 GET 下载。

## 检查

```bash
sudo systemctl status smooth-u-sync.timer --no-pager
sudo journalctl -u smooth-u-sync.service -n 20 --no-pager
curl -fsS https://smoothu.walifun.com/updates/latest.json | python3 -c 'import json,sys;print(json.loads(json.load(sys.stdin)["payload"])["tag"])'
```

成功时返回当前版本号。首次可用 v0.6.3，安装脚本附带此版的签名清单。已公开的原版 0.6.3 客户端只会访问 GitHub，需要先手动升级到包含切源逻辑的程序。

若定时器正常但外网返回 404、403 或 HTML，请检查站点是否允许读取链接目录。也可将下面的固定映射加到官网现有 Nginx HTTPS server 块，先用 `sudo nginx -t` 检查，通过后再用 `sudo systemctl reload nginx`。如使用容器，需将 public 目录只读挂载到容器内对应位置。

```nginx
location ^~ /updates/ {
    alias /opt/smooth-u/mirror/data/public/;
    autoindex off;
    add_header Cache-Control "no-cache" always;
}
```

## 后续发布

将本次客户端代码、scripts/mirror 全目录和 .github/workflows/release.yml 一起提交。之后照常发布新的 vX.Y.Z 标签，更新 Cargo.toml、Cargo.lock 和 CHANGELOG.md 必须在打标签前完成。自动发布流程使用仓库机密 SMOOTH_U_UPDATE_SIGNING_KEY 生成 update.json，随正式版一起上传。请勿在其他流程打印机密或把私钥放在下载服务器上。不要直接替换公钥，否则旧客户端无法验证新签名。

定时器每 5 分钟检查一次最新正式 Release。只同步签名清单、Smooth-U.exe 和 Smooth-U-x64.zip，不同步源代码、开发分支、草稿或预发布版。服务器先检查签名与文件哈希，再核对压缩包里的程序，最后原子替换 latest.json。下载失败时保留此前发布的版本。版本目录保留，不自动删除。更换程序时请使用新版本号，避免覆盖已有同版本文件。

- 立即同步一次用 `sudo systemctl start smooth-u-sync.service`。
- 暂停自动同步用 `sudo systemctl disable --now smooth-u-sync.timer`。现有文件仍可下载。
- 恢复自动同步用 `sudo systemctl enable --now smooth-u-sync.timer`。
