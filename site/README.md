# Rogein site (local MVP)

Витрина прошедших стартов: Vue + Axum + PostgreSQL + nginx.

Локальная БД:

```
postgres://rogain:rogain@127.0.0.1:5432/rogain
```

## Запуск API

```bash
cd site/api
cp .env.example .env   # уже совпадает с локальным Postgres
cargo run
```

Людей на первом этапе создаёт команда на машине с БД (пароль спросит сама, в историю shell не попадёт):

```
cargo run -- userctl create --email owner@malahit.local --role owner
cargo run -- userctl list
```

Не HTTP. На сервере не `cargo run` (подхватит пароль `rogain` из примера). Из каталога сервиса:

```
sudo -u malahit bash -lc 'cd /home/webdir/malahit/run && ./rogein-site-api userctl create --email you@malahit.local --role owner'
```

См. `docs/site-admin.md` §5.1.

После создания owner: `/admin/login`, календарь стартов — `/admin/calendar`, сотрудники — `/admin/users` (приглашение по email). Публичная страница: `/calendar`.

Приглашения: `POST /api/admin/users`, ссылка `/admin/invite/{token}`. Смена пароля: `/admin/password`; сброс: `/admin/forgot` → `/admin/reset/{token}`. Письма: `MAIL_DRIVER=auto|resend|smtp` (`RESEND_API_KEY` или `SMTP_*`, плюс `MAIL_FROM`, `PUBLIC_BASE_URL` / `SITE_ORIGIN`); без почты ссылка invite возвращается в ответе API.

API: `http://127.0.0.1:18790` (8080/8090 на этой машине уже заняты)

- `GET /api/health`
- `GET /api/events?kind=rogaine|orient&from=YYYY-MM-DD&to=YYYY-MM-DD&page=1&per_page=20`
- `GET /api/upcoming` — анонсы (`status=announced`, ещё без опубликованных результатов)
- `GET /api/events/{slug}`
- `GET /api/events/{slug}/participants/{source_id}`
- `PUT /api/events/{slug}` — JSON результатов, заголовок `Authorization: Bearer dev-token`.
  Если есть `upcoming_events` с тем же `slug`, анонс становится `completed` и пропадает из календаря.
- `PUT /api/events/{slug}/map` — сырая карта (`Content-Type`, `X-Map-File-Name`, опционально `X-Map-Width` / `X-Map-Height`)
- `PUT /api/live/{slug}` — live-снимок с финиша, тот же JSON и Bearer. Не трогает архивный `published`.
- `GET /api/live/{slug}` — текущие online-результаты.
- `GET /api/live/{slug}/participants/{source_id}` — карточка участника online-старта.
- `GET /api/live/{slug}/stream` — SSE (`event: revision`). Страница `/live/{slug}` не в меню.
- `GET /api/field/{slug}/hello` — cloud field-sync: Bearer + `X-RogeIn-Field-Code`.
- `GET /api/field/{slug}/ops?cursors={…}` — хвост журнала после курсоров.
- `POST /api/field/{slug}/ops` — пачка ops (`{"ops":[…]}`), idempotent по `op_id`.
- `POST /api/field/{slug}/publisher` — захватить роль live-издателя (`force` при перехвате).
- `DELETE /api/field/{slug}/publisher` — снять роль (только владелец).

Из десктопа: Настройки → «Публикация на сайт». Адрес и токен лежат в
`site_publish.json` в папке данных программы и не сбрасываются при завершении старта.

`results.participant_id` — суррогат сайта (`participants.id`).
Связь с десктопом — `participants.source_id`.
У участника отдельно: `bib`, `chip_physical`, `chip_logical`.

## Демо-старт

```bash
curl -X PUT http://127.0.0.1:18790/api/events/schukino-demo \
  -H "Authorization: Bearer dev-token" \
  -H "Content-Type: application/json" \
  --data-binary @examples/demo-event.json
```

## Запуск сайта

```bash
cd site/web
npm install
npm run dev
```

Открыть `http://127.0.0.1:5174`

Тексты и контакты — плейсхолдеры в `site/web/src/content/site.ts`.

Vite проксирует `/api` и `/media` на Axum.

## Android APK для команды

Страница в личном кабинете: `/admin/app` (прод: https://malahit-sprint.ru/admin/app).
Скачивание только после входа: `GET /api/admin/app/download`.

- Метаданные: `site/android-app/version.json` (в git).
- Файл: `site/android-app/rogein-chip.apk` (не в git).
- На сервере каталог `ANDROID_APP_DIR` (по умолчанию `/home/webdir/malahit/android-app`).

```bash
./gradlew -p android :app:assembleRelease
./site/deploy/publish-android-apk.sh \
  android/app/build/outputs/apk/release/app-release.apk
# закоммитить version.json; на сервере — deploy/deploy-release.sh
```

CI: GitHub Actions `Android release` (тег `android-v*`) или GitLab job `build:android`.
Подробности — `android/README.md`.

## nginx (как в проде, опционально)

Сначала `npm run build` в `site/web`, затем подключить `site/nginx/localhost.conf`.
Вход: `http://127.0.0.1:8088`
