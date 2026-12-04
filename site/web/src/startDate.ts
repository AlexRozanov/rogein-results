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

export function todayIso(now = new Date()): string {
  return [
    now.getFullYear(),
    String(now.getMonth() + 1).padStart(2, "0"),
    String(now.getDate()).padStart(2, "0"),
  ].join("-");
}

export function dayBefore(iso: string): string {
  const [year, month, day] = iso.split("-").map(Number);
  const date = new Date(year, month - 1, day);
  date.setDate(date.getDate() - 1);
  return todayIso(date);
}

export function isPastDate(iso: string | null, today = todayIso()): boolean {
  if (!iso) return false;
  return iso < today;
}

export type CalendarPeriod = "upcoming" | "month" | "past" | "all";

export type CalendarRange = {
  period: CalendarPeriod;
  from: string;
  to: string;
};

export function orderedBounds(from: string, to: string): { from: string; to: string } {
  if (from && to && from > to) return { from: to, to: from };
  return { from, to };
}

/** Order the two bounds, then drop either end the selected period cannot show. Today belongs to upcoming, not to past. */
function boundsForPeriod(period: CalendarPeriod, from: string, to: string, today: string) {
  ({ from, to } = orderedBounds(from, to));
  if (period === "past") {
    if (from >= today) from = "";
    if (to >= today) to = "";
  } else if (period === "upcoming") {
    if (from && from < today) from = "";
    if (to && to < today) to = "";
  }
  return { from, to };
}

/**
 * The period chip and the two date fields edit one range.
 * "Этот месяц" is itself a range, so a date field turns it off and the chip clears both fields.
 * "Прошедшие" drops today and later; "Предстоящие" drops anything before today.
 * The last control the user touched wins when both arrive in one patch.
 */
export function applyCalendarRange(
  current: CalendarRange,
  patch: Partial<CalendarRange>,
  today = todayIso(),
): CalendarRange {
  const periodTouched = patch.period !== undefined;
  const datesTouched = patch.from !== undefined || patch.to !== undefined;
  let period = patch.period ?? current.period;
  let from = patch.from !== undefined ? patch.from : current.from;
  let to = patch.to !== undefined ? patch.to : current.to;

  if (datesTouched && !periodTouched && period === "month") period = "all";
  if (periodTouched && patch.period === "month") {
    from = "";
    to = "";
  }
  return { period, ...boundsForPeriod(period, from, to, today) };
}

/** A link that already combines "этот месяц" with dates keeps the dates. Other clashes drop the bound. */
export function normalizeCalendarRange(range: CalendarRange, today = todayIso()): CalendarRange {
  if (range.period === "month" && (range.from || range.to)) {
    return applyCalendarRange(range, { period: "all" }, today);
  }
  return applyCalendarRange(range, {}, today);
}
