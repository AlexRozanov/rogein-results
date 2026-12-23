# Малахит Чип (Android)

Чтение SFR-чипа по NFC (ISO 15693), очередь, полевой обмен и публикация online.

## Сборка

Нужны JDK 17 и Android SDK 35 (Android Studio).

```bash
cd android
# Android Studio создаст local.properties с sdk.dir=...
./gradlew :chip-parse:test
./gradlew :app:assembleDebug
./gradlew :app:assembleRelease
```

APK: `app/build/outputs/apk/debug/app-debug.apk` или `app/build/outputs/apk/release/app-release.apk`.

Сборки (debug и release) подписаны **общим ключом команды** [`keystore/rogein-team.jks`](keystore/rogein-team.jks) — одинаково локально и в GitLab CI. Иначе APK с сайта не встанет поверх приложения из Android Studio («конфликтует с другим пакетом»).

Если на телефоне уже стоит старая сборка с личным debug-ключом Studio — **один раз удалите** приложение, затем ставьте APK с сайта; дальше обновления пойдут поверх без сноса данных.

Для Play Store позже нужен отдельный upload-ключ.

## Версии

В [`app/build.gradle.kts`](app/build.gradle.kts):

- `versionCode` — целое, **всегда +1** при релизе для команды (Android требует монотонный рост).
- `versionName` — semver (`0.2.0`, `0.2.1`, …).

Переопределение из CI:

```bash
./gradlew :app:assembleRelease -PversionCode=3 -PversionName=0.2.1
```

После бампа синхронизируйте [`site/android-app/version.json`](../site/android-app/version.json) и выложите APK (см. ниже).

Теги релизов Android: `android-v0.2.0` (имя = `versionName`).

## Раздача команде

Не Play Store: APK из **личного кабинета** сайта (после входа).

1. Собрать release (локально или CI: GitHub Actions `Android release` / GitLab `build:android`).
2. Выложить APK:

```bash
./site/deploy/publish-android-apk.sh \
  android/app/build/outputs/apk/release/app-release.apk \
  0.2.0 2
```

3. Закоммитить изменение `version.json` (сам `.apk` в git не входит).
4. На сервере: `deploy-release.sh` → каталог `ANDROID_APP_DIR` (не публичный www).

Без SCP: job `build:android` заливает APK в Package Registry. В логе / артефакте `apk-url.txt` будет URL вида:

```
https://gitlab.com/api/v4/projects/<ID>/packages/generic/rogein-chip/0.2.0/rogein-chip.apk
```

В GitLab: **Settings → General → Visibility → Allow anyone to pull from Package Registry**.  
На сервере:

```bash
sudo env ANDROID_APK_URL='https://gitlab.com/api/v4/projects/<ID>/packages/generic/rogein-chip/0.2.0/rogein-chip.apk' \
  /home/webdir/malahit/rogein-results/site/deploy/deploy-release.sh
```

Страница: **https://malahit-sprint.ru/admin/app** (меню «Приложение»).

## Использование

На телефоне включите NFC. Откройте приложение, приложите чип к зоне NFC (обычно верх крышки). Номер, отметки и время появятся в очереди.

Очередь хранится в SQLite на устройстве и переживает закрытие приложения.

Стартовый протокол с компьютера приходит по USB в `Android/data/ru.rogein.chip/files/start-pack.json`.
Очередь финиша уходит обратно тем же каталогом: `chip-queue.json` (копия также пишется в Загрузки/rogein).
Кнопка «Обновить» читает стартовый пакет. На выдаче выберите участника и приложите чип — номер запишется, отметки очистятся. На финише приложите чип, отметки останутся в очереди.
