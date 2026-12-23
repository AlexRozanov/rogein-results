# Заявки / стартовый протокол — форматы обмена

Слой данных **«кто на старте»**, не финишный дамп чипов.
Источники на практике: Orgeo → CSV/IOF, SportOrg ↔ WDB, реже ручной Excel.
Сверка с экосистемой [SportOrg / pysport](https://github.com/sportorg/pysport) и текущим протоколом Rogein.

Рядом: [field-sync.md](field-sync.md) (как протокол едет в полевом журнале), [sfr-chip.md](sfr-chip.md), [sportiduino-chip.md](sportiduino-chip.md).

Как и в описаниях чипов, здесь нет markdown-таблиц — только моноширинные блоки.

---

## 1. Что это за слой

```
Поле                         SportOrg                         Rogein сейчас
───────────────────────────  ───────────────────────────────  ──────────────────────────────────────────
Стартовый номер (bib)        да                               participant_id / logical id
ФИО                          фамилия + имя (+ отчество)       одно поле name
Группа / класс               Group (М21, Ж12…)                ориент: format_name = дистанция
                                                              рогейн: формат (4ч)
Коллектив / клуб             Organization                     нет отдельной колонки в CSV
Чип                          SI/SFR card number               колонка «номер чипа»; пусто = стартовый номер. У SFR всегда копия стартового номера
Год / дата рождения          год или BirthDate                рогейн: birth_date_*
                                                              ориент CSV — нет
Пол                          в IOF sex                        рогейн CSV
Разряд                       0…10                             нет
Комментарий / представитель  да                               нет
Время старта                 в StartList / WDB                настройки старта, не в строке протокола
```

---

## 2. CSV WinOrient / SportOrg

Главный «российский» формат заявок. Orgeo отдаёт его как «CSV — WinOrient, SportOrg».

Парсер SportOrg: [`sportorg/libs/winorient/wo.py`](https://github.com/sportorg/pysport/blob/master/sportorg/libs/winorient/wo.py).

### Транспорт

- Разделитель: **`;`**
- Кодировка у SportOrg при чтении: **Windows-1251** (`cp1251`)
- Заголовка часто **нет** (сразу строки данных)
- Минимум **8** колонок; 9-я — комментарий

### Вариант A — с представителем

То, что Orgeo называет выгрузкой «с представителями».

```
#   Поле              Пример
─   ────────────────  ──────────────────────
0   Группа            М21
1   ФИО               Иванов Иван Иванович
2   Коллектив         Азимут
3   Представитель     Петров П.
4   Разряд (код)      7   (= КМС)
5   Номер (bib)       108
6   Год рождения      1998
7   Номер чипа        8012345
8   Комментарий       аренда
```

### Вариант B — старый WO без представителя

Если колонка `[3]` уже число (разряд), SportOrg **вставляет** пустого представителя и сдвигает поля:

```text
Группа;ФИО;Коллектив;Разряд;Номер;Год;Чип;Комментарий
```

### Разбор ФИО

- 2 слова → фамилия + имя
- больше 2 → фамилия = первое слово, остальное = имя (+ отчество)
- 1 слово → всё в имя, фамилия пустая

### Коды разрядов

```
Код   Разряд
───   ────────────────────────────
0     б/р
1     Iю
2     IIю
3     IIIю
4     I
5     II
6     III
7     КМС
8     МС
9     МСМК
10    ЗМС (в SportOrg часто как МСМК)
```

### Примеры строк

```text
М21;Иванов Иван;Азимут;Сидоров;7;108;1998;8012345;аренда
Ж12;Петрова Анна;Смена;;0;42;2014;0;
```

Пустой чип = `0` или нечисло → в SportOrg `card_number = 0`.

### Поведение импорта в SportOrg

- Создаёт группы и коллективы по имени
- Дубликаты **чипов** → чип сбрасывается в 0 (пишется в лог)
- Дубликаты **ФИО** → только предупреждение

### Orgeo: варианты выгрузки заявок

- Excel CSV (UTF-8 / CP1251)
- **CSV — WinOrient, SportOrg**
- CSV — WinOrient **без представителя**
- IOF XML 3.0 (см. ниже)

---

## 3. IOF XML 3.0 — EntryList / StartList

Стандарт: [IOF Data Standard 3.0](https://orienteering.sport/iof/it/data-standard-3-0/), схема [IOF.xsd](https://github.com/international-orienteering-federation/datastandard-v3).

SportOrg: [`sportorg/modules/iof/iof_xml.py`](https://github.com/sportorg/pysport/blob/master/sportorg/modules/iof/iof_xml.py) —
импорт EntryList **и** StartList одним путём (`import_from_entry_list`), экспорт EntryList / StartList / CompetitorList / ResultList.

### Корневые сообщения (для заявок и старта)

```
Root              Смысл
────────────────  ──────────────────────────────────────────────
EntryList         заявки с сайта (ещё может не быть bib/start)
StartList         жеребьёвка: bib + StartTime + Course
CompetitorList    справочник людей (реже)
```

Namespace: `http://www.orienteering.org/datastandard/3.0`, атрибут `iofVersion="3.0"`.

### Типичный `PersonEntry`

```xml
<?xml version="1.0" encoding="UTF-8"?>
<EntryList xmlns="http://www.orienteering.org/datastandard/3.0"
           iofVersion="3.0"
           createTime="2026-04-01T12:00:00+03:00"
           creator="Orgeo">
  <Event>
    <Name>Кубок …</Name>
  </Event>
  <PersonEntry>
    <Person sex="M">
      <Id type="IOF">123456</Id>
      <Name>
        <Family>Иванов</Family>
        <Given>Иван</Given>
      </Name>
      <BirthDate>1998-05-12</BirthDate>
    </Person>
    <Organisation>
      <Name>Азимут</Name>
    </Organisation>
    <ControlCard punchingSystem="SI">8012345</ControlCard>
    <Class>
      <Name>М21</Name>
      <ShortName>М21</ShortName>
    </Class>
    <!-- bib / start часто в Extensions (зависит от выгрузки) -->
  </PersonEntry>
</EntryList>
```

### Что SportOrg читает из entry

Из `create_person`:

- **Класс** → группа (`ShortName` предпочтительнее `Name`)
- **Organisation** → коллектив (+ `role_person` → контакт)
- **Family / Given** → фамилия / имя
- **Person/Id** → `world_code`
- **BirthDate** → дата рождения
- **ControlCard** → номер чипа
- **Bib** — из `person.bib` или `extensions.bib`
- **Qual** — из `extensions.qual`
- **Start** — если есть в person
- **Comment**
- **RaceNumbers** → в комментарий префиксом `C:…`

`TeamEntry` / эстафеты в полном IOF есть; SportOrg на entry list в основном заточен под личных `PersonEntry`.

### EntryList vs StartList

```
                 EntryList                         StartList
───────────────  ───────────────────────────────  ─────────────────────────────
Цель             «кто заявился»                    «кто стартует и когда»
Bib              часто нет / в Extensions          обычно есть
StartTime        редко                             да
Course           через класс                       может быть явно
Orgeo            основной для SportOrg             после жеребьёвки в судейской
```

Для импорта в Rogein на финишном дне обычно нужны уже **номер + дистанция/формат**.
EntryList без bib придётся дополнять жеребьёвкой или своим CSV.

---

## 4. WDB (бинарный WinOrient)

Файл `.wdb` — полный снимок события WinOrient, не «только заявки».

SportOrg: [`libs/winorient/wdb.py`](https://github.com/sportorg/pysport/blob/master/sportorg/libs/winorient/wdb.py),
обёртка [`modules/winorient/wdb.py`](https://github.com/sportorg/pysport/blob/master/sportorg/modules/winorient/wdb.py).

### Поля человека (`WDBMan`), полезные для протокола

- ФИО (одной строкой)
- Номер
- Группа (id → имя)
- Команда (id → имя)
- Год, разряд, SI-card
- Комментарий, флаги (вне зачёта, свой чип, без команды)
- Время старта (int → OTime)
- Статус результата, штраф (если уже есть финиш)

В том же файле: дистанции, финиши, punches по чипам.

**Для Rogein:** имеет смысл как «взять готовое событие из WinOrient/старого архива», не как основной канал с Orgeo (там CSV/IOF проще).

---

## 5. Текстовый импорт/экспорт SportOrg

Не файловый стандарт Orgeo, а диалог bulk-edit внутри SportOrg
([документация](https://sportorg.readthedocs.io/ru/latest/ui/dialogs/dialog_text_io/)):

- Идентификатор: **номер** или **ФИО**
- Значение: старт, финиш, результат, чип, группа, команда, квалификация, комментарий…
- Разделитель: tab / `;` / пробел / свой

Аналог для Rogein — массовая правка чипов/стартов без полного CSV.

---

## 6. Текущий протокол Rogein

### Ориент

```text
номер;ФИО;дистанция
8;Иванов Иван;D1
9;Петров Пётр;D2
```

- Разделитель `;`, заголовок есть
- Дистанция необязательна
- Нет: коллектив, чип, год, разряд, пол

Парсер Android: `CsvImport.protocol` в `android/chip-parse`.
Десктоп: `import_start_protocol_content` в `domain.rs` (минимум 2 колонки).

### Рогейн

```text
номер;ФИО;формат;пол;дата_рождения
8;Иванов Иван;4ч;мужской;01.01.1990
```

- Минимум 5 колонок
- Формат → `format_name` (не группа М21)

### Модель БД (`start_protocol`)

- `participant_id` — стартовый номер
- `name` — ФИО одной строкой
- `format_id` / `format_name` — дистанция или формат рогейна
- `gender`, `birth_date_raw`, `birth_date_iso`
- `team_id` — команда на старте
- Чип живёт в выдаче / finish / field ops, **не** в строке CSV протокола

Детект вида протокола на Android (`detectProtocolKind`): колонки с «формат» / «пол» / «рожден» → рогейн; «дистанц» / `course` → ориент.

---

## 7. Карта полей: Orgeo / SportOrg → Rogein

```
Источник (WO CSV / IOF)   → Rogein
────────────────────────  ────────────────────────────────────────────────────────
Номер (bib)               participant_id / logical_id
ФИО                       name (склеить Family + Given)
Группа / Class            ориент: format_name или шаг «группа → дистанция»
                          рогейн: обычно не то же, что «4ч»
Коллектив                 пока некуда (нужна колонка/таблица, если важно)
Чип                       chip_issue / карта чип→номер при выдаче, не протокол CSV
Год / BirthDate           рогейн birth_*; ориент — расширить при желании
Пол (sex)                 рогейн gender
Разряд, представитель,    опционально later
  comment
StartTime                 настройки / per-person start — отдельное решение
```

Важно: группа `М21` ≠ дистанция `D1`.
В SportOrg связь group→course отдельная.
В Rogein ориент часто пишет **имя дистанции** прямо в протокол.
При импорте Orgeo CSV нужен шаг **группа → курс** (эвристика «имя дистанции содержит имя группы», как в SportOrg) или ручной маппинг.

---

## 8. Практические выводы для импорта в Rogein

1. **Самый частый файл с Orgeo** — CSV §2 (`;`, CP1251 или UTF-8). Парсер: 9/8 колонок + автодетект «со/без представителя» как в `wo.py`.
2. **IOF EntryList** — правильный «международный» путь; bib часто слабый → либо StartList, либо жеребьёвка у вас.
3. **Не путать** с текущим `номер;ФИО;дистанция` — это уже **судейский** протокол Rogein, короче и ближе к финишу.
4. **Чип из заявки** лучше класть в выдачу (`chip_issue` / карта чип→номер), а не ломать текущий CSV протокола.
5. **WDB** — низкий приоритет, пока нет потока архивов WinOrient.

### Возможный контракт импортёра (черновик)

Вход:

- Orgeo/SportOrg CSV (§2), кодировка CP1251 или UTF-8
- опционально IOF EntryList / StartList

Выход в Rogein:

- строки `start_protocol` (номер, ФИО, дистанция/формат после маппинга группы)
- опционально карта «номер чипа → logical_id» для последующей выдачи
- коллективы / разряды — только если появится место в схеме

Правила:

- автодетект варианта A/B по тому, является ли 4-я колонка числом-разрядом
- дубликаты чипов — не молча затирать в протоколе; отдать в карту выдачи с предупреждением
- группа без известной дистанции → импорт с пустым `format_name` или отказ с перечнем несмапленных групп
