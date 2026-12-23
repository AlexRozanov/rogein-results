# Малахит Чип (iOS)

Автономный финиш SFR: NFC на iPhone, протокол на телефоне, результаты сразу на сайт (`PUT /api/live/{slug}`). Обмена с десктопом нет.

Собирать нужно **на Mac** в Xcode. Симулятор NFC не умеет — проверка радио только на iPhone (XS и новее, iOS 16+). Парсер и live-JSON можно гонять без телефона.

## Что уже есть

- `SfrKit` — формат чипа, программатор станций, CSV протокола, подсчёт ориентирования, JSON для live (те же правила, что Android `chip-parse`).
- Приложение: вкладки Чип / Протокол / Результаты / Live.
- Чип: выдача, финиш (без логического номера — ошибка с ролью карты), станции (КП с номером, старт/финиш/очистка, активный/пассивный/батарея).
- Протокол: ручной ввод и импорт CSV через Файлы / AirDrop.
- Live: адрес сайта, токен, slug; после финиша уходит снимок.

## Сборка на Mac

Нужны Xcode 15+, [XcodeGen](https://github.com/yonaskolb/XcodeGen) (`brew install xcodegen`), платная Apple Developer Program (иначе NFC entitlement на устройстве не заработает).

```bash
cd ios/SfrKit
swift test

cd ../App
xcodegen generate
open MalahitChip.xcodeproj
```

В Xcode: Team → ваш Apple ID, подключите iPhone, включите Near Field Communication Tag Reading, если Xcode ещё не подхватил entitlements.

`PRODUCT_BUNDLE_IDENTIFIER` сейчас `ru.rogein.chip`. Смените, если такой App ID уже занят.

## Тесты без iPhone

```bash
cd ios/SfrKit && swift test
```

Фикстуры — те же дампы, что в `android/chip-parse/src/test/resources`. На Linux, если нет Swift, тесты SfrKit не запустятся; на MacBook — да.

Живую запись блоков на Mac можно проверять USB-станцией SFR отдельно; Core NFC с Mac недоступен.
