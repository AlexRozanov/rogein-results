<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { useRoute, useRouter } from "vue-router";
import CourseMapView from "../components/CourseMapView.vue";
import PageLoading from "../components/PageLoading.vue";
import { isPublishedGone, replaceWithPublished } from "../liveToPublished";
import { personPageDescription, personTabTitle, settlePageTitle } from "../pageTitle";
import {
  parseMarkMs,
  wrapDeltaSec,
  inferCourseCps,
  classifyCoursePunches,
  formatRaceTime,
  formatSplitMmSs,
  formatPaceMinPerKm,
  courseLegMeters,
  hasCourseDistances,
  resultStatusLine,
  asOptionalIntList,
  asAddedCpCounts,
  expandMarksWithAddedCps,
  formatCpParen,
  formatCourseOrderLabel,
  courseSeqSeparator,
  parseClusterGroups,
} from "../orientSplits";
import {
  buildRouteStats,
  formatKm,
  formatKmh,
  formatLoss,
  formatPointsPerMin,
} from "../routeStats";

type PathPoint = {
  x: number;
  y: number;
  cp_number?: number | null;
  kind?: string | null;
};

type Mark = { seq: number; cp_number: number; mark_time: string; added?: boolean };

type SourceId = number | string;

type Participant = {
  id: number;
  source_id: SourceId;
  bib: string;
  name: string;
  team_id?: number | null;
  marks: Mark[];
  path: unknown;
  distance_m?: number | null;
  points_final?: number | null;
  elapsed_seconds?: number | null;
  penalty_minutes?: number | null;
  result_seconds?: number | null;
  cp_penalties?: Array<{ cp: number; minutes: number }>;
  added_cps?: unknown;
};

type AwardGroup = {
  id: number;
  name: string;
  course_cps?: number[] | null;
  course_random_order?: Array<number | boolean> | null;
  length_meters?: number | null;
  lengthMeters?: number | null;
  climb_meters?: number | null;
  climbMeters?: number | null;
  leg_meters?: Array<number | null> | null;
  legMeters?: Array<number | null> | null;
};

type ResultRow = {
  award_group_id: number;
  participant_source_id: SourceId;
  bib?: string;
  name?: string;
  team_id?: number | null;
  place?: number | null;
  points_final: number;
  elapsed_seconds: number;
  penalty_minutes?: number;
  result_seconds?: number | null;
  status?: string | null;
  diagnostics?: string[] | null;
  marks?: unknown;
};

type EventDetail = {
  slug: string;
  title: string;
  map_url: string | null;
  map_width?: number | null;
  map_height?: number | null;
  meters_per_pixel?: number | null;
  map_points?: unknown;
  competition_date?: string | null;
  sport_kind?: string;
  start_cp?: number | null;
  finish_cp?: number | null;
  award_groups: AwardGroup[];
  results: ResultRow[];
};

type CourseProgressItem = {
  cp: number;
  taken: boolean;
  punched: boolean;
  blocker: boolean;
  cluster?: boolean;
  clusterGroup?: number;
};

const route = useRoute();
const router = useRouter();
const isLive = computed(() => route.path.startsWith("/live/"));
const person = ref<Participant | null>(null);
const event = ref<EventDetail | null>(null);
const error = ref("");
const loading = ref(true);
watch([person, event, error, loading], () => {
  if (loading.value && !person.value) return;
  if (person.value && event.value) {
    settlePageTitle(
      personTabTitle(
        person.value.name,
        event.value.title,
        event.value.competition_date,
        event.value.sport_kind,
      ),
      personPageDescription(
        person.value.name,
        event.value.title,
        event.value.competition_date,
        event.value.sport_kind,
      ),
    );
    return;
  }
  if (!loading.value) settlePageTitle("СК Малахит");
});
let livePoll: number | null = null;
let liveSource: EventSource | null = null;

const personResults = computed(() => {
  if (!person.value || !event.value) return [];
  return event.value.results.filter(
    (row) => String(row.participant_source_id) === String(person.value!.source_id),
  );
});

const selectedResult = computed(() => {
  const rows = personResults.value;
  if (!rows.length) return null;
  const groupId = Number(route.query.g);
  if (Number.isFinite(groupId) && groupId > 0) {
    return rows.find((row) => row.award_group_id === groupId) ?? rows[0];
  }
  return rows[0];
});

const awardGroupName = computed(() => {
  if (!event.value) return "—";
  const selected = selectedResult.value;
  if (selected) {
    return event.value.award_groups.find((group) => group.id === selected.award_group_id)?.name || "—";
  }
  const names = personResults.value
    .map((row) => event.value!.award_groups.find((group) => group.id === row.award_group_id)?.name)
    .filter((name): name is string => Boolean(name));
  return names.length ? [...new Set(names)].join(", ") : "—";
});

const isOrient = computed(() => event.value?.sport_kind !== "rogaine");
const teamId = computed(() => {
  const id = Number(person.value?.team_id);
  return Number.isFinite(id) && id > 0 ? id : 0;
});
const teammates = computed(() => {
  if (!person.value || !event.value || !teamId.value) return [];
  const self = String(person.value.source_id);
  const seen = new Set<string>([self]);
  const rows: ResultRow[] = [];
  for (const row of event.value.results) {
    const tid = Number(row.team_id);
    if (!(Number.isFinite(tid) && tid === teamId.value)) continue;
    const key = String(row.participant_source_id);
    if (seen.has(key)) continue;
    seen.add(key);
    rows.push(row);
  }
  return rows;
});

function personHref(sourceId: SourceId, groupId: number) {
  const prefix = isLive.value ? "/live" : "/events";
  const slug = event.value?.slug ?? "";
  return `${prefix}/${slug}/p/${sourceId}?g=${groupId}`;
}
const mapImageSize = ref<{ width: number; height: number } | null>(null);
watch(
  () => event.value?.map_url,
  () => {
    mapImageSize.value = null;
  },
);
const startCp = computed(() => event.value?.start_cp ?? 241);
const finishCp = computed(() => event.value?.finish_cp ?? 240);
const selectedStatus = computed(() => selectedResult.value?.status || "OK");
const isDsq = computed(() => {
  const status = selectedStatus.value;
  return status === "Дисквалификация" || status === "DSQ";
});
const selectedGroup = computed(() =>
  event.value?.award_groups.find((group) => group.id === selectedResult.value?.award_group_id) ?? null,
);
const diagnostics = computed(() => asStringList(selectedResult.value?.diagnostics));
const courseControls = computed(() => {
  if (!event.value || !selectedGroup.value) return [] as number[];
  const rows = event.value.results.filter((row) => row.award_group_id === selectedGroup.value!.id);
  return inferCourseCps(selectedGroup.value.course_cps, rows, startCp.value, finishCp.value);
});
const personMarks = computed(() => {
  const raw = asMarks(person.value?.marks);
  if (!isOrient.value) return raw;
  return expandMarksWithAddedCps(
    raw.map((mark) => ({
      cp_number: mark.cp_number,
      mark_time: mark.mark_time,
      added: mark.added,
      seq: mark.seq,
    })),
    courseControls.value,
    asAddedCpCounts(person.value?.added_cps),
    startCp.value,
    finishCp.value,
    selectedGroup.value?.course_random_order ?? [],
  ).map((mark, index) => ({
    seq: mark.seq && mark.seq > 0 ? mark.seq : index + 1,
    cp_number: mark.cp_number,
    mark_time: mark.mark_time,
    added: mark.added === true,
  }));
});
const pathPoints = computed<PathPoint[]>(() => {
  const stored = normalizePath(person.value?.path);
  if (stored.length) return stored;
  return pathFromMarks(
    personMarks.value,
    event.value?.map_points,
    event.value?.start_cp,
    event.value?.finish_cp,
  );
});

const classifiedPunches = computed(() => {
  if (!isOrient.value) return [];
  return classifyCoursePunches(
    personMarks.value.map((mark) => ({
      seq: mark.seq,
      cp_number: mark.cp_number,
      mark_time: mark.mark_time,
      added: mark.added,
    })),
    courseControls.value,
    startCp.value,
    finishCp.value,
    selectedGroup.value?.course_random_order ?? [],
  );
});

const courseProgress = computed(() => {
  const required = courseControls.value;
  if (!required.length) return [] as CourseProgressItem[];
  const groups = parseClusterGroups(
    selectedGroup.value?.course_random_order ?? [],
    required.length,
  );
  // Per-slot matching: one punch cannot satisfy two identical course CPs.
  const okSlots = classifiedPunches.value
    .filter((row) => row.kind === "ok")
    .map((row) => row.cp);
  let okAt = 0;
  const actual = new Set(
    classifiedPunches.value
      .filter((row) => row.kind !== "missed")
      .map((row) => row.cp),
  );
  let firstMiss = true;
  return required.map((cp, index) => {
    const isTaken = okAt < okSlots.length && okSlots[okAt] === cp;
    if (isTaken) okAt += 1;
    const punched = actual.has(cp);
    const blocker = !isTaken && !punched && firstMiss;
    if (!isTaken) firstMiss = false;
    const clusterGroup = groups[index] ?? 0;
    return {
      cp,
      taken: isTaken,
      punched,
      blocker,
      cluster: clusterGroup > 0,
      clusterGroup,
    };
  });
});

const missingCourseCps = computed(() => courseProgress.value.filter((item) => !item.taken));
const firstMissedCp = computed(() => courseProgress.value.find((item) => item.blocker)?.cp ?? null);

const compareAll = ref(true);

const routeStats = computed(() => {
  if (isOrient.value || !person.value || !event.value) return null;
  const group = selectedGroup.value;
  const width = event.value.map_width ?? mapImageSize.value?.width ?? null;
  const height = event.value.map_height ?? mapImageSize.value?.height ?? null;
  const mpp = event.value.meters_per_pixel ?? null;
  const map =
    width != null &&
    height != null &&
    mpp != null &&
    Number(width) > 0 &&
    Number(height) > 0 &&
    Number(mpp) > 0
      ? {
          width: Number(width),
          height: Number(height),
          metersPerPixel: Number(mpp),
          points: mapPointCoords(event.value.map_points),
        }
      : null;
  const peers = event.value.results.filter(
    (row) => compareAll.value || (group != null && row.award_group_id === group.id),
  );
  const stored = person.value.distance_m;
  const totalMeters =
    stored != null && Number.isFinite(stored) && stored > 0
      ? stored
      : pathDistanceM(pathPoints.value, event.value, mapImageSize.value);
  return buildRouteStats({
    selfMarks: person.value.marks,
    peers: peers.map((row) => ({
      sourceId: String(row.participant_source_id),
      teamId: row.team_id,
      marks: row.marks,
    })),
    selfSourceId: String(person.value.source_id),
    selfTeamId: person.value.team_id,
    startCp: startCp.value,
    finishCp: finishCp.value,
    rogaine: true,
    map,
    path: pathPoints.value.map((point) => ({
      x: point.x,
      y: point.y,
      cp: point.cp_number ?? null,
    })),
    totalMeters,
  });
});

const actualOrder = computed(() =>
  classifiedPunches.value.filter((row) => row.kind !== "missed"),
);

const courseError = computed(() => {
  if (!isOrient.value || selectedStatus.value === "OK") return null;
  const labels = diagnostics.value.map(diagnosticLabel);
  const messages = labels.length ? labels : fallbackStatusMessage(selectedStatus.value);
  return {
    diagnosticsText: labels.length ? labels.join(", ") : messages.join(", "),
    firstMissedCp: firstMissedCp.value,
    missingMore: missingCourseCps.value.length > 1,
    progress: courseProgress.value,
    orderLabel: formatCourseOrderLabel(
      courseControls.value,
      selectedGroup.value?.course_random_order ?? [],
    ),
    actual: actualOrder.value,
    showCourse: courseProgress.value.length > 0,
    showActual: actualOrder.value.length > 0,
  };
});

const resolvedDistanceM = computed(() => {
  const stored = person.value?.distance_m;
  if (stored != null && Number.isFinite(stored) && stored > 0) return stored;
  return pathDistanceM(pathPoints.value, event.value, mapImageSize.value);
});

const metrics = computed(() => {
  const result = selectedResult.value;
  const points = result?.points_final ?? person.value?.points_final ?? null;
  const elapsed = result?.result_seconds
    ?? person.value?.result_seconds
    ?? result?.elapsed_seconds
    ?? person.value?.elapsed_seconds
    ?? null;
  const km = distanceKm(resolvedDistanceM.value);
  const hours = elapsed != null && elapsed > 0 ? elapsed / 3600 : null;
  const speed = km != null && hours != null && hours > 0 ? km / hours : null;
  const pace = km != null && elapsed != null && elapsed > 0 && km > 0 ? elapsed / km : null;
  const pointsPerKm = km != null && points != null && km > 0 ? points / km : null;
  return { points, elapsed, km, pointsPerKm, pace, speed };
});

function onMapSize(size: { width: number; height: number }) {
  if (size.width > 0 && size.height > 0) mapImageSize.value = size;
}

const markView = computed(() => {
  const marks = personMarks.value;
  const start = startCp.value;
  const finish = finishCp.value;
  let startIdx = start != null ? marks.findIndex((mark) => mark.cp_number === start) : 0;
  if (startIdx < 0) startIdx = 0;
  let finishIdx = -1;
  if (finish != null) {
    for (let i = marks.length - 1; i >= 0; i -= 1) {
      if (marks[i].cp_number === finish) {
        finishIdx = i;
        break;
      }
    }
  }
  if (finishIdx < 0) finishIdx = marks.length - 1;
  const t0 = marks[startIdx] ? parseMarkMs(marks[startIdx].mark_time) : null;
  const timing = new Map<number, { fromStartSec: number | null; fromPrevSec: number | null }>();
  let prevMs: number | null = null;
  marks.forEach((mark) => {
    const ms = parseMarkMs(mark.mark_time);
    const fromStartSec = t0 != null && ms != null ? wrapDeltaSec(t0, ms) : null;
    const fromPrevSec = prevMs != null && ms != null ? wrapDeltaSec(prevMs, ms) : null;
    if (ms != null) prevMs = ms;
    timing.set(mark.seq, { fromStartSec, fromPrevSec });
  });
  const classified = isOrient.value && selectedStatus.value !== "OK" ? classifiedPunches.value : [];
  const source = classified.length
    ? classified
    : marks.map((mark) => ({
        kind: "ok" as const,
        cp: mark.cp_number,
        seq: mark.seq,
        mark_time: mark.mark_time,
      }));
  let n = 0;
  const rows = source.map((row, index) => {
    const times = row.seq != null ? timing.get(row.seq) : undefined;
    if (row.kind !== "missed") n += 1;
    return {
      key: row.seq != null ? `s-${row.seq}` : `m-${index}-${row.cp}`,
      seq: row.seq,
      n: row.kind === "missed" ? null : n,
      cp: row.cp,
      kind: row.kind,
      fromStartSec: times?.fromStartSec ?? null,
      fromPrevSec: times?.fromPrevSec ?? null,
    };
  });
  return {
    startClock: marks[startIdx] ? fmtMarkTime(marks[startIdx].mark_time) : null,
    finishClock: finishIdx >= 0 && marks[finishIdx] ? fmtMarkTime(marks[finishIdx].mark_time) : null,
    rows,
  };
});

const orientSplitView = computed(() => {
  if (!isOrient.value) return null;
  // Public splits: only scored punches (start / matched CPs / finish). Repeats stay in extras.
  const punches = classifiedPunches.value.filter(
    (row) => row.kind === "start" || row.kind === "ok" || row.kind === "finish",
  );
  if (!punches.length) return null;
  const start = startCp.value;
  const finish = finishCp.value;
  const controls = courseControls.value;
  const group = selectedGroup.value;
  const legs = asOptionalIntList(group?.leg_meters ?? group?.legMeters);
  const lengthRaw = Number(group?.length_meters ?? group?.lengthMeters);
  const length = Number.isFinite(lengthRaw) && lengthRaw > 0 ? lengthRaw : null;
  const randomOrder = group?.course_random_order ?? [];
  const ev = event.value;
  const w = Number(ev?.map_width) || 0;
  const h = Number(ev?.map_height) || 0;
  const mpp = Number(ev?.meters_per_pixel);
  const positions: Record<number, { x: number; y: number }> = {};
  let metersPerUnit: number | null = null;
  if (w > 0 && h > 0 && mpp > 0) {
    metersPerUnit = mpp;
    for (const pt of mapPointCoords(ev?.map_points)) {
      if (pt.cp == null) continue;
      positions[pt.cp] = { x: pt.x * w, y: pt.y * h };
    }
    if (start != null && start > 0 && !(start in positions)) {
      const startPt = mapPointCoords(ev?.map_points).find((p) => p.kind === "start");
      if (startPt) positions[start] = { x: startPt.x * w, y: startPt.y * h };
    }
    if (finish != null && finish > 0 && !(finish in positions)) {
      const finishPt = mapPointCoords(ev?.map_points).find((p) => p.kind === "finish");
      if (finishPt) positions[finish] = { x: finishPt.x * w, y: finishPt.y * h };
    }
  }
  const showPace = hasCourseDistances(length, legs, metersPerUnit, Object.keys(positions).length);
  const startPunch = punches.find((row) => row.kind === "start") ?? punches[0];
  const t0 = parseMarkMs(startPunch.mark_time);
  const rows: Array<{
    key: string;
    role: "start" | "cp" | "finish";
    n: number | null;
    label: string;
    time: string;
    split: string;
    pace: string | null;
    wrong: boolean;
    note: string;
    added: boolean;
  }> = [];
  let cpOrder = 1;
  punches.forEach((row, index) => {
    const prev = index > 0 ? punches[index - 1] : null;
    const ms = parseMarkMs(row.mark_time);
    const elapsedSec = t0 != null && ms != null ? wrapDeltaSec(t0, ms) : null;
    const splitSec =
      prev != null ? (() => {
        const prevMs = parseMarkMs(prev.mark_time);
        return prevMs != null && ms != null ? wrapDeltaSec(prevMs, ms) : null;
      })() : null;
    const pace =
      showPace && splitSec != null && prev != null
        ? formatPaceMinPerKm(
            courseLegMeters(
              controls,
              legs,
              prev.cp,
              row.cp,
              start ?? 0,
              finish ?? 0,
              randomOrder,
              positions,
              metersPerUnit,
            ),
            splitSec,
          )
        : null;
    if (row.kind === "start") {
      rows.push({
        key: row.seq != null ? `s-${row.seq}` : `start-${index}`,
        role: "start",
        n: null,
        label: row.added ? "Старт*" : "Старт",
        time: fmtMarkTime(row.mark_time) || "—",
        split: "",
        pace: null,
        wrong: false,
        note: row.added ? "добавлено вручную" : "",
        added: row.added === true,
      });
      return;
    }
    const finishRow = row.kind === "finish";
    rows.push({
      key: row.seq != null ? `s-${row.seq}` : `p-${index}-${row.cp}`,
      role: finishRow ? "finish" : "cp",
      n: finishRow ? null : cpOrder++,
      label: finishRow
        ? row.added
          ? "Финиш*"
          : "Финиш"
        : formatCpParen(row.cp, row.added === true),
      time: formatRaceTime(elapsedSec),
      split: splitSec == null ? "" : formatSplitMmSs(splitSec),
      pace,
      wrong: false,
      note: row.added ? "добавлено вручную" : "",
      added: row.added === true,
    });
  });
  const elapsed = selectedResult.value?.elapsed_seconds ?? person.value?.elapsed_seconds ?? null;
  const average = formatPaceMinPerKm(length, elapsed);
  return {
    rows,
    showPace,
    resultLine: `Результат: ${formatRaceTime(elapsed)}`,
    averageLine: average ? `Средняя скорость  ${average}` : null,
    statusLine: `Отметка — ${resultStatusLine(selectedStatus.value, diagnostics.value)}`,
    statusOk: selectedStatus.value === "OK",
  };
});

function pathDistanceM(
  path: PathPoint[],
  ev: EventDetail | null,
  imageSize?: { width: number; height: number } | null,
) {
  if (!ev || path.length < 2) return null;
  const w = Number(ev.map_width) || Number(imageSize?.width) || 0;
  const h = Number(ev.map_height) || Number(imageSize?.height) || 0;
  const mpp = Number(ev.meters_per_pixel);
  if (!(w > 0) || !(h > 0) || !(mpp > 0)) return null;
  let distance = 0;
  for (let i = 0; i < path.length - 1; i += 1) {
    const dx = (path[i + 1].x - path[i].x) * w;
    const dy = (path[i + 1].y - path[i].y) * h;
    distance += Math.hypot(dx, dy) * mpp;
  }
  return Number.isFinite(distance) && distance > 0 ? distance : null;
}

function distanceKm(meters: number | null | undefined) {
  if (meters == null || !Number.isFinite(meters) || meters <= 0) return null;
  return meters / 1000;
}

function mapPointCoords(raw: unknown): Array<{ x: number; y: number; cp: number | null; kind: string | null }> {
  if (!Array.isArray(raw)) return [];
  const out: Array<{ x: number; y: number; cp: number | null; kind: string | null }> = [];
  for (const item of raw) {
    if (!item || typeof item !== "object") continue;
    const row = item as Record<string, unknown>;
    const x = Number(row.map_x ?? row.mapX ?? row.x);
    const y = Number(row.map_y ?? row.mapY ?? row.y);
    if (!Number.isFinite(x) || !Number.isFinite(y)) continue;
    const cpRaw = row.cp_number ?? row.cp;
    const cp = cpRaw == null || cpRaw === "" ? NaN : Number(cpRaw);
    out.push({
      x,
      y,
      cp: Number.isFinite(cp) ? cp : null,
      kind: typeof row.kind === "string" ? row.kind : null,
    });
  }
  return out;
}

function asMarks(raw: unknown): Mark[] {
  if (!Array.isArray(raw)) return [];
  const out: Mark[] = [];
  for (const item of raw) {
    if (!item || typeof item !== "object") continue;
    const row = item as Record<string, unknown>;
    const cp = Number(row.cp_number ?? row.cp);
    if (!Number.isFinite(cp) || cp <= 0) continue;
    const seq = Number(row.seq);
    out.push({
      seq: Number.isFinite(seq) && seq > 0 ? seq : out.length + 1,
      cp_number: cp,
      mark_time: String(row.mark_time ?? row.markTime ?? ""),
      added: row.added === true,
    });
  }
  return out.sort((a, b) => a.seq - b.seq);
}

function pathFromMarks(
  marks: Mark[] | undefined,
  mapPoints: unknown,
  startCp?: number | null,
  finishCp?: number | null,
): PathPoint[] {
  if (!marks?.length) return [];
  const byCp = new Map<number, { x: number; y: number; kind: string | null }>();
  let startPt: { x: number; y: number; kind: string | null } | null = null;
  let finishPt: { x: number; y: number; kind: string | null } | null = null;
  for (const point of mapPointCoords(mapPoints)) {
    const xy = { x: point.x, y: point.y, kind: point.kind };
    if (point.cp != null) byCp.set(point.cp, xy);
    if (point.kind === "start") startPt = xy;
    if (point.kind === "finish") finishPt = xy;
  }
  function lookup(cp: number) {
    return (
      byCp.get(cp) ??
      (startCp != null && cp === startCp ? startPt : null) ??
      (finishCp != null && cp === finishCp ? finishPt : null)
    );
  }
  if (!byCp.size && !startPt && !finishPt) return [];
  const out: PathPoint[] = [];
  for (const mark of marks) {
    const point = lookup(mark.cp_number);
    if (!point) continue;
    const last = out[out.length - 1];
    if (last && Math.abs(last.x - point.x) < 1e-9 && Math.abs(last.y - point.y) < 1e-9) continue;
    out.push({
      x: point.x,
      y: point.y,
      cp_number: mark.cp_number,
      kind: point.kind,
    });
  }
  return out;
}

function normalizePath(raw: unknown): PathPoint[] {
  if (!Array.isArray(raw)) return [];
  const out: PathPoint[] = [];
  for (const item of raw) {
    if (Array.isArray(item) && item.length >= 2) {
      const x = Number(item[0]);
      const y = Number(item[1]);
      if (Number.isFinite(x) && Number.isFinite(y)) out.push({ x, y });
      continue;
    }
    if (item && typeof item === "object" && "x" in item && "y" in item) {
      const row = item as { x: unknown; y: unknown; cp_number?: unknown; kind?: unknown };
      const x = Number(row.x);
      const y = Number(row.y);
      if (!Number.isFinite(x) || !Number.isFinite(y)) continue;
      out.push({
        x,
        y,
        cp_number: row.cp_number == null ? null : Number(row.cp_number),
        kind: typeof row.kind === "string" ? row.kind : null,
      });
    }
  }
  return out;
}

function fmtHms(total: number | null | undefined) {
  if (total == null || !Number.isFinite(total)) return "—";
  const s = Math.max(0, total | 0);
  const hh = String(Math.floor(s / 3600)).padStart(2, "0");
  const mm = String(Math.floor((s % 3600) / 60)).padStart(2, "0");
  const ss = String(s % 60).padStart(2, "0");
  return `${hh}:${mm}:${ss}`;
}

function fmtNum(value: number | null | undefined, digits = 1) {
  if (value == null || !Number.isFinite(value)) return "—";
  return value.toFixed(digits);
}

function fmtPace(secPerKm: number | null | undefined) {
  if (secPerKm == null || !Number.isFinite(secPerKm) || secPerKm <= 0) return "—";
  const total = Math.round(secPerKm);
  const mm = Math.floor(total / 60);
  const ss = String(total % 60).padStart(2, "0");
  return `${mm}:${ss} /км`;
}

function fmtMarkTime(raw: string) {
  const part = raw.includes("T") ? raw.split("T")[1] : raw.includes(" ") ? raw.split(" ")[1] : raw;
  return (part || raw).slice(0, 8);
}

function asStringList(raw: unknown): string[] {
  if (!Array.isArray(raw)) return [];
  return raw.map((value) => String(value)).filter((value) => value.length > 0);
}

function diagnosticLabel(code: string) {
  if (code === "missing_course") return "Нет дистанции";
  if (code === "course_empty") return "Дистанция без КП";
  if (code === "course_unknown") return "Дистанция не найдена";
  if (code === "start_cp_not_configured") return "Не задана стартовая станция";
  if (code === "no_marks") return "Нет отметок";
  if (code === "start_missing") return "Нет отметки старта";
  if (code === "finish_missing") return "Нет отметки финиша";
  if (code === "course_incomplete") return "Дистанция пройдена не полностью";
  if (code === "overtime") return "Превышение контрольного времени";
  return code;
}

function fallbackStatusMessage(status: string) {
  if (status === "Не стартовал") return ["Нет отметки старта"];
  if (status === "DNF") return ["Не финишировал"];
  if (status === "Дисквалификация") return ["Дистанция пройдена не полностью"];
  if (status === "Ошибка") return ["Результат не засчитан"];
  return status && status !== "OK" ? [status] : [];
}

function courseCpTitle(item: CourseProgressItem) {
  if (item.taken) return "взято в порядке дистанции";
  if (item.punched) return "есть отметка, но не в зачёт: предыдущий КП не взят";
  if (item.blocker) return "не взято — с этого КП дистанция не засчитана";
  return "не взято";
}

function punchKindNote(kind: string) {
  if (kind === "missed") return "не взято";
  if (kind === "extra") return "лишняя";
  if (kind === "out_of_order") return "не по порядку";
  return "";
}

function actualChipLabel(kind: string, cp: number) {
  if (kind === "start") return "Старт";
  if (kind === "finish") return "Финиш";
  return String(cp);
}

function actualChipTitle(kind: string, cp: number) {
  const note = punchKindNote(kind);
  if (kind === "start" || kind === "finish") return note;
  return note ? `КП ${cp} — ${note}` : `КП ${cp}`;
}

function eventApiUrl() {
  const slug = String(route.params.slug);
  return isLive.value ? `/api/live/${slug}` : `/api/events/${slug}`;
}

async function goToPublished() {
  if (!isLive.value) return;
  stopLivePoll();
  await replaceWithPublished(router, route);
}

async function load(silent = false) {
  if (!silent) {
    loading.value = true;
    error.value = "";
    if (!isLive.value) {
      person.value = null;
      event.value = null;
    }
  }
  let redirected = false;
  try {
    const sourceId = String(route.params.sourceId);
    const [pRes, eRes] = await Promise.all([
      fetch(`${eventApiUrl()}/participants/${sourceId}?t=${Date.now()}`, { cache: "no-store" }),
      fetch(`${eventApiUrl()}?t=${Date.now()}`, { cache: "no-store" }),
    ]);
    if (isLive.value && (isPublishedGone(pRes) || isPublishedGone(eRes))) {
      redirected = true;
      await goToPublished();
      return;
    }
    if (!pRes.ok) throw new Error(await pRes.text());
    if (!eRes.ok) throw new Error(await eRes.text());
    person.value = await pRes.json();
    event.value = await eRes.json();
    error.value = "";
  } catch (e) {
    if (!silent || !person.value || !event.value) {
      error.value = String(e);
      if (!silent) {
        person.value = null;
        event.value = null;
      }
    }
  } finally {
    if (!silent && !redirected) loading.value = false;
  }
}

function stopLivePoll() {
  liveSource?.close();
  liveSource = null;
  if (livePoll != null) {
    window.clearInterval(livePoll);
    livePoll = null;
  }
}

function startLivePoll() {
  stopLivePoll();
  if (!isLive.value) return;
  livePoll = window.setInterval(() => {
    void load(true);
  }, 3000);
  const slug = String(route.params.slug ?? "");
  try {
    liveSource = new EventSource(`/api/live/${slug}/stream`);
    liveSource.addEventListener("published", () => {
      void goToPublished();
    });
  } catch {
    liveSource = null;
  }
}

onMounted(() => {
  void load();
  startLivePoll();
});
onBeforeUnmount(stopLivePoll);
watch(() => [route.params.slug, route.params.sourceId, isLive.value], () => {
  void load();
  startLivePoll();
});
</script>

<template>
  <p v-if="error" class="err">{{ error }}</p>
  <PageLoading v-else-if="loading" label="Загрузка карточки участника…" />
  <template v-else-if="person && event">
    <p class="back-link">
      <router-link :to="`${isLive ? '/live' : '/events'}/${event.slug}`">← {{ event.title }}</router-link>
    </p>

    <header class="person-head">
      <h1>{{ person.name }}</h1>
      <p class="person-sub">
        <template v-if="isOrient">
          <span>Дистанция: {{ awardGroupName }}</span>
          <span v-if="selectedStatus !== 'OK'" class="status-pill" :class="{ 'is-dsq': isDsq }">
            {{ selectedStatus === "Дисквалификация" ? "DSQ" : selectedStatus }}
          </span>
        </template>
        <template v-else>
          <span>№ {{ person.bib }}</span>
          <span>{{ awardGroupName }}</span>
        </template>
      </p>
      <p v-if="!isOrient && teammates.length" class="person-sub">
        <span>Напарники:</span>
        <router-link
          v-for="mate in teammates"
          :key="mate.participant_source_id"
          class="bib"
          :to="personHref(mate.participant_source_id, mate.award_group_id)"
        >
          № {{ mate.bib || "—" }} {{ mate.name || "" }}
        </router-link>
      </p>
    </header>

    <div class="stat-grid" :class="{ 'is-orient': isOrient }">
      <div v-if="!isOrient" class="stat">
        <span class="stat-label">Очки</span>
        <span class="stat-value">{{ metrics.points ?? "—" }}</span>
      </div>
      <div class="stat">
        <span class="stat-label">Время</span>
        <span class="stat-value">{{ fmtHms(metrics.elapsed) }}</span>
      </div>
      <div v-if="!isOrient" class="stat">
        <span class="stat-label">Расстояние</span>
        <span class="stat-value">{{ metrics.km != null ? `${fmtNum(metrics.km, 1)} км` : "—" }}</span>
      </div>
      <div v-if="isOrient" class="stat">
        <span class="stat-label">Старт</span>
        <span class="stat-value">{{ markView.startClock || "—" }}</span>
      </div>
      <div v-if="isOrient" class="stat">
        <span class="stat-label">Финиш</span>
        <span class="stat-value">{{ markView.finishClock || "—" }}</span>
      </div>
      <div v-if="!isOrient" class="stat">
        <span class="stat-label">Очков на км</span>
        <span class="stat-value">{{ fmtNum(metrics.pointsPerKm, 1) }}</span>
      </div>
      <div v-if="!isOrient" class="stat">
        <span class="stat-label">Темп</span>
        <span class="stat-value">{{ fmtPace(metrics.pace) }}</span>
      </div>
      <div v-if="!isOrient" class="stat">
        <span class="stat-label">Скорость</span>
        <span class="stat-value">{{ metrics.speed != null ? `${fmtNum(metrics.speed, 1)} км/ч` : "—" }}</span>
      </div>
    </div>

    <section v-if="courseError" class="course-error">
      <h2>Диагностика</h2>
      <p class="course-error-diag">{{ courseError.diagnosticsText }}</p>
      <div v-if="courseError.showCourse" class="course-order">
        <p class="course-order-label">Правильный порядок</p>
        <p class="course-order-summary">{{ courseError.orderLabel }}</p>
        <div class="course-chip-row">
          <template v-for="(item, idx) in courseError.progress" :key="`c-${idx}-${item.cp}`">
            <span
              class="course-chip"
              :class="{
                muted: !item.taken && !item.punched,
                'out-of-order': !item.taken && item.punched,
                blocker: item.blocker,
                cluster: item.cluster,
              }"
              :title="courseCpTitle(item)"
            >
              <span class="course-chip-num">{{
                item.cluster ? `[${item.cp}]` : item.cp
              }}</span>
            </span>
            <span
              v-if="idx < courseError.progress.length - 1"
              class="course-seq-arrow"
              :class="{
                cluster:
                  courseSeqSeparator(
                    selectedGroup?.course_random_order ?? [],
                    idx,
                    courseError.progress.length,
                  ) === '·',
              }"
            >{{
              courseSeqSeparator(
                selectedGroup?.course_random_order ?? [],
                idx,
                courseError.progress.length,
              )
            }}</span>
          </template>
        </div>
      </div>
      <div v-if="courseError.showActual" class="course-order">
        <p class="course-order-label">Реальный порядок</p>
        <div class="course-chip-row">
          <template v-for="(item, idx) in courseError.actual" :key="`a-${idx}-${item.seq ?? item.cp}`">
            <span
              class="course-chip"
              :class="{
                extra: item.kind === 'extra',
                'out-of-order': item.kind === 'out_of_order',
                blocker: item.kind === 'extra' || item.kind === 'out_of_order',
              }"
              :title="actualChipTitle(item.kind, item.cp)"
            >
              <span class="course-chip-num">{{ actualChipLabel(item.kind, item.cp) }}</span>
            </span>
            <span v-if="idx < courseError.actual.length - 1" class="course-seq-arrow">→</span>
          </template>
        </div>
      </div>
      <p v-if="courseError.firstMissedCp != null" class="course-error-break">
        Дистанция оборвалась на КП {{ courseError.firstMissedCp }}
        <template v-if="courseError.missingMore">
          — следующие пропущенные КП отмечены в списке отметок.
        </template>
      </p>
    </section>

    <div class="person-main" :class="{ 'is-simple': isOrient }">
      <section v-if="!isOrient" class="person-map">
        <h2>Путь на карте</h2>
        <div v-if="event.map_url" class="card map-card">
          <CourseMapView
            :map-url="event.map_url"
            :path="pathPoints"
            :download-name="[person.bib, person.name].filter(Boolean).join(' ') || 'karta'"
            @size="onMapSize"
          />
        </div>
        <p v-else class="muted">Карта для этого старта не опубликована.</p>
      </section>
      <section v-if="routeStats" class="person-legs">
        <div class="legs-head">
          <h2>Перегоны</h2>
          <div class="legs-compare" role="group" aria-label="Сравнение">
            <button
              type="button"
              class="group-nav-item"
              :class="{ active: compareAll }"
              @click="compareAll = true"
            >
              Все участники
            </button>
            <button
              type="button"
              class="group-nav-item"
              :class="{ active: !compareAll }"
              @click="compareAll = false"
            >
              В группе
            </button>
          </div>
        </div>
        <div class="card marks-card legs-card">
          <div class="legs-scroll">
            <table
              class="marks-table legs-table"
              :class="{ 'has-geo': routeStats.hasDistance, 'has-points': routeStats.hasPoints }"
            >
              <thead>
                <tr>
                  <th class="col-n">№</th>
                  <th>Перегон</th>
                  <th>Время</th>
                  <th title="Лучшее время этого перегона в группе">Лучшее</th>
                  <th title="Отставание от лучшего на этом перегоне">Отставание</th>
                  <th class="th-stack" title="Место среди тех, кто бежал этот же перегон">
                    <span>Место на</span>
                    <span>перегоне</span>
                  </th>
                  <th v-if="routeStats.hasDistance" title="Длина перегона">Км</th>
                  <th v-if="routeStats.hasDistance">Скорость</th>
                  <th v-if="routeStats.hasDistance">Темп</th>
                  <th class="th-stack" title="Баллы за минуту на перегоне">
                    <span>Баллов</span>
                    <span>за минуту</span>
                  </th>
                  <th class="th-stack">
                    <span>Общее</span>
                    <span>время</span>
                  </th>
                  <th v-if="routeStats.hasDistance">Σ км</th>
                  <th>Баллы</th>
                  <th title="Место в этот момент">Место</th>
                </tr>
              </thead>
              <tbody>
                <tr
                  v-for="row in routeStats.rows"
                  :key="row.n"
                  :class="{ 'is-best': row.lossSec == null, 'has-loss': row.lossSec != null }"
                >
                  <td class="col-n">{{ row.n }}</td>
                  <td class="col-leg">
                    <span class="leg-from">{{ row.fromLabel }}</span>
                    <span class="leg-arrow">→</span>
                    <span class="leg-to">{{ row.toLabel }}</span>
                  </td>
                  <td class="col-time">{{ formatSplitMmSs(row.splitSec) }}</td>
                  <td class="col-time">{{ formatSplitMmSs(row.bestSec) }}</td>
                  <td class="col-loss">{{ formatLoss(row.lossSec) }}</td>
                  <td class="col-leg-place">{{ row.legPlace }}/{{ row.legCount }}</td>
                  <td v-if="routeStats.hasDistance" class="col-geo">{{ formatKm(row.meters) }}</td>
                  <td v-if="routeStats.hasDistance" class="col-geo">{{ formatKmh(row.kmh) }}</td>
                  <td v-if="routeStats.hasDistance" class="col-pace">{{ row.pace || "—" }}</td>
                  <td class="col-geo">{{ formatPointsPerMin(row.pointsPerMin) }}</td>
                  <td class="col-time">{{ formatRaceTime(row.cumSec) }}</td>
                  <td v-if="routeStats.hasDistance" class="col-geo">{{ formatKm(row.cumMeters) }}</td>
                  <td class="leg-points">{{ row.cumPoints }}</td>
                  <td class="col-score">
                    <span class="leg-live-place">{{ row.place }}</span>
                    <span v-if="row.placeDelta != null && row.placeDelta > 0" class="place-up">▲{{ row.placeDelta }}</span>
                    <span v-else-if="row.placeDelta != null && row.placeDelta < 0" class="place-down">▼{{ -row.placeDelta }}</span>
                  </td>
                </tr>
              </tbody>
            </table>
          </div>
        </div>
      </section>

      <section v-if="isOrient" class="person-marks">
        <h2>Финишные отметки</h2>
        <div class="card marks-card">
          <p v-if="!orientSplitView" class="muted">Отметок нет</p>
          <template v-else>
            <table class="marks-table is-orient" :class="{ 'has-pace': orientSplitView.showPace }">
              <thead>
                <tr>
                  <th class="col-n">№</th>
                  <th>КП</th>
                  <th>От старта</th>
                  <th>Сплит</th>
                  <th v-if="orientSplitView.showPace">Скорость</th>
                </tr>
              </thead>
              <tbody>
                <tr
                  v-for="mark in orientSplitView.rows"
                  :key="mark.key"
                  :class="{
                    'is-wrong': mark.wrong,
                    'is-start': mark.role === 'start',
                    'is-finish': mark.role === 'finish',
                    'is-added': mark.added,
                  }"
                >
                  <td class="col-n">{{ mark.n ?? "" }}</td>
                  <td class="col-cp">
                    {{ mark.label }}
                    <span v-if="mark.note" class="mark-note">{{ mark.note }}</span>
                  </td>
                  <td class="col-time">{{ mark.time }}</td>
                  <td class="col-split">{{ mark.split }}</td>
                  <td v-if="orientSplitView.showPace" class="col-pace">{{ mark.pace || "" }}</td>
                </tr>
              </tbody>
            </table>
            <div class="marks-footer">
              <p>{{ orientSplitView.resultLine }}</p>
              <p v-if="orientSplitView.averageLine">{{ orientSplitView.averageLine }}</p>
              <p class="marks-status" :class="{ ok: orientSplitView.statusOk, bad: !orientSplitView.statusOk }">
                {{ orientSplitView.statusLine }}
              </p>
            </div>
          </template>
        </div>
      </section>
    </div>
  </template>
</template>
