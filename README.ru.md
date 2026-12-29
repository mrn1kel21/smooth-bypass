<div align="center">

<h1>Smooth U — Bypass Edition</h1>

<p>
  <a href="README.md">English</a> | <b>Русский</b>
</p>

<p>
  Форк <a href="https://github.com/Walifun/Smooth-U">Walifun/Smooth-U</a> (<b>v0.6.4</b>), основанного на <a href="https://github.com/fursonek/smooth">fursonek/smooth</a> (<b>v0.6.0</b>),<br>
  со встроенным островом обхода: <b>VPN (Xray-core)</b>, <b>Zapret</b> и <b>Telegram WS Proxy</b>.
</p>

<p>
  <a href="https://github.com/mrn1kel21/smooth-bypass/releases"><img src="https://img.shields.io/github/v/release/mrn1kel21/smooth-bypass?style=flat-square&color=f97316" alt="Release"></a>
  <a href="https://github.com/mrn1kel21/smooth-bypass/releases"><img src="https://img.shields.io/github/downloads/mrn1kel21/smooth-bypass/total?style=flat-square&color=22c55e&v=1" alt="Downloads"></a>
  <img src="https://img.shields.io/badge/Base-Smooth--U%200.6.4-8b5cf6?style=flat-square" alt="Base">
  <img src="https://img.shields.io/badge/Windows-10%20%2F%2011-0078D6?style=flat-square&logo=windows" alt="Windows">
  <img src="https://img.shields.io/badge/Rust-1.90%2B-DEA584?style=flat-square&logo=rust" alt="Rust">
  <img src="https://img.shields.io/badge/License-GPL--3.0-blue?style=flat-square" alt="GPL-3.0">
</p>

<br />
<img src="docs/images/ru/smooth-u-01-bar-ru.png" alt="Smooth U — Bypass Edition вся панель" width="880" />

</div>

---

## ✨ Что внутри

### Остров обхода (`[ 🛡 VPN | ⚡ | ✈ WS ]`)

<table>
  <tr>
    <td align="center"><b>VPN (Xray-core)</b><br /><img src="docs/images/ru/smooth-u-02-vpn-ru.png" alt="VPN menu" /></td>
    <td align="center"><b>Zapret (winws2)</b><br /><img src="docs/images/ru/smooth-u-03-zapret-ru.png" alt="Zapret menu" /></td>
    <td align="center"><b>Telegram WS Proxy</b><br /><img src="docs/images/ru/smooth-u-04-tg-ws-ru.png" alt="TG WS menu" /></td>
  </tr>
</table>

Все инструменты обхода собраны на одном компактном острове на панели — **`[ 🛡 VPN | ⚡ | ✈ WS ]`** — а установка, обновление и настройка выполняются во вкладке **Настройки → Обход**. Как и любой другой островок **Smooth U**, его можно перетаскивать на карточках предпросмотра и двигать по горизонтали в **Настройки → Панель**.

| Модуль | Движок | Возможности |
| :--- | :--- | :--- |
| **VPN** | [Xray-core](https://github.com/XTLS/Xray-core) (`v26.11.9`) | Парсинг подписок **Happ (JSON)** в фоновом потоке (без зависаний интерфейса), сохранение активного сервера при обновлении, группировка (`SMART`, `BRIDGE`, `LTE`, `Other`), векторные флаги стран в меню и подсказках, переключатель системного прокси Windows, лог в `vpn\xray.log`, защита от включения мёртвого прокси при падении `xray.exe`. |
| **Zapret** | [zapret-discord-youtube](https://github.com/Flowseal/zapret-discord-youtube) (`winws2.exe`) | Автосканирование `general*.bat` с натуральной сортировкой (`ALT2` перед `ALT10`), чтение `game_filter.enabled` и `youtube_ws.enabled`, скрытый запуск (с автоматическим UAC при необходимости), нативный выбор папки (**Обзор…**), проверка `bin\winws2.exe` и запуск `service.bat`. |
| **TG WS** | [tg-ws-proxy-rs](https://github.com/valnesfjord/tg-ws-proxy-rs) | Фоновый локальный MTProto WS-прокси (без лишних окон и значков в трее), автогенерация 32-hex секрета, подключение в Telegram в один клик (`tg://proxy?...`), копирование ссылки, выбор локального порта (перезапуск на лету), резервный режим Cloudflare и лог в `tg-ws-proxy.log`. |

#### Особенности Bypass-модулей
- 📥 **Установка в один клик** — `Xray-core`, `Zapret` и `tg-ws-proxy-rs` скачиваются и распаковываются прямо из **Настройки → Обход** через встроенные в Windows `curl.exe` и `tar.exe` (без сторонних зависимостей).
- ⚡ **Асинхронное обновление подписки** — загрузка Happ JSON работает в отдельном потоке и не блокирует панель или окно настроек.
- 🚫 **Защита от «мёртвого» прокси** — если `xray.exe` сразу завершился с ошибкой, системный прокси Windows не включается, а причина из `xray.log` показывается в уведомлении.
- 🧹 **Чистое завершение** — при выходе из Smooth U процессы `xray.exe`, `winws2.exe` и `tg-ws-proxy.exe` останавливаются, а системный прокси выключается.
- 🌍 **Локализация** — все строки модуля переведены на английский, русский и польский в рамках новой системы из 16 языков (`crates/core/src/lang/`).
- 🛡️ **Автообновление с оригинала выключено по умолчанию** — `general.updates = false`, чтобы релизы апстрима не перезаписали модифицированную сборку.

---

### Функции апстрима (Smooth U `0.6.4` и Smooth `0.6.0`)

Поскольку форк собран прямо поверх **[Walifun/Smooth-U](https://github.com/Walifun/Smooth-U)** (`0.6.4`) и **[fursonek/smooth](https://github.com/fursonek/smooth)** (`0.6.0`), все возможности оригинала полностью сохранены:

- **Из [Walifun/Smooth-U](https://github.com/Walifun/Smooth-U) (`0.6.4`):**
  - **Liquid Glass** (Direct3D 11) с 8 оптическими настройками (преломление, глубина линзы, дисперсия, матовость, угол света, блики, рассеивание, прозрачность рамки) и плавный режим анимации **Fluid**.
  - **Гибкая настройка панели** — карточки предпросмотра для сортировки островков перетаскиванием, независимая горизонтальная позиция, настройка тени панели, задержка скрытия (`0–3000 мс`) и **компактная строка состояния** при скрытой панели.
  - **Переключатель раскладки/IME** рядом с часами, островок **Заряд устройств**, вкладка **Прокрутка**, **папки в меню Пуск** и очистка корзины, меню Bluetooth-устройств, опциональная загрузка обложек альбомов, постоянные уведомления («Не скрывать») и оповещения о низком заряде.
- **Из [fursonek/smooth](https://github.com/fursonek/smooth) (`0.6.0`):**
  - Плавающая стеклянная панель и трансформируемая капсула (плеер, таймер/фокус, буфер, задачи, уведомления, календарь, история буфера обмена, перетаскивание скриншотов).
  - **16 языков интерфейса**, угловая кнопка **Показать рабочий стол**, немодальные **Настройки**, поддержка клавиш в полноэкранных играх (`Win`, `Alt+Tab`, `Win+N`, `Win+Ctrl+V`), лимиты ИИ (T3 Code, приложение Claude и Claude Code, Codex), улучшенное восстановление после перезапуска Проводника.

---

## 🎮 Управление островом

| Кнопка | ЛКМ | ПКМ |
| :--- | :--- | :--- |
| **`🛡 VPN`** | Включить / отключить VPN | Список серверов с флагами стран, отключение, фоновое обновление подписки |
| **`⚡` (Zapret)** | Включить / отключить Zapret | Выбор стратегии (`ALT`…`ALT10`), запуск `service.bat` |
| **`✈ WS` (Telegram)** | Включить / отключить TG WS Proxy | Вкл/выкл, открыть в Telegram, скопировать ссылку, открыть настройки Обхода |

---

## 🚀 Быстрый старт

1. Скачайте `smooth.exe` со страницы [Releases](https://github.com/mrn1kel21/smooth-bypass/releases) и запустите.
2. Откройте **Настройки → Обход** (ПКМ по панели → Настройки).
![Настройки → Обход](docs/images/ru/smooth-u-05-settings-ru.png)
3. Нажмите **«Скачать»** рядом с нужными компонентами:
   - **Xray-core** — для VPN (`v26.11.9`);
   - **Zapret** — скачается в `%LOCALAPPDATA%\Smooth U\zapret` *(или нажмите **«Обзор…»**, чтобы выбрать свою папку)*;
   - **tg-ws-proxy-rs** — для Telegram WS Proxy.
4. Для **VPN** вставьте ссылку подписки (Happ JSON) и нажмите **«Обновить»**.
5. Для **Telegram** нажмите **«Открыть в Telegram»** — клиент сам предложит подключить локальный прокси.

> **SmartScreen и антивирус:** бинарник не подписан сертификатом, поэтому при первом запуске Windows может показать предупреждение (*Подробнее → Выполнить в любом случае*). Некоторые антивирусы также ложно реагируют на `WinDivert` / `winws2.exe` и `xray.exe` — при необходимости добавьте `%LOCALAPPDATA%\Smooth U` в исключения.

---

## 🔄 Перенос данных со старого Smooth-Bypass (`0.5.0`)

**Smooth U** использует отдельную папку данных (`%LOCALAPPDATA%\Smooth U\`), поэтому старые настройки и скачанные бинарники из `%LOCALAPPDATA%\Smooth\` не подтягиваются автоматически. Скопировать их (не удаляя старую папку) можно так:

```powershell
New-Item -ItemType Directory -Force "$env:LOCALAPPDATA\Smooth U" | Out-Null
Copy-Item "$env:LOCALAPPDATA\Smooth\vpn" "$env:LOCALAPPDATA\Smooth U\" -Recurse -Force
Copy-Item "$env:LOCALAPPDATA\Smooth\tg-ws-proxy" "$env:LOCALAPPDATA\Smooth U\" -Recurse -Force
Copy-Item "$env:LOCALAPPDATA\Smooth\config.toml" "$env:LOCALAPPDATA\Smooth U\config.toml" -Force
```

*(Если перенесли старый `config.toml`, проверьте, что в **Настройки → О программе** отключён поиск новых версий.)*

---

## 🗂 Где хранятся данные и логи

Все файлы находятся в `%LOCALAPPDATA%\Smooth U\` *(открывается через **Настройки → Конфиденциальность → Открыть папку**)*:

```text
%LOCALAPPDATA%\Smooth U\
├── config.toml            # Настройки Smooth U, ссылка подписки, путь к Zapret, порт/секрет TG
├── vpn\
│   ├── xray.exe           # Xray-core v26.11.9
│   ├── subscription.json  # Кэш подписки Happ (JSON)
│   ├── active.json        # Активный конфиг сервера
│   └── xray.log           # Лог последнего запуска Xray
├── zapret\                # Установленный Zapret (если скачан через Smooth U)
└── tg-ws-proxy\
    ├── tg-ws-proxy.exe    # tg-ws-proxy-rs
    └── tg-ws-proxy.log    # Лог Telegram WS Proxy
```

---

## 🛠 Сборка из исходников

Требуется **Rust 1.90+** (Windows 10/11, x64):

```powershell
git clone https://github.com/mrn1kel21/smooth-bypass.git
cd smooth-bypass
cargo test --workspace
cargo build --release
```

Готовый файл появится в:
```text
target\release\smooth.exe
```

---

## 🩺 Частые проблемы

- **VPN запускается, но сайты не открываются:**  
  Проверьте `%LOCALAPPDATA%\Smooth U\vpn\xray.log`. В проекте зафиксирован **Xray-core `v26.11.9`**, так как в `v26.12.22` удалили `settings.vnext`/`servers`, который ещё используется во многих подписках. Если обновляли `xray.exe` вручную — нажмите **«Обновить»** во вкладке **Обход**.
- **Telegram бесконечно пишет «Соединение…»:**  
  Выключите **«Резерв через Cloudflare»** (чтобы шёл прямой WS) или запустите диагностику в PowerShell:
  ```powershell
  cd "$env:LOCALAPPDATA\Smooth U\tg-ws-proxy"
  .\tg-ws-proxy.exe --check --default-domains
  Get-Content .\tg-ws-proxy.log -Tail 30
  ```
- **Zapret не запускается или не видит конфиги:**  
  Убедитесь, что в выбранной папке есть `general*.bat` и `bin\winws2.exe`.
- **Liquid Glass нагружает старую видеокарту:**  
  В **Настройки → Внешний вид → Фон** переключите с **Liquid** на **Живой** или **Обои**.

---

## 🙏 Благодарности и лицензия

- Базовый форк (Smooth U `0.6.4`): **[Walifun/Smooth-U](https://github.com/Walifun/Smooth-U)**
- Оригинальный проект (Smooth `0.6.0`): **[fursonek/smooth](https://github.com/fursonek/smooth)**
- VPN-ядро: **[XTLS/Xray-core](https://github.com/XTLS/Xray-core)**
- Zapret-сборка: **[Flowseal/zapret-discord-youtube](https://github.com/Flowseal/zapret-discord-youtube)**
- Telegram WS Proxy: **[valnesfjord/tg-ws-proxy-rs](https://github.com/valnesfjord/tg-ws-proxy-rs)** (порт [Flowseal/tg-ws-proxy](https://github.com/Flowseal/tg-ws-proxy))

Распространяется под лицензией **GPL-3.0** — см. [`LICENSE`](LICENSE).  
Проект независимый и не связан с Microsoft, Telegram или VPN-сервисами.