const MONTHS = [
  "Январь",
  "Февраль",
  "Март",
  "Апрель",
  "Май",
  "Июнь",
  "Июль",
  "Август",
  "Сентябрь",
  "Октябрь",
  "Ноябрь",
  "Декабрь",
];

const MONTHS_SHORT = [
  "янв",
  "фев",
  "мар",
  "апр",
  "мая",
  "июн",
  "июл",
  "авг",
  "сен",
  "окт",
  "ноя",
  "дек",
];

const WEEKDAYS = ["вс", "пн", "вт", "ср", "чт", "пт", "сб"];

export function monthKey(iso: string | null): string {
  return iso ? iso.slice(0, 7) : "";
}

export function monthTitle(key: string): string {
  const [year, month] = key.split("-").map(Number);
  if (!year || !month) return "Дата уточняется";
  return `${MONTHS[month - 1]} ${year}`;
}

export function dateParts(iso: string | null): { day: string; rest: string } {
  if (!iso) return { day: "—", rest: "дата" };
  const [year, month, day] = iso.split("-").map(Number);
  if (!year || !month || !day) return { day: "—", rest: "дата" };
  const weekday = WEEKDAYS[new Date(year, month - 1, day).getDay()];
  return {
    day: String(day).padStart(2, "0"),
    rest: `${MONTHS_SHORT[month - 1]} · ${weekday}`,
  };
}

export function isPastDate(iso: string | null): boolean {
  if (!iso) return false;
  const now = new Date();
  const today = [
    now.getFullYear(),
    String(now.getMonth() + 1).padStart(2, "0"),
    String(now.getDate()).padStart(2, "0"),
  ].join("-");
  return iso < today;
}
