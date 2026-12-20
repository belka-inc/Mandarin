# 🍊 Mandarin

<p align="center">
  <img src="https://github.com/Buqet/source/blob/d95c956fb2f84ce55578a1a1ededa3a4a06fc0f6/photo/Mandarin-bez-fona.png?raw=true" alt="Mandarin Logo" width="200">
</p>

<p align="center">
  <strong>Self-contained Rust stack для веб-браузера и графики</strong><br>
  <em>«Mandarin можно убрать последние 3 буквы»</em>
</p>

---

## 📖 О проекте

**Mandarin** — это экосистема проектов, написанных на **чистом Rust** без использования иностранного кода (C/C++ библиотек). Основная цель — создать самодостаточный стек для работы с вебом и графикой, где каждый компонент является first-party крейтом, опубликованным на crates.io.

В рамках репозитория развиваются два ключевых направления:

### 🌐 Argus — веб-браузер на чистом Rust

**Argus** — это кульминация философии «no-foreign-code». В то время как большинство браузеров собирают десятки C/C++ библиотек, Argus построен на собственных крейтах:

| Крейт | Роль | Что даёт Argus |
|---|---|---|
| [`kataan`](https://docs.rs/kataan) | JS/WASM движок | Исполнение ECMAScript + WebAssembly, GC-куча, realms, event-loop |
| [`rsurl`](https://docs.rs/rsurl) | curl-in-Rust | HTTP/1.1·2·3, WebSocket, cookies, proxy, FTP и др. |
| [`purecrypto`](https://docs.rs/purecrypto) | Крипто-тулкит | TLS 1.2/1.3, X.509, AEAD, RSA/EC, пост-квантовые примитивы |
| `oxideav` | Медиа-стек | Демуксинг и декодирование аудио/видео |

Поверх этих крейтов Argus добавляет всё, что нужно браузеру: HTML-парсер и DOM, CSS-парсер и движок стилей, layout-движок, CPU-растеризатор и компоновщик, многопроцессную архитектуру безопасности, мост JS↔DOM, хранилище, управление навигацией/сессиями, а также **оконный GUI-шелл** и **headless-поверхность для автоматизации**.

> **Статус:** Argus загружает, рендерит, исполняет скрипты и навигирует по реальным веб-страницам. Фазы 0–1 практически завершены, Фазы 2–3 начаты.

### 🎨 Mandarin — графическая библиотека

Вторая часть проекта — **Mandarin** — представляет собой набор модулей для работы с графикой, типографикой и пользовательским интерфейсом:

- **`engine`** — движок рендеринга
- **`typography`** — типографика и метрики шрифтов
- **`ui`** — компоненты пользовательского интерфейса
- **`graphics`** — холст (`canvas`), кэш (`cache`), шрифты (`fonts`), фигуры (`shapes`), текст (`text`)

Эти модули используются как в самом Argus, так и могут применяться в других Rust-проектах.

---

## 🚀 Быстрый старт

### Требования

- **Rust** (edition 2021 или новее)
- **Cargo**

### Сборка и запуск

```bash
# Клонируем репозиторий
git clone https://github.com/Buqet/Mandarin.git
cd Mandarin

# Сборка Argus (браузера)
cd argus
cargo build --release

# Сборка Mandarin (графической библиотеки)
cd ../mandarin
cargo build --release
```

### Запуск тестов

```bash
# Тесты для Mandarin
cd mandarin
cargo test

# Конкретный тест метрик шрифтов
cargo test --test font_metrics
```

---

## 🗂️ Структура проекта

```text
Mandarin/
├── argus/                  # Веб-браузер на чистом Rust
│   ├── src/                # Исходный код браузера
│   └── Cargo.toml
├── mandarin/               # Графическая библиотека
│   ├── assets/             # Шрифты, иконки, страницы
│   ├── graphics/           # Рендеринг: canvas, fonts, shapes, text
│   ├── src/
│   │   ├── engine/         # Движок
│   │   ├── typography/     # Типографика
│   │   ├── ui/             # UI-компоненты
│   │   └── main.rs
│   ├── tests/              # Тесты (вкл. font_metrics.rs)
│   └── Cargo.toml
├── LICENSE
└── README.md
```

---

## 🧩 Ключевые особенности

- ✅ **Чистый Rust** — никаких C/C++ зависимостей в основном стеке
- ✅ **Модульная архитектура** — браузер (Argus) и графика (Mandarin) разделены, но дополняют друг друга
- ✅ **Собственные крейты** — `kataan`, `rsurl`, `purecrypto`, `oxideav` и др.
- ✅ **Активная разработка** — коммиты датируются декабрём 2026 года
- ✅ **Тестирование** — включая тесты метрик шрифтов

---

## 🤝 Вклад

Проект находится в активной фазе разработки. Если хочешь внести вклад:

1. Форкни репозиторий
2. Создай ветку для своей фичи (`git checkout -b feature/amazing-feature`)
3. Закоммить изменения (`git commit -m 'Add amazing feature'`)
4. Отправь в форк (`git push origin feature/amazing-feature`)
5. Открой Pull Request

---

## 📄 Лицензия

Проект распространяется под лицензией, указанной в файле [LICENSE](https://github.com/Buqet/Mandarin/blob/main/LICENSE).

---

<p align="center">
  <em>«Авторы: Buqet, belka-developer»</em> 🍊
</p>