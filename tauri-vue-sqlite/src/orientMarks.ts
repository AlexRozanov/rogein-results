/** Public + service mark views — mirrors Android OrientScoring / IofCourseXml. */

import {
  courseSegments,
  parseClusterGroups,
  type CourseSegment,
} from "./courseOrder";

export type OrientMarkRow = {
  seq: number;
  cp_number: number;
  mark_time: string;
  added?: boolean;
};

export type ServicePunchFlag =
  | "none"
  | "outside_window"
  | "extra"
  | "out_of_order"
  | "broken_clock";

export type ServicePunchRow = {
  index: number;
  cp: number;
  mark_time: string;
  flag: ServicePunchFlag;
  discarded: boolean;
  added: boolean;
};

export type PublicSplitRow = {
  n: number | null;
  label: string;
  raceTime: string;
  split: string;
  role: "start" | "cp" | "finish";
  added: boolean;
};

function parseMarkMs(raw: string): number | null {
  const normalized = raw.trim().replace(" ", "T");
  if (!normalized) return null;
  const ms = Date.parse(normalized);
  return Number.isFinite(ms) ? ms : null;
}

function wrapDeltaSec(fromMs: number, toMs: number): number | null {
  let sec = Math.round((toMs - fromMs) / 1000);
  while (sec > 12 * 3600) sec -= 24 * 3600;
  while (sec < -12 * 3600) sec += 24 * 3600;
  if (sec < 0) return null;
  return sec;
}

export function formatRaceTime(seconds: number | null): string {
  if (seconds == null || !Number.isFinite(seconds)) return "—";
  const safe = Math.max(0, Math.round(seconds));
  const h = Math.floor(safe / 3600);
  const m = Math.floor((safe % 3600) / 60);
  const s = safe % 60;
  return `${h}:${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}`;
}

export function formatSplitMmSs(seconds: number | null): string {
  if (seconds == null || !Number.isFinite(seconds)) return "";
  const safe = Math.max(0, Math.round(seconds));
  const h = Math.floor(safe / 3600);
  const m = Math.floor((safe % 3600) / 60);
  const s = safe % 60;
  if (h > 0) return `${h}:${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}`;
  return `${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}`;
}

export function formatDayClockFromMarkTime(markTime: string): string {
  const m = markTime.trim().match(/(\d{1,2}):(\d{2})(?::(\d{2}))?/);
  if (!m) return markTime;
  const hh = String(Number(m[1])).padStart(2, "0");
  const mm = m[2];
  const ss = m[3] ?? "00";
  return `${hh}:${mm}:${ss}`;
}

export function servicePunchFlagLabel(flag: ServicePunchFlag): string {
  switch (flag) {
    case "outside_window":
      return "вне окна";
    case "extra":
      return "лишняя";
    case "out_of_order":
      return "не по порядку";
    case "broken_clock":
      return "битые часы";
    default:
      return "";
  }
}

const SECONDS_PER_DAY = 24 * 3600;
const BROKEN_PUNCH_GAP_SECONDS = 2 * 3600;

function clockSecsFromMark(mark: OrientMarkRow): number | null {
  const m = String(mark.mark_time || "").match(/(\d{1,2}):(\d{2})(?::(\d{2}))?/);
  if (!m) return null;
  const h = Number(m[1]);
  const min = Number(m[2]);
  const s = Number(m[3] ?? 0);
  if (![h, min, s].every((n) => Number.isFinite(n))) return null;
  if (h > 23 || min > 59 || s > 59) return null;
  return h * 3600 + min * 60 + s;
}

function clockGapShort(previous: number, clock: number): number {
  const raw = Math.abs(clock - previous);
  return Math.min(raw, SECONDS_PER_DAY - raw);
}

function punchClockStep(previous: number, clock: number): number | null {
  if (clockGapShort(previous, clock) > BROKEN_PUNCH_GAP_SECONDS) return null;
  const raw = clock - previous;
  const wrapped = raw + SECONDS_PER_DAY;
  if (raw >= 0 && raw <= BROKEN_PUNCH_GAP_SECONDS) return raw;
  if (raw < 0 && wrapped <= BROKEN_PUNCH_GAP_SECONDS) return wrapped;
  if (raw < 0) return 0;
  return clockGapShort(previous, clock);
}

function punchClockKey(mark: OrientMarkRow): string {
  return `${mark.seq}|${mark.cp_number}|${clockSecsFromMark(mark) ?? ""}|${mark.added ? 1 : 0}`;
}

function addSecondsToMarkTime(markTime: string, step: number): string {
  const ms = parseMarkMs(markTime);
  if (ms == null) return markTime;
  const next = new Date(ms + step * 1000);
  const pad = (n: number) => String(n).padStart(2, "0");
  const stamp = `${next.getFullYear()}-${pad(next.getMonth() + 1)}-${pad(next.getDate())} ${pad(next.getHours())}:${pad(next.getMinutes())}:${pad(next.getSeconds())}`;
  if (markTime.includes("T")) return stamp.replace(" ", "T");
  if (markTime.includes("-")) return stamp;
  return `${pad(next.getHours())}:${pad(next.getMinutes())}:${pad(next.getSeconds())}`;
}

function normalizePunchClocks(marks: OrientMarkRow[]): OrientMarkRow[] {
  const ordered = chipMarkOrder(marks);
  const out: OrientMarkRow[] = [];
  let prevClock: number | null = null;
  let prevAbs: string | null = null;
  for (const mark of ordered) {
    const clock = clockSecsFromMark(mark);
    if (clock == null) continue;
    if (prevClock == null || prevAbs == null) {
      out.push(mark);
      prevClock = clock;
      prevAbs = mark.mark_time;
      continue;
    }
    const step = punchClockStep(prevClock, clock);
    if (step == null) continue;
    const abs = addSecondsToMarkTime(prevAbs, step);
    out.push({ ...mark, mark_time: abs });
    prevClock = clock;
    prevAbs = abs;
  }
  return out;
}

function brokenPunchKeys(marks: OrientMarkRow[]): Set<string> {
  const keys = new Set<string>();
  let prevClock: number | null = null;
  for (const mark of chipMarkOrder(marks)) {
    const clock = clockSecsFromMark(mark);
    if (clock == null) continue;
    if (prevClock != null && punchClockStep(prevClock, clock) == null) {
      keys.add(punchClockKey(mark));
      continue;
    }
    prevClock = clock;
  }
  return keys;
}

function chipMarkOrder(marks: OrientMarkRow[]): OrientMarkRow[] {
  return [...marks].sort((a, b) => {
    const seq = (a.seq || 0) - (b.seq || 0);
    if (seq !== 0) return seq;
    const added = (a.added ? 1 : 0) - (b.added ? 1 : 0);
    if (added !== 0) return added;
    return (parseMarkMs(a.mark_time) ?? 0) - (parseMarkMs(b.mark_time) ?? 0);
  });
}

function timeMarkOrder(marks: OrientMarkRow[]): OrientMarkRow[] {
  return [...marks].sort((a, b) => {
    const ta = parseMarkMs(a.mark_time) ?? 0;
    const tb = parseMarkMs(b.mark_time) ?? 0;
    if (ta !== tb) return ta - tb;
    const seq = (a.seq || 0) - (b.seq || 0);
    if (seq !== 0) return seq;
    return (a.added ? 1 : 0) - (b.added ? 1 : 0);
  });
}

function futureSegCps(segments: CourseSegment[], from: number): Set<number> {
  const out = new Set<number>();
  for (let i = from; i < segments.length; i += 1) {
    const seg = segments[i];
    if (seg.kind === "fixed") out.add(seg.cp);
    else for (const cp of seg.cps) out.add(cp);
  }
  return out;
}

type PunchKind = "ok" | "start" | "finish" | "extra" | "out_of_order";

function classifyMarks(
  marks: OrientMarkRow[],
  courseCps: number[],
  startCp: number,
  finishCp: number,
  randomOrder: unknown = [],
): Array<{ mark: OrientMarkRow; kind: PunchKind }> {
  const sorted = timeMarkOrder(normalizePunchClocks(marks));
  if (!sorted.length) return [];
  let startIdx = sorted.findIndex((m) => m.cp_number === startCp);
  if (startIdx < 0) startIdx = 0;
  let finishIdx = sorted.length - 1;
  for (let i = sorted.length - 1; i > startIdx; i -= 1) {
    if (sorted[i].cp_number === finishCp) {
      finishIdx = i;
      break;
    }
  }
  const segments = courseSegments(courseCps, parseClusterGroups(randomOrder, courseCps.length));
  let segIdx = 0;
  let clusterNeed = new Map<number, number>();
  const loadCluster = (seg: Extract<CourseSegment, { kind: "cluster" }>) => {
    clusterNeed = new Map();
    for (const cp of seg.cps) clusterNeed.set(cp, (clusterNeed.get(cp) ?? 0) + 1);
  };
  if (segments[0]?.kind === "cluster") loadCluster(segments[0]);
  let broken = false;
  const keep = (mark: OrientMarkRow, kind: PunchKind) => {
    if (broken) return { mark, kind: "out_of_order" as const };
    return { mark, kind };
  };
  const afterError = (mark: OrientMarkRow) => {
    broken = true;
    return { mark, kind: "out_of_order" as const };
  };
  const advance = () => {
    segIdx += 1;
    clusterNeed = new Map();
    const next = segments[segIdx];
    if (next?.kind === "cluster") loadCluster(next);
  };
  return sorted.map((mark, i) => {
    if (i < startIdx || i > finishIdx) return keep(mark, "extra");
    if (i === finishIdx && mark.cp_number === finishCp) return keep(mark, "finish");
    if (
      mark.cp_number === startCp &&
      (segIdx >= segments.length ||
        (segments[segIdx]?.kind === "fixed" && segments[segIdx].cp !== startCp))
    ) {
      return keep(mark, "start");
    }
    if (!courseCps.length) return keep(mark, "ok");
    if (segIdx >= segments.length) return keep(mark, "extra");
    const seg = segments[segIdx];
    const future = futureSegCps(segments, segIdx + 1);
    const laterSame = () =>
      sorted.slice(i + 1, finishIdx + 1).some((m) => m.cp_number === mark.cp_number);
    if (seg.kind === "fixed") {
      if (mark.cp_number === seg.cp) {
        advance();
        const kind: PunchKind =
          mark.cp_number === startCp ? "start" : mark.cp_number === finishCp ? "finish" : "ok";
        return keep(mark, kind);
      }
      if (future.has(mark.cp_number)) {
        return laterSame() ? keep(mark, "extra") : afterError(mark);
      }
      return keep(mark, "extra");
    }
    const left = clusterNeed.get(mark.cp_number) ?? 0;
    if (left > 0) {
      clusterNeed.set(mark.cp_number, left - 1);
      if ([...clusterNeed.values()].every((n) => n <= 0)) advance();
      return keep(mark, "ok");
    }
    if (future.has(mark.cp_number)) {
      return laterSame() ? keep(mark, "extra") : afterError(mark);
    }
    return keep(mark, "extra");
  });
}

export function scoredPunchIndices(
  marks: OrientMarkRow[],
  courseCps: number[],
  startCp: number,
  finishCp: number,
  randomOrder: unknown = [],
): Set<number> {
  const sorted = timeMarkOrder(normalizePunchClocks(marks));
  const used = new Set<number>();
  if (!sorted.length) return used;
  let startIdx = sorted.findIndex((m) => m.cp_number === startCp);
  if (startIdx < 0) startIdx = 0;
  else used.add(startIdx);
  let finishIdx = -1;
  for (let i = sorted.length - 1; i > startIdx; i -= 1) {
    if (sorted[i].cp_number === finishCp) {
      finishIdx = i;
      break;
    }
  }
  const limit = finishIdx >= 0 ? finishIdx : sorted.length - 1;
  let p = startIdx + 1;
  const segments = courseSegments(courseCps, parseClusterGroups(randomOrder, courseCps.length));
  for (const seg of segments) {
    if (seg.kind === "fixed") {
      if (seg.cp === startCp && used.has(startIdx)) continue;
      if (finishIdx >= 0 && seg.cp === finishCp) continue;
      let q = p;
      while (q <= limit && sorted[q].cp_number !== seg.cp) q += 1;
      if (q > limit || sorted[q].cp_number !== seg.cp) break;
      used.add(q);
      p = q + 1;
      continue;
    }
    const need = new Map<number, number>();
    for (const cp of seg.cps) {
      if (cp === startCp || (finishIdx >= 0 && cp === finishCp)) continue;
      need.set(cp, (need.get(cp) ?? 0) + 1);
    }
    while ([...need.values()].some((n) => n > 0)) {
      let foundIdx = -1;
      let foundCp = 0;
      let q = p;
      while (q <= limit) {
        const cp = sorted[q].cp_number;
        if ((need.get(cp) ?? 0) > 0) {
          foundIdx = q;
          foundCp = cp;
          break;
        }
        q += 1;
      }
      if (foundIdx < 0) return used;
      need.set(foundCp, (need.get(foundCp) ?? 1) - 1);
      used.add(foundIdx);
      p = foundIdx + 1;
    }
  }
  if (finishIdx >= 0) used.add(finishIdx);
  return used;
}

/** Service view: chip cell order, all punches, discarded flags. */
export function servicePunchRows(
  marks: OrientMarkRow[],
  courseCps: number[],
  startCp: number,
  finishCp: number,
  randomOrder: unknown = [],
): ServicePunchRow[] {
  if (!marks.length) return [];
  const broken = brokenPunchKeys(marks);
  const byTime = timeMarkOrder(normalizePunchClocks(marks));
  let startIdx = byTime.findIndex((m) => m.cp_number === startCp);
  if (startIdx < 0) startIdx = 0;
  let finishIdx = byTime.length - 1;
  for (let i = byTime.length - 1; i > startIdx; i -= 1) {
    if (byTime[i].cp_number === finishCp) {
      finishIdx = i;
      break;
    }
  }
  const classified = classifyMarks(byTime, courseCps, startCp, finishCp, randomOrder);
  const used = scoredPunchIndices(byTime, courseCps, startCp, finishCp, randomOrder);
  const flagByKey = new Map<string, ServicePunchFlag>();
  classified.forEach((row, i) => {
    const key = punchClockKey(row.mark);
    const outside = i < startIdx || i > finishIdx;
    const flag: ServicePunchFlag = outside
      ? "outside_window"
      : row.kind === "out_of_order"
        ? "out_of_order"
        : row.kind === "extra" || !used.has(i)
          ? "extra"
          : "none";
    flagByKey.set(key, flag);
  });
  return chipMarkOrder(marks).map((mark, i) => {
    const key = punchClockKey(mark);
    const flag: ServicePunchFlag = broken.has(key)
      ? "broken_clock"
      : flagByKey.get(key) ?? "none";
    return {
      index: i + 1,
      cp: mark.cp_number,
      mark_time: mark.mark_time,
      flag,
      discarded: flag !== "none",
      added: mark.added === true,
    };
  });
}

/** Public view: scored punches only, race time + split like print. */
export function publicSplitRows(
  marks: OrientMarkRow[],
  courseCps: number[],
  startCp: number,
  finishCp: number,
  randomOrder: unknown = [],
): { startLine: string | null; rows: PublicSplitRow[]; resultLine: string } {
  const classified = classifyMarks(marks, courseCps, startCp, finishCp, randomOrder);
  const used = classified.filter(
    (row) => row.kind === "start" || row.kind === "ok" || row.kind === "finish",
  );
  if (!used.length) {
    return { startLine: null, rows: [], resultLine: "Результат: —" };
  }
  const start = used.find((row) => row.kind === "start") ?? used[0];
  const t0 = parseMarkMs(start.mark.mark_time);
  const startLine = `Старт: ${formatDayClockFromMarkTime(start.mark.mark_time)}`;
  const rows: PublicSplitRow[] = [];
  let cpOrder = 1;
  used.forEach((row, index) => {
    if (row.kind === "start") return;
    const ms = parseMarkMs(row.mark.mark_time);
    const race = t0 != null && ms != null ? wrapDeltaSec(t0, ms) : null;
    const prev = used[index - 1];
    const prevMs = prev ? parseMarkMs(prev.mark.mark_time) : null;
    const split =
      prevMs != null && ms != null ? wrapDeltaSec(prevMs, ms) : null;
    const finish = row.kind === "finish";
    rows.push({
      n: finish ? null : cpOrder++,
      label: finish
        ? row.mark.added
          ? "Финиш*"
          : "Финиш"
        : `(${row.mark.cp_number})${row.mark.added ? "*" : ""}`,
      raceTime: formatRaceTime(race),
      split: formatSplitMmSs(split),
      role: finish ? "finish" : "cp",
      added: row.mark.added === true,
    });
  });
  const last = used[used.length - 1];
  const endMs = parseMarkMs(last.mark.mark_time);
  const elapsed = t0 != null && endMs != null ? wrapDeltaSec(t0, endMs) : null;
  return {
    startLine,
    rows,
    resultLine: `Результат: ${formatRaceTime(elapsed)}`,
  };
}
